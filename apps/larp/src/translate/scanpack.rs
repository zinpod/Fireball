//! Fireball: what each game file held, kept beside the shader cache, so a
//! file that has not changed since is not read again. A pack holds the
//! shader containers the scan found in one file, each with its hash, under
//! the file's size and modification time. Anything that does not match or
//! does not read back whole is ignored and the file is read as before.
//! `LARP_PREPARE_SCAN_CACHE=0` turns it off.
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAGIC: &[u8; 8] = b"FBSCAN1\0";
const HEAD: usize = 8 + 8 + 16 + 4;
/// No container is larger; a longer record is damage.
const MAX_RECORD: u32 = 64 << 20;

pub(super) fn enabled() -> bool {
    !matches!(std::env::var("LARP_PREPARE_SCAN_CACHE").as_deref().map(str::trim), Ok("0" | "off" | "false"))
}

const DIR: &str = "prepare-scan-v1";

/// Where the packs live, beside the shader cache.
pub(super) fn dir(cache: &Path) -> PathBuf {
    cache.join(DIR)
}

/// A pack itself, met when the scan's input holds the cache: never a game file.
pub(super) fn is_pack(path: &Path) -> bool {
    path.parent().and_then(Path::file_name).is_some_and(|name| name.eq_ignore_ascii_case(DIR))
        && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pack") || e.eq_ignore_ascii_case("tmp"))
}

/// A file's size and modification time, as a pack records them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    size: u64,
    modified: u128,
}

impl Stamp {
    pub(super) fn of(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        Some(Self { size: meta.len(), modified })
    }
}

/// The pack of the game file at `file`.
pub(super) fn pack_path(dir: &Path, file: &Path) -> PathBuf {
    let key = blake3::hash(file.as_os_str().as_encoded_bytes()).to_hex();
    dir.join(format!("{}.pack", &key[..32]))
}

/// Gives `emit` the containers of a pack written for the file as `stamp`
/// says it is now. `None`: no such pack, or it is damaged (what was given
/// before the damage was found was given). `Some(false)`: `emit` declined one.
pub(super) fn replay(pack: &Path, stamp: Stamp, mut emit: impl FnMut(Vec<u8>) -> bool) -> Option<bool> {
    let mut input = BufReader::new(File::open(pack).ok()?);
    let mut head = [0u8; HEAD];
    input.read_exact(&mut head).ok()?;
    if &head[..8] != MAGIC
        || u64::from_le_bytes(head[8..16].try_into().ok()?) != stamp.size
        || u128::from_le_bytes(head[16..32].try_into().ok()?) != stamp.modified
    {
        return None;
    }
    let count = u32::from_le_bytes(head[32..36].try_into().ok()?);
    for _ in 0..count {
        let mut record = [0u8; 4 + 32];
        input.read_exact(&mut record).ok()?;
        let len = u32::from_le_bytes(record[..4].try_into().ok()?);
        if len > MAX_RECORD {
            return None;
        }
        let mut bytes = vec![0; len as usize];
        input.read_exact(&mut bytes).ok()?;
        if blake3::hash(&bytes).as_bytes()[..] != record[4..] {
            return None;
        }
        if !emit(bytes) {
            return Some(false);
        }
    }
    let mut after = [0u8; 1];
    (input.read(&mut after).ok()? == 0).then_some(true)
}

/// A pack being written while its file is read: kept only when the whole
/// file was read ([`Writer::finish`]).
pub(super) struct Writer {
    tmp: PathBuf,
    pack: PathBuf,
    out: Option<BufWriter<File>>,
    count: u32,
}

impl Writer {
    pub(super) fn create(pack: PathBuf, stamp: Stamp) -> Option<Self> {
        fs::create_dir_all(pack.parent()?).ok()?;
        let tmp = pack.with_extension("tmp");
        let mut out = BufWriter::new(File::create(&tmp).ok()?);
        let mut head = [0u8; HEAD];
        head[..8].copy_from_slice(MAGIC);
        head[8..16].copy_from_slice(&stamp.size.to_le_bytes());
        head[16..32].copy_from_slice(&stamp.modified.to_le_bytes());
        let mut writer = Self { tmp, pack, out: None, count: 0 };
        if out.write_all(&head).is_ok() {
            writer.out = Some(out);
        }
        Some(writer)
    }

