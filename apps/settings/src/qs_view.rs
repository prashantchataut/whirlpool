//! The quick settings panel, drawn from a plain model.
//!
//! No Windows API in here: `quick.rs` owns the process, the radios and the screen capture, builds
//! a [`Model`], calls [`paint`] every frame and carries out the [`Event`]s it returns. The same
//! file is compiled by the Linux preview tool (`tools/qs-preview`), which is how the layout is
//! checked against the website's third showcase picture without a Windows machine.
//!
//! Every toggle flips *here*, in place, and says so in its subtitle; none of them opens the
//! Settings app. Only the gear in the header does that.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Response, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, pos2, text::LayoutJob, vec2,
};
use whirlpool_core::netinfo::{Bluetooth, Device, DeviceKind, Wifi};

use crate::{
    design,
    icons::{self, Icon},
    ui,
};

pub const WIDTH: f32 = whirlpool_core::tokens::QUICK_WIDTH.0;
const PAD: f32 = 14.0;
const GAP: f32 = 10.0;
const HEADER_H: f32 = 32.0;
const TILE_H: f32 = 60.0;
const GRID_MAX_H: f32 = 212.0;
const TRACK_H: f32 = 44.0;
const THUMB: f32 = 38.0;
const LABEL_W: f32 = 38.0;
/// Panel corner radius, matching the website (24 px).
pub const RADIUS: u8 = 24;

/// Total height of the panel.
pub fn panel_height() -> f32 {
    PAD + HEADER_H + GAP + GRID_MAX_H + 14.0 + TRACK_H + GAP + TRACK_H + PAD
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    Off,
    Edge,
    Aurora,
}

impl Glow {
    /// Glow Edge, then Aurora, then off, then round again.
    pub fn next(self) -> Self {
        match self {
            Self::Edge => Self::Aurora,
            Self::Aurora => Self::Off,
            Self::Off => Self::Edge,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Edge => "Glow Edge",
            Self::Aurora => "Aurora",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    Everyone,
    Contacts,
    Off,
}

impl Share {
    pub fn next(self) -> Self {
        match self {
            Self::Everyone => Self::Contacts,
            Self::Contacts => Self::Off,
            Self::Off => Self::Everyone,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Everyone => "Everyone",
            Self::Contacts => "Contacts",
            Self::Off => "Off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Wifi,
    Bluetooth,
    Hotspot,
    Cast,
}

/// What the panel shows and what it keeps while open.
#[derive(Clone, Debug)]
pub struct Model {
    pub page: Page,
    pub wifi_on: bool,
    pub wifi: Wifi,
    pub bt_on: bool,
    pub bt: Bluetooth,
    pub night_light: bool,
    pub dnd: bool,
    pub airplane: bool,
    pub hotspot: bool,
    pub battery_saver: bool,
    pub glow: Glow,
    pub share: Share,
    pub cast_scanning: bool,
    pub displays: Vec<String>,
    pub casting: Option<usize>,
    pub brightness: f32,
    pub volume: f32,
    pub muted: bool,
    /// Percent and charging, `None` on a desktop PC.
    pub battery: Option<(u8, bool)>,
    /// Wi-Fi and Bluetooth as they were before Airplane turned them off.
    before_airplane: (bool, bool),
}

impl Model {
    pub fn new(wifi: Wifi, bt: Bluetooth) -> Self {
        Self {
            page: Page::Main,
            wifi_on: true,
            wifi,
            bt_on: true,
            bt,
            night_light: false,
            dnd: false,
            airplane: false,
            hotspot: false,
            battery_saver: false,
            glow: Glow::Edge,
            share: Share::Everyone,
            cast_scanning: false,
            displays: Vec::new(),
            casting: None,
            brightness: 0.82,
            volume: 0.46,
            muted: false,
            battery: Some((88, true)),
            before_airplane: (true, true),
        }
    }
}

/// What the Windows side has to carry out. The model is already updated when one is returned.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    WifiPower(bool),
    /// A network Windows has a profile for (or an open one): connect without a password.
    WifiConnect(String),
    /// A secured network Windows has no profile for: hand over to the Windows picker.
    WifiNeedsPassword(String),
    BtPower(bool),
    BtConnect(String),
    NightLight(bool),
    Dnd(bool),
    Airplane(bool),
    Glow(Glow),
    Hotspot(bool),
    CastScan,
    CastTo(String),
    CastNative,
    BatterySaver(bool),
    Share(Share),
    Brightness(f32),
    Volume(f32),
    Mute(bool),
    OpenWhirlpool,
    OpenPower,
}

/// Every colour the panel draws with.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub surface: Color32,
    pub accent: Color32,
    pub ink: Color32,
    pub text: Color32,
    pub muted: Color32,
}

impl Look {
    /// Sakura Serenity: dusty blush on charcoal-plum glass.
    pub fn sakura() -> Self {
        Self {
            surface: Color32::from_rgba_unmultiplied(28, 22, 30, 184),
            accent: Color32::from_rgb(0xe2, 0xc1, 0xcd),
            ink: Color32::from_rgb(0x1e, 0x15, 0x1a),
            text: Color32::from_rgb(0xf8, 0xfa, 0xfc),
            muted: Color32::from_white_alpha(140),
        }
    }

    /// The same look leaning toward another wallpaper: `vivid` is its dominant colour and
    /// `average` its mean. The accent is the dominant colour washed toward white until it is a
    /// soft pastel, the ink is that colour pulled almost to black, and the glass takes a trace
    /// of the average. Contrast of ink on accent is kept at or above 4.5:1.
    pub fn from_wallpaper(vivid: [u8; 3], average: [u8; 3]) -> Self {
        use whirlpool_core::tint;
        let accent = tint::mix(vivid, [255, 255, 255], 0.58);
        let mut ink = tint::mix(vivid, [0, 0, 0], 0.88);
        let mut step = 0.9;
        while tint::contrast(ink, accent) < 4.5 && step < 1.0 {
            step += 0.02;
            ink = tint::mix(vivid, [0, 0, 0], step);
        }
        let wash = tint::mix([28, 22, 30], average, 0.14);
        Self {
            surface: Color32::from_rgba_unmultiplied(wash[0], wash[1], wash[2], 184),
            accent: Color32::from_rgb(accent[0], accent[1], accent[2]),
            ink: Color32::from_rgb(ink[0], ink[1], ink[2]),
            ..Self::sakura()
        }
    }
}

fn clipped(
    painter: &egui::Painter,
    pos: egui::Pos2,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = painter.layout_job(job);
    painter.galley(pos, galley, color);
}

struct Hit {
    body: Response,
    more: Option<Response>,
}

#[allow(clippy::too_many_arguments)]
fn tile(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    rect: Rect,
    key: &str,
    icon: Icon,
    title: &str,
    sub: &str,
    on: bool,
    chevron: bool,
) -> Hit {
    let ctx = ui.ctx().clone();
    let id = ui.make_persistent_id(("qs-tile", key));
    // The chevron gets its own 28 px target on the right; the text column never reaches it.
    let more_rect = Rect::from_center_size(
        pos2(rect.right() - 8.0 - 14.0, rect.center().y),
        vec2(28.0, 28.0),
    );
    let body_rect = if chevron {
        Rect::from_min_max(rect.min, pos2(more_rect.left() - 4.0, rect.max.y))
    } else {
        rect
    };
    let body = ui
        .interact(body_rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    body.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, title));
    let more = chevron.then(|| {
        let r = ui
            .interact(more_rect, id.with("more"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title} options"))
        });
        r
    });

