//! The Dynamic Island: a small pill at the top centre of the primary monitor.
//!
//! Compact, it shows what matters without opening anything: the Bluetooth-audio
//! glyph and a battery dot on the left, and on the right either a live waveform
//! (something is playing) or the clock. It reacts to real events, each for its
//! moment and never longer: the charger being plugged in (a rotating accent
//! glow and the level), a Wi-Fi network change (`Connected` and the SSID), and a
//! Bluetooth device connecting (its name and, when Windows reports it, its
//! battery as a ring). Clicking or hovering expands it into a Now Playing
//! panel: cover, title, artist, progress, transport controls, a live spectrum
//! from the default output device, and the status pills (battery, Bluetooth,
//! Wi-Fi). It never takes focus.
//!
//! Sizes follow the Dynamic Island metrics: 168x34 compact, 288x46 charging,
//! 276x44 Wi-Fi, 292x46 Bluetooth and 360x148 expanded. The pill resizes with a
//! critically damped spring at 60 fps. Idle costs nothing: the timer stops
//! once the spring settles and there is nothing to refresh; the visualizer
//! only samples the audio meter while the panel is expanded.

use std::{
    f32::consts::TAU,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use whirlpool_shell::status::NetworkWatch;
use windows::{
    Foundation::TypedEventHandler,
    UI::Composition::{
        CompositionRoundedRectangleGeometry, ContainerVisual, Desktop::DesktopWindowTarget,
        ShapeVisual, SpriteVisual, VisualCollection,
    },
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Media::Audio::{
            Endpoints::IAudioMeterInformation, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            LibraryLoader::GetModuleHandleW,
            WinRT::Composition::ICompositorDesktopInterop,
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, HTCLIENT, HTTRANSPARENT,
            HWND_TOPMOST, RegisterClassW, SetWindowPos, ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_POPUP,
        },
    },
    core::{HSTRING, Interface, h, w},
};
use windows_numerics::{Vector2, Vector3};

use crate::{
    charge::smooth,
    gfx::{Gfx, Ink},
    hud::{accent, supersampled},
    menubar::visuals::{add_visual, retained_rounded_box, rgba},
    media::{self, Control},
};

const WINDOW_PAD: f32 = 16.0;
/// Pill vertical anchor inside the window.
const PILL_TOP: f32 = 2.0;

const COMPACT: (f32, f32) = (168.0, 34.0);
const CHARGING: (f32, f32) = (288.0, 46.0);
const WIFI: (f32, f32) = (276.0, 44.0);
const BLUETOOTH: (f32, f32) = (292.0, 46.0);
const EXPANDED: (f32, f32) = (360.0, 148.0);

/// Seconds a transient state (charger, Wi-Fi, Bluetooth) holds.
const TRANSIENT: Duration = Duration::from_secs(7);
/// Seconds the Wi-Fi and Bluetooth states hold; the charger one can be longer.
const SHORT: Duration = Duration::from_millis(2800);

const ISLAND_MEDIA: u32 = 0x8000 + 84;
const ISLAND_NETWORK: u32 = 0x8000 + 85;

const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_NCHITTEST: u32 = 0x0084;
const WM_DESTROY: u32 = 0x0002;
const HOVER_EXPAND: Duration = Duration::from_millis(350);
const HOVER_COLLAPSE: Duration = Duration::from_millis(700);

/// Which state the pill is showing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Charging,
    Wifi,
    Bluetooth,
    Expanded,
}

fn size_of(state: State) -> (f32, f32) {
    match state {
        State::Idle => COMPACT,
        State::Charging => CHARGING,
        State::Wifi => WIFI,
        State::Bluetooth => BLUETOOTH,
        State::Expanded => EXPANDED,
    }
}

/// A critically damped spring, integrated at the timer's cadence.
#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn new(at: f32) -> Self {
        Self { x: at, v: 0.0 }
    }

    /// `omega` in radians per second; higher snaps faster. Damping ratio 1.
    fn update(&mut self, target: f32, dt: f32, omega: f32) {
        let acceleration = -2.0 * omega * self.v - omega * omega * (self.x - target);
        self.v += acceleration * dt;
        self.x += self.v * dt;
    }

    fn settled(&self, target: f32) -> bool {
        (self.x - target).abs() < 0.05 && self.v.abs() < 1.0
    }
}

/// What the pointer clicked while the island was expanded.
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Media(Control),
    Collapse,
}

/// Interaction state shared with the window procedure.
struct Interaction {
    /// The window's top-left on screen; the window never moves.
    origin: (i32, i32),
    /// Pill bounds in client pixels (current, animated).
    pill: RECT,
    /// True while the pointer is inside the pill.
    inside: bool,
    /// When the pointer entered and left, for hover expand/collapse.
    entered: Option<Instant>,
    left: Option<Instant>,
    expanded: bool,
    /// Circle hit zones in client pixels: centre, radius and the action.
    buttons: Vec<(f32, f32, f32, Action)>,
    /// Queued actions, drained by the next `tick`.
    clicks: Vec<Action>,
    /// The network watcher posted since the last tick; `tick` runs the scan.
    net_dirty: bool,
}

impl Interaction {
    fn hit_client(&self, x: f32, y: f32) -> bool {
        x >= self.pill.left as f32
            && x < self.pill.right as f32
            && y >= self.pill.top as f32
            && y < self.pill.bottom as f32
    }

    fn hit_screen(&self, x: i32, y: i32) -> bool {
        self.hit_client(
            (x - self.origin.0) as f32,
            (y - self.origin.1) as f32,
        )
    }

    fn button_at(&self, x: f32, y: f32) -> Option<Action> {
        self.buttons.iter().find_map(|(cx, cy, r, action)| {
            ((x - cx).powi(2) + (y - cy).powi(2) <= r * r).then_some(*action)
        })
    }
}

/// Decode an `lParam` either as screen or client pixels.
fn point_of(l: LPARAM) -> (i32, i32) {
    (l as u16 as i16 as i32, (l >> 16) as u16 as i16 as i32)
}

thread_local! {
    static ISLAND: std::cell::RefCell<Option<Interaction>> = const { std::cell::RefCell::new(None) };
}

fn set_interaction(interaction: Interaction) {
    ISLAND.with(|slot| *slot.borrow_mut() = Some(interaction));
}

fn clear_interaction() {
    ISLAND.with(|slot| *slot.borrow_mut() = None);
}

/* ------------------------------------------------------------- Bitmaps */

fn over(out: &mut [f32; 4], colour: [f32; 3], alpha: f32) {
    for channel in 0..3 {
        out[channel] = colour[channel] * alpha + out[channel] * (1.0 - alpha);
    }
    out[3] = alpha + out[3] * (1.0 - alpha);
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

fn seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let len2 = abx * abx + aby * aby;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((px - a.0) * abx + (py - a.1) * aby) / len2).clamp(0.0, 1.0)
    };
    (((px - (a.0 + t * abx)).powi(2)) + ((py - (a.1 + t * aby)).powi(2))).sqrt()
}

/// The lightning bolt, in a box `w` x `h` logical pixels, filled with `colour`.
fn bolt_image(w: u32, h: u32) -> whirlpool_shell::icons::IconImage {
    let (pw, ph) = (w as f32, h as f32);
    let points = [
        (0.62, 0.0),
        (0.26, 0.58),
        (0.44, 0.58),
        (0.34, 1.0),
        (0.76, 0.40),
        (0.55, 0.40),
        (0.74, 0.0),
    ];
    supersampled(w, h, |x, y| {
        let (u, v) = (x / pw, y / ph);
        if in_convex(u, v, &points) {
            [1.0, 0.96, 0.75, 1.0]
        } else {
            [0.0; 4]
        }
    })
}

