//! The volume and brightness HUD: the pastel pill slider of quick settings, compact.
//!
//! A 228 x 38 floating glass pill (a quarter of the old 316 x 60 box's screen area) holds a
//! 172 x 26 track. The filled part uses the wallpaper's pastel accent, a 22 px frosted thumb sits
//! at its leading edge with a 12 px speaker or sun inside, and the percentage reads to the right. Pure CPU drawing into premultiplied BGRA, shared by the dock
//! (which shows it in a window) and the preview tool, so both show the same pixels.

use std::f32::consts::PI;

/// Logical size of the outer pill.
pub const WIDTH: f32 = 228.0;
pub const HEIGHT: f32 = 38.0;
/// Room around the pill for its shadow, logical pixels.
pub const PAD: f32 = 12.0;
/// The inner track: x, y, width, height from the pill's top-left.
pub const TRACK: (f32, f32, f32, f32) = (6.0, 6.0, 172.0, 26.0);
pub const THUMB: f32 = 22.0;
/// Edge of the glyph box inside the thumb, logical pixels (the glyph is drawn in a 16 px box).
pub const ICON: f32 = 12.0;
/// The percentage label: from x to x, centred vertically.
pub const LABEL: (f32, f32) = (184.0, 220.0);
/// Seconds the HUD stays up after the last change before it collapses on its own.
pub const AUTO_CLOSE_SECS: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    /// Speaker with 0 (muted) to 3 waves.
    Speaker {
        steps: u8,
        muted: bool,
    },
    Sun,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pill {
    /// 0 to 1.
    pub fraction: f32,
    pub glyph: Glyph,
    /// Pastel accent of the wallpaper.
    pub accent: [u8; 3],
}

impl Pill {
    #[must_use]
    pub fn percent(&self) -> u8 {
        (self.fraction.clamp(0.0, 1.0) * 100.0).round() as u8
    }
}

/// Speaker waves (0 to 3) for a volume in percent.
#[must_use]
pub fn speaker_steps(percent: u8) -> u8 {
    match percent {
        0 => 0,
        1..=33 => 1,
        34..=66 => 2,
        _ => 3,
    }
}

/// Pixel size of the picture at `scale`.
#[must_use]
pub fn size(scale: f32) -> (u32, u32) {
    (
        ((WIDTH + 2.0 * PAD) * scale).round() as u32,
        ((HEIGHT + 2.0 * PAD) * scale).round() as u32,
    )
}

/// Maps a pointer x (logical pixels from the picture's left edge) to a level, `None` outside the
/// pill's reach. The thumb centre follows the pointer, so its travel is the track minus one thumb.
#[must_use]
pub fn fraction_at(x: f32) -> f32 {
    let travel = TRACK.2 - TRACK.3;
    ((x - PAD - TRACK.0 - TRACK.3 / 2.0) / travel).clamp(0.0, 1.0)
}

/// Whether a point (logical pixels from the picture's top-left) is on the pill itself, not on the
/// transparent shadow margin around it. The window answers `HTCLIENT` inside and `HTTRANSPARENT`
/// outside, so the margin never swallows a click meant for the app behind.
#[must_use]
pub fn on_pill(x: f32, y: f32) -> bool {
    round_sd(
        x,
        y,
        PAD + WIDTH / 2.0,
        PAD + HEIGHT / 2.0,
        WIDTH,
        HEIGHT,
        HEIGHT / 2.0,
    ) <= 0.0
}

