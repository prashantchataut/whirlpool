use std::mem::size_of;

use windows::{
    Win32::{
        Foundation::{LPARAM, POINT, RECT},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL,
            MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
        },
        System::Com::CoTaskMemFree,
        System::Registry::{
            HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
            WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW},
        },
    },
    core::{BOOL, PCWSTR, w},
};

/// Returns `true` if Windows uses the light theme for the taskbar and shell.
///
/// Assumes the dark theme on read failure (the Windows 11 shell default).
#[must_use]
pub fn uses_light_theme() -> bool {
    personalize(w!("SystemUsesLightTheme")).is_some_and(|value| value != 0)
}

/// Returns `true` while Windows draws see-through surfaces: "Transparency
/// effects" is on and energy saver is off (it turns them off). Otherwise the
/// system backdrop brush stops blurring and shows up black, so glass has to
/// be drawn solid.
///
/// On Windows 10 there is no backdrop brush for desktop windows at all
/// (`DWMWA_USE_HOSTBACKDROPBRUSH` arrived with Windows 11), so it is always
/// `false` there.
#[must_use]
pub fn transparency_enabled() -> bool {
    if !is_windows_11() {
        return false;
    }
    // Missing means never changed, and the default is on.
    !energy_saver_on() && personalize(w!("EnableTransparency")) != Some(0)
}

/// `true` while energy saver (battery saver on Windows 10) is on.
#[must_use]
pub fn energy_saver_on() -> bool {
    if let Some(on) = crate::power::notified_saver_state() {
        return on;
    }
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    const SAVER_ON: u8 = 1;
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid structure the call fills in.
    unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.SystemStatusFlag & SAVER_ON != 0
}

/// The input language of the window in front as two capital letters
/// ("ES", "EN"), or `None` with a single language installed: the Windows
/// taskbar only shows its language indicator when there is a choice.
#[must_use]
pub fn input_language() -> Option<String> {
    use windows::Win32::{
        Globalization::LCIDToLocaleName, UI::Input::KeyboardAndMouse::GetKeyboardLayoutList,
    };
    // SAFETY: Read-only queries; `name` is a valid buffer for the locale name.
    unsafe {
        if GetKeyboardLayoutList(None) < 2 {
            return None;
        }
        // Each thread has its own layout: the one that matters is in front.
        let language = (crate::keyboard::Context::current()?.layout as usize & 0xFFFF) as u32;
        let mut name = [0u16; 85];
        let len = usize::try_from(LCIDToLocaleName(language, Some(&mut name), 0)).ok()?;
        let tag = String::from_utf16_lossy(name.get(..len.checked_sub(1)?)?);
        let code = tag.split('-').next()?.to_uppercase();
        (!code.is_empty()).then_some(code)
    }
}

/// `true` on Windows 11 (build 22000 or later), `false` on Windows 10.
/// Read once: the version does not change while the dock runs.
#[must_use]
pub fn is_windows_11() -> bool {
    static WINDOWS_11: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WINDOWS_11.get_or_init(|| windows_build().is_none_or(|build| build >= 22000))
}

/// The Windows build number, e.g. 26100. Windows reports "10.0" for both
/// Windows 10 and 11; only the build tells them apart.
fn windows_build() -> Option<u32> {
    let mut buffer = [0u16; 16];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `buffer` and `size` describe a valid buffer for the string.
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let len = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len]).parse().ok()
}

/// A DWORD from the user's personalization settings.
/// The accent color chosen in Settings → Personalization → Colors, as
/// red, green and blue.
#[must_use]
pub fn accent_color() -> Option<[u8; 3]> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` describe a valid 4-byte buffer.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    // Stored as 0xAABBGGRR.
    let [r, g, b, _] = value.to_le_bytes();
    Some([r, g, b])
}

fn personalize(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` describe a valid 4-byte buffer.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    }
    .is_ok()
    .then_some(value)
}

