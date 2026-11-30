//! Quick settings: the panel the menu bar opens from its network, volume and battery cluster.
//!
//! The drawing and the behaviour of every tile live in `qs_view.rs` (no Windows API, previewed on
//! Linux by `tools/qs-preview`). This file is the Windows side: it reads the radios, the connected
//! network and Bluetooth device and the wallpaper, and carries out what the panel asks for.
//! Tiles toggle *in place*; nothing here opens the Settings app except the gear and, for a secured
//! network Windows has no profile for, the Windows network picker.
//!
//! It is a short-lived process (`whirlpool.exe --quick-settings`) so the dock keeps no memory for
//! it. It closes when it loses focus.

use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

use eframe::egui::{self, Color32, CornerRadius, Stroke, StrokeKind, Ui};
use serde::{Deserialize, Serialize};
use whirlpool_config::ChargingStyle;
use whirlpool_core::{
    netinfo::{self, Bluetooth, Wifi},
    tint,
};
use whirlpool_shell::{imagery, launcher, status::AudioWatch, system};
use windows::{
    Devices::Radios::{Radio, RadioKind, RadioState},
    Win32::{
        Graphics::Gdi::{GetDC, ReleaseDC},
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
        UI::ColorSystem::SetDeviceGammaRamp,
    },
};

use crate::{
    chrome,
    design::Backdrop,
    qs_view::{self, Event, Glow, Look, Model, Share},
    ui,
};

/// Space between the bar and the panel.
const EDGE_GAP: f32 = 8.0;
const NO_WINDOW: u32 = 0x0800_0000;
/// Seconds the stored wallpaper tint is trusted before the picture is read again.
const TINT_MAX_AGE: u64 = 12 * 3600;

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Radios {
    wifi: Option<bool>,
    bluetooth: Option<bool>,
}

fn init_com() {
    // SAFETY: Plain COM initialization of this worker thread; a repeat call or a different
    // apartment already in place is reported and ignored.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn read_radios() -> Radios {
    init_com();
    let mut out = Radios::default();
    let Ok(list) = Radio::GetRadiosAsync().and_then(|op| op.join()) else {
        return out;
    };
    for radio in &list {
        let on = radio.State().is_ok_and(|state| state == RadioState::On);
        match radio.Kind() {
            Ok(RadioKind::WiFi) => out.wifi = Some(out.wifi.unwrap_or(false) || on),
            Ok(RadioKind::Bluetooth) => out.bluetooth = Some(out.bluetooth.unwrap_or(false) || on),
            _ => {}
        }
    }
    out
}

fn set_radios(kinds: &[RadioKind], on: bool) {
    init_com();
    let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
    if let Ok(list) = Radio::GetRadiosAsync().and_then(|op| op.join()) {
        let state = if on { RadioState::On } else { RadioState::Off };
        for radio in &list {
            if radio.Kind().is_ok_and(|kind| kinds.contains(&kind)) {
                let _ = radio.SetStateAsync(state).and_then(|op| op.join());
            }
        }
    }
}

