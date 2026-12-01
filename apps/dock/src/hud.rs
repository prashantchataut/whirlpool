//! HUDs for volume, brightness, Wi-Fi and Bluetooth.
//!
//! A floating dark-glass pill appears above the work area, holds for a moment and fades. Volume
//! and brightness draw the adaptive pill from Quick Settings: a fat rounded track filled with
//! the active wallpaper's pastel accent, a frosted circular thumb carrying the speaker or sun
//! glyph, and a tabular percentage on the right. Wi-Fi shows the four signal steps, Bluetooth a
//! switch.
//!
//! The volume and brightness pills are interactive: clicking or dragging the inner track sets
//! the level, and the window stays click-through everywhere else. The pills never take focus and
//! are created topmost, so they appear over full-screen apps.
//!
//! Cost: nothing while it is away. A handful of small bitmaps are drawn when it
//! appears and again when the value changes while it is still up, the
//! compositor runs every keyframe, and the window is destroyed
//! when it is done. The dock only checks, every 60 ms of those two seconds,
//! whether it has finished.

use std::{
    f32::consts::PI,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use whirlpool_shell::icons::IconImage;
use windows::{
    UI::Composition::{CompositionInsetClip, ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, WinRT::Composition::ICompositorDesktopInterop},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, RegisterClassW,
            ReleaseCapture, SetCapture, SetWindowPos, ShowWindow, SW_SHOWNOACTIVATE,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{HSTRING, Interface, h, w},
};
use windows_numerics::Vector3;

use whirlpool_core::tokens;

use crate::{
    charge::{Rgba, ease_out, scalar, smooth, sprite, to_image, uniform, vector},
    gfx::Gfx,
};

/// Seconds the pill stays fully visible after the last change.
const HOLD: f32 = 1.7;
/// Seconds of the fade that follows.
const FADE: f32 = 0.35;
/// Seconds the fill takes to reach a new level.
const GLIDE: f32 = 0.26;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Volume {
        percent: u8,
        muted: bool,
    },
    Brightness {
        percent: u8,
    },
    /// Signal steps 1 to 4; 0 is offline.
    Wifi {
        bars: u8,
    },
    Bluetooth {
        on: bool,
    },
}

impl Kind {
    /// 0 to 1 for the kinds that have a slider.
    fn fraction(self) -> Option<f32> {
        match self {
            Self::Volume { percent, .. } | Self::Brightness { percent } => {
                Some(f32::from(percent.min(100)) / 100.0)
            }
            _ => None,
        }
    }

    fn percent(self) -> u8 {
        match self {
            Self::Volume { percent, .. } | Self::Brightness { percent } => percent.min(100),
            _ => 0,
        }
    }

    fn muted(self) -> bool {
        matches!(self, Self::Volume { muted: true, .. })
    }

    /// Same pill shape and size, so the window can stay and only the picture changes.
    fn same_layout(self, other: Self) -> bool {
        self.fraction().is_some() == other.fraction().is_some()
    }
}

/// Speaker steps (0 to 3) for a volume in percent.
pub fn speaker_steps(percent: u8) -> u8 {
    match percent {
        0 => 0,
        1..=33 => 1,
        34..=66 => 2,
        _ => 3,
    }
}

/// Pixel sizes of one HUD at one scale.
#[derive(Clone, Copy)]
struct Geometry {
    s: f32,
    /// Bitmap (and window) size, shadow margin included.
    width: f32,
    height: f32,
    pad: f32,
    /// Outer pill size.
    pill_w: f32,
    pill_h: f32,
    /// Inner fat track bounds (slider kinds only).
    inner_x: f32,
    inner_y: f32,
    inner_w: f32,
    inner_h: f32,
    thumb_d: f32,
    /// Thumb travel in pixels from `f = 0` to `f = 1`.
    travel: f32,
    slider: bool,
}

impl Geometry {
    fn new(kind: Kind, scale: f32) -> Self {
        let slider = kind.fraction().is_some();
        let s = scale;
        // Room around the pill for its shadow only.
        let pad = 14.0 * s;
        let (pill_w, pill_h) = if slider {
            (tokens::HUD_PILL.width * s, tokens::HUD_PILL.height * s)
        } else {
            (tokens::HUD_SMALL_PILL.0 * s, tokens::HUD_SMALL_PILL.1 * s)
        };
        let inner_x = pad + 10.0 * s;
        let inner_y = pad + 8.0 * s;
        let inner_w = 248.0 * s;
        let inner_h = 44.0 * s;
        let thumb_d = 38.0 * s;
        let travel = (inner_w - 6.0 * s - thumb_d).max(1.0);
        Self {
            s,
            width: (pill_w + 2.0 * pad).round(),
            height: (pill_h + 2.0 * pad).round(),
            pad,
            pill_w,
            pill_h,
            inner_x,
            inner_y,
            inner_w,
            inner_h,
            thumb_d,
            travel,
            slider,
        }
    }

    fn cy(self) -> f32 {
        self.height / 2.0
    }

    /// Centre of the 38 px thumb at `f` (0..=1), in bitmap pixels.
    fn thumb_cx(self, f: f32) -> f32 {
        self.inner_x + 3.0 * self.s + self.thumb_d / 2.0 + self.travel * f
    }

    fn thumb_cy(self) -> f32 {
        self.inner_y + self.inner_h / 2.0
    }