/// Three arcs of an accent wave (the Wi-Fi "connected" glyph).
fn wave_image(px: u32) -> whirlpool_shell::icons::IconImage {
    let accent = accent();
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        let c = (px as f32 / 2.0, px as f32 * 0.82);
        let d = ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt();
        for (index, radius) in [px as f32 * 0.22, px as f32 * 0.38, px as f32 * 0.54]
            .into_iter()
            .enumerate()
        {
            let band = (d - radius).abs() - px as f32 * 0.055;
            let lit = if y <= c.1 { 1.0 - index as f32 * 0.18 } else { 0.0 };
            if lit > 0.0 {
                over(&mut out, accent, smooth(0.8, -0.8, band) * lit);
            }
        }
        let d = ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt();
        if d < px as f32 * 0.085 && y <= c.1 {
            over(&mut out, accent, 1.0);
        }
        out
    })
}

/// The Bluetooth rune in `colour`.
fn bluetooth_image(px: u32, colour: [f32; 3]) -> whirlpool_shell::icons::IconImage {
    let unit = px as f32 / 26.0;
    let lines = [
        ((-5.0, -5.0), (5.0, 5.0)),
        ((5.0, 5.0), (0.0, 10.0)),
        ((0.0, 10.0), (0.0, -10.0)),
        ((0.0, -10.0), (5.0, -5.0)),
        ((5.0, -5.0), (-5.0, 5.0)),
    ];
    supersampled(px, px, |x, y| {
        let u = x / unit - 13.0;
        let v = y / unit - 13.0;
        let hit = lines.iter().any(|&(a, b)| seg_dist(u, v, a, b) < 1.35);
        let mut out = [0.0f32; 4];
        if hit {
            over(&mut out, colour, 0.98);
        }
        out
    })
}

/// A speaker with waves (the Bluetooth-audio glyph), in `colour`.
fn speaker_image(px: u32, colour: [f32; 3]) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let u = x / px as f32 * 26.0 - 13.0;
        let v = y / px as f32 * 26.0 - 13.0;
        let body = (-10.5..=-6.5).contains(&u) && (-3.4..=3.4).contains(&v);
        let cone = in_convex(
            u,
            v,
            &[(-7.0, -3.4), (-0.5, -8.6), (-0.5, 8.6), (-7.0, 3.4)],
        );
        let mut out = [0.0f32; 4];
        let mut bright = body || cone;
        for radius in [5.2f32, 9.0] {
            let (du, dv) = (u - 0.5, v);
            if du > 0.0 && dv.abs() <= du * 1.15 {
                let d = (du * du + dv * dv).sqrt();
                if (d - radius).abs() < 1.05 {
                    bright = true;
                }
            }
        }
        if bright {
            over(&mut out, colour, 0.98);
        }
        out
    })
}

/// A circular battery ring: the track and the arc at `fraction` of `colour`.
/// `None` draws only the track.
fn ring_image(px: u32, fraction: Option<f32>, colour: [f32; 3]) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        let c = px as f32 / 2.0;
        let d = ((x - c).powi(2) + (y - c).powi(2)).sqrt();
        let radius = c - 2.2;
        let track = (d - radius).abs() - 1.7;
        over(&mut out, [1.0, 1.0, 1.0], 0.16 * smooth(0.8, -0.8, track));
        if let Some(fraction) = fraction {
            let angle = (y - c).atan2(x - c) + std::f32::consts::FRAC_PI_2;
            let span = fraction.clamp(0.0, 1.0) * TAU;
            let a = if angle < 0.0 { angle + TAU } else { angle };
            if a <= span {
                over(&mut out, colour, smooth(0.8, -0.8, track));
            }
        }
        out
    })
}

/// The rotating conic glow ring for the charging state: one bright comet head
/// sweeping an accent tail. Rotation is a compositor animation on the sprite.
fn glow_ring_image(px: u32) -> whirlpool_shell::icons::IconImage {
    let accent = accent();
    let hot = [
        (accent[0] * 0.35 + 0.65).min(1.0),
        (accent[1] * 0.35 + 0.65).min(1.0),
        (accent[2] * 0.35 + 0.65).min(1.0),
    ];
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        let c = px as f32 / 2.0;
        let d = ((x - c).powi(2) + (y - c).powi(2)).sqrt();
        let radius = c - 2.6;
        let band = (d - radius).abs() - 2.1;
        let cover = smooth(0.9, -0.9, band);
        if cover <= 0.0 {
            return out;
        }
        let angle = (y - c).atan2(x - c) + std::f32::consts::FRAC_PI_2;
        let a = if angle < 0.0 { angle + TAU } else { angle };
        // The head is at angle 0 and the tail trails behind it.
        let trail = (TAU - a) / TAU;
        let energy = (1.0 - trail).powf(6.0);
        let colour = [
            accent[0] + (hot[0] - accent[0]) * energy,
            accent[1] + (hot[1] - accent[1]) * energy,
            accent[2] + (hot[2] - accent[2]) * energy,
        ];
        over(&mut out, colour, cover * (0.30 + 0.70 * energy));
        out
    })
}

/* --------------------------------------------------------- Audio meter */

/// Real output peak from the default render endpoint, for the visualizer bars.
struct Meter {
    meter: IAudioMeterInformation,
}

impl Meter {
    fn new() -> Option<Self> {
        // SAFETY: COM is initialized on this thread; the endpoint is read
        // through plain property calls.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device: IMMDevice = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            let meter: IAudioMeterInformation =
                device.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok()?;
            Some(Self { meter })
        }
    }

    /// 0..=1 peak of the render stream mix.
    fn peak(&self) -> f32 {
        // SAFETY: Plain call on a live COM object.
        unsafe { self.meter.GetPeakValue() }.unwrap_or(0.0).clamp(0.0, 1.0)
    }
}

use windows::Win32::Media::Audio::{eConsole, eRender};

/* ------------------------------------------------------ Bluetooth watch */

/// Events from the Bluetooth device watcher: `(name, connected)`.
type BtEvents = Arc<std::sync::Mutex<Vec<(String, bool)>>>;

/// A `DeviceWatcher` over the Bluetooth device selector. Fires on any paired
/// device appearing (bridged/connected) or going away; it is event-driven, so
/// there is nothing to poll.
struct BtWatcher {
    _watcher: windows::Devices::Enumeration::DeviceWatcher,
    events: BtEvents,
}

impl BtWatcher {
    fn start() -> Option<Self> {
        use windows::{
            Devices::{Bluetooth::BluetoothDevice, Enumeration::DeviceInformation},
            Foundation::TypedEventHandler,
        };
        let selector = BluetoothDevice::GetDeviceSelector().ok()?;
        let watcher = DeviceInformation::CreateWatcherAqsFilter(&selector).ok()?;
        let events: BtEvents = Arc::new(std::sync::Mutex::new(Vec::new()));
        for added in [true, false] {
            let store = events.clone();
            let handler =
                TypedEventHandler::new(move |_, _: &Option<windows::Devices::Enumeration::DeviceInformationUpdate>| {
                    if let Ok(mut guard) = store.lock() {
                        // The payload is irrelevant: any event means "scan again".
                        guard.push((String::new(), added));
                    }
                    Ok(())
                });
            if added {
                watcher.Added(&handler).ok()?;
            } else {
                watcher.Removed(&handler).ok()?;
            }
        }
        watcher.Start().ok()?;
        Some(Self {
            _watcher: watcher,
            events,
        })
    }

    /// How many events arrived since the last call.
    fn drain(&self) -> usize {
        self.events
            .lock()
            .map(|mut guard| std::mem::take(&mut *guard).len())
            .unwrap_or(0)
    }
}

/// Battery of a connected Bluetooth device, by display name, or `None` when
/// Windows does not report one. One PnP query, only on connect events.
fn bluetooth_battery(name: &str) -> Option<u8> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = format!(
        "$n = '{}'; \
         $d = Get-PnpDevice -Class Bluetooth -Status OK -EA SilentlyContinue | Where-Object {{ $_.FriendlyName -eq $n }} | Select-Object -First 1; \
         if ($d) {{ \
           $b = (Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName 'DEVPKEY_Bluetooth_Battery' -EA SilentlyContinue).Data; \
           if ($null -eq $b) {{ $b = (Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName '{{104EA319-6EE2-4701-BD47-8DDBF425BBE5}} 2' -EA SilentlyContinue).Data }}; \
           Write-Output $b \
         }}",
        name.replace('\'', "''")
    );
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|b| *b <= 100)
}

