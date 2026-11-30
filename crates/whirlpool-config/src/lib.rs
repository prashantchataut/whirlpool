//! Persistent Whirlpool configuration stored in `%APPDATA%\Whirlpool\config.json`.

use std::{
    env,
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CURRENT_VERSION: u32 = 1;

/// Error reading or saving the configuration.
mod extras;
pub use extras::{
    AppLevel, AudioPreset, MAX_FAVORITES, Plan, ProfileError, WIDGETS, WidgetProfile, Workspace,
    WorkspaceWindow,
};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("no se pudo acceder a `{path}`")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("`{path}` no es una configuración válida")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("no se pudo serializar la configuración")]
    Serialize(#[from] serde_json::Error),
}

/// Colours read once from the wallpaper and kept in the configuration (a few bytes), so nothing has
/// to decode a picture again to tint the panels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperTint {
    /// Dominant saturated colour, if the picture has one.
    pub vivid: Option<[u8; 3]>,
    /// Mean colour of the picture.
    pub average: [u8; 3],
    /// Unix seconds when the colours were read.
    pub read_at: u64,
}

/// User settings. Missing fields use their default values, so adding fields
/// does not break existing configuration files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub version: u32,
    /// Pinned items in dock order: apps, and the ids of `groups`.
    pub pinned: Vec<String>,
    /// Pinned apps gathered in one dock icon each.
    pub groups: Vec<DockGroup>,
    pub recent: Vec<String>,
    /// The apps pinned to the Windows taskbar when the dock last looked, to
    /// bring pins and unpins made there (even while Whirlpool was closed) to the
    /// dock. `None` until it first looks.
    pub taskbar_pins: Option<Vec<String>>,
    #[serde(alias = "auto_hide")]
    pub auto_hide: bool,
    /// Icon side at rest, in logical pixels.
    pub icon_size: u32,
    pub magnification: bool,
    /// Side of the icon under the cursor, in logical pixels.
    pub magnified_size: u32,
    /// The screen edge the dock sits on. Bottom by default, as on macOS;
    /// never the top, which belongs to the menu bar.
    pub dock_position: DockPosition,
    /// Genie effect when minimizing. On by default; while enabled, the dock
    /// turns off the system's own window transitions (see plan, "Efecto genio").
    pub genie: bool,
    /// How long the genie takes (issue #27). `Normal` is the original speed.
    pub genie_speed: GenieSpeed,
    /// Minimized windows get a live thumbnail in the right section of the
    /// dock. Off by default: they go into their app's icon instead.
    pub show_minimized: bool,
    /// macOS-style bar across the top with the clock and status items.
    pub menu_bar: bool,
    /// Keep the menu bar off screen until the pointer touches the top edge.
    pub menu_bar_auto_hide: bool,
    /// Show supported AI providers' plan usage in the menu bar.
    pub ai_usage: bool,
    /// Show what is playing (title, controls) in the menu bar. With this and
    /// `ai_usage` off there is no island at all (issue #28).
    pub menu_bar_music: bool,
    /// Visual style and placement of the music and AI usage island in the menu bar.
    pub menu_bar_island_style: IslandStyle,
    /// Size of the island and its opened panel.
    pub menu_bar_island_preset: IslandPreset,
    /// Launchpad: the full-screen app grid opened from the dock or the hotkey.
    pub launchpad: bool,
    /// Global hotkey that opens the Launchpad, `Ctrl+Alt+Space` by default; empty means none.
    pub launchpad_hotkey: String,
    /// Command palette: one box for apps, files, actions and clipboard history.
    pub palette: bool,
    /// Global hotkey that opens the palette, `Ctrl+Shift+Space` by default; empty means none.
    pub palette_hotkey: String,
    /// Keep the last 20 copied texts in the dock's memory (never on disk) for the palette.
    pub clipboard_history: bool,
    /// Windows being dragged get a spring settle on release, a shadow behind them and a snap
    /// preview. Windows cannot transform another program's window, so this never moves pixels of it.
    pub drag_motion: bool,
    /// Quick settings tiles in order, each small or wide. Unknown kinds and repeats are dropped.
    pub quick_tiles: Vec<TileSpec>,
    /// What resting the pointer in each screen corner does (nothing by default).
    pub hot_corner_top_left: CornerAction,
    pub hot_corner_top_right: CornerAction,
    pub hot_corner_bottom_left: CornerAction,
    pub hot_corner_bottom_right: CornerAction,
    /// Dock icon look: default, dark, clear or tinted.
    pub dock_icon_style: IconStyle,
    /// Colour of the tinted style, red, green, blue.
    pub dock_icon_tint: [u8; 3],
    /// Glass material of the dock: frosted, liquid, matte or classic (the original look).
    pub glass_material: GlassMaterial,
    /// How far the dock's tint leans toward the wallpaper, 0 to 100. 0 keeps the built-in tint.
    pub glass_wallpaper_tint: u32,
    /// Show seconds in the clock. They tick only while the clock can be seen.
    pub clock_seconds: bool,
    /// Clock typeface: `system`, `mono`, `condensed` or `serif`.
    pub clock_font: String,
    /// Clock weight: `light`, `regular` or `semibold`.
    pub clock_weight: String,
    /// Date next to the time (when `menu_bar_date` is on): `short`, `long` or `numeric`.
    pub clock_date: String,
    /// Windows time zone keys shown next to the time and in the clock panel.
    pub clock_zones: Vec<String>,
    /// Clicking the bar clock opens the clock panel (otherwise the Windows notification centre).
    pub clock_panel: bool,
    /// Fetch synced lyrics for the playing track from a public lyrics service. Off by default: it
    /// is the only setting that sends anything off the PC (track, artist, album, length).
    pub lyrics: bool,
    /// Where the clock is drawn: `bar` (right side of the menu bar) or `island` (a pill beside the island).
    pub clock_place: String,
    /// A large clock and date on the desktop, behind the windows.
    pub desktop_clock: bool,
    /// Show a running focus timer as a pill beside the island.
    pub focus_island: bool,
    /// Focus timer lengths in minutes: focus, short break, long break.
    pub focus_minutes: u32,
    pub focus_short_minutes: u32,
    pub focus_long_minutes: u32,
    /// Draw Whirlpool panels as refracting glass (needs a one-off picture of what is behind them).
    pub glass_refraction: bool,
    /// How strongly the glass bends the view, 0 to 100.
    pub glass_strength: u8,
    /// Keep a history of Whirlpool's own notifications in `notifications.txt`.
    pub notification_history: bool,
    /// Opt-in peripheral monitoring. Off means no accessory reader or queries.
    pub accessory_battery: bool,
    /// Show search button in the menu bar (`None` follows Windows taskbar setting).
    pub menu_bar_search: Option<bool>,
    /// Show Task View button in the menu bar (`None` follows Windows taskbar setting).
    pub menu_bar_task_view: Option<bool>,
    /// Show Widgets button in the menu bar (`None` follows Windows taskbar setting).
    pub menu_bar_widgets: Option<bool>,
    /// Show Bluetooth button in the menu bar.
    pub menu_bar_bluetooth: bool,
    /// Show battery percentage in the menu bar (`None` follows Windows setting).
    pub menu_bar_battery_percent: Option<bool>,
    /// The dot under apps that have windows open.
    pub show_indicators: bool,
    /// The section of recently used apps that are not pinned.
    pub show_recents: bool,
    /// Icons bounce while the app they open is starting.
    pub bounce_on_open: bool,
    /// The crab comes out for moments worth it (an AI plan resetting or
    /// running out, energy saver). Off by default; stored under its own key
    /// so earlier files that switched it on do not bring it back.
    #[serde(rename = "crab")]
    pub mascot: bool,
    /// Settings asks GitHub Releases for a newer version when it opens. The
    /// only network access in Whirlpool, so it can be turned off.
    pub check_updates: bool,
    /// With `check_updates`: the dock looks in the background every
    /// `update_check_days` days. It only records that a version exists; it
    /// never downloads or installs without a click in Settings.
    pub auto_update: bool,
    /// With `check_updates`: also look a couple of minutes after the dock starts.
    pub update_on_startup: bool,
    /// Days between background looks. 0 turns the periodic look off.
    pub update_check_days: u32,
    /// Offer release candidates as well as stable releases.
    pub update_prereleases: bool,
    /// With `check_updates`: when a background look finds a newer version, show one Windows
    /// notification (again after three days, three times at most per version). It never
    /// downloads or installs anything.
    pub update_reminders: bool,
    /// Change the wallpaper on a timer. Off by default; no timer exists while it is off.
    pub wallpaper_rotation: bool,
    /// Minutes between changes (1 to 1440).
    pub wallpaper_every_minutes: u32,
    pub wallpaper_shuffle: bool,
    /// Folder of pictures to rotate through; `None` uses the photographs bundled with Whirlpool.
    pub wallpaper_folder: Option<String>,
    /// Used instead of `wallpaper_folder` while Windows apps are in dark mode.
    pub wallpaper_dark_folder: Option<String>,
    pub wallpaper_fit: WallpaperFit,
    /// Each display gets a different picture from the same source.
    pub wallpaper_per_monitor: bool,
    /// Global hotkey that shows or hides the system overlay, e.g. `Ctrl+Shift+F10`. Empty: none.
    pub overlay_hotkey: String,
    pub overlay_corner: OverlayCorner,
    pub overlay_preset: OverlayPreset,
    /// 30 to 100.
    pub overlay_opacity: u8,
    /// Size in percent, 70 to 200.
    pub overlay_scale: u8,
    /// Mouse clicks pass through the overlay to the window below. It cannot be dragged then.
    pub overlay_click_through: bool,
    /// Milliseconds between readings, 250 to 5000.
    pub overlay_interval_ms: u32,
    /// Keep the overlay when a full-screen app is in front.
    pub overlay_over_fullscreen: bool,
    pub overlay_mono: bool,
    /// Where the user dropped it, when that is not a corner.
    pub overlay_x: Option<i32>,
    pub overlay_y: Option<i32>,
    pub language: Language,
    /// A folder shown at the right of the dock whose contents open as a
    /// menu, with a submenu for each folder inside, like a Windows 10 taskbar
    /// toolbar. Only one: the user arranges the folder as they like.
    pub shortcuts_folder: Option<String>,
    /// How the dock moves: the feel of magnification and of sliding in and out.
    pub animation_style: AnimationStyle,
    /// How the dock arrives when Whirlpool starts.
    pub startup_animation: StartupAnimation,
    /// The charging scene when the charger is plugged in. Independent of the
    /// other mascot moments, which `mascot` controls.
    pub charging_animation: bool,
    /// A small pill for volume, brightness, Wi-Fi and Bluetooth changes.
    pub hud_enabled: bool,
    /// With `hud_enabled`: Whirlpool takes the three volume keys itself, so the
    /// Windows flyout never opens on top of its own pill. Off: Windows keeps the keys.
    pub media_key_hook: bool,
    /// Wallpaper studio: after Apply, the highlight colour of the picture is stored in `studio_accent`.
    pub studio_accent_sync: bool,
    /// The colour sampled from the last wallpaper applied with the studio (R, G, B).
    pub studio_accent: Option<[u8; 3]>,
    /// Precomputed wallpaper tint (dominant colour, mean colour, unix seconds when read), so the
    /// quick settings panel never decodes a wallpaper just to colour itself.
    pub wallpaper_tint: Option<WallpaperTint>,
    /// Animate the wallpaper with its live layer (petals, or mist and embers) when it has one.
    pub live_wallpaper: bool,
    /// One notification at each of `battery_alert_levels` while discharging.
    pub battery_alerts: bool,
    pub battery_alert_levels: Vec<u8>,
    /// A local `.ics` export for the meetings widget. Empty: the widget is off.
    pub meetings_ics: String,
    /// The pinned widget and favorites.
    pub widget_profile: WidgetProfile,
    pub workspaces: Vec<Workspace>,
    pub audio_presets: Vec<AudioPreset>,
    /// Seconds after a heavy panel is hidden before its process exits.
    pub panel_idle_close_secs: u32,
    /// How strong the menu bar's tint is over the glass, in percent. 100 is
    /// solid; the default matches the original look.
    pub menu_bar_opacity: u32,
    /// Show the date next to the time in the menu bar.
    pub menu_bar_date: bool,
    /// Force a 24-hour (`Some(true)`) or 12-hour (`Some(false)`) clock;
    /// `None` follows Windows.
    pub menu_bar_24h: Option<bool>,
    /// The wallpaper preset Whirlpool last applied (see `whirlpool-shell`).
    pub wallpaper: Option<String>,
    /// Docked (edge to edge) or floating (a rounded bar inset from the edges).
    pub menu_bar_style: BarStyle,
    pub menu_bar_size: BarSize,
    /// Side margin of a floating bar, in logical pixels.
    pub menu_bar_inset: u32,
    /// Gap between the top of the screen and a floating bar.
    pub menu_bar_gap: u32,
    /// Corner radius of a floating bar.
    pub menu_bar_radius: u32,
    pub charging_style: ChargingStyle,
    /// The screen edge the menu bar sits on.
    pub menu_bar_position: BarPosition,
    /// Where a floating menu bar sits along its edge.
    pub menu_bar_align: BarAlign,
    /// Width of a floating menu bar as a percentage of the screen.
    pub menu_bar_width: u32,
    /// The colour the menu bar is tinted with.
    pub menu_bar_tint: BarTint,
    /// A hairline highlight along the edge of the menu bar.
    pub menu_bar_border: bool,
}

