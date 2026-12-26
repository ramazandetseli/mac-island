//! The speakers, and how loud each app is.
use crate::shell;
use crate::words::l;
use std::ffi::c_void;
use windows::core::{Interface, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eMultimedia, eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL, STGM_READ};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    /// What the app is called in the lists of the bar, or nothing for the sounds of Windows.
    pub key: String,
    pub name: String,
    pub open: String,
    pub level: u8,
    pub mute: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    /// Every output: its id, its name, and whether it is the one in use.
    pub outs: Vec<(String, String, bool)>,
    pub level: u8,
    pub mute: bool,
    pub apps: Vec<Voice>,
}

fn all() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn out() -> windows::core::Result<IMMDevice> {
    unsafe { all()?.GetDefaultAudioEndpoint(eRender, eMultimedia) }
}

/// The volume of the speaker in use.
pub fn speaker() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe { out()?.Activate(CLSCTX_ALL, None) }
}

fn share(value: f32) -> u8 {
    (value * 100.0).round().clamp(0.0, 100.0) as u8
}

/// Every app that has made a sound, with everything it plays.
fn voices() -> windows::core::Result<Vec<(Voice, Vec<ISimpleAudioVolume>)>> {
    let mut result: Vec<(Voice, Vec<ISimpleAudioVolume>)> = Vec::new();
    unsafe {
        let manager: IAudioSessionManager2 = out()?.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for at in 0..sessions.GetCount()? {
            let Ok(session) = sessions.GetSession(at).and_then(|one| one.cast::<IAudioSessionControl2>()) else { continue };
            if session.GetState().is_ok_and(|state| state == AudioSessionStateExpired) {
                continue;
            }
            let volume: ISimpleAudioVolume = session.cast()?;
            let (key, name, open) = if session.IsSystemSoundsSession().0 == 0 {
                (String::new(), l("Sounds of Windows", "Windows sesleri").to_string(), String::new())
            } else {
                let Some((key, open)) = session.GetProcessId().ok().and_then(shell::of) else { continue };
                let known = crate::lock(&crate::KAVRA.apps).iter().find(|app| app.key == key).map(|app| app.name.clone());
                let known = known.or_else(|| crate::lock(&crate::KAVRA.known).iter().find(|pin| pin.key == key).map(|pin| pin.name.clone()));
                let file = open.rsplit(['\\', '!']).next().unwrap_or("").trim_end_matches(".exe").to_string();
                (key, known.unwrap_or(file), open)
            };
            let voice = Voice { key, name, open, level: share(volume.GetMasterVolume()?), mute: volume.GetMute()?.as_bool() };
            match result.iter_mut().find(|(old, _)| old.key == voice.key) {
                Some((_, all)) => all.push(volume),
                None => result.push((voice, vec![volume])),
            }
        }
    }
    result.sort_by_key(|(voice, _)| (voice.key.is_empty(), voice.name.to_lowercase()));
    Ok(result)
}

pub fn look() -> Option<Sound> {
    unsafe {
        let speaker = speaker().ok()?;
        let used = out().and_then(|out| out.GetId()).map(shell::taken).unwrap_or_default();
        let list = all().and_then(|all| all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)).ok()?;
        let outs = (0..list.GetCount().unwrap_or(0)).filter_map(|at| {
            let one = list.Item(at).ok()?;
            let id = shell::taken(one.GetId().ok()?);
            let name = one.OpenPropertyStore(STGM_READ).and_then(|store| store.GetValue(&PKEY_Device_FriendlyName)).ok()?.to_string();
            Some((id.clone(), name, id == used))
        });
        Some(Sound { outs: outs.collect(), level: share(speaker.GetMasterVolumeLevelScalar().ok()?), mute: speaker.GetMute().ok()?.as_bool(), apps: voices().unwrap_or_default().into_iter().map(|(voice, _)| voice).collect() })
    }
}

/// How loud: the speaker, or one app by its key.
pub fn set(app: Option<&str>, level: u8) {
    let value = f32::from(level.min(100)) / 100.0;
    unsafe {
        match app {
            None => {
                if let Ok(speaker) = speaker() {
                    let _ = speaker.SetMasterVolumeLevelScalar(value, std::ptr::null());
                    let _ = speaker.SetMute(level == 0, std::ptr::null());
                }
            }
            Some(key) => {
                for volume in voices().unwrap_or_default().into_iter().filter(|(voice, _)| voice.key == key).flat_map(|(_, all)| all) {
                    let _ = volume.SetMasterVolume(value, std::ptr::null());
                    let _ = volume.SetMute(level == 0, std::ptr::null());
                }
            }
        }
    }
}

pub fn mute(app: Option<&str>, on: bool) {
    unsafe {
        match app {
            None => {
                if let Ok(speaker) = speaker() {
                    let _ = speaker.SetMute(on, std::ptr::null());
                }
            }
            Some(key) => {
                for volume in voices().unwrap_or_default().into_iter().filter(|(voice, _)| voice.key == key).flat_map(|(_, all)| all) {
                    let _ = volume.SetMute(on, std::ptr::null());
                }
            }
        }
    }
}

/// Sends the sound to another output. Windows has no public way for this, so it is asked the way its own settings do it.
pub fn send(id: &str) -> bool {
    const MAKER: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const RULES: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// Three methods that every object has, and ten before this one.
    const PLACE: usize = 13;
    let id = HSTRING::from(id);
    unsafe {
        let Ok(maker) = CoCreateInstance::<_, windows::core::IUnknown>(&MAKER, None, CLSCTX_ALL) else { return false };
        let mut raw = std::ptr::null_mut::<c_void>();
        if maker.query(&RULES, &mut raw).is_err() || raw.is_null() {
            return false;
        }
        // Gives the object back at the end.
        let _rules = windows::core::IUnknown::from_raw(raw);
        let table = *(raw as *const *const *const c_void);
        let set: unsafe extern "system" fn(*mut c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*table.add(PLACE));
        [eConsole.0, eMultimedia.0].iter().all(|role| set(raw, PCWSTR(id.as_ptr()), *role).is_ok())
    }
}
