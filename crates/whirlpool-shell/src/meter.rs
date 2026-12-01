//! Peak level of the default output device, for the island's live meter.
//!
//! `IAudioMeterInformation::GetPeakValue` reports the loudest sample Windows has seen on the
//! render endpoint since the last call. The island asks for it only while it is expanded, so an
//! idle Whirlpool never touches Core Audio. The interface is cached on the calling thread (the
//! dock's UI thread) and rebuilt if Windows reports an error (for example after a device
//! change), or dropped on the next call after a failure.

use std::cell::{Cell, RefCell};

use windows::Win32::{
    Media::Audio::{
        IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    },
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
    static METER: RefCell<Option<IAudioMeterInformation>> = const { RefCell::new(None) };
}

/// The cached meter, creating it on first use. `None` when Windows refuses.
fn output_peak_cached() -> Option<f32> {
    METER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            // SAFETY: COM calls on objects created here.
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let meter: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).ok()?;
                *slot = Some(meter);
            }
        }
        let meter = slot.as_ref()?;
        // SAFETY: Plain call on a live interface owned by this thread.
        match unsafe { meter.GetPeakValue() } {
            Ok(peak) => Some(peak.clamp(0.0, 1.0)),
            Err(_) => {
                // The device may have been replaced or unplugged: drop it and let the next
                // call rebuild from scratch.
                *slot = None;
                None
            }
        }
    })
}

/// Peak of the default render endpoint right now, 0.0 to 1.0.
///
/// `None` when the device cannot be read; callers treat that as silence and the meter just
/// stops moving, which is the same thing an idle output looks like.
#[must_use]
pub fn output_peak() -> Option<f32> {
    // SAFETY: COM is initialised once per thread and then stays up for the thread's life.
    // A thread that is already an apartment (returns S_FALSE or RPC_E_CHANGED_MODE) is left alone;
    // every call below is legal on either apartment.
    unsafe {
        COM_READY.with(|ready| {
            if !ready.get() {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                ready.set(true);
            }
        });
    }
    output_peak_cached()
}
