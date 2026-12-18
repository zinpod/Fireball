//! A local, opt-in report. Never send logs, paths or settings in the issue URL.
mod redact;
#[cfg(test)]
mod tests;

use crate::{
    Config, Launcher, Reply, budget, hardware,
    process::{self, Kind, Line, crash::Crash},
    runtimes, settings, updater,
};
use redact::Redactor;
use serde::Serialize;
use std::{collections::VecDeque, fmt::Write, path::Path};
use tauri::{State, async_runtime};

// The repository disables blank issues. Use the bug form's actual field IDs.
pub(crate) const ISSUE_URL: &str = concat!(
    "https://github.com/zinpod/Fireball/issues/new?template=bug_report.yml",
    "&title=The%20game%20closed%20unexpectedly",
    "&what=The%20game%20closed%20unexpectedly.%20See%20diagnostics%20below.",
    "&logs=Review%20and%20paste%20the%20copied%20diagnostics%20here."
);

const MAX_LINES: usize = 100;
const MAX_LINE_BYTES: usize = 4096;
const SOURCE_BYTES: usize = 12 * 1024;
const REPORT_BYTES: usize = 48 * 1024;
const UNKNOWN: &str = "unknown";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Category {
    Launcher,
    Game,
    Shaders,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    Info,
    Warn,
    Error,
}

// Keep stdout/stderr for older clients. Category identifies the product source.
#[derive(Clone, Serialize)]
pub(crate) struct LogEvent<'a> {
    #[serde(flatten)]
    line: &'a Line,
    category: Category,
    level: Level,
}

impl<'a> LogEvent<'a> {
    pub(crate) fn new(line: &'a Line, kind: Kind, failed: bool) -> Self {
        let text = line.text.trim_start();
        let trace = text
            .split_once(' ')
            .filter(|(stamp, _)| {
                stamp.ends_with('Z') && stamp.starts_with(|c: char| c.is_ascii_digit())
            })
            .map_or(text, |(_, rest)| rest.trim_start());
        let mut fields = trace.split_whitespace();
        let first = fields.next().unwrap_or("").trim_matches(['[', ']', ':']);
        let target = fields.next().unwrap_or("");
        let category = if line.source == "launcher" || kind == Kind::Profile {
            Category::Launcher
        } else if kind == Kind::Shaders
            || matches!(
                first,
                "PROGRESS" | "programs" | "containers" | "DXIL" | "replaced"
            )
            || target.starts_with("larp_shader")
            || target.starts_with("larp_gpu::shader")
            || target.starts_with("larp_gpu::pipeline")
        {
            Category::Shaders
        } else {
            Category::Game
        };
        // Tracing sends informational messages to stderr as well.
        let level = if failed
            || first.eq_ignore_ascii_case("error")
            || first.eq_ignore_ascii_case("fatal")
            || text.contains("panicked at ")
            || text.starts_with("Reading process output:")
            || text.starts_with("LLVM ERROR:")
            || text.starts_with("larp: unhandled exception ")
            || text.starts_with("larp: host GPU failure:")
            || text.starts_with("larp: windows commit limit reached")
            || text.starts_with("larp: unimplemented import ")
        {
            Level::Error
        } else if first.eq_ignore_ascii_case("warn")
            || first.eq_ignore_ascii_case("warning")
            || text.starts_with("larp: first-chance exception ")
            || (line.source == "launcher"
                && (text.starts_with("Skipped ") || text.contains(" is missing.")))
        {
            Level::Warn
        } else {
            Level::Info
        };
        Self {
            line,
            category,
            level,
        }
    }
}

// launcher.log combines sessions and loses the operation kind. Retain bounded
// tails at the event producer so a busy source cannot evict another's errors.
#[derive(Clone, Default)]
pub(crate) struct History {
    lines: [VecDeque<String>; 3],
    crash: Option<Crash>,
}

impl History {
    pub(crate) fn last_crash(&self) -> Option<&Crash> {
        self.crash.as_ref()
    }

