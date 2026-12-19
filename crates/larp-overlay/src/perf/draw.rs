use super::layout::{Block, COLUMN_GAP, LABEL, LIMIT_INSET, Layout, POOL_GAP, POOL_LABEL_X, ROW, Status, TITLE, VALUE, gb, pool_rows};
use super::{FrameGeneration, PerfView, Vram, graph};
use crate::text::{Face, TextStyle, baseline, fit, measure};
use crate::{Canvas, Picture, Point, Rect, Rgb, Theme, widgets};

/// Fireball: small capitals over figures and section names.
const CAPS: TextStyle = TextStyle::new(Face::Bold, 10.5);
const FIGURE: TextStyle = TextStyle::new(Face::SemiBold, 17.0);

impl Layout<'_> {
    pub fn draw(self, t: &Theme, scale: f32, opacity: u32) -> Picture {
        let mut canvas = Canvas::panel(self.size, scale, t.bg, opacity);
        for (r, block) in self.blocks {
            let y = r.center().y;
            match block {
                Block::Header(status) => header(&mut canvas, t, r, status),
                Block::Hero { displayed, real, frame_ms } => hero(&mut canvas, t, r, displayed, real, frame_ms),
                Block::Pills(view) => pills(&mut canvas, t, r, view),
                Block::Spark(view) => graph::spark(&mut canvas, t, r, view),
                Block::Trio(cells) => trio(&mut canvas, t, r, cells),
                Block::Section(name) => {
                    let caps = name.to_uppercase();
                    let end = left(&mut canvas, r.x, y, &caps, CAPS, t.accent) + 10.0;
                    if end < r.right() {
                        canvas.fill(Rect::new(end, y - 0.5, r.right() - end, 1.0), t.line);
                    }
                }
                Block::Limiter { heading, tip, urgent } => {
                    canvas.surface(r, 12.0, t.surface);
                    let stripe = if urgent { t.warn } else { t.accent };
                    canvas.rounded(Rect::new(r.x, r.y + 8.0, 3.0, r.height - 16.0), 1.5, stripe);
                    let x = r.x + LIMIT_INSET;
                    let mut middle = r.y + 9.0 + ROW / 2.0;
                    for line in heading {
                        left(&mut canvas, x, middle, &line, TITLE, if urgent { t.warn } else { t.fg });
                        middle += ROW;
                    }
                    for line in tip {
                        left(&mut canvas, x, middle, &line, LABEL, t.muted);
                        middle += ROW;
                    }
                }
                Block::Meter { label, value, fraction, warn } => {
                    let bar = Rect::new(r.x + 106.0, y - 2.5, r.width - 106.0 - 72.0, 5.0);
                    if let Some(f) = fraction.filter(|f| f.is_finite()) {
                        widgets::meter(&mut canvas, t, bar, f.clamp(0.0, 1.0), false);
                    }
                    left(&mut canvas, r.x, y, label, LABEL, t.muted);
                    let colour = if warn { t.warn } else { t.fg };
                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, 62.0), VALUE, colour);
                }
                Block::Line { label, value, warn } => {
                    let end = left(&mut canvas, r.x, y, label, LABEL, t.muted);
                    let width = if label.is_empty() { r.width } else { r.right() - end - 10.0 };
                    let colour = if warn { t.warn } else { t.fg };
                    right(&mut canvas, r.right(), y, &fit(&value, VALUE, width), VALUE, colour);
                }
                Block::Memory(vram, legend) => memory(&mut canvas, t, r, vram, legend),
                Block::Footer(render, version) => footer(&mut canvas, t, r, render, version),
            }
        }
        canvas.outline(Rect::new(0.0, 0.0, self.size.width, self.size.height), 16.0, 1.0, t.line);
        canvas.finish(16.0)
    }
}

