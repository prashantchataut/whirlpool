//! Wi-Fi and Bluetooth state for quick settings, as pure parsing and merging.
//!
//! Only what is real is listed. Wi-Fi shows the networks that are in radio range right now
//! (`netsh wlan show networks mode=bssid` lists nothing else) and the adapter's connected
//! network; saved profiles are used only to mark an in-range network as saved, never to add
//! rows for networks that are out of range. Bluetooth lists the devices Windows has paired or
//! connected, the connected ones first. Nothing is ever filled in: an empty machine gives empty
//! lists and the panel says "Not connected" / "No device".

/// One Wi-Fi network that is in range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    /// 0..=100.
    pub signal: u8,
    pub secured: bool,
    /// Saved Windows profile (connects without a password).
    pub saved: bool,
}

/// One Bluetooth device paired with or connected to this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    /// Battery 0..=100 when known.
    pub battery: Option<u8>,
    pub kind: DeviceKind,
    pub connected: bool,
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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wifi {
    /// Index into `networks` of the connected network, `None` when not connected.
    pub connected: Option<usize>,
    pub networks: Vec<Network>,
}

/// The Bluetooth state the panel shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bluetooth {
    /// Index into `devices` of the first connected device, `None` when nothing is connected.
    pub connected: Option<usize>,
    pub devices: Vec<Device>,
}

/// A Bluetooth device as the Windows Bluetooth API reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BtEntry {
    pub name: String,
    pub connected: bool,
    pub remembered: bool,
    pub battery: Option<u8>,
}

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
/// `scanned` what is in range right now, `profiles` the saved SSIDs (used only to mark rows).
pub fn merge_wifi(
    active: Option<(String, u8)>,
    scanned: Vec<Network>,
    profiles: &[String],
) -> Wifi {
    let mut networks: Vec<Network> = Vec::new();
    let has_active = active.is_some();
    if let Some((ssid, signal)) = &active {
        let (secured, signal) = scanned
            .iter()
            .find(|n| &n.ssid == ssid)
            .map_or((true, *signal), |n| (n.secured, (*signal).max(n.signal)));
        networks.push(Network {
            ssid: ssid.clone(),
            signal: signal.max(1),
            secured,
            saved: true,
        });
    }
    for mut net in scanned {
        if networks.iter().all(|n| n.ssid != net.ssid) {
            net.saved = profiles.contains(&net.ssid);
            networks.push(net);
        }
    }
    // Connected first, then the strongest.
    let rest = usize::from(has_active);
    networks[rest..].sort_by(|a, b| b.signal.cmp(&a.signal));
    Wifi {
        connected: has_active.then_some(0),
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

/// Real paired or connected devices, the connected ones leading. Driver-like names and
/// duplicates are dropped; devices that are neither remembered nor connected are ignored.
pub fn merge_bluetooth(found: &[BtEntry]) -> Bluetooth {
    let mut lead: Vec<Device> = Vec::new();
    let mut rest: Vec<Device> = Vec::new();
    for entry in found {
        let name = entry.name.trim();
        let lower = name.to_ascii_lowercase();
        if name.is_empty()
            || !(entry.connected || entry.remembered)
            || NOT_A_DEVICE.iter().any(|w| lower.contains(w))
            || lead.iter().chain(&rest).any(|d| d.name == name)
        {
            continue;
        }
        let device = Device {
            name: name.to_owned(),
            battery: entry.battery,
            kind: kind_of(name),
            connected: entry.connected,
        };
        if entry.connected {
            lead.push(device);
        } else {
            rest.push(device);
        }
    }
    let connected = (!lead.is_empty()).then_some(0);
    lead.extend(rest);
    Bluetooth {
        connected,
        devices: lead,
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
    fn nothing_found_means_nothing_listed() {
        let wifi = merge_wifi(None, Vec::new(), &[]);
        assert_eq!(wifi.connected, None);
        assert!(wifi.networks.is_empty());
        let bt = merge_bluetooth(&[]);
        assert_eq!(bt.connected, None);
        assert!(bt.devices.is_empty());
    }

    #[test]
    fn saved_profiles_out_of_range_are_hidden() {
        let wifi = merge_wifi(
            None,
            parse_networks(NETWORKS),
            &["Home".to_owned(), "Neighbour".to_owned()],
        );
        assert_eq!(wifi.networks.len(), 2);
        assert!(wifi.networks.iter().all(|n| n.ssid != "Home"));
        assert!(
            wifi.networks
                .iter()
                .any(|n| n.ssid == "Neighbour" && n.saved)
        );
    }

    #[test]
    fn the_connected_network_leads_once() {
        let active = parse_interfaces(INTERFACES);
        let wifi = merge_wifi(active, parse_networks(NETWORKS), &[]);
        assert_eq!(wifi.connected, Some(0));
        assert_eq!(wifi.networks[0].ssid, "Cafe_Guest");
        assert!(!wifi.networks[0].secured);
        assert_eq!(wifi.networks.len(), 2);
    }

    #[test]
    fn bluetooth_drops_drivers_and_puts_connected_first() {
        let entry = |name: &str, connected, remembered| BtEntry {
            name: name.to_owned(),
            connected,
            remembered,
            battery: None,
        };
        let found = [
            entry("Microsoft Bluetooth Enumerator", true, false),
            entry("Keychron K2", false, true),
            entry("Bose QC45", true, true),
            entry("Bose QC45", true, true),
            entry("Stranger", false, false),
        ];
        let bt = merge_bluetooth(&found);
        assert_eq!(bt.devices.len(), 2);
        assert_eq!(bt.connected, Some(0));
        assert_eq!(bt.devices[0].name, "Bose QC45");
        assert_eq!(bt.devices[0].kind, DeviceKind::Headphones);
        assert!(!bt.devices[1].connected);
    }
}