    pub(crate) fn record(&mut self, events: &[LogEvent<'_>], crash: Option<&Crash>) {
        if let Some(crash) = crash {
            self.crash = Some(crash.clone());
        }
        for event in events {
            let lines = &mut self.lines[event.category as usize];
            if lines.len() == MAX_LINES {
                lines.pop_front();
            }
            let line = event.line;
            let text = if line.text.len() > MAX_LINE_BYTES {
                "[oversized line omitted]"
            } else {
                &line.text
            };
            lines.push_back(format!("[{}] {text}", line.source));
        }
    }

    fn append_logs(&self, report: &mut String, scrub: &Redactor, count: usize) {
        for (name, lines) in ["Launcher", "Game", "Shaders"].into_iter().zip(&self.lines) {
            let _ = writeln!(report, "\n{name} (current session)");
            let mut remaining = SOURCE_BYTES;
            let mut tail = Vec::new();
            for text in lines.iter().rev().take(count.min(MAX_LINES)) {
                let line = scrub.line(text);
                if line.len() + 1 > remaining {
                    break;
                }
                remaining -= line.len() + 1;
                tail.push(line);
            }
            for line in tail.iter().rev() {
                let _ = writeln!(report, "{line}");
            }
        }
    }
}

#[tauri::command]
pub(crate) async fn build_diagnostics(
    state: State<'_, Launcher>,
    config: Config,
    lines_per_source: Option<usize>,
) -> Reply<String> {
    let base = state.base.clone();
    let history = state.runner.history.lock().unwrap().clone();
    async_runtime::spawn_blocking(move || {
        report(
            &config,
            &base,
            &history,
            lines_per_source.unwrap_or(40),
            &hardware::for_diagnostics(),
        )
    })
    .await
    .map_err(|_| "Could not build diagnostics.".to_owned())
}

/// Fireball: one file a player can attach to a bug report. Every line of every
/// log passes the same redaction as Copy diagnostics, so personal paths, user
/// and computer names never enter the ZIP.
#[tauri::command]
pub(crate) async fn save_report(state: State<'_, Launcher>, config: Config) -> Reply<String> {
    let base = state.base.clone();
    let history = state.runner.history.lock().unwrap().clone();
    async_runtime::spawn_blocking(move || {
        let path = write_report(&config, &base, &history, &hardware::for_diagnostics())
            .map_err(|error| format!("Could not save the report: {error:#}"))?;
        if let Some(dir) = path.parent() {
            let _ = crate::platform::open(dir.as_os_str());
        }
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|_| "Could not save the report.".to_owned())?
}

const REPORT_LOG_BYTES: u64 = 4 * 1024 * 1024;
const REPORT_CRASH_BYTES: u64 = 1024 * 1024;

/// The valid 32-hex-digit pipeline keys of `path`, one a line, at most
/// [`REPORT_KEYS_MAX`] of them; `None` without any.
fn drawn_pipeline_keys(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let keys: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.len() == 32 && l.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .take(REPORT_KEYS_MAX)
        .collect();
    (!keys.is_empty()).then(|| keys.join("\n") + "\n")
}

const REPORT_KEYS_MAX: usize = 200_000;


/// The end of a log file, whole lines only, each line redacted.
fn redacted_tail(path: &Path, max: u64, scrub: &Redactor) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    // A cut first line could hide a path prefix from the redactor: drop it.
    let text = if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest) } else { &text };
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let line: String = line.chars().take(MAX_LINE_BYTES).collect();
        out.push_str(&scrub.line(&line));
        out.push('\n');
    }
    Some(out)
}

