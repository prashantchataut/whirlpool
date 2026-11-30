//! The charging animations. Two styles:
//!
//! - **Glow Edge** (`ChargingStyle::Edge`, the default): the edges of the
//!   screen glow like liquid glass, green when the battery is healthy, yellow
//!   in the middle and orange when it is low.
//! - **Aurora**: slow ribbons of colour drift across the top of the screen.
//!
//! They play when the charger is plugged in, never at startup. The glows are
//! drawn at a quarter of the resolution and stretched by the compositor: they
//! are blurry on purpose, and a 4K screen costs a few hundred kilobytes.
//!
//! Cost: nothing while it is away. Three bitmaps are drawn once, the
//! compositor runs every keyframe, and the click-through window is destroyed
//! when the animation ends. The dock only checks, every 50 ms of those few
//! seconds, whether it has finished.

use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use whirlpool_shell::icons::IconImage;
use windows::{
    Foundation::TimeSpan,
    UI::Composition::{
        CompositionBitmapInterpolationMode, CompositionEasingFunction, CompositionStretch,
        Compositor, ContainerVisual, Desktop::DesktopWindowTarget, ScalarKeyFrameAnimation,
        SpriteVisual, Vector3KeyFrameAnimation,
    },
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, WinRT::Composition::ICompositorDesktopInterop},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_SHOWNOACTIVATE,
            ShowWindow, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{HSTRING, Interface, h, w},
};
use windows_numerics::{Vector2, Vector3};

use crate::gfx::Gfx;

use whirlpool_config::ChargingStyle;

pub struct Charge {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    started: Instant,
    /// Seconds from the first frame to the window's destruction.
    total: f32,
}

