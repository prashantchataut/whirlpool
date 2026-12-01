//! HUDs for volume, brightness, Wi-Fi and Bluetooth.
//!
//! A small dark glass pill appears above the work area, holds for a moment and
//! fades. Volume and brightness show a slider: a gradient fill that the
//! compositor wipes to the new level, and the number.
//! Wi-Fi shows the four signal steps, Bluetooth a switch. There is no text, so
//! nothing needs translating.
//!
//! Cost: nothing while it is away. A handful of small bitmaps are drawn when it
//! appears and again when the value changes while it is still up, the
//! compositor runs every keyframe, and the click-through window is destroyed
//! when it is done. The dock only checks, every 60 ms of those two seconds,
//! whether it has finished.

use std::{
    f32::consts::PI,
    sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use whirlpool_shell::icons::IconImage;
use windows::{
    UI::Composition::{ContainerVisual, Desktop::DesktopWindowTarget},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, WinRT::Composition::ICompositorDesktopInterop},
        UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowRect, HTCLIENT, HTTRANSPARENT,
            HWND_TOPMOST, PostMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
            WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WNDCLASSW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{HSTRING, Interface, h, w},
};
use windows_numerics::Vector3;

use whirlpool_core::{hudpill, tint, tokens};

use crate::{
    charge::{Rgba, ease_out, scalar, smooth, sprite, to_image, uniform, vector},
    gfx::Gfx,
};

/// Seconds the pill stays fully visible after the last change.
const HOLD: f32 = hudpill::AUTO_CLOSE_SECS;
/// Seconds of the collapse that follows (the pill fades and shrinks back into the notch).
const FADE: f32 = 0.25;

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
    /// Pill size.
    pill_w: f32,
    pill_h: f32,
    slider: bool,
}

impl Geometry {
    fn new(kind: Kind, scale: f32) -> Self {
        let slider = kind.fraction().is_some();
        let s = scale;
        // Room around the pill for its shadow only.
        let pad = hudpill::PAD * s;
        let (pill_w, pill_h) = if slider {
            (hudpill::WIDTH * s, hudpill::HEIGHT * s)
        } else {
            (tokens::HUD_SMALL_PILL.0 * s, tokens::HUD_SMALL_PILL.1 * s)
        };
        Self {
            s,
            width: (pill_w + 2.0 * pad).round(),
            height: (pill_h + 2.0 * pad).round(),
            pad,
            pill_w,
            pill_h,
            slider,
        }
    }

    fn cy(self) -> f32 {
        self.height / 2.0
    }

    /// Centre of the 16 px icon.
    fn icon_x(self) -> f32 {
        self.pad + 14.0 * self.s + tokens::HUD_ICON * self.s / 2.0
    }
}

/* -------------------------------------------------------------- Drawing */

const ACCENT: [f32; 3] = [
    tokens::ACCENT[0] as f32 / 255.0,
    tokens::ACCENT[1] as f32 / 255.0,
    tokens::ACCENT[2] as f32 / 255.0,
];
const MUTED: [f32; 3] = [0.60, 0.64, 0.70];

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

