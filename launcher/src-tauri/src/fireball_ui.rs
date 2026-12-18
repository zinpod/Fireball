//! Fireball launcher helpers for the Home banner and the Files page.
//!
//! The banner uses artwork that ships inside the player's own game folder.
//! It is read in place and returned as a data URL for display only: nothing
//! is copied, cached, uploaded or bundled with Fireball.
use crate::{Config, Reply, reply};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

const CONFIG_NAME: &str = "MicrosoftGame.config";
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_IMAGE_BYTES: u64 = 12 * 1024 * 1024;
/// Banner preference: a wide splash screen first, then the larger logos.
const IMAGE_ATTRIBUTES: &[&str] = &[
    "SplashScreenImage",
    "Square480x480Logo",
    "Square150x150Logo",
    "StoreLogo",
];

/// The folder holding the game files. The game path may name the folder or a file inside it.
fn game_folder(config: &Config) -> Option<PathBuf> {
    let path = &config.paths.game_dir;
    if path.as_os_str().is_empty() || !path.is_absolute() {
        return None;
    }
    if path.is_dir() {
        Some(path.clone())
    } else {
        path.parent().filter(|dir| dir.is_dir()).map(Path::to_owned)
    }
}

/// Image paths named in MicrosoftGame.config, in banner preference order.
fn listed_images(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for name in IMAGE_ATTRIBUTES {
        let needle = format!("{name}=\"");
        let mut rest = text;
        while let Some(start) = rest.find(&needle) {
            // Only whole attribute names, not a longer name ending the same way.
            let before = rest[..start].chars().next_back();
            rest = &rest[start + needle.len()..];
            let Some(end) = rest.find('"') else { break };
            if before.is_some_and(|c| c.is_ascii_alphanumeric()) {
                continue;
            }
            let value = rest[..end].trim().to_owned();
            if !value.is_empty() && !found.contains(&value) {
                found.push(value);
            }
        }
    }
    found
}

/// A relative path inside the game folder, never a way out of it.
fn inside(root: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    let safe = relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    safe.then(|| root.join(relative))
}

fn mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            out.push(if i <= chunk.len() {
                TABLE[(n >> shift) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    out
}

fn find_banner(root: &Path) -> Result<Option<(PathBuf, String)>> {
    let config = root.join(CONFIG_NAME);
    let Ok(meta) = fs::metadata(&config) else {
        return Ok(None);
    };
    ensure!(meta.len() <= MAX_CONFIG_BYTES, "{CONFIG_NAME} is too large");
    let text = String::from_utf8_lossy(&fs::read(&config)?).into_owned();
    for relative in listed_images(&text) {
        let Some(path) = inside(root, &relative) else {
            continue;
        };
        let Some(kind) = mime(&path) else { continue };
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_IMAGE_BYTES {
            continue;
        }
        let bytes = fs::read(&path)?;
        return Ok(Some((path, format!("data:{kind};base64,{}", base64(&bytes)))));
    }
    Ok(None)
}

/// The Home banner image from the selected game folder, or None for the Fireball artwork.
#[tauri::command]
pub(crate) async fn game_banner(config: Config) -> Reply<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(root) = game_folder(&config) else {
            return Ok(None);
        };
        reply(find_banner(&root).map(|found| found.map(|(_, url)| url)))
    })
    .await
    .map_err(|_| "Could not read the game artwork.".to_owned())?
}

/// Open the Fireball install folder or the game folder in Explorer.
#[tauri::command]
pub(crate) fn open_install_folder(config: Config, which: String) -> Reply<()> {
    reply((|| {
        let dir = match which.as_str() {
            "game" => game_folder(&config).context("Choose your game folder first.")?,
            "fireball" => {
                let exe = std::env::current_exe().context("Could not find the Fireball folder.")?;
                exe.parent()
                    .context("Could not find the Fireball folder.")?
                    .to_owned()
            }
            _ => bail!("Unknown folder"),
        };
        crate::open_directory(&dir)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_images_are_listed_in_banner_order_and_kept_inside_the_game_folder() {
        let text = r#"<ShellVisuals StoreLogo="Store.png" Square150x150Logo="Logo150.png"
            SplashScreenImage="Art\Splash.png" OtherSplashScreenImage="no.png" />"#;
        assert_eq!(listed_images(text), ["Art\\Splash.png", "Logo150.png", "Store.png"]);
        let root = Path::new("C:\\Game");
        assert!(inside(root, "..\\secret.png").is_none());
        assert!(inside(root, "C:\\other.png").is_none());
        assert_eq!(inside(root, "Art\\Splash.png").unwrap(), root.join("Art\\Splash.png"));
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn the_banner_is_read_in_place_from_the_game_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find_banner(dir.path()).unwrap().is_none());
        fs::create_dir(dir.path().join("Art")).unwrap();
        fs::write(dir.path().join("Art").join("Splash.png"), b"png").unwrap();
        fs::write(
            dir.path().join(CONFIG_NAME),
            r#"<Game><ShellVisuals SplashScreenImage="Art\Splash.png" StoreLogo="missing.png"/></Game>"#,
        )
        .unwrap();
        let (path, url) = find_banner(dir.path()).unwrap().unwrap();
        assert_eq!(path, dir.path().join("Art").join("Splash.png"));
        assert_eq!(url, "data:image/png;base64,cG5n");
    }
}
