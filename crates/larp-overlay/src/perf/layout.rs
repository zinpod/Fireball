use super::{Cpu, FrameWarp, Full, PerfView, Pipelines, Vram};
use crate::text::{self, Face, TextStyle};
use crate::{Pool, Rect, Size, count};

pub(super) const PAD: f32 = 16.0;
pub(super) const LIMIT_INSET: f32 = 12.0;
pub(super) const ROW: f32 = 19.0;
pub(super) const LABEL: TextStyle = TextStyle::new(Face::Regular, 13.5);
pub(super) const VALUE: TextStyle = TextStyle::new(Face::SemiBold, 13.5);
pub(super) const TITLE: TextStyle = TextStyle::new(Face::Bold, 15.0);
pub(super) const COLUMN_GAP: f32 = 18.0;
pub(super) const POOL_LABEL_X: f32 = 15.0;
pub(super) const POOL_GAP: f32 = 4.0;

// Prefer two columns, but give long names such as "Ray Reconstruction"
// their own row. Reserve three digits so changing usage won't move rows.
pub(super) fn pool_rows(mut pools: &[Pool], width: f32) -> impl Iterator<Item = &[Pool]> {
    let column = (width - COLUMN_GAP) / 2.0;
    let available = column - POOL_LABEL_X - POOL_GAP - text::measure("100.0", VALUE);
    std::iter::from_fn(move || {
        if pools.is_empty() {
            return None;
        }
        let pair = pools.len() >= 2 && pools[..2].iter().all(|p| text::measure(&p.name, LABEL) <= available);
        let (row, rest) = pools.split_at(if pair { 2 } else { 1 });
        pools = rest;
        Some(row)
    })
}

pub(super) struct Layout<'a> {
    pub size: Size,
    pub blocks: Vec<(Rect, Block<'a>)>,
}

/// Fireball: how the graph's frames went, for the header's chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Measuring,
    Smooth,
    Hitches(usize),
    Stutter(usize),
}

impl Status {
    pub fn of(frames: &[f32]) -> Self {
        let spikes = super::graph::spikes(frames);
        match spikes {
            _ if frames.is_empty() => Self::Measuring,
            0 => Self::Smooth,
            1..=3 => Self::Hitches(spikes),
            n => Self::Stutter(n),
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Measuring => "Measuring".into(),
            Self::Smooth => "Smooth".into(),
            Self::Hitches(1) => "1 hitch".into(),
            Self::Hitches(n) => format!("{n} hitches"),
            Self::Stutter(_) => "Stutter".into(),
        }
    }
}