/// Fireball: the mark and name at the left, and how the frames went as a chip at the right.
fn header(c: &mut Canvas, t: &Theme, r: Rect, status: Status) {
    let y = r.center().y;
    widgets::logo(c, t, Point::new(r.x, y - ROW / 2.0), ROW);
    let brand = TextStyle::new(Face::ItalicBlack, 15.0);
    let end = left(c, r.x + ROW + 7.0, y, "FIREBALL", brand, t.fg);
    let colour = match status {
        Status::Measuring => t.muted,
        Status::Smooth => t.ok,
        Status::Hitches(_) => t.warn,
        Status::Stutter(_) => t.danger,
    };
    const DOT: f32 = 3.5;
    let text = fit(&status.text(), LABEL, (r.right() - end - 40.0).max(0.0));
    let width = measure(&text, LABEL) + 2.0 * DOT + 26.0;
    let chip = Rect::new(r.right() - width, r.y, width, r.height);
    c.rounded(chip, chip.height / 2.0, t.surface);
    c.circle(Point::new(chip.x + 10.0 + DOT, y), DOT, colour);
    left(c, chip.x + 16.0 + 2.0 * DOT, y, &text, LABEL, t.fg);
}

/// Fireball: the rate in its bubble: the big figure with an ember edge, "FPS" in the accent, and
/// the title's own rate (with frame generation) or the frame time under it.
fn hero(c: &mut Canvas, t: &Theme, r: Rect, displayed: f32, real: Option<f32>, frame_ms: Option<f32>) {
    c.surface(r, 16.0, t.surface);
    c.rounded(Rect::new(r.x + 9.0, r.y + 16.0, 4.0, r.height - 32.0), 2.0, t.accent);
    let digits = |fps: f32| format!("{:.0}", fps.clamp(0.0, 9999.0));
    let units = TextStyle::new(Face::ItalicBold, 15.0);
    let small = TextStyle::new(Face::SemiBold, 13.5);
    let under = match (real, frame_ms) {
        (Some(real), _) => Some(format!("{} real", digits(real))),
        (None, Some(ms)) if ms.is_finite() && ms > 0.0 => Some(format!("{ms:.1} ms")),
        _ => None,
    };
    let side = measure("FPS", units).max(under.as_ref().map_or(0.0, |s| measure(s, small)));
    let x0 = r.x + 26.0;
    let available = r.right() - 16.0 - side - 10.0 - x0;
    let displayed = digits(displayed);
    let mut style = TextStyle::new(Face::ItalicBlack, 52.0);
    style.size *= (available / measure(&displayed, style)).min(1.0);
    let x = left(c, x0, r.center().y, &displayed, style, t.fg) + 10.0;
    match under {
        Some(under) => {
            left(c, x, r.center().y - 10.0, "FPS", units, t.accent);
            left(c, x, r.center().y + 11.0, &under, small, t.muted);
        }
        None => {
            left(c, x, r.center().y, "FPS", units, t.accent);
        }
    }
}

pub(super) fn left(c: &mut Canvas, x: f32, y: f32, text: &str, style: TextStyle, colour: Rgb) -> f32 {
    x + c.text(Point::new(x, baseline(y, style)), text, style, colour)
}

pub(super) fn right(c: &mut Canvas, x: f32, y: f32, text: &str, style: TextStyle, colour: Rgb) -> f32 {
    let start = x - measure(text, style);
    left(c, start, y, text, style, colour);
    start
}

pub(super) fn low(ms: f32) -> String {
    if ms.is_finite() && ms > 0.0 {
        format!("{:.0}", (1000.0 / ms).min(9999.0))
    } else {
        "-".to_owned()
    }
}

/// Fireball: "FG 2x"; the generator's name leads only when it is not the upscaler ("FSR FG 2x"
/// beside a DLSS pill).
fn badge(fg: &FrameGeneration, upscaler: Option<&str>) -> String {
    let named = !fg.backend.is_empty() && upscaler.is_some_and(|u| !u.eq_ignore_ascii_case(&fg.backend));
    let name = if named { format!("{} FG", fg.backend) } else { "FG".to_owned() };
    let ratio = fg.ratio;
    let nearest = ratio.round();
    if (nearest - 0.15..=nearest + 0.15).contains(&ratio) {
        format!("{name} {nearest:.0}x")
    } else {
        format!("{name} {ratio:.1}x")
    }
}