/// The static picture: shadow, glass, icon and the groove or indicator.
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
    // Dark glass, `rgba(20, 20, 24, 0.76)`, with a one pixel inner highlight.
    let glass = [
        f32::from(tokens::GLASS[0]) / 255.0,
        f32::from(tokens::GLASS[1]) / 255.0,
        f32::from(tokens::GLASS[2]) / 255.0,
    ];
    over(
        &mut out,
        glass,
        f32::from(tokens::GLASS[3]) / 255.0 * inside,
    );
    let rim = smooth(1.5 * s, 0.4 * s, -sd) * smooth(-0.3, 0.9, -sd);
    over(
        &mut out,
        [1.0, 1.0, 1.0],
        f32::from(tokens::HIGHLIGHT[3]) / 255.0 * rim * inside,
    );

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

    if !g.slider {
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
                        over(&mut out, ACCENT, cover);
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
                    let t = ((x - (tcx - tw / 2.0)) / tw).clamp(0.0, 1.0);
                    let _ = t;
                    over(&mut out, ACCENT, cover);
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

fn supersampled(w: u32, h: u32, mut at: impl FnMut(f32, f32) -> Rgba) -> IconImage {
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

/* ----------------------------------------------------------------- Scene */

/// The pill picture for the slider kinds, in the wallpaper's accent.
fn pill_for(kind: Kind) -> Option<hudpill::Pill> {
    let glyph = match kind {
        Kind::Volume { percent, muted } => hudpill::Glyph::Speaker {
            steps: speaker_steps(percent),
            muted: muted || percent == 0,
        },
        Kind::Brightness { .. } => hudpill::Glyph::Sun,
        _ => return None,
    };
    Some(hudpill::Pill {
        fraction: kind.fraction()?,
        glyph,
        accent: accent(),
    })
}

/// Pastel accent of the active wallpaper: the tint kept in the configuration (the dominant colour
/// washed toward white, like quick settings), Sakura Serenity's dusty blush when nothing is stored.
fn accent() -> [u8; 3] {
    const SAKURA: [u8; 3] = [0xe2, 0xc1, 0xcd];
    whirlpool_config::load(&whirlpool_config::default_path())
        .ok()
        .flatten()
        .and_then(|config| config.wallpaper_tint)
        .and_then(|tint| tint.vivid)
        .map_or(SAKURA, |vivid| tint::mix(vivid, [255, 255, 255], 0.58))
}

fn build_scene(
    gfx: &Gfx,
    kind: Kind,
    g: Geometry,
    first: bool,
    animate: bool,
) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let out = ease_out(c)?;
    let linear: windows::UI::Composition::CompositionEasingFunction =
        c.CreateLinearEasingFunction()?.cast()?;
    let root = c.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(windows_numerics::Vector2::new(1.0, 1.0))?;
    let group = c.CreateContainerVisual()?;
    group.SetSize(windows_numerics::Vector2::new(g.width, g.height))?;
    group.SetCenterPoint(Vector3::new(g.width / 2.0, g.height / 2.0, 0.0))?;
    // Volume and brightness are one picture, the fat pill slider of quick settings; the
    // level is drawn into it, so a new value is a new picture and there is no clip to glide.
    let image = match pill_for(kind) {
        Some(pill) => {
            let (w, h, bgra) = hudpill::paint(&pill, g.s);
            IconImage {
                width: w,
                height: h,
                bgra,
            }
        }
        None => body_image(kind, g),
    };
    let body = sprite(gfx, &image)?;
    group.Children()?.InsertAtTop(&body)?;

    if animate {
        let opacity: &[(f32, f32)] = if first {
            &[(0.0, 0.0), (0.2, 1.0), (HOLD, 1.0), (HOLD + FADE, 0.0)]
        } else {
            &[(0.0, 1.0), (HOLD, 1.0), (HOLD + FADE, 0.0)]
        };
        group.StartAnimation(h!("Opacity"), &scalar(c, opacity, 0.0, &linear)?)?;
        if first {
            let rest = Vector3::new(0.0, 0.0, 0.0);
            // Drops out of the notch: starts above its resting place.
            let below = Vector3::new(0.0, -10.0 * g.s, 0.0);
            group.SetOffset(below)?;
            group.StartAnimation(
                h!("Offset"),
                &vector(c, &[(0.0, below), (0.4, rest)], 0.0, &out)?,
            )?;
            group.StartAnimation(
                h!("Scale"),
                &vector(c, &[(0.0, uniform(0.82)), (0.4, uniform(1.0))], 0.0, &out)?,
            )?;
        }
    }
    root.Children()?.InsertAtTop(&group)?;
    Ok(root)
}

/* ------------------------------------------------------------------ Hud */

pub struct Hud {
    hwnd: HWND,
    target: DesktopWindowTarget,
    kind: Kind,
    until: Instant,
    geometry: Geometry,
    animate: bool,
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
        match build_scene(gfx, kind, self.geometry, false, self.animate) {
            Ok(root) => {
                if self.target.SetRoot(&root).is_ok() {
                    self.kind = kind;
                    self.until = deadline();
                }
            }
            Err(error) => whirlpool_shell::log::line(&format!("hud: {error:#}")),
        }
    }

    fn build(gfx: &Gfx, kind: Kind, animate: bool) -> Result<Self> {
        let monitor = whirlpool_shell::system::primary_monitor().context("no monitor")?;
        let g = Geometry::new(kind, monitor.scale.max(1.0));
        let (width, height) = (g.width as i32, g.height as i32);
        // One compact pill anchored at the top centre of the primary monitor, where the notch
        // sits: 6 px below the screen edge, never the bottom of the screen.
        let left = (monitor.screen.left + monitor.screen.right) / 2 - width / 2;
        let top = monitor.screen.top + (6.0 * g.s) as i32 - g.pad as i32;
        let rect = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let hwnd = create_window(rect, g.slider)?;
        SCALE_BITS.store(g.s.to_bits(), Ordering::Relaxed);
        let built = || -> Result<DesktopWindowTarget> {
            // SAFETY: `hwnd` is the live window created above.
            let target = unsafe {
                gfx.compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(hwnd, true)?
            };
            target.SetRoot(&build_scene(gfx, kind, g, true, animate)?)?;
            Ok(target)
        };
        let target = match built() {
            Ok(target) => target,
            Err(error) => {
                // SAFETY: Our own window, created above.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error);
            }
        };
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
            animate,
        })
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs_f32(HOLD + FADE + 0.05)
}

