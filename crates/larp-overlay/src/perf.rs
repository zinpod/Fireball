//! The F9 performance panel: compact, or with everything.

use crate::canvas::Picture;
use crate::geometry::Size;
use crate::theme::Theme;
use crate::{Limiter, Vram};

mod draw;
mod graph;
mod layout;

use layout::Layout;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PerfView {
    /// The version of the `vodka.exe` that runs.
    pub version: String,
    /// The title's own frames a second, over the last second.
    pub fps: Option<f32>,
    pub frame_ms: Option<f32>,
    /// The last frames' times in milliseconds, oldest first.
    pub frames_ms: Vec<f32>,
    /// What reaches the screen while frame generation runs.
    pub frame_generation: Option<FrameGeneration>,
    /// The size rendered at and the size put out.
    pub render: Option<([u32; 2], [u32; 2])>,
    pub lows: Option<Lows>,
    /// Fireball: the upscaler at work ("DLSS", "FSR", "XeSS"), for its pill.
    pub upscaler: Option<String>,
    /// Fireball: the title's rays run on hardware ray tracing, for the RT pill.
    pub ray_tracing: bool,
    /// Fireball: the compact card's load and memory row.
    pub glance: Option<Glance>,
    /// In the compact panel only memory problems are handed over.
    pub limiter: Option<Limiter>,
    /// Everything else; `None` draws the compact panel.
    pub full: Option<Box<Full>>,
}

/// Fireball: what the compact card shows of the card, the processors and the card's memory.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Glance {
    pub gpu_percent: Option<f32>,
    /// This process, in percent of all processors.
    pub cpu_percent: Option<f32>,
    pub vram: Option<Vram>,
}

/// The last minute's slowest frames, as frame times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lows {
    pub one_percent_ms: f32,
    pub tenth_percent_ms: f32,
    pub longest_ms: f32,
}

