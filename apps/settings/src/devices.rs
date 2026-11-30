//! What the quick settings panel's inline pickers list: the Wi-Fi networks in range and the
//! paired Bluetooth devices. All of it runs on a worker thread; every call blocks until the
//! Windows API answers.
//!
//! Limits, stated plainly: a secured network Windows has no saved profile for cannot be joined
//! from here (it needs a password, which the panel does not ask for), and Windows has no public
//! call that disconnects a paired Bluetooth device, so a connected device is only shown.

use windows::{
    Devices::{
        Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice},
        Enumeration::DeviceInformation,
        WiFi::{WiFiAccessStatus, WiFiAdapter, WiFiConnectionStatus, WiFiReconnectionKind},
    },
    Networking::Connectivity::{NetworkAuthenticationType, NetworkInformation},
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    core::{HSTRING, Result},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    /// Signal steps, 0 to 4.
    pub bars: u8,
    pub secure: bool,
    pub connected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

/// `WHIRLPOOL_DEMO_DEVICES=1` replaces the lists with sample data so the inline pages can be
/// photographed on a machine with no radios (the CI runner). Never set in normal use.
fn demo() -> bool {
    std::env::var_os("WHIRLPOOL_DEMO_DEVICES").is_some()
}

fn demo_networks() -> Vec<Network> {
    [
        ("Sakura_5G", 4, true, true),
        ("Home_Ultra_5G", 3, true, false),
        ("Office_Fiber", 3, true, false),
        ("Cafe_Guest", 2, false, false),
    ]
    .into_iter()
    .map(|(ssid, bars, secure, connected)| Network {
        ssid: ssid.to_string(),
        bars,
        secure,
        connected,
    })
    .collect()
}

fn demo_devices() -> Vec<Device> {
    [
        ("AirPods Pro", true),
        ("Sony WH-1000XM5", false),
        ("Keychron K2", false),
    ]
    .into_iter()
    .map(|(name, connected)| Device {
        id: name.to_string(),
        name: name.to_string(),
        connected,
    })
    .collect()
}

fn init_com() {
    // SAFETY: Plain COM initialization of this worker thread; a repeat call or a different
    // apartment already in place is reported and ignored.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn adapter() -> Result<Option<WiFiAdapter>> {
    if WiFiAdapter::RequestAccessAsync()?.join()? != WiFiAccessStatus::Allowed {
        return Ok(None);
    }
    let adapters = WiFiAdapter::FindAllAdaptersAsync()?.join()?;
    if adapters.Size()? == 0 {
        return Ok(None);
    }
    Ok(Some(adapters.GetAt(0)?))
}

fn current_ssid() -> Option<String> {
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    if !profile.IsWlanConnectionProfile().ok()? {
        return None;
    }
    let details = profile.WlanConnectionProfileDetails().ok()?;
    Some(details.GetConnectedSsid().ok()?.to_string())
}

/// The networks in range, the connected one first, then by signal.
pub fn networks() -> Vec<Network> {
    if demo() {
        return demo_networks();
    }
    init_com();
    scan().unwrap_or_default()
}

fn scan() -> Result<Vec<Network>> {
    let Some(adapter) = adapter()? else {
        return Ok(Vec::new());
    };
    let _ = adapter.ScanAsync()?.join();
    let current = current_ssid();
    let mut out: Vec<Network> = Vec::new();
    for network in &adapter.NetworkReport()?.AvailableNetworks()? {
        let ssid = network.Ssid()?.to_string();
        if ssid.is_empty() || out.iter().any(|known| known.ssid == ssid) {
            continue;
        }
        let secure = network
            .SecuritySettings()
            .and_then(|settings| settings.NetworkAuthenticationType())
            .is_ok_and(|kind| kind != NetworkAuthenticationType::Open80211);
        out.push(Network {
            connected: current.as_deref() == Some(ssid.as_str()),
            bars: network.SignalBars().unwrap_or(0),
            secure,
            ssid,
        });
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.bars.cmp(&a.bars)));
    Ok(out)
}

/// Joins `ssid` (open, or one Windows already has a profile for). True when it connected.
pub fn connect(ssid: &str) -> bool {
    if demo() {
        return !ssid.is_empty();
    }
    init_com();
    let run = || -> Result<bool> {
        let Some(adapter) = adapter()? else {
            return Ok(false);
        };
        let _ = adapter.ScanAsync()?.join();
        for network in &adapter.NetworkReport()?.AvailableNetworks()? {
            if network.Ssid()?.to_string() == ssid {
                let result = adapter
                    .ConnectAsync(&network, WiFiReconnectionKind::Automatic)?
                    .join()?;
                return Ok(result.ConnectionStatus()? == WiFiConnectionStatus::Success);
            }
        }
        Ok(false)
    };
    run().unwrap_or(false)
}

/// The paired Bluetooth devices, connected ones first.
pub fn devices() -> Vec<Device> {
    if demo() {
        return demo_devices();
    }
    init_com();
    paired().unwrap_or_default()
}

fn paired() -> Result<Vec<Device>> {
    let selector = BluetoothDevice::GetDeviceSelectorFromPairingState(true)?;
    let found = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.join()?;
    let mut out = Vec::new();
    for info in &found {
        let id = info.Id()?;
        let name = info.Name()?.to_string();
        if name.is_empty() {
            continue;
        }
        let connected = BluetoothDevice::FromIdAsync(&id)
            .and_then(|op| op.join())
            .and_then(|device| device.ConnectionStatus())
            .is_ok_and(|status| status == BluetoothConnectionStatus::Connected);
        out.push(Device {
            id: id.to_string(),
            name,
            connected,
        });
    }
    out.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// Asks Windows to reach a paired device by reading its services, which makes it connect when
/// it is in range. Best effort: returns whether it is connected afterwards.
pub fn wake(id: &str) -> bool {
    if demo() {
        return !id.is_empty();
    }
    init_com();
    let run = || -> Result<bool> {
        let device = BluetoothDevice::FromIdAsync(&HSTRING::from(id))?.join()?;
        let _ = device
            .GetRfcommServicesWithCacheModeAsync(BluetoothCacheMode::Uncached)
            .and_then(|op| op.join());
        Ok(device.ConnectionStatus()? == BluetoothConnectionStatus::Connected)
    };
    run().unwrap_or(false)
}