impl Charge {
    /// Plays the animation of `style` for a battery at `percent`.
    pub fn play(gfx: &Gfx, percent: u8, style: ChargingStyle) -> Option<Self> {
        match Self::build(gfx, percent, style) {
            Ok(charge) => Some(charge),
            Err(error) => {
                whirlpool_shell::log::line(&format!("carga: {error:#}"));
                None
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.started.elapsed() >= Duration::from_secs_f32(self.total)
    }

    fn build(gfx: &Gfx, percent: u8, style: ChargingStyle) -> Result<Self> {
        let monitor = whirlpool_shell::system::primary_monitor().context("sin monitor")?;
        let scale = monitor.scale.max(1.0);
        let (rect, total) = match style {
            ChargingStyle::Edge => (monitor.screen, 3.6),
            ChargingStyle::Aurora => (
                RECT {
                    bottom: monitor.screen.top + (300.0 * scale) as i32,
                    ..monitor.screen
                },
                4.4,
            ),
        };
        let (width, height) = (
            (rect.right - rect.left) as f32,
            (rect.bottom - rect.top) as f32,
        );

        let hwnd = create_window(rect)?;
        let built = || -> Result<DesktopWindowTarget> {
            // SAFETY: `hwnd` is the live window created above.
            let target = unsafe {
                gfx.compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(hwnd, true)?
            };
            let root = match style {
                ChargingStyle::Edge => edge_scene(gfx, width, height, percent, scale)?,
                ChargingStyle::Aurora => aurora_scene(gfx, width, height, percent, scale)?,
            };
            target.SetRoot(&root)?;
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
        // SAFETY: Our own window; shown without taking the focus.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(Self {
            hwnd,
            _target: target,
            started: Instant::now(),
            total,
        })
    }
}

impl Drop for Charge {
    fn drop(&mut self) {
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/* ------------------------------------------------------------ Animation */

pub(crate) fn span(seconds: f32) -> TimeSpan {
    TimeSpan {
        Duration: (f64::from(seconds) * 1e7) as i64,
    }
}

pub(crate) fn scalar(
    c: &Compositor,
    keys: &[(f32, f32)],
    delay: f32,
    ease: &CompositionEasingFunction,
) -> Result<ScalarKeyFrameAnimation> {
    let end = keys.last().map_or(1.0, |key| key.0).max(0.01);
    let animation = c.CreateScalarKeyFrameAnimation()?;
    animation.SetDuration(span(end))?;
    animation.SetDelayTime(span(delay))?;
    for &(time, value) in keys {
        animation.InsertKeyFrameWithEasingFunction(time / end, value, ease)?;
    }
    Ok(animation)
}

pub(crate) fn vector(
    c: &Compositor,
    keys: &[(f32, Vector3)],
    delay: f32,
    ease: &CompositionEasingFunction,
) -> Result<Vector3KeyFrameAnimation> {
    let end = keys.last().map_or(1.0, |key| key.0).max(0.01);
    let animation = c.CreateVector3KeyFrameAnimation()?;
    animation.SetDuration(span(end))?;
    animation.SetDelayTime(span(delay))?;
    for &(time, value) in keys {
        animation.InsertKeyFrameWithEasingFunction(time / end, value, ease)?;
    }
    Ok(animation)
}

pub(crate) fn uniform(value: f32) -> Vector3 {
    Vector3::new(value, value, 1.0)
}

pub(crate) fn sprite(gfx: &Gfx, image: &IconImage) -> Result<SpriteVisual> {
    let c = &gfx.compositor;
    let brush = c.CreateSurfaceBrushWithSurface(&gfx.image_surface(image)?)?;
    brush.SetStretch(CompositionStretch::None)?;
    brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
    let sprite = c.CreateSpriteVisual()?;
    sprite.SetBrush(&brush)?;
    sprite.SetSize(Vector2::new(image.width as f32, image.height as f32))?;
    Ok(sprite)
}

/* ------------------------------------------------------------- Bitmaps */

pub(crate) type Rgba = [f32; 4];

pub(crate) fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn to_image(
    width: u32,
    height: u32,
    mut sample: impl FnMut(u32, u32) -> Rgba,
) -> IconImage {
    let mut bgra = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let [r, g, b, a] = sample(x, y);
            bgra.extend_from_slice(&[
                (b.clamp(0.0, 1.0) * 255.0).round() as u8,
                (g.clamp(0.0, 1.0) * 255.0).round() as u8,
                (r.clamp(0.0, 1.0) * 255.0).round() as u8,
                (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
    }
    IconImage {
        width,
        height,
        bgra,
    }
}

/* -------------------------------------------------- Battery colours */

/// Green when the battery is healthy, yellow in the middle, orange when low.
fn level_color(percent: u8) -> [f32; 3] {
    match percent {
        0..=20 => [1.0, 0.50, 0.12],
        21..=59 => [1.0, 0.80, 0.18],
        _ => [0.28, 0.90, 0.48],
    }
}

/// A sprite of `image` stretched to `width` x `height` (for soft bitmaps
/// drawn at a fraction of their size).
fn stretched(gfx: &Gfx, image: &IconImage, width: f32, height: f32) -> Result<SpriteVisual> {
    let c = &gfx.compositor;
    let brush = c.CreateSurfaceBrushWithSurface(&gfx.image_surface(image)?)?;
    brush.SetStretch(CompositionStretch::Fill)?;
    brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
    let sprite = c.CreateSpriteVisual()?;
    sprite.SetBrush(&brush)?;
    sprite.SetSize(Vector2::new(width, height))?;
    Ok(sprite)
}

pub(crate) fn ease_out(c: &Compositor) -> Result<CompositionEasingFunction> {
    Ok(
        c.CreateCubicBezierEasingFunction(Vector2::new(0.2, 0.9), Vector2::new(0.3, 1.0))?
            .cast()?,
    )
}

/* ------------------------------------------------------------ Capsule */

/* --------------------------------------------------------------- Edge */

#[derive(Clone, Copy)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// A band of liquid light along one edge, `long` x `depth` pixels (swapped
/// for the sides). The inner boundary wobbles like the surface of water, a
/// second faint band sits inside it like a refraction, and a soft bright rim
/// runs along the very edge.
fn edge_pixel(side: Side, along: f32, depth: f32, color: [f32; 3], seed: f32) -> Rgba {
    let wobble = 0.10 * (along * TAU * 2.0 + seed).sin()
        + 0.06 * (along * TAU * 5.0 + seed * 1.7).sin()
        + 0.03 * (along * TAU * 11.0 + seed * 0.4).sin();
    let _ = side;
    let d = (depth + wobble * 0.55).max(0.0);
    let body = (1.0 - smooth(0.0, 1.0, d)).powi(2) * 0.50;
    let rim = (-depth / 0.035).exp() * 0.85;
    let band = 0.16 * (-((d - 0.38) / 0.07).powi(2)).exp();
    let alpha = (body + rim + band).clamp(0.0, 1.0);
    let white = (rim * 0.55 + band * 0.4).min(0.75);
    let rgb = mix3(color, [1.0, 1.0, 1.0], white);
    [rgb[0] * alpha, rgb[1] * alpha, rgb[2] * alpha, alpha]
}

fn edge_image(side: Side, long: u32, depth: u32, color: [f32; 3], seed: f32) -> IconImage {
    let (w, h) = match side {
        Side::Top | Side::Bottom => (long, depth),
        Side::Left | Side::Right => (depth, long),
    };
    to_image(w, h, |x, y| {
        let (along, d) = match side {
            Side::Top => (x as f32 / w as f32, (y as f32 + 0.5) / h as f32),
            Side::Bottom => (x as f32 / w as f32, 1.0 - (y as f32 + 0.5) / h as f32),
            Side::Left => (y as f32 / h as f32, (x as f32 + 0.5) / w as f32),
            Side::Right => (y as f32 / h as f32, 1.0 - (x as f32 + 0.5) / w as f32),
        };
        edge_pixel(side, along, d, color, seed)
    })
}

fn edge_scene(
    gfx: &Gfx,
    width: f32,
    height: f32,
    percent: u8,
    scale: f32,
) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let linear: CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
    let out = ease_out(c)?;
    let root = c.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))?;
    let color = level_color(percent);
    let depth = (170.0 * scale).min(width.min(height) * 0.3).round();
    // Quarter resolution: the glow is soft, the compositor does the blur.
    let quarter = |value: f32| ((value / 4.0).ceil() as u32).max(4);
    let sides = [
        (Side::Top, 0.3f32),
        (Side::Bottom, 2.1),
        (Side::Left, 4.0),
        (Side::Right, 5.4),
    ];
    for (index, &(side, seed)) in sides.iter().enumerate() {
        let (long, w, h, rest, away) = match side {
            Side::Top => (
                width,
                width,
                depth,
                Vector3::new(0.0, 0.0, 0.0),
                Vector3::new(0.0, -depth * 0.55, 0.0),
            ),
            Side::Bottom => (
                width,
                width,
                depth,
                Vector3::new(0.0, height - depth, 0.0),
                Vector3::new(0.0, height - depth * 0.45, 0.0),
            ),
            Side::Left => (
                height,
                depth,
                height,
                Vector3::new(0.0, 0.0, 0.0),
                Vector3::new(-depth * 0.55, 0.0, 0.0),
            ),
            Side::Right => (
                height,
                depth,
                height,
                Vector3::new(width - depth, 0.0, 0.0),
                Vector3::new(width - depth * 0.45, 0.0, 0.0),
            ),
        };
        let image = edge_image(side, quarter(long), quarter(depth), color, seed);
        let strip = stretched(gfx, &image, w, h)?;
        strip.SetOffset(away)?;
        strip.SetOpacity(0.0)?;
        let delay = index as f32 * 0.06;
        strip.StartAnimation(
            h!("Offset"),
            &vector(c, &[(0.0, away), (1.0, rest)], delay, &out)?,
        )?;
        // Fade in, breathe, fade away.
        strip.StartAnimation(
            h!("Opacity"),
            &scalar(
                c,
                &[
                    (0.0, 0.0),
                    (0.8, 1.0),
                    (1.6, 0.72),
                    (2.4, 1.0),
                    (3.5 - delay, 0.0),
                ],
                delay,
                &linear,
            )?,
        )?;
        root.Children()?.InsertAtTop(&strip)?;
    }
    Ok(root)
}

/* --------------------------------------------------------------- Tide */

/* -------------------------------------------------------------- Bloom */

/* ------------------------------------------------------------- Aurora */

/// One soft ribbon: fades toward the bottom and the sides, with a slow swell.
fn aurora_image(w: u32, h: u32, color: [f32; 3], phase: f32) -> IconImage {
    to_image(w, h, |x, y| {
        let u = (x as f32 + 0.5) / w as f32;
        let v = (y as f32 + 0.5) / h as f32;
        let side = smooth(0.0, 0.28, u) * smooth(1.0, 0.72, u);
        let swell = 0.55 + 0.45 * (u * 6.2 + phase).sin();
        let fall = (1.0 - v).powf(1.7);
        let a = (0.62 * side * swell * fall).clamp(0.0, 1.0);
        [color[0] * a, color[1] * a, color[2] * a, a]
    })
}

fn aurora_scene(
    gfx: &Gfx,
    width: f32,
    height: f32,
    percent: u8,
    scale: f32,
) -> Result<ContainerVisual> {
    let c = &gfx.compositor;
    let linear: CompositionEasingFunction = c.CreateLinearEasingFunction()?.cast()?;
    let ease = c.CreateCubicBezierEasingFunction(Vector2::new(0.4, 0.0), Vector2::new(0.2, 1.0))?;
    let ease: CompositionEasingFunction = ease.cast()?;
    let root = c.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))?;
    let base = level_color(percent);
    let cool = mix3(base, [0.30, 0.80, 1.0], 0.55);
    let pale = mix3(base, [1.0, 1.0, 1.0], 0.45);
    let _ = scale;