/// The feel of every spring in the dock. Springs never overshoot; the style
/// changes how quickly they settle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimationStyle {
    /// The slowest, dreamiest settle. Nothing hurries.
    Dreamy,
    /// Slow and floaty.
    Relaxed,
    /// A little slower than the default, with long, silky settles.
    Fluid,
    /// A little quicker than the default.
    Brisk,
    /// Quick and crisp.
    Snappy,
    /// As fast as motion can be and still read as motion.
    Rapid,
    /// The original feel. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Smooth,
}

impl AnimationStyle {
    /// Multiplier on every spring's angular frequency.
    #[must_use]
    pub fn speed(self) -> f32 {
        match self {
            Self::Dreamy => 0.55,
            Self::Relaxed => 0.7,
            Self::Fluid => 0.85,
            Self::Smooth => 1.0,
            Self::Brisk => 1.3,
            Self::Snappy => 1.6,
            Self::Rapid => 2.1,
        }
    }
}

/// How the dock comes in when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupAnimation {
    /// The dock simply appears.
    Off,
    /// The dock floats in from far away, slowly.
    Float,
    /// The slowest, softest arrival: the dock drifts in.
    Drift,
    /// A long, soft glide up from the edge.
    Glide,
    /// A quick slide.
    Swift,
    /// Nearly instant, with a hint of motion.
    Dart,
    /// A confident rise: the default. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Rise,
}