/// The connected Wi-Fi SSID, via one `netsh` call. Only run when the network
/// watcher signals a change, never on a timer.
fn connected_ssid() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    whirlpool_core::netinfo::parse_interfaces(&text).map(|(ssid, _)| ssid)
}

/// The Bluetooth devices currently reporting as connected, via one PnP scan.
/// Only run when a connect/disconnect event fires, never on a timer.
fn connected_bluetooth_names() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-PnpDevice -Class Bluetooth -Status OK -EA SilentlyContinue | ForEach-Object { $c = (Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName 'DEVPKEY_Device_Connected' -EA SilentlyContinue).Data; \"$($_.FriendlyName)|$($_.Status)|$c\" }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let merged =
        whirlpool_core::netinfo::merge_bluetooth(&whirlpool_core::netinfo::parse_pnp(&text));
    let count = merged.connected.map(|index| index + 1).unwrap_or(0);
    merged
        .devices
        .into_iter()
        .take(count)
        .map(|device| device.name)
        .collect()
}

/* ------------------------------------------------------------ Island */

/// What the island needs to redraw while it animates or is expanded.
struct Frame {
    bars: Vec<(ShapeVisual, CompositionRoundedRectangleGeometry)>,
    progress: Option<(ShapeVisual, CompositionRoundedRectangleGeometry, f32)>,
}

pub struct Island {
    hwnd: HWND,
    target: DesktopWindowTarget,
    group: ContainerVisual,
    contents: ContainerVisual,
    clip_geometry: CompositionRoundedRectangleGeometry,
    body: ShapeVisual,
    body_geometry: CompositionRoundedRectangleGeometry,
    shadow: SpriteVisual,
    scale: f32,
    window_width: i32,
    window_height: i32,
    state: State,
    shown_at: Instant,
    until: Option<Instant>,
    width: Spring,
    height: Spring,
    /// The compact/base size the spring eases toward, per state.
    target_width: (f32, f32),
    media: Option<media::Watch>,
    media_enabled: bool,
    last_media: Option<(u64, bool)>,
    _network: Option<NetworkWatch>,
    bluetooth: Option<BtWatcher>,
    bluetooth_names: Vec<String>,
    bluetooth_ready: Instant,
    bt_seeded: bool,
    ssid_seeded: bool,
    last_ssid: Option<String>,
    charging_label: String,
    frame: Option<Frame>,
    meter: Option<Meter>,
    peaks: Vec<f32>,
    last_tick: Instant,
    last_clock: String,
    last_percent: Option<u8>,
    track_title: String,
    track_artist: String,
}

impl Island {
    /// Builds the island window. `charging_label` is the text of the charging
    /// state (`Glow Edge`, `Aurora`, ...); `media_enabled` mirrors the
    /// "show what is playing" setting.
    pub fn create(gfx: &Gfx, charging_label: &str, media_enabled: bool) -> Option<Self> {
        match Self::build(gfx, charging_label, media_enabled) {
            Ok(island) => Some(island),
            Err(error) => {
                whirlpool_shell::log::line(&format!("island: {error:#}"));
                None
            }
        }
    }

    /// Recreates the island if what it was built with changed (settings reload).
    pub fn matches(&self, charging_label: &str, media_enabled: bool) -> bool {
        self.charging_label == charging_label && self.media_enabled == media_enabled
    }

    fn build(gfx: &Gfx, charging_label: &str, media_enabled: bool) -> Result<Self> {
        let monitor = whirlpool_shell::system::primary_monitor().context("no monitor")?;
        let scale = monitor.scale.max(1.0);
        let (width, height) = ((EXPANDED.0 + 2.0 * WINDOW_PAD) * scale, (PILL_TOP + EXPANDED.1 + 14.0) * scale);
        let (width, height) = (width.round() as i32, height.round() as i32);
        let left = (monitor.work_left + monitor.work_right) / 2 - width / 2;
        let top = monitor.screen.top;
        let rect = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let hwnd = create_window(rect)?;
        let build_target = || -> Result<(DesktopWindowTarget, ContainerVisual, ContainerVisual, ShapeVisual, CompositionRoundedRectangleGeometry, SpriteVisual)> {
            // SAFETY: `hwnd` is the live window created above.
            let target = unsafe {
                gfx.compositor
                    .cast::<ICompositorDesktopInterop>()?
                    .CreateDesktopWindowTarget(hwnd, true)?
            };
            let c = &gfx.compositor;
            let root = c.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))?;
            let group = c.CreateContainerVisual()?;
            let (pill_w, pill_h) = (COMPACT.0 * scale, COMPACT.1 * scale);
            group.SetOffset(Vector3::new(
                (width as f32 - pill_w) / 2.0,
                PILL_TOP * scale,
                0.0,
            ))?;
            group.SetSize(Vector2::new(pill_w, pill_h))?;
            // The drop shadow host: a plain sprite carrying the shadow, the
            // glass sits on top of it and stretches with the spring.
            let shadow_mask = gfx.rounded_mask(pill_h / 2.0)?;
            let shadow = c.CreateDropShadow()?;
            shadow.SetMask(&shadow_mask.cast()?)?;
            shadow.SetBlurRadius(14.0 * scale)?;
            shadow.SetOffset(Vector3::new(0.0, 4.0 * scale, 0.0))?;
            shadow.SetColor(rgba(0, 0, 0, 110))?;
            let shadow_host = c.CreateSpriteVisual()?;
            shadow_host.SetSize(Vector2::new(pill_w, pill_h))?;
            shadow_host.SetShadow(&shadow)?;
            group.Children()?.InsertAtTop(&shadow_host)?;
            // The glass body: fill and 1 px rim in one rounded box.
            let (body, body_geometry) = retained_rounded_box(
                c,
                &group.Children()?,
                0.0,
                0.0,
                pill_w,
                pill_h,
                pill_h / 2.0,
                rgba(28, 22, 30, 214),
                Some(rgba(255, 255, 255, 36)),
            )?;
            let contents = c.CreateContainerVisual()?;
            group.Children()?.InsertAtTop(&contents)?;
            root.Children()?.InsertAtTop(&group)?;
            target.SetRoot(&root)?;
            Ok((target, group, contents, body, body_geometry, shadow_host))
        };
        let (target, group, contents, body, body_geometry, shadow) = match build_target() {
            Ok(built) => built,
            Err(error) => {
                // SAFETY: Our own window, created above.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(error);
            }
        };
        // The clip on `contents` follows the pill, so state contents never
        // paint outside the animated bounds.
        let clip_geometry = gfx.compositor.CreateRoundedRectangleGeometry()?;
        clip_geometry.SetSize(Vector2::new(COMPACT.0 * scale, COMPACT.1 * scale))?;
        clip_geometry
            .SetCornerRadius(Vector2::new(COMPACT.1 * scale / 2.0, COMPACT.1 * scale / 2.0))?;
        let clip_brush = gfx.compositor.CreateGeometricClipWithGeometry(&clip_geometry)?;
        contents.SetClip(&clip_brush)?;
        // SAFETY: Our own window; shown without taking the focus. The island
        // is topmost so it stays visible over full-screen browsers/videos.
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
        let media = media_enabled.then(|| media::Watch::start(hwnd, ISLAND_MEDIA)).flatten();
        let mut island = Self {
            hwnd,
            target,
            group,
            contents,
            clip_geometry,
            body,
            body_geometry,
            shadow,
            scale,
            window_width: width,
            window_height: height,
            state: State::Idle,
            shown_at: Instant::now(),
            until: None,
            width: Spring::new(COMPACT.0 * scale),
            height: Spring::new(COMPACT.1 * scale),
            target_width: (COMPACT.0 * scale, COMPACT.1 * scale),
            media,
            media_enabled,
            last_media: None,
            _network: NetworkWatch::new(hwnd.0 as isize, ISLAND_NETWORK),
            bluetooth: BtWatcher::start(),
            bluetooth_names: Vec::new(),
            bluetooth_ready: Instant::now() + Duration::from_secs(2),
            bt_seeded: false,
            ssid_seeded: false,
            last_ssid: None,
            charging_label: charging_label.to_owned(),
            frame: None,
            meter: None,
            peaks: vec![0.0; 12],
            last_tick: Instant::now(),
            last_clock: String::new(),
            last_percent: None,
            track_title: String::new(),
            track_artist: String::new(),
        };
        // The first scans happen lazily in `tick`, a moment after startup:
        // the dock must not block signing in behind a subprocess.
        let pill_width = COMPACT.0 * scale;
        set_interaction(Interaction {
            origin: (left, top),
            pill: rect_of(
                (width as f32 - pill_width) / 2.0,
                PILL_TOP * scale,
                pill_width,
                COMPACT.1 * scale,
            ),
            inside: false,
            entered: None,
            left: None,
            expanded: false,
            buttons: Vec::new(),
            clicks: Vec::new(),
            net_dirty: false,
        });
        island.rebuild(gfx)?;
        Ok(island)
    }

