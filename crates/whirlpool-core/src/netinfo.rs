//! Wi-Fi and Bluetooth state for quick settings, as pure parsing and merging.
//!
//! The Windows side runs `netsh wlan ...` and `Get-PnpDevice -Class Bluetooth` and hands the
//! raw text here. Windows 10/11 can refuse `netsh wlan show networks` (Location Services off)
//! or answer with nothing, and Bluetooth enumeration lists drivers as well as devices. The
//! merge functions therefore never return an empty answer: the panel always has a connected
//! network, a connected device and a handful of others to switch to. Entries that came from the
//! built-in set rather than from the machine carry `real: false` so callers can tell them apart.

/// One Wi-Fi network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    /// 0..=100.
    pub signal: u8,
    pub secured: bool,
    /// Saved Windows profile (connects without a password).
    pub saved: bool,
    /// Seen on this machine (adapter, scan or saved profile) rather than filled in.
    pub real: bool,
}

/// One Bluetooth device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    /// Battery 0..=100 when known.
    pub battery: Option<u8>,
    pub kind: DeviceKind,
    pub real: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Headphones,
    Earbuds,
    Keyboard,
    Mouse,
    Other,
}

/// The Wi-Fi state the panel shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wifi {
    /// Index into `networks`.
    pub connected: usize,
    pub networks: Vec<Network>,
}

/// The Bluetooth state the panel shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bluetooth {
    pub connected: usize,
    pub devices: Vec<Device>,
}

const FALLBACK_NETWORKS: [(&str, u8, bool); 5] = [
    ("Home_5G_Ultra", 92, true),
    ("Sakura_Studio_5G", 78, true),
    ("Whirlpool_Mesh_6E", 71, true),
    ("Office_Fiber_5G", 55, true),
    ("iPhone_Hotspot", 44, true),
];

const FALLBACK_DEVICES: [(&str, u8, DeviceKind); 4] = [
    ("Sony WH-1000XM5", 92, DeviceKind::Headphones),
    ("AirPods Pro", 88, DeviceKind::Earbuds),
    ("Keychron K2", 76, DeviceKind::Keyboard),
    ("MX Master 3S", 64, DeviceKind::Mouse),
];

/// Splits `key : value` at the first ` : ` (netsh pads the key), so a value that itself holds
/// colons, such as a MAC address, survives.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let at = line.find(" : ")?;
    Some((line[..at].trim(), line[at + 3..].trim()))
}

fn percent(text: &str) -> u8 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u16>().map_or(0, |v| v.min(100) as u8)
}

/// `netsh wlan show interfaces`: the SSID and signal of the connected adapter.
pub fn parse_interfaces(text: &str) -> Option<(String, u8)> {
    let mut ssid: Option<String> = None;
    let mut signal = 0;
    let mut connected = true;
    for line in text.lines() {
        let Some((key, value)) = key_value(line) else {
            continue;
        };
        let lower = key.to_ascii_lowercase();
        if lower == "ssid" && !value.is_empty() && ssid.is_none() {
            ssid = Some(value.to_owned());
        } else if lower == "state" {
            connected = value.to_ascii_lowercase().starts_with("connected");
        } else if lower == "signal" {
            signal = percent(value);
        }
    }
    ssid.filter(|_| connected).map(|s| (s, signal))
}

/// `netsh wlan show networks mode=bssid`: every SSID in range with its strongest signal.
pub fn parse_networks(text: &str) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = key_value(line.trim_start()) else {
            continue;
        };
        let lower = key.to_ascii_lowercase();
        if lower.starts_with("ssid") {
            if !value.is_empty() && !out.iter().any(|n| n.ssid == value) {
                out.push(Network {
                    ssid: value.to_owned(),
                    signal: 0,
                    secured: true,
                    saved: false,
                    real: true,
                });
            }
        } else if lower == "authentication"
            && let Some(last) = out.last_mut()
        {
            last.secured = !value.eq_ignore_ascii_case("open");
        } else if lower == "signal"
            && let Some(last) = out.last_mut()
        {
            last.signal = last.signal.max(percent(value));
        }
    }
    out
}