impl StartupAnimation {
    /// Angular frequency of the slide, or `None` when there is no animation.
    #[must_use]
    pub fn omega(self) -> Option<f32> {
        match self {
            Self::Off => None,
            Self::Float => Some(2.4),
            Self::Drift => Some(3.6),
            Self::Glide => Some(5.5),
            Self::Rise => Some(9.0),
            Self::Swift => Some(16.0),
            Self::Dart => Some(26.0),
        }
    }
}

/// How the menu bar sits on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarStyle {
    /// A rounded bar inset from the screen edges.
    Floating,
    /// Edge to edge, flush with the top of the screen. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Docked,
}

/// How tall the menu bar is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarSize {
    Compact,
    Large,
    /// The default. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Regular,
}

impl BarSize {
    /// Height of the bar in logical pixels.
    #[must_use]
    pub fn height(self) -> f32 {
        match self {
            Self::Compact => 24.0,
            Self::Regular => 28.0,
            Self::Large => 34.0,
        }
    }
}

/// Where a floating menu bar sits along the top edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarAlign {
    Left,
    Right,
    /// The default. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Center,
}

/// Which screen edge the menu bar sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarPosition {
    Bottom,
    /// The default. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Top,
}

/// How a wallpaper picture is fitted to the display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperFit {
    /// Cover the display, cropping the overflow.
    #[default]
    Fill,
    /// Show the whole picture with bars if needed.
    Fit,
    Stretch,
    Tile,
    Center,
}

/// Where the system overlay sits until it is dragged somewhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayCorner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// How much the overlay shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverlayPreset {
    /// CPU, memory and the display's frame rate.
    Minimal,
    /// Everything that can be read: CPU, memory, GPU, video memory, network, battery.
    #[default]
    Detailed,
    /// The minimal set on one line.
    Oneline,
}

/// The colour the menu bar is tinted with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarTint {
    /// Neutral dark grey.
    Graphite,
    /// Deep blue.
    Midnight,
    /// Green.
    Forest,
    /// Warm amber.
    Amber,
    /// Soft rose.
    Rose,
    /// Dusk violet.
    Violet,
    /// Cool mint.
    Mint,
    /// Red-orange, like the last light of the day.
    Sunset,
    /// Blue-grey stone.
    Slate,
    /// Warm paper.
    Sand,
    /// The default deep teal. Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Ocean,
}

impl BarTint {
    /// The dark-mode tint as `[r, g, b]`.
    #[must_use]
    pub fn dark(self) -> [u8; 3] {
        match self {
            Self::Ocean => [6, 28, 36],
            Self::Graphite => [22, 23, 26],
            Self::Midnight => [10, 14, 38],
            Self::Forest => [8, 30, 20],
            Self::Amber => [42, 26, 8],
            Self::Rose => [40, 12, 24],
            Self::Violet => [26, 14, 44],
            Self::Mint => [8, 38, 32],
            Self::Sunset => [46, 18, 10],
            Self::Slate => [20, 26, 34],
            Self::Sand => [38, 33, 24],
        }
    }

    /// The light-mode tint as `[r, g, b]`.
    #[must_use]
    pub fn light(self) -> [u8; 3] {
        match self {
            Self::Ocean => [244, 252, 250],
            Self::Graphite => [246, 246, 247],
            Self::Midnight => [240, 243, 255],
            Self::Forest => [242, 252, 246],
            Self::Amber => [255, 249, 238],
            Self::Rose => [255, 242, 246],
            Self::Violet => [247, 242, 255],
            Self::Mint => [240, 253, 249],
            Self::Sunset => [255, 244, 238],
            Self::Slate => [241, 244, 248],
            Self::Sand => [252, 249, 241],
        }
    }
}

/// The animation that plays when the charger is plugged in.
///
/// v4.3 matches the website: Glow Edge is the default and Aurora its sibling.
/// `Surge` and `Halo` are gone; a config that still says `surge`, `halo` or any
/// value this build does not know reads as Glow Edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChargingStyle {
    /// A thin line of light sweeps along the top edge up to the battery level.
    Tide,
    /// A soft glow rises from the bottom of the screen, behind the dock.
    Bloom,
    /// Slow ribbons of colour drift across the top of the screen.
    Aurora,
    /// Glow Edge: the edges of the screen glow like liquid glass, green when
    /// the battery is healthy, yellow in the middle, orange when it is low.
    /// The default. Also what an unknown or retired value reads as.
    #[default]
    #[serde(other)]
    Edge,
}

/// Bounds of `Config::menu_bar_opacity`.
pub const MENU_BAR_OPACITY_RANGE: (u32, u32) = (10, 100);

/// Pinned apps the user gathered in one dock icon by dropping one on
/// another. Its `id` stands for it in `pinned`, in its place.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[serde(rename_all = "camelCase")]
pub struct DockGroup {
    pub id: String,
    pub apps: Vec<String>,
}

/// Speed of the genie. Three steps, not a slider: a duration in milliseconds
/// would ask the user to guess, and these three cover what anyone asked for.
/// The screen edge the dock sits on: the three macOS offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    Left,
    Right,
    /// Also what an unknown value from a newer version reads as (serde
    /// needs this fallback last).
    #[default]
    #[serde(other)]
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GenieSpeed {
    Fast,
    Faster,
    /// The original 0.5 s, close to the macOS Dock. Also what an unknown
    /// value from a newer version reads as (serde needs it last).
    #[default]
    #[serde(other)]
    Normal,
}

impl GenieSpeed {
    /// How long one genie flight lasts, minimizing or restoring.
    #[must_use]
    pub fn seconds(self) -> f32 {
        match self {
            Self::Normal => 0.5,
            Self::Fast => 0.35,
            Self::Faster => 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IslandStyle {
    /// Compact rounded bubble placed next to the right-side status indicators.
    Bubble,
    /// Centered curved notch hanging from the top of the menu bar.
    #[default]
    #[serde(other)]
    Notch,
}

/// What a screen corner does when the pointer rests in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CornerAction {
    StartGrid,
    Palette,
    WindowOverview,
    Notifications,
    QuickSettings,
    ShowDesktop,
    LockScreen,
    #[default]
    #[serde(other)]
    None,
}

impl CornerAction {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::StartGrid,
        Self::Palette,
        Self::WindowOverview,
        Self::Notifications,
        Self::QuickSettings,
        Self::ShowDesktop,
        Self::LockScreen,
    ];
}

/// Dock icon look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    Dark,
    Clear,
    Tinted,
    Squircle,
    Normalized,
    #[default]
    #[serde(other)]
    Default,
}

