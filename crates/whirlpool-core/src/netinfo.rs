//! Wi-Fi and Bluetooth state for quick settings, as pure parsing and merging.
//!
//! The Windows side runs `netsh wlan ...` and `Get-PnpDevice -Class Bluetooth` and hands the
//! raw text here. Only what the machine reports exists: `netsh wlan show networks` lists
//! networks in radio range, so every row shown is one the adapter can actually see right now,
//! and saved profiles that are out of range are never listed. The same holds for Bluetooth:
//! only real paired devices from the machine appear, connected first. When the radio, the scan
//! or the enumeration is unavailable, the lists are simply empty and the panel shows its empty
//! state; nothing is ever filled in with a stand-in network or device.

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
    /// Index into `networks` of the connected network, `None` when the adapter is off or
    /// connected to nothing.
    pub connected: Option<usize>,
    pub networks: Vec<Network>,
}

/// The Bluetooth state the panel shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bluetooth {
    /// Index into `devices` of the connected device, `None` when nothing is connected.
    pub connected: Option<usize>,
    pub devices: Vec<Device>,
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
/// `scanned` what the scan returned (networks in radio range only), `profiles` the saved SSIDs.
///
/// Only networks the adapter can see are listed: the connected one first, then everything the
/// scan found, strongest first. A saved profile that is not in range is not shown, so the rows
/// are always real candidates to switch to. `connected` is `None` when nothing is connected.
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
            net.saved = profiles.iter().any(|profile| profile == &net.ssid);
            networks.push(net);
        }
    }
    // Connected first, then the strongest.
    if networks.len() > 1 {
        networks[1..].sort_by(|a, b| b.signal.cmp(&a.signal));
    }
    let connected = active.is_some().then_some(0);
    Wifi {
        connected,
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

/// Output of `Get-PnpDevice -Class Bluetooth | % { "$($_.FriendlyName)|$($_.Status)|<connected>" }`,
/// where `<connected>` is the `DEVPKEY_Device_Connected` property's data when readable.
/// The third field is optional; the two-field form still parses. Returns `(name, connected)`
/// for each real paired device.
pub fn parse_pnp(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.rsplitn(3, '|').collect();
        let (name, status, connected) = match fields.as_slice() {
            [third, status, name] => (
                (*name).trim(),
                status.trim(),
                third.trim().eq_ignore_ascii_case("true"),
            ),
            [status, name] => ((*name).trim(), status.trim(), false),
            _ => continue,
        };
        let lower = name.to_ascii_lowercase();
        if name.is_empty() || NOT_A_DEVICE.iter().any(|w| lower.contains(w)) {
            continue;
        }
        if out.iter().all(|(n, _)| n != name) {
            out.push((
                name.to_owned(),
                status.eq_ignore_ascii_case("ok") && connected,
            ));
        }
    }
    out
}

/// Paired devices only, the connected ones first. `connected` is the index of the first
/// device Windows reports as connected, `None` when nothing is.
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
    let connected = (!lead.is_empty()).then_some(0);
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
    fn a_blocked_scan_gives_an_empty_list_and_nothing_invented() {
        let wifi = merge_wifi(None, Vec::new(), &["Home".to_owned()]);
        assert_eq!(wifi.connected, None);
        assert!(wifi.networks.is_empty());
    }

    #[test]
    fn only_in_range_networks_are_listed_and_profiles_never_invent_one() {
        let wifi = merge_wifi(None, Vec::new(), &["OutOfRange_A".to_owned(), "OutOfRange_B".to_owned()]);
        assert!(wifi.networks.is_empty());
        assert_eq!(wifi.connected, None);
    }

    #[test]
    fn the_real_adapter_leads_and_in_range_profiles_are_marked_saved() {
        let active = parse_interfaces(INTERFACES);
        let wifi = merge_wifi(active, parse_networks(NETWORKS), &["Neighbour".to_owned()]);
        assert_eq!(wifi.connected, Some(0));
        assert_eq!(wifi.networks[0].ssid, "Cafe_Guest");
        assert!(wifi.networks[0].real);
        let neighbour = wifi
            .networks
            .iter()
            .find(|n| n.ssid == "Neighbour")
            .expect("the scan returned Neighbour");
        assert!(neighbour.saved);
        assert_eq!(
            wifi.networks
                .iter()
                .filter(|n| n.ssid == "Cafe_Guest")
                .count(),
            1
        );
    }

    #[test]
    fn a_saved_profile_not_in_range_stays_hidden() {
        let wifi = merge_wifi(None, parse_networks(NETWORKS), &["Home".to_owned()]);
        assert!(wifi.networks.iter().all(|n| n.ssid != "Home"));
        assert!(wifi.networks.iter().all(|n| n.real));
    }

    #[test]
    fn a_scan_without_a_connection_is_not_marked_connected() {
        let wifi = merge_wifi(None, parse_networks(NETWORKS), &[]);
        assert_eq!(wifi.connected, None);
        assert_eq!(wifi.networks[0].ssid, "Cafe_Guest");
    }

    #[test]
    fn bluetooth_drops_drivers_and_keeps_only_real_devices_connected_first() {
        let text = "Microsoft Bluetooth Enumerator|OK|True\nIntel(R) Wireless Bluetooth(R)|OK|True\nBose QC45|OK|True\nKeychron K2|OK|False\nBose QC45|OK|True\n";
        let found = parse_pnp(text);
        assert_eq!(found.len(), 2);
        let bt = merge_bluetooth(&found);
        assert_eq!(bt.connected, Some(0));
        assert_eq!(bt.devices[0].name, "Bose QC45");
        assert_eq!(bt.devices[0].kind, DeviceKind::Headphones);
        // The paired-but-disconnected device is listed, after the connected one.
        assert_eq!(bt.devices[1].name, "Keychron K2");
        assert_eq!(bt.connected, Some(0));
        let empty = merge_bluetooth(&[]);
        assert_eq!(empty.connected, None);
        assert!(empty.devices.is_empty());
    }

    #[test]
    fn the_two_field_pnp_form_still_parses_as_not_connected() {
        let found = parse_pnp("Bose QC45|OK\n");
        assert_eq!(found, [("Bose QC45".to_owned(), false)]);
        let bt = merge_bluetooth(&found);
        assert_eq!(bt.devices.len(), 1);
        assert_eq!(bt.connected, None);
    }
}
