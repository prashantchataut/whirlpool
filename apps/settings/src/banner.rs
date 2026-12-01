//! The desktop preview banner at the top of the Wallpapers and Dynamic Island pages.
//!
//! A live 16:9 miniature of the desktop: the current wallpaper (with its live petals, mist or
//! embers when a live wallpaper is on), the Dynamic Island morphing exactly as the dock draws it
//! (the same `whirlpool_core::dynisland` code), the bottom bar with its status pill, and the quick
//! settings tint. Two buttons right under it preview the charging glow and an island notification.
//! It needs only egui and the core, so the preview tool renders the very same code.

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use whirlpool_core::{
    dynisland::{self, Align, Glow, Island, Notice},
    livewall::{self, Kind as Live, Shape as Particle},
};

use crate::{
    icons::{self, Icon},
    ui,
};

pub struct Banner {
    pub island: Island,
    texture: Option<TextureHandle>,
    step: usize,
    charging: bool,
}

impl Default for Banner {
    fn default() -> Self {
        Self::new()
    }
}

/// What the banner draws around the island.
pub struct Scene<'a> {
    pub wallpaper: Option<&'a TextureHandle>,
    pub live: Option<Live>,
    pub accent: [u8; 3],
    /// The connected network's name, when known, for the Wi-Fi notice.
    pub ssid: Option<&'a str>,
    /// Battery percent, when the PC has one.
    pub battery: Option<u8>,
    pub quick_open: bool,
    /// Draw the two preview buttons under the banner.
    pub controls: bool,
    /// Widest the banner may be, in points (640 gives the 1:1 miniature).
    pub max_width: f32,
}

impl Banner {
    #[must_use]
    pub fn new() -> Self {
        Self {
            island: Island::new(),
            texture: None,
            step: 0,
            charging: false,
        }
    }

    pub fn set_charging(&mut self, on: bool) {
        self.charging = on;
        self.island.hold_charging(on, 88);
    }

    pub fn test_notice(&mut self, ssid: Option<&str>) {
        let notice = match self.step % 3 {
            0 => Notice::Wifi {
                ssid: ssid.unwrap_or("Your Wi-Fi network").to_owned(),
            },
            1 => Notice::Bluetooth {
                name: "Your headphones".to_owned(),
                connected: true,
                battery: Some(82),
            },
            _ => Notice::Bluetooth {
                name: "Your headphones".to_owned(),
                connected: false,
                battery: None,
            },
        };
        self.step += 1;
        self.island.notify(notice);
    }

