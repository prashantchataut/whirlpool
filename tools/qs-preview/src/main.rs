//! `qs-preview [--page main|wifi|bt|hotspot|cast] [--clicks "x,y;x,y"] [--scroll dy] [--out file.png]`
//!
//! Draws the real `qs_view` over the Sakura Serenity wallpaper at 1440x900, with the same frosted
//! backdrop the Windows panel gets from `design::Backdrop`, and writes a screenshot. Clicks are
//! injected as pointer events, so what the panel does with them is what a user would see.
#![allow(dead_code, clippy::all)]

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
use whirlpool_core::glass::Image;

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
            // Demo rows for the screenshot harness only; the production panel never invents these.
            use whirlpool_core::netinfo::{Bluetooth, Device, DeviceKind, Network, Wifi};
            let net = |ssid: &str, signal, secured, saved| Network {
                ssid: ssid.to_owned(),
                signal,
                secured,
                saved,
                real: true,
            };
            let wifi = Wifi {
                connected: Some(0),
                networks: vec![
                    net("Sakura_Studio_5G", 92, true, true),
                    net("Whirlpool_Mesh_6E", 71, true, true),
                    net("Office_Fiber_5G", 55, true, false),
                    net("Cafe_Guest", 38, false, false),
                    net("iPhone_Hotspot", 24, true, true),
                ],
            };
            let dev = |name: &str, battery, kind| Device {
                name: name.to_owned(),
                battery,
                kind,
                real: true,
            };
            let bt = Bluetooth {
                connected: Some(0),
                devices: vec![
                    dev("Sony WH-1000XM5", Some(92), DeviceKind::Headphones),
                    dev("Keychron K2", None, DeviceKind::Keyboard),
                    dev("MX Master 3S", None, DeviceKind::Mouse),
                ],
            };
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
                scroll,
                out,
                log: Vec::new(),
                slot: Default::default(),
            }))
        }),
    )
}
