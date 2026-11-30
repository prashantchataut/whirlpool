//! Built-in display brightness through the video driver (no subprocess, no WMI).
//!
//! `IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS` on `\\.\LCD` works for the laptop panel. External monitors
//! have no such device and are left alone: the call simply fails and nothing changes.

use std::{ffi::c_void, mem::size_of};

use windows::{
    Win32::{
        Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE},
        Storage::FileSystem::{
            CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        },
        System::IO::DeviceIoControl,
    },
    core::w,
};

/// `CTL_CODE(FILE_DEVICE_VIDEO, 0x126, METHOD_BUFFERED, FILE_ANY_ACCESS)`.
const IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: u32 = 0x0023_0498;
/// Apply on both AC and battery.
const POLICY_AC_AND_DC: u8 = 3;

#[repr(C)]
struct DisplayBrightness {
    policy: u8,
    ac: u8,
    dc: u8,
}

/// Sets the laptop panel to `percent` (0 to 100). Returns whether the driver accepted it.
pub fn set(percent: u8) -> bool {
    let level = percent.min(100);
    let request = DisplayBrightness {
        policy: POLICY_AC_AND_DC,
        ac: level,
        dc: level,
    };
    // SAFETY: Opens the panel device, sends a correctly sized buffer and closes the handle.
    unsafe {
        let Ok(device) = CreateFileW(
            w!("\\\\.\\LCD"),
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        ) else {
            return false;
        };
        let mut returned = 0u32;
        let ok = DeviceIoControl(
            device,
            IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            Some((&raw const request).cast::<c_void>()),
            size_of::<DisplayBrightness>() as u32,
            None,
            0,
            Some(&mut returned),
            None,
        )
        .is_ok();
        let _ = CloseHandle(device);
        ok
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_control_code_is_the_documented_one() {
        // FILE_DEVICE_VIDEO (0x23) << 16 | function 0x126 << 2.
        assert_eq!(
            super::IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
            (0x23 << 16) | (0x126 << 2)
        );
    }
}