    let active = ctx.animate_bool_with_time(id.with("on"), on, 0.2);
    let hover =
        ctx.animate_bool_with_time(id.with("hover"), body.hovered() || body.has_focus(), 0.12);
    let corner = CornerRadius::same(16);

    let off_fill = Color32::from_white_alpha((20.0 + 8.0 * hover) as u8);
    let fill = design::mix(off_fill, look.accent, active);
    painter.rect_filled(rect, corner, fill);
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(
            1.0,
            Color32::from_white_alpha(((1.0 - active) * 16.0) as u8),
        ),
        StrokeKind::Inside,
    );
    if body.has_focus() {
        painter.rect_stroke(
            rect,
            corner,
            Stroke::new(2.0, look.text),
            StrokeKind::Inside,
        );
    }

    let title_c = design::mix(look.text, look.ink, active);
    let sub_c = design::mix(look.muted, look.ink.gamma_multiply(0.72), active);
    let icon_c = title_c;
    let disc = Rect::from_center_size(
        pos2(rect.left() + 12.0 + 15.0, rect.center().y),
        vec2(30.0, 30.0),
    );
    painter.circle_filled(
        disc.center(),
        15.0,
        design::mix(
            Color32::from_white_alpha(18),
            look.ink.gamma_multiply(0.12),
            active,
        ),
    );
    icons::paint(painter, disc.shrink(6.5), icon, icon_c);

    let text_x = disc.right() + 9.0;
    let text_right = if chevron {
        more_rect.left() - 6.0
    } else {
        rect.right() - 12.0
    };
    let w = (text_right - text_x).max(8.0);
    clipped(
        painter,
        pos2(text_x, rect.center().y - 17.0),
        w,
        title,
        ui::heading(13.0),
        title_c,
    );
    clipped(
        painter,
        pos2(text_x, rect.center().y + 2.0),
        w,
        sub,
        FontId::proportional(11.5),
        sub_c,
    );

    if let Some(more) = &more {
        let h = ctx.animate_bool_with_time(id.with("more-hover"), more.hovered(), 0.12);
        painter.circle_filled(
            more_rect.center(),
            14.0,
            design::mix(
                Color32::from_white_alpha((14.0 + 14.0 * h) as u8),
                look.ink.gamma_multiply(0.10 + 0.08 * h),
                active,
            ),
        );
        icons::paint(painter, more_rect.shrink(6.5), Icon::Chevron, icon_c);
    }
    Hit { body, more }
}