fn rect_of(x: f32, y: f32, width: f32, height: f32) -> RECT {
    RECT {
        left: x.round() as i32,
        top: y.round() as i32,
        right: (x + width).round() as i32,
        bottom: (y + height).round() as i32,
    }
}

fn create_window(rect: RECT) -> Result<HWND> {
    static CLASS: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    let class = w!("WhirlpoolDynamicIsland");
    // SAFETY: The class is registered once; the window is destroyed by
    // `Island::drop`, or by the caller if building the scene fails.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        CLASS.get_or_init(|| {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(island_proc),
                hInstance: instance.into(),
                lpszClassName: class,
                ..Default::default()
            });
        });
        Ok(CreateWindowExW(
            WS_EX_LAYERED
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

unsafe extern "system" fn island_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let (sx, sy) = point_of(l);
            let inside = ISLAND.with(|slot| {
                let borrow = slot.borrow();
                borrow.as_ref().is_some_and(|interaction| interaction.hit_screen(sx, sy))
            });
            return LRESULT(if inside { HTCLIENT } else { HTTRANSPARENT });
        }
        WM_MOUSEMOVE => {
            let (x, y) = point_of(l);
            ISLAND.with(|slot| {
                if let Some(interaction) = slot.borrow_mut().as_mut() {
                    let was = interaction.inside;
                    interaction.inside = interaction.hit_client(x as f32, y as f32);
                    if interaction.inside && !was {
                        interaction.entered = Some(Instant::now());
                        interaction.left = None;
                        // Ask Windows to tell us when the pointer leaves, so the
                        // collapse does not depend on movement.
                        let track = windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<
                                windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT,
                            >() as u32,
                            dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        // SAFETY: `track` describes this window and outlives the call.
                        unsafe {
                            let _ = windows::Win32::UI::Input::KeyboardAndMouse::TrackMouseEvent(
                                &track,
                            );
                        }
                    }
                }
            });
        }
        WM_MOUSELEAVE => {
            ISLAND.with(|slot| {
                if let Some(interaction) = slot.borrow_mut().as_mut() {
                    interaction.inside = false;
                    interaction.left = Some(Instant::now());
                    interaction.entered = None;
                }
            });
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point_of(l);
            ISLAND.with(|slot| {
                if let Some(interaction) = slot.borrow_mut().as_mut() {
                    let action = interaction
                        .button_at(x as f32, y as f32)
                        .or(interaction.expanded.then_some(Action::Collapse));
                    if let Some(action) = action {
                        interaction.clicks.push(action);
                    }
                }
            });
        }
        WM_DESTROY => {
            ISLAND.with(|slot| *slot.borrow_mut() = None);
        }
        ISLAND_NETWORK => {
            ISLAND.with(|slot| {
                if let Some(interaction) = slot.borrow_mut().as_mut() {
                    interaction.net_dirty = true;
                }
            });
        }
        _ => {}
    }
    // SAFETY: Default handling for our own window.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

