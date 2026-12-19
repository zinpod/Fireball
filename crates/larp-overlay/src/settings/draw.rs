use super::layout::*;
use super::{Control, Row, Setting, SettingsView, Target, SIZE};
use crate::text::{baseline, fit, measure, Face, TextStyle};
use crate::widgets::{self, ButtonLook, Stepper};
use crate::{Canvas, Picture, Point, Rect, Rgb, Theme};

pub(super) fn panel(view: &SettingsView, theme: &Theme, scale: f32, opacity: u32) -> Picture {
    let mut canvas = Canvas::panel(SIZE, scale, theme.bg, opacity);
    rail(&mut canvas, theme, view);
    lead(&mut canvas, theme, view);
    list(&mut canvas, theme, view);
    live(&mut canvas, theme, view);
    if view.info != Default::default() {
        info(&mut canvas, theme, view);
    }
    footer(&mut canvas, theme, view);
    canvas.outline(PANEL, 10.0, 1.0, theme.line);
    canvas.finish(10.0)
}

fn text(c: &mut Canvas, x: f32, y: f32, s: &str, style: TextStyle, colour: Rgb) -> f32 {
    c.text(Point::new(x, baseline(y, style)), s, style, colour)
}

fn centred(c: &mut Canvas, rect: Rect, s: &str, style: TextStyle, colour: Rgb) {
    let s = fit(s, style, rect.width);
    text(c, rect.center().x - measure(&s, style) / 2.0, rect.center().y, &s, style, colour);
}

/// Fireball: the rail: the mark and name, then a pill a tab (the open one filled with the accent).
fn rail(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(RAIL, 0.0, t.panel);
    c.fill(Rect::new(RAIL.right() - 1.0, 0.0, 1.0, RAIL.height), t.line);
    widgets::logo(c, t, Point::new(LOGO.x, LOGO.y), LOGO.width);
    let brand = TextStyle::new(Face::ItalicBlack, 19.0);
    let x = LOGO.right() + 9.0;
    text(c, x, LOGO.center().y, &fit("FIREBALL", brand, RAIL.right() - x - 12.0), brand, t.fg);
    for (i, rect) in tabs(view) {
        let radius = rect.height / 2.0;
        let colour = if i == view.tab {
            c.rounded(rect, radius, t.accent);
            t.on_accent
        } else if view.hover == Some(Target::Tab(i)) {
            c.rounded(rect, radius, t.surface);
            t.fg
        } else {
            t.muted
        };
        let label = fit(&view.tabs[i], TAB, (rect.width - 36.0).max(0.0));
        text(c, rect.x + 18.0, rect.center().y, &label, TAB, colour);
    }
    let hover = view.hover == Some(Target::Close);
    if hover {
        c.rounded(CLOSE, 7.0, t.surface);
    }
    let style = TextStyle::new(Face::SemiBold, 15.0);
    let y = CLOSE.center().y;
    let x = CLOSE.x + 10.0;
    let width = text(c, x, y, "Close", style, if hover { t.fg } else { t.muted });
    widgets::key_cap(c, t, Point::new(x + width + 8.0, y), "Esc");
}

/// Fireball: the page's header: the open tab's name with an ember underline, and the limiter's
/// warning under it.
fn lead(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let width = CLOSE.x - LEAD.x - 16.0;
    let middle = CLOSE.center().y;
    if let Some(name) = view.tabs.get(view.tab) {
        let name = fit(name, PAGE, width);
        let end = text(c, LEAD.x, middle, &name, PAGE, t.fg);
        c.rounded(Rect::new(LEAD.x, middle + 17.0, end.min(56.0), 3.0), 1.5, t.accent);
    }
    c.fill(rule(LEAD.x, LEAD.bottom() - 1.0, LEAD.right()), t.line);
    if let Some(limit) = &view.limiter {
        let mut detail = String::new();
        for s in [&limit.figure, &limit.tip].into_iter().flatten().filter(|s| !s.is_empty()) {
            if !detail.is_empty() {
                detail.push(' ');
            }
            detail.push_str(s);
            if !s.ends_with(['.', '!', '?']) {
                detail.push('.');
            }
        }
        let y = LEAD.bottom() - 17.0;
        let colour = if limit.urgent { t.warn } else { t.fg };
        let style = TextStyle::new(Face::SemiBold, NOTE.size);
        let headline = fit(&limit.headline, style, LEAD.width);
        let end = LEAD.x + text(c, LEAD.x, y, &headline, style, colour) + 8.0;
        text(c, end, y, &fit(&detail, NOTE, (LEAD.right() - end).max(0.0)), NOTE, t.muted);
    }
}

