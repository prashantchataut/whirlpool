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

/// Splits `key : value` at the first colon that has whitespace (or the end of the line) after
/// it, so a value that itself holds colons, such as a MAC address, survives. netsh pads the key
/// with spaces; localized builds and CRLF output are handled by trimming both sides.
fn key_value(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_end_matches(['\r', '\n']);
    let bytes = line.as_bytes();
    let at = (0..bytes.len()).find(|&i| {
        bytes[i] == b':' && bytes.get(i + 1).is_none_or(|c| c.is_ascii_whitespace())
            // A key is never empty and never starts after the value (`aa:bb:cc` has no space).
            && i > 0
    })?;
    Some((line[..at].trim(), line[at + 1..].trim()))
}

fn percent(text: &str) -> u8 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<u16>().map_or(0, |v| v.min(100) as u8)
}

/// One adapter of `netsh wlan show interfaces`.
#[derive(Default)]
struct Adapter {
    ssid: Option<String>,
    signal: u8,
    /// `Some(true)` for a state that reads as connected, `Some(false)` for any other state.
    connected: Option<bool>,
}

impl Adapter {
    /// The SSID when this adapter really is on a network. A virtual adapter (Wi-Fi Direct) has
    /// no SSID line value; a down adapter reads `disconnected` / `disconnecting` / `associating`.
    /// An unreadable (localized) state falls back to the signal: a network with 0% is not live.
    fn live(&self) -> Option<(String, u8)> {
        let ssid = self.ssid.as_ref()?;
        let up = match self.connected {
            Some(state) => state,
            None => self.signal > 0,
        };
        up.then(|| (ssid.clone(), self.signal))
    }
}

/// Whether a `State` value names a connected adapter in any language that keeps the English
/// word (Windows 11 prints `connected`; every other state contains `disconnect`, `associat`,
/// `authenticat`, `discover`, `not ready` or `ad hoc`). A localized state is judged by signal.
fn state_connected(value: &str) -> Option<bool> {
    let v = value.trim().to_ascii_lowercase();
    if v.is_empty() {
        return None;
    }
    if v.contains("disconnect") || v.contains("associat") || v.contains("authenticat") {
        return Some(false);
    }
    if v.contains("not ready") || v.contains("discover") || v.contains("hosted network") {
        return Some(false);
    }
    v.contains("connected").then_some(true)
}

/// `netsh wlan show interfaces`: the SSID and signal of the connected adapter.
///
/// The output has one block per adapter, and the first one is not always the real radio (a
/// Wi-Fi Direct virtual adapter often leads). Every block is read; the first one with a
/// non-empty `SSID` that is connected (or, when the state is localized, has signal) wins.
/// `BSSID` lines are not mistaken for `SSID` ones: the key must be exactly `SSID`.
pub fn parse_interfaces(text: &str) -> Option<(String, u8)> {
    let mut adapters: Vec<Adapter> = vec![Adapter::default()];
    for line in text.lines() {
        let Some((key, value)) = key_value(line) else {
            continue;
        };
        let lower = key.to_ascii_lowercase();
        // A new adapter block starts at its `Name` (`Interface name` on some builds).
        if lower == "name" || lower == "interface name" {
            let last = adapters.last().expect("seeded with one block");
            if last.ssid.is_some() || last.connected.is_some() || last.signal > 0 {
                adapters.push(Adapter::default());
            }
            continue;
        }
        let current = adapters.last_mut().expect("seeded with one block");
        match lower.as_str() {
            "ssid" => {
                if !value.is_empty() && current.ssid.is_none() {
                    current.ssid = Some(value.to_owned());
                }
            }
            "state" => current.connected = state_connected(value),
            "signal" => current.signal = percent(value),
            _ => {}
        }
    }
    adapters.iter().find_map(Adapter::live)
}

/// `Get-NetConnectionProfile` / `netsh wlan show interfaces | findstr SSID` fallback: the
/// first non-empty line that is not a `BSSID` row is the network name.
pub fn parse_profile_name(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .find_map(|line| match key_value(line) {
            Some((key, value)) if key.eq_ignore_ascii_case("ssid") => {
                (!value.is_empty()).then(|| value.to_owned())
            }
            Some(_) => None,
            None => Some(line.to_owned()),
        })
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

/// Everything the panel shows about Wi-Fi and Bluetooth, kept by a background poll so opening
/// quick settings never waits for a scan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetSnapshot {
    pub wifi: Wifi,
    pub bluetooth: Bluetooth,
    /// Seconds since the Unix epoch when this was read; 0 for "never".
    pub read_at: u64,
}