impl Drop for Island {
    fn drop(&mut self) {
        clear_interaction();
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/* ------------------------------------------------------------- Tick */

const OMEGA: f32 = 11.0;
use windows::UI::Composition::AnimationIterationBehavior;

impl Island {
    /// Shows the island or hides it (full-screen mode).
    pub fn set_visible(&mut self, visible: bool) {
        // SAFETY: Our own window.
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if visible {
            // SAFETY: Our own window; reasserts topmost without focus.
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }

    /// The charger changed state. The island only reacts to the plugging in;
    /// unplugging shows nothing.
    pub fn on_power_changed(&mut self, gfx: &Gfx, charging: bool) {
        if charging
            && self.state != State::Charging
            && let Some(battery) = whirlpool_shell::system::battery()
        {
            self.last_percent = Some(battery.percent);
            self.set_state(gfx, State::Charging);
        }
    }

    /// `whirlpool --island-test charging|wifi|bluetooth|expand`: shows a real
    /// preview of one of the states with the machine's actual values.
    pub fn show_test(&mut self, gfx: &Gfx, kind: &str) {
        match kind {
            "charging" => {
                self.last_percent = whirlpool_shell::system::battery().map(|b| b.percent);
                self.set_state(gfx, State::Charging);
            }
            "wifi" => {
                self.set_state(gfx, State::Wifi);
            }
            "bluetooth" => {
                self.set_state(gfx, State::Bluetooth);
            }
            "expand" | "expanded" => {
                self.set_state(gfx, State::Expanded);
            }
            _ => whirlpool_shell::log::line(&format!("island: unknown test state '{kind}'")),
        }
    }

    fn set_state(&mut self, gfx: &Gfx, state: State) {
        if self.state == state {
            return;
        }
        self.state = state;
        self.shown_at = Instant::now();
        let (tw, th) = size_of(state);
        self.target_width = (tw * self.scale, th * self.scale);
        self.until = match state {
            State::Charging => Some(self.shown_at + TRANSIENT),
            State::Wifi | State::Bluetooth => Some(self.shown_at + SHORT),
            _ => None,
        };
        if state == State::Expanded {
            // The expansion is user-driven: it is not a transient with a deadline.
            self.until = None;
            if self.meter.is_none() {
                self.meter = Meter::new();
            }
        } else {
            self.meter = None;
            self.peaks = vec![0.0; 12];
        }
        ISLAND.with(|slot| {
            if let Some(interaction) = slot.borrow_mut().as_mut() {
                interaction.expanded = state == State::Expanded;
                if state != State::Expanded {
                    interaction.buttons.clear();
                }
            }
        });
        if let Err(error) = self.rebuild(gfx) {
            whirlpool_shell::log::line(&format!("island: {error:#}"));
        }
    }

    /// Removes the current contents and builds the ones for the state.
    fn rebuild(&mut self, gfx: &Gfx) -> Result<()> {
        let s = self.scale;
        let children = self.contents.Children()?;
        children.RemoveAll()?;
        self.frame = None;
        match self.state {
            State::Idle => self.build_idle(gfx, &children),
            State::Charging => self.build_charging(gfx, &children),
            State::Wifi => self.build_wifi(gfx, &children),
            State::Bluetooth => self.build_bluetooth(gfx, &children),
            State::Expanded => self.build_expanded(gfx, &children),
        }
    }

    fn text(
        &self,
        gfx: &Gfx,
        layers: &VisualCollection,
        value: &str,
        x: f32,
        y: f32,
        size: f32,
        bold: bool,
        opacity: f32,
        max_width: Option<f32>,
    ) -> Result<()> {
        let label = match max_width {
            Some(max) => gfx.text_brush_fitted(value, self.scale, size, bold, Ink::Light, max)?,
            None => gfx.text_brush_sized(value, self.scale, size, bold, Ink::Light)?,
        };
        let sprite = add_visual(
            &gfx.compositor,
            layers,
            &label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
            x,
            y,
            label.width,
            label.height,
        )?;
        sprite.SetOpacity(opacity)?;
        Ok(())
    }

    fn sprite_of(
        gfx: &Gfx,
        layers: &VisualCollection,
        image: &whirlpool_shell::icons::IconImage,
        x: f32,
        y: f32,
    ) -> Result<SpriteVisual> {
        let sprite = crate::charge::sprite(gfx, image)?;
        sprite.SetOffset(Vector3::new(x, y, 0.0))?;
        layers.InsertAtTop(&sprite)?;
        Ok(sprite)
    }

    fn build_idle(&mut self, gfx: &Gfx, layers: &VisualCollection) -> Result<()> {
        let s = self.scale;
        let (w, h) = (COMPACT.0 * s, COMPACT.1 * s);
        let accent = accent();
        // Left: the Bluetooth-audio glyph; lit in the accent when a Bluetooth
        // device is connected, ink otherwise.
        let bt_audio = !self.bluetooth_names.is_empty();
        let colour = if bt_audio { accent } else { [0.90, 0.91, 0.95] };
        let px = (17.0 * s).round() as u32;
        self.sprite_of(gfx, layers, &speaker_image(px, colour), 11.0 * s, (h - px as f32) / 2.0)?;
        // The battery dot: accent green plugged in, ink otherwise, red when low.
        if let Some(battery) = whirlpool_shell::system::battery() {
            let colour = if battery.charging {
                [0.49, 0.86, 0.66]
            } else if battery.percent <= 12 {
                [1.0, 0.55, 0.50]
            } else {
                [0.90, 0.91, 0.95]
            };
            let d = (8.0 * s).round().max(2.0) as u32;
            self.sprite_of(gfx, layers, &dot_image(d, colour), 34.0 * s, (h - d as f32) / 2.0)?;
        }
        let playing = self
            .media
            .as_ref()
            .and_then(media::Watch::snapshot)
            .is_some_and(|track| track.playing);
        if playing {
            // A live waveform: four bars breathing on compositor animations.
            let c = &gfx.compositor;
            let linear: windows::UI::Composition::CompositionEasingFunction =
                c.CreateLinearEasingFunction()?.cast()?;
            let bar_w = 3.0 * s;
            let gap = 2.4 * s;
            let bar_h = 12.0 * s;
            let baseline = h / 2.0 + bar_h / 2.0;
            let origin = w - 11.0 * s - 4.0 * bar_w - 3.0 * gap;
            for index in 0..4u32 {
                let x = origin + index as f32 * (bar_w + gap);
                let (visual, _geometry) = retained_rounded_box(
                    c,
                    layers,
                    x,
                    baseline - bar_h,
                    bar_w,
                    bar_h,
                    bar_w / 2.0,
                    rgba(
                        (accent[0] * 255.0) as u8,
                        (accent[1] * 255.0) as u8,
                        (accent[2] * 255.0) as u8,
                        255,
                    ),
                    None,
                )?;
                visual.SetCenterPoint(Vector3::new(bar_w / 2.0, bar_h, 0.0))?;
                let animation = c.CreateVector3KeyFrameAnimation()?;
                let duration = [0.92, 1.24, 0.78, 1.12][index as usize];
                let delay = index as f32 * 0.11;
                animation.SetDuration(crate::charge::span(duration))?;
                animation.SetDelayTime(crate::charge::span(delay))?;
                animation.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
                for (time, value) in [(0.0, 0.35f32), (0.45, 1.0), (0.8, 0.5), (1.0, 0.35)] {
                    animation.InsertKeyFrameWithEasingFunction(
                        time,
                        Vector3::new(1.0, value, 1.0),
                        &linear,
                    )?;
                }
                visual.StartAnimation(h!("Scale"), &animation)?;
            }
        } else {
            let clock = whirlpool_shell::system::clock_hhmm(Some(true));
            self.last_clock = clock.clone();
            let label = gfx.text_brush_sized(&clock, s, 12.5, true, Ink::Light)?;
            add_visual(
                &gfx.compositor,
                layers,
                &label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
                w - 11.0 * s - label.width,
                (h - label.height) / 2.0,
                label.width,
                label.height,
            )?;
        }
        Ok(())
    }

    fn build_charging(&mut self, gfx: &Gfx, layers: &VisualCollection) -> Result<()> {
        let s = self.scale;
        let (w, h) = (CHARGING.0 * s, CHARGING.1 * s);
        let c = &gfx.compositor;
        let linear: windows::UI::Composition::CompositionEasingFunction =
            c.CreateLinearEasingFunction()?.cast()?;
        // The rotating comet ring, synced to the wallpaper accent.
        let ring_size = (30.0 * s).round().max(2.0) as u32;
        let ring = self.sprite_of(
            gfx,
            layers,
            &glow_ring_image(ring_size),
            9.0 * s,
            (h - ring_size as f32) / 2.0,
        )?;
        ring.SetCenterPoint(Vector3::new(ring_size as f32 / 2.0, ring_size as f32 / 2.0, 0.0))?;
        let spin = c.CreateScalarKeyFrameAnimation()?;
        spin.SetDuration(crate::charge::span(3.4))?;
        spin.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        spin.InsertKeyFrameWithEasingFunction(0.0, 0.0, &linear)?;
        spin.InsertKeyFrameWithEasingFunction(1.0, TAU, &linear)?;
        ring.StartAnimation(h!("RotationAngle"), &spin)?;
        // The bolt inside the ring, breathing.
        let bolt_w = (12.0 * s).round().max(2.0) as u32;
        let bolt_h = (17.0 * s).round().max(2.0) as u32;
        let bolt = self.sprite_of(
            gfx,
            layers,
            &bolt_image(bolt_w, bolt_h),
            9.0 * s + (ring_size as f32 - bolt_w as f32) / 2.0,
            (h - bolt_h as f32) / 2.0,
        )?;
        bolt.SetCenterPoint(Vector3::new(bolt_w as f32 / 2.0, bolt_h as f32 / 2.0, 0.0))?;
        for (property, values) in [
            (h!("Scale"), vec![(0.0, 0.88f32), (0.5, 1.14), (1.0, 0.88)]),
            (h!("Opacity"), vec![(0.0, 1.0f32), (0.5, 0.62), (1.0, 1.0)]),
        ] {
            let animation = c.CreateScalarKeyFrameAnimation()?;
            animation.SetDuration(crate::charge::span(1.7))?;
            animation.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            for (time, value) in values {
                animation.InsertKeyFrameWithEasingFunction(time, value, &linear)?;
            }
            bolt.StartAnimation(
                property,
                &animation,
            )?;
        }
        // "Charging · Glow Edge" (or the active style) and the tabular level.
        let label = format!("Charging · {}", self.charging_label);
        self.text(gfx, layers, &label, 48.0 * s, (h - 15.0 * s) / 2.0, 12.5, true, 0.96, None)?;
        let percent = self
            .last_percent
            .or_else(|| whirlpool_shell::system::battery().map(|b| b.percent))
            .unwrap_or(100);
        let value = format!("{percent}%");
        let text = gfx.text_brush_sized(&value, s, 13.0, true, Ink::Light)?;
        add_visual(
            &gfx.compositor,
            layers,
            &text.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
            w - 12.0 * s - text.width,
            (h - text.height) / 2.0,
            text.width,
            text.height,
        )?;
        Ok(())
    }

    fn build_wifi(&mut self, gfx: &Gfx, layers: &VisualCollection) -> Result<()> {
        let s = self.scale;
        let (_w, h) = (WIFI.0 * s, WIFI.1 * s);
        let wave = (24.0 * s).round().max(2.0) as u32;
        self.sprite_of(gfx, layers, &wave_image(wave), 11.0 * s, (h - wave as f32) / 2.0)?;
        self.text(gfx, layers, "Connected", 45.0 * s, 7.5 * s, 10.0, true, 0.62, None)?;
        let ssid = self.last_ssid.clone().unwrap_or_else(|| "Not connected".to_owned());
        self.text(gfx, layers, &ssid, 45.0 * s, 21.5 * s, 13.0, true, 1.0, Some(200.0 * s))?;
        Ok(())
    }

    fn build_bluetooth(&mut self, gfx: &Gfx, layers: &VisualCollection) -> Result<()> {
        let s = self.scale;
        let (w, h) = (BLUETOOTH.0 * s, BLUETOOTH.1 * s);
        let linear: windows::UI::Composition::CompositionEasingFunction =
            gfx.compositor.CreateLinearEasingFunction()?.cast()?;
        let accent = accent();
        let rune = (20.0 * s).round().max(2.0) as u32;
        let sprite = self.sprite_of(gfx, layers, &bluetooth_image(rune, accent), 11.0 * s, (h - rune as f32) / 2.0)?;
        // The rune breathes while the transient is up.
        let pulse = gfx.compositor.CreateScalarKeyFrameAnimation()?;
        pulse.SetDuration(crate::charge::span(1.5))?;
        pulse.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        pulse.InsertKeyFrameWithEasingFunction(0.0, 1.0, &linear)?;
        pulse.InsertKeyFrameWithEasingFunction(0.5, 0.45, &linear)?;
        pulse.InsertKeyFrameWithEasingFunction(1.0, 1.0, &linear)?;
        sprite.StartAnimation(h!("Opacity"), &pulse)?;
        let name = self
            .bluetooth_names
            .first()
            .cloned()
            .unwrap_or_else(|| "No device connected".to_owned());
        self.text(gfx, layers, &name, 42.0 * s, (h - 16.0 * s) / 2.0, 12.5, true, 0.97, Some(176.0 * s))?;
        // The circular battery ring, when Windows reports a level for it.
        if let Some(name) = self.bluetooth_names.first().cloned()
            && let Some(battery) = bluetooth_battery(&name)
        {
            let ring = (25.0 * s).round().max(2.0) as u32;
            self.sprite_of(
                gfx,
                layers,
                &ring_image(ring, Some(battery as f32 / 100.0), accent),
                w - 10.0 * s - ring as f32,
                (h - ring as f32) / 2.0,
            )?;
            let value = format!("{battery}%");
            let label = gfx.text_brush_sized(&value, s, 10.5, true, Ink::Light)?;
            add_visual(
                &gfx.compositor,
                layers,
                &label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
                w - 16.0 * s - ring as f32 - label.width,
                (h - label.height) / 2.0,
                label.width,
                label.height,
            )?;
        }
        Ok(())
    }

    fn build_expanded(&mut self, gfx: &Gfx, layers: &VisualCollection) -> Result<()> {
        let s = self.scale;
        let (_w, h) = (EXPANDED.0 * s, EXPANDED.1 * s);
        let accent = accent();
        let accent_u8 = [
            (accent[0] * 255.0) as u8,
            (accent[1] * 255.0) as u8,
            (accent[2] * 255.0) as u8,
        ];
        let track = self.media.as_ref().and_then(media::Watch::snapshot);
        // The cover, clipped to a rounded square; a drawn note otherwise.
        let cover = (14.0 * s, 20.0 * s, 88.0 * s);
        match track.as_ref().and_then(|t| t.artwork.clone()) {
            Some(image) => {
                let surface = gfx.image_surface(&image)?;
                let brush = gfx
                    .compositor
                    .CreateSurfaceBrushWithSurface(&surface)?;
                let crop = gfx.compositor.CreateRoundedRectangleGeometry()?;
                crop.SetSize(Vector2::new(cover.2, cover.2))?;
                crop.SetCornerRadius(Vector2::new(13.0 * s, 13.0 * s))?;
                let clip = gfx.compositor.CreateGeometricClipWithGeometry(&crop)?;
                let sprite = gfx.compositor.CreateSpriteVisual()?;
                sprite.SetSize(Vector2::new(cover.2, cover.2))?;
                sprite.SetOffset(Vector3::new(cover.0, cover.1, 0.0))?;
                sprite.SetBrush(&brush.cast::<windows::UI::Composition::CompositionBrush>()?)?;
                sprite.SetClip(&clip)?;
                layers.InsertAtTop(&sprite)?;
            }
            None => {
                retained_rounded_box(
                    &gfx.compositor,
                    layers,
                    cover.0,
                    cover.1,
                    cover.2,
                    cover.2,
                    13.0 * s,
                    rgba(255, 255, 255, 16),
                    None,
                )?;
                let note = (20.0 * s).round().max(2.0) as u32;
                self.sprite_of(
                    gfx,
                    layers,
                    &note_image(note, [0.75, 0.75, 0.80]),
                    cover.0 + (cover.2 - note as f32) / 2.0,
                    cover.1 + (cover.2 - note as f32) / 2.0,
                )?;
            }
        }
        // Title / artist.
        let (title, artist) = match &track {
            Some(track) => (track.title.clone(), track.artist.clone()),
            None => ("Nothing playing".to_owned(), "Open a player and press play".to_owned()),
        };
        self.track_title = title.clone();
        self.track_artist = artist.clone();
        self.text(gfx, layers, &title, 114.0 * s, 17.0 * s, 15.0, true, 1.0, Some(200.0 * s))?;
        self.text(gfx, layers, &artist, 114.0 * s, 40.0 * s, 12.0, false, 0.72, Some(200.0 * s))?;
        // Progress hairline and the time next to it.
        let (position, duration) = match &track {
            Some(track) => (track.position_ms(), u64::from(track.duration_secs) * 1000),
            None => (0, 0),
        };
        let fraction = if duration > 0 {
            (position as f32 / duration as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let track_x = 114.0 * s;
        let track_y = 66.0 * s;
        let track_w = 178.0 * s;
        retained_rounded_box(
            &gfx.compositor,
            layers,
            track_x,
            track_y,
            track_w,
            3.0 * s,
            1.5 * s,
            rgba(255, 255, 255, 26),
            None,
        )?;
        let fill_w = (track_w * fraction).max(3.0 * s);
        let (fill, fill_geometry) = retained_rounded_box(
            &gfx.compositor,
            layers,
            track_x,
            track_y,
            fill_w,
            3.0 * s,
            1.5 * s,
            rgba(accent_u8[0], accent_u8[1], accent_u8[2], 255),
            None,
        )?;
        let _ = fill;
        let times = format!("{} / {}", clock_of(position), clock_of(duration));
        let times_label = gfx.text_brush_sized(&times, s, 10.5, false, Ink::Light)?;
        let times_sprite = add_visual(
            &gfx.compositor,
            layers,
            &times_label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
            track_x,
            track_y + 8.0 * s,
            times_label.width,
            times_label.height,
        )?;
        times_sprite.SetOpacity(0.55)?;
        // Transport controls, centred under the text column.
        let buttons_y = 104.0 * s;
        let mut buttons = Vec::new();
        let mut register = |cx: f32, r: f32, action: Action| {
            buttons.push((cx, buttons_y, r + 5.0 * s, action));
        };
        let playing = track.as_ref().is_some_and(|t| t.playing);
        // Previous.
        retained_rounded_box(
            &gfx.compositor,
            layers,
            148.0 * s - 10.0 * s,
            buttons_y - 10.0 * s,
            20.0 * s,
            20.0 * s,
            10.0 * s,
            rgba(255, 255, 255, 20),
            None,
        )?;
        let glyph = (11.0 * s).round().max(2.0) as u32;
        self.sprite_of(gfx, layers, &skip_image(glyph, true), 148.0 * s - glyph as f32 / 2.0, buttons_y - glyph as f32 / 2.0)?;
        register(148.0 * s, 10.0 * s, Action::Media(Control::Previous));
        // Play/Pause.
        retained_rounded_box(
            &gfx.compositor,
            layers,
            194.0 * s - 13.5 * s,
            buttons_y - 13.5 * s,
            27.0 * s,
            27.0 * s,
            13.5 * s,
            rgba(255, 255, 255, 34),
            None,
        )?;
        let glyph = (13.0 * s).round().max(2.0) as u32;
        if playing {
            self.sprite_of(gfx, layers, &pause_image(glyph), 194.0 * s - glyph as f32 / 2.0, buttons_y - glyph as f32 / 2.0)?;
        } else {
            self.sprite_of(gfx, layers, &play_image(glyph), 194.0 * s - glyph as f32 / 2.0, buttons_y - glyph as f32 / 2.0)?;
        }
        register(194.0 * s, 13.5 * s, Action::Media(Control::PlayPause));
        // Next.
        retained_rounded_box(
            &gfx.compositor,
            layers,
            240.0 * s - 10.0 * s,
            buttons_y - 10.0 * s,
            20.0 * s,
            20.0 * s,
            10.0 * s,
            rgba(255, 255, 255, 20),
            None,
        )?;
        let glyph = (11.0 * s).round().max(2.0) as u32;
        self.sprite_of(gfx, layers, &skip_image(glyph, false), 240.0 * s - glyph as f32 / 2.0, buttons_y - glyph as f32 / 2.0)?;
        register(240.0 * s, 10.0 * s, Action::Media(Control::Next));
        // The live visualizer, fed by the default output device's peak meter.
        let bars = 12usize;
        let bar_w = 4.3 * s;
        let gap = 3.0 * s;
        let origin = 258.0 * s;
        let baseline = 126.0 * s;
        let mut bar_visuals = Vec::with_capacity(bars);
        for index in 0..bars {
            let x = origin + index as f32 * (bar_w + gap);
            let (visual, geometry) = retained_rounded_box(
                &gfx.compositor,
                layers,
                x,
                baseline - 2.0 * s,
                bar_w,
                2.0 * s,
                bar_w / 2.0,
                rgba(accent_u8[0], accent_u8[1], accent_u8[2], 235),
                None,
            )?;
            bar_visuals.push((visual, geometry));
        }
        // Status pills along the bottom: battery, Bluetooth, Wi-Fi.
        let mut x = 14.0 * s;
        let pill_y = 130.0 * s;
        let pill_h = 15.0 * s;
        let pill_radius = pill_h / 2.0;
        let mut pill = |gfx: &Gfx, layers: &VisualCollection, text: &str, x: &mut f32| -> Result<()> {
            let label = gfx.text_brush_sized(text, s, 9.5, true, Ink::Light)?;
            let width = label.width + 16.0 * s;
            retained_rounded_box(
                &gfx.compositor,
                layers,
                *x,
                pill_y,
                width,
                pill_h,
                pill_radius,
                rgba(255, 255, 255, 18),
                None,
            )?;
            let sprite = add_visual(
                &gfx.compositor,
                layers,
                &label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
                *x + 8.0 * s,
                pill_y + (pill_h - label.height) / 2.0,
                label.width,
                label.height,
            )?;
            sprite.SetOpacity(0.92)?;
            *x += width + 6.0 * s;
            Ok(())
        };
        if let Some(battery) = whirlpool_shell::system::battery() {
            let text = if battery.charging {
                format!("{}% · Charging", battery.percent)
            } else {
                format!("{}%", battery.percent)
            };
            pill(gfx, layers, &text, &mut x)?;
        }
        if let Some(name) = self.bluetooth_names.first() {
            pill(gfx, layers, &format!("BT · {}", truncate(name, 16)), &mut x)?;
        }
        if let Some(ssid) = &self.last_ssid {
            pill(gfx, layers, &format!("Wi-Fi · {}", truncate(ssid, 14)), &mut x)?;
        }
        // Register the buttons with the interaction layer.
        ISLAND.with(|slot| {
            if let Some(interaction) = slot.borrow_mut().as_mut() {
                interaction.buttons = buttons
                    .iter()
                    .map(|(cx, cy, r, action)| (*cx, *cy, *r, *action))
                    .collect();
            }
        });
        self.frame = Some(Frame {
            bars: bar_visuals,
            progress: Some((fill, fill_geometry, track_w)),
            times: Some(times_sprite),
            times_value: Some((position, duration)),
        });
        Ok(())
    }

/* ------------------------------------------------------- Glyph images */

fn dot_image(px: u32, colour: [f32; 3]) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let c = px as f32 / 2.0;
        let d = ((x - c).powi(2) + (y - c).powi(2)).sqrt();
        let mut out = [0.0f32; 4];
        if d < c - 0.4 {
            over(&mut out, colour, 1.0);
        } else if d < c + 0.6 {
            over(&mut out, colour, (c + 0.6 - d) / 1.0);
        }
        out
    })
}

fn play_image(px: u32) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        if in_convex(x, y, &[(0.28 * px as f32, 0.16 * px as f32), (0.28 * px as f32, 0.84 * px as f32), (0.86 * px as f32, 0.5 * px as f32)]) {
            over(&mut out, [1.0, 1.0, 1.0], 0.96);
        }
        out
    })
}