fn list(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let list = List::new(view);
    c.clipped(LIST, |c| {
        for (i, rect, line) in list.visible_rows() {
            match &view.rows[i] {
                Row::Heading { title, major, .. } => {
                    let style = if *major { TITLE } else { TextStyle::new(Face::Bold, 15.0) };
                    // Wait until the heading clears the footer, including descenders.
                    let y = rect.y + line.title_middle;
                    if y + NOTE_HEIGHT / 2.0 > LIST.bottom() {
                        break;
                    }
                    let right = rect.right() - (LABEL_X - rect.x);
                    if *major {
                        c.fill(rule(LABEL_X, rect.y, right), t.line);
                    }
                    text(c, LABEL_X, y, &fit(title, style, right - LABEL_X), style, t.fg);
                    let mut y = rect.y + line.note_top;
                    for note in &line.notes {
                        text(c, LABEL_X, y + NOTE_HEIGHT / 2.0, note, NOTE, t.muted);
                        y += NOTE_HEIGHT;
                    }
                }
                Row::Setting(setting) => row(c, t, view, i, rect, setting),
            }
        }
    });
    if let Some(thumb) = list.thumb() {
        let hover = matches!(view.hover, Some(Target::Scrollbar(_)));
        c.rounded(thumb, 2.0, if hover { t.muted } else { t.line_strong });
    }
}

fn row(c: &mut Canvas, t: &Theme, view: &SettingsView, i: usize, rect: Rect, setting: &Setting) {
    let selected = view.selected == i;
    if selected {
        c.surface(rect, 8.0, t.surface);
    }
    let y = rect.center().y;
    let control = control_rect(&setting.control, y);
    let label = label(setting, control);
    text(c, LABEL_X, y, &label.text, LABEL, t.fg);
    if let (Some(tag), Some(bounds)) = (&setting.tag, label.tag) {
        let (line, ink) = if tag.warn { (t.warn, t.warn) } else { (t.line_strong, t.muted) };
        c.outline(bounds, 5.0, 1.0, line);
        centred(c, bounds.inset(4.0), &tag.text, TAG, ink);
    }
    if let Some(dot) = label.dot {
        c.circle(dot, DOT_RADIUS, t.accent);
    }

    let hover = view.hover;
    let pressed = hover == Some(Target::Press(i));
    match &setting.control {
        Control::Stepper { value, index, count } => {
            let hover = match hover {
                Some(Target::Previous(n)) if n == i => -1,
                Some(Target::Next(n)) if n == i => 1,
                _ => 0,
            };
            let stepper = Stepper {
                value, pips: (*index, *count), previous: *index > 0, next: *index < count.saturating_sub(1),
                hover, selected,
            };
            widgets::stepper(c, t, control, &stepper);
        }
        Control::Switch(on) => {
            if hover == Some(Target::Switch(i)) {
                c.rounded(highlight(control), 16.0, t.hover);
            }
            widgets::switch(c, t, control, *on);
        }
        Control::Slider { value, fraction } => {
            if matches!(hover, Some(Target::Slider(n, _)) if n == i) {
                c.rounded(highlight(control), 7.0, t.hover);
            }
            widgets::slider(c, t, control, *fraction);
            let bounds = slider_value(control);
            let s = fit(value, VALUE, bounds.width);
            text(c, bounds.right() - measure(&s, VALUE), y, &s, VALUE, t.fg);
        }
        Control::Key { text, listening } => {
            let look = if *listening { ButtonLook::Listening } else { ButtonLook::Key };
            widgets::button(c, t, control, text, look, pressed, selected);
        }
        Control::Button(text) => widgets::button(c, t, control, text, ButtonLook::Plain, pressed, selected),
        Control::Fixed(value) => centred(c, control, value, VALUE, t.muted),
    }
}

fn card(c: &mut Canvas, t: &Theme, rect: Rect) {
    c.surface(rect, 10.0, t.panel);
    c.outline(rect, 10.0, 1.0, t.line);
}

