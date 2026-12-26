//! The network, the sound and the battery. The Windows taskbar shows them, and with the Kavra bar it is away.
use crate::{lock, news, shell, KAVRA};
use std::sync::atomic::Ordering::Relaxed;
use std::thread::park_timeout;
use std::time::Duration;
use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tray {
    /// From 0 to 4 bars. A cable is always 4.
    pub net: Option<u8>,
    /// How loud, and 0 when it is muted. Nothing without a speaker.
    pub sound: Option<u8>,
    /// How full, and whether it is plugged in. Only a laptop has it.
    pub battery: Option<(u8, bool)>,
}

fn net() -> Option<u8> {
    let line = NetworkInformation::GetInternetConnectionProfile().ok()?;
    match line.GetSignalBars().and_then(|bars| bars.Value()) {
        Ok(bars) => Some(bars.min(4)),
        Err(_) => Some(4),
    }
}

fn sound() -> Option<u8> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let volume: IAudioEndpointVolume = all.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        if volume.GetMute().ok()?.as_bool() {
            return Some(0);
        }
        Some((volume.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u8)
    }
}

/// A laptop without its cable. Kavra does less then.
pub fn saving() -> bool {
    KAVRA.saving.load(Relaxed)
}

/// What the check script wants a computer without a battery to believe: "37" or "80+" when it is plugged in.
fn battery() -> Option<(u8, bool)> {
    match std::env::var("KAVRA_BATTERY") {
        Ok(text) => Some((text.trim_end_matches('+').parse().ok()?, text.ends_with('+'))),
        _ => shell::battery(),
    }
}

/// Looks every few seconds, and rarely while the bar is not there.
pub fn watch() {
    shell::com();
    loop {
        let battery = battery();
        let saving = battery.is_some_and(|(_, plugged)| !plugged);
        KAVRA.saving.store(saving, Relaxed);
        let shown = lock(&KAVRA.settings).taskbar && lock(&KAVRA.settings).tray && !KAVRA.full.load(Relaxed);
        if shown {
            let next = Tray { net: net(), sound: sound(), battery };
            if std::mem::replace(&mut *lock(&KAVRA.tray), next) != next {
                news();
            }
        }
        park_timeout(Duration::from_secs(if !shown { 30 } else if saving { 10 } else { 4 }));
    }
}