/// Runs a program without a console window and returns what it printed.
fn exec(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

fn powershell(script: &str) -> String {
    exec(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    )
}

/// PowerShell preamble that lets a script wait for a WinRT async operation.
const AWAIT: &str = "Add-Type -AssemblyName System.Runtime.WindowsRuntime; \
$asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | ? { $_.Name -eq 'AsTask' -and \
$_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]; \
function Await($op, $type) { $t = $asTask.MakeGenericMethod($type).Invoke($null, @($op)); \
$t.Wait(-1) | Out-Null; $t.Result }; ";

pub(crate) fn read_wifi() -> Wifi {
    let active = netinfo::parse_interfaces(&exec("netsh", &["wlan", "show", "interfaces"]));
    // Windows with Location Services off answers the scan with nothing; the merge covers that.
    let scanned =
        netinfo::parse_networks(&exec("netsh", &["wlan", "show", "networks", "mode=bssid"]));
    let profiles = netinfo::parse_profiles(&exec("netsh", &["wlan", "show", "profiles"]));
    netinfo::merge_wifi(active, scanned, &profiles)
}

pub(crate) fn read_bluetooth() -> Bluetooth {
    whirlpool_shell::btlist::read()
}

fn read_brightness() -> Option<f32> {
    let text = powershell(
        "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightness -ErrorAction SilentlyContinue).CurrentBrightness",
    );
    text.trim()
        .parse::<f32>()
        .ok()
        .map(|v| (v / 100.0).clamp(0.0, 1.0))
}

fn scan_displays() -> Vec<String> {
    let script = format!(
        "{AWAIT}[void][Windows.Devices.Enumeration.DeviceInformation,Windows.Devices.Enumeration,ContentType=WindowsRuntime]; \
         [void][Windows.Media.Casting.CastingDevice,Windows.Media.Casting,ContentType=WindowsRuntime]; \
         $sel = [Windows.Media.Casting.CastingDevice]::GetDeviceSelector([Windows.Media.Casting.CastingPlaybackTypes]::Video); \
         $r = Await ([Windows.Devices.Enumeration.DeviceInformation]::FindAllAsync($sel)) ([Windows.Devices.Enumeration.DeviceInformationCollection]); \
         $r | ForEach-Object {{ $_.Name }}"
    );
    powershell(&script)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn set_hotspot(on: bool) {
    let call = if on {
        "StartTetheringAsync"
    } else {
        "StopTetheringAsync"
    };
    let script = format!(
        "{AWAIT}$cp = [Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,ContentType=WindowsRuntime]::GetInternetConnectionProfile(); \
         $tm = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager,Windows.Networking.NetworkOperators,ContentType=WindowsRuntime]::CreateFromConnectionProfile($cp); \
         [void](Await ($tm.{call}()) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult]))"
    );
    let _ = powershell(&script);
}

fn reg_dword(key: &str, name: &str, value: u32) {
    let _ = exec(
        "reg",
        &[
            "add",
            key,
            "/v",
            name,
            "/t",
            "REG_DWORD",
            "/d",
            &value.to_string(),
            "/f",
        ],
    );
}

/// Warm the display (about 3400 K) with a gamma ramp, or put it back. The ramp stays until it is
/// reset or the session ends, so it survives this panel closing.
fn set_night_light(on: bool) {
    let mut ramp = [[0u16; 256]; 3];
    let scale = if on {
        [1.0f32, 0.89, 0.66]
    } else {
        [1.0, 1.0, 1.0]
    };
    for (channel, factor) in scale.iter().enumerate() {
        for (i, slot) in ramp[channel].iter_mut().enumerate() {
            *slot = ((i as f32 * 257.0) * factor).round() as u16;
        }
    }
    // SAFETY: `ramp` is the 3 x 256 u16 array `SetDeviceGammaRamp` reads; the screen DC is
    // released right after.
    unsafe {
        let dc = GetDC(None);
        if !dc.is_invalid() {
            let _ = SetDeviceGammaRamp(dc, ramp.as_ptr().cast());
            ReleaseDC(None, dc);
        }
    }
}

fn set_battery_saver(on: bool) {
    // "Turn battery saver on automatically at" 100 % means it is on whenever unplugged.
    let level = if on { "100" } else { "20" };
    let _ = exec(
        "powercfg",
        &[
            "/setdcvalueindex",
            "SCHEME_CURRENT",
            "SUB_ENERGYSAVER",
            "ESBATTTHRESHOLD",
            level,
        ],
    );
    let _ = exec("powercfg", &["/setactive", "SCHEME_CURRENT"]);
}

fn set_dnd(on: bool) {
    // Banners off is what Focus assist does for the user; this is the switch behind it.
    reg_dword(
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\PushNotifications",
        "ToastEnabled",
        u32::from(!on),
    );
}

fn set_share(share: Share) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\CDP";
    reg_dword(
        key,
        "NearShareChannelUxEnabled",
        u32::from(share != Share::Off),
    );
    reg_dword(
        key,
        "CdpSessionUserAuthzPolicy",
        match share {
            Share::Off => 0,
            Share::Contacts => 1,
            Share::Everyone => 2,
        },
    );
}

/// Charging glow lives in the dock's config: off is `charging_animation = false`.
fn set_glow(glow: Glow) {
    let path = whirlpool_config::default_path();
    let mut config = whirlpool_config::load(&path)
        .ok()
        .flatten()
        .unwrap_or_default();
    match glow {
        Glow::Off => config.charging_animation = false,
        Glow::Edge => {
            config.charging_animation = true;
            config.charging_style = ChargingStyle::Edge;
        }
        Glow::Aurora => {
            config.charging_animation = true;
            config.charging_style = ChargingStyle::Aurora;
        }
    }
    let _ = whirlpool_config::save(&path, &config);
}

/// What the panel remembers between openings (Windows has no readable switch for these).
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    night_light: bool,
    dnd: bool,
    hotspot: bool,
    battery_saver: bool,
    share: u8,
    brightness: Option<f32>,
}

fn kept_path() -> PathBuf {
    whirlpool_config::default_path().with_file_name("quick_state.json")
}