/// Fireball: the live card at the foot of the rail: the frame rate, then the card's memory.
fn live(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let fps = view.fps.filter(|v| v.is_finite() && *v >= 0.0);
    if fps.is_none() && view.vram.is_none() {
        return;
    }
    c.surface(VRAM, 14.0, t.surface);
    c.outline(VRAM, 14.0, 1.0, t.line);
    let x = VRAM.x + 14.0;
    if let Some(fps) = fps {
        let number = TextStyle::new(Face::ItalicBlack, 34.0);
        let unit = TextStyle::new(Face::ItalicBold, 14.0);
        let digits = format!("{:.0}", fps.min(9999.0));
        let y = baseline(VRAM.y + 32.0, number);
        let advance = c.text(Point::new(x, y), &digits, number, t.fg);
        c.text(Point::new(x + advance + 6.0, y), "FPS", unit, t.accent);
    }
    if let Some(memory) = &view.vram {
        let gb = |bytes: u64| bytes as f64 / 1_073_741_824.0;
        let limit = memory.target.unwrap_or(memory.budget);
        let y = BAR.y - 13.0;
        text(c, x, y, "VRAM", NOTE, t.muted);
        let suffix = if limit == 0 { " GB".into() } else { format!(" / {:.1} GB", gb(limit)) };
        let end = BAR.right() - measure(&suffix, NOTE);
        text(c, end, y, &suffix, NOTE, t.muted);
        let bold = TextStyle::new(Face::SemiBold, NOTE.size);
        let used = format!("{:.1}", gb(memory.used));
        let colour = if limit > 0 && memory.used > limit { t.warn } else { t.fg };
        text(c, end - measure(&used, bold), y, &used, bold, colour);
        widgets::vram_bar(c, t, BAR, memory);
    }
}

fn info(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    let layout = InfoCard::new(view);
    card(c, t, layout.rect);
    let x = layout.rect.x + INSET;
    let mut y = layout.title_y + TITLE_HEIGHT / 2.0;
    for title in &layout.title {
        text(c, x, y, title, TITLE, t.fg);
        y += TITLE_HEIGHT;
    }
    y = layout.notice_y + NOTE_HEIGHT / 2.0;
    for line in &layout.notice {
        text(c, x, y, line, BODY, t.warn);
        y += NOTE_HEIGHT;
    }
    y = layout.about_y + NOTE_HEIGHT / 2.0;
    for line in &layout.about {
        text(c, x, y, line, BODY, t.muted);
        y += NOTE_HEIGHT;
    }
    y = layout.facts_y + NOTE_HEIGHT / 2.0;
    for (label, value) in view.info.facts.iter().take(layout.fact_count) {
        let label = fit(label, BODY, INNER / 2.0);
        let width = text(c, x, y, &label, BODY, t.muted);
        let style = TextStyle::new(Face::SemiBold, BODY.size);
        let value = fit(value, style, INNER - width - 14.0);
        text(c, x + INNER - measure(&value, style), y, &value, style, t.fg);
        y += FACT_HEIGHT;
    }
    if let Some(rect) = layout.reset {
        widgets::button(c, t, rect, RESET, ButtonLook::Plain, view.hover == Some(Target::Reset), false);
    }
}

fn footer(c: &mut Canvas, t: &Theme, view: &SettingsView) {
    c.surface(FOOT, 0.0, t.panel);
    c.fill(rule(FOOT.x, FOOT.y, FOOT.right()), t.line);
    let style = TextStyle::new(Face::SemiBold, 14.0);
    let y = FOOT.center().y;
    let version = fit(&format!("Fireball {}", view.version), style, 240.0);
    let left = EDGE + text(c, EDGE, y, &version, style, t.muted) + 22.0;
    let mut x = FOOT.right() - EDGE;
    for hint in view.hints.iter().rev() {
        let start = x - widgets::key_hint_width(hint);
        if start < left {
            break;
        }
        widgets::key_hint(c, t, Point::new(start, y), hint);
        x = start - 15.0;
    }
    if let Some(status) = &view.status {
        let s = fit(&status.text, style, (x - left - 7.0).max(0.0));
        text(c, left, y, &s, style, if status.problem { t.danger } else { t.fg });
    }
}