impl Drop for Hud {
    fn drop(&mut self) {
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub(crate) fn create_window(rect: RECT, interactive: bool) -> Result<HWND> {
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
        // The small Wi-Fi and Bluetooth pills are click-through. The volume and brightness pill
        // takes the mouse (without taking the focus) so its slider can be dragged.
        let click_through = if interactive {
            WINDOW_EX_STYLE(0)
        } else {
            WS_EX_TRANSPARENT
        };
        Ok(CreateWindowExW(
            WS_EX_LAYERED
                | click_through
                | WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE,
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

/// Device pixels per logical pixel of the window on screen, as `f32` bits.
static SCALE_BITS: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// 1 while a volume pill is up, 2 for brightness, 0 for none: what a drag changes.
static DRAG_KIND: AtomicU32 = AtomicU32::new(0);
static DRAGGING: AtomicBool = AtomicBool::new(false);
/// `whirlpool --hud` style code and percent that a drag asks the dock to apply.
pub const DRAG_MESSAGE: u32 = WM_APP + 63;
/// The island overlay posts its clicks here: WPARAM is x, LPARAM is y, both f32 bits, logical
/// pixels relative to the overlay's own top-left corner.
pub const ISLAND_CLICK_MESSAGE: u32 = WM_APP + 67;
static DRAG_TARGET: AtomicIsize = AtomicIsize::new(0);
/// The island overlay window, `0` while there is none. Clicks are shaped to the island itself,
/// so the transparent margin around it passes clicks through to whatever is below.
static ISLAND_WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Island shape in physical pixels, relative to the overlay window's top-left.
static ISLAND_SHAPE: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

/// Arms click shaping for the island overlay (physical pixels, relative to the window).
/// The overlay must be created interactive, never takes focus, and outside the shape every
/// hit test answers `HTTRANSPARENT`.
pub fn set_island_window(hwnd: HWND, left: f32, top: f32, right: f32, bottom: f32) {
    ISLAND_WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
    for (index, value) in [left, top, right, bottom].into_iter().enumerate() {
        ISLAND_SHAPE[index].store(value.max(0.0).to_bits(), Ordering::Relaxed);
    }
}

/// Disarms click shaping; the overlay is gone.
pub fn clear_island_window() {
    ISLAND_WINDOW.store(0, Ordering::Relaxed);
    for slot in &ISLAND_SHAPE {
        slot.store(0, Ordering::Relaxed);
    }
}

/// The island overlay: a click anywhere on the shape lands here.
fn island_hit(hwnd: HWND, msg: u32, l: LPARAM) -> Option<LRESULT> {
    let window = HWND(ISLAND_WINDOW.load(Ordering::Relaxed) as *mut _);
    if window.0.is_null() || hwnd != window {
        return None;
    }
    let mut shape = [0.0f32; 4];
    for (index, slot) in ISLAND_SHAPE.iter().enumerate() {
        shape[index] = f32::from_bits(slot.load(Ordering::Relaxed));
    }
    match msg {
        WM_NCHITTEST => {
            // Screen coordinates in physical pixels.
            let screen = (
                (l.0 & 0xffff) as i16 as i32,
                ((l.0 >> 16) & 0xffff) as i16 as i32,
            );
            let mut rect = RECT::default();
            // SAFETY: Our own window; the rect is only read here.
            unsafe {
                let _ = GetWindowRect(hwnd, &mut rect);
            }
            let (x, y) = ((screen.0 - rect.left) as f32, (screen.1 - rect.top) as f32);
            let hit = shape[0] < shape[2]
                && shape[1] < shape[3]
                && (shape[0]..shape[2]).contains(&x)
                && (shape[1]..shape[3]).contains(&y);
            // HTCLIENT (1) on the island; HTTRANSPARENT (-1) elsewhere, so clicks pass through.
            Some(LRESULT(if hit { 1 } else { -1 }))
        }
        WM_LBUTTONDOWN => {
            let scale = f32::from_bits(SCALE_BITS.load(Ordering::Relaxed)).max(0.5);
            let x = f32::from((l.0 & 0xffff) as i16) / scale;
            let y = f32::from(((l.0 >> 16) & 0xffff) as i16) / scale;
            let target = HWND(DRAG_TARGET.load(Ordering::Relaxed) as *mut _);
            if target.0.is_null() {
                return Some(LRESULT(0));
            }
            // SAFETY: Posts to the dock's own window; no pointer crosses the boundary.
            unsafe {
                let _ = PostMessageW(
                    Some(target),
                    ISLAND_CLICK_MESSAGE,
                    WPARAM(x.to_bits() as usize),
                    LPARAM(y.to_bits() as isize),
                );
            }
            Some(LRESULT(0))
        }
        _ => None,
    }
}

/// Tells the HUD which window of the dock receives slider drags.
pub fn set_drag_target(window: HWND) {
    DRAG_TARGET.store(window.0 as isize, Ordering::Relaxed);
}

pub fn set_drag_kind(kind: Kind) {
    let code = match kind {
        Kind::Volume { .. } => 1,
        Kind::Brightness { .. } => 2,
        _ => 0,
    };
    DRAG_KIND.store(code, Ordering::Relaxed);
}

unsafe extern "system" fn hud_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let scale = f32::from_bits(SCALE_BITS.load(Ordering::Relaxed)).max(0.5);
    let point = |l: LPARAM| {
        let x = f32::from((l.0 & 0xffff) as i16) / scale;
        let y = f32::from(((l.0 >> 16) & 0xffff) as i16) / scale;
        (x, y)
    };
    let send = |x: f32| {
        let percent = (hudpill::fraction_at(x) * 100.0).round() as usize;
        let target = HWND(DRAG_TARGET.load(Ordering::Relaxed) as *mut _);
        let code = DRAG_KIND.load(Ordering::Relaxed) as usize;
        if code != 0 && !target.0.is_null() {
            // SAFETY: Posts to the dock's own window.
            unsafe {
                let _ = PostMessageW(
                    Some(target),
                    DRAG_MESSAGE,
                    WPARAM(code),
                    LPARAM(percent as isize),
                );
            }
        }
    };
    if let Some(result) = island_hit(hwnd, msg, l) {
        return result;
    }
    match msg {
        // Solid on the pill (never clicks through to what is behind it), clear on the shadow
        // margin around it. The point is in screen pixels, so it is mapped into the window.
        WM_NCHITTEST => {
            let (sx, sy) = (
                i32::from((l.0 & 0xffff) as i16),
                i32::from(((l.0 >> 16) & 0xffff) as i16),
            );
            let mut rect = RECT::default();
            // SAFETY: Our own window; reads its screen rectangle.
            let inside = unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
                && hudpill::on_pill(
                    (sx - rect.left) as f32 / scale,
                    (sy - rect.top) as f32 / scale,
                );
            LRESULT(if inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            })
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point(l);
            if hudpill::on_track(x, y) {
                DRAGGING.store(true, Ordering::Relaxed);
                // SAFETY: Our own window captures the mouse until the button is released.
                unsafe {
                    SetCapture(hwnd);
                }
                send(x);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE if DRAGGING.load(Ordering::Relaxed) => {
            send(point(l).0);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if DRAGGING.swap(false, Ordering::Relaxed) {
                send(point(l).0);
                // SAFETY: Releases the capture taken above.
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            LRESULT(0)
        }
        // SAFETY: Default handling for our own window.
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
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
}