/// Monitor bounds, work area, and scale in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    /// Full-screen bounds.
    pub screen: RECT,
    pub work_left: i32,
    pub work_top: i32,
    pub work_right: i32,
    pub work_bottom: i32,
    /// 1.0 = 96 DPI (100%).
    pub scale: f32,
}

/// Primary monitor. `None` only if Windows cannot describe it.
#[must_use]
pub fn primary_monitor() -> Option<Monitor> {
    // SAFETY: The origin is on the primary monitor in virtual screen coordinates.
    monitor_info(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) })
}

/// The monitor containing a screen point, with no fallback for gaps or disconnected displays.
#[must_use]
pub fn monitor_at(point: POINT) -> Option<Monitor> {
    // SAFETY: Read-only monitor lookup.
    monitor_info(unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONULL) })
}

/// Physical bounds of the connected displays, including negative coordinates.
#[must_use]
pub fn monitor_rects() -> Vec<RECT> {
    unsafe extern "system" fn append(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: EnumDisplayMonitors runs synchronously and supplies the
        // current monitor bounds. The caller owns the vector for that call.
        unsafe {
            (&mut *(data.0 as *mut Vec<RECT>)).push(*rect);
        }
        BOOL(1)
    }
    let mut screens = Vec::new();
    // SAFETY: The callback's vector lives through the synchronous enumeration.
    if unsafe {
        !EnumDisplayMonitors(
            None,
            None,
            Some(append),
            LPARAM((&raw mut screens) as isize),
        )
        .as_bool()
    } {
        screens.clear();
    }
    screens
}

fn monitor_info(handle: HMONITOR) -> Option<Monitor> {
    // SAFETY: Read-only queries using correctly sized structures.
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(handle, &mut info).as_bool() {
            return None;
        }
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        // Fall back to 96 DPI.
        let _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        Some(Monitor {
            screen: info.rcMonitor,
            work_left: info.rcWork.left,
            work_top: info.rcWork.top,
            work_right: info.rcWork.right,
            work_bottom: info.rcWork.bottom,
            scale: dpi_x as f32 / 96.0,
        })
    }
}

/// Path to the user's Downloads folder, which may be on another drive.
#[must_use]
pub fn downloads_folder() -> Option<String> {
    // SAFETY: The returned string is copied and freed with the allocator that created it.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        path
    }
}

/// The languages Whirlpool's text comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiLanguage {
    Spanish,
    English,
    French,
}

/// The Windows display language, or English when Whirlpool has no text in it.
#[must_use]
pub fn ui_language() -> UiLanguage {
    const LANG_SPANISH: u16 = 0x0A;
    const LANG_FRENCH: u16 = 0x0C;
    // SAFETY: Read-only query.
    let language = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    match language & 0x3FF {
        LANG_SPANISH => UiLanguage::Spanish,
        LANG_FRENCH => UiLanguage::French,
        _ => UiLanguage::English,
    }
}

/// `false` if the user turned off "Animation effects" in Windows settings.
#[must_use]
pub fn animations_enabled() -> bool {
    let mut enabled = BOOL::from(true);
    // SAFETY: `enabled` is a valid BOOL the call writes to.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            Default::default(),
        );
    }
    enabled.as_bool()
}

/// Enables or disables the DWM transitions (minimize, maximize, close
/// animations) of one window. It works across processes.
pub fn set_window_transitions(hwnd: isize, enabled: bool) {
    let disabled = BOOL::from(!enabled);
    // SAFETY: The value outlives the call; a window that has closed makes it fail harmlessly.
    unsafe {
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            windows::Win32::Foundation::HWND(hwnd as *mut _),
            windows::Win32::Graphics::Dwm::DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const disabled).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// 0..=100.
    pub percent: u8,
    pub charging: bool,
    pub saver: bool,
}

/// Battery state, or `None` on a computer without a battery.
#[must_use]
pub fn battery() -> Option<Battery> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid structure the call fills in.
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    let saver = energy_saver_on();
    (status.BatteryFlag & NO_BATTERY == 0
        && status.BatteryFlag != UNKNOWN
        && status.BatteryLifePercent <= 100)
        .then_some(Battery {
            percent: status.BatteryLifePercent,
            charging: status.ACLineStatus == 1,
            saver,
        })
}

