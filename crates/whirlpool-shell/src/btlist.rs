//! Bluetooth devices Windows has paired or connected, through the Win32 Bluetooth API.
//!
//! No subprocess and no inquiry scan (`fIssueInquiry` is off, so it returns at once); what comes
//! back is hardware that really is paired with, or connected to, this PC.

use std::mem::size_of;

use whirlpool_core::netinfo::{self, Bluetooth};
use windows::Win32::{
    Devices::Bluetooth::{
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS, BluetoothFindDeviceClose,
        BluetoothFindFirstDevice, BluetoothFindNextDevice,
    },
    Foundation::HANDLE,
};

/// Raw entries: every remembered or connected device of every local radio.
#[must_use]
pub fn entries() -> Vec<netinfo::BtEntry> {
    let mut out = Vec::new();
    let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: true.into(),
        fReturnRemembered: true.into(),
        fReturnUnknown: false.into(),
        fReturnConnected: true.into(),
        fIssueInquiry: false.into(),
        cTimeoutMultiplier: 0,
        hRadio: HANDLE::default(),
    };
    let mut info = BLUETOOTH_DEVICE_INFO {
        dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `params` and `info` are correctly sized and outlive the calls; the find handle is
    // closed once.
    unsafe {
        if let Ok(find) = BluetoothFindFirstDevice(&params, &mut info) {
            loop {
                let len = info.szName.iter().position(|&c| c == 0).unwrap_or(0);
                out.push(netinfo::BtEntry {
                    name: String::from_utf16_lossy(&info.szName[..len]),
                    connected: info.fConnected.as_bool(),
                    remembered: info.fRemembered.as_bool(),
                    battery: None,
                });
                if BluetoothFindNextDevice(find, &mut info).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(find);
        }
    }
    out
}

/// The list quick settings shows: real devices only, the connected ones first.
#[must_use]
pub fn read() -> Bluetooth {
    netinfo::merge_bluetooth(&entries())
}