    // (colour, width share, height share, drift from, drift to, delay, phase)
    let ribbons = [
        (base, 0.95f32, 1.00f32, -0.20f32, 0.05f32, 0.0f32, 0.0f32),
        (cool, 0.80, 0.78, 0.30, 0.05, 0.3, 2.1),
        (pale, 0.55, 0.52, -0.05, 0.40, 0.6, 4.0),
    ];
    for (color, wide, tall, from, to, delay, phase) in ribbons {
        let (w, h) = (width * wide, height * tall);
        let ribbon = stretched(gfx, &aurora_image(160, 40, color, phase), w, h)?;
        let start = Vector3::new(width * from, -h * 0.12, 0.0);
        let end = Vector3::new(width * to, 0.0, 0.0);
        ribbon.SetOffset(start)?;
        ribbon.SetOpacity(0.0)?;
        ribbon.StartAnimation(
            h!("Offset"),
            &vector(c, &[(0.0, start), (4.4, end)], delay, &ease)?,
        )?;
        ribbon.StartAnimation(
            h!("Opacity"),
            &scalar(
                c,
                &[(0.0, 0.0), (1.1, 1.0), (3.0, 0.9), (4.2, 0.0)],
                delay,
                &linear,
            )?,
        )?;
        root.Children()?.InsertAtTop(&ribbon)?;
    }
    Ok(root)
}