/// One of the two fat pill sliders. Returns the new value when the pointer or keys moved it.
#[allow(clippy::too_many_arguments)]
fn pill_slider(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    row: Rect,
    key: &str,
    icon: Icon,
    value: f32,
) -> (Option<f32>, Response) {
    let ctx = ui.ctx().clone();
    let track = Rect::from_min_max(row.min, pos2(row.right() - LABEL_W - 8.0, row.max.y));
    let id = ui.make_persistent_id(("qs-slider", key));
    let resp = ui.interact(track, id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(value * 100.0), key));
    let travel = (track.width() - 6.0 - THUMB).max(1.0);
    let mut next = None;
    if (resp.dragged() || resp.clicked())
        && let Some(pointer) = resp.interact_pointer_pos()
    {
        let v = ((pointer.x - track.left() - 3.0 - THUMB / 2.0) / travel).clamp(0.0, 1.0);
        if (v - value).abs() > 0.002 {
            next = Some(v);
        }
    }
    if resp.has_focus() {
        let step = ctx.input(|i| {
            f32::from(i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp))
                - f32::from(
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown),
                )
        });
        if step != 0.0 {
            next = Some((value + step * 0.05).clamp(0.0, 1.0));
        }
    }
    let shown = next.unwrap_or(value);
    let corner = CornerRadius::same((TRACK_H / 2.0) as u8);
    painter.rect_filled(
        track,
        corner,
        Color32::from_rgba_unmultiplied(18, 14, 22, 166),
    );
    painter.rect_stroke(
        track,
        corner,
        Stroke::new(1.0, Color32::from_white_alpha(14)),
        StrokeKind::Inside,
    );
    let cx = track.left() + 3.0 + THUMB / 2.0 + travel * shown;
    let mut fill = track;
    fill.set_right(cx + 2.0);
    painter.rect_filled(fill, corner, look.accent);
    if resp.has_focus() {
        painter.rect_stroke(
            track,
            corner,
            Stroke::new(2.0, look.text),
            StrokeKind::Outside,
        );
    }
    let held = ctx.animate_bool_with_time(id.with("held"), resp.hovered() || resp.dragged(), 0.12);
    let thumb = pos2(cx, track.center().y);
    painter.circle_filled(
        thumb + vec2(0.0, 1.5),
        THUMB / 2.0 + 1.0,
        Color32::from_black_alpha(46),
    );
    // Frosted glass: egui has no backdrop blur, so a white veil with a bright rim stands in for it.
    painter.circle_filled(
        thumb,
        THUMB / 2.0 + 0.5 * held,
        Color32::from_white_alpha((89.0 + 20.0 * held) as u8),
    );
    painter.circle_stroke(
        thumb,
        THUMB / 2.0,
        Stroke::new(1.0, Color32::from_white_alpha(128)),
    );
    icons::paint(
        painter,
        Rect::from_center_size(thumb, vec2(16.0, 16.0)),
        icon,
        Color32::WHITE,
    );
    (next, resp)
}

fn percent_label(painter: &egui::Painter, row: Rect, value: f32, color: Color32) {
    // Tabular: each digit sits in its own fixed cell, so 46% and 82% do not shift the % sign.
    let text = format!("{}", (value * 100.0).round() as u32);
    let font = ui::heading(14.0);
    let cell = 8.4;
    let right = row.right();
    painter.text(
        pos2(right, row.center().y),
        Align2::RIGHT_CENTER,
        "%",
        font.clone(),
        color,
    );
    let mut x = right - 13.0;
    for ch in text.chars().rev() {
        painter.text(
            pos2(x, row.center().y),
            Align2::RIGHT_CENTER,
            ch,
            font.clone(),
            color,
        );
        x -= cell;
    }
}

fn signal_bars(painter: &egui::Painter, at: egui::Pos2, level: u8, on: Color32, off: Color32) {
    let lit = match level {
        0..=24 => 1,
        25..=49 => 2,
        50..=74 => 3,
        _ => 4,
    };
    for i in 0..4 {
        let h = 5.0 + 3.5 * i as f32;
        let r = Rect::from_min_max(
            pos2(at.x + i as f32 * 5.0, at.y + 17.0 - h),
            pos2(at.x + i as f32 * 5.0 + 3.2, at.y + 17.0),
        );
        painter.rect_filled(r, CornerRadius::same(1), if i < lit { on } else { off });
    }
}