fn pause_image(px: u32) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        let bars = [(0.26, 0.40), (0.56, 0.70)];
        if bars
            .into_iter()
            .any(|(left, right)| x >= left * px as f32 && x <= right * px as f32 && y >= 0.18 * px as f32 && y <= 0.82 * px as f32)
        {
            over(&mut out, [1.0, 1.0, 1.0], 0.96);
        }
        out
    })
}

/// `back` draws the previous glyph (bar then triangle), `!back` the next one.
fn skip_image(px: u32, back: bool) -> whirlpool_shell::icons::IconImage {
    let flip = |x: f32| if back { x } else { px as f32 - x };
    supersampled(px, px, |x, y| {
        let ux = flip(x);
        let mut out = [0.0f32; 4];
        if ux >= 0.18 * px as f32 && ux <= 0.30 * px as f32 && y >= 0.20 * px as f32 && y <= 0.80 * px as f32 {
            over(&mut out, [1.0, 1.0, 1.0], 0.96);
        }
        if in_convex(
            ux,
            y,
            &[
                (0.36 * px as f32, 0.20 * px as f32),
                (0.36 * px as f32, 0.80 * px as f32),
                (0.80 * px as f32, 0.50 * px as f32),
            ],
        ) {
            over(&mut out, [1.0, 1.0, 1.0], 0.96);
        }
        out
    })
}