/// Fireball: the upscaler's mode from the render scale (per axis), when it is a standard one.
fn mode(render: Option<([u32; 2], [u32; 2])>) -> Option<&'static str> {
    let ([w, h], [ow, oh]) = render?;
    if ow == 0 || oh == 0 {
        return None;
    }
    let scale = (w as f32 / ow as f32 + h as f32 / oh as f32) / 2.0;
    [(1.0 / 3.0, "Ultra Perf."), (0.5, "Performance"), (0.58, "Balanced"), (2.0 / 3.0, "Quality"),
        (0.77, "Ultra Quality"), (1.0, "Native")]
        .into_iter().find(|(s, _)| (scale - s).abs() <= 0.02).map(|(_, name)| name)
}

/// Fireball: the row of pills, from the left: frame generation (ember), then the upscaler and
/// ray tracing (charcoal with ember text). A pill that does not fit is left out; the first one
/// shrinks to fit instead.
fn pills(c: &mut Canvas, t: &Theme, r: Rect, view: &PerfView) {
    const PAD: f32 = 8.0;
    const GAP: f32 = 6.0;
    let y = r.center().y;
    let height = r.height.clamp(0.0, 22.0);
    let mut list: Vec<(String, bool)> = Vec::with_capacity(3);
    let upscaler = view.upscaler.as_deref().filter(|n| !n.is_empty());
    if let Some(fg) = &view.frame_generation {
        list.push((badge(fg, upscaler), true));
    }
    if let Some(name) = upscaler {
        let text = mode(view.render).map_or_else(|| name.to_owned(), |mode| format!("{name} {mode}"));
        list.push((text, false));
    }
    if view.ray_tracing {
        list.push(("RT".to_string(), false));
    }
    let mut x = r.x;
    for (i, (text, filled)) in list.into_iter().enumerate() {
        let text = if i == 0 { fit(&text, VALUE, (r.right() - x - 2.0 * PAD).max(0.0)) } else { text };
        let pill = measure(&text, VALUE) + 2.0 * PAD;
        if text.is_empty() || x + pill > r.right() {
            break;
        }
        let (fill, ink) = if filled { (t.accent, t.on_accent) } else { (t.surface, t.accent) };
        c.rounded(Rect::new(x, y - height / 2.0, pill, height), height / 2.0, fill);
        left(c, x + PAD, y, &text, VALUE, ink);
        x += pill + GAP;
    }
}