fn switch(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    rect: Rect,
    key: &str,
    on: bool,
) -> Response {
    let id = ui.make_persistent_id(("qs-switch", key));
    let resp = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, on, key));
    let t = ui.ctx().animate_bool_with_time(id.with("t"), on, 0.18);
    painter.rect_filled(
        rect,
        CornerRadius::same(12),
        design::mix(Color32::from_white_alpha(36), look.accent, t),
    );
    let knob = pos2(
        rect.left() + 12.0 + (rect.width() - 24.0) * t,
        rect.center().y,
    );
    painter.circle_filled(
        knob,
        9.0,
        design::mix(Color32::from_white_alpha(230), look.ink, t),
    );
    if resp.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(14),
            Stroke::new(2.0, look.text),
            StrokeKind::Outside,
        );
    }
    resp
}

fn device_icon(kind: DeviceKind) -> Icon {
    match kind {
        DeviceKind::Headphones | DeviceKind::Earbuds => Icon::Headphones,
        DeviceKind::Keyboard | DeviceKind::Mouse | DeviceKind::Other => Icon::Bluetooth,
    }
}

fn device_sub(d: &Device, connected: bool) -> String {
    match (connected, d.battery) {
        (true, Some(b)) => format!("Connected · {b}%"),
        (true, None) => "Connected".to_owned(),
        (false, Some(b)) => format!("Paired · {b}%"),
        (false, None) => "Paired".to_owned(),
    }
}

/// Draws the panel contents inside `full` (the caller has painted the glass) and returns what
/// the user asked for. `opacity` is the panel's fade-in.
pub fn paint(ui: &mut Ui, m: &mut Model, look: &Look, full: Rect, opacity: f32) -> Vec<Event> {
    let mut events = Vec::new();
    let mut painter = ui.painter().clone();
    painter.set_opacity(opacity);
    let inner = Rect::from_min_max(full.min + vec2(PAD, PAD), full.max - vec2(PAD, PAD));
    let header = Rect::from_min_size(inner.min, vec2(inner.width(), HEADER_H));

    match m.page {
        Page::Main => {
            header_row(ui, &painter, look, header, m, &mut events);
            let grid = Rect::from_min_size(
                pos2(inner.left(), header.bottom() + GAP),
                vec2(inner.width(), GRID_MAX_H),
            );
            tile_grid(ui, &painter, look, grid, m, &mut events);
            let rows_top = grid.bottom() + 14.0;
            let brightness =
                Rect::from_min_size(pos2(inner.left(), rows_top), vec2(inner.width(), TRACK_H));
            let volume = Rect::from_min_size(
                pos2(inner.left(), brightness.bottom() + GAP),
                vec2(inner.width(), TRACK_H),
            );
            let (b, _) = pill_slider(
                ui,
                &painter,
                look,
                brightness,
                "Brightness",
                Icon::Sun,
                m.brightness,
            );
            if let Some(v) = b {
                m.brightness = v;
                events.push(Event::Brightness(v));
            }
            percent_label(
                &painter,
                Rect::from_min_max(
                    pos2(brightness.right() - LABEL_W, brightness.top()),
                    brightness.max,
                ),
                m.brightness,
                look.text,
            );
            let silent = m.muted || m.volume <= 0.001;
            let (v, _) = pill_slider(
                ui,
                &painter,
                look,
                volume,
                "Volume",
                if silent { Icon::Muted } else { Icon::Speaker },
                m.volume,
            );
            if let Some(v) = v {
                m.volume = v;
                m.muted = false;
                events.push(Event::Volume(v));
            }
            let label =
                Rect::from_min_max(pos2(volume.right() - LABEL_W, volume.top()), volume.max);
            percent_label(&painter, label, m.volume, look.text);
            // The number mutes, so the speaker inside the thumb stays a pure indicator.
            let mute = ui
                .interact(label, ui.make_persistent_id("qs-mute"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            mute.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, m.muted, "Mute")
            });
            if mute.clicked() {
                m.muted = !m.muted;
                events.push(Event::Mute(m.muted));
            }
        }
        page => sub_page(ui, &painter, look, inner, page, m, &mut events),
    }
    events
}

