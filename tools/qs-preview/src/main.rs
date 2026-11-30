//! `qs-preview [--page main|wifi|bt|hotspot|cast] [--clicks "x,y;x,y"] [--scroll dy] [--out file.png]`
//!
//! Draws the real `qs_view` over the Sakura Serenity wallpaper at 1440x900, with the same frosted
//! backdrop the Windows panel gets from `design::Backdrop`, and writes a screenshot. Clicks are
//! injected as pointer events, so what the panel does with them is what a user would see.
#![allow(dead_code, clippy::all)]

#[path = "../../../apps/settings/src/banner.rs"]
mod banner;
#[path = "../../../apps/settings/src/design.rs"]
mod design;
#[path = "../../../apps/settings/src/icons.rs"]
mod icons;
#[path = "../../../apps/settings/src/qs_view.rs"]
mod qs_view;
#[path = "../../../apps/settings/src/ui.rs"]
mod ui;

use std::{fs::File, io::BufReader, sync::Arc};

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};
use whirlpool_core::{glass::Image, netinfo};

const W: f32 = 1440.0;
const H: f32 = 900.0;

fn wallpaper() -> Image {
    let path =
        std::env::var("WP").unwrap_or_else(|_| "assets/wallpapers/sakura-serenity.jpg".into());
    let mut dec = jpeg_decoder::Decoder::new(BufReader::new(File::open(path).expect("wallpaper")));
    let px = dec.decode().expect("decode");
    let info = dec.info().expect("info");
    let (sw, sh) = (info.width as usize, info.height as usize);
    // Cover-fit crop into 1440x900.
    let scale = (W as f32 / sw as f32).max(H as f32 / sh as f32);
    let (cw, ch) = ((W / scale) as usize, (H / scale) as usize);
    let (ox, oy) = ((sw - cw) / 2, (sh - ch) / 2);
    let mut out = Image::new(W as usize, H as usize);
    for y in 0..H as usize {
        for x in 0..W as usize {
            let sx = ox + (x as f32 / scale) as usize;
            let sy = oy + (y as f32 / scale) as usize;
            let i = (sy.min(sh - 1) * sw + sx.min(sw - 1)) * 3;
            let o = (y * W as usize + x) * 4;
            out.rgba[o..o + 4].copy_from_slice(&[px[i], px[i + 1], px[i + 2], 255]);
        }
    }
    out
}

struct App {
    model: qs_view::Model,
    look: qs_view::Look,
    wall: egui::TextureHandle,
    backdrop: Option<design::Backdrop>,
    shot: Image,
    frame: u32,
    clicks: Vec<egui::Pos2>,
    scroll: f32,
    out: String,
    log: Vec<String>,
    slot: Arc<std::sync::Mutex<Option<Arc<egui::ColorImage>>>>,
    scene: Option<String>,
    banner: banner::Banner,
    hud: Option<egui::TextureHandle>,
}

impl App {
    fn panel_rect() -> Rect {
        let h = qs_view::panel_height();
        Rect::from_min_size(
            pos2(W - qs_view::WIDTH - 12.0, H - 52.0 - 8.0 - h),
            vec2(qs_view::WIDTH, h),
        )
    }
}