/// Estimated from the presents.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameGeneration {
    pub backend: String,
    pub ratio: f32,
    pub fps: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Full {
    pub gpu_percent: Option<f32>,
    pub copied_mb: Option<f32>,
    pub cpu: Option<Cpu>,
    pub ram: u64,
    /// Physical memory of the PC, for the RAM bar; 0 if not known.
    pub ram_total: u64,
    pub vram: Option<Vram>,
    /// The PC's memory shared with the card: used and budget.
    pub shared: Option<(u64, u64)>,
    pub frame_warp: Option<FrameWarp>,
    pub pipelines: Pipelines,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cpu {
    /// Of all processors, in percent: this process and the whole PC.
    pub own: f32,
    pub pc: f32,
    /// Of one processor.
    pub busiest_thread: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FrameWarp {
    Active { input_age_ms: f32, gpu_ms: f32, degrees: f32 },
    /// "Ready", or why it does not run.
    Note { text: String, problem: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pipelines {
    pub ready: u64,
    pub making: u64,
    pub queued: u64,
}

impl PerfView {
    pub fn size(&self) -> Size {
        Layout::new(self).size
    }

    pub fn draw(&self, theme: &Theme, scale: f32) -> Picture {
        self.draw_with_opacity(theme, scale, 100)
    }

    pub fn draw_with_opacity(&self, theme: &Theme, scale: f32, opacity: u32) -> Picture {
        Layout::new(self).draw(theme, scale, opacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::layout::Block;
    use crate::Pool;

    fn check_size(view: &PerfView, scale: f32) {
        let size = view.size();
        let picture = view.draw(&Theme::EMBER, scale);
        assert_eq!(picture.width, (size.width * scale).round() as u32);
        assert_eq!(picture.height, (size.height * scale).round() as u32);
        assert_eq!(picture.pixels.len(), (picture.width * picture.height) as usize);
    }

    fn kinds(layout: &Layout) -> Vec<&'static str> {
        layout.blocks.iter().map(|(_, b)| match b {
            Block::Header(_) => "header", Block::Hero { .. } => "hero", Block::Pills(_) => "pills",
            Block::Spark(_) => "spark", Block::Trio(_) => "trio", Block::Section(_) => "section",
            Block::Limiter { .. } => "limiter", Block::Meter { .. } => "meter", Block::Line { .. } => "line",
            Block::Memory(..) => "memory", Block::Footer(..) => "footer",
        }).collect()
    }

    #[test]
    fn compact_card_keeps_fireballs_order_and_skips_what_is_missing() {
        let mut v = PerfView {
            version: "0.8.4".into(), fps: Some(61.0), frame_ms: Some(16.5),
            render: Some(([1280, 720], [1920, 1080])),
            lows: Some(Lows { one_percent_ms: 19.6, tenth_percent_ms: 26.3, longest_ms: 41.7 }),
            ..PerfView::default()
        };
        assert_eq!(kinds(&Layout::new(&v)), ["header", "hero", "trio", "footer"]);
        assert_eq!(v.size().width, 288.0);
        check_size(&v, 1.23);
        let base = v.size().height;
        v.frames_ms = vec![16.0; 120];
        v.frame_generation = Some(FrameGeneration { backend: "DLSS".into(), ratio: 2.0, fps: 124.0 });
        v.glance = Some(Glance { gpu_percent: Some(98.0), cpu_percent: Some(40.0), vram: Some(Vram::default()) });
        v.limiter = Some(Limiter {
            headline: "VRAM nearly full".into(), figure: None, tip: Some("Lower texture quality".into()), urgent: true,
        });
        let layout = Layout::new(&v);
        assert_eq!(kinds(&layout), ["header", "hero", "pills", "spark", "trio", "memory", "limiter", "footer"]);
        assert!(layout.size.height > base);
        let Some((_, Block::Trio(cells))) = layout.blocks.iter().find(|(_, b)| matches!(b, Block::Trio(_))) else { panic!() };
        assert_eq!(cells.each_ref().map(|(label, value, warn)| (*label, value.as_str(), *warn)),
            [("GPU", "98%", true), ("CPU", "40%", false), ("1% LOW", "51", false)]);
        // Every block stays inside the padding and in order.
        let mut bottom = 0.0;
        for (r, _) in &layout.blocks {
            assert!(r.x >= layout::PAD && r.right() <= layout.size.width - layout::PAD && r.y >= bottom);
            bottom = r.bottom();
        }
        assert!(bottom < layout.size.height);
        check_size(&v, 0.82);
    }

    #[test]
    fn full_card_groups_frames_load_memory_and_pipelines() {
        let mut v = PerfView {
            fps: Some(62.0), frame_ms: Some(16.1), frames_ms: vec![16.1; 120],
            lows: Some(Lows { one_percent_ms: 19.6, tenth_percent_ms: 26.3, longest_ms: 41.7 }),
            full: Some(Box::default()),
            ..Default::default()
        };
        let sparse = Layout::new(&v);
        assert_eq!(sparse.size.width, 324.0);
        assert!(!sparse.blocks.iter().any(|(_, b)| matches!(b, Block::Memory(..))));
        let full = v.full.as_mut().unwrap();
        full.cpu = Some(Cpu { own: 46.0, pc: 92.0, busiest_thread: Some(90.0) });
        full.vram = Some(Vram { target: Some(7 << 30), budget: 8 << 30, ..Vram::default() });
        let layout = Layout::new(&v);
        let sections: Vec<_> = layout.blocks.iter()
            .filter_map(|(_, b)| if let Block::Section(name) = b { Some(*name) } else { None }).collect();
        assert_eq!(sections, ["Frames", "Load", "Memory", "Pipelines"]);
        assert_eq!(layout.blocks.iter().filter(|(_, b)| matches!(b, Block::Meter { warn: true, .. })).count(), 2);
        assert!(layout.blocks.iter().any(|(_, b)| matches!(b, Block::Line { label: "Windows budget", .. })));
        assert!(layout.blocks.iter().any(|(_, b)| matches!(b, Block::Memory(_, true))));
        for n in [0, 1, 5, 120] {
            v.frames_ms = vec![5.0; n];
            check_size(&v, 1.17);
        }
    }

    #[test]
    fn status_counts_hitches_once_each() {
        use layout::Status;
        assert_eq!(Status::of(&[]), Status::Measuring);
        assert_eq!(Status::of(&[16.0; 120]), Status::Smooth);
        let mut frames = vec![16.0; 120];
        frames[10] = 45.0;
        frames[11] = 48.0;
        assert_eq!(Status::of(&frames), Status::Hitches(1));
        assert_eq!(Status::Hitches(1).text(), "1 hitch");
        for i in [40, 70, 100] {
            frames[i] = 50.0;
        }
        assert_eq!(Status::of(&frames), Status::Stutter(4));
        assert_eq!(Status::Stutter(4).text(), "Stutter");
    }

    #[test]
    fn pills_show_while_they_fit_and_never_crowd_out_the_size() {
        let mut v = PerfView {
            version: "0.8.4".into(), fps: Some(58.0),
            render: Some(([1280, 720], [2560, 1440])),
            frame_generation: Some(FrameGeneration { backend: "DLSS".into(), ratio: 2.0, fps: 116.0 }),
            upscaler: Some("DLSS".into()), ray_tracing: true,
            ..Default::default()
        };
        for full in [false, true] {
            v.full = full.then(Box::default);
            check_size(&v, 1.0);
            check_size(&v, 2.0);
        }
        // Pills alone still get their row.
        let only = PerfView { ray_tracing: true, ..Default::default() };
        assert!(Layout::new(&only).blocks.iter().any(|(_, b)| matches!(b, Block::Pills(_))));
        assert!(!Layout::new(&PerfView::default()).blocks.iter().any(|(_, b)| matches!(b, Block::Pills(_))));
    }

    #[test]
    fn generation_without_render_size_keeps_the_badge_and_real_rate() {
        let mut v = PerfView {
            fps: Some(312.0), frame_ms: Some(3.2), frames_ms: vec![3.2; 120],
            frame_generation: Some(FrameGeneration { backend: String::new(), ratio: 4.0, fps: 1248.0 }),
            ..Default::default()
        };
        let layout = Layout::new(&v);
        assert!(matches!(layout.blocks.as_slice(), [
            (_, Block::Header(_)), (_, Block::Hero { displayed: 1248.0, real: Some(312.0), .. }),
            (_, Block::Pills(PerfView { render: None, frame_generation: Some(_), .. })), (_, Block::Spark(_)),
            (_, Block::Trio(_)), (_, Block::Footer(None, _)),
        ]));
        check_size(&v, 11.0 / 13.5);
        v.frame_generation = None;
        assert!(matches!(Layout::new(&v).blocks.as_slice(), [
            (_, Block::Header(_)), (_, Block::Hero { displayed: 312.0, real: None, .. }), (_, Block::Spark(_)), ..
        ]));
    }

    #[test]
    fn extremes_and_long_text_render() {
        let long = "A very long name × ".repeat(20);
        let v = PerfView {
            version: long.clone(),
            fps: Some(f32::MAX),
            frame_ms: Some(f32::INFINITY),
            frame_generation: Some(FrameGeneration { backend: long.clone(), ratio: 4.0, fps: 9999.0 }),
            render: Some(([u32::MAX; 2], [u32::MAX; 2])),
            lows: Some(Lows { one_percent_ms: 0.0, tenth_percent_ms: f32::NAN, longest_ms: f32::MAX }),
            upscaler: Some(long.clone()),
            ray_tracing: true,
            glance: Some(Glance { gpu_percent: Some(f32::NAN), cpu_percent: Some(f32::INFINITY), vram: None }),
            limiter: Some(Limiter { headline: long.clone(), figure: None, tip: Some(long.clone()), urgent: true }),
            frames_ms: vec![5.0, 5.0, f32::MAX, 500.0, f32::NAN, -1.0, f32::INFINITY],
            full: Some(Box::new(Full {
                gpu_percent: Some(f32::NAN),
                ram: u64::MAX,
                vram: Some(Vram {
                    used: u64::MAX, target: Some(1), budget: 0,
                    pools: vec![Pool { name: long.clone(), bytes: u64::MAX }; 3],
                }),
                shared: Some((u64::MAX, 0)),
                frame_warp: Some(FrameWarp::Note { text: long, problem: true }),
                pipelines: Pipelines { ready: u64::MAX, making: u64::MAX, queued: u64::MAX },
                ..Full::default()
            })),
        };
        check_size(&v, 1.0);
    }
}