/// UTC `YYYYMMDD-HHMMSS` without a date library.
fn report_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn write_report(
    config: &Config,
    base: &Path,
    history: &History,
    hw: &hardware::Hardware,
) -> anyhow::Result<std::path::PathBuf> {
    use anyhow::Context;
    use std::io::Write as _;
    let scrub = Redactor::new(&config.paths, base);
    let mut files: Vec<(&str, String)> = vec![(
        "README.txt",
        "Fireball problem report\n\n\
         diagnostics.txt: versions, PC summary, launch settings and recent log lines.\n\
         launcher.log: the launcher and game log.\n\
         crashes.log / prep-crashes.log: crash records, when there are any.\n\
         drawn-pipelines.txt: codes of the graphics pipelines your game used, to cut stutter for everyone.\n\n\
         Personal folders, user and computer names are replaced with placeholders such as <HOME>.\n\
         No game files or saves are included. Attach this ZIP to your bug report.\n"
            .to_owned(),
    )];
    files.push(("diagnostics.txt", report(config, base, history, MAX_LINES, hw)));
    if let Some(log) = redacted_tail(&base.join("logs").join("launcher.log"), REPORT_LOG_BYTES, &scrub) {
        files.push(("launcher.log", log));
    }
    let runtime = process::runtime_dir(&config.paths.larp_exe).ok();
    let crash = [Some(config.paths.data_dir.clone()), runtime]
        .into_iter()
        .flatten()
        .filter(|dir| !dir.as_os_str().is_empty())
        .find_map(|dir| redacted_tail(&dir.join("7952987A").join("crashes.log"), REPORT_CRASH_BYTES, &scrub));
    if let Some(crash) = crash {
        files.push(("crashes.log", crash));
    }
    if !config.paths.cache_dir.as_os_str().is_empty()
        && let Some(prep) =
            redacted_tail(&config.paths.cache_dir.join("prep-crashes.log"), REPORT_CRASH_BYTES, &scrub)
    {
        files.push(("prep-crashes.log", prep));
    }
    // Fireball: the keys of the pipelines this PC drew, to build the shipped
    // seed that prepares them for every player. Keys only, nothing personal.
    if !config.paths.cache_dir.as_os_str().is_empty()
        && let Some(keys) = drawn_pipeline_keys(&config.paths.cache_dir.join("pipelines").join("drawn-pipelines.txt"))
    {
        files.push(("drawn-pipelines.txt", keys));
    }

    let dir = base.join("reports");
    std::fs::create_dir_all(&dir).context("Creating the reports folder")?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dir.join(format!("Fireball-report-{}.zip", report_stamp(secs)));
    let file = std::fs::File::create(&path).context("Creating the report file")?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, text) in &files {
        zip.start_file(*name, options)?;
        zip.write_all(text.as_bytes())?;
    }
    zip.finish().context("Writing the report file")?;
    Ok(path)
}

fn runtime_version<'a>(build: Option<&str>, launcher_build: &str, version: &'a str) -> &'a str {
    // Only a paired release stamp identifies the runtime's release version.
    if build == Some(launcher_build) && launcher_build != "dev" {
        version
    } else {
        UNKNOWN
    }
}

pub(crate) fn startup_gpu_lines(hw: &hardware::Hardware) -> Vec<String> {
    gpu_lines(hw, None)
}

fn gpu_lines(hw: &hardware::Hardware, scrub: Option<&Redactor>) -> Vec<String> {
    let stamp =
        |label: &str, name: &str, arch: &str, vram: Option<usize>, version: Option<&str>| {
            let name = scrub.map_or_else(|| name.replace(['\r', '\n'], " "), |s| s.line(name));
            let memory = vram.map_or_else(|| UNKNOWN.to_owned(), |v| (v >> 20).to_string());
            let driver = version.unwrap_or(UNKNOWN);
            let sep = if scrub.is_some() { "\n" } else { " | " };
            format!(
                "{label}: {name}{sep}Arch: {arch}{sep}VRAM (MiB): {memory}{sep}Driver: {driver}"
            )
        };
    let mut lines = vec![stamp(
        "GPU",
        hw.gpu.as_deref().unwrap_or(UNKNOWN),
        &hw.arch,
        hw.vram_bytes,
        hw.driver_version.as_deref().or(hw.driver.as_deref()),
    )];
    for card in &hw.additional_adapters {
        lines.push(stamp(
            "Additional GPU",
            &card.gpu,
            &hardware::architecture(Some(&card.gpu)),
            Some(card.vram_bytes),
            card.driver_version.as_deref(),
        ));
    }
    lines
}