pub(super) enum Block<'a> {
    /// The mark and name, and the status chip.
    Header(Status),
    /// The rate in its bubble: what reaches the screen, and the title's own rate under it.
    Hero { displayed: f32, real: Option<f32>, frame_ms: Option<f32> },
    /// Fireball: frame generation, upscaler and ray tracing pills.
    Pills(&'a PerfView),
    /// The frames' times in a rounded well, hitches marked with ember dots.
    Spark(&'a PerfView),
    /// Three figures side by side, each under its small label.
    Trio([(&'static str, String, bool); 3]),
    /// A small section heading in the accent, with a rule.
    Section(&'static str),
    Limiter { heading: Vec<String>, tip: Vec<String>, urgent: bool },
    Meter { label: &'static str, value: String, fraction: Option<f32>, warn: bool },
    Line { label: &'static str, value: String, warn: bool },
    /// The card's memory: its figure and the split bar, with the pools' legend when `legend`.
    Memory(&'a Vram, bool),
    /// The size rendered at and put out, and the version.
    Footer(Option<([u32; 2], [u32; 2])>, &'a str),
}

pub(super) const HERO: f32 = 74.0;
pub(super) const TRIO: f32 = 38.0;
pub(super) const PILLS: f32 = 24.0;

impl<'a> Layout<'a> {
    pub fn new(view: &'a PerfView) -> Self {
        let full = view.full.as_deref();
        let width = if full.is_some() { 324.0 } else { 288.0 };
        let mut layout = Self { size: Size::new(width, 0.0), blocks: Vec::with_capacity(24) };
        layout.push(14.0, ROW + 4.0, Block::Header(Status::of(&view.frames_ms)));
        let fg = view.frame_generation.as_ref();
        if let Some(displayed) = fg.map(|f| f.fps).or(view.fps) {
            layout.push(10.0, HERO, Block::Hero { displayed, real: fg.and(view.fps), frame_ms: view.frame_ms });
        }
        if fg.is_some() || view.upscaler.as_deref().is_some_and(|n| !n.is_empty()) || view.ray_tracing {
            layout.push(10.0, PILLS, Block::Pills(view));
        }
        let lows = view.lows;
        let low_of = |ms: Option<f32>| ms.map_or("-".to_owned(), super::draw::low);
        if let Some(full) = full {
            if !view.frames_ms.is_empty() || lows.is_some() {
                layout.section("Frames");
            }
            if !view.frames_ms.is_empty() {
                layout.push(8.0, 84.0, Block::Spark(view));
            }
            if let Some(lows) = lows {
                layout.push(10.0, TRIO, Block::Trio([
                    ("1% LOW", low_of(Some(lows.one_percent_ms)), false),
                    ("0.1% LOW", low_of(Some(lows.tenth_percent_ms)), false),
                    ("LONGEST", format!("{:.1} ms", lows.longest_ms), false),
                ]));
            }
            layout.limiter(view);
            layout.resources(full);
            if let Some(warp) = &full.frame_warp {
                layout.section("Reflex Frame Warp");
                layout.warp(warp);
            }
            layout.pipelines(full.pipelines);
        } else {
            if !view.frames_ms.is_empty() {
                layout.push(10.0, 50.0, Block::Spark(view));
            }
            let glance = view.glance.as_ref();
            let part = |v: Option<f32>| v.filter(|v| v.is_finite()).map_or("-".to_owned(), percent);
            let gpu = glance.and_then(|g| g.gpu_percent);
            let cpu = glance.and_then(|g| g.cpu_percent);
            layout.push(12.0, TRIO, Block::Trio([
                ("GPU", part(gpu), gpu.is_some_and(|v| v >= 97.0)),
                ("CPU", part(cpu), cpu.is_some_and(|v| v >= 90.0)),
                ("1% LOW", low_of(lows.map(|l| l.one_percent_ms)), false),
            ]));
            if let Some(vram) = glance.and_then(|g| g.vram.as_ref()) {
                layout.push(12.0, ROW + 6.0 + 8.0, Block::Memory(vram, false));
            }
            layout.limiter(view);
        }
        layout.push(12.0, ROW, Block::Footer(view.render, &view.version));
        layout.size.height += 12.0;
        layout
    }

    fn push(&mut self, gap: f32, height: f32, block: Block<'a>) {
        let rect = Rect::new(PAD, self.size.height + gap, self.size.width - 2.0 * PAD, height);
        self.blocks.push((rect, block));
        self.size.height = rect.bottom();
    }

    fn section(&mut self, name: &'static str) {
        self.push(16.0, 14.0, Block::Section(name));
    }

    fn limiter(&mut self, view: &PerfView) {
        let Some(limit) = &view.limiter else { return };
        let full = view.full.is_some();
        let width = self.size.width - 2.0 * PAD - 2.0 * LIMIT_INSET;
        // The compact card has no memory meters to explain a warning.
        let headline = limit.figure.as_ref().filter(|_| !full)
            .map(|figure| format!("{}, {figure}", limit.headline));
        let heading = text::wrap(headline.as_deref().unwrap_or(&limit.headline), TITLE, width, 2);
        let tip = limit.tip.as_deref().filter(|s| !s.is_empty())
            .map(|s| wrap_tip(s, width)).unwrap_or_default();
        let height = 9.0 + ROW * (heading.len() + tip.len()) as f32 + 10.0;
        self.push(12.0, height, Block::Limiter { heading, tip, urgent: limit.urgent });
    }

    fn line(&mut self, gap: f32, label: &'static str, value: String, warn: bool) {
        self.push(gap, ROW, Block::Line { label, value, warn });
    }

    fn meter(&mut self, label: &'static str, value: String, fraction: Option<f32>, warn: bool) {
        let gap = if matches!(self.blocks.last(), Some((_, Block::Meter { .. }))) { 3.0 } else { 8.0 };
        self.push(gap, ROW, Block::Meter { label, value, fraction, warn });
    }

    fn resources(&mut self, full: &'a Full) {
        self.section("Load");
        if let Some(gpu) = full.gpu_percent {
            self.meter("GPU", percent(gpu), Some(gpu / 100.0), false);
        }
        if let Some(Cpu { own, pc, busiest_thread }) = full.cpu {
            self.meter("CPU", percent(own), Some(own / 100.0), own >= 90.0);
            if pc >= 90.0 || pc - own >= 20.0 {
                self.meter("Whole PC", percent(pc), Some(pc / 100.0), pc >= 90.0);
            }
            if let Some(thread) = busiest_thread {
                self.meter("Busiest thread", percent(thread), Some(thread / 100.0), thread >= 90.0);
            }
        }
        let ram = (full.ram_total > 0).then(|| full.ram as f32 / full.ram_total as f32);
        self.meter("RAM", format!("{:.1} GB", gb(full.ram)), ram, ram.is_some_and(|f| f >= 1.0));
        if let Some(mb) = full.copied_mb {
            self.line(3.0, "Copied per frame", format!("{mb:.1} MB"), false);
        }
        if full.vram.is_some() || full.shared.is_some_and(|(used, _)| used > 0) {
            self.section("Memory");
        }
        if let Some(vram) = &full.vram {
            let rows = pool_rows(&vram.pools, self.size.width - 2.0 * PAD).count() as f32;
            let legend = if rows > 0.0 { 8.0 + rows * (ROW + 1.0) - 1.0 } else { 0.0 };
            self.push(8.0, ROW + 6.0 + 8.0 + legend, Block::Memory(vram, true));
            if vram.budget > 0 && vram.target.is_some_and(|target| target > 0 && target != vram.budget) {
                self.line(4.0, "Windows budget", format!("{:.1} GB", gb(vram.budget)), vram.used > vram.budget);
            }
        }
        if let Some((used, budget)) = full.shared.filter(|&(used, _)| used > 0) {
            let value = if budget > 0 {
                format!("{:.1} of {:.1} GB", gb(used), gb(budget))
            } else {
                format!("{:.1} GB", gb(used))
            };
            self.line(4.0, "Shared memory", value, budget > 0 && used >= budget);
        }
    }

    fn warp(&mut self, warp: &FrameWarp) {
        match warp {
            FrameWarp::Note { text, problem } => {
                let width = self.size.width - 2.0 * PAD;
                if text::measure(text, VALUE) + text::measure("State", LABEL) + 10.0 <= width {
                    self.line(8.0, "State", text.clone(), *problem);
                } else {
                    self.line(8.0, "State", String::new(), false);
                    for line in text::wrap(text, VALUE, width, 2) {
                        self.line(0.0, "", line, *problem);
                    }
                }
            }
            FrameWarp::Active { input_age_ms, gpu_ms, degrees } => {
                self.line(8.0, "Warp angle", format!("{degrees:.1}°"), false);
                self.line(1.0, "Input age", format!("{input_age_ms:.1} ms"), false);
                self.line(1.0, "Warp GPU time", format!("{gpu_ms:.2} ms"), false);
            }
        }
    }

    fn pipelines(&mut self, p: Pipelines) {
        self.section("Pipelines");
        self.line(8.0, "Ready", count(p.ready), false);
        if p.making > 0 || p.queued > 0 {
            self.line(1.0, "In progress", format!("{} building, {} queued", count(p.making), count(p.queued)), false);
        }
    }
}

// Balance short, two-line advice like the launcher does.
fn wrap_tip(tip: &str, width: f32) -> Vec<String> {
    let lines = text::wrap(tip, LABEL, width, 3);
    if lines.len() != 2 {
        return lines;
    }
    let mut best = width;
    let mut split = None;
    for (i, _) in tip.match_indices(' ') {
        let left = text::measure(&tip[..i], LABEL);
        if left > width {
            break;
        }
        let longest = left.max(text::measure(&tip[i + 1..], LABEL));
        if longest < best {
            best = longest;
            split = Some(i);
        }
    }
    match split {
        Some(i) => vec![tip[..i].to_owned(), tip[i + 1..].to_owned()],
        None => lines,
    }
}

pub(super) fn gb(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

pub(super) fn percent(value: f32) -> String {
    format!("{:.0}%", value.clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_legend_keeps_long_names_and_bar_order() {
        let pools = ["Streamed", "Textures", "Ray Reconstruction", "Frame generation", "Ray tracing", "Other"]
            .map(|name| Pool { name: name.into(), bytes: 1 << 30 });
        let width = 316.0 - 2.0 * PAD;
        let rows: Vec<_> = pool_rows(&pools, width).collect();
        assert_eq!(rows, [&pools[..2], &pools[2..3], &pools[3..4], &pools[4..]]);
        for row in rows {
            let column = if row.len() == 1 { width } else { (width - COLUMN_GAP) / 2.0 };
            for pool in row {
                let used = POOL_LABEL_X + text::measure(&pool.name, LABEL) + POOL_GAP + text::measure("100.0", VALUE);
                assert!(used <= column);
            }
        }
    }
}
