//! The Dynamic Island overlay: a click-through window at the top centre that draws the
//! spring-morphing island of `whirlpool_core::dynisland` for charging, Wi-Fi and Bluetooth events
//! and the expanded media card.
//!
//! The shape, glow and icons are one picture painted by the core (so the settings preview shows
//! the same pixels); words are DirectWrite labels laid over it. The window exists only while the
//! island is away from rest: when it has shrunk back, the window is destroyed and the dock's frame
//! timer is killed, so an idle dock pays nothing for it.

use std::collections::HashMap;

use anyhow::{Context, Result};
use whirlpool_core::dynisland::{self, Align, Island};
use whirlpool_shell::icons::IconImage;
use windows::{
    UI::Composition::{ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual, Visual},
    Win32::{
        Foundation::{HWND, RECT},
        System::WinRT::Composition::ICompositorDesktopInterop,
        UI::WindowsAndMessaging::{
            DestroyWindow, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_SHOWWINDOW, SetWindowPos, ShowWindow,
        },
    },
    core::Interface,
};
use windows_numerics::{Vector2, Vector3};

use crate::{
    charge::sprite,
    gfx::{Gfx, Ink, LabelBrush},
    hud,
};

/// Logical pixels between the screen's top edge and the island.
/// Shared with the volume and brightness pill, so both open from the same top-centre slot.
pub(crate) const TOP_GAP: f32 = 6.0;

pub struct Pop {
    hwnd: HWND,
    target: DesktopWindowTarget,
    scale: f32,
    texts: HashMap<(String, u32, bool, u32), LabelBrush>,
}

impl Pop {
    pub fn open(gfx: &Gfx) -> Result<Self> {
        let monitor = whirlpool_shell::system::primary_monitor().context("no monitor")?;
        let scale = monitor.scale.max(1.0);
        let width = ((360.0 + 2.0 * dynisland::MARGIN) * scale).ceil() as i32;
        let height = ((148.0 + 2.0 * dynisland::MARGIN) * scale).ceil() as i32;
        let centre = (monitor.screen.left + monitor.screen.right) / 2;
        let top = monitor.screen.top + ((TOP_GAP - dynisland::MARGIN) * scale) as i32;
        let rect = RECT {
            left: centre - width / 2,
            top,
            right: centre + (width - width / 2),
            bottom: top + height,
        };
        let hwnd = hud::create_window(rect, false)?;
        let attach = || -> Result<DesktopWindowTarget> {
            // SAFETY: `hwnd` is the live window created above.
            Ok(unsafe {
                gfx.compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(hwnd, true)?
            })
        };
        let target = match attach() {
            Ok(target) => target,
            Err(error) => {
                // SAFETY: Our own window, created above.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error);
            }
        };
        // SAFETY: Our own window, shown without the focus and kept above full-screen windows.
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
            scale,
            texts: HashMap::new(),
        })
    }

    /// Paints the island as it is now and swaps it in.
    pub fn draw(&mut self, gfx: &Gfx, island: &Island) -> Result<()> {
        let c = &gfx.compositor;
        let root: ContainerVisual = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))?;

        let canvas = dynisland::paint(island, self.scale);
        let body = sprite(
            gfx,
            &IconImage {
                width: canvas.width,
                height: canvas.height,
                bgra: canvas.bgra,
            },
        )?;
        root.Children()?.InsertAtTop(&body)?;

        let s = self.scale;
        let (w, _, _) = island.shape();
        let left = (360.0 / 2.0 + dynisland::MARGIN - w / 2.0) * s;
        let top = dynisland::MARGIN * s;
        let alpha = island.content_alpha();
        if alpha > 0.02 {
            for slot in dynisland::text_slots(island) {
                let key = (
                    slot.text.clone(),
                    slot.size.to_bits(),
                    slot.bold,
                    slot.max_width.to_bits(),
                );
                if !self.texts.contains_key(&key) {
                    if self.texts.len() > 24 {
                        self.texts.clear();
                    }
                    let label = gfx.text_brush_fitted(
                        &slot.text,
                        s,
                        slot.size,
                        slot.bold,
                        Ink::Light,
                        slot.max_width * s,
                    )?;
                    self.texts.insert(key.clone(), label);
                }
                let label = &self.texts[&key];
                let region = slot.max_width * s;
                let x = match slot.align {
                    Align::Left => 0.0,
                    Align::Right => (region - label.width).max(0.0),
                    Align::Center => ((region - label.width) / 2.0).max(0.0),
                };
                let visual: SpriteVisual = c.CreateSpriteVisual()?;
                visual.SetBrush(&label.brush)?;
                visual.SetSize(Vector2::new(label.width, label.height))?;
                let as_visual: Visual = visual.cast()?;
                as_visual.SetOffset(Vector3::new(left + slot.x * s + x, top + slot.y * s, 0.0))?;
                as_visual.SetOpacity((slot.strength * alpha).clamp(0.0, 1.0))?;
                root.Children()?.InsertAtTop(&visual)?;
            }
        }
        self.target.SetRoot(&root)?;
        Ok(())
    }
}

impl Drop for Pop {
    fn drop(&mut self) {
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