fn header_row(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    header: Rect,
    m: &Model,
    events: &mut Vec<Event>,
) {
    if let Some((pct, charging)) = m.battery {
        let text = if charging {
            format!("{pct}%  Charging")
        } else {
            format!("{pct}%  On battery")
        };
        let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(13.0), look.muted);
        let w = 10.0 + 16.0 + 6.0 + galley.size().x + 12.0;
        let pill = Rect::from_min_size(header.min, vec2(w, HEADER_H));
        painter.rect_filled(pill, CornerRadius::same(16), Color32::from_white_alpha(20));
        icons::paint(
            painter,
            Rect::from_center_size(
                pos2(pill.left() + 10.0 + 8.0, pill.center().y),
                vec2(16.0, 16.0),
            ),
            Icon::Bolt,
            look.muted,
        );
        // The number reads brighter than the word beside it.
        let num = format!("{pct}%");
        painter.text(
            pos2(pill.left() + 32.0, pill.center().y),
            Align2::LEFT_CENTER,
            &num,
            ui::heading(13.0),
            look.text,
        );
        let nw = painter
            .layout_no_wrap(num, ui::heading(13.0), look.text)
            .size()
            .x;
        let word = if charging { "Charging" } else { "On battery" };
        painter.text(
            pos2(pill.left() + 32.0 + nw + 6.0, pill.center().y),
            Align2::LEFT_CENTER,
            word,
            FontId::proportional(13.0),
            look.muted,
        );
    }
    for (i, (icon, label)) in [
        (Icon::Power, "Power and battery settings"),
        (Icon::Gear, "Open Whirlpool settings"),
    ]
    .into_iter()
    .enumerate()
    {
        let c = pos2(header.right() - 14.0 - 36.0 * i as f32, header.center().y);
        let r = Rect::from_center_size(c, vec2(32.0, 32.0));
        let resp = ui
            .interact(r, ui.make_persistent_id(("qs-head", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        if resp.hovered() || resp.has_focus() {
            painter.circle_filled(c, 16.0, Color32::from_white_alpha(22));
        }
        icons::paint(
            painter,
            Rect::from_center_size(c, vec2(18.0, 18.0)),
            icon,
            look.muted.gamma_multiply(1.5),
        );
        if resp.clicked() {
            events.push(if i == 0 {
                Event::OpenPower
            } else {
                Event::OpenWhirlpool
            });
        }
    }
}

fn tile_grid(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    grid: Rect,
    m: &mut Model,
    events: &mut Vec<Event>,
) {
    let w = ((grid.width() - GAP) / 2.0).floor();
    let rows = 5;
    let content_h = rows as f32 * TILE_H + (rows as f32 - 1.0) * GAP;
    // Tiles paint with a painter clipped to the grid, so a half-visible row never bleeds into
    // the sliders below it.
    let painter = &painter.with_clip_rect(grid);
    ui.scope_builder(egui::UiBuilder::new().max_rect(grid), |ui| {
        ScrollArea::vertical()
            .id_salt("qs-grid")
            .max_height(GRID_MAX_H)
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                let (area, _) =
                    ui.allocate_exact_size(vec2(grid.width(), content_h), Sense::hover());
                let slot = |i: usize| {
                    let (col, row) = (i % 2, i / 2);
                    Rect::from_min_size(
                        area.min + vec2(col as f32 * (w + GAP), row as f32 * (TILE_H + GAP)),
                        vec2(w, TILE_H),
                    )
                };
                // 1 Wi-Fi
                let ssid = m
                    .wifi
                    .connected
                    .and_then(|i| m.wifi.networks.get(i))
                    .map_or("Not connected", |n| n.ssid.as_str())
                    .to_owned();
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(0),
                    "wifi",
                    Icon::Wifi,
                    "Wi-Fi",
                    if m.wifi_on { &ssid } else { "Off" },
                    m.wifi_on,
                    true,
                );
                if hit.body.clicked() {
                    m.wifi_on = !m.wifi_on;
                    events.push(Event::WifiPower(m.wifi_on));
                }
                if hit.more.is_some_and(|r| r.clicked()) {
                    m.page = Page::Wifi;
                }
                // 2 Bluetooth
                let dev =
                    m.bt.connected
                        .and_then(|i| m.bt.devices.get(i))
                        .map_or("No device", |d| d.name.as_str())
                        .to_owned();
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(1),
                    "bluetooth",
                    Icon::Bluetooth,
                    "Bluetooth",
                    if m.bt_on { &dev } else { "Off" },
                    m.bt_on,
                    true,
                );
                if hit.body.clicked() {
                    m.bt_on = !m.bt_on;
                    events.push(Event::BtPower(m.bt_on));
                }
                if hit.more.is_some_and(|r| r.clicked()) {
                    m.page = Page::Bluetooth;
                }
                // 3 Night light
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(2),
                    "night",
                    Icon::Moon,
                    "Night light",
                    if m.night_light { "On" } else { "Off" },
                    m.night_light,
                    false,
                );
                if hit.body.clicked() {
                    m.night_light = !m.night_light;
                    events.push(Event::NightLight(m.night_light));
                }
                // 4 Do not disturb
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(3),
                    "dnd",
                    Icon::Focus,
                    "Do not disturb",
                    if m.dnd { "On" } else { "Off" },
                    m.dnd,
                    false,
                );
                if hit.body.clicked() {
                    m.dnd = !m.dnd;
                    events.push(Event::Dnd(m.dnd));
                }
                // 5 Airplane
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(4),
                    "airplane",
                    Icon::Airplane,
                    "Airplane",
                    if m.airplane { "On" } else { "Off" },
                    m.airplane,
                    false,
                );
                if hit.body.clicked() {
                    m.airplane = !m.airplane;
                    if m.airplane {
                        m.before_airplane = (m.wifi_on, m.bt_on);
                        m.wifi_on = false;
                        m.bt_on = false;
                    } else {
                        (m.wifi_on, m.bt_on) = m.before_airplane;
                    }
                    events.push(Event::Airplane(m.airplane));
                }
                // 6 Charging glow
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(5),
                    "glow",
                    Icon::Sparkle,
                    "Charging glow",
                    m.glow.label(),
                    m.glow != Glow::Off,
                    false,
                );
                if hit.body.clicked() {
                    m.glow = m.glow.next();
                    events.push(Event::Glow(m.glow));
                }
                // 7 Mobile hotspot
                let hs = if m.hotspot { "On · 2.4/5 GHz" } else { "Off" };
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(6),
                    "hotspot",
                    Icon::Hotspot,
                    "Mobile hotspot",
                    hs,
                    m.hotspot,
                    true,
                );
                if hit.body.clicked() {
                    m.hotspot = !m.hotspot;
                    events.push(Event::Hotspot(m.hotspot));
                }
                if hit.more.is_some_and(|r| r.clicked()) {
                    m.page = Page::Hotspot;
                }
                // 8 Cast
                let cast_sub = match m.casting.and_then(|i| m.displays.get(i)) {
                    Some(name) => format!("Connected · {name}"),
                    None => "Off".to_owned(),
                };
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(7),
                    "cast",
                    Icon::Cast,
                    "Cast",
                    &cast_sub,
                    m.casting.is_some(),
                    false,
                );
                if hit.body.clicked() {
                    m.page = Page::Cast;
                    m.cast_scanning = true;
                    events.push(Event::CastScan);
                }
                // 9 Battery saver
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(8),
                    "saver",
                    Icon::Battery,
                    "Battery saver",
                    if m.battery_saver { "On" } else { "Off" },
                    m.battery_saver,
                    false,
                );
                if hit.body.clicked() {
                    m.battery_saver = !m.battery_saver;
                    events.push(Event::BatterySaver(m.battery_saver));
                }
                // 10 Nearby share
                let hit = tile(
                    ui,
                    painter,
                    look,
                    slot(9),
                    "nearby",
                    Icon::Share,
                    "Nearby share",
                    m.share.label(),
                    m.share != Share::Off,
                    false,
                );
                if hit.body.clicked() {
                    m.share = m.share.next();
                    events.push(Event::Share(m.share));
                }
            });
    });
}