/// Fireball: three figures side by side, each under its small capital label.
fn trio(c: &mut Canvas, t: &Theme, r: Rect, cells: [(&'static str, String, bool); 3]) {
    let column = r.width / 3.0;
    for (i, (label, value, warn)) in cells.into_iter().enumerate() {
        let x = r.x + i as f32 * column;
        left(c, x, r.y + 6.0, label, CAPS, t.muted);
        let value = fit(&value, FIGURE, column - 8.0);
        left(c, x, r.bottom() - 11.0, &value, FIGURE, if warn { t.warn } else { t.fg });
    }
}

fn memory(c: &mut Canvas, t: &Theme, r: Rect, vram: &Vram, legend: bool) {
    let y = r.y + ROW / 2.0;
    left(c, r.x, y, "VRAM", if legend { LABEL } else { CAPS }, t.muted);
    let target = vram.target.filter(|&n| n > 0).unwrap_or(vram.budget);
    let of = if target > 0 { format!(" / {:.1} GB", gb(target)) } else { " GB".into() };
    let end = right(c, r.right(), y, &of, LABEL, t.muted);
    let colour = if target > 0 && vram.used > target { t.warn } else { t.fg };
    right(c, end, y, &format!("{:.1}", gb(vram.used)), VALUE, colour);

    let bar = Rect::new(r.x, r.y + ROW + 6.0, r.width, 8.0);
    widgets::vram_bar(c, t, bar, vram);
    if !legend {
        return;
    }
    let mut index = 0;
    let mut y = bar.bottom() + 8.0 + ROW / 2.0;
    for row in pool_rows(&vram.pools, r.width) {
        let column = if row.len() == 1 { r.width } else { (r.width - COLUMN_GAP) / 2.0 };
        let mut x = r.x;
        for pool in row {
            let colour = widgets::segment_colour(t, index, vram.pools.len());
            c.circle(Point::new(x + 4.0, y), 4.0, colour);
            let amount = fit(&format!("{:.1}", gb(pool.bytes)), VALUE, column * 0.5);
            let end = right(c, x + column, y, &amount, VALUE, t.fg);
            let label = fit(&pool.name, LABEL, end - x - POOL_LABEL_X - POOL_GAP);
            left(c, x + POOL_LABEL_X, y, &label, LABEL, t.muted);
            index += 1;
            x += column + COLUMN_GAP;
        }
        y += ROW + 1.0;
    }
}

/// Fireball: the card's foot: the size rendered at and put out, and the version.
fn footer(c: &mut Canvas, t: &Theme, r: Rect, render: Option<([u32; 2], [u32; 2])>, version: &str) {
    let y = r.center().y;
    let small = TextStyle::new(Face::Regular, 12.5);
    c.fill(Rect::new(r.x, r.y - 6.0, r.width, 1.0), t.line);
    let version = fit(&format!("v{version}"), small, r.width * 0.3);
    let start = if version == "v" { r.right() } else { right(c, r.right(), y, &version, small, t.subtle) };
    if let Some(([w, h], [ow, oh])) = render {
        let size = fit(&format!("{w}×{h} → {ow}×{oh}"), small, (start - r.x - 10.0).max(0.0));
        left(c, r.x, y, &size, small, t.muted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_digit_rate_keeps_the_side_column_inside_the_bubble() {
        let theme = Theme::EMBER;
        let mut canvas = Canvas::new(crate::Size::new(288.0, 74.0), 1.0, theme.bg);
        let bubble = Rect::new(16.0, 0.0, 256.0, 74.0);
        hero(&mut canvas, &theme, bubble, 1248.0, Some(312.0), Some(3.2));
        let picture = canvas.finish(0.0);
        for row in picture.pixels.chunks_exact(288) {
            assert!(row[..16].iter().chain(&row[272..]).all(|pixel| *pixel == theme.bg.0));
            // Nothing is written in the bubble's right padding.
            assert!(row[260..272].iter().all(|pixel| *pixel != theme.fg.0 && *pixel != theme.accent.0));
        }
    }

    #[test]
    fn generation_badge_snaps_near_whole_multipliers() {
        let badge_for = |backend: &str, ratio, up| badge(&FrameGeneration { backend: backend.into(), ratio, fps: 124.0 }, up);
        for ratio in [1.85, 2.0, 2.15] {
            assert_eq!(badge_for("DLSS", ratio, Some("DLSS")), "FG 2x");
        }
        assert_eq!(badge_for("FSR", 3.0, Some("DLSS")), "FSR FG 3x");
        assert_eq!(badge_for("DLSS", 3.99, None), "FG 4x");
        assert_eq!(badge_for("XeSS", 1.6, Some("XeSS")), "FG 1.6x");
        assert_eq!(badge_for("", 2.0, Some("FSR")), "FG 2x");
    }

    #[test]
    fn upscaler_mode_follows_the_render_scale() {
        let at = |w, h| mode(Some(([w, h], [2560, 1440])));
        assert_eq!(at(1280, 720), Some("Performance"));
        assert_eq!(at(1485, 835), Some("Balanced"));
        assert_eq!(at(1707, 960), Some("Quality"));
        assert_eq!(at(2560, 1440), Some("Native"));
        assert_eq!(at(853, 480), Some("Ultra Perf."));
        assert_eq!(at(2000, 1200), None);
        assert_eq!(mode(Some(([1, 1], [0, 0]))), None);
        assert_eq!(mode(None), None);
    }
}