/// Just the time, `HH:mm` in the 24-hour cycle or the user's cycle when asked.
#[must_use]
pub fn clock_hhmm(hour24: Option<bool>) -> String {
    use windows::Win32::Globalization::GetTimeFormatEx;
    let mut time = [0u16; 32];
    // SAFETY: The buffer lives for the call, which writes at most `time.len()` UTF-16 units.
    let len = unsafe {
        match hour24.unwrap_or(true) {
            true => GetTimeFormatEx(None, Default::default(), None, w!("HH:mm"), Some(&mut time)),
            false => {
                GetTimeFormatEx(None, Default::default(), None, w!("h:mm tt"), Some(&mut time))
            }
        }
    };
    if len <= 1 {
        return String::new();
    }
    String::from_utf16_lossy(&time[..(len - 1) as usize])
}

/// Current date and time in the regional format of the user, e.g. "vie 13 nov  19:42".
#[must_use]
pub fn clock_text() -> String {
    clock_text_with(true, None)
}

/// The menu bar clock. `hour24` forces a 24-hour (`Some(true)`) or 12-hour
/// (`Some(false)`) clock; `None` follows Windows.
#[must_use]
pub fn clock_text_with(show_date: bool, hour24: Option<bool>) -> String {
    use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
    let mut date = [0u16; 64];
    let mut time = [0u16; 32];
    // SAFETY: The buffers live for the calls, which return the length written
    // including the terminator (0 on failure).
    let (date_len, time_len) = unsafe {
        (
            if show_date {
                GetDateFormatEx(
                    None,
                    Default::default(),
                    None,
                    w!("ddd d MMM"),
                    Some(&mut date),
                    None,
                )
            } else {
                0
            },
            match hour24 {
                Some(true) => {
                    GetTimeFormatEx(None, Default::default(), None, w!("HH:mm"), Some(&mut time))
                }
                Some(false) => GetTimeFormatEx(
                    None,
                    Default::default(),
                    None,
                    w!("h:mm tt"),
                    Some(&mut time),
                ),
                None => GetTimeFormatEx(None, TIME_NOSECONDS, None, None, Some(&mut time)),
            },
        )
    };
    let text =
        |buffer: &[u16], len: i32| String::from_utf16_lossy(&buffer[..(len - 1).max(0) as usize]);
    if show_date {
        format!("{}  {}", text(&date, date_len), text(&time, time_len))
    } else {
        text(&time, time_len)
    }
}

// ---- the configurable clock ----------------------------------------------------------------

use whirlpool_core::clock::{self as clk, ClockOptions, HourCycle, LocalTime};

fn local_from(st: &windows::Win32::Foundation::SYSTEMTIME) -> LocalTime {
    LocalTime {
        year: i32::from(st.wYear),
        month: st.wMonth as u8,
        day: st.wDay as u8,
        weekday: st.wDayOfWeek as u8,
        hour: st.wHour as u8,
        minute: st.wMinute as u8,
        second: st.wSecond as u8,
    }
}

/// The local time now.
#[must_use]
pub fn local_time() -> LocalTime {
    // SAFETY: Read-only query returning a plain structure.
    local_from(&unsafe { windows::Win32::System::SystemInformation::GetLocalTime() })
}

static ZONE_CACHE: std::sync::Mutex<
    Vec<(
        String,
        windows::Win32::System::Time::DYNAMIC_TIME_ZONE_INFORMATION,
    )>,
> = std::sync::Mutex::new(Vec::new());

fn zone_info(key: &str) -> Option<windows::Win32::System::Time::DYNAMIC_TIME_ZONE_INFORMATION> {
    use windows::Win32::System::Time::{
        DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation,
    };
    let mut cache = ZONE_CACHE.lock().ok()?;
    if let Some((_, info)) = cache.iter().find(|(k, _)| k == key) {
        return Some(*info);
    }
    for index in 0..512 {
        let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
        // SAFETY: `info` is a valid structure to write; a non-zero return ends the list.
        if unsafe { EnumDynamicTimeZoneInformation(index, &raw mut info) } != 0 {
            return None;
        }
        let end = info
            .TimeZoneKeyName
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.TimeZoneKeyName.len());
        if String::from_utf16_lossy(&info.TimeZoneKeyName[..end]) == key {
            cache.push((key.to_owned(), info));
            return Some(info);
        }
    }
    None
}