    /// Centre of the 16 px glyph in the small (Wi-Fi / Bluetooth) pills.
    fn icon_x(self) -> f32 {
        self.pad + 14.0 * self.s + tokens::HUD_ICON * self.s / 2.0
    }

    fn num_w(self) -> f32 {
        46.0 * self.s
    }

    fn num_h(self) -> f32 {
        18.0 * self.s
    }

    fn num_x(self) -> f32 {
        self.pad + self.pill_w - 11.0 * self.s - self.num_w()
    }
}

/* -------------------------------------------------------------- Drawing */

/// The wallpaper-adaptive pastel for the slider fill: the dominant colour washed
/// toward white, the same recipe Quick Settings uses. Falls back to the Sakura
/// Serenity dusty blush (`#E2C1CD`) when no wallpaper can be read.
pub(crate) fn accent() -> [f32; 3] {
    static ACCENT: std::sync::OnceLock<[f32; 3]> = std::sync::OnceLock::new();
    *ACCENT.get_or_init(|| {
        let read = || {
            let image = whirlpool_shell::imagery::wallpaper_preview(0)?;
            let profile = whirlpool_core::tint::profile_from_bgra(
                image.width as usize,
                image.height as usize,
                &image.bgra,
            )?;
            let vivid = profile.vivid.unwrap_or(profile.average);
            let pastel = whirlpool_core::tint::mix(vivid, [255, 255, 255], 0.58);
            Some([
                f32::from(pastel[0]) / 255.0,
                f32::from(pastel[1]) / 255.0,
                f32::from(pastel[2]) / 255.0,
            ])
        };
        read().unwrap_or([226.0 / 255.0, 193.0 / 255.0, 205.0 / 255.0])
    })
}
const MUTED: [f32; 3] = [0.55, 0.52, 0.56];
/// Dark ink drawn inside the frosted thumb (`#1E151A`).
const INK: [f32; 3] = [30.0 / 255.0, 21.0 / 255.0, 26.0 / 255.0];
/// Adaptive dark glass: `rgba(28, 22, 30, 0.84)`.
const GLASS_PILL: [f32; 3] = [28.0 / 255.0, 22.0 / 255.0, 30.0 / 255.0];
const GLASS_PILL_A: f32 = 0.84;
/// Inner fat track: `rgba(18, 14, 22, 0.68)`.
const TRACK: [f32; 3] = [18.0 / 255.0, 14.0 / 255.0, 22.0 / 255.0];
const TRACK_A: f32 = 0.68;
/// Frosted thumb fill: `rgba(255, 255, 255, 0.38)`.
const THUMB_A: f32 = 0.38;

/// Signed distance to a pill (a rectangle with fully rounded ends) centred at
/// (`cx`, `cy`); negative inside.
fn pill_sd(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32) -> f32 {
    let r = h / 2.0;
    let qx = (x - cx).abs() - (w / 2.0 - r);
    let dy = y - cy;
    if qx > 0.0 {
        (qx * qx + dy * dy).sqrt() - r
    } else {
        dy.abs() - r
    }
}

fn seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - a.0) * abx + (py - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.0 + t * abx, a.1 + t * aby);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn in_convex(u: f32, v: f32, points: &[(f32, f32)]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let cross = (b.0 - a.0) * (v - a.1) - (b.1 - a.1) * (u - a.0);
        if cross != 0.0 {
            if sign == 0.0 {
                sign = cross.signum();
            } else if sign != cross.signum() {
                return false;
            }
        }
    }
    true
}

/// A ring segment: distance from the centre between `r - t` and `r + t`.
fn ring(u: f32, v: f32, centre: (f32, f32), r: f32, t: f32) -> bool {
    ((u - centre.0).powi(2) + (v - centre.1).powi(2)).sqrt() > r - t
        && ((u - centre.0).powi(2) + (v - centre.1).powi(2)).sqrt() < r + t
}