fn sub_page(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    inner: Rect,
    page: Page,
    m: &mut Model,
    events: &mut Vec<Event>,
) {
    let full_painter = painter;
    let header = Rect::from_min_size(inner.min, vec2(inner.width(), HEADER_H));
    let back = Rect::from_min_size(header.min, vec2(74.0, HEADER_H));
    let resp = ui
        .interact(back, ui.make_persistent_id("qs-back"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Back"));
    if resp.hovered() || resp.has_focus() {
        painter.rect_filled(back, CornerRadius::same(10), Color32::from_white_alpha(20));
    }
    icons::paint(
        painter,
        Rect::from_center_size(pos2(back.left() + 14.0, back.center().y), vec2(18.0, 18.0)),
        Icon::Back,
        look.text,
    );
    painter.text(
        pos2(back.left() + 28.0, back.center().y),
        Align2::LEFT_CENTER,
        "Back",
        ui::heading(13.0),
        look.text,
    );
    if resp.clicked() || ui.ctx().input(|i| i.key_pressed(egui::Key::Backspace)) {
        m.page = Page::Main;
        return;
    }
    let title = match page {
        Page::Wifi => "Wi-Fi",
        Page::Bluetooth => "Bluetooth",
        Page::Hotspot => "Mobile hotspot",
        _ => "Cast",
    };
    painter.text(
        header.center(),
        Align2::CENTER_CENTER,
        title,
        ui::heading(14.5),
        look.text,
    );
    let sw = Rect::from_center_size(
        pos2(header.right() - 20.0, header.center().y),
        vec2(40.0, 24.0),
    );
    let list = Rect::from_min_max(pos2(inner.left(), header.bottom() + GAP), inner.max);
    let painter = &full_painter.with_clip_rect(list.expand2(vec2(PAD, 0.0)));

    match page {
        Page::Wifi => {
            if switch(ui, full_painter, look, sw, "wifi", m.wifi_on).clicked() {
                m.wifi_on = !m.wifi_on;
                events.push(Event::WifiPower(m.wifi_on));
            }
            let mut pick: Option<usize> = None;
            list_scroll(ui, list, m.wifi.networks.len(), |ui, i, row| {
                let n = &m.wifi.networks[i];
                let current = Some(i) == m.wifi.connected && m.wifi_on;
                let sub = if current {
                    "Connected, secured".to_owned()
                } else if n.saved {
                    "Saved".to_owned()
                } else if n.secured {
                    "Secured".to_owned()
                } else {
                    "Open".to_owned()
                };
                let r = list_row(
                    ui,
                    painter,
                    look,
                    row,
                    ("wifi", i),
                    &n.ssid,
                    &sub,
                    current,
                    |p, at, c| {
                        signal_bars(p, at, n.signal, c, Color32::from_white_alpha(50));
                    },
                    if n.secured && !n.saved {
                        Some(Icon::Lock)
                    } else if current {
                        Some(Icon::Check)
                    } else {
                        None
                    },
                );
                if r.clicked() && m.wifi_on {
                    pick = Some(i);
                }
            });
            if let Some(i) = pick {
                let n = m.wifi.networks[i].clone();
                if n.secured && !n.saved {
                    events.push(Event::WifiNeedsPassword(n.ssid));
                } else {
                    m.wifi.connected = Some(i);
                    events.push(Event::WifiConnect(n.ssid));
                }
            }
            if m.wifi_on && m.wifi.networks.is_empty() {
                painter.text(
                    list.center(),
                    Align2::CENTER_CENTER,
                    "No networks in range",
                    FontId::proportional(13.0),
                    look.muted,
                );
            }
            if !m.wifi_on {
                painter.text(
                    list.center(),
                    Align2::CENTER_CENTER,
                    "Wi-Fi is off",
                    FontId::proportional(13.0),
                    look.muted,
                );
            }
        }
        Page::Bluetooth => {
            if switch(ui, full_painter, look, sw, "bt", m.bt_on).clicked() {
                m.bt_on = !m.bt_on;
                events.push(Event::BtPower(m.bt_on));
            }
            let mut pick: Option<usize> = None;
            list_scroll(ui, list, m.bt.devices.len(), |ui, i, row| {
                let d = &m.bt.devices[i];
                let current = Some(i) == m.bt.connected && m.bt_on;
                let sub = device_sub(d, current);
                let icon = device_icon(d.kind);
                let r = list_row(
                    ui,
                    painter,
                    look,
                    row,
                    ("bt", i),
                    &d.name,
                    &sub,
                    current,
                    |p, at, c| {
                        icons::paint(p, Rect::from_min_size(at, vec2(20.0, 20.0)), icon, c);
                    },
                    current.then_some(Icon::Check),
                );
                if r.clicked() && m.bt_on {
                    pick = Some(i);
                }
            });
            if let Some(i) = pick {
                m.bt.connected = Some(i);
                events.push(Event::BtConnect(m.bt.devices[i].name.clone()));
            }
            if m.bt_on && m.bt.devices.is_empty() {
                painter.text(
                    list.center(),
                    Align2::CENTER_CENTER,
                    "No paired devices",
                    FontId::proportional(13.0),
                    look.muted,
                );
            }
            if !m.bt_on {
                painter.text(
                    list.center(),
                    Align2::CENTER_CENTER,
                    "Bluetooth is off",
                    FontId::proportional(13.0),
                    look.muted,
                );
            }
        }
        Page::Hotspot => {
            if switch(ui, full_painter, look, sw, "hotspot", m.hotspot).clicked() {
                m.hotspot = !m.hotspot;
                events.push(Event::Hotspot(m.hotspot));
            }
            let rows = [
                ("Network name", "Whirlpool_Hotspot".to_owned()),
                ("Band", "2.4 / 5 GHz".to_owned()),
                (
                    "Status",
                    if m.hotspot {
                        "Sharing your connection".to_owned()
                    } else {
                        "Off".to_owned()
                    },
                ),
            ];
            for (i, (k, v)) in rows.iter().enumerate() {
                let row = Rect::from_min_size(
                    list.min + vec2(0.0, i as f32 * 56.0),
                    vec2(list.width(), 52.0),
                );
                painter.rect_filled(row, CornerRadius::same(14), Color32::from_white_alpha(14));
                painter.text(
                    row.left_center() + vec2(14.0, -9.0),
                    Align2::LEFT_CENTER,
                    k,
                    FontId::proportional(11.5),
                    look.muted,
                );
                painter.text(
                    row.left_center() + vec2(14.0, 9.0),
                    Align2::LEFT_CENTER,
                    v,
                    ui::heading(13.0),
                    look.text,
                );
            }
        }
        _ => {
            let r = Rect::from_center_size(
                pos2(header.right() - 16.0, header.center().y),
                vec2(32.0, 32.0),
            );
            let refresh = ui
                .interact(r, ui.make_persistent_id("qs-rescan"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Scan again");
            refresh
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Scan again"));
            icons::paint(full_painter, r.shrink(7.0), Icon::Cast, look.text);
            if refresh.clicked() {
                m.cast_scanning = true;
                events.push(Event::CastScan);
            }
            let count = m.displays.len() + 1;
            let mut pick: Option<usize> = None;
            let mut native = false;
            list_scroll(ui, list, count, |ui, i, row| {
                if i < m.displays.len() {
                    let current = m.casting == Some(i);
                    let sub = if current {
                        "Casting"
                    } else {
                        "Wireless display"
                    };
                    let r = list_row(
                        ui,
                        painter,
                        look,
                        row,
                        ("cast", i),
                        &m.displays[i],
                        sub,
                        current,
                        |p, at, c| {
                            icons::paint(
                                p,
                                Rect::from_min_size(at, vec2(20.0, 20.0)),
                                Icon::Cast,
                                c,
                            );
                        },
                        current.then_some(Icon::Check),
                    );
                    if r.clicked() {
                        pick = Some(i);
                    }
                } else {
                    let sub = if m.cast_scanning {
                        "Searching for displays…"
                    } else {
                        "Pick one in the Windows panel"
                    };
                    let r = list_row(
                        ui,
                        painter,
                        look,
                        row,
                        ("cast", 99),
                        "Open Windows Cast panel",
                        sub,
                        false,
                        |p, at, c| {
                            icons::paint(
                                p,
                                Rect::from_min_size(at, vec2(20.0, 20.0)),
                                Icon::Display,
                                c,
                            );
                        },
                        Some(Icon::Chevron),
                    );
                    native = r.clicked();
                }
            });
            if let Some(i) = pick {
                m.casting = if m.casting == Some(i) { None } else { Some(i) };
                events.push(Event::CastTo(m.displays[i].clone()));
            }
            if native {
                events.push(Event::CastNative);
            }
        }
    }
}

fn list_scroll(ui: &mut Ui, area: Rect, count: usize, mut row: impl FnMut(&mut Ui, usize, Rect)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ScrollArea::vertical()
            .id_salt("qs-list")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                let total = count as f32 * 56.0;
                let (rect, _) = ui.allocate_exact_size(vec2(area.width(), total), Sense::hover());
                for i in 0..count {
                    row(
                        ui,
                        i,
                        Rect::from_min_size(
                            rect.min + vec2(0.0, i as f32 * 56.0),
                            vec2(area.width(), 52.0),
                        ),
                    );
                }
            });
    });
}