    pub fn show(&mut self, ui: &mut Ui, scene: &Scene<'_>) {
        let width = ui.available_width().min(scene.max_width);
        let height = width * 9.0 / 16.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let k = width / 640.0;
        let ppp = ui.ctx().pixels_per_point();
        let round = CornerRadius::same(16);

        // Wallpaper.
        match scene.wallpaper {
            Some(texture) => {
                painter.add(
                    egui::epaint::RectShape::filled(rect, round, Color32::WHITE).with_texture(
                        texture.id(),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    ),
                );
            }
            None => {
                painter.rect_filled(rect, round, Color32::from_rgb(0x2a, 0x20, 0x30));
            }
        }
        let inner = ui.painter_at(rect.shrink(0.5));
        let time = ui.input(|i| i.time) as f32;
        if let Some(kind) = scene.live {
            draw_live(&inner, rect, kind, time);
        }

        // Island.
        self.island.info.accent = scene.accent;
        if let Some(b) = scene.battery {
            self.island.info.battery = b;
        }
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let moving = self.island.tick(dt);
        let canvas = dynisland::paint(&self.island, k * ppp);
        let image = ColorImage::from_rgba_premultiplied(
            [canvas.width as usize, canvas.height as usize],
            &canvas
                .bgra
                .chunks_exact(4)
                .flat_map(|p| [p[2], p[1], p[0], p[3]])
                .collect::<Vec<u8>>(),
        );
        match &mut self.texture {
            Some(texture) => texture.set(image, TextureOptions::LINEAR),
            slot => {
                *slot = Some(
                    ui.ctx()
                        .load_texture("island-banner", image, TextureOptions::LINEAR),
                )
            }
        }
        if let Some(texture) = &self.texture {
            let at = pos2(
                rect.center().x - (360.0 / 2.0 + dynisland::MARGIN) * k,
                rect.top() + (8.0 - dynisland::MARGIN) * k,
            );
            let size = vec2(canvas.width as f32 / ppp, canvas.height as f32 / ppp);
            inner.image(
                texture.id(),
                Rect::from_min_size(at, size),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let (w, h, _) = self.island.shape();
        let island_rect = Rect::from_min_size(
            pos2(rect.center().x - w * k / 2.0, rect.top() + 8.0 * k),
            vec2(w * k, h * k),
        );
        let alpha = self.island.content_alpha();
        let text_painter = inner.with_clip_rect(island_rect);
        for slot in dynisland::text_slots(&self.island) {
            let origin = pos2(
                island_rect.left() + slot.x * k,
                island_rect.top() + slot.y * k,
            );
            let (anchor, at) = match slot.align {
                Align::Left => (Align2::LEFT_TOP, origin),
                Align::Right => (Align2::RIGHT_TOP, origin + vec2(slot.max_width * k, 0.0)),
                Align::Center => (
                    Align2::CENTER_TOP,
                    origin + vec2(slot.max_width * k / 2.0, 0.0),
                ),
            };
            let font = if slot.bold {
                ui::heading(slot.size * k)
            } else {
                FontId::proportional(slot.size * k)
            };
            text_painter.text(
                at,
                anchor,
                &slot.text,
                font,
                Color32::from_white_alpha((255.0 * (slot.strength * alpha).clamp(0.0, 1.0)) as u8),
            );
        }

        bottom_bar(&inner, rect, k, scene);
        if scene.quick_open {
            quick_card(&inner, rect, k, scene.accent);
        }
        painter.rect_stroke(
            rect,
            round,
            Stroke::new(1.0, Color32::from_white_alpha(28)),
            StrokeKind::Inside,
        );

        if scene.controls {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let label = if self.charging {
                    "Stop Charging Preview"
                } else {
                    "Preview Charging Glow"
                };
                if ui::push(ui, label, Some(ui::ACCENT)).clicked() {
                    self.set_charging(!self.charging);
                }
                let glow = match self.island.glow {
                    Glow::Edge => "Glow: Edge",
                    Glow::Aurora => "Glow: Aurora",
                };
                if ui::push(ui, glow, None).clicked() {
                    self.island.glow = match self.island.glow {
                        Glow::Edge => Glow::Aurora,
                        Glow::Aurora => Glow::Edge,
                    };
                }
                if ui::push(ui, "Test Island Notification", None).clicked() {
                    self.test_notice(scene.ssid);
                }
                let expand = if self.island.mode() == dynisland::Mode::Expanded {
                    "Collapse"
                } else {
                    "Expand"
                };
                if ui::push(ui, expand, None).clicked() {
                    self.island.toggle_expanded();
                }
            });
        }
        if moving || scene.live.is_some() || self.charging {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

fn tint(c: [u8; 3], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Petals, mist and embers over the picture, from `livewall::particles`.
fn draw_live(painter: &Painter, rect: Rect, kind: Live, t: f32) {
    let (w, h) = (rect.width(), rect.height());
    for p in livewall::particles(kind, t) {
        let c = rect.min + vec2(p.x * w, p.y * h);
        match p.shape {
            Particle::Petal => {
                let (rx, ry) = (p.size * h * 1.0, p.size * h * 0.55);
                let (sin, cos) = p.rotation.sin_cos();
                let points: Vec<Pos2> = (0..10)
                    .map(|i| {
                        let a = i as f32 / 10.0 * std::f32::consts::TAU;
                        // A teardrop: narrower toward one end.
                        let narrow = 0.65 + 0.35 * a.cos();
                        let (x, y) = (a.cos() * rx, a.sin() * ry * narrow);
                        pos2(c.x + x * cos - y * sin, c.y + x * sin + y * cos)
                    })
                    .collect();
                painter.add(Shape::convex_polygon(
                    points,
                    tint(p.tint, p.alpha),
                    Stroke::NONE,
                ));
            }
            Particle::Mist => {
                let r = p.size * w;
                for (scale, a) in [(1.0, 0.35), (0.72, 0.4), (0.45, 0.5)] {
                    painter.add(Shape::ellipse_filled(
                        c,
                        vec2(r * scale, r * scale * 0.28),
                        tint(p.tint, p.alpha * a),
                    ));
                }
            }
            Particle::Ember => {
                let r = (p.size * h).max(0.8);
                painter.circle_filled(c, r * 3.2, tint(p.tint, p.alpha * 0.16));
                painter.circle_filled(c, r, tint(p.tint, p.alpha));
            }
        }
    }
}

fn bottom_bar(painter: &Painter, rect: Rect, k: f32, scene: &Scene<'_>) {
    let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 30.0 * k), rect.max);
    painter.rect_filled(
        bar,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(26, 20, 30, 184),
    );
    painter.line_segment(
        [bar.left_top(), bar.right_top()],
        Stroke::new(1.0, Color32::from_white_alpha(31)),
    );
    // Centred app icons: squircles with a pill under the running ones.
    let tints = [
        [0xe2, 0xc1, 0xcd],
        [0x9a, 0xb8, 0xe8],
        [0xf0, 0xb4, 0x8a],
        [0xa8, 0xd8, 0xb8],
        [0xc8, 0xa8, 0xe8],
    ];
    let side = 18.0 * k;
    let gap = 8.0 * k;
    let total = tints.len() as f32 * side + (tints.len() as f32 - 1.0) * gap;
    for (i, c) in tints.iter().enumerate() {
        let x = bar.center().x - total / 2.0 + i as f32 * (side + gap);
        let icon = Rect::from_min_size(pos2(x, bar.top() + 3.5 * k), vec2(side, side));
        painter.rect_filled(icon, CornerRadius::same((5.0 * k) as u8), tint(*c, 0.92));
        if i < 3 {
            let (w, a) = if i == 0 {
                (7.0 * k, 0.95)
            } else {
                (2.2 * k, 0.6)
            };
            painter.rect_filled(
                Rect::from_center_size(
                    pos2(icon.center().x, bar.bottom() - 2.0 * k),
                    vec2(w, 1.6 * k),
                ),
                CornerRadius::same(2),
                tint(scene.accent, a),
            );
        }
    }
    // The right status pill: Wi-Fi, Bluetooth, volume, battery, clock and date.
    let pill_w = 112.0 * k;
    let pill = Rect::from_min_size(
        pos2(bar.right() - pill_w - 8.0 * k, bar.top() + 4.0 * k),
        vec2(pill_w, 22.0 * k),
    );
    painter.rect_filled(
        pill,
        CornerRadius::same((7.0 * k) as u8),
        Color32::from_white_alpha(20),
    );
    let white = Color32::from_rgb(0xf4, 0xf0, 0xf5);
    for (i, icon) in [Icon::Wifi, Icon::Bluetooth, Icon::Speaker]
        .into_iter()
        .enumerate()
    {
        icons::paint(
            painter,
            Rect::from_center_size(
                pill.left_center() + vec2((10.0 + i as f32 * 13.0) * k, 0.0),
                vec2(10.0 * k, 10.0 * k),
            ),
            icon,
            white,
        );
    }
    if let Some(b) = scene.battery {
        icons::paint(
            painter,
            Rect::from_center_size(
                pill.left_center() + vec2(50.0 * k, 0.0),
                vec2(9.0 * k, 9.0 * k),
            ),
            Icon::Bolt,
            tint(scene.accent, 1.0),
        );
        painter.text(
            pill.left_center() + vec2(56.0 * k, 0.0),
            Align2::LEFT_CENTER,
            format!("{b}%"),
            FontId::proportional(7.5 * k),
            white,
        );
    }
    painter.text(
        pos2(pill.right() - 6.0 * k, pill.center().y - 3.4 * k),
        Align2::RIGHT_CENTER,
        "21:52",
        ui::heading(7.5 * k),
        white,
    );
    painter.text(
        pos2(pill.right() - 6.0 * k, pill.center().y + 4.4 * k),
        Align2::RIGHT_CENTER,
        "Nov 30",
        FontId::proportional(6.0 * k),
        Color32::from_white_alpha(140),
    );
}

/// The quick settings panel's tint, as a miniature above the status pill.
fn quick_card(painter: &Painter, rect: Rect, k: f32, accent: [u8; 3]) {
    let card = Rect::from_min_size(
        pos2(
            rect.right() - 128.0 * k - 8.0 * k,
            rect.bottom() - 30.0 * k - 12.0 * k - 96.0 * k,
        ),
        vec2(128.0 * k, 96.0 * k),
    );
    painter.rect_filled(
        card,
        CornerRadius::same((14.0 * k) as u8),
        Color32::from_rgba_unmultiplied(28, 22, 30, 214),
    );
    painter.rect_stroke(
        card,
        CornerRadius::same((14.0 * k) as u8),
        Stroke::new(1.0, Color32::from_white_alpha(31)),
        StrokeKind::Inside,
    );
    let tile = |col: f32, row: f32, on: bool| {
        let r = Rect::from_min_size(
            card.min + vec2((8.0 + col * 58.0) * k, (8.0 + row * 26.0) * k),
            vec2(54.0 * k, 22.0 * k),
        );
        painter.rect_filled(
            r,
            CornerRadius::same((11.0 * k) as u8),
            if on {
                tint(accent, 1.0)
            } else {
                Color32::from_white_alpha(22)
            },
        );
        r
    };
    let wifi = tile(0.0, 0.0, true);
    icons::paint(
        painter,
        Rect::from_center_size(
            wifi.left_center() + vec2(11.0 * k, 0.0),
            vec2(9.0 * k, 9.0 * k),
        ),
        Icon::Wifi,
        ui::INK,
    );
    let bt = tile(1.0, 0.0, false);
    icons::paint(
        painter,
        Rect::from_center_size(
            bt.left_center() + vec2(11.0 * k, 0.0),
            vec2(9.0 * k, 9.0 * k),
        ),
        Icon::Bluetooth,
        Color32::from_white_alpha(200),
    );
    // A fat pill slider with the accent fill and a frosted thumb.
    let track = Rect::from_min_size(
        card.min + vec2(8.0 * k, 62.0 * k),
        vec2(112.0 * k, 22.0 * k),
    );
    painter.rect_filled(
        track,
        CornerRadius::same((11.0 * k) as u8),
        Color32::from_rgba_unmultiplied(18, 14, 22, 175),
    );
    let fill = Rect::from_min_size(track.min, vec2(track.width() * 0.62, track.height()));
    painter.rect_filled(
        fill,
        CornerRadius::same((11.0 * k) as u8),
        tint(accent, 1.0),
    );
    painter.circle_filled(
        pos2(fill.right() - 9.5 * k, track.center().y),
        9.5 * k,
        Color32::from_white_alpha(96),
    );
    icons::paint(
        painter,
        Rect::from_center_size(
            pos2(fill.right() - 9.5 * k, track.center().y),
            vec2(9.0 * k, 9.0 * k),
        ),
        Icon::Speaker,
        ui::INK,
    );
}