impl IconStyle {
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::Dark,
        Self::Clear,
        Self::Tinted,
        Self::Squircle,
        Self::Normalized,
    ];
}

/// The dock's glass material. Unknown values read as the original look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlassMaterial {
    Frosted,
    Liquid,
    Matte,
    #[default]
    #[serde(other)]
    Classic,
}

impl GlassMaterial {
    pub const ALL: [Self; 4] = [Self::Frosted, Self::Liquid, Self::Matte, Self::Classic];
}

/// A quick settings tile kind. A kind written by a newer version reads as `Unknown` and is dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TileKind {
    Wifi,
    Bluetooth,
    Airplane,
    Cast,
    NightLight,
    BatterySaver,
    Focus,
    Display,
    Hotspot,
    Sound,
    Wallpaper,
    #[default]
    #[serde(other)]
    Unknown,
}

impl TileKind {
    /// Every kind a user can add, in the order Add offers them.
    pub const ALL: [Self; 11] = [
        Self::Wifi,
        Self::Bluetooth,
        Self::Airplane,
        Self::Cast,
        Self::NightLight,
        Self::BatterySaver,
        Self::Focus,
        Self::Display,
        Self::Hotspot,
        Self::Sound,
        Self::Wallpaper,
    ];

    /// Stable key, equal to the serialized name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Wifi => "wifi",
            Self::Bluetooth => "bluetooth",
            Self::Airplane => "airplane",
            Self::Cast => "cast",
            Self::NightLight => "nightLight",
            Self::BatterySaver => "batterySaver",
            Self::Focus => "focus",
            Self::Display => "display",
            Self::Hotspot => "hotspot",
            Self::Sound => "sound",
            Self::Wallpaper => "wallpaper",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TileSize {
    Wide,
    #[default]
    #[serde(other)]
    Small,
}

/// One tile of the quick settings grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TileSpec {
    pub kind: TileKind,
    pub size: TileSize,
}

impl TileSpec {
    /// The six tiles Whirlpool has always shown.
    pub fn defaults() -> Vec<Self> {
        [
            TileKind::Wifi,
            TileKind::Bluetooth,
            TileKind::Airplane,
            TileKind::Cast,
            TileKind::NightLight,
            TileKind::BatterySaver,
        ]
        .into_iter()
        .map(|kind| Self {
            kind,
            size: TileSize::Small,
        })
        .collect()
    }

    /// Drops unknown kinds and repeats (the first one stays) and caps the grid at one of each kind.
    pub fn cleaned(list: Vec<Self>) -> Vec<Self> {
        let mut seen: Vec<TileKind> = Vec::new();
        let mut out = Vec::new();
        for tile in list {
            if tile.kind != TileKind::Unknown && !seen.contains(&tile.kind) {
                seen.push(tile.kind);
                out.push(tile);
            }
        }
        out
    }

    /// Column span in the grid.
    pub fn span(self) -> usize {
        usize::from(self.size == TileSize::Wide) + 1
    }
}

/// Size of the dynamic island. `Classic` is what Whirlpool has always drawn; an unknown value
/// written by a newer version reads as `Classic`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IslandPreset {
    Compact,
    Wide,
    Expressive,
    #[default]
    #[serde(other)]
    Classic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Es,
    En,
    Fr,
    Id,
    /// Follow the Windows display language. Also what a language added by a
    /// newer version reads as, so the file stays valid for older versions
    /// (serde requires this fallback to be the last variant).
    #[default]
    #[serde(other)]
    Auto,
}

pub const ICON_SIZE_RANGE: (u32, u32) = (32, 96);
/// Icon side of a profile that has never saved one (logical pixels).
pub const DEFAULT_ICON_SIZE: u32 = 32;
/// Icon under the cursor for the same profile: 1.25 times the resting size.
pub const DEFAULT_MAGNIFIED_SIZE: u32 = 40;
pub const MAX_MAGNIFIED_SIZE: u32 = 160;

impl Config {
    /// Brings out-of-range values (a hand-edited file) back into range.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.icon_size = self.icon_size.clamp(ICON_SIZE_RANGE.0, ICON_SIZE_RANGE.1);
        self.magnified_size = self
            .magnified_size
            .clamp(self.icon_size, MAX_MAGNIFIED_SIZE);
        self.menu_bar_opacity = self
            .menu_bar_opacity
            .clamp(MENU_BAR_OPACITY_RANGE.0, MENU_BAR_OPACITY_RANGE.1);
        self.menu_bar_inset = self.menu_bar_inset.min(160);
        self.menu_bar_gap = self.menu_bar_gap.min(32);
        self.menu_bar_radius = self.menu_bar_radius.min(24);
        self.menu_bar_width = self.menu_bar_width.clamp(40, 100);
        self.wallpaper_every_minutes = self.wallpaper_every_minutes.clamp(1, 1440);
        self.overlay_opacity = self.overlay_opacity.clamp(30, 100);
        self.glass_strength = self.glass_strength.min(100);
        self.quick_tiles = TileSpec::cleaned(std::mem::take(&mut self.quick_tiles));
        self.overlay_scale = self.overlay_scale.clamp(70, 200);
        self.overlay_interval_ms = self.overlay_interval_ms.clamp(250, 5000);
        for folder in [&mut self.wallpaper_folder, &mut self.wallpaper_dark_folder] {
            *folder = folder
                .take()
                .map(|f| f.trim().to_owned())
                .filter(|f| !f.is_empty());
        }
        self.wallpaper = self
            .wallpaper
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty());
        self.shortcuts_folder = self
            .shortcuts_folder
            .map(|folder| folder.trim().to_owned())
            .filter(|folder| !folder.is_empty());
        self
    }

    /// Scale of the icon under the cursor (1.0 = no magnification).
    #[must_use]
    pub fn max_scale(&self) -> f32 {
        if self.magnification {
            self.magnified_size as f32 / self.icon_size as f32
        } else {
            1.0
        }
    }
}

