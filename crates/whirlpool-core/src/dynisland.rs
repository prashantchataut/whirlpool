//! The Dynamic Island: a spring-morphing state machine, the change watcher that feeds it and a
//! software painter, all as pure numbers so they run (and are tested) on any OS.
//!
//! * [`Island`] animates width, height and corner radius with critically damped springs toward
//!   the size of the current [`Mode`]: resting 148x30, charging 288x46, Wi-Fi 276x44, Bluetooth
//!   292x46 and expanded 360x148 (logical pixels).
//! * [`Watcher`] turns raw Wi-Fi and Bluetooth readings into [`Notice`]s, only on a real change.
//! * [`paint`] draws the shape, the rotating perimeter glow and every icon into a premultiplied
//!   BGRA canvas; [`text_slots`] says where the dock (DirectWrite) or the preview (egui) puts the
//!   words. Nothing here reads the system.

use crate::spring::Spring;
use std::f32::consts::{PI, TAU};

/// Seconds a Wi-Fi or Bluetooth notice stays open.
pub const NOTICE_SECS: f32 = 2.5;
/// Seconds the island stays open after the charger is plugged in (a preview in settings stays).
pub const CHARGE_SECS: f32 = 3.0;
/// Transparent margin around the shape on the canvas, in logical pixels (glow and shadow room).
pub const MARGIN: f32 = 12.0;
/// Spring stiffness; the morph completes in about `6 / OMEGA` seconds.
const OMEGA: f32 = 24.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Idle,
    Charging,
    Wifi,
    Bluetooth,
    Expanded,
}

impl Mode {
    /// Target (width, height, corner radius) in logical pixels.
    #[must_use]
    pub const fn size(self) -> (f32, f32, f32) {
        match self {
            Self::Idle => (148.0, 30.0, 15.0),
            Self::Charging => (288.0, 46.0, 23.0),
            Self::Wifi => (276.0, 44.0, 22.0),
            Self::Bluetooth => (292.0, 46.0, 23.0),
            Self::Expanded => (360.0, 148.0, 34.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Glow {
    #[default]
    Edge,
    Aurora,
}

impl Glow {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Edge => "Glow Edge",
            Self::Aurora => "Aurora",
        }
    }
}

/// A short-lived event shown in the island.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Wifi {
        ssid: String,
    },
    Bluetooth {
        name: String,
        connected: bool,
        battery: Option<u8>,
    },
}

/// What the painter needs besides the animated size.
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub accent: [u8; 3],
    pub battery: u8,
    /// 0 to 4 signal steps.
    pub wifi_bars: u8,
    /// Name and battery of a connected Bluetooth device, for the resting glyph.
    pub bt_device: Option<(String, Option<u8>)>,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    /// 0 to 1 through the track.
    pub progress: f32,
    /// Live audio levels, 0 to 1 (an `IAudioMeterInformation` peak spread over four bars).
    pub levels: [f32; 4],
    /// The player reports artwork; the overlay paints it over the placeholder tile.
    pub has_art: bool,
    /// Position and length of the track, for the times beside the progress hairline.
    pub elapsed_secs: u32,
    pub duration_secs: u32,
}

impl Default for Info {
    fn default() -> Self {
        Self {
            accent: [0xe2, 0xc1, 0xcd],
            battery: 100,
            wifi_bars: 0,
            bt_device: None,
            playing: false,
            title: String::new(),
            artist: String::new(),
            progress: 0.0,
            levels: [0.0; 4],
            has_art: false,
            elapsed_secs: 0,
            duration_secs: 0,
        }
    }
}

pub struct Island {
    w: Spring,
    h: Spring,
    r: Spring,
    mode: Mode,
    /// Size when the mode last changed, to tell how far the morph has come.
    from: (f32, f32),
    notice: Option<(Notice, f32)>,
    charging: bool,
    /// Seconds of charging scene left; `None` holds it (the settings preview).
    charge_left: Option<f32>,
    expanded: bool,
    /// Music is playing: keep the resting pill and its live waveform on screen.
    music: bool,
    pub glow: Glow,
    pub info: Info,
    clock: f32,
}

impl Default for Island {
    fn default() -> Self {
        Self::new()
    }
}

impl Island {
    #[must_use]
    pub fn new() -> Self {
        let (w, h, r) = Mode::Idle.size();
        Self {
            w: Spring::at(w, OMEGA),
            h: Spring::at(h, OMEGA),
            r: Spring::at(r, OMEGA),
            mode: Mode::Idle,
            from: (w, h),
            notice: None,
            charging: false,
            charge_left: None,
            expanded: false,
            music: false,
            glow: Glow::Edge,
            info: Info::default(),
            clock: 0.0,
        }
    }

    /// Expanded wins over a notice, a notice over charging, charging over resting.
    fn wanted(&self) -> Mode {
        if self.expanded {
            Mode::Expanded
        } else if let Some((notice, _)) = &self.notice {
            match notice {
                Notice::Wifi { .. } => Mode::Wifi,
                Notice::Bluetooth { .. } => Mode::Bluetooth,
            }
        } else if self.charging {
            Mode::Charging
        } else {
            Mode::Idle
        }
    }

