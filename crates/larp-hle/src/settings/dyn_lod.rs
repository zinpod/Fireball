//! Fireball low-end mode: dynamic object detail distance (`LARP_DYN_LOD=low,high,min,max`,
//! e.g. `15,19,0.5,0.75`). The title's world LOD scale is made smaller while its frames run
//! under `low` a second and larger, slowly, while they run over `high`, between `min` and
//! `max`, so a heavy street costs detail distance instead of frame rate. Off (nothing read or
//! written) unless the variable is set.
//!
//! Ported from AURA (nogueiraaaabb/aura, GPL-3.0-or-later); the title's globals are
//! ToLIManl/VIctory-Hydra's.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Frames counted over this long before each decision.
const WINDOW: Duration = Duration::from_secs(2);
/// A frame longer than this (a load, a pause, a menu) starts a new window.
const GAP: Duration = Duration::from_millis(400);
/// The lowest scale held, whatever `min` says: under 0.5 characters fall to their coarsest
/// models and streamed models arrive late (AURA 1.0.1).
const FLOOR: f32 = 0.5;

/// Where the title keeps its world LOD scale, in the image (`0` until `apps/larp` set it).
static SCALE_AT: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Config {
    low: f32,
    high: f32,
    min: f32,
    max: f32,
}

struct Gov {
    scale: f32,
    last: Option<Instant>,
    start: Option<Instant>,
    frames: u32,
    changes: u32,
    /// The window's frame times (ms): its median decides.
    times: Vec<f32>,
}

static GOV: Mutex<Option<Gov>> = Mutex::new(None);

fn parse(text: &str) -> Option<Config> {
    let v: Vec<f32> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [low, high, min, max] = v.as_slice() else { return None };
    let c = Config { low: *low, high: *high, min: min.max(FLOOR), max: max.max(FLOOR) };
    (c.low > 1.0 && c.high > c.low && c.max >= c.min && c.max <= 4.0).then_some(c)
}

fn config() -> Option<Config> {
    static CONFIG: OnceLock<Option<Config>> = OnceLock::new();
    *CONFIG.get_or_init(|| {
        let text = std::env::var("LARP_DYN_LOD").ok()?;
        let c = parse(&text);
        match c {
            Some(c) => tracing::info!(low = c.low, high = c.high, min = c.min, max = c.max, "dynamic object detail distance: on"),
            None => tracing::warn!(value = %text, "LARP_DYN_LOD: expected low,high,min,max (e.g. 15,19,0.5,0.75); off"),
        }
        c
    })
}

/// Where the title keeps its world LOD scale (`apps/larp`, before the title runs).
pub fn scale_at(at: usize) {
    SCALE_AT.store(at, Ordering::Relaxed);
}

/// The next scale from the median frame time of a window.
fn decide(c: Config, was: f32, fps: f32) -> f32 {
    if fps < c.low {
        let step = if fps < c.low - 3.0 { 0.87 } else { 0.93 };
        (was * step).max(c.min)
    } else if fps > c.high {
        (was * 1.08).min(c.max)
    } else {
        was
    }
}

/// One frame of the world (the settings manager's update condition, asked every frame).
pub(super) fn frame() {
    let at = SCALE_AT.load(Ordering::Relaxed);
    if at == 0 {
        return;
    }
    let Some(c) = config() else { return };
    let now = Instant::now();
    let mut slot = GOV.lock().unwrap_or_else(|e| e.into_inner());
    let g = slot.get_or_insert_with(|| Gov { scale: c.max, last: None, start: None, frames: 0, changes: 0, times: Vec::new() });
    let since = g.last.map(|last| now.duration_since(last));
    g.last = Some(now);
    if since.is_none_or(|d| d > GAP) {
        g.start = Some(now);
        g.frames = 0;
        g.times.clear();
    } else {
        g.frames += 1;
        if let Some(d) = since {
            g.times.push(d.as_secs_f32() * 1000.0);
        }
        let start = *g.start.get_or_insert(now);
        let elapsed = now.duration_since(start);
        if elapsed >= WINDOW {
            g.times.sort_by(f32::total_cmp);
            let median_ms = g.times.get(g.times.len() / 2).copied().unwrap_or(0.0);
            let fps = if median_ms > 0.0 { 1000.0 / median_ms } else { g.frames as f32 / elapsed.as_secs_f32() };
            g.times.clear();
            g.start = Some(now);
            g.frames = 0;
            let was = g.scale;
            let next = decide(c, was, fps);
            if (next - was).abs() > 1e-4 {
                g.scale = next;
                g.changes += 1;
                if g.changes <= 30 || g.changes % 25 == 0 {
                    tracing::info!(fps = format_args!("{fps:.1}"), from = format_args!("{was:.3}"), to = format_args!("{next:.3}"), "dynamic object detail distance");
                }
            }
        }
    }
    let want = g.scale.to_bits();
    // SAFETY: the title's f32 global the hooks table names (its RVA plus the image base, stored
    // before the title ran), read and written with the width and alignment the title uses.
    unsafe {
        if (at as *const u32).read_volatile() != want {
            (at as *mut u32).write_volatile(want);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_full_valid_setting_turns_it_on() {
        assert_eq!(parse("15,19,0.25,0.75"), Some(Config { low: 15.0, high: 19.0, min: 0.5, max: 0.75 }));
        assert_eq!(parse(""), None);
        assert_eq!(parse("15,19,0.5"), None);
        assert_eq!(parse("19,15,0.5,0.75"), None);
        assert_eq!(parse("0.5,19,0.5,0.75"), None);
    }

    #[test]
    fn slow_frames_lower_detail_and_fast_ones_raise_it_within_bounds() {
        let c = Config { low: 15.0, high: 19.0, min: 0.5, max: 0.75 };
        assert!(decide(c, 0.75, 14.0) < 0.75);
        assert!(decide(c, 0.75, 10.0) < decide(c, 0.75, 14.0));
        assert_eq!(decide(c, 0.5, 5.0), 0.5);
        assert_eq!(decide(c, 0.6, 17.0), 0.6);
        assert_eq!(decide(c, 0.74, 40.0), 0.75);
    }

    #[test]
    fn nothing_is_touched_without_the_setting() {
        // No `LARP_DYN_LOD` in the test environment and no global: a frame does nothing.
        frame();
        assert!(GOV.lock().unwrap().is_none());
    }
}