impl App {
    /// The v4.5 scenes: the HUD pill, each Dynamic Island state, the bottom bar with quick settings
    /// open, and the main settings layout. Fixtures here (titles, names) exist only in this tool.
    fn draw_scene(&mut self, ui: &mut egui::Ui, scene: &str) {
        use whirlpool_core::{dynisland::Glow, hudpill, livewall::Kind};
        let ctx = ui.ctx().clone();
        let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(W, H));
        let painter = ui.painter().clone();
        let accent = [0xe2, 0xc1, 0xcd];
        painter.image(
            self.wall.id(),
            full,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let mut capture_at = 40;
        match scene {
            "hud" => {
                if self.hud.is_none() {
                    let make = |name: &str, pill: hudpill::Pill| {
                        let (w, h, bgra) = hudpill::paint(&pill, 2.0);
                        let rgba: Vec<u8> = bgra
                            .chunks_exact(4)
                            .flat_map(|p| [p[2], p[1], p[0], p[3]])
                            .collect();
                        ctx.load_texture(
                            name,
                            egui::ColorImage::from_rgba_premultiplied(
                                [w as usize, h as usize],
                                &rgba,
                            ),
                            egui::TextureOptions::LINEAR,
                        )
                    };
                    self.hud = Some(make(
                        "hud-volume",
                        hudpill::Pill {
                            fraction: 0.48,
                            glyph: hudpill::Glyph::Speaker {
                                steps: 2,
                                muted: false,
                            },
                            accent,
                        },
                    ));
                    let sun = make(
                        "hud-sun",
                        hudpill::Pill {
                            fraction: 0.72,
                            glyph: hudpill::Glyph::Sun,
                            accent,
                        },
                    );
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("sun"), sun));
                }
                let sun: Option<egui::TextureHandle> =
                    ctx.data(|d| d.get_temp(egui::Id::new("sun")));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                for (tex, y) in [(self.hud.as_ref(), 330.0), (sun.as_ref(), 450.0)] {
                    if let Some(tex) = tex {
                        let size = tex.size_vec2();
                        painter.image(
                            tex.id(),
                            Rect::from_center_size(pos2(W / 2.0, y), size),
                            uv,
                            Color32::WHITE,
                        );
                    }
                }
            }
            s if s.starts_with("island-") || s == "bar" || s.starts_with("live-") => {
                if self.frame == 0 {
                    match s {
                        "island-charging" => self.banner.set_charging(true),
                        "island-aurora" => {
                            self.banner.island.glow = Glow::Aurora;
                            self.banner.set_charging(true);
                        }
                        "island-wifi" => self.banner.test_notice(Some("Home_5G_Ultra")),
                        "island-bt" => {
                            self.banner.test_notice(None);
                            self.banner.test_notice(None);
                        }
                        "island-expanded" => {
                            let info = &mut self.banner.island.info;
                            info.playing = true;
                            info.title = "Midnight Drive".into();
                            info.artist = "Whirlpool Sessions".into();
                            info.progress = 0.42;
                            info.wifi_bars = 4;
                            self.banner.island.toggle_expanded();
                        }
                        _ => {}
                    }
                }
                if s == "island-expanded" {
                    let t = ctx.input(|i| i.time) as f32;
                    self.banner.island.info.levels =
                        std::array::from_fn(|i| 0.5 + 0.45 * (t * 5.0 + i as f32 * 1.7).sin());
                }
                if s.starts_with("island-") && s != "island-idle" {
                    capture_at = 24;
                }
                let live = match s {
                    "live-sakura" => Some(Kind::Sakura),
                    "live-kyoto" => Some(Kind::Kyoto),
                    _ => None,
                };
                let area = Rect::from_center_size(full.center(), vec2(1280.0, 720.0));
                let wall = self.wall.clone();
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                    self.banner.show(
                        ui,
                        &banner::Scene {
                            wallpaper: Some(&wall),
                            live,
                            accent,
                            ssid: None,
                            battery: Some(88),
                            quick_open: s == "bar",
                            controls: false,
                            max_width: 1280.0,
                        },
                    );
                });
            }
            "settings" => {
                let palette = ui::Palette::for_mode(true);
                painter.rect_filled(full, CornerRadius::ZERO, palette.window);
                let side = Rect::from_min_max(pos2(0.0, 0.0), pos2(220.0, H));
                painter.rect_filled(side, CornerRadius::ZERO, palette.sidebar);
                painter.line_segment(
                    [side.right_top(), side.right_bottom()],
                    Stroke::new(1.0, palette.border),
                );
                painter.text(
                    pos2(20.0, 34.0),
                    egui::Align2::LEFT_CENTER,
                    "Whirlpool",
                    ui::heading(18.0),
                    palette.text,
                );
                let badge = Rect::from_min_size(pos2(118.0, 25.0), vec2(34.0, 18.0));
                painter.rect_filled(badge, CornerRadius::same(9), ui::ACCENT);
                painter.text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    "v4.5",
                    ui::heading(10.5),
                    ui::INK,
                );
                let search = Rect::from_min_size(pos2(14.0, 62.0), vec2(192.0, 34.0));
                painter.rect_filled(
                    search,
                    CornerRadius::same(10),
                    Color32::from_white_alpha(14),
                );
                icons::paint(
                    &painter,
                    Rect::from_center_size(
                        search.left_center() + vec2(16.0, 0.0),
                        vec2(15.0, 15.0),
                    ),
                    icons::Icon::Search,
                    palette.muted,
                );
                painter.text(
                    search.left_center() + vec2(32.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "Search settings",
                    egui::FontId::proportional(13.0),
                    palette.muted,
                );
                let tabs = [
                    ("Wallpapers & Live Themes", icons::Icon::Palette),
                    ("Dynamic Island", icons::Icon::Bar),
                    ("Dock & Bottom Bar", icons::Icon::Dock),
                    ("Quick Settings & HUD", icons::Icon::Sparkle),
                    ("Network & Bluetooth", icons::Icon::Wifi),
                    ("Performance & System", icons::Icon::System),
                ];
                for (i, (label, icon)) in tabs.into_iter().enumerate() {
                    let y = 118.0 + i as f32 * 42.0 + if i >= 3 { 22.0 } else { 0.0 };
                    if i == 0 || i == 3 {
                        painter.text(
                            pos2(22.0, y - 14.0),
                            egui::Align2::LEFT_CENTER,
                            if i == 0 { "CUSTOMIZE" } else { "SYSTEM" },
                            ui::heading(10.5),
                            palette.muted,
                        );
                    }
                    let row = Rect::from_min_size(pos2(12.0, y), vec2(196.0, 38.0));
                    let selected = i == 0;
                    if selected {
                        painter.rect_filled(
                            row,
                            CornerRadius::same(10),
                            ui::ACCENT.gamma_multiply(0.20),
                        );
                    }
                    let ink = if selected {
                        palette.accent_ink
                    } else {
                        palette.text
                    };
                    icons::paint(
                        &painter,
                        Rect::from_center_size(
                            row.left_center() + vec2(24.0, 0.0),
                            vec2(20.0, 20.0),
                        ),
                        icon,
                        ink,
                    );
                    painter.text(
                        row.left_center() + vec2(46.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(13.5),
                        ink,
                    );
                }
                let area = Rect::from_min_max(pos2(252.0, 26.0), pos2(W - 40.0, H));
                let wall = self.wall.clone();
                let banner = &mut self.banner;
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
                    ui.label(
                        egui::RichText::new("Wallpapers & Live Themes")
                            .font(ui::heading(28.0))
                            .color(palette.text),
                    );
                    ui.label(
                        egui::RichText::new(
                            "4K and live animated wallpapers, with a live preview of your desktop",
                        )
                        .size(13.5)
                        .color(palette.muted),
                    );
                    ui.add_space(14.0);
                    banner.show(
                        ui,
                        &banner::Scene {
                            wallpaper: Some(&wall),
                            live: Some(Kind::Sakura),
                            accent,
                            ssid: None,
                            battery: Some(88),
                            quick_open: false,
                            controls: true,
                            max_width: 640.0,
                        },
                    );
                    ui.add_space(16.0);
                    ui::card(ui, Some("Live wallpapers"), |ui| {
                        for (n, kind) in Kind::ALL.into_iter().enumerate() {
                            if n > 0 {
                                ui::divider(ui);
                            }
                            ui::row(ui, kind.title(), Some(kind.blurb()), 150.0, |ui| {
                                if n == 0 {
                                    ui::push(ui, "Live · Turn off", None);
                                } else {
                                    ui::push(ui, "Apply live", Some(ui::ACCENT));
                                }
                            });
                        }
                    });
                });
            }
            _ => {}
        }
        self.frame += 1;
        if self.frame == capture_at {
            let slot = self.slot.clone();
            let c2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    *slot.lock().unwrap() = Some(img);
                    c2.request_repaint();
                }),
            ));
        }
        let shot = self.slot.lock().unwrap().take();
        if let Some(img) = shot {
            save(&self.out, &img);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Frame 6 onward: one click every 6 frames (move, press, release).
        let f = self.frame;
        if f >= 6 {
            let n = ((f - 6) / 6) as usize;
            let phase = (f - 6) % 6;
            if let Some(&p) = self.clicks.get(n) {
                match phase {
                    0 => raw.events.push(egui::Event::PointerMoved(p)),
                    2 => raw.events.push(egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    }),
                    3 => raw.events.push(egui::Event::PointerButton {
                        pos: p,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    }),
                    _ => {}
                }
            }
        }
        let scroll_at = 6 + 6 * self.clicks.len() as u32 + 2;
        if self.scroll != 0.0 && f == scroll_at {
            raw.events
                .push(egui::Event::PointerMoved(Self::panel_rect().center()));
        }
        if self.scroll != 0.0 && f == scroll_at + 2 {
            raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -self.scroll),
                modifiers: Default::default(),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
            });
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(scene) = self.scene.clone() {
            self.draw_scene(ui, &scene);
            return;
        }
        let ctx = ui.ctx().clone();
        let full = Rect::from_min_size(pos2(0.0, 0.0), vec2(W, H));
        let painter = ui.painter().clone();
        painter.image(
            self.wall.id(),
            full,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        // Bottom bar stand-in, so the panel sits where it does on a real desktop.
        painter.rect_filled(
            Rect::from_min_max(pos2(0.0, H - 52.0), pos2(W, H)),
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(26, 20, 30, 173),
        );

        let rect = Self::panel_rect();
        if self.backdrop.is_none() {
            // The screen behind the panel, cropped like `chrome::capture` does, then frosted.
            let (x0, y0, w, h) = (
                rect.left() as usize,
                rect.top() as usize,
                rect.width() as usize,
                rect.height() as usize,
            );
            let mut crop = Image::new(w, h);
            for y in 0..h {
                let s = ((y0 + y) * W as usize + x0) * 4;
                crop.rgba[y * w * 4..(y + 1) * w * 4]
                    .copy_from_slice(&self.shot.rgba[s..s + w * 4]);
            }
            self.backdrop = Some(design::Backdrop::new(&ctx, Some(crop), 2, 8));
        }
        let panel = ui.painter().clone();
        design::drop_shadow(&panel, rect, qs_view::RADIUS, 28, 10, 90);
        // Same glass as quick.rs: frosted screen, tinted wash, 1 px border.
        let clip = panel.with_clip_rect(rect);
        self.backdrop
            .as_ref()
            .unwrap()
            .paint(&clip, rect, self.look.surface, self.look.surface);
        // Round the corners by masking with the wallpaper corners.
        let r = f32::from(qs_view::RADIUS);
        panel.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(qs_view::RADIUS),
            Stroke::new(1.0, Color32::from_white_alpha(31)),
            StrokeKind::Inside,
        );
        let _ = r;

        let events = ui
            .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                qs_view::paint(ui, &mut self.model, &self.look, rect, 1.0)
            })
            .inner;
        for e in events {
            self.log.push(format!("{e:?}"));
        }
        self.frame += 1;
        let last = 6 + 6 * self.clicks.len() as u32 + 30;
        if self.frame == last {
            let slot = self.slot.clone();
            let c2 = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::ScreenshotCallback::new(move |img| {
                    *slot.lock().unwrap() = Some(img);
                    c2.request_repaint();
                }),
            ));
        }
        let shot = self.slot.lock().unwrap().take();
        if let Some(img) = shot {
            save(&self.out, &img);
            for l in &self.log {
                println!("EVENT {l}");
            }
            println!(
                "page={:?} wifi_on={} bt_on={} night={} dnd={} airplane={} glow={:?} hotspot={} saver={} share={:?}",
                self.model.page,
                self.model.wifi_on,
                self.model.bt_on,
                self.model.night_light,
                self.model.dnd,
                self.model.airplane,
                self.model.glow,
                self.model.hotspot,
                self.model.battery_saver,
                self.model.share
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

fn save(path: &str, img: &Arc<egui::ColorImage>) {
    let file = File::create(path).expect("out");
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(file),
        img.width() as u32,
        img.height() as u32,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("hdr");
    let data: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    w.write_image_data(&data).expect("png");
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let out = get("--out").unwrap_or_else(|| "qs.png".into());
    let page = get("--page").unwrap_or_else(|| "main".into());
    let clicks: Vec<egui::Pos2> = get("--clicks")
        .map(|s| {
            s.split(';')
                .filter_map(|p| {
                    p.split_once(',')
                        .map(|(x, y)| pos2(x.parse().unwrap(), y.parse().unwrap()))
                })
                .collect()
        })
        .unwrap_or_default();
    let scene = get("--scene");
    let scroll: f32 = get("--scroll").and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([W, H])
            .with_decorations(false)
            .with_resizable(false),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "qs-preview",
        options,
        Box::new(move |cc| {
            ui::install_theme(&cc.egui_ctx);
            let shot = wallpaper();
            let wall = cc.egui_ctx.load_texture(
                "wall",
                egui::ColorImage::from_rgba_unmultiplied([shot.width, shot.height], &shot.rgba),
                egui::TextureOptions::LINEAR,
            );
            // Fixtures for the screenshots only: this tool is never part of the app.
            let net = |ssid: &str, signal| netinfo::Network {
                ssid: ssid.to_owned(),
                signal,
                secured: true,
                saved: false,
            };
            let wifi = netinfo::merge_wifi(
                Some(("Home_5G_Ultra".into(), 92)),
                vec![net("Studio_5G", 78), net("Neighbour_2G", 41)],
                &["Studio_5G".to_owned()],
            );
            let bt = netinfo::merge_bluetooth(&[netinfo::BtEntry {
                name: "Sony WH-1000XM5".into(),
                connected: true,
                remembered: true,
                battery: Some(92),
            }]);
            let mut model = qs_view::Model::new(wifi, bt);
            model.page = match page.as_str() {
                "wifi" => qs_view::Page::Wifi,
                "bt" => qs_view::Page::Bluetooth,
                "hotspot" => qs_view::Page::Hotspot,
                "cast" => {
                    model.displays = vec!["Living Room TV".into(), "Bedroom Display".into()];
                    qs_view::Page::Cast
                }
                _ => qs_view::Page::Main,
            };
            Ok(Box::new(App {
                model,
                look: qs_view::Look::sakura(),
                wall,
                backdrop: None,
                shot,
                frame: 0,
                clicks,
                scene,
                banner: banner::Banner::new(),
                hud: None,
                scroll,
                out,
                log: Vec::new(),
                slot: Default::default(),
            }))
        }),
    )
}
