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