    fn retarget(&mut self) {
        let wanted = self.wanted();
        if wanted != self.mode {
            self.mode = wanted;
            self.from = (self.w.value, self.h.value);
        }
        let (w, h, r) = wanted.size();
        self.w.target = w;
        self.h.target = h;
        self.r.target = r;
    }

    /// The charger came or went. Plugged in, the scene shows for [`CHARGE_SECS`] and closes.
    pub fn set_charging(&mut self, charging: bool, percent: u8) {
        self.charging = charging;
        self.charge_left = charging.then_some(CHARGE_SECS);
        self.info.battery = percent.min(100);
        self.retarget();
    }

    /// Shows the charging scene until switched off (the preview in settings).
    pub fn hold_charging(&mut self, on: bool, percent: u8) {
        self.set_charging(on, percent);
        self.charge_left = None;
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
        self.retarget();
    }

    pub fn toggle_expanded(&mut self) {
        self.set_expanded(!self.expanded);
    }

    /// Music is playing (or not): the resting pill and its waveform stay on screen either way.
    /// This does not morph anything; it only stops the island from closing at rest.
    pub fn set_music(&mut self, on: bool) {
        self.music = on;
    }

    /// Opens the island for a Wi-Fi or Bluetooth event for [`NOTICE_SECS`].
    pub fn notify(&mut self, notice: Notice) {
        self.notice = Some((notice, NOTICE_SECS));
        self.retarget();
    }

    #[must_use]
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref().map(|(n, _)| n)
    }

    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub fn charging(&self) -> bool {
        self.charging
    }

    /// Current (width, height, radius) in logical pixels.
    #[must_use]
    pub fn shape(&self) -> (f32, f32, f32) {
        (self.w.value, self.h.value, self.r.value)
    }

    /// True while the island has nothing to show and has finished shrinking: the overlay can go.
    #[must_use]
    pub fn at_rest(&self) -> bool {
        self.mode == Mode::Idle
            && !self.music
            && self.w.is_settled()
            && self.h.is_settled()
            && self.r.is_settled()
    }

    /// Advances by `dt` seconds (any frame duration is stable). Returns whether another frame
    /// is needed: while anything moves, and always while a glow or visualizer is alive.
    pub fn tick(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        if let Some((_, left)) = &mut self.notice {
            *left -= dt;
            if *left <= 0.0 {
                self.notice = None;
                self.retarget();
            }
        }
        if let Some(left) = &mut self.charge_left {
            *left -= dt;
            if *left <= 0.0 {
                self.charge_left = None;
                self.charging = false;
                self.retarget();
            }
        }
        self.w.step(dt);
        self.h.step(dt);
        self.r.step(dt);
        !self.at_rest()
    }

    /// Seconds the island has run; drives the glow rotation and the bars.
    #[must_use]
    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// 0 to 1: how far the size is through the current morph. Content fades in over the last part.
    #[must_use]
    pub fn progress(&self) -> f32 {
        let (tw, th, _) = self.mode.size();
        let span = (tw - self.from.0).abs() + (th - self.from.1).abs();
        if span < 1.0 {
            return 1.0;
        }
        let left = (tw - self.w.value).abs() + (th - self.h.value).abs();
        (1.0 - left / span).clamp(0.0, 1.0)
    }

    /// Opacity of icons and words: dark while the shape is still opening, full when it has arrived.
    #[must_use]
    pub fn content_alpha(&self) -> f32 {
        smooth(0.55, 0.92, self.progress())
    }

    /// Rotation of the perimeter glow, radians.
    #[must_use]
    pub fn glow_angle(&self) -> f32 {
        self.clock * 1.9
    }
}

/* ---------------------------------------------------------------- Watcher */

/// Turns readings into notices: the first reading is only remembered, so starting Whirlpool while
/// already connected does not announce anything.
#[derive(Default)]
pub struct Watcher {
    wifi: Option<Option<String>>,
    bluetooth: Option<Vec<(String, bool)>>,
}

impl Watcher {
    /// `ssid` is the connected network or `None`. A notice for a new connection or a switch.
    pub fn observe_wifi(&mut self, ssid: Option<&str>) -> Option<Notice> {
        let now = ssid.map(str::to_owned);
        let before = self.wifi.replace(now.clone());
        match (before, now) {
            (Some(old), Some(new)) if old.as_deref() != Some(new.as_str()) => {
                Some(Notice::Wifi { ssid: new })
            }
            _ => None,
        }
    }

    /// `(name, connected)` for every device Windows lists. A notice per device that connected or
    /// disconnected since the last reading.
    pub fn observe_bluetooth(&mut self, devices: &[(String, bool)]) -> Vec<Notice> {
        let before = self.bluetooth.replace(devices.to_vec());
        let Some(before) = before else {
            return Vec::new();
        };
        let was = |name: &str| before.iter().any(|(n, c)| n == name && *c);
        let mut out = Vec::new();
        for (name, connected) in devices {
            if *connected != was(name) {
                out.push(Notice::Bluetooth {
                    name: name.clone(),
                    connected: *connected,
                    battery: None,
                });
            }
        }
        for (name, _) in &before {
            if was(name) && devices.iter().all(|(n, _)| n != name) {
                out.push(Notice::Bluetooth {
                    name: name.clone(),
                    connected: false,
                    battery: None,
                });
            }
        }
        out
    }
}