fn create_window(rect: RECT) -> Result<HWND> {
    static CLASS: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    let class = w!("WhirlpoolCharge");
    // SAFETY: The class is registered once; the window is destroyed by
    // `Charge::drop`, or by the caller if building the scene fails.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        CLASS.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(charge_proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
        });
        // Click-through: the animation never takes a click from what is under it.
        Ok(CreateWindowExW(
            WS_EX_LAYERED
                | WS_EX_TRANSPARENT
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

unsafe extern "system" fn charge_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Default handling for our own window.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edges_are_soft_and_premultiplied() {
        let edge = edge_image(Side::Top, 64, 16, level_color(15), 0.3);
        assert_eq!(edge.bgra.len(), 64 * 16 * 4);
        // The rim is brighter than the inside edge of the glow.
        assert!(edge.bgra[3] > edge.bgra[(15 * 64) * 4 + 3]);
        for pixel in edge.bgra.chunks_exact(4) {
            assert!(pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3]);
        }
    }

    #[test]
    fn the_colour_follows_the_level() {
        assert!(level_color(10)[0] > level_color(10)[1]);
        assert!(level_color(40)[0] > 0.9 && level_color(40)[1] > 0.7);
        assert!(level_color(90)[1] > level_color(90)[0]);
    }
}