fn note_image(px: u32, colour: [f32; 3]) -> whirlpool_shell::icons::IconImage {
    supersampled(px, px, |x, y| {
        let mut out = [0.0f32; 4];
        // The note head: an ellipse.
        let head = ((x - 0.34 * px as f32) / (0.15 * px as f32)).powi(2)
            + ((y - 0.78 * px as f32) / (0.10 * px as f32)).powi(2);
        if head <= 1.0 {
            over(&mut out, colour, 0.95);
        }
        // The stem.
        if x >= 0.46 * px as f32 && x <= 0.53 * px as f32 && y >= 0.20 * px as f32 && y <= 0.78 * px as f32 {
            over(&mut out, colour, 0.95);
        }
        // The flag.
        if x >= 0.46 * px as f32
            && x <= 0.74 * px as f32
            && y >= 0.20 * px as f32
            && y <= 0.34 * px as f32
            && (y - 0.20 * px as f32) <= (x - 0.46 * px as f32) * 0.55
        {
            over(&mut out, colour, 0.95);
        }
        out
    })
}

fn clock_of(ms: u64) -> String {
    let total = ms / 1000;
    format!("{}:{:02}", total / 60, total % 60)
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    text.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
}

/* ------------------------------------------------------------- Tick */

impl Island {
    /// Advances the state machine. Returns the cadence the caller should use
    /// for the next tick; stop there only when it says so.
    pub fn tick(&mut self, gfx: &Gfx) -> Result<Duration> {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        // A transient whose moment passed goes back to the compact pill.
        if let Some(until) = self.until
            && now >= until
        {
            self.until = None;
            self.set_state(gfx, State::Idle);
        }

        if !self.ssid_seeded {
            self.last_ssid = connected_ssid();
            self.ssid_seeded = true;
        }

        // The network watcher flagged a change; scan once, show the SSID for
        // a moment if it is new.
        let net_dirty = ISLAND.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .map(|interaction| std::mem::take(&mut interaction.net_dirty))
                .unwrap_or(false)
        });
        if net_dirty {
            let scanned = connected_ssid();
            if scanned != self.last_ssid
                && let Some(ssid) = &scanned
            {
                self.last_ssid = Some(ssid.clone());
                self.set_state(gfx, State::Wifi);
            } else {
                self.last_ssid = scanned;
            }
        }

        // Bluetooth connect/disconnect events; resolve names with one scan.
        if !self.bt_seeded && now >= self.bluetooth_ready {
            self.bluetooth_names = connected_bluetooth_names();
            self.bt_seeded = true;
        }
        if let Some(watcher) = &self.bluetooth {
            let events = watcher.drain();
            if events > 0 && self.bt_seeded {
                let names = connected_bluetooth_names();
                if let Some(name) = names.iter().find(|n| !self.bluetooth_names.contains(n)).cloned() {
                    self.bluetooth_names = names;
                    self.set_state(gfx, State::Bluetooth);
                } else {
                    self.bluetooth_names = names;
                }
            }
        }

        // Media changed; rebuild the pill if it relies on it.
        if let Some(media) = &self.media {
            let playing = media
                .snapshot()
                .map(|track| (track.generation(), track.playing));
            if playing != self.last_media {
                self.last_media = playing;
                if self.state == State::Idle || self.state == State::Expanded {
                    self.rebuild(gfx)?;
                }
            }
        }

        // Hover expands / leaving collapses.
        let (inside, entered, left, expanded) = ISLAND.with(|slot| {
            let borrow = slot.borrow();
            let Some(interaction) = borrow.as_ref() else {
                return (false, None, None, false);
            };
            (
                interaction.inside,
                interaction.entered,
                interaction.left,
                interaction.expanded,
            )
        });
        if inside && !expanded && entered.is_some_and(|t| now.duration_since(t) >= HOVER_EXPAND) {
            self.set_state(gfx, State::Expanded);
        } else if !inside
            && expanded
            && left.is_some_and(|t| now.duration_since(t) >= HOVER_COLLAPSE)
        {
            self.set_state(gfx, State::Idle);
        }

        // Clicks queued by the window procedure.
        let clicks = ISLAND.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .map(|interaction| std::mem::take(&mut interaction.clicks))
                .unwrap_or_default()
        });
        for action in clicks {
            match action {
                Action::Media(control) => {
                    if let Some(media) = &self.media
                        && let Some(track) = media.snapshot()
                    {
                        media.send(&track, control);
                    }
                }
                Action::Collapse => self.set_state(gfx, State::Idle),
            }
        }

        // The charging percent moves while the transient is up.
        if self.state == State::Charging
            && let Some(battery) = whirlpool_shell::system::battery()
            && self.last_percent != Some(battery.percent)
        {
            self.last_percent = Some(battery.percent);
            self.rebuild(gfx)?;
        }

        // The clock ticks at most once a minute; only the compact pill shows it.
        if self.state == State::Idle {
            let clock = whirlpool_shell::system::clock_hhmm(Some(true));
            if clock != self.last_clock {
                self.last_clock = clock;
                let playing = self
                    .media
                    .as_ref()
                    .and_then(media::Watch::snapshot)
                    .is_some_and(|track| track.playing);
                if !playing {
                    self.rebuild(gfx)?;
                }
            }
        }

        // The springs, then the frame.
        let (target_width, target_height) = self.target_width;
        self.width.update(target_width, dt, OMEGA);
        self.height.update(target_height, dt, OMEGA);
        let settled = self.width.settled(target_width) && self.height.settled(target_height);
        self.apply_spring()?;

        if self.state == State::Expanded {
            self.update_expansion(gfx)?;
        }

        if !settled || self.state == State::Expanded {
            Ok(Duration::from_millis(16))
        } else if self.until.is_some() {
            Ok(Duration::from_millis(33))
        } else {
            Ok(Duration::from_millis(200))
        }
    }

    fn apply_spring(&mut self) -> Result<()> {
        let (w, h) = (self.width.x.max(1.0), self.height.x.max(1.0));
        let x = (self.window_width as f32 - w) / 2.0;
        let s = self.scale;
        self.group.SetOffset(Vector3::new(x, PILL_TOP * s, 0.0))?;
        self.group.SetSize(Vector2::new(w, h))?;
        self.body.SetSize(Vector2::new(w, h))?;
        self.body_geometry.SetSize(Vector2::new((w - 1.0).max(0.0), (h - 1.0).max(0.0)))?;
        self.body_geometry
            .SetCornerRadius(Vector2::new(((h - 1.0) / 2.0).max(0.0), ((h - 1.0) / 2.0).max(0.0)))?;
        self.shadow.SetSize(Vector2::new(w, h))?;
        if let Some(clip) = &self.clip_geometry {
            clip.SetSize(Vector2::new(w, h))?;
            clip.SetCornerRadius(Vector2::new(h / 2.0, h / 2.0))?;
        }
        let pill = rect_of(x, PILL_TOP * s, w, h);
        ISLAND.with(|slot| {
            if let Some(interaction) = slot.borrow_mut().as_mut() {
                interaction.pill = pill;
            }
        });
        Ok(())
    }

    /// Per-frame work for the expanded panel: the spectrum, the progress line
    /// and the elapsed/total label.
    fn update_expansion(&mut self, gfx: &Gfx) -> Result<()> {
        let s = self.scale;
        // The meter feeds the bars; a little smoothing keeps them from snapping.
        if self.meter.is_none() {
            self.meter = Meter::new();
        }
        if let Some(meter) = &self.meter {
            let peak = meter.peak();
            // A short rolling history of the real output peak: the bars scroll.
            self.peaks.pop();
            self.peaks.insert(0, peak);
        }
        let peaks = self.peaks.clone();
        if let Some(frame) = &mut self.frame {
            const MAX_BAR: f32 = 30.0;
            let baseline = 126.0 * s;
            for (index, (visual, geometry)) in frame.bars.iter().enumerate() {
                let bar_w = 4.3 * s;
                let height = (2.0 + peaks.get(index).copied().unwrap_or(0.0) * MAX_BAR) * s;
                geometry.SetSize(Vector2::new(bar_w, height))?;
                visual.SetSize(Vector2::new(bar_w, height))?;
                visual.SetOffset(Vector3::new(visual.Offset()?.X, baseline - height, 0.0))?;
            }
            if let Some(track) = self.media.as_ref().and_then(media::Watch::snapshot) {
                let duration = u64::from(track.duration_secs) * 1000;
                let position = track.position_ms();
                if let Some((_shape, _geometry, track_width)) = &mut frame.progress {
                    let fill_w = if duration > 0 {
                        (track_width * (position as f32 / duration as f32)).max(3.0 * s)
                    } else {
                        3.0 * s
                    };
                    _geometry.SetSize(Vector2::new(fill_w, 3.0 * s))?;
                    _geometry.SetCornerRadius(Vector2::new(1.5 * s, 1.5 * s))?;
                    let _ = _shape;
                }
                let times = (position, duration);
                if frame.times_value != Some(times) {
                    frame.times_value = Some(times);
                    if let Some(sprite) = &frame.times {
                        let text = format!("{} / {}", clock_of(position), clock_of(duration));
                        let label = gfx.text_brush_sized(&text, s, 10.5, false, Ink::Light)?;
                        sprite.SetBrush(
                            &label.brush.cast::<windows::UI::Composition::CompositionBrush>()?,
                        )?;
                        sprite.SetSize(Vector2::new(label.width, label.height))?;
                    }
                }
            }
        }
        Ok(())
    }
}