/* ------------------------------------------------------------------- Text */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
}

/// One piece of text: top-left (or right/centre edge) in logical pixels from the island's own
/// top-left corner, a size in logical pixels and a brightness.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSlot {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub bold: bool,
    pub align: Align,
    /// 1.0 for primary text, lower for secondary.
    pub strength: f32,
    pub max_width: f32,
}

/// `m:ss`, for the times beside the progress hairline.
fn format_time(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[must_use]
pub fn text_slots(island: &Island) -> Vec<TextSlot> {
    let (w, h, _) = island.shape();
    let info = &island.info;
    let slot = |text: String, x, y, size, bold, align, strength, max_width| TextSlot {
        text,
        x,
        y,
        size,
        bold,
        align,
        strength,
        max_width,
    };
    match island.mode() {
        Mode::Idle => Vec::new(),
        Mode::Charging => vec![
            slot(
                format!("Charging · {}", island.glow.label()),
                46.0,
                (h - 16.0) / 2.0,
                13.0,
                true,
                Align::Left,
                1.0,
                w - 46.0 - 72.0,
            ),
            slot(
                format!("{}%", info.battery),
                w - 96.0,
                (h - 16.0) / 2.0,
                13.0,
                true,
                Align::Right,
                1.0,
                40.0,
            ),
        ],
        Mode::Wifi => {
            let ssid = match island.notice() {
                Some(Notice::Wifi { ssid }) => ssid.clone(),
                _ => String::new(),
            };
            vec![
                slot(
                    "Connected".to_owned(),
                    48.0,
                    6.0,
                    11.0,
                    false,
                    Align::Left,
                    0.62,
                    w - 64.0,
                ),
                slot(ssid, 48.0, 21.0, 13.0, true, Align::Left, 1.0, w - 64.0),
            ]
        }
        Mode::Bluetooth => {
            let (name, connected, battery) = match island.notice() {
                Some(Notice::Bluetooth {
                    name,
                    connected,
                    battery,
                }) => (name.clone(), *connected, *battery),
                _ => (String::new(), true, None),
            };
            let mut out = vec![
                slot(
                    if connected {
                        "Connected"
                    } else {
                        "Disconnected"
                    }
                    .to_owned(),
                    50.0,
                    7.0,
                    11.0,
                    false,
                    Align::Left,
                    0.62,
                    w - 110.0,
                ),
                slot(name, 50.0, 22.0, 13.0, true, Align::Left, 1.0, w - 110.0),
            ];
            if let Some(b) = battery {
                out.push(slot(
                    format!("{b}"),
                    w - 41.0,
                    (h - 12.0) / 2.0,
                    11.0,
                    true,
                    Align::Center,
                    1.0,
                    26.0,
                ));
            }
            out
        }
        Mode::Expanded => {
            let title = if info.title.is_empty() {
                "Nothing playing".to_owned()
            } else {
                info.title.clone()
            };
            let artist = if info.artist.is_empty() {
                "Start music and it shows up here".to_owned()
            } else {
                info.artist.clone()
            };
            let mut expanded = vec![
                slot(
                    title,
                    88.0,
                    22.0,
                    15.0,
                    true,
                    Align::Left,
                    1.0,
                    w - 88.0 - 76.0,
                ),
                slot(
                    artist,
                    88.0,
                    44.0,
                    12.0,
                    false,
                    Align::Left,
                    0.62,
                    w - 88.0 - 76.0,
                ),
                slot(
                    format!("{}%", info.battery),
                    w - 64.0,
                    111.0,
                    11.0,
                    true,
                    Align::Center,
                    0.9,
                    40.0,
                ),
                slot(
                    if info.wifi_bars > 0 {
                        "Wi-Fi"
                    } else {
                        "Offline"
                    }
                    .to_owned(),
                    50.0,
                    111.0,
                    11.0,
                    true,
                    Align::Left,
                    0.9,
                    60.0,
                ),
            ];
            if info.duration_secs > 0 {
                expanded.push(slot(
                    format_time(info.elapsed_secs),
                    18.0,
                    76.0,
                    10.0,
                    false,
                    Align::Left,
                    0.55,
                    60.0,
                ));
                let left = info.duration_secs.saturating_sub(info.elapsed_secs);
                expanded.push(slot(
                    format!("-{}", format_time(left)),
                    w - 18.0,
                    76.0,
                    10.0,
                    false,
                    Align::Right,
                    0.55,
                    60.0,
                ));
            }
            expanded
        }
    }
}

/* ----------------------------------------------------------------- Painter */

/// A finished picture: premultiplied BGRA rows, top to bottom.
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn rgb(c: [u8; 3]) -> [f32; 3] {
    [
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    ]
}

/// Source-over onto a premultiplied pixel.
fn over(px: &mut [f32; 4], colour: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    for (c, s) in px.iter_mut().zip(colour) {
        *c = s * a + *c * (1.0 - a);
    }
    px[3] = a + px[3] * (1.0 - a);
}

fn round_rect_sd(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32, r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let qx = (x - cx).abs() - (w / 2.0 - r);
    let qy = (y - cy).abs() - (h / 2.0 - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - a.0) * abx + (py - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    ((px - a.0 - t * abx).powi(2) + (py - a.1 - t * aby).powi(2)).sqrt()
}

fn stroke(x: f32, y: f32, a: (f32, f32), b: (f32, f32), half: f32) -> f32 {
    smooth(half + 0.5, half - 0.5, seg_dist(x, y, a, b))
}

/// Glow colour at `phase` (0 to 1 around the perimeter). Edge is one accent; Aurora drifts
/// through a cool and a violet neighbour of the accent.
fn glow_colour(glow: Glow, accent: [u8; 3], phase: f32) -> [f32; 3] {
    let a = rgb(accent);
    match glow {
        Glow::Edge => mix(a, [1.0, 1.0, 1.0], 0.25),
        Glow::Aurora => {
            let stops = [
                a,
                mix(a, [0.45, 0.88, 1.0], 0.62),
                mix(a, [0.75, 0.58, 1.0], 0.62),
                a,
            ];
            let p = phase.rem_euclid(1.0) * 3.0;
            let i = (p.floor() as usize).min(2);
            mix(stops[i], stops[i + 1], p - i as f32)
        }
    }
}

/// How strongly the glow shines at `angle` around the perimeter, 0 to 1.
fn glow_gain(glow: Glow, angle: f32, rotation: f32) -> f32 {
    let d = (angle - rotation).rem_euclid(TAU);
    match glow {
        // A bright comet with a long tail over a faint full ring.
        Glow::Edge => 0.22 + 0.78 * (-d * 1.15).exp().max((-(TAU - d) * 9.0).exp()),
        // A silky band, always lit, brighter on two opposite lobes.
        Glow::Aurora => 0.45 + 0.55 * (0.5 + 0.5 * (2.0 * d).cos()),
    }
}

fn lightning(x: f32, y: f32) -> f32 {
    let pts = [
        (2.5, -8.0),
        (-4.5, 1.2),
        (-0.3, 1.2),
        (-2.5, 8.0),
        (4.5, -1.4),
        (0.4, -1.4),
    ];
    // Fill by even-odd crossing of the closed outline.
    let mut inside = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    let edge = (0..pts.len())
        .map(|i| seg_dist(x, y, pts[i], pts[(i + 1) % pts.len()]))
        .fold(f32::MAX, f32::min);
    let cover: f32 = if inside { 1.0 } else { 0.0 };
    cover.max(smooth(0.9, 0.2, edge))
}

fn wifi_icon(x: f32, y: f32, lit: [f32; 4]) -> f32 {
    // Origin at the dot; arcs open upward.
    let (u, v) = (x, y - 7.0);
    let mut out = 0.0f32;
    let d = (u * u + v * v).sqrt();
    out = out.max(smooth(2.1, 1.3, d) * lit[0]);
    for (i, r) in [5.0f32, 9.0, 13.0].into_iter().enumerate() {
        if -v > u.abs() * 0.95 {
            out = out.max(smooth(1.5, 0.7, (d - r).abs()) * lit[i + 1]);
        }
    }
    out
}

fn headphones(x: f32, y: f32) -> f32 {
    let (u, v) = (x, y + 1.0);
    let d = (u * u + v * v).sqrt();
    let band = if v < 1.0 {
        smooth(1.7, 0.9, (d - 8.0).abs())
    } else {
        0.0
    };
    let cup = |cx: f32| {
        let sd = round_rect_sd(u, y, cx, 4.0, 4.2, 7.5, 2.0);
        smooth(0.6, -0.6, sd)
    };
    band.max(cup(-8.0)).max(cup(8.0))
}

fn pill_cover(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32) -> f32 {
    smooth(0.6, -0.6, round_rect_sd(x, y, cx, cy, w, h, h / 2.0))
}

/// Draws the island at `scale` device pixels per logical pixel on a canvas that is large enough
/// for the biggest shape plus [`MARGIN`]; the island is centred horizontally and sits `MARGIN`
/// from the top.
#[must_use]
pub fn paint(island: &Island, scale: f32) -> Canvas {
    const BIGGEST: (f32, f32) = (360.0, 148.0);
    let s = scale.max(0.5);
    let width = ((BIGGEST.0 + 2.0 * MARGIN) * s).ceil() as u32;
    let height = ((BIGGEST.1 + 2.0 * MARGIN) * s).ceil() as u32;
    let mut bgra = vec![0u8; (width * height * 4) as usize];
    let (w, h, r) = island.shape();
    let (ox, oy) = (BIGGEST.0 / 2.0 + MARGIN - w / 2.0, MARGIN);
    let info = &island.info;
    let mode = island.mode();
    let alpha = island.content_alpha();
    let t = island.clock();
    let accent = rgb(info.accent);
    let glowing = mode == Mode::Charging || (island.charging() && mode == Mode::Expanded);
    let (cx, cy) = (ox + w / 2.0, oy + h / 2.0);

    // Only the box that can hold shape, glow and shadow is sampled.
    let (x0, x1) = (
        (((ox - MARGIN) * s).floor().max(0.0)) as u32,
        (((ox + w + MARGIN) * s).ceil() as u32).min(width),
    );
    let (y0, y1) = (0, (((oy + h + MARGIN) * s).ceil() as u32).min(height));
    const N: u32 = 2;
    for py in y0..y1 {
        for px_i in x0..x1 {
            let mut sum = [0.0f32; 4];
            for sy in 0..N {
                for sx in 0..N {
                    let x = (px_i as f32 + (sx as f32 + 0.5) / N as f32) / s;
                    let y = (py as f32 + (sy as f32 + 0.5) / N as f32) / s;
                    let c = sample(
                        island,
                        info,
                        mode,
                        alpha,
                        t,
                        accent,
                        glowing,
                        (ox, oy, w, h, r),
                        (cx, cy),
                        x,
                        y,
                    );
                    for (a, b) in sum.iter_mut().zip(c) {
                        *a += b;
                    }
                }
            }
            let n = (N * N) as f32;
            let i = ((py * width + px_i) * 4) as usize;
            let a = (sum[3] / n).clamp(0.0, 1.0);
            // `sum` holds premultiplied colour already.
            bgra[i] = (sum[2] / n * 255.0).clamp(0.0, 255.0).round() as u8;
            bgra[i + 1] = (sum[1] / n * 255.0).clamp(0.0, 255.0).round() as u8;
            bgra[i + 2] = (sum[0] / n * 255.0).clamp(0.0, 255.0).round() as u8;
            bgra[i + 3] = (a * 255.0).round() as u8;
        }
    }
    Canvas {
        width,
        height,
        bgra,
    }
}

#[allow(clippy::too_many_arguments)]
fn sample(
    island: &Island,
    info: &Info,
    mode: Mode,
    alpha: f32,
    t: f32,
    accent: [f32; 3],
    glowing: bool,
    (ox, oy, w, h, r): (f32, f32, f32, f32, f32),
    (cx, cy): (f32, f32),
    x: f32,
    y: f32,
) -> [f32; 4] {
    let mut px = [0.0f32; 4];
    let sd = round_rect_sd(x, y, cx, cy, w, h, r);
    // Soft shadow under the shape.
    let shadow = round_rect_sd(x, y - 4.0, cx, cy, w, h, r);
    over(&mut px, [0.0, 0.0, 0.0], 0.34 * smooth(10.0, -2.0, shadow));
    // Perimeter glow, outside and just inside the edge.
    let angle = (y - cy).atan2(x - cx) + PI;
    if glowing {
        let gain = glow_gain(island.glow, angle, island.glow_angle());
        let phase = (angle + island.glow_angle()) / TAU;
        let colour = glow_colour(island.glow, info.accent, phase);
        let halo = smooth(9.0, 0.0, sd.max(0.0)) * smooth(-3.0, 0.0, sd);
        over(&mut px, colour, 0.55 * gain * halo * 0.6 * alpha.max(0.35));
    }
    let inside = smooth(0.6, -0.6, sd);
    if inside > 0.0 {
        over(&mut px, [0.045, 0.036, 0.055], 0.96 * inside);
        // Top highlight, a hairline rim.
        let rim = smooth(1.4, 0.2, -sd) * smooth(-0.4, 0.5, -sd);
        over(&mut px, [1.0, 1.0, 1.0], 0.11 * rim * inside);
        if glowing {
            let gain = glow_gain(island.glow, angle, island.glow_angle());
            let colour = glow_colour(
                island.glow,
                info.accent,
                (angle + island.glow_angle()) / TAU,
            );
            let ring = smooth(2.4, 0.5, -sd) * smooth(-0.3, 0.5, -sd);
            over(&mut px, colour, (0.95 * gain * ring).min(1.0) * inside);
        }
    }
    if inside <= 0.0 || alpha <= 0.0 {
        return premultiplied(px);
    }
    let (u, v) = (x - ox, y - oy);
    let white = [0.97, 0.96, 0.98];
    let mut ink = |c: [f32; 3], a: f32| over(&mut px, c, a * alpha * inside);
    match mode {
        Mode::Idle => {
            if let Some((_, battery)) = &info.bt_device {
                ink(white, headphones(u - 22.0, v - h / 2.0) * 0.9);
                // Battery dot beside the glyph.
                let dot = ((u - 36.0).powi(2) + (v - h / 2.0 - 5.0).powi(2)).sqrt() - 2.2;
                let level = battery.unwrap_or(100);
                let colour = if level <= 20 {
                    [1.0, 0.45, 0.4]
                } else {
                    [0.55, 0.9, 0.6]
                };
                ink(colour, smooth(0.5, -0.5, dot));
            }
            for i in 0..4u8 {
                let level = if info.playing {
                    info.levels[i as usize].max(0.25)
                } else {
                    0.28 + 0.12 * (t * 2.4 + f32::from(i) * 1.3).sin().abs()
                };
                let bh = (3.0 + 11.0 * level).min(h - 10.0);
                let bx = w - 40.0 + f32::from(i) * 6.5;
                let sdv = round_rect_sd(u, v, bx, h / 2.0, 3.0, bh, 1.5);
                ink(
                    accent,
                    smooth(0.5, -0.5, sdv) * if info.playing { 0.95 } else { 0.55 },
                );
            }
        }
        Mode::Charging => {
            let pulse = 0.85 + 0.15 * (t * 4.0).sin();
            ink(accent, lightning(u - 24.0, v - h / 2.0) * pulse);
            // Battery pill with a glowing fill.
            let (bw, bh) = (30.0, 14.0);
            let bcx = w - 18.0 - 15.0;
            ink(
                white,
                smooth(
                    0.6,
                    -0.6,
                    round_rect_sd(u, v, bcx, h / 2.0, bw, bh, 5.0).abs() - 0.7,
                ) * 0.7,
            );
            let pct = f32::from(info.battery) / 100.0;
            let fill_w = (bw - 4.0) * pct;
            let left = bcx - bw / 2.0 + 2.0;
            let sdf = round_rect_sd(
                u,
                v,
                left + fill_w / 2.0,
                h / 2.0,
                fill_w.max(0.1),
                bh - 4.0,
                3.0,
            );
            let glow_ring = smooth(5.0, 0.0, sdf.max(0.0)) * 0.25;
            ink(accent, glow_ring);
            ink(accent, smooth(0.5, -0.5, sdf));
            // Tip of the battery.
            ink(
                white,
                smooth(
                    0.5,
                    -0.5,
                    round_rect_sd(u, v, bcx + bw / 2.0 + 2.0, h / 2.0, 2.2, 5.0, 1.0),
                ) * 0.7,
            );
        }
        Mode::Wifi => {
            let phase = (t * 2.6) % 4.0;
            let lit = std::array::from_fn(|i| {
                let d = (phase - i as f32).rem_euclid(4.0);
                0.35 + 0.65 * smooth(1.6, 0.0, d)
            });
            ink(accent, wifi_icon(u - 24.0, v - h / 2.0 + 1.0, lit));
        }
        Mode::Bluetooth => {
            let pulse = 1.0 + 0.07 * (t * 5.0).sin();
            let connected = !matches!(
                island.notice(),
                Some(Notice::Bluetooth {
                    connected: false,
                    ..
                })
            );
            let k = if connected { accent } else { [0.7, 0.68, 0.72] };
            ink(k, headphones((u - 25.0) / pulse, (v - h / 2.0) / pulse));
            let ring_c = (w - 28.0, h / 2.0);
            let level = match island.notice() {
                Some(Notice::Bluetooth {
                    battery: Some(b), ..
                }) => f32::from(*b) / 100.0,
                _ => 0.0,
            };
            let d = ((u - ring_c.0).powi(2) + (v - ring_c.1).powi(2)).sqrt();
            let track = smooth(0.9, 0.2, (d - 10.0).abs());
            ink(white, track * 0.16);
            if level > 0.0 {
                let a = ((v - ring_c.1).atan2(u - ring_c.0) + PI * 0.5).rem_euclid(TAU) / TAU;
                if a <= level {
                    ink(accent, smooth(1.6, 0.8, (d - 10.0).abs()));
                }
            }
        }
        Mode::Expanded => {
            if !info.has_art {
                // Artwork tile with a gradient and a note. The overlay paints the real cover
                // over this tile when the player reports one.
                let art = round_rect_sd(u, v, 18.0 + 28.0, 16.0 + 28.0, 56.0, 56.0, 14.0);
                let g = ((u - 18.0) / 56.0 + (v - 16.0) / 56.0) * 0.5;
                ink(
                    mix(accent, [0.25, 0.2, 0.35], g.clamp(0.0, 1.0)),
                    smooth(0.6, -0.6, art),
                );
                // A music note: head, stem and flag.
                let (nx, ny) = (u - 46.0, v - 44.0);
                let head = smooth(3.4, 2.4, ((nx + 2.0).powi(2) + (ny - 8.0).powi(2)).sqrt());
                let stem = stroke(nx, ny, (1.0, 8.0), (1.0, -9.0), 1.1);
                let flag = stroke(nx, ny, (1.0, -9.0), (7.0, -5.0), 1.1);
                ink([0.1, 0.07, 0.12], head.max(stem).max(flag));
            }
            // Live visualiser on the right.
            for i in 0..4u8 {
                let level = if info.playing {
                    info.levels[i as usize].max(0.2)
                } else {
                    0.2 + 0.15 * (t * 2.0 + f32::from(i)).sin().abs()
                };
                let bh = 6.0 + 26.0 * level;
                let bx = w - 18.0 - 30.0 + f32::from(i) * 9.0;
                ink(
                    accent,
                    smooth(0.5, -0.5, round_rect_sd(u, v, bx, 44.0, 4.0, bh, 2.0)),
                );
            }
            // Progress.
            let (px0, px1, py) = (18.0, w - 18.0, 90.0);
            ink(
                white,
                pill_cover(u, v, (px0 + px1) / 2.0, py, px1 - px0, 4.0) * 0.18,
            );
            let fw = (px1 - px0) * info.progress.clamp(0.0, 1.0);
            if fw > 1.0 {
                ink(accent, pill_cover(u, v, px0 + fw / 2.0, py, fw, 4.0));
                ink(
                    white,
                    smooth(
                        4.6,
                        3.4,
                        ((u - (px0 + fw)).powi(2) + (v - py).powi(2)).sqrt(),
                    ),
                );
            }
            // Controls: previous, play or pause, next.
            let cyc = 118.0;
            let mid = w / 2.0;
            // A skip glyph: a bar and a triangle pointing away from it.
            let tri = |dir: f32, x0: f32| {
                let bar = stroke(
                    u,
                    v,
                    (x0 + dir * 6.0, cyc - 6.5),
                    (x0 + dir * 6.0, cyc + 6.5),
                    1.2,
                );
                let lx = (u - x0) * dir;
                let half = 6.5 * (1.0 - (lx + 6.0) / 12.0);
                let inside_tri = if (-6.0..6.0).contains(&lx) && (v - cyc).abs() < half {
                    1.0
                } else {
                    0.0
                };
                bar.max(inside_tri)
            };
            ink(white, tri(-1.0, mid - 52.0) * 0.9);
            ink(white, tri(1.0, mid + 52.0) * 0.9);
            ink(
                accent,
                smooth(
                    0.6,
                    -0.6,
                    ((u - mid).powi(2) + (v - cyc).powi(2)).sqrt() - 17.0,
                ),
            );
            let dark = [0.12, 0.08, 0.1];
            if info.playing {
                ink(dark, pill_cover(u, v, mid - 4.0, cyc, 3.4, 12.0));
                ink(dark, pill_cover(u, v, mid + 4.0, cyc, 3.4, 12.0));
            } else {
                let (lx, ly) = (u - mid + 3.0, v - cyc);
                if lx > -1.0 && lx < 11.0 && ly.abs() < 7.0 * (1.0 - (lx + 1.0) / 12.0) + 0.3 {
                    ink(dark, 1.0);
                }
            }
            // Status pills: Wi-Fi on the left, battery on the right.
            ink(
                white,
                pill_cover(u, v, 20.0 + 31.0, 118.0, 62.0, 24.0) * 0.1,
            );
            let steps = info.wifi_bars;
            let lit = [
                if steps > 0 { 1.0 } else { 0.3 },
                if steps > 1 { 1.0 } else { 0.3 },
                if steps > 2 { 1.0 } else { 0.3 },
                if steps > 3 { 1.0 } else { 0.3 },
            ];
            ink(
                accent,
                wifi_icon((u - 36.0) * 1.4, (v - 118.0) * 1.4 + 1.0, lit),
            );
            ink(
                white,
                pill_cover(u, v, w - 20.0 - 22.0, 118.0, 44.0, 24.0) * 0.1,
            );
        }
    }
    premultiplied(px)
}

fn premultiplied(px: [f32; 4]) -> [f32; 4] {
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(island: &mut Island) {
        for _ in 0..120 {
            island.tick(1.0 / 60.0);
        }
    }

    #[test]
    fn each_mode_springs_to_its_size_without_overshoot() {
        let mut island = Island::new();
        assert_eq!(island.shape(), (148.0, 30.0, 15.0));
        island.set_charging(true, 88);
        let mut widest = 0.0f32;
        for _ in 0..150 {
            island.tick(1.0 / 60.0);
            widest = widest.max(island.shape().0);
        }
        assert_eq!(island.mode(), Mode::Charging);
        assert_eq!(island.shape(), (288.0, 46.0, 23.0));
        assert!(widest <= 288.0 + 0.01, "critically damped: {widest}");
    }

    #[test]
    fn a_notice_opens_for_2_5_seconds_then_returns_to_charging() {
        let mut island = Island::new();
        island.set_charging(true, 50);
        island.notify(Notice::Wifi {
            ssid: "Cafe".into(),
        });
        assert_eq!(island.mode(), Mode::Wifi);
        for _ in 0..(2.4 * 60.0) as usize {
            island.tick(1.0 / 60.0);
        }
        assert_eq!(island.mode(), Mode::Wifi);
        for _ in 0..12 {
            island.tick(1.0 / 60.0);
        }
        assert_eq!(island.mode(), Mode::Charging);
        island.notify(Notice::Bluetooth {
            name: "Buds".into(),
            connected: true,
            battery: Some(80),
        });
        settle(&mut island);
        assert_eq!(island.shape().0, 292.0);
    }

    #[test]
    fn expanded_beats_everything_and_toggles() {
        let mut island = Island::new();
        island.notify(Notice::Wifi { ssid: "x".into() });
        island.toggle_expanded();
        assert_eq!(island.mode(), Mode::Expanded);
        settle(&mut island);
        assert_eq!(island.shape(), (360.0, 148.0, 34.0));
        island.toggle_expanded();
        assert_eq!(island.mode(), Mode::Wifi);
    }

    #[test]
    fn the_charging_scene_closes_by_itself_but_a_preview_stays() {
        let mut island = Island::new();
        island.set_charging(true, 80);
        for _ in 0..(8 * 60) {
            island.tick(1.0 / 60.0);
        }
        assert_eq!(island.mode(), Mode::Idle);
        assert!(island.at_rest(), "no animation loop is left running");
        island.hold_charging(true, 80);
        for _ in 0..(20 * 60) {
            island.tick(1.0 / 60.0);
        }
        assert_eq!(island.mode(), Mode::Charging);
    }

    #[test]
    fn rests_when_idle_and_settled() {
        let mut island = Island::new();
        assert!(island.at_rest());
        island.notify(Notice::Wifi { ssid: "x".into() });
        assert!(!island.at_rest());
        for _ in 0..(6 * 60) {
            island.tick(1.0 / 60.0);
        }
        assert!(island.at_rest());
    }

    #[test]
    fn content_waits_for_the_shape() {
        let mut island = Island::new();
        island.set_charging(true, 70);
        assert!(island.content_alpha() < 0.01);
        settle(&mut island);
        assert!((island.content_alpha() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn expanded_slots_show_the_times_when_the_length_is_known() {
        let mut island = Island::new();
        island.toggle_expanded();
        island.info.duration_secs = 245;
        island.info.elapsed_secs = 65;
        let slots = text_slots(&island);
        let texts: Vec<&str> = slots.iter().map(|slot| slot.text.as_str()).collect();
        assert!(texts.contains(&"1:05"), "elapsed present: {texts:?}");
        assert!(texts.contains(&"-3:00"), "remaining present: {texts:?}");
        island.info.duration_secs = 0;
        island.info.elapsed_secs = 0;
        let slots = text_slots(&island);
        assert_eq!(slots.len(), 4, "no times without a known length");
    }

    #[test]
    fn the_watcher_ignores_the_first_reading_and_reports_changes() {
        let mut w = Watcher::default();
        assert!(w.observe_wifi(Some("A")).is_none());
        assert!(w.observe_wifi(Some("A")).is_none());
        assert_eq!(
            w.observe_wifi(Some("B")),
            Some(Notice::Wifi { ssid: "B".into() })
        );
        assert!(w.observe_wifi(None).is_none());
        assert_eq!(
            w.observe_wifi(Some("B")),
            Some(Notice::Wifi { ssid: "B".into() })
        );

        let mut b = Watcher::default();
        assert!(b.observe_bluetooth(&[("Buds".into(), false)]).is_empty());
        let on = b.observe_bluetooth(&[("Buds".into(), true)]);
        assert_eq!(on.len(), 1);
        assert!(matches!(
            &on[0],
            Notice::Bluetooth {
                connected: true,
                ..
            }
        ));
        assert!(b.observe_bluetooth(&[("Buds".into(), true)]).is_empty());
        let off = b.observe_bluetooth(&[]);
        assert!(matches!(
            &off[0],
            Notice::Bluetooth {
                connected: false,
                ..
            }
        ));
    }

    #[test]
    fn painting_leaves_the_corner_clear_and_the_middle_dark() {
        let mut island = Island::new();
        island.hold_charging(true, 88);
        settle(&mut island);
        let canvas = paint(&island, 1.0);
        assert_eq!(
            canvas.bgra.len(),
            (canvas.width * canvas.height * 4) as usize
        );
        assert_eq!(canvas.bgra[3], 0);
        let (w, _, _) = island.shape();
        let mid =
            ((MARGIN as u32 + 6) * canvas.width + (180.0 + MARGIN - w / 2.0 + 150.0) as u32) * 4;
        assert!(canvas.bgra[mid as usize + 3] > 200);
    }

    #[test]
    fn text_matches_the_mode() {
        let mut island = Island::new();
        assert!(text_slots(&island).is_empty());
        island.set_charging(true, 88);
        settle(&mut island);
        let slots = text_slots(&island);
        assert_eq!(slots[0].text, "Charging · Glow Edge");
        assert_eq!(slots[1].text, "88%");
        island.glow = Glow::Aurora;
        assert_eq!(text_slots(&island)[0].text, "Charging · Aurora");
    }

    #[test]
    fn a_connected_headset_leaves_the_idle_island_dark() {
        let mut island = Island::new();
        island.info.bt_device = Some(("Headphones".to_owned(), Some(82)));
        let canvas = paint(&island, 1.0);
        // Sample the middle of the pill, away from the glyph and the bars: it must stay near-black,
        // not tinted by the battery dot's colour.
        let (w, h, _) = island.shape();
        let x = (canvas.width as f32 / 2.0 + w * 0.05) as usize;
        let y = (MARGIN + h / 2.0) as usize;
        let at = (y * canvas.width as usize + x) * 4;
        let (b, g, r) = (canvas.bgra[at], canvas.bgra[at + 1], canvas.bgra[at + 2]);
        assert!(g < 60 && r < 60 && b < 60, "centre was {r},{g},{b}");
    }
}