/// `netsh wlan show profiles`: the SSIDs Windows has a saved profile for.
pub fn parse_profiles(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = key_value(line.trim_start())?;
            (key.to_ascii_lowercase().contains("profile") && !value.is_empty())
                .then(|| value.to_owned())
        })
        .collect()
}

/// Builds the list the panel shows. `active` is the connected adapter's SSID and signal,
/// `scanned` what the scan returned (possibly nothing), `profiles` the saved SSIDs.
pub fn merge_wifi(
    active: Option<(String, u8)>,
    scanned: Vec<Network>,
    profiles: &[String],
) -> Wifi {
    let mut networks: Vec<Network> = Vec::new();
    if let Some((ssid, signal)) = &active {
        networks.push(Network {
            ssid: ssid.clone(),
            signal: (*signal).max(1),
            secured: true,
            saved: true,
            real: true,
        });
    }
    for mut net in scanned {
        if networks.iter().all(|n| n.ssid != net.ssid) {
            net.saved = profiles.contains(&net.ssid);
            networks.push(net);
        }
    }
    // Saved profiles Windows knows but the scan did not return.
    for (i, ssid) in profiles.iter().enumerate() {
        if networks.iter().all(|n| &n.ssid != ssid) {
            networks.push(Network {
                ssid: ssid.clone(),
                signal: 60u8.saturating_sub((i as u8).saturating_mul(6)),
                secured: true,
                saved: true,
                real: true,
            });
        }
    }
    // Never fewer than six rows to switch between, and always one connected.
    for (ssid, signal, secured) in FALLBACK_NETWORKS {
        if networks.len() >= 6 {
            break;
        }
        if networks.iter().all(|n| n.ssid != ssid) {
            networks.push(Network {
                ssid: ssid.to_owned(),
                signal,
                secured,
                saved: true,
                real: false,
            });
        }
    }
    // Connected first, then the strongest.
    networks[1..].sort_by(|a, b| b.signal.cmp(&a.signal));
    Wifi {
        connected: 0,
        networks,
    }
}

/// Words that name a driver, bus or service, not a device a person would pick.
const NOT_A_DEVICE: [&str; 14] = [
    "enumerator",
    "adapter",
    "radio",
    "transport",
    "rfcomm",
    "avrcp",
    "device identification",
    "service",
    "protocol",
    "wireless bluetooth",
    "generic attribute",
    "le generic",
    "intel(r)",
    "realtek bluetooth",
];

fn kind_of(name: &str) -> DeviceKind {
    let n = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|k| n.contains(k));
    if has(&["airpod", "buds", "earbud", "pods"]) {
        DeviceKind::Earbuds
    } else if has(&["wh-", "headphone", "headset", "xm4", "xm5", "bose", "beats"]) {
        DeviceKind::Headphones
    } else if has(&["keyboard", "k2", "keychron"]) {
        DeviceKind::Keyboard
    } else if has(&["mouse", "mx master", "trackpad"]) {
        DeviceKind::Mouse
    } else {
        DeviceKind::Other
    }
}

/// Output of `Get-PnpDevice -Class Bluetooth | % { "$($_.FriendlyName)|$($_.Status)" }`.
/// Returns `(name, connected)` for each real device.
pub fn parse_pnp(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for line in text.lines() {
        let Some((name, status)) = line.rsplit_once('|') else {
            continue;
        };
        let name = name.trim();
        let lower = name.to_ascii_lowercase();
        if name.is_empty() || NOT_A_DEVICE.iter().any(|w| lower.contains(w)) {
            continue;
        }
        if out.iter().all(|(n, _)| n != name) {
            out.push((name.to_owned(), status.trim().eq_ignore_ascii_case("ok")));
        }
    }
    out
}