fn report(
    config: &Config,
    base: &Path,
    history: &History,
    count: usize,
    hw: &hardware::Hardware,
) -> String {
    let scrub = Redactor::new(&config.paths, base);
    let exe = &config.paths.larp_exe;
    let root = process::runtime_dir(exe).ok();
    let build = root.as_ref().and_then(|_| updater::installed_build_id(exe));
    let launcher_build = env!("VODKA_BUILD_ID");
    let version = updater::CURRENT_VERSION;
    let runtime = runtime_version(build.as_deref(), launcher_build, version);
    let mut text = format!(
        "Fireball diagnostics\nLauncher {version} (build {launcher_build})\nRuntime {runtime} (build {})\n\
         OS: {}\n{}\nLogical cores: {}\n",
        build.as_deref().unwrap_or(UNKNOWN),
        scrub.line(&hw.os),
        gpu_lines(hw, Some(&scrub)).join("\n"),
        hw.logical_cores,
    );
    // Never serialize Config or free-form paths. Launch choice strings must
    // pass the same allow-lists as Play. settings::load returns known choices.
    let data = &config.paths.data_dir;
    let saved = data
        .is_absolute()
        .then(|| settings::load(data).ok())
        .flatten();
    if config.validate().is_ok() {
        let opt = &config.launch;
        let fit = budget::evaluate_config_fit(
            hw,
            config,
            saved.as_ref().unwrap_or(&settings::Values::new()),
        );
        if fit.verdict != "fits" {
            let mut active = Vec::new();
            for segment in &fit.segments {
                let key = segment.id;
                let value = match key {
                    "console" => Some(&opt.console),
                    "resolution" => Some(&opt.resolution),
                    _ => saved.as_ref().and_then(|s| s.get(key)),
                };
                #[cfg(target_os = "linux")]
                let value = config.linux.pins.get(key).or(value);
                active.push(match value.map_or("default", String::as_str) {
                    "on" => key.to_owned(),
                    value => format!("{key}={value}"),
                });
            }
            if fit.flagged_controls.contains(&"dlssPreset") {
                active.push(format!("dlss_preset={}", opt.dlss_preset));
            }
            if fit.flagged_controls.contains(&"dlssInt8") {
                active.push(format!("dlss_int8={}", opt.dlss_int8));
            }
            let memory = format!(
                "est. {} / {} GB usable on {} GB",
                fit.estimated_gb, fit.budget_gb, fit.total_vram_gb
            );
            let _ = writeln!(
                text,
                "Config fit: {} ({memory} {}; active: {})",
                fit.verdict,
                fit.arch,
                active.join(", ")
            );
        }
        let launch = serde_json::json!({
            "configFit": fit,
            "console": opt.console, "resolution": opt.resolution, "rt": opt.rt,
            "dlssPreset": opt.dlss_preset, "dlssInt8": opt.dlss_int8,
            "useMfgUnlocker": opt.use_mfg_unlocker, "asyncCompute": opt.async_compute,
            "disableNativeMods": opt.disable_native_mods, "prepareMode": opt.prepare_mode,
            "lazyPipelines": opt.lazy_pipelines, "gpuCrashDiagnostics": opt.gpu_crash_diagnostics,
            "lowEnd": opt.low_end, "perfDetails": opt.perf_details,
            "vsync": opt.vsync, "allowTearing": opt.allow_tearing, "ultrawide": opt.ultrawide,
            "mipBias": opt.mip_bias, "streamBudget": opt.stream_budget, "cardBudget": opt.card_budget,
            "keptMipsMb": opt.kept_mips_mb, "subrenderWorkers": opt.subrender_workers,
        });
        let _ = writeln!(text, "Current launch settings: {launch}");
    } else {
        text.push_str("Current launch settings: unavailable\n");
    }
    let saved = saved.and_then(|values| serde_json::to_string(&values).ok());
    let _ = writeln!(
        text,
        "Saved game overrides: {}",
        saved.as_deref().unwrap_or(UNKNOWN)
    );
    text.push_str("Runtime verification:\n");
    if let Some(root) = root {
        for status in runtimes::list(Some(&root)) {
            let _ = writeln!(text, "{}", status.verification());
        }
    } else {
        text.push_str("unavailable\n");
    }
    let crash = history
        .last_crash()
        .and_then(|c| serde_json::to_string(c).ok());
    let _ = writeln!(
        text,
        "Last Play failure (current session): {}",
        crash.map(|c| scrub.line(&c)).as_deref().unwrap_or("none")
    );
    history.append_logs(&mut text, &scrub, count);
    text.truncate(text.floor_char_boundary(REPORT_BYTES));
    text
}