/// How a poll fills `wifi`: the strongest evidence of a connection first. `from_interfaces` is
/// the parsed `netsh wlan show interfaces`; `from_profile` the PowerShell / `findstr` fallback
/// used only when the first found nothing (localized Windows, odd adapter ordering).
pub fn connected_ssid(
    from_interfaces: Option<(String, u8)>,
    from_profile: Option<String>,
) -> Option<(String, u8)> {
    from_interfaces.or_else(|| from_profile.map(|ssid| (ssid, 1)))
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

    /// A Wi-Fi Direct virtual adapter leads; the real radio is second.
    const MULTI: &str = "\
There are 2 interfaces on the system:

    Name                   : Local Area Connection* 10
    Description            : Microsoft Wi-Fi Direct Virtual Adapter #2
    GUID                   : 11111111-2222-3333-4444-555555555555
    Physical address       : 02:00:00:00:00:01
    State                  : disconnected
    Radio status           : Hardware On
                             Software On

    Name                   : Wi-Fi
    Description            : Intel(R) Wi-Fi 6E AX211 160MHz
    GUID                   : 66666666-7777-8888-9999-000000000000
    Physical address       : aa:bb:cc:dd:ee:ff
    State                  : connected
    SSID                   : Home Net: 5G
    BSSID                  : 12:34:56:78:9a:bc
    Network type           : Infrastructure
    Radio type             : 802.11ax
    Authentication         : WPA3-Personal
    Signal                 : 94%
    Profile                : Home Net: 5G
";

    #[test]
    fn finds_the_real_adapter_when_a_virtual_one_comes_first() {
        assert_eq!(
            parse_interfaces(MULTI),
            Some(("Home Net: 5G".to_owned(), 94))
        );
    }

    #[test]
    fn crlf_line_endings_are_read() {
        let crlf = MULTI.replace('\n', "\r\n");
        assert_eq!(
            parse_interfaces(&crlf),
            Some(("Home Net: 5G".to_owned(), 94))
        );
        let one = INTERFACES.replace('\n', "\r\n");
        assert_eq!(parse_interfaces(&one), Some(("Cafe_Guest".to_owned(), 81)));
    }

    #[test]
    fn windows_11_format_with_a_band_and_channel_is_read() {
        let text = "\
There is 1 interface on the system:

    Name                   : Wi-Fi
    Description            : Realtek 8852BE Wireless LAN WiFi 6 PCI-E NIC
    GUID                   : 0a0a0a0a-0b0b-0c0c-0d0d-0e0e0e0e0e0e
    Physical address       : 00:11:22:33:44:55
    Interface type         : Primary
    State                  : connected
    SSID                   : Studio
    AP BSSID               : 99:88:77:66:55:44
    Band                   : 5 GHz
    Channel                : 44
    Network type           : Infrastructure
    Signal                 : 71%
    Rx rate (Mbps)         : 866.7
";
        assert_eq!(parse_interfaces(text), Some(("Studio".to_owned(), 71)));
    }

    #[test]
    fn a_bssid_line_is_never_taken_for_the_ssid() {
        let text = "    Name : Wi-Fi\n    State : connected\n    BSSID : aa:bb:cc:dd:ee:ff\n    Signal : 50%\n";
        assert_eq!(parse_interfaces(text), None);
    }

    #[test]
    fn spacing_and_case_of_the_state_do_not_matter() {
        let text = "Name:  Wi-Fi\n  STATE   :   Connected \n  ssid : Odd\n  signal : 40%\n";
        // No ` : ` padding on the first line, mixed case, uneven spaces.
        assert_eq!(parse_interfaces(text), Some(("Odd".to_owned(), 40)));
    }

    #[test]
    fn a_localized_state_is_judged_by_the_signal() {
        let up = "    Name : Wi-Fi\n    State : verbunden\n    SSID : Heim\n    Signal : 88%\n";
        assert_eq!(parse_interfaces(up), Some(("Heim".to_owned(), 88)));
        let down = "    Name : Wi-Fi\n    State : getrennt\n    SSID : Heim\n    Signal : 0%\n";
        assert_eq!(parse_interfaces(down), None);
    }

    #[test]
    fn disconnected_and_associating_adapters_are_not_connected() {
        for state in [
            "disconnected",
            "disconnecting",
            "associating",
            "authenticating",
        ] {
            let text = format!(
                "    Name : Wi-Fi\n    State : {state}\n    SSID : Stale\n    Signal : 60%\n"
            );
            assert_eq!(parse_interfaces(&text), None, "{state}");
        }
    }

    #[test]
    fn the_profile_fallback_names_the_network() {
        assert_eq!(
            parse_profile_name("Home Net\r\n"),
            Some("Home Net".to_owned())
        );
        assert_eq!(
            parse_profile_name("    SSID                   : Studio\n"),
            Some("Studio".to_owned())
        );
        assert_eq!(parse_profile_name("    BSSID : aa:bb:cc:dd:ee:ff\n"), None);
        assert_eq!(parse_profile_name("\n  \n"), None);
        assert_eq!(
            connected_ssid(None, Some("Studio".into())),
            Some(("Studio".to_owned(), 1))
        );
        assert_eq!(
            connected_ssid(Some(("A".into(), 50)), Some("B".into())),
            Some(("A".to_owned(), 50))
        );
    }

    #[test]
    fn the_connected_network_leads_the_list_even_when_the_scan_is_empty() {
        let wifi = merge_wifi(parse_interfaces(MULTI), Vec::new(), &[]);
        assert_eq!(wifi.connected, Some(0));
        assert_eq!(wifi.networks[0].ssid, "Home Net: 5G");
        assert!(wifi.networks[0].saved);
        // And when the scan finds it among others, it is not listed twice.
        let scanned = parse_networks(NETWORKS);
        let wifi = merge_wifi(
            Some(("Neighbour".into(), 40)),
            scanned,
            &["Cafe_Guest".into()],
        );
        assert_eq!(wifi.networks[0].ssid, "Neighbour");
        assert_eq!(
            wifi.networks
                .iter()
                .filter(|n| n.ssid == "Neighbour")
                .count(),
            1
        );
        assert!(
            wifi.networks
                .iter()
                .any(|n| n.ssid == "Cafe_Guest" && n.saved)
        );
    }
}
