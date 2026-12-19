use super::PerfView;
use super::draw::left;
use crate::text::{Face, TextStyle};
use crate::{Canvas, Point, Rect, Rgb, Theme};

const STYLE: TextStyle = TextStyle::new(Face::SemiBold, 10.5);
/// Target spacing between pooled graph samples (in virtual pixels).
/// Averaging ~200 ms of frames per bucket keeps steady gameplay smooth and flat
/// while genuine spikes still surface above the threshold.
const BUCKET_PX: f32 = 4.5;

fn spike_color(t: &Theme) -> Rgb {
    // Similar brightness can still mean distinct hues. Compare RGB distance
    // so Vice's pink and red give way to amber, even with palette overrides.
    let distinct = |a: Rgb, b: Rgb| {
        a.0.into_iter().zip(b.0)
            .map(|(a, b)| i32::from(a.abs_diff(b)).pow(2)).sum::<i32>() >= 64 * 64
    };
    [t.danger, t.warn].into_iter().find(|&c| distinct(c, t.accent) && distinct(c, t.panel)).unwrap_or(t.fg)
}

fn trace(frames: &[f32], width: f32) -> (Vec<f32>, f32) {
    let mut samples: Vec<_> = frames.iter().copied().filter(|v| v.is_finite() && *v >= 0.0).collect();
    let n = samples.len();
    if n == 0 {
        return (samples, 30.0);
    }
    // Pooling maxima biases the median upwards, so use the raw frames first.
    let mut sorted = samples.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let median = sorted[n / 2] / 2.0 + sorted[(n - 1) / 2] / 2.0;
    let threshold = 30.0_f32.max(1.5 * median);
    let buckets = ((width / BUCKET_PX).round() as usize).clamp(24, 64);
    if n > buckets {
        for i in 0..buckets {
            let bucket = &samples[i * n / buckets..(i + 1) * n / buckets];
            let max = bucket.iter().copied().fold(0.0, f32::max);
            samples[i] = if max > threshold {
                max
            } else {
                (bucket.iter().map(|&v| f64::from(v)).sum::<f64>() / bucket.len() as f64) as f32
            };
        }
        samples.truncate(buckets);
    }
    (samples, threshold)
}

struct Spike {
    first: usize,
    last: usize,
}

fn peaks(samples: &[f32], threshold: f32) -> Vec<Spike> {
    let mut spikes = Vec::new();
    let mut i = 0;
    while i < samples.len() {
        if samples[i] > threshold {
            let first = i;
            while i + 1 < samples.len() && samples[i + 1] > threshold {
                i += 1;
            }
            spikes.push(Spike { first, last: i });
        }
        i += 1;
    }
    spikes
}

#[cfg(test)]
fn cap(points: &[Point], spike: &Spike, base: f32) -> Vec<Point> {
    let crossing = |a: Point, b: Point| {
        // Subpixel differences can round to the same screen coordinate.
        let fraction = if a.y == b.y { 0.5 } else { (base - a.y) / (b.y - a.y) };
        Point::new(a.x + (b.x - a.x) * fraction, base)
    };
    let mut path = Vec::with_capacity(spike.last - spike.first + 5);
    if spike.first > 0 {
        path.push(crossing(points[spike.first - 1], points[spike.first]));
    }
    path.extend_from_slice(&points[spike.first..=spike.last]);
    if spike.last + 1 < points.len() {
        path.push(crossing(points[spike.last], points[spike.last + 1]));
    }
    path
}

/// Fireball: hitches among the frames, as the graph marks them: runs of frames over the
/// threshold, each counted once.
pub(super) fn spikes(frames: &[f32]) -> usize {
    let (samples, threshold) = trace(frames, f32::INFINITY);
    peaks(&samples, threshold).len()
}