/// Icon coverage (0 or 1; the supersampling softens it) at (`u`, `v`) in logical
/// pixels from the icon's centre, as (bright part, dim part).
fn icon(kind: Kind, u: f32, v: f32) -> (bool, bool) {
    match kind {
        Kind::Volume { percent, muted } => {
            let (u, v) = (u + 3.0, v);
            let body = (-9.0..=-5.0).contains(&u) && (-3.2..=3.2).contains(&v);
            let cone = in_convex(u, v, &[(-5.5, -3.2), (0.5, -8.0), (0.5, 8.0), (-5.5, 3.2)]);
            let mut bright = body || cone;
            let mut dim = false;
            let steps = if muted { 0 } else { speaker_steps(percent) };
            let (du, dv) = (u - 1.0, v);
            for (index, radius) in [5.2f32, 9.2, 13.2].into_iter().enumerate() {
                if du > 0.0 && dv.abs() <= du * 1.15 && ring(u, v, (1.0, 0.0), radius, 1.0) {
                    if (index as u8) < steps {
                        bright = true;
                    } else if !muted {
                        dim = true;
                    }
                }
            }
            if muted {
                let cross = seg_dist(u, v, (6.0, -4.5), (13.0, 4.5)).min(seg_dist(
                    u,
                    v,
                    (6.0, 4.5),
                    (13.0, -4.5),
                ));
                bright |= cross < 1.0;
            }
            (bright, dim)
        }
        Kind::Brightness { percent } => {
            let d = (u * u + v * v).sqrt();
            let disc = 3.0 + 2.4 * f32::from(percent.min(100)) / 100.0;
            let mut bright = d < disc;
            if (7.0..=10.5).contains(&d) {
                let a = v.atan2(u);
                let step = PI / 4.0;
                let diff = a - (a / step).round() * step;
                bright |= (d * diff.sin()).abs() < 0.95;
            }
            (bright, false)
        }
        Kind::Wifi { bars } => {
            let (u, v) = (u, v - 7.0);
            let lit = |index: u8| bars > index;
            let mut bright = false;
            let mut dim = false;
            if (u * u + v * v).sqrt() < 1.8 {
                if bars >= 1 {
                    bright = true;
                } else {
                    dim = true;
                }
            }
            for (index, radius) in [4.6f32, 8.6, 12.6].into_iter().enumerate() {
                if -v > u.abs() && ring(u, v, (0.0, 0.0), radius, 1.05) {
                    if lit(index as u8 + 1) {
                        bright = true;
                    } else {
                        dim = true;
                    }
                }
            }
            if bars == 0 {
                bright = false;
                dim |= seg_dist(u, v + 7.0, (-9.0, -9.0), (9.0, 9.0)) < 1.0;
            }
            (bright, dim)
        }
        Kind::Bluetooth { on } => {
            let lines = [
                ((-5.0, -5.0), (5.0, 5.0)),
                ((5.0, 5.0), (0.0, 10.0)),
                ((0.0, 10.0), (0.0, -10.0)),
                ((0.0, -10.0), (5.0, -5.0)),
                ((5.0, -5.0), (-5.0, 5.0)),
            ];
            let mut hit = lines.iter().any(|&(a, b)| seg_dist(u, v, a, b) < 1.0);
            if !on {
                hit |= seg_dist(u, v, (-9.0, -9.0), (9.0, 9.0)) < 1.0;
            }
            if on { (hit, false) } else { (false, hit) }
        }
    }
}

fn over(out: &mut [f32; 4], colour: [f32; 3], alpha: f32) {
    for channel in 0..3 {
        out[channel] = colour[channel] * alpha + out[channel] * (1.0 - alpha);
    }
    out[3] = alpha + out[3] * (1.0 - alpha);
}