/// Whether a point (logical pixels from the picture's top-left) is on the track.
#[must_use]
pub fn on_track(x: f32, y: f32) -> bool {
    let (x, y) = (x - PAD, y - PAD);
    x >= TRACK.0 - 6.0
        && x <= TRACK.0 + TRACK.2 + 6.0
        && y >= TRACK.1 - 4.0
        && y <= TRACK.1 + TRACK.3 + 4.0
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn round_sd(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32, r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let qx = (x - cx).abs() - (w / 2.0 - r);
    let qy = (y - cy).abs() - (h / 2.0 - r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

fn seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - a.0) * abx + (py - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    ((px - a.0 - t * abx).powi(2) + (py - a.1 - t * aby).powi(2)).sqrt()
}

fn over(px: &mut [f32; 4], c: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    for (d, s) in px.iter_mut().zip(c) {
        *d = s * a + *d * (1.0 - a);
    }
    px[3] = a + px[3] * (1.0 - a);
}

fn rgb(c: [u8; 3]) -> [f32; 3] {
    [
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    ]
}

/// Icon coverage 0 to 1 at (u, v) in logical pixels from the icon's centre (16 px box).
fn icon(glyph: Glyph, u: f32, v: f32) -> f32 {
    match glyph {
        Glyph::Speaker { steps, muted } => {
            let u = u + 2.5;
            let body = round_sd(u, v, -4.0, 0.0, 3.6, 5.2, 0.8);
            let cone = {
                // A trapezoid from the body to the open end.
                let pts = [(-3.0, -2.6), (1.6, -6.0), (1.6, 6.0), (-3.0, 2.6)];
                let mut inside = false;
                for i in 0..4 {
                    let (a, b) = (pts[i], pts[(i + 1) % 4]);
                    if (a.1 > v) != (b.1 > v) && u < (b.0 - a.0) * (v - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                }
                if inside { 1.0 } else { 0.0 }
            };
            let mut out = smooth(0.5, -0.5, body).max(cone);
            let (du, dv) = (u - 2.0, v);
            let d = (du * du + dv * dv).sqrt();
            let shown = if muted { 0 } else { steps };
            for (i, r) in [3.4f32, 6.0, 8.6].into_iter().enumerate() {
                if du > 0.2 && dv.abs() < du * 1.25 {
                    let wave = smooth(1.2, 0.5, (d - r).abs());
                    out = out.max(wave * if (i as u8) < shown { 1.0 } else { 0.0 });
                }
            }
            if muted {
                let slash = smooth(
                    1.1,
                    0.5,
                    seg(u, v, (4.5, -3.5), (9.0, 3.5)).min(seg(u, v, (4.5, 3.5), (9.0, -3.5))),
                );
                out = out.max(slash);
            }
            out
        }
        Glyph::Sun => {
            let d = (u * u + v * v).sqrt();
            let mut out = smooth(3.9, 3.2, d);
            if (5.4..=7.8).contains(&d) {
                let a = v.atan2(u);
                let step = PI / 4.0;
                let diff = a - (a / step).round() * step;
                out = out.max(smooth(1.0, 0.45, (d * diff.sin()).abs()));
            }
            out
        }
    }
}

/// 7 x 12 digit strokes; the same shapes as the older HUD so the number looks familiar.
fn arc(cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let steps = (((to - from).abs() / 15.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

fn digit(c: char) -> Vec<Vec<(f32, f32)>> {
    let mut two = arc(3.5, 3.5, 3.3, 3.3, 180.0, 395.0);
    two.extend([(0.3, 12.0), (7.0, 12.0)]);
    let mut five = vec![(6.3, 0.6), (1.2, 0.6), (1.0, 5.2)];
    five.extend(arc(3.5, 8.2, 3.5, 3.7, 235.0, 520.0));
    let six = || {
        vec![
            arc(7.0, 8.2, 6.8, 7.4, 180.0, 258.0),
            arc(3.5, 8.2, 3.5, 3.8, 0.0, 360.0),
        ]
    };
    match c {
        '0' => vec![arc(3.5, 6.0, 3.5, 6.0, 0.0, 360.0)],
        '1' => vec![vec![(1.2, 2.8), (4.2, 0.6), (4.2, 12.0)]],
        '2' => vec![two],
        '3' => vec![
            arc(3.4, 3.1, 3.0, 3.1, 210.0, 450.0),
            arc(3.4, 8.8, 3.4, 3.2, 270.0, 510.0),
        ],
        '4' => vec![vec![(5.0, 12.0), (5.0, 0.5), (0.3, 8.3), (7.0, 8.3)]],
        '5' => vec![five],
        '6' => six(),
        '7' => vec![vec![(0.4, 0.6), (6.8, 0.6), (2.8, 12.0)]],
        '8' => vec![
            arc(3.5, 3.2, 3.0, 3.0, 0.0, 360.0),
            arc(3.5, 8.6, 3.5, 3.4, 0.0, 360.0),
        ],
        '9' => six()
            .into_iter()
            .map(|p| p.into_iter().map(|(x, y)| (7.0 - x, 12.0 - y)).collect())
            .collect(),
        // The percent sign: two rings and a slash.
        _ => vec![
            arc(1.9, 2.4, 1.7, 1.9, 0.0, 360.0),
            arc(9.0, 9.8, 1.7, 1.9, 0.0, 360.0),
            vec![(9.6, 0.6), (1.3, 11.6)],
        ],
    }
}

/// Coverage of `text` ("48%") drawn right-aligned into [x0, x1] centred on `cy`, at (x, y).
fn label(text: &str, x: f32, y: f32, cy: f32) -> f32 {
    const SCALE: f32 = 0.8;
    const ADVANCE: f32 = 9.6;
    const PCT_ADVANCE: f32 = 12.4;
    let glyphs: Vec<(char, f32)> = text
        .chars()
        .map(|c| (c, if c == '%' { PCT_ADVANCE } else { ADVANCE }))
        .collect();
    let width: f32 = glyphs.iter().map(|g| g.1).sum::<f32>() * SCALE;
    let left = (LABEL.0 + LABEL.1) / 2.0 - width / 2.0;
    let mut pen = left;
    let top = cy - 6.0 * SCALE;
    let mut out = 0.0f32;
    for (c, advance) in glyphs {
        let (lx, ly) = ((x - pen) / SCALE, (y - top) / SCALE);
        if (-2.0..advance + 1.0).contains(&lx) && (-2.0..14.0).contains(&ly) {
            let near = digit(c)
                .iter()
                .flat_map(|p| p.windows(2))
                .map(|w| seg(lx, ly, w[0], w[1]))
                .fold(f32::MAX, f32::min);
            out = out.max(smooth(0.95, 0.55, near * SCALE / 0.9));
        }
        pen += advance * SCALE;
    }
    out
}

fn sample(p: &Pill, x: f32, y: f32) -> [f32; 4] {
    let mut px = [0.0f32; 4];
    let (ox, oy) = (PAD, PAD);
    let (cx, cy) = (ox + WIDTH / 2.0, oy + HEIGHT / 2.0);
    let sd = round_sd(x, y, cx, cy, WIDTH, HEIGHT, HEIGHT / 2.0);
    let shadow = round_sd(x, y - 3.0, cx, cy, WIDTH, HEIGHT, HEIGHT / 2.0);
    over(&mut px, [0.0, 0.0, 0.0], 0.34 * smooth(9.0, -2.0, shadow));
    let inside = smooth(0.6, -0.6, sd);
    if inside <= 0.0 {
        return px;
    }
    // Outer glass rgba(28, 22, 30, 0.84) and a hairline border rgba(255, 255, 255, 0.14).
    over(&mut px, rgb([28, 22, 30]), 0.84 * inside);
    over(
        &mut px,
        [1.0, 1.0, 1.0],
        0.14 * smooth(1.6, 0.6, -sd) * smooth(-0.6, 0.2, -sd),
    );

    // Track rgba(18, 14, 22, 0.68).
    let (tx, ty, tw, th) = TRACK;
    let (tcx, tcy) = (ox + tx + tw / 2.0, oy + ty + th / 2.0);
    let tsd = round_sd(x, y, tcx, tcy, tw, th, th / 2.0);
    let track = smooth(0.6, -0.6, tsd);
    over(&mut px, rgb([18, 14, 22]), 0.68 * track);

    let f = p.fraction.clamp(0.0, 1.0);
    let thumb_x = ox + tx + th / 2.0 + (tw - th) * f;
    // Fill: the track clipped to the thumb's right edge.
    let edge = thumb_x + THUMB / 2.0 + 3.0;
    let muted = matches!(p.glyph, Glyph::Speaker { muted: true, .. });
    let accent = if muted {
        let a = rgb(p.accent);
        [a[0] * 0.5 + 0.28, a[1] * 0.5 + 0.28, a[2] * 0.5 + 0.28]
    } else {
        rgb(p.accent)
    };
    let clip = smooth(edge + 0.5, edge - 0.5, x);
    over(&mut px, accent, track * clip);
    // Frosted thumb with the glyph in dark ink.
    let td = ((x - thumb_x).powi(2) + (y - tcy).powi(2)).sqrt();
    let thumb = smooth(THUMB / 2.0 + 0.6, THUMB / 2.0 - 0.6, td);
    over(
        &mut px,
        [0.0, 0.0, 0.0],
        0.14 * smooth(
            THUMB / 2.0 + 3.0,
            THUMB / 2.0 - 1.5,
            ((x - thumb_x).powi(2) + (y - tcy - 1.5).powi(2)).sqrt(),
        ) * track,
    );
    over(&mut px, [1.0, 1.0, 1.0], 0.38 * thumb);
    over(
        &mut px,
        [1.0, 1.0, 1.0],
        0.55 * smooth(1.6, 0.6, (THUMB / 2.0 - td).abs() + 0.3)
            * thumb.max(smooth(THUMB / 2.0 + 1.2, THUMB / 2.0, td)),
    );
    let ink = rgb([0x1e, 0x15, 0x1a]);
    over(
        &mut px,
        ink,
        icon(
            p.glyph,
            (x - thumb_x) * 16.0 / ICON,
            (y - tcy) * 16.0 / ICON,
        ) * 0.95
            * thumb,
    );
    // The percentage.
    let text = format!("{}%", p.percent());
    over(&mut px, rgb([244, 240, 245]), label(&text, x, y, cy) * 0.97);
    px
}

/// The finished picture: premultiplied BGRA, top-to-bottom rows; [`size`] pixels.
#[must_use]
pub fn paint(pill: &Pill, scale: f32) -> (u32, u32, Vec<u8>) {
    let s = scale.max(0.5);
    let (w, h) = size(s);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    const N: u32 = 3;
    for py in 0..h {
        for pxl in 0..w {
            let mut sum = [0.0f32; 4];
            for sy in 0..N {
                for sx in 0..N {
                    let c = sample(
                        pill,
                        (pxl as f32 + (sx as f32 + 0.5) / N as f32) / s,
                        (py as f32 + (sy as f32 + 0.5) / N as f32) / s,
                    );
                    for (a, b) in sum.iter_mut().zip(c) {
                        *a += b;
                    }
                }
            }
            let n = (N * N) as f32;
            for c in [2, 1, 0, 3] {
                out.push((sum[c] / n * 255.0).clamp(0.0, 255.0).round() as u8);
            }
        }
    }
    (w, h, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAKURA: [u8; 3] = [0xe2, 0xc1, 0xcd];

    fn pill(f: f32) -> Pill {
        Pill {
            fraction: f,
            glyph: Glyph::Speaker {
                steps: 2,
                muted: false,
            },
            accent: SAKURA,
        }
    }

    fn at(img: &(u32, u32, Vec<u8>), x: f32, y: f32) -> [u8; 4] {
        let i = ((y as u32 * img.0 + x as u32) * 4) as usize;
        [img.2[i + 2], img.2[i + 1], img.2[i], img.2[i + 3]]
    }

    #[test]
    fn geometry_is_the_documented_pill() {
        assert_eq!((WIDTH, HEIGHT), (228.0, 38.0));
        assert_eq!(TRACK, (6.0, 6.0, 172.0, 26.0));
        assert_eq!(THUMB, 22.0);
        assert_eq!(size(1.0), (252, 62));
    }

    #[test]
    fn the_fill_uses_the_wallpaper_accent_not_blue() {
        let img = paint(&pill(0.8), 1.0);
        // Inside the filled part, left of the thumb.
        let c = at(&img, PAD + 6.0 + 50.0, PAD + 19.0);
        assert!(c[0] > c[2], "pink, not blue: {c:?}");
        assert!(c[3] > 200);
    }

    #[test]
    fn the_unfilled_part_is_the_dark_track() {
        let img = paint(&pill(0.2), 1.0);
        let c = at(&img, PAD + 6.0 + 150.0, PAD + 19.0);
        assert!(c[0] < 60 && c[3] > 150, "{c:?}");
    }

    #[test]
    fn the_corner_is_clear_and_the_thumb_is_frosted() {
        let img = paint(&pill(0.5), 1.0);
        assert!(at(&img, 1.0, 1.0)[3] < 3);
        let thumb_x = PAD + 6.0 + 13.0 + 146.0 * 0.5;
        let c = at(&img, thumb_x + 4.0, PAD + 19.0 - 7.0);
        // Frosted: lighter than the accent fill beside it.
        assert!(c[1] > 190, "{c:?}");
    }

    #[test]
    fn pointer_maps_to_the_level() {
        assert_eq!(fraction_at(0.0), 0.0);
        assert_eq!(fraction_at(1000.0), 1.0);
        let mid = fraction_at(PAD + 6.0 + 13.0 + 73.0);
        assert!((mid - 0.5).abs() < 0.01);
        assert!(on_track(PAD + 100.0, PAD + 19.0));
        assert!(!on_track(PAD + 215.0, PAD + 19.0));
    }

    #[test]
    fn the_pill_is_compact() {
        assert!(WIDTH * HEIGHT < 316.0 * 60.0 * 0.5);
        assert_eq!((WIDTH, HEIGHT), (228.0, 38.0));
        // Hit-testing: solid on the pill, clear on the shadow margin and the corners.
        assert!(on_pill(PAD + WIDTH / 2.0, PAD + HEIGHT / 2.0));
        assert!(!on_pill(1.0, 1.0));
        assert!(!on_pill(PAD + 2.0, PAD + 2.0));
        assert!(!on_pill(PAD + WIDTH / 2.0, PAD + HEIGHT + 8.0));
    }

    #[test]
    fn the_number_is_drawn_to_the_right_of_the_track() {
        let a = paint(
            &Pill {
                fraction: 0.5,
                ..pill(0.5)
            },
            2.0,
        );
        let b = paint(
            &Pill {
                fraction: 0.48,
                ..pill(0.48)
            },
            2.0,
        );
        // The label area differs between 50% and 48%.
        let mut differs = 0;
        for y in 44..80 {
            for x in 390..466 {
                if at(&a, x as f32, y as f32) != at(&b, x as f32, y as f32) {
                    differs += 1;
                }
            }
        }
        assert!(differs > 10);
    }

    #[test]
    fn speaker_waves_follow_the_level() {
        assert_eq!(speaker_steps(0), 0);
        assert_eq!(speaker_steps(48), 2);
        assert_eq!(speaker_steps(100), 3);
    }
}