/// Fireball: the frames' times in a rounded well: an ember line over a soft fill, and a dot
/// on the highest frame of each hitch.
pub(super) fn spark(c: &mut Canvas, t: &Theme, r: Rect, view: &PerfView) {
    const DOT: f32 = 3.2;
    const GLOW: f32 = 6.5;
    c.surface(r, 12.0, t.panel);
    // The full card keeps its axis labels in a gutter at the left, clear of the trace.
    let gutter = if view.full.is_some() { crate::text::measure("60 fps", STYLE) + 8.0 } else { 0.0 };
    let plot = Rect::new(r.x + 8.0 + gutter, r.y + 9.0, r.width - 16.0 - gutter, r.height - 15.0);
    let (samples, threshold) = trace(&view.frames_ms, plot.width);
    let longest = samples.iter().copied().fold(0.0, f32::max);
    // Keep ordinary frames readable even when a loading stall hits the ceiling.
    let top = (f64::from(longest) * 1.1).clamp(46.0, 100.0);
    let y = |v: f32| (plot.bottom() - (f64::from(v) / top) as f32 * plot.height).clamp(plot.y, plot.bottom());
    if view.full.is_some() {
        for (time, label) in [(16.7, "60 fps"), (33.3, "30 fps")] {
            let y = y(time);
            c.fill(Rect::new(plot.x, y - 0.5, plot.width, 1.0), t.line);
            left(c, r.x + 8.0, y, label, STYLE, t.subtle);
        }
    }
    if samples.len() < 2 {
        return;
    }
    let points: Vec<_> = samples.iter().enumerate().map(|(i, &v)| {
        Point::new(plot.x + i as f32 / (samples.len() - 1) as f32 * plot.width, y(v))
    }).collect();
    c.clipped(plot, |c| {
        let mut fill = points.clone();
        fill.push(Point::new(plot.right(), plot.bottom()));
        fill.push(Point::new(plot.x, plot.bottom()));
        c.polygon(&fill, t.panel.mix(t.accent, 0.18));
        c.line(&points, 1.8, t.accent);
    });
    let color = spike_color(t);
    for spike in peaks(&samples, threshold) {
        let highest = (spike.first..=spike.last)
            .max_by(|&a, &b| samples[a].total_cmp(&samples[b])).unwrap_or(spike.first);
        let at = Point::new(points[highest].x, points[highest].y.max(plot.y + DOT));
        c.circle(at, GLOW, t.panel.mix(color, 0.35));
        c.circle(at, DOT, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spikes_contrast_with_preset_and_custom_accents() {
        for preset in ["ember", "obsidian", "paper", "vice", "ocean", "leonida", "zinc", "chalk", "ink"] {
            let t = Theme::parse(preset);
            let expected = if matches!(preset, "vice" | "ink") { t.warn } else { t.danger };
            assert_eq!(spike_color(&t), expected, "{preset}");
        }
        let custom = Theme::parse("ocean;danger=#18e0cf;warn=#18e0d0");
        assert_eq!(spike_color(&custom), custom.fg);
        let custom = Theme::parse("ocean;danger=#0b1b29");
        assert_eq!(spike_color(&custom), custom.warn);
    }

    #[test]
    fn edge_spikes_get_whole_dots_inside_the_well_in_both_sizes() {
        let mut view = PerfView { frames_ms: vec![16.0; 480], ..Default::default() };
        view.frames_ms[0] = 41.7;
        view.frames_ms[479] = 41.7;
        let theme = &Theme::EMBER;
        for full in [false, true] {
            view.full = full.then(Box::default);
            let rect = Rect::new(16.0, 10.0, 256.0, 84.0);
            let mut canvas = Canvas::new(crate::Size::new(288.0, 104.0), 1.0, theme.bg);
            spark(&mut canvas, theme, rect, &view);
            let picture = canvas.finish(0.0);
            let dot = theme.danger.0;
            let rows = |x: std::ops::Range<usize>| picture.pixels.chunks_exact(288)
                .filter(|row| row[x.clone()].contains(&dot)).count();
            // Both dots are drawn whole, and nothing spills past the well.
            let first = if full { 20 + (crate::text::measure("60 fps", STYLE) + 8.0) as usize } else { 20 };
            assert!(rows(first..first + 12) >= 5 && rows(258..268) >= 5);
            assert_eq!(rows(0..16) + rows(272..288), 0);
        }
    }

    #[test]
    fn pooling_smooths_normal_jitter_while_preserving_hitches_and_raw_median() {
        let mut frames = [8.0; 960];
        for i in (0..frames.len()).step_by(4) {
            frames[i] = 24.0;
        }
        frames[0] = 41.7;
        frames[302] = 31.0;
        frames[959] = 37.0;
        let (samples, threshold) = trace(&frames, 280.0);
        let expected_buckets = ((280.0 / BUCKET_PX).round() as usize).clamp(24, 64);
        assert_eq!(samples.len(), expected_buckets);
        assert_eq!(threshold, 30.0);
        assert_eq!(samples[0], 41.7);
        assert_eq!(samples[expected_buckets - 1], 37.0);
        assert!(samples.contains(&31.0));
        // Non-spike buckets average the 8/8/8/24 jitter smoothly to ~12 ms instead of 24 ms sawtooth.
        assert!((samples[5] - 12.0).abs() < 1.5, "got {}", samples[5]);
        assert_eq!(peaks(&samples, threshold).len(), 3);
        assert_eq!(trace(&[20.0, 30.0, 25.0, 40.0], 4.0).1, 41.25);
    }

    #[test]
    fn caps_interpolate_both_slopes_and_stop_at_plot_edges() {
        let samples = [40.0, 20.0, 50.0, 10.0, 30.0, 40.0, 45.0, 35.0, 20.0, 40.0];
        let points: Vec<_> = samples.iter().enumerate().map(|(i, v)| Point::new(i as f32 * 12.0, 50.0 - v)).collect();
        let spikes = peaks(&samples, 30.0);
        assert_eq!(spikes.len(), 4);
        assert_eq!(cap(&points, &spikes[0], 20.0), [points[0], Point::new(6.0, 20.0)]);
        assert_eq!(cap(&points, &spikes[1], 20.0), [Point::new(16.0, 20.0), points[2], Point::new(30.0, 20.0)]);
        assert_eq!(cap(&points, &spikes[2], 20.0), [
            points[4], points[5], points[6], points[7], Point::new(88.0, 20.0),
        ]);
        assert_eq!(cap(&points, &spikes[3], 20.0), [Point::new(102.0, 20.0), points[9]]);
    }

    #[test]
    fn a_frame_exactly_at_the_relative_threshold_is_not_a_spike() {
        let mut samples = [28.0; 120];
        samples[1] = 42.0;
        assert!(peaks(&samples, trace(&samples, 280.0).1).is_empty());
    }

    #[test]
    fn stall_reaches_the_ceiling_without_flattening_normal_frames() {
        let mut view = PerfView { frames_ms: vec![16.0; 277], ..Default::default() };
        view.frames_ms[138] = 500.0;
        let theme = &Theme::EMBER;
        let rect = Rect::new(0.0, 0.0, 281.0, 100.0);
        let mut canvas = Canvas::new(crate::Size::new(rect.width, rect.height), 1.0, theme.bg);
        spark(&mut canvas, theme, rect, &view);
        let picture = canvas.finish(0.0);
        // The stall's dot sits at the top of the plot; ordinary frames keep their height.
        let top = picture.pixels.chunks_exact(281).skip(9).take(8);
        assert!(top.clone().any(|row| row[125..156].contains(&theme.danger.0)));
        assert!(top.clone().all(|row| row[20..110].iter().all(|&p| p == theme.panel.0)));
        let trace = picture.pixels.chunks_exact(281).position(|row| row[60] == theme.accent.0).unwrap();
        assert!((50..90).contains(&trace), "trace at {trace}");
    }
}