/// The static picture: shadow, glass, rim and either the inner fat track (slider
/// kinds; the icon lives in the moving thumb) or the glyph and indicator.
fn body_at(kind: Kind, g: Geometry, x: f32, y: f32) -> Rgba {
    let mut out = [0.0f32; 4];
    let s = g.s;
    let (cx, cy) = (g.width / 2.0, g.cy());
    let sd = pill_sd(x, y, cx, cy, g.pill_w, g.pill_h);
    // Soft shadow, a little lower than the glass.
    let shadow = pill_sd(x, y - 3.0 * s, cx, cy, g.pill_w, g.pill_h);
    over(
        &mut out,
        [0.0, 0.0, 0.0],
        0.30 * smooth(12.0 * s, -3.0 * s, shadow),
    );
    let inside = smooth(0.75, -0.75, sd);
    if inside <= 0.0 {
        return out;
    }
    // Adaptive dark glass, `rgba(28, 22, 30, 0.84)`, with a 1 px hairline.
    over(&mut out, GLASS_PILL, GLASS_PILL_A * inside);
    let rim = smooth(1.5 * s, 0.4 * s, -sd) * smooth(-0.3, 0.9, -sd);
    over(&mut out, [1.0, 1.0, 1.0], 0.14 * rim * inside);

    if g.slider {
        // The inner fat track: `rgba(18, 14, 22, 0.68)` and a faint top hairline.
        let tcx = g.inner_x + g.inner_w / 2.0;
        let tcy = g.inner_y + g.inner_h / 2.0;
        let tsd = pill_sd(x, y, tcx, tcy, g.inner_w, g.inner_h);
        let track_in = smooth(0.75, -0.75, tsd);
        over(&mut out, TRACK, TRACK_A * track_in);
        let trim = smooth(1.2 * s, 0.4 * s, -tsd) * smooth(-0.3, 0.8, -tsd);
        over(&mut out, [1.0, 1.0, 1.0], 0.055 * trim * track_in);
        return out;
    }
    {
        // Icon, 1 logical pixel = `s` pixels.
        let (u, v) = ((x - g.icon_x()) / s, (y - cy) / s);
        // The icon art spans about 26 units; 16 px is 0.62 of that.
        let zoom = 26.0 / tokens::HUD_ICON;
        let (bright, dim) = icon(kind, u / zoom, v / zoom);
        if dim {
            over(&mut out, [1.0, 1.0, 1.0], 0.28);
        }
        if bright {
            over(&mut out, [0.97, 0.98, 1.0], 0.97);
        }
        match kind {
            Kind::Wifi { bars } => {
                let x0 = g.icon_x() + 20.0 * s;
                for index in 0..4u8 {
                    let height = (5.0 + 3.0 * f32::from(index)) * s;
                    let left = x0 + f32::from(index) * 7.0 * s;
                    let (bx, by) = (left + 1.5 * s, cy + 7.0 * s - height / 2.0);
                    // A vertical pill: the distance with the axes swapped.
                    let vertical = {
                        let r = 1.5 * s;
                        let qy = (y - by).abs() - (height / 2.0 - r);
                        let dx = x - bx;
                        if qy > 0.0 {
                            (qy * qy + dx * dx).sqrt() - r
                        } else {
                            dx.abs() - r
                        }
                    };
                    let cover = smooth(0.75, -0.75, vertical);
                    if bars > index {
                        over(&mut out, accent(), cover);
                    } else {
                        over(&mut out, [1.0, 1.0, 1.0], 0.20 * cover);
                    }
                }
            }
            Kind::Bluetooth { on } => {
                let (tw, th) = (30.0 * s, 16.0 * s);
                let tcx = g.icon_x() + 20.0 * s + tw / 2.0;
                let sd = pill_sd(x, y, tcx, cy, tw, th);
                let cover = smooth(0.75, -0.75, sd);
                if on {
                    over(&mut out, accent(), cover);
                } else {
                    over(&mut out, [1.0, 1.0, 1.0], 0.18 * cover);
                }
                let kr = 6.0 * s;
                let kx = if on {
                    tcx + tw / 2.0 - 2.0 * s - kr
                } else {
                    tcx - tw / 2.0 + 2.0 * s + kr
                };
                let d = ((x - kx).powi(2) + (y - cy).powi(2)).sqrt();
                over(
                    &mut out,
                    [0.0, 0.0, 0.0],
                    0.25 * smooth(kr + 3.0 * s, kr - 1.0, d),
                );
                over(
                    &mut out,
                    [1.0, 1.0, 1.0],
                    0.98 * smooth(kr + 0.7, kr - 0.7, d),
                );
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn supersampled(w: u32, h: u32, mut at: impl FnMut(f32, f32) -> Rgba) -> IconImage {
    const N: u32 = 3;
    to_image(w, h, |x, y| {
        let mut sum = [0.0f32; 4];
        for sy in 0..N {
            for sx in 0..N {
                let sample = at(
                    x as f32 + (sx as f32 + 0.5) / N as f32,
                    y as f32 + (sy as f32 + 0.5) / N as f32,
                );
                for (total, value) in sum.iter_mut().zip(sample) {
                    *total += value;
                }
            }
        }
        let n = (N * N) as f32;
        [sum[0] / n, sum[1] / n, sum[2] / n, sum[3] / n]
    })
}

fn body_image(kind: Kind, g: Geometry) -> IconImage {
    supersampled(g.width as u32, g.height as u32, |x, y| {
        body_at(kind, g, x, y)
    })
}

/// The pastel fill, full length; the compositor clips it to the level.
fn fill_image(kind: Kind, g: Geometry) -> IconImage {
    let (w, h) = (g.inner_w.round() as u32, g.inner_h.round() as u32);
    let muted = kind.muted();
    let accent = accent();
    supersampled(w, h, |x, y| {
        let mut out = [0.0f32; 4];
        let sd = pill_sd(x, y, w as f32 / 2.0, h as f32 / 2.0, w as f32, h as f32);
        let colour = if muted { MUTED } else { accent };
        over(&mut out, colour, smooth(0.75, -0.75, sd));
        out
    })
}

/// The frosted circular thumb with the glyph inside: shadow, `rgba(255, 255, 255, 0.38)`
/// fill, a 1 px `rgba(255, 255, 255, 0.55)` rim and the 16 px speaker / sun glyph in dark ink.
fn thumb_image(kind: Kind, g: Geometry) -> IconImage {
    let d = g.thumb_d.round() as u32;
    let s = g.s;
    supersampled(d, d, |x, y| {
        let mut out = [0.0f32; 4];
        let c = d as f32 / 2.0;
        let r = c - 1.0 * s;
        // A soft shadow just below the circle.
        let below = ((x - c).powi(2) + (y - (c + 1.5 * s)).powi(2)).sqrt();
        over(&mut out, [0.0, 0.0, 0.0], 0.25 * smooth(r + 3.0 * s, r - 1.0, below));
        let dist = ((x - c).powi(2) + (y - c).powi(2)).sqrt();
        over(&mut out, [1.0, 1.0, 1.0], THUMB_A * smooth(1.0, -1.0, dist - r));
        // 1 px rim at the circle's edge.
        over(
            &mut out,
            [1.0, 1.0, 1.0],
            0.55 * smooth(0.9 * s, 0.1 * s, (dist - r).abs() - 0.15 * s),
        );
        // The glyph, dark ink on frost.
        let (u, v) = ((x - c) / s, (y - c) / s);
        let zoom = 26.0 / 16.0;
        let (bright, dim) = icon(kind, u / zoom, v / zoom);
        if dim {
            over(&mut out, INK, 0.32);
        }
        if bright {
            over(&mut out, INK, 0.96);
        }
        out
    })
}

/// Points of an elliptical arc, angles in degrees (0 right, 90 down).
fn arc(cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    let steps = (((to - from).abs() / 15.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// A digit as round-capped strokes in a box 7 wide and 12 tall.
fn digit_strokes(character: char) -> Vec<Vec<(f32, f32)>> {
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
    match character {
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
        // A percent sign: two small rings and a slash.
        '%' => vec![
            arc(1.5, 3.1, 1.45, 1.45, 0.0, 360.0),
            arc(5.5, 8.9, 1.45, 1.45, 0.0, 360.0),
            vec![(6.7, 0.6), (0.3, 11.4)],
        ],
        // A nine is a six turned around.
        _ => six()
            .into_iter()
            .map(|path| path.into_iter().map(|(x, y)| (7.0 - x, 12.0 - y)).collect())
            .collect(),
    }
}

/// Digits are drawn on a 7 x 12 grid and shown at this fraction: about 12 px type, 7.5 px per digit,
/// the same advance for every digit, so a changing number does not wobble.
const DIGIT_SCALE: f32 = 0.78;
const DIGIT_ADVANCE: f32 = 10.0;

fn number_image(kind: Kind, g: Geometry) -> IconImage {
    // Tabular: each glyph sits in its own fixed cell, so a changing level does not wobble.
    let strokes: Vec<Vec<Vec<(f32, f32)>>> = format!("{}%", kind.percent())
        .chars()
        .map(digit_strokes)
        .collect();
    let (w, h) = (g.num_w().round() as u32, g.num_h().round() as u32);
    let s = g.s;
    let width = (strokes.len() as f32 * DIGIT_ADVANCE - (DIGIT_ADVANCE - 7.0)) * DIGIT_SCALE;
    let left = w as f32 / s - width;
    let top = (h as f32 / s - 12.0 * DIGIT_SCALE) / 2.0;
    let (ink, alpha) = if kind.muted() {
        ([0.83, 0.80, 0.84], 0.55)
    } else {
        // rgb(244, 240, 245)
        ([0.957, 0.941, 0.961], 0.98)
    };
    supersampled(w, h, |x, y| {
        let mut out = [0.0f32; 4];
        let (lx, ly) = ((x / s - left) / DIGIT_SCALE, (y / s - top) / DIGIT_SCALE);
        let index = (lx / DIGIT_ADVANCE).floor();
        if index >= 0.0
            && let Some(paths) = strokes.get(index as usize)
        {
            let local = lx - index * DIGIT_ADVANCE;
            let near = paths
                .iter()
                .flat_map(|path| path.windows(2))
                .map(|pair| seg_dist(local, ly, pair[0], pair[1]))
                .fold(f32::MAX, f32::min);
            if near < 0.9 {
                over(&mut out, ink, alpha);
            }
        }
        out
    })
}

/* ----------------------------------------------------------------- Scene */

/// Handles the interaction layer needs while the pill is on screen: the fill's
/// clip and the thumb, so a drag can move them without rebuilding bitmaps.
struct SliderHandles {
    /// The window the pill lives in.
    hwnd: isize,
    /// The window's top-left on screen, for screen-to-client in the wndproc.
    origin: (i32, i32),
    clip: Option<CompositionInsetClip>,
    thumb: Option<SpriteVisual>,
    /// Left edge of the inner track in client pixels.
    track_x0: f32,
    /// Left edge of the thumb at `f = 0`, in client pixels.
    thumb_x0: f32,
    thumb_y: f32,
    travel: f32,
    thumb_d: f32,
    inner_y: f32,
    inner_w: f32,
    inner_h: f32,
    dragging: bool,
    /// Brightness is set through a subprocess, so flushes are throttled.
    last_flush: Option<Instant>,
    brightness: bool,
}

thread_local! {
    static SLIDER: std::cell::RefCell<Option<SliderHandles>> = const { std::cell::RefCell::new(None) };
}

fn build_scene(
    gfx: &Gfx,
    kind: Kind,
    g: Geometry,
    from: f32,
    first: bool,
    animate: bool,
) -> Result<(ContainerVisual, Option<(CompositionInsetClip, SpriteVisual)>)> {
    let c = &gfx.compositor;
    let out = ease_out(c)?;
    let linear: windows::UI::Composition::CompositionEasingFunction =
        c.CreateLinearEasingFunction()?.cast()?;
    let root = c.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(windows_numerics::Vector2::new(1.0, 1.0))?;
    let group = c.CreateContainerVisual()?;
    group.SetSize(windows_numerics::Vector2::new(g.width, g.height))?;
    group.SetCenterPoint(Vector3::new(g.width / 2.0, g.height / 2.0, 0.0))?;
    let body = sprite(gfx, &body_image(kind, g))?;
    group.Children()?.InsertAtTop(&body)?;

    let mut slider = None;
    if let Some(to) = kind.fraction() {
        let delay = if first && animate { 0.10 } else { 0.0 };
        let glide = animate && (first || (from - to).abs() > 0.004);
        let from = if first { to } else { from };
        let len = g.inner_w;
        let (x0, top) = (g.inner_x, g.inner_y);
        let thumb_x = |f: f32| g.thumb_cx(f) - g.thumb_d / 2.0;
        let thumb_y = g.thumb_cy() - g.thumb_d / 2.0;

        let fill = sprite(gfx, &fill_image(kind, g))?;
        fill.SetOffset(Vector3::new(x0, top, 0.0))?;
        let clip = c.CreateInsetClip()?;
        clip.SetRightInset(len * (1.0 - to))?;
        if glide && from != to {
            clip.StartAnimation(
                h!("RightInset"),
                &scalar(
                    c,
                    &[(0.0, len * (1.0 - from)), (GLIDE, len * (1.0 - to))],
                    delay,
                    &out,
                )?,
            )?;
        }
        fill.SetClip(&clip)?;
        group.Children()?.InsertAtTop(&fill)?;

        let thumb = sprite(gfx, &thumb_image(kind, g))?;
        let thumb_from = Vector3::new(thumb_x(from), thumb_y, 0.0);
        let thumb_to = Vector3::new(thumb_x(to), thumb_y, 0.0);
        thumb.SetOffset(thumb_from)?;
        if glide && from != to {
            thumb.StartAnimation(
                h!("Offset"),
                &vector(c, &[(0.0, thumb_from), (GLIDE, thumb_to)], delay, &out)?,
            )?;
        } else {
            thumb.SetOffset(thumb_to)?;
        }
        group.Children()?.InsertAtTop(&thumb)?;

        let number = sprite(gfx, &number_image(kind, g))?;
        number.SetOffset(Vector3::new(g.num_x(), g.cy() - g.num_h() / 2.0, 0.0))?;
        group.Children()?.InsertAtTop(&number)?;
        slider = Some((clip, thumb));
    }

    if animate {
        let opacity: &[(f32, f32)] = if first {
            &[(0.0, 0.0), (0.2, 1.0), (HOLD, 1.0), (HOLD + FADE, 0.0)]
        } else {
            &[(0.0, 1.0), (HOLD, 1.0), (HOLD + FADE, 0.0)]
        };
        group.StartAnimation(h!("Opacity"), &scalar(c, opacity, 0.0, &linear)?)?;
        if first {
            let rest = Vector3::new(0.0, 0.0, 0.0);
            let below = Vector3::new(0.0, 16.0 * g.s, 0.0);
            group.SetOffset(below)?;
            group.StartAnimation(
                h!("Offset"),
                &vector(c, &[(0.0, below), (0.4, rest)], 0.0, &out)?,
            )?;
            group.StartAnimation(
                h!("Scale"),
                &vector(c, &[(0.0, uniform(0.92)), (0.4, uniform(1.0))], 0.0, &out)?,
            )?;
        }
    }
    root.Children()?.InsertAtTop(&group)?;
    Ok((root, slider))
}

/* ------------------------------------------------------------------ Hud */

use std::os::windows::process::CommandExt;

const WM_DESTROY: u32 = 0x0002;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_NCHITTEST: u32 = 0x0084;
const HTCLIENT: isize = 1;
/// Everything outside the track is transparent to the pointer.
const HTTRANSPARENT: isize = -1;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Hud {
    hwnd: HWND,
    target: DesktopWindowTarget,
    kind: Kind,
    until: Instant,
    geometry: Geometry,
    origin: (i32, i32),
    animate: bool,
}

/// The fraction `x` (client pixels) maps to on the inner track.
fn fraction_at(handles: &SliderHandles, x: f32) -> f32 {
    ((x - handles.thumb_x0 - handles.thumb_d / 2.0) / handles.travel).clamp(0.0, 1.0)
}

/// Moves the fill and the thumb to `f` and applies it to the system. Brightness flushes are
/// throttled because they spawn a subprocess; volume goes straight to the audio endpoint.
fn apply_fraction(handles: &mut SliderHandles, f: f32, force: bool) {
    if let Some(clip) = &handles.clip {
        let _ = clip.SetRightInset(handles.inner_w * (1.0 - f));
    }
    if let Some(thumb) = &handles.thumb {
        let _ = thumb.SetOffset(Vector3::new(
            handles.thumb_x0 + f * handles.travel,
            handles.thumb_y,
            0.0,
        ));
    }
    if handles.brightness {
        let now = Instant::now();
        let due = handles
            .last_flush
            .is_none_or(|last| now.duration_since(last) > Duration::from_millis(150));
        if force || due {
            handles.last_flush = Some(now);
            let level = (f * 100.0).round() as u8;
            // Same coalescing shape as the Quick Settings worker: bursts are folded into
            // the newest level instead of spawning one process per pointer move.
            static BRIGHTNESS: std::sync::OnceLock<std::sync::mpsc::Sender<u8>> = std::sync::OnceLock::new();
            let tx = BRIGHTNESS.get_or_init(|| {
                let (tx, rx) = std::sync::mpsc::channel::<u8>();
                std::thread::spawn(move || {
                    while let Ok(mut level) = rx.recv() {
                        while let Ok(newer) = rx.recv_timeout(Duration::from_millis(180)) {
                            level = newer;
                        }
                        let _ = std::process::Command::new("powershell.exe")
                            .args([
                                "-NoProfile",
                                "-NonInteractive",
                                "-Command",
                                &format!(
                                    "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{level})"
                                ),
                            ])
                            .creation_flags(CREATE_NO_WINDOW)
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .status();
                    }
                });
                tx
            });
            let _ = tx.send(level);
        }
        return;
    }
    // One-shot endpoint access; no callbacks are registered for the HUD.
    let _ = whirlpool_shell::status::set_volume_percent((f * 100.0).round() as u8);
}

/// Stores (or clears) the handles the interaction layer uses, in this thread's slot.
fn store_handles(
    hwnd: HWND,
    origin: (i32, i32),
    g: Geometry,
    kind: Kind,
    handles: Option<(CompositionInsetClip, SpriteVisual)>,
) {
    SLIDER.with(|slot| {
        *slot.borrow_mut() = handles.map(|(clip, thumb)| SliderHandles {
            hwnd: hwnd.0 as isize,
            origin,
            clip: Some(clip),
            thumb: Some(thumb),
            track_x0: g.inner_x,
            thumb_x0: g.thumb_cx(0.0) - g.thumb_d / 2.0,
            thumb_y: g.thumb_cy() - g.thumb_d / 2.0,
            travel: g.travel,
            thumb_d: g.thumb_d,
            inner_y: g.inner_y,
            inner_w: g.inner_w,
            inner_h: g.inner_h,
            dragging: false,
            last_flush: None,
            brightness: matches!(kind, Kind::Brightness { .. }),
        });
    });
}

impl Hud {
    /// Shows `kind`; `None` (and a line in the log) if it could not be built.
    pub fn show(gfx: &Gfx, kind: Kind, animate: bool) -> Option<Self> {
        match Self::build(gfx, kind, animate) {
            Ok(hud) => Some(hud),
            Err(error) => {
                whirlpool_shell::log::line(&format!("hud: {error:#}"));
                None
            }
        }
    }

    pub fn finished(&self) -> bool {
        Instant::now() >= self.until
    }

    /// Whether `kind` can replace the picture without a new window.
    pub fn can_update(&self, kind: Kind) -> bool {
        self.kind.same_layout(kind)
    }

    /// Shows a new value in the same window: the fill glides from where it was.
    pub fn update(&mut self, gfx: &Gfx, kind: Kind) {
        let from = self.kind.fraction().unwrap_or(0.0);
        match build_scene(gfx, kind, self.geometry, from, false, self.animate) {
            Ok((root, handles)) => {
                if self.target.SetRoot(&root).is_ok() {
                    self.kind = kind;
                    self.until = deadline();
                    store_handles(self.hwnd, self.origin, self.geometry, kind, handles);
                }
            }
            Err(error) => whirlpool_shell::log::line(&format!("hud: {error:#}")),
        }
    }

    fn build(gfx: &Gfx, kind: Kind, animate: bool) -> Result<Self> {
        let monitor = whirlpool_shell::system::primary_monitor().context("no monitor")?;
        let g = Geometry::new(kind, monitor.scale.max(1.0));
        let (width, height) = (g.width as i32, g.height as i32);
        let left = (monitor.work_left + monitor.work_right) / 2 - width / 2;
        let bottom = monitor.work_bottom - (28.0 * g.s) as i32 + g.pad as i32;
        let rect = RECT {
            left,
            top: bottom - height,
            right: left + width,
            bottom,
        };
        let interactive = kind.fraction().is_some();
        let hwnd = create_window(rect, interactive)?;
        let built = || -> Result<(DesktopWindowTarget, Option<(CompositionInsetClip, SpriteVisual)>)> {
            // SAFETY: `hwnd` is the live window created above.
            let target = unsafe {
                gfx.compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(hwnd, true)?
            };
            let (root, handles) = build_scene(gfx, kind, g, 0.0, true, animate)?;
            target.SetRoot(&root)?;
            Ok((target, handles))
        };
        let (target, handles) = match built() {
            Ok(built) => built,
            Err(error) => {
                // SAFETY: Our own window, created above.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error);
            }
        };
        store_handles(hwnd, (rect.left, rect.top), g, kind, handles);
        // SAFETY: Our own window; shown without taking the focus. Topmost is asserted again
        // after showing: a full-screen window that became topmost later would otherwise sit
        // above this one, and the volume HUD and charging scene must stay visible over a
        // full-screen browser, video or game (borderless; an exclusive-mode game owns the
        // display and no window can be drawn over it).
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        Ok(Self {
            hwnd,
            target,
            kind,
            until: deadline(),
            geometry: g,
            origin: (rect.left, rect.top),
            animate,
        })
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs_f32(HOLD + FADE + 0.05)
}

impl Drop for Hud {
    fn drop(&mut self) {
        SLIDER.with(|slot| *slot.borrow_mut() = None);
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn create_window(rect: RECT, interactive: bool) -> Result<HWND> {
    static CLASS: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    let class = w!("WhirlpoolHud");
    // SAFETY: The class is registered once; the window is destroyed by
    // `Hud::drop`, or by the caller if building the scene fails.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        CLASS.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(hud_proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
        });
        // The small pills (Wi-Fi, Bluetooth) stay click-through display only; the
        // slider pills take the pointer over the track and are transparent elsewhere.
        let mut ex = WS_EX_LAYERED
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;
        if !interactive {
            ex |= WS_EX_TRANSPARENT;
        }
        Ok(CreateWindowExW(
            ex,
            class,
            &HSTRING::new(),
            WS_POPUP,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            None,
            None,
            Some(instance.into()),
            None,
        )?)
    }
}

fn screen_to_client(l: LPARAM, origin: (i32, i32)) -> (i32, i32) {
    let x = l as u16 as i16 as i32 - origin.0;
    let y = (l >> 16) as u16 as i16 as i32 - origin.1;
    (x, y)
}

unsafe extern "system" fn hud_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // The interaction layer lives on this thread; the windows are created and pumped here.
    match msg {
        WM_NCHITTEST => {
            let code = SLIDER.with(|slot| {
                let borrow = slot.borrow();
                let Some(handles) = borrow.as_ref() else {
                    return HTTRANSPARENT;
                };
                if handles.hwnd != hwnd.0 as isize {
                    return HTTRANSPARENT;
                }
                let (x, y) = screen_to_client(l, handles.origin);
                let inside = f32::from(x) >= handles.track_x0
                    && f32::from(x) < handles.track_x0 + handles.inner_w
                    && f32::from(y) >= handles.inner_y
                    && f32::from(y) < handles.inner_y + handles.inner_h;
                if inside {
                    HTCLIENT
                } else {
                    HTTRANSPARENT
                }
            });
            return LRESULT(code);
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
            let result = SLIDER.with(|slot| {
                let mut borrow = slot.borrow_mut();
                let Some(handles) = borrow.as_mut() else {
                    return None;
                };
                if handles.hwnd != hwnd.0 as isize {
                    return None;
                }
                let (x, y) = screen_to_client(l, handles.origin);
                let in_track = f32::from(x) >= handles.track_x0
                    && f32::from(x) < handles.track_x0 + handles.inner_w
                    && f32::from(y) >= handles.inner_y
                    && f32::from(y) < handles.inner_y + handles.inner_h;
                match msg {
                    WM_LBUTTONDOWN => {
                        if !in_track {
                            return None;
                        }
                        if let Some(clip) = &handles.clip {
                            let _ = clip.StopAnimation(h!("RightInset"));
                        }
                        if let Some(thumb) = &handles.thumb {
                            let _ = thumb.StopAnimation(h!("Offset"));
                        }
                        handles.dragging = true;
                        // SAFETY: our own window, handled on the thread that created it.
                        unsafe {
                            let _ = SetCapture(hwnd);
                        }
                        let fraction = fraction_at(handles, f32::from(x));
                        apply_fraction(handles, fraction, true);
                        Some(0)
                    }
                    WM_MOUSEMOVE => {
                        if !handles.dragging {
                            return None;
                        }
                        let fraction = fraction_at(handles, f32::from(x));
                        apply_fraction(handles, fraction, false);
                        Some(0)
                    }
                    // WM_LBUTTONUP
                    _ => {
                        if !handles.dragging {
                            return None;
                        }
                        handles.dragging = false;
                        // SAFETY: our own window, handled on the thread that created it.
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                        let fraction = fraction_at(handles, f32::from(x));
                        apply_fraction(handles, fraction, true);
                        Some(0)
                    }
                }
            });
            if let Some(code) = result {
                return LRESULT(code);
            }
        }
        WM_DESTROY => {
            SLIDER.with(|slot| *slot.borrow_mut() = None);
        }
        _ => {}
    }
    // SAFETY: Default handling for our own window.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaker_steps_follow_the_level() {
        assert_eq!(speaker_steps(0), 0);
        assert_eq!(speaker_steps(1), 1);
        assert_eq!(speaker_steps(50), 2);
        assert_eq!(speaker_steps(100), 3);
    }

    #[test]
    fn slider_kinds_have_a_fraction_and_the_others_do_not() {
        assert_eq!(
            Kind::Volume {
                percent: 50,
                muted: false
            }
            .fraction(),
            Some(0.5)
        );
        assert_eq!(Kind::Brightness { percent: 250 }.fraction(), Some(1.0));
        assert_eq!(Kind::Wifi { bars: 3 }.fraction(), None);
        assert!(
            Kind::Volume {
                percent: 1,
                muted: false
            }
            .same_layout(Kind::Brightness { percent: 9 })
        );
        assert!(
            !Kind::Volume {
                percent: 1,
                muted: false
            }
            .same_layout(Kind::Bluetooth { on: true })
        );
    }

    #[test]
    fn the_glass_is_opaque_in_the_middle_and_clear_at_the_corner() {
        let kind = Kind::Volume {
            percent: 40,
            muted: false,
        };
        let g = Geometry::new(kind, 1.0);
        let corner = body_at(kind, g, 1.0, 1.0);
        assert!(corner[3] < 0.01);
        let middle = body_at(kind, g, g.width / 2.0 + 20.0, g.cy() - 18.0);
        assert!(middle[3] > 0.8);
    }

    #[test]
    fn muting_changes_the_speaker_and_a_dead_wifi_is_dim() {
        let loud = Kind::Volume {
            percent: 80,
            muted: false,
        };
        let mute = Kind::Volume {
            percent: 80,
            muted: true,
        };
        let differing = (-14..=14)
            .flat_map(|v| (-14..=14).map(move |u| (u as f32, v as f32)))
            .filter(|&(u, v)| icon(loud, u, v) != icon(mute, u, v))
            .count();
        assert!(differing > 20);
        let (bright, dim) = (-14..=14)
            .flat_map(|v| (-14..=14).map(move |u| icon(Kind::Wifi { bars: 0 }, u as f32, v as f32)))
            .fold((0, 0), |(b, d), (x, y)| {
                (b + usize::from(x), d + usize::from(y))
            });
        assert_eq!(bright, 0);
        assert!(dim > 10);
    }

    #[test]
    fn the_inner_track_sits_inside_the_pill_and_the_thumb_stays_inside_it() {
        let g = Geometry::new(Kind::Brightness { percent: 10 }, 1.5);
        // The 248 x 44 inner track starts 10 px inside the pill.
        assert_eq!(g.inner_x, g.pad + 10.0 * 1.5);
        assert_eq!(g.inner_h, 44.0 * 1.5);
        assert!(g.inner_x + g.inner_w <= g.pad + g.pill_w - 50.0 * 1.5);
        // The thumb is fully inside the track at both ends.
        assert!(g.thumb_cx(0.0) >= g.inner_x + 3.0 * 1.5 + g.thumb_d / 2.0 - 0.01);
        assert!(g.thumb_cx(1.0) <= g.inner_x + g.inner_w - 3.0 * 1.5 - g.thumb_d / 2.0 + 0.01);
        // The percentage label sits to the right of the track.
        assert!(g.num_x() >= g.inner_x + g.inner_w);
        assert!(g.num_x() + g.num_w() <= g.pad + g.pill_w);
        // The window holds the pill and its shadow.
        assert_eq!(g.width, (g.pill_w + 2.0 * g.pad).round());
    }
}