    pub(super) fn add(&mut self, bytes: &[u8]) {
        let Some(out) = &mut self.out else { return };
        let written = u32::try_from(bytes.len()).ok().filter(|&len| len <= MAX_RECORD).is_some_and(|len| {
            out.write_all(&len.to_le_bytes()).is_ok()
                && out.write_all(blake3::hash(bytes).as_bytes()).is_ok()
                && out.write_all(bytes).is_ok()
        });
        match self.count.checked_add(1) {
            Some(count) if written => self.count = count,
            _ => self.out = None,
        }
    }

    /// Keeps the pack. A failure leaves no pack: the file is read next time.
    pub(super) fn finish(mut self) {
        let count = self.count;
        let kept = self.out.take().is_some_and(|out| {
            out.into_inner().ok().is_some_and(|mut file| {
                file.seek(SeekFrom::Start((HEAD - 4) as u64)).is_ok()
                    && file.write_all(&count.to_le_bytes()).is_ok()
                    && file.sync_all().is_ok()
            })
        });
        if !kept || fs::rename(&self.tmp, &self.pack).is_err() {
            let _ = fs::remove_file(&self.tmp);
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // Abandoned (or already renamed): no partial pack stays behind.
        self.out = None;
        if self.tmp.exists() {
            let _ = fs::remove_file(&self.tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let nonce = UNIX_EPOCH.elapsed().unwrap().as_nanos();
        std::env::temp_dir().join(format!("fireball-scanpack-{name}-{}-{nonce}", std::process::id()))
    }

    #[test]
    fn a_pack_replays_for_its_file_only_while_it_is_unchanged() {
        let dir = temp("dir");
        let file = temp("file");
        fs::write(&file, b"game file").unwrap();
        let stamp = Stamp::of(&file).unwrap();
        let pack = pack_path(&dir, &file);
        assert_eq!(replay(&pack, stamp, |_| true), None, "no pack yet");
        let mut writer = Writer::create(pack.clone(), stamp).unwrap();
        writer.add(b"DXBC one");
        writer.add(b"");
        writer.add(b"DXBC two");
        writer.finish();
        let mut got = Vec::new();
        assert_eq!(replay(&pack, stamp, |b| { got.push(b); true }), Some(true));
        assert_eq!(got, [b"DXBC one".to_vec(), Vec::new(), b"DXBC two".to_vec()]);
        // A declined container stops the replay.
        let mut seen = 0;
        assert_eq!(replay(&pack, stamp, |_| { seen += 1; false }), Some(false));
        assert_eq!(seen, 1);
        // Another size or time: not this file any more.
        let other = Stamp { size: stamp.size + 1, ..stamp };
        assert_eq!(replay(&pack, other, |_| true), None);
        let other = Stamp { modified: stamp.modified + 1, ..stamp };
        assert_eq!(replay(&pack, other, |_| true), None);
        // Damage anywhere is found.
        let mut bytes = fs::read(&pack).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&pack, &bytes).unwrap();
        assert_eq!(replay(&pack, stamp, |_| true), None);
        bytes.push(0);
        fs::write(&pack, &bytes).unwrap();
        assert_eq!(replay(&pack, stamp, |_| true), None);
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_file(&file);
    }

    #[test]
    fn an_unfinished_pack_leaves_nothing() {
        let dir = temp("unfinished");
        let pack = dir.join("x.pack");
        let stamp = Stamp { size: 1, modified: 2 };
        let mut writer = Writer::create(pack.clone(), stamp).unwrap();
        writer.add(b"DXBC");
        drop(writer);
        assert!(!pack.exists() && !pack.with_extension("tmp").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
