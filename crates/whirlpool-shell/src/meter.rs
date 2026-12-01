//! Peak level of the default output device, for the island's live meter.
//!
//! `IAudioMeterInformation::GetChannelsPeakValues` reports the loudest sample Windows has seen
//! on each channel of the render endpoint since the last call. The island asks for it only
//! while it is on screen, so an idle Whirlpool never touches Core Audio. The interface is
//! cached on the calling thread (the dock's UI thread) and rebuilt if Windows reports an
//! error (for example after a device change).

use std::cell::{Cell, RefCell};

use windows::Win32::{
    Media::Audio::{
        Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
        eRender,
    },
    System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
};

thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
    static METER: RefCell<Option<Meter>> = const { RefCell::new(None) };
}

/// The meter and its reusable sample buffer (one slot per device channel).
struct Meter {
    interface: IAudioMeterInformation,
    samples: Vec<f32>,
}

/// The cached meter, creating it on first use. `None` when Windows refuses.
fn sample() -> Option<[f32; 4]> {
    METER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            // SAFETY: COM calls on objects created here.
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
                let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
                let interface: IAudioMeterInformation = device.Activate(CLSCTX_ALL, None).ok()?;
                let channels = interface
                    .GetMeteringChannelCount()
                    .map(|n| n as usize)
                    .unwrap_or(0);
                *slot = Some(Meter {
                    interface,
                    samples: vec![0.0; channels.max(1)],
                });
            }
        }
        let meter = slot.as_mut()?;
        // SAFETY: Plain call on a live interface owned by this thread; the buffer is sized
        // to the channel count the device reported.
        match unsafe { meter.interface.GetChannelsPeakValues(&mut meter.samples) } {
            Ok(()) => Some(spread(&meter.samples)),
            Err(_) => {
                // The device may have been replaced or unplugged: drop it and let the next
                // call rebuild from scratch.
                *slot = None;
                None
            }
        }
    })
}

/// Four bars from the per-channel peaks, each the loudest of its slice of the channels.
fn spread(channels: &[f32]) -> [f32; 4] {
    if channels.len() <= 1 {
        return [channels.first().copied().unwrap_or(0.0); 4];
    }
    let mut out = [0.0f32; 4];
    for (index, slot) in out.iter_mut().enumerate() {
        let start = index * channels.len() / 4;
        let end = ((index + 1) * channels.len() / 4).max(start + 1);
        *slot = channels[start..end.min(channels.len())]
            .iter()
            .copied()
            .fold(0.0, f32::max)
            .clamp(0.0, 1.0);
    }
    out
}

/// Peak of the default render endpoint right now, one value per bar, 0.0 to 1.0.
///
/// `None` when the device cannot be read; callers treat that as silence and the meter just
/// stops moving, which is the same thing an idle output looks like.
#[must_use]
pub fn output_peaks() -> Option<[f32; 4]> {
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
    sample()
}