impl Config {
    /// The same settings with everything optional switched off, for `whirlpool --safe-mode`: no hot
    /// corners, no pop-ups, no animations, no background update checks, no wallpaper rotation, no glass
    /// refraction, no battery alerts. Pins, groups, position and size are kept so the dock still looks
    /// like the user's. Only the dock process applies this, in memory: the file on disk is not changed.
    #[must_use]
    pub fn safe_mode(self) -> Config {
        Config {
            hot_corner_top_left: CornerAction::None,
            hot_corner_top_right: CornerAction::None,
            hot_corner_bottom_left: CornerAction::None,
            hot_corner_bottom_right: CornerAction::None,
            glass_refraction: false,
            accessory_battery: false,
            mascot: false,
            charging_animation: false,
            hud_enabled: false,
            battery_alerts: false,
            check_updates: false,
            update_on_startup: false,
            update_reminders: false,
            wallpaper_rotation: false,
            ..self
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            pinned: Vec::new(),
            groups: Vec::new(),
            recent: Vec::new(),
            taskbar_pins: None,
            auto_hide: false,
            icon_size: DEFAULT_ICON_SIZE,
            magnification: true,
            dock_position: DockPosition::Bottom,
            magnified_size: DEFAULT_MAGNIFIED_SIZE,
            genie: true,
            genie_speed: GenieSpeed::Normal,
            show_minimized: false,
            menu_bar: true,
            menu_bar_auto_hide: false,
            ai_usage: true,
            menu_bar_music: true,
            menu_bar_island_style: IslandStyle::Notch,
            menu_bar_island_preset: IslandPreset::Classic,
            launchpad: true,
            launchpad_hotkey: "Ctrl+Alt+Space".to_owned(),
            palette: true,
            palette_hotkey: "Ctrl+Shift+Space".to_owned(),
            clipboard_history: true,
            drag_motion: true,
            quick_tiles: TileSpec::defaults(),
            hot_corner_top_left: CornerAction::None,
            hot_corner_top_right: CornerAction::None,
            hot_corner_bottom_left: CornerAction::None,
            hot_corner_bottom_right: CornerAction::None,
            dock_icon_style: IconStyle::Default,
            dock_icon_tint: [47, 143, 216],
            glass_material: GlassMaterial::Classic,
            glass_wallpaper_tint: 0,
            clock_seconds: false,
            clock_font: "system".to_owned(),
            clock_weight: "regular".to_owned(),
            clock_date: "short".to_owned(),
            clock_zones: Vec::new(),
            clock_panel: true,
            lyrics: false,
            clock_place: "bar".to_owned(),
            desktop_clock: false,
            focus_island: true,
            focus_minutes: 25,
            focus_short_minutes: 5,
            focus_long_minutes: 15,
            glass_refraction: true,
            glass_strength: 60,
            notification_history: true,
            accessory_battery: false,
            menu_bar_search: None,
            menu_bar_task_view: None,
            menu_bar_widgets: None,
            menu_bar_bluetooth: false,
            menu_bar_battery_percent: None,
            show_indicators: true,
            show_recents: true,
            bounce_on_open: true,
            mascot: false,
            check_updates: true,
            auto_update: true,
            update_on_startup: true,
            update_check_days: 7,
            update_prereleases: false,
            update_reminders: true,
            wallpaper_rotation: false,
            wallpaper_every_minutes: 30,
            wallpaper_shuffle: false,
            wallpaper_folder: None,
            wallpaper_dark_folder: None,
            wallpaper_fit: WallpaperFit::Fill,
            wallpaper_per_monitor: false,
            overlay_hotkey: "Ctrl+Shift+F10".to_owned(),
            overlay_corner: OverlayCorner::TopRight,
            overlay_preset: OverlayPreset::Detailed,
            overlay_opacity: 85,
            overlay_scale: 100,
            overlay_click_through: false,
            overlay_interval_ms: 1000,
            overlay_over_fullscreen: true,
            overlay_mono: true,
            overlay_x: None,
            overlay_y: None,
            language: Language::Auto,
            shortcuts_folder: None,
            animation_style: AnimationStyle::Smooth,
            startup_animation: StartupAnimation::Rise,
            charging_animation: true,
            hud_enabled: true,
            media_key_hook: true,
            studio_accent_sync: false,
            studio_accent: None,
            wallpaper_tint: None,
            live_wallpaper: false,
            battery_alerts: true,
            battery_alert_levels: vec![20, 10, 5],
            meetings_ics: String::new(),
            widget_profile: WidgetProfile::default(),
            workspaces: Vec::new(),
            audio_presets: Vec::new(),
            panel_idle_close_secs: 20,
            menu_bar_opacity: 50,
            menu_bar_date: true,
            menu_bar_24h: None,
            wallpaper: None,
            menu_bar_style: BarStyle::Docked,
            menu_bar_size: BarSize::Regular,
            menu_bar_inset: 24,
            menu_bar_gap: 8,
            menu_bar_radius: 14,
            charging_style: ChargingStyle::Edge,
            menu_bar_position: BarPosition::Top,
            menu_bar_align: BarAlign::Center,
            menu_bar_width: 100,
            menu_bar_tint: BarTint::Ocean,
            menu_bar_border: true,
        }
    }
}

/// Brings settings over from the earlier names of this app (`WinDock`, then
/// `Muelle`). The first folder that exists wins; the old one is renamed, so a
/// user who switches to Whirlpool keeps pins, groups and every preference.
pub fn migrate_legacy_folder() {
    let roaming = PathBuf::from(env::var_os("APPDATA").unwrap_or_default());
    let new = roaming.join("Whirlpool");
    if new.exists() {
        return;
    }
    for old in ["Muelle", "WinDock"] {
        let old = roaming.join(old);
        if old.is_dir() && fs::rename(&old, &new).is_ok() {
            return;
        }
    }
}

#[must_use]
pub fn default_path() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default())
        .join("Whirlpool")
        .join("config.json")
}

/// Reads the configuration. Returns `Ok(None)` if the file does not exist yet.
pub fn load(path: &Path) -> Result<Option<Config>, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    serde_json::from_str(&text)
        .map(|config: Config| Some(config.sanitized()))
        .map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
}

/// Replaces the configuration under the same lock used by incremental edits.
pub fn save(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let _lock = lock_for_write(path)?;
    write_config(path, config)
}

/// Reads, changes and publishes one version while other writers wait. Readers
/// can still load the last complete version without acquiring the lock.
pub fn update(
    path: &Path,
    edit: impl FnOnce(Option<Config>) -> Result<Config, ConfigError>,
) -> Result<Config, ConfigError> {
    let _lock = lock_for_write(path)?;
    let config = edit(load(path)?)?.sanitized();
    write_config(path, &config)?;
    Ok(config)
}

/// Updates only preferences explicitly changed in Settings. The roster and
/// schema version belong to the dock and may have changed since Settings opened.
pub fn update_preferences(
    path: &Path,
    patch: serde_json::Map<String, serde_json::Value>,
) -> Result<Config, ConfigError> {
    update(path, |saved| {
        let mut fields = serde_json::to_value(saved.unwrap_or_default())?;
        if let Some(fields) = fields.as_object_mut() {
            for (key, value) in patch {
                if fields.contains_key(&key)
                    && !matches!(
                        key.as_str(),
                        "version" | "pinned" | "groups" | "recent" | "taskbarPins"
                    )
                {
                    fields.insert(key, value);
                }
            }
        }
        serde_json::from_value(fields).map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
    })
}

fn lock_for_write(path: &Path) -> Result<File, ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error)?;
    }
    // Lock a separate file so the atomic rename cannot replace the lock.
    // Closing the handle releases it, including when a process exits.
    let lock = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("json.lock"))
        .map_err(io_error)?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(lock),
            Err(TryLockError::WouldBlock) if start.elapsed() < Duration::from_millis(80) => {
                thread::sleep(Duration::from_millis(4));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io_error(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "Ajustes y el dock están guardando la configuración",
                )));
            }
            Err(TryLockError::Error(error)) => return Err(io_error(error)),
        }
    }
}