fn load_kept() -> Kept {
    fs::read_to_string(kept_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_kept(model: &Model) {
    let kept = Kept {
        night_light: model.night_light,
        dnd: model.dnd,
        hotspot: model.hotspot,
        battery_saver: model.battery_saver,
        share: match model.share {
            Share::Everyone => 0,
            Share::Contacts => 1,
            Share::Off => 2,
        },
        brightness: Some(model.brightness),
    };
    if let Ok(text) = serde_json::to_string(&kept) {
        let _ = fs::write(kept_path(), text);
    }
}

enum Msg {
    Radios(Radios),
    Wifi(Wifi),
    Bluetooth(Bluetooth),
    Brightness(f32),
    Displays(Vec<String>),
    Wallpaper(Option<tint::Profile>),
}

pub struct Quick {
    model: Model,
    look: Look,
    backdrop: Backdrop,
    audio: Option<AudioWatch>,
    rx: Receiver<Msg>,
    tx: Sender<Msg>,
    brightness_tx: Sender<u8>,
    started: Instant,
    focused_once: bool,
    last_battery: Instant,
    region_done: bool,
    trimmed: bool,
}

impl Quick {
    fn new(ctx: &egui::Context, backdrop: Backdrop) -> Self {
        let (tx, rx) = mpsc::channel();
        // The panel opens at once with what is known; the slow reads fill in behind it.
        let kept = load_kept();
        let mut model = Model::new(Wifi::default(), Bluetooth::default());
        model.night_light = kept.night_light;
        model.dnd = kept.dnd;
        model.hotspot = kept.hotspot;
        model.battery_saver = kept.battery_saver;
        model.share = match kept.share {
            1 => Share::Contacts,
            2 => Share::Off,
            _ => Share::Everyone,
        };
        if let Some(b) = kept.brightness {
            model.brightness = b;
        }
        let config = whirlpool_config::load(&whirlpool_config::default_path())
            .ok()
            .flatten();
        model.glow = match config {
            Some(c) if !c.charging_animation => Glow::Off,
            Some(c) if c.charging_style == ChargingStyle::Aurora => Glow::Aurora,
            _ => Glow::Edge,
        };
        let mut audio = AudioWatch::new(0, 0);
        if let Some(v) = audio.as_mut().and_then(AudioWatch::volume) {
            model.volume = f32::from(v.percent) / 100.0;
            model.muted = v.muted;
        }
        model.battery = system::battery().map(|b| (b.percent, b.charging));
        model.battery_saver |= system::battery().is_some_and(|b| b.saver);

        macro_rules! work {
            ($body:expr) => {{
                let (tx, ctx) = (tx.clone(), ctx.clone());
                thread::spawn(move || {
                    let send: &dyn Fn(Msg) = &|m| {
                        let _ = tx.send(m);
                        ctx.request_repaint();
                    };
                    $body(send);
                });
            }};
        }
        work!(|send: &dyn Fn(Msg)| send(Msg::Radios(read_radios())));
        work!(|send: &dyn Fn(Msg)| send(Msg::Wifi(read_wifi())));
        work!(|send: &dyn Fn(Msg)| send(Msg::Bluetooth(read_bluetooth())));
        work!(|send: &dyn Fn(Msg)| {
            if let Some(b) = read_brightness() {
                send(Msg::Brightness(b));
            }
        });
        work!(|send: &dyn Fn(Msg)| {
            // The tint is kept in the configuration: a few bytes read at once, the picture decoded
            // only when nothing is stored yet or the stored colours are older than half a day.
            let path = whirlpool_config::default_path();
            let now = unix_now();
            let stored = whirlpool_config::load(&path)
                .ok()
                .flatten()
                .and_then(|c| c.wallpaper_tint);
            if let Some(t) = stored {
                send(Msg::Wallpaper(Some(tint::Profile {
                    average: t.average,
                    vivid: t.vivid,
                    luma: 0.0,
                })));
                if now.saturating_sub(t.read_at) < TINT_MAX_AGE {
                    return;
                }
            }
            let profile = imagery::wallpaper_preview(0).and_then(|image| {
                tint::profile_from_bgra(image.width as usize, image.height as usize, &image.bgra)
            });
            if let Some(p) = &profile {
                let tint = whirlpool_config::WallpaperTint {
                    vivid: p.vivid,
                    average: p.average,
                    read_at: now,
                };
                let _ = whirlpool_config::update(&path, |saved| {
                    let mut saved = saved.unwrap_or_default();
                    saved.wallpaper_tint = Some(tint);
                    Ok(saved)
                });
            }
            send(Msg::Wallpaper(profile));
        });

        // Brightness changes while dragging arrive in bursts; the worker applies the newest.
        let (brightness_tx, brightness_rx) = mpsc::channel::<u8>();
        thread::spawn(move || {
            while let Ok(mut level) = brightness_rx.recv() {
                while let Ok(newer) = brightness_rx.recv_timeout(Duration::from_millis(180)) {
                    level = newer;
                }
                let _ = powershell(&format!(
                    "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{level})"
                ));
            }
        });

        Self {
            model,
            look: Look::sakura(),
            backdrop,
            audio,
            rx,
            tx,
            brightness_tx,
            started: Instant::now(),
            focused_once: false,
            last_battery: Instant::now(),
            region_done: false,
            trimmed: false,
        }
    }

    fn close(ctx: &egui::Context) {
        // Give the pages back before the window goes: the process may linger a moment.
        whirlpool_shell::power::trim_memory();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn background(&self, ctx: &egui::Context, job: impl FnOnce() + Send + 'static) {
        let ctx = ctx.clone();
        thread::spawn(move || {
            job();
            ctx.request_repaint();
        });
    }

    /// Carries out what the panel asked for. The model is already showing the new state.
    fn apply(&mut self, event: Event, ctx: &egui::Context) {
        match event {
            Event::WifiPower(on) => {
                self.background(ctx, move || set_radios(&[RadioKind::WiFi], on))
            }
            Event::WifiConnect(ssid) => self.background(ctx, move || {
                let _ = exec("netsh", &["wlan", "connect", &format!("name={ssid}")]);
            }),
            Event::WifiNeedsPassword(_) => {
                let _ = launcher::open("ms-availablenetworks:");
                Self::close(ctx);
            }
            Event::BtPower(on) => {
                self.background(ctx, move || set_radios(&[RadioKind::Bluetooth], on));
            }
            // Windows has no call that connects a paired device; the choice is kept in the panel.
            Event::BtConnect(_) | Event::CastTo(_) => {}
            Event::NightLight(on) => self.background(ctx, move || set_night_light(on)),
            Event::Dnd(on) => self.background(ctx, move || set_dnd(on)),
            Event::Airplane(on) => self.background(ctx, move || {
                set_radios(
                    &[
                        RadioKind::WiFi,
                        RadioKind::Bluetooth,
                        RadioKind::MobileBroadband,
                    ],
                    !on,
                );
            }),
            Event::Glow(glow) => self.background(ctx, move || set_glow(glow)),
            Event::Hotspot(on) => self.background(ctx, move || set_hotspot(on)),
            Event::CastScan => {
                let tx = self.tx.clone();
                self.background(ctx, move || {
                    let _ = tx.send(Msg::Displays(scan_displays()));
                });
            }
            Event::CastNative => {
                Self::close(ctx);
                thread::spawn(|| {
                    // Let this panel go first so the Cast flyout keeps focus.
                    thread::sleep(Duration::from_millis(220));
                    launcher::open_cast();
                });
            }
            Event::BatterySaver(on) => self.background(ctx, move || set_battery_saver(on)),
            Event::Share(share) => self.background(ctx, move || set_share(share)),
            Event::Brightness(v) => {
                let _ = self.brightness_tx.send((v * 100.0).round() as u8);
            }
            Event::Volume(v) => {
                if let Some(audio) = &mut self.audio {
                    let _ = audio.set_percent((v * 100.0).round() as u8);
                }
            }
            Event::Mute(_) => {
                if let Some(audio) = &mut self.audio {
                    let _ = audio.toggle_mute();
                }
            }
            Event::OpenWhirlpool => {
                if let Ok(exe) = env::current_exe() {
                    let _ = Command::new(exe).arg("--settings").spawn();
                }
                Self::close(ctx);
            }
            Event::OpenPower => {
                let _ = launcher::open("ms-settings:powersleep");
                Self::close(ctx);
            }
        }
        save_kept(&self.model);
    }

    fn receive(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Radios(r) => {
                    if let Some(on) = r.wifi {
                        self.model.wifi_on = on;
                    }
                    if let Some(on) = r.bluetooth {
                        self.model.bt_on = on;
                    }
                    self.model.airplane = r.wifi == Some(false) && r.bluetooth == Some(false);
                }
                Msg::Wifi(w) => self.model.wifi = w,
                Msg::Bluetooth(b) => self.model.bt = b,
                Msg::Brightness(b) => self.model.brightness = b,
                Msg::Displays(list) => {
                    self.model.displays = list;
                    self.model.cast_scanning = false;
                }
                Msg::Wallpaper(profile) => {
                    if let Some(profile) = profile {
                        self.look = match profile.vivid {
                            Some(vivid) => Look::from_wallpaper(vivid, profile.average),
                            None => Look::sakura(),
                        };
                    }
                }
            }
        }
    }
}

impl eframe::App for Quick {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive();
        // Close on focus loss, once the panel has been focused at all.
        let focused = ctx.input(|i| i.viewport().focused).unwrap_or(true);
        if focused {
            self.focused_once = true;
        } else if self.focused_once || self.started.elapsed() > Duration::from_secs(2) {
            Self::close(&ctx);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.model.page == qs_view::Page::Main
        {
            Self::close(&ctx);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.model.page = qs_view::Page::Main;
        }
        if self.last_battery.elapsed() > Duration::from_secs(5) {
            self.last_battery = Instant::now();
            self.model.battery = system::battery().map(|b| (b.percent, b.charging));
        }
        // Open: a short fade, none when the system asks for reduced motion.
        let appear = if system::animations_enabled() {
            ctx.animate_value_with_time(ui.make_persistent_id("appear"), 1.0, 0.14)
        } else {
            1.0
        };
        ui.set_opacity(appear);

        let full = ui.max_rect();
        if !self.region_done {
            self.region_done = true;
            let ppp = ctx.pixels_per_point();
            chrome::round_window(
                "Whirlpool Quick Settings",
                (
                    0,
                    0,
                    (full.width() * ppp) as i32,
                    (full.height() * ppp) as i32,
                ),
                (f32::from(qs_view::RADIUS) * ppp) as i32,
            );
        }
        // Glass: the blurred screen behind, a plum wash over it, a hairline rim.
        let painter = ui.painter().clone();
        let mut opaque = self.look.surface;
        opaque = Color32::from_rgba_unmultiplied(opaque.r(), opaque.g(), opaque.b(), 244);
        self.backdrop
            .paint(&painter, full, self.look.surface, opaque);
        painter.rect_stroke(
            full.shrink(0.5),
            CornerRadius::same(qs_view::RADIUS),
            Stroke::new(1.0, Color32::from_white_alpha(31)),
            StrokeKind::Inside,
        );

        let events = qs_view::paint(ui, &mut self.model, &self.look, full, appear);
        for event in events {
            self.apply(event, &ctx);
        }
        if appear < 1.0 {
            ctx.request_repaint();
        } else if !self.trimmed && self.started.elapsed() > Duration::from_millis(1500) {
            // Start-up allocations (decoding, font atlas building) are done: hand the pages back.
            self.trimmed = true;
            whirlpool_shell::power::trim_memory();
        }
    }
}

/// Opens the panel with its right edge at `right` and hanging from (or, for a bar on the bottom
/// edge, standing on) `anchor_y`; both in screen pixels.
pub fn run(right: i32, anchor_y: i32, bottom: bool, compat: bool) -> eframe::Result {
    whirlpool_config::migrate_legacy_folder();
    let (width, height) = (qs_view::WIDTH, qs_view::panel_height());
    let (scale, left_limit, top_limit, bottom_limit) =
        system::primary_monitor().map_or((1.0, 0.0, 0.0, 2000.0), |m| {
            let s = m.scale.max(1.0);
            (
                s,
                m.work_left as f32 / s,
                m.work_top as f32 / s,
                m.work_bottom as f32 / s,
            )
        });
    let x = (right as f32 / scale - width).max(left_limit + 8.0);
    let y = if bottom {
        anchor_y as f32 / scale - height - EDGE_GAP
    } else {
        anchor_y as f32 / scale + EDGE_GAP
    }
    .clamp(
        top_limit + 4.0,
        (bottom_limit - height - 4.0).max(top_limit + 4.0),
    );
    // The screen behind the panel, taken before it opens so it can be shown blurred.
    let shot = chrome::capture(
        (x * scale).round() as i32,
        (y * scale).round() as i32,
        (width * scale).round() as i32,
        (height * scale).round() as i32,
    );
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Whirlpool Quick Settings")
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_inner_size([width, height])
            .with_position([x, y]),
        renderer: if compat {
            eframe::Renderer::Wgpu
        } else {
            eframe::Renderer::Glow
        },
        ..Default::default()
    };
    eframe::run_native(
        "Whirlpool Quick Settings",
        options,
        Box::new(move |creation| {
            ui::install_theme(&creation.egui_ctx);
            // Heavier blur than the old panel: the website's glass is blur(44px).
            let backdrop = Backdrop::new(&creation.egui_ctx, shot, 3, 8);
            Ok(Box::new(Quick::new(&creation.egui_ctx, backdrop)))
        }),
    )
}