/// The local time in a Windows time zone (by registry key such as `Tokyo Standard Time`), with
/// daylight saving applied. `None` for a key this Windows does not know.
#[must_use]
pub fn zone_time(key: &str) -> Option<LocalTime> {
    use windows::Win32::{
        Foundation::SYSTEMTIME,
        System::{SystemInformation::GetSystemTime, Time::SystemTimeToTzSpecificLocalTimeEx},
    };
    // SAFETY: Read-only query.
    let utc = unsafe { GetSystemTime() };
    if key == "UTC" {
        return Some(local_from(&utc));
    }
    let info = zone_info(key)?;
    let mut local = SYSTEMTIME::default();
    // SAFETY: All three pointers refer to live structures for the call.
    unsafe {
        SystemTimeToTzSpecificLocalTimeEx(Some(&raw const info), &raw const utc, &raw mut local)
    }
    .ok()?;
    Some(local_from(&local))
}

/// Whether the regional setting writes the time on a 24-hour clock.
#[must_use]
pub fn system_uses_24h() -> bool {
    clock_text_with(false, None)
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | ' ' | '\u{a0}'))
}

/// A date in the regional language for a Windows date picture such as `dddd, d MMMM`.
#[must_use]
pub fn date_text(pattern: &str) -> String {
    use windows::{Win32::Globalization::GetDateFormatEx, core::PCWSTR};
    let wide: Vec<u16> = pattern.encode_utf16().chain(std::iter::once(0)).collect();
    let mut out = [0u16; 96];
    // SAFETY: `wide` is NUL-terminated and `out` is a valid buffer; the call returns the length
    // written including the terminator (0 on failure).
    let len = unsafe {
        GetDateFormatEx(
            None,
            Default::default(),
            None,
            PCWSTR(wide.as_ptr()),
            Some(&mut out),
            None,
        )
    };
    String::from_utf16_lossy(&out[..(len - 1).max(0) as usize])
}

/// The bar's clock text for the user's options: time (12 or 24 hours, optional seconds), optional
/// date in the regional language, and up to three other time zones.
#[must_use]
pub fn clock_text_for(options: &ClockOptions) -> String {
    let now = local_time();
    let h24 = system_uses_24h();
    let time = if options.hour == HourCycle::System && !options.seconds {
        // The regional format exactly as Windows writes it.
        clock_text_with(false, None)
    } else {
        clk::format_time(&now, options.hour, h24, options.seconds)
    };
    let date = options.date.0.pattern().map(date_text);
    let zones: Vec<(String, String)> = options
        .zones
        .iter()
        .filter_map(|key| {
            let there = zone_time(key)?;
            let mut text = clk::format_time(&there, options.hour, h24, false);
            match clk::day_offset(&now, &there) {
                0 => {}
                days => text.push_str(&format!(" {days:+}d")),
            }
            Some((clk::zone_tag(key), text))
        })
        .collect();
    clk::compose_bar(date.as_deref(), &time, &zones, 3)
}

/// One row of the clock panel: where, what time, and how many days away from here.
pub struct ZoneRow {
    pub city: String,
    pub time: LocalTime,
    pub days: i64,
}

#[must_use]
pub fn zone_rows(keys: &[String]) -> Vec<ZoneRow> {
    let now = local_time();
    keys.iter()
        .filter_map(|key| {
            let time = zone_time(key)?;
            let city = clk::zone(key).map_or_else(|| key.clone(), |z| z.city.to_owned());
            Some(ZoneRow {
                city,
                days: clk::day_offset(&now, &time),
                time,
            })
        })
        .collect()
}