fn write_config(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let io_error = |source| ConfigError::Io {
        path: path.to_owned(),
        source,
    };
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(config)?).map_err(io_error)?;
    fs::rename(&temporary, path).map_err(io_error)
}

#[cfg(test)]
mod tests {
    #[test]
    fn safe_mode_switches_optional_features_off_and_keeps_the_layout() {
        let config = Config {
            pinned: vec!["a".into()],
            hot_corner_top_left: CornerAction::Palette,
            wallpaper_rotation: true,
            hud_enabled: true,
            check_updates: true,
            ..Config::default()
        };
        let safe = config.clone().safe_mode();
        assert_eq!(safe.pinned, config.pinned);
        assert_eq!(safe.hot_corner_top_left, CornerAction::None);
        assert!(!safe.wallpaper_rotation && !safe.hud_enabled && !safe.check_updates);
        assert_eq!(safe.dock_position, config.dock_position);
    }

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("whirlpool-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder.join("config.json")
    }

    #[test]
    fn new_clock_and_glass_settings_default_and_survive_unknown_values() {
        let fresh = Config::default();
        assert_eq!(fresh.glass_material, GlassMaterial::Classic);
        assert!(fresh.clock_panel && !fresh.clock_seconds && !fresh.lyrics);
        let read: Config = serde_json::from_str(
            r#"{"glassMaterial":"holographic","iconStyle":"x","dockIconStyle":"squircle","language":"id","clockZones":["UTC"]}"#,
        )
        .expect("parses");
        assert_eq!(read.glass_material, GlassMaterial::Classic);
        assert_eq!(read.dock_icon_style, IconStyle::Squircle);
        assert_eq!(read.language, Language::Id);
        assert_eq!(read.clock_zones, vec!["UTC".to_owned()]);
        let matte: Config = serde_json::from_str(r#"{"glassMaterial":"matte"}"#).expect("parses");
        assert_eq!(matte.glass_material, GlassMaterial::Matte);
    }

    #[test]
    fn new_look_options_round_trip_and_unknown_values_fall_back() {
        let config: Config = serde_json::from_str(
            r#"{"menuBarTint":"rose","menuBarAlign":"left","menuBarWidth":10,"chargingStyle":"edge","animationStyle":"fluid","startupAnimation":"drift","crab":true}"#,
        )
        .unwrap();
        let config = config.sanitized();
        assert_eq!(config.menu_bar_tint, BarTint::Rose);
        assert_eq!(config.menu_bar_align, BarAlign::Left);
        assert_eq!(config.menu_bar_width, 40);
        assert_eq!(config.charging_style, ChargingStyle::Edge);
        assert_eq!(config.animation_style, AnimationStyle::Fluid);
        assert_eq!(config.startup_animation, StartupAnimation::Drift);
        assert!(config.mascot);
        let odd: Config =
            serde_json::from_str(r#"{"menuBarTint":"plaid","chargingStyle":"future"}"#).unwrap();
        assert_eq!(odd.menu_bar_tint, BarTint::Ocean);
        assert_eq!(odd.charging_style, ChargingStyle::Edge);
        // The retired styles migrate to Glow Edge instead of failing to load.
        for retired in ["surge", "halo"] {
            let old: Config =
                serde_json::from_str(&format!(r#"{{"chargingStyle":"{retired}"}}"#)).unwrap();
            assert_eq!(old.charging_style, ChargingStyle::Edge, "{retired}");
        }
        let aurora: Config = serde_json::from_str(r#"{"chargingStyle":"aurora"}"#).unwrap();
        assert_eq!(aurora.charging_style, ChargingStyle::Aurora);
        assert_eq!(Config::default().charging_style, ChargingStyle::Edge);
        // The old key no longer switches the crab on.
        let old: Config = serde_json::from_str(r#"{"mascot":true}"#).unwrap();
        assert!(!old.mascot);
    }

    #[test]
    fn an_old_config_file_gets_the_new_options_at_their_defaults() {
        let old: Config = serde_json::from_str(r#"{"iconSize":52,"autoHide":true}"#).unwrap();
        assert_eq!(old.icon_size, 52);
        assert_eq!(old.startup_animation, StartupAnimation::Rise);
        assert_eq!(old.animation_style, AnimationStyle::Smooth);
        assert!(old.charging_animation);
        assert!(old.hud_enabled);
        assert_eq!(old.menu_bar_opacity, 50);
    }

    #[test]
    fn values_from_a_newer_version_read_as_the_default() {
        let config: Config =
            serde_json::from_str(r#"{"animationStyle":"wobbly","startupAnimation":"warp"}"#)
                .unwrap();
        assert_eq!(config.animation_style, AnimationStyle::Smooth);
        assert_eq!(config.startup_animation, StartupAnimation::Rise);
    }

    #[test]
    fn out_of_range_opacity_and_blank_wallpaper_are_repaired() {
        let config = Config {
            menu_bar_opacity: 400,
            wallpaper: Some("  ".into()),
            ..Config::default()
        }
        .sanitized();
        assert_eq!(config.menu_bar_opacity, MENU_BAR_OPACITY_RANGE.1);
        assert_eq!(config.wallpaper, None);
        let low = Config {
            menu_bar_opacity: 0,
            ..Config::default()
        }
        .sanitized();
        assert_eq!(low.menu_bar_opacity, MENU_BAR_OPACITY_RANGE.0);
    }

    #[test]
    fn animation_speeds_are_ordered_and_off_has_no_slide() {
        assert!(AnimationStyle::Relaxed.speed() < AnimationStyle::Smooth.speed());
        assert!(AnimationStyle::Smooth.speed() < AnimationStyle::Snappy.speed());
        assert_eq!(StartupAnimation::Off.omega(), None);
        assert!(StartupAnimation::Glide.omega() < StartupAnimation::Swift.omega());
    }

    #[test]
    fn load_should_return_none_when_file_is_missing() {
        assert_eq!(load(&scratch("missing")).ok(), Some(None));
    }

    #[test]
    fn save_then_load_should_round_trip() {
        let path = scratch("round-trip");
        let config = Config {
            pinned: vec!["explorer".into()],
            ..Config::default()
        };
        save(&path, &config).ok();
        assert_eq!(load(&path).ok(), Some(Some(config)));
    }

    #[test]
    fn settings_patch_keeps_dock_edits_made_since_opening() -> Result<(), ConfigError> {
        let path = scratch("settings-patch");
        let initial = Config::default();
        save(&path, &initial)?;
        update(&path, |saved| {
            let mut config = saved.unwrap_or_default();
            config.auto_hide = true;
            config.pinned.push("browser".into());
            Ok(config)
        })?;
        let patch = serde_json::Map::from_iter([
            ("iconSize".into(), 64.into()),
            ("pinned".into(), serde_json::Value::Array(Vec::new())),
        ]);
        let saved = update_preferences(&path, patch)?;
        assert!(saved.auto_hide);
        assert_eq!(saved.pinned, ["browser"]);
        assert_eq!(saved.icon_size, 64);
        Ok(())
    }

    #[test]
    fn accessory_monitoring_is_opt_in_and_its_preference_round_trips() -> Result<(), ConfigError> {
        let path = scratch("accessory-monitoring");
        assert!(!Config::default().accessory_battery);
        for enabled in [true, false] {
            let saved = update_preferences(
                &path,
                serde_json::Map::from_iter([("accessoryBattery".into(), enabled.into())]),
            )?;
            assert_eq!(saved.accessory_battery, enabled);
            assert_eq!(
                load(&path)?.map(|config| config.accessory_battery),
                Some(enabled)
            );
        }
        Ok(())
    }

    #[test]
    fn settings_patch_keeps_the_dock_groups() -> Result<(), ConfigError> {
        let path = scratch("settings-patch-groups");
        let group = DockGroup {
            id: "whirlpool:group:1".into(),
            apps: vec!["a".into(), "b".into()],
        };
        save(
            &path,
            &Config {
                pinned: vec![group.id.clone()],
                groups: vec![group.clone()],
                ..Config::default()
            },
        )?;
        let patch = serde_json::Map::from_iter([
            ("iconSize".into(), 64.into()),
            ("groups".into(), serde_json::Value::Array(Vec::new())),
        ]);
        let saved = update_preferences(&path, patch)?;
        assert_eq!(saved.groups, [group]);
        assert_eq!(saved.icon_size, 64);
        Ok(())
    }

    #[test]
    fn a_busy_writer_keeps_the_last_complete_configuration() -> Result<(), ConfigError> {
        let path = scratch("write-contention");
        let original = Config::default();
        save(&path, &original)?;
        let _writer = lock_for_write(&path)?;
        let result = update(&path, |_| panic!("contending writer cannot edit"));
        assert!(
            matches!(result, Err(ConfigError::Io { source, .. }) if source.kind() == io::ErrorKind::WouldBlock)
        );
        assert_eq!(load(&path)?, Some(original));
        Ok(())
    }

    #[test]
    fn load_should_fill_missing_fields_with_defaults() {
        let path = scratch("partial");
        save(&path, &Config::default()).ok();
        fs::write(&path, "{}").ok();
        assert_eq!(load(&path).ok(), Some(Some(Config::default())));
    }

    #[test]
    fn the_volume_key_hook_is_on_by_default_and_off_in_safe_mode() {
        assert!(Config::default().media_key_hook);
        let safe = Config::default().safe_mode();
        // The hook only runs with the pop-ups, which safe mode turns off.
        assert!(!(safe.hud_enabled && safe.media_key_hook));
    }

    #[test]
    fn a_fresh_profile_gets_the_compact_dock() {
        let config = Config::default();
        assert_eq!(config.icon_size, 32);
        assert_eq!(config.magnified_size, 40);
        assert!(config.magnification);
        let scale = config.magnified_size as f32 / config.icon_size as f32;
        assert!((1.2..=1.3).contains(&scale), "magnification {scale}");
    }

    #[test]
    fn an_empty_file_reads_as_a_fresh_profile() {
        let path = scratch("fresh-dock");
        save(&path, &Config::default()).ok();
        fs::write(&path, "{}").expect("the file is written");
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert_eq!((config.icon_size, config.magnified_size), (32, 40));
    }

    #[test]
    fn saved_dock_sizes_survive_load_sanitize_and_save() {
        for (icon, magnified, magnification) in [
            (40, 64, true),
            (28, 28, false),
            (48, 77, true),
            (96, 140, true),
        ] {
            let path = scratch(&format!("saved-dock-{icon}"));
            let saved = Config {
                icon_size: icon,
                magnified_size: magnified,
                magnification,
                ..Config::default()
            };
            save(&path, &saved).ok();
            let loaded = load(&path).ok().flatten().unwrap_or_default().sanitized();
            // 28 is below the range's floor of 32: the floor is the only change.
            let expected = icon.clamp(ICON_SIZE_RANGE.0, ICON_SIZE_RANGE.1);
            assert_eq!(loaded.icon_size, expected, "icon {icon}");
            assert_eq!(
                loaded.magnified_size,
                magnified.max(expected),
                "magnified {magnified}"
            );
            assert_eq!(loaded.magnification, magnification);
            // A second round trip (an upgrade that rewrites the file) changes nothing.
            save(&path, &loaded).ok();
            let again = load(&path).ok().flatten().unwrap_or_default().sanitized();
            assert_eq!(
                (again.icon_size, again.magnified_size),
                (loaded.icon_size, loaded.magnified_size)
            );
        }
    }

    #[test]
    fn an_older_file_with_only_an_icon_size_keeps_that_size() {
        for icon in [40u32, 56, 64] {
            let path = scratch(&format!("old-dock-{icon}"));
            save(&path, &Config::default()).ok();
            fs::write(&path, format!(r#"{{"version":1,"iconSize":{icon}}}"#))
                .expect("the file is written");
            let config = load(&path).ok().flatten().unwrap_or_default().sanitized();
            assert_eq!(config.icon_size, icon);
        }
    }

    #[test]
    fn load_should_give_older_files_the_new_behavior_defaults() {
        let path = scratch("before-behavior");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"version":1,"iconSize":56}"#).ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert_eq!(config.icon_size, 56);
        assert!(config.show_indicators && config.show_recents && config.bounce_on_open);
        assert!(config.check_updates);
        // Files from before automatic updates get them, like new installs.
        assert!(config.auto_update);
        assert!(config.ai_usage);
        assert!(config.menu_bar_music);
        assert!(!config.accessory_battery);
        assert!(!config.show_minimized);
    }

    #[test]
    fn load_should_read_dock_groups() {
        let path = scratch("groups");
        save(&path, &Config::default()).ok();
        fs::write(
            &path,
            r#"{"pinned":["a","whirlpool:group:1"],"groups":[{"id":"whirlpool:group:1","apps":["b","c"]}]}"#,
        )
        .ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert_eq!(
            config.groups,
            [DockGroup {
                id: "whirlpool:group:1".into(),
                apps: vec!["b".into(), "c".into()],
            }]
        );
    }

    #[test]
    fn load_should_read_show_minimized() {
        let path = scratch("show-minimized");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"showMinimized":true}"#).ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert!(config.show_minimized);
    }

    #[test]
    fn load_should_read_turned_off_update_checks() {
        let path = scratch("no-update-checks");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"checkUpdates":false}"#).ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert!(!config.check_updates);
    }

    #[test]
    fn load_should_read_the_behavior_settings() {
        let path = scratch("behavior");
        save(&path, &Config::default()).ok();
        fs::write(
            &path,
            r#"{"activeAppClick":"nothing","showRecents":false,"bounceOnOpen":false}"#,
        )
        .ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert!(!config.show_recents && !config.bounce_on_open);
    }

    #[test]
    fn load_should_read_french() {
        let path = scratch("french");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"language":"fr"}"#).ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert_eq!(config.language, Language::Fr);
    }

    #[test]
    fn load_should_read_an_unknown_language_as_auto() {
        let path = scratch("unknown-language");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"language":"de","iconSize":56}"#).ok();
        let config = load(&path).ok().flatten();
        assert_eq!(
            config.map(|config| (config.language, config.icon_size)),
            Some((Language::Auto, 56))
        );
    }

    #[test]
    fn load_should_read_the_shortcuts_folder() {
        let path = scratch("shortcuts-folder");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"shortcutsFolder":"D:\\Racc"}"#).ok();
        let config = load(&path).ok().flatten().unwrap_or_default();
        assert_eq!(config.shortcuts_folder.as_deref(), Some(r"D:\Racc"));
    }

    #[test]
    fn sanitized_should_forget_a_blank_shortcuts_folder() {
        let config = Config {
            shortcuts_folder: Some("  ".into()),
            ..Config::default()
        };
        assert_eq!(config.sanitized().shortcuts_folder, None);
    }

    #[test]
    fn load_should_fail_on_invalid_json() {
        let path = scratch("invalid");
        save(&path, &Config::default()).ok();
        fs::write(&path, "esto no es json").ok();
        assert!(matches!(load(&path), Err(ConfigError::Parse { .. })));
    }

    #[test]
    fn sanitized_should_clamp_icon_size() {
        let config = Config {
            icon_size: 500,
            ..Config::default()
        };
        assert_eq!(config.sanitized().icon_size, ICON_SIZE_RANGE.1);
    }

    #[test]
    fn sanitized_should_never_magnify_below_the_icon_size() {
        let config = Config {
            icon_size: 80,
            magnified_size: 40,
            ..Config::default()
        };
        assert_eq!(config.sanitized().magnified_size, 80);
    }

    #[test]
    fn max_scale_should_be_one_when_magnification_is_off() {
        let config = Config {
            magnification: false,
            ..Config::default()
        };
        assert_eq!(config.max_scale(), 1.0);
    }

    #[test]
    fn genie_should_be_on_by_default() {
        assert!(Config::default().genie);
        assert_eq!(Config::default().genie_speed, GenieSpeed::Normal);
    }

    #[test]
    fn the_dock_stays_at_the_bottom_unless_moved() {
        for json in [r#"{}"#, r#"{"dockPosition":"top"}"#] {
            let config: Config = serde_json::from_str(json).unwrap_or_default();
            assert_eq!(config.dock_position, DockPosition::Bottom);
        }
        let left: Config = serde_json::from_str(r#"{"dockPosition":"left"}"#).unwrap_or_default();
        assert_eq!(left.dock_position, DockPosition::Left);
    }

    #[test]
    fn genie_speed_keeps_the_original_speed_unless_chosen() {
        // Files from before the setting, and values from newer versions.
        for json in [r#"{}"#, r#"{"genieSpeed":"warp"}"#] {
            let config: Config = serde_json::from_str(json).unwrap_or_default();
            assert_eq!(config.genie_speed, GenieSpeed::Normal);
        }
        let fast: Config = serde_json::from_str(r#"{"genieSpeed":"faster"}"#).unwrap_or_default();
        assert_eq!(fast.genie_speed, GenieSpeed::Faster);
        assert!(GenieSpeed::Faster.seconds() < GenieSpeed::Fast.seconds());
        assert!(GenieSpeed::Fast.seconds() < GenieSpeed::Normal.seconds());
    }

    #[test]
    fn load_should_read_files_written_before_camel_case_keys() {
        let path = scratch("legacy-keys");
        save(&path, &Config::default()).ok();
        fs::write(&path, r#"{"version":1,"pinned":["a"],"auto_hide":true}"#).ok();
        let loaded = load(&path).ok().flatten();
        assert_eq!(loaded.map(|config| config.auto_hide), Some(true));
    }

    #[test]
    fn menu_bar_position_reads_bottom_and_defaults_to_top() {
        let bottom: Config = serde_json::from_str(r#"{"menuBarPosition":"bottom"}"#).unwrap();
        assert_eq!(bottom.menu_bar_position, BarPosition::Bottom);
        let odd: Config = serde_json::from_str(r#"{"menuBarPosition":"sideways"}"#).unwrap();
        assert_eq!(odd.menu_bar_position, BarPosition::Top);
        assert_eq!(Config::default().menu_bar_position, BarPosition::Top);
    }

    #[test]
    fn tiles_corners_icon_style_and_glass_round_trip_and_clean() {
        let fresh = Config::default();
        assert_eq!(fresh.quick_tiles.len(), 6);
        assert_eq!(fresh.hot_corner_top_left, CornerAction::None);
        assert_eq!(fresh.dock_icon_style, IconStyle::Default);
        assert!(fresh.glass_refraction && fresh.notification_history);
        let config = serde_json::from_str::<Config>(
            r#"{"quickTiles":[{"kind":"focus","size":"wide"},{"kind":"focus"},{"kind":"fromTheFuture"},{"kind":"wifi"}],
                "hotCornerTopRight":"startGrid","hotCornerBottomLeft":"nonsense",
                "dockIconStyle":"tinted","dockIconTint":[1,2,3],"glassStrength":250}"#,
        )
        .unwrap()
        .sanitized();
        assert_eq!(config.quick_tiles.len(), 2);
        assert_eq!(config.quick_tiles[0].kind, TileKind::Focus);
        assert_eq!(config.quick_tiles[0].span(), 2);
        assert_eq!(config.quick_tiles[1].span(), 1);
        assert_eq!(config.hot_corner_top_right, CornerAction::StartGrid);
        assert_eq!(config.hot_corner_bottom_left, CornerAction::None);
        assert_eq!(config.dock_icon_style, IconStyle::Tinted);
        assert_eq!(config.dock_icon_tint, [1, 2, 3]);
        assert_eq!(config.glass_strength, 100);
        let text = serde_json::to_string(&config).unwrap();
        assert_eq!(serde_json::from_str::<Config>(&text).unwrap(), config);
    }

    #[test]
    fn tile_kind_keys_should_match_their_serialized_names() {
        for kind in TileKind::ALL {
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.key()));
        }
    }

    #[test]
    fn island_preset_launchpad_and_drag_settings_round_trip() {
        let config: Config = serde_json::from_str(
            r#"{"menuBarIslandPreset":"wide","launchpadHotkey":"Win+F1","dragMotion":false}"#,
        )
        .unwrap();
        assert_eq!(config.menu_bar_island_preset, IslandPreset::Wide);
        assert_eq!(config.launchpad_hotkey, "Win+F1");
        assert!(!config.drag_motion);
        let unknown: Config =
            serde_json::from_str(r#"{"menuBarIslandPreset":"gigantic"}"#).unwrap();
        assert_eq!(unknown.menu_bar_island_preset, IslandPreset::Classic);
        let fresh = Config::default();
        assert_eq!(fresh.menu_bar_island_preset, IslandPreset::Classic);
        assert!(fresh.launchpad && fresh.drag_motion);
        assert!(fresh.palette && fresh.clipboard_history);
        assert_eq!(fresh.palette_hotkey, "Ctrl+Shift+Space");
        let text = serde_json::to_string(&fresh).unwrap();
        assert!(text.contains("\"menuBarIslandPreset\":\"classic\""));
    }
}