#[allow(clippy::too_many_arguments)]
fn list_row(
    ui: &mut Ui,
    painter: &egui::Painter,
    look: &Look,
    row: Rect,
    key: (&str, usize),
    title: &str,
    sub: &str,
    current: bool,
    lead: impl FnOnce(&egui::Painter, egui::Pos2, Color32),
    trail: Option<Icon>,
) -> Response {
    let id = ui.make_persistent_id(("qs-row", key));
    let resp = ui
        .interact(row, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, current, title));
    let hover =
        ui.ctx()
            .animate_bool_with_time(id.with("h"), resp.hovered() || resp.has_focus(), 0.12);
    let corner = CornerRadius::same(14);
    if current {
        painter.rect_filled(row, corner, look.accent.gamma_multiply(0.20));
        painter.rect_stroke(
            row,
            corner,
            Stroke::new(1.0, look.accent.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
    } else {
        painter.rect_filled(
            row,
            corner,
            Color32::from_white_alpha((14.0 + 10.0 * hover) as u8),
        );
    }
    if resp.has_focus() {
        painter.rect_stroke(row, corner, Stroke::new(2.0, look.text), StrokeKind::Inside);
    }
    let tone = if current { look.accent } else { look.text };
    lead(
        painter,
        pos2(row.left() + 14.0, row.center().y - 10.0),
        tone,
    );
    let right = row.right() - if trail.is_some() { 38.0 } else { 14.0 };
    let w = right - (row.left() + 46.0);
    clipped(
        painter,
        pos2(row.left() + 46.0, row.center().y - 17.0),
        w,
        title,
        ui::heading(13.0),
        look.text,
    );
    clipped(
        painter,
        pos2(row.left() + 46.0, row.center().y + 2.0),
        w,
        sub,
        FontId::proportional(11.5),
        look.muted,
    );
    if let Some(icon) = trail {
        icons::paint(
            painter,
            Rect::from_center_size(pos2(row.right() - 22.0, row.center().y), vec2(16.0, 16.0)),
            icon,
            if current { look.accent } else { look.muted },
        );
    }
    resp
}