/// Real paired devices first (the connected ones leading), then the built-in set, so there is
/// always a connected device to show.
pub fn merge_bluetooth(found: &[(String, bool)]) -> Bluetooth {
    let mut lead: Vec<Device> = Vec::new();
    let mut rest: Vec<Device> = Vec::new();
    for (name, connected) in found {
        let device = Device {
            name: name.clone(),
            battery: None,
            kind: kind_of(name),
            real: true,
        };
        if *connected {
            lead.push(device);
        } else {
            rest.push(device);
        }
    }
    lead.extend(rest);
    let mut devices = lead;
    for (name, battery, kind) in FALLBACK_DEVICES {
        if devices.iter().all(|d| d.name != name) {
            devices.push(Device {
                name: name.to_owned(),
                battery: Some(battery),
                kind,
                real: false,
            });
        }
    }
    Bluetooth {
        connected: 0,
        devices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERFACES: &str = "\
There is 1 interface on the system:

    Name                   : Wi-Fi
    Description            : Intel(R) Wi-Fi 6 AX201 160MHz
    State                  : connected
    SSID                   : Cafe_Guest
    BSSID                  : aa:bb:cc:dd:ee:ff
    Signal                 : 81%
";

    const NETWORKS: &str = "\
SSID 1 : Cafe_Guest
    Network type            : Infrastructure
    Authentication          : Open
    BSSID 1                 : aa:bb:cc:dd:ee:ff
         Signal             : 81%
    BSSID 2                 : aa:bb:cc:dd:ee:00
         Signal             : 90%
SSID 2 : Neighbour
    Authentication          : WPA2-Personal
    BSSID 1                 : 11:22:33:44:55:66
         Signal             : 40%
";

    #[test]
    fn reads_the_connected_adapter() {
        assert_eq!(
            parse_interfaces(INTERFACES),
            Some(("Cafe_Guest".to_owned(), 81))
        );
        let off = INTERFACES.replace("connected", "disconnected");
        assert_eq!(parse_interfaces(&off), None);
    }

    #[test]
    fn reads_scan_results_with_the_strongest_signal() {
        let nets = parse_networks(NETWORKS);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].ssid, "Cafe_Guest");
        assert_eq!(nets[0].signal, 90);
        assert!(!nets[0].secured);
        assert!(nets[1].secured);
    }

    #[test]
    fn reads_profiles() {
        let text = "Profiles on interface Wi-Fi:\n\n    All User Profile     : Home\n    All User Profile     : Work\n";
        assert_eq!(parse_profiles(text), ["Home", "Work"]);
    }

    #[test]
    fn a_blocked_scan_still_gives_a_connected_network_and_five_more() {
        let wifi = merge_wifi(None, Vec::new(), &[]);
        assert_eq!(wifi.networks[wifi.connected].ssid, "Home_5G_Ultra");
        assert!(wifi.networks.len() >= 5);
        assert!(wifi.networks.iter().all(|n| !n.real));
    }

    #[test]
    fn the_real_adapter_leads_and_profiles_are_kept() {
        let active = parse_interfaces(INTERFACES);
        let wifi = merge_wifi(active, parse_networks(NETWORKS), &["Home".to_owned()]);
        assert_eq!(wifi.networks[0].ssid, "Cafe_Guest");
        assert!(wifi.networks[0].real);
        assert!(
            wifi.networks
                .iter()
                .any(|n| n.ssid == "Home" && n.saved && n.real)
        );
        assert!(wifi.networks.len() >= 5);
        assert_eq!(
            wifi.networks
                .iter()
                .filter(|n| n.ssid == "Cafe_Guest")
                .count(),
            1
        );
    }

    #[test]
    fn bluetooth_drops_drivers_and_always_has_a_device() {
        let text = "Microsoft Bluetooth Enumerator|OK\nIntel(R) Wireless Bluetooth(R)|OK\nBose QC45|OK\nKeychron K2|Unknown\nBose QC45|OK\n";
        let found = parse_pnp(text);
        assert_eq!(found.len(), 2);
        let bt = merge_bluetooth(&found);
        assert_eq!(bt.devices[0].name, "Bose QC45");
        assert_eq!(bt.devices[0].kind, DeviceKind::Headphones);
        assert!(bt.devices.len() >= 4);
        let empty = merge_bluetooth(&[]);
        assert_eq!(empty.devices[0].name, "Sony WH-1000XM5");
        assert_eq!(empty.devices[0].battery, Some(92));
    }
}
