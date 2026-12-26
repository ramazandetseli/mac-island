//! Wireless networks through Windows' own service. Some editions of Windows come without it, so it is looked for only when needed.
use crate::config::note;
use crate::words::l;
use kavra_core::air::{profile, tidy, Air, Lock};
use std::ffi::c_void;
use std::time::Duration;
use windows::core::{s, w, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::*;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum View {
    #[default]
    Asking,
    /// No wireless card, or its service does not run.
    Without,
    /// Windows keeps the list to itself until apps may know the location.
    Hidden,
    Off,
    On(Vec<Air>),
}

type Free = unsafe extern "system" fn(*const c_void);

struct Radio {
    all: windows::Win32::Foundation::HMODULE,
    line: HANDLE,
    card: GUID,
}

macro_rules! call {
    ($radio:expr, $name:literal, ($($kind:ty),*), $($value:expr),*) => {
        match GetProcAddress($radio, s!($name)) {
            Some(found) => std::mem::transmute::<_, unsafe extern "system" fn($($kind),*) -> u32>(found)($($value),*),
            None => 127,
        }
    };
}

const NONE: *const c_void = std::ptr::null();

impl Radio {
    fn open() -> Option<Radio> {
        unsafe {
            let all = LoadLibraryExW(w!("wlanapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let (mut version, mut line) = (0u32, HANDLE::default());
            if call!(all, "WlanOpenHandle", (u32, *const c_void, *mut u32, *mut HANDLE), 2, NONE, &mut version, &mut line) != 0 {
                return None;
            }
            let mut radio = Radio { all, line, card: GUID::zeroed() };
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            let done = call!(all, "WlanEnumInterfaces", (HANDLE, *const c_void, *mut *mut WLAN_INTERFACE_INFO_LIST), line, NONE, &mut list);
            if done != 0 || list.is_null() {
                return None;
            }
            let found = ((*list).dwNumberOfItems > 0).then(|| (*list).InterfaceInfo[0].InterfaceGuid);
            radio.free(list as *const c_void);
            radio.card = found?;
            Some(radio)
        }
    }

    fn free(&self, what: *const c_void) {
        unsafe {
            if let Some(found) = GetProcAddress(self.all, s!("WlanFreeMemory")) {
                std::mem::transmute::<_, Free>(found)(what);
            }
        }
    }

    fn ask<T: Copy>(&self, what: WLAN_INTF_OPCODE) -> Option<T> {
        unsafe {
            let (mut size, mut data) = (0u32, std::ptr::null_mut::<c_void>());
            let done = call!(self.all, "WlanQueryInterface", (HANDLE, *const GUID, WLAN_INTF_OPCODE, *const c_void, *mut u32, *mut *mut c_void, *mut c_void), self.line, &self.card, what, NONE, &mut size, &mut data, std::ptr::null_mut());
            if done != 0 || data.is_null() {
                return None;
            }
            let value = (size as usize >= std::mem::size_of::<T>()).then(|| std::ptr::read_unaligned(data as *const T));
            self.free(data);
            value
        }
    }

    fn off(&self) -> bool {
        self.ask::<WLAN_RADIO_STATE>(wlan_intf_opcode_radio_state).is_some_and(|state| state.PhyRadioState.iter().take(state.dwNumberOfPhys as usize).all(|one| one.dot11SoftwareRadioState == dot11_radio_state_off || one.dot11HardwareRadioState == dot11_radio_state_off))
    }

    /// The network in use, when the line is ready.
    fn now(&self) -> Option<Vec<u8>> {
        let now = self.ask::<WLAN_CONNECTION_ATTRIBUTES>(wlan_intf_opcode_current_connection)?;
        (now.isState == wlan_interface_state_connected).then(|| name(&now.wlanAssociationAttributes.dot11Ssid))
    }

    fn list(&self) -> Result<Vec<Air>, u32> {
        unsafe {
            let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
            let done = call!(self.all, "WlanGetAvailableNetworkList", (HANDLE, *const GUID, u32, *const c_void, *mut *mut WLAN_AVAILABLE_NETWORK_LIST), self.line, &self.card, 0, NONE, &mut list);
            if done != 0 || list.is_null() {
                return Err(done);
            }
            let first = std::ptr::addr_of!((*list).Network) as *const WLAN_AVAILABLE_NETWORK;
            let all = (0..(*list).dwNumberOfItems as usize).map(|at| {
                let one = std::ptr::read_unaligned(first.add(at));
                Air {
                    ssid: name(&one.dot11Ssid),
                    profile: (one.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0).then(|| String::from_utf16_lossy(&one.strProfileName).split('\0').next().unwrap_or("").to_string()),
                    signal: one.wlanSignalQuality,
                    lock: match one.dot11DefaultAuthAlgorithm {
                        DOT11_AUTH_ALGO_80211_OPEN if one.bSecurityEnabled.as_bool() => Lock::Other,
                        DOT11_AUTH_ALGO_80211_OPEN => Lock::Open,
                        DOT11_AUTH_ALGO_OWE => Lock::Veiled,
                        DOT11_AUTH_ALGO_WPA_PSK => Lock::Wpa,
                        DOT11_AUTH_ALGO_RSNA_PSK => Lock::Wpa2,
                        DOT11_AUTH_ALGO_WPA3_SAE => Lock::Wpa3,
                        _ => Lock::Other,
                    },
                    on: one.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                }
            });
            let all = tidy(all.collect());
            self.free(list as *const c_void);
            Ok(all)
        }
    }

    fn connect(&self, profile: &str) -> u32 {
        let name = HSTRING::from(profile);
        let wish = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() };
        unsafe { call!(self.all, "WlanConnect", (HANDLE, *const GUID, *const WLAN_CONNECTION_PARAMETERS, *const c_void), self.line, &self.card, &wish, NONE) }
    }

    fn keep(&self, text: &str) -> u32 {
        let text = HSTRING::from(text);
        // For everybody on this computer as Windows does it, and for this person alone where that is not allowed.
        [0u32, 2].into_iter().map(|who| unsafe {
            let mut reason = 0u32;
            call!(self.all, "WlanSetProfile", (HANDLE, *const GUID, u32, PCWSTR, PCWSTR, i32, *const c_void, *mut u32), self.line, &self.card, who, PCWSTR(text.as_ptr()), PCWSTR::null(), 0, NONE, &mut reason)
        }).find(|done| *done == 0).unwrap_or(1)
    }

    fn forget(&self, profile: &str) {
        let name = HSTRING::from(profile);
        unsafe { call!(self.all, "WlanDeleteProfile", (HANDLE, *const GUID, PCWSTR, *const c_void), self.line, &self.card, PCWSTR(name.as_ptr()), NONE) };
    }
}

impl Drop for Radio {
    fn drop(&mut self) {
        unsafe { call!(self.all, "WlanCloseHandle", (HANDLE, *const c_void), self.line, NONE) };
    }
}

fn name(ssid: &DOT11_SSID) -> Vec<u8> {
    ssid.ucSSID[..(ssid.uSSIDLength as usize).min(32)].to_vec()
}

/// The networks around. `scan` asks the card to listen again, which takes some seconds.
pub fn look(scan: bool) -> View {
    // The check script has no wireless card, so it brings its own networks.
    if let Some(all) = std::env::var("KAVRA_AIR").ok().filter(|_| std::env::var_os("KAVRA_CHECK_PORT").is_some()) {
        return View::On(tidy(all.split('|').enumerate().map(|(at, name)| Air { ssid: name.into(), profile: (at < 2).then(|| name.into()), signal: 95 - at as u32 * 17, lock: [Lock::Wpa2, Lock::Wpa2, Lock::Wpa2, Lock::Open, Lock::Other][at.min(4)], on: at == 0 }).collect()));
    }
    let Some(radio) = Radio::open() else { return View::Without };
    if radio.off() {
        return View::Off;
    }
    if scan {
        unsafe { call!(radio.all, "WlanScan", (HANDLE, *const GUID, *const c_void, *const c_void, *const c_void), radio.line, &radio.card, NONE, NONE, NONE) };
    }
    match radio.list() {
        Ok(all) => View::On(all),
        Err(5) => View::Hidden,
        Err(_) => View::On(vec![]),
    }
}

pub fn turn(on: bool) -> bool {
    let Some(radio) = Radio::open() else { return false };
    let Some(state) = radio.ask::<WLAN_RADIO_STATE>(wlan_intf_opcode_radio_state) else { return false };
    let mut good = true;
    for one in state.PhyRadioState.iter().take(state.dwNumberOfPhys as usize) {
        let next = WLAN_PHY_RADIO_STATE { dwPhyIndex: one.dwPhyIndex, dot11SoftwareRadioState: if on { dot11_radio_state_on } else { dot11_radio_state_off }, dot11HardwareRadioState: one.dot11HardwareRadioState };
        good &= unsafe { call!(radio.all, "WlanSetInterface", (HANDLE, *const GUID, WLAN_INTF_OPCODE, u32, *const c_void, *const c_void), radio.line, &radio.card, wlan_intf_opcode_radio_state, std::mem::size_of_val(&next) as u32, &next as *const _ as *const c_void, NONE) } == 0;
    }
    good
}

pub fn leave() {
    if let Some(radio) = Radio::open() {
        unsafe { call!(radio.all, "WlanDisconnect", (HANDLE, *const GUID, *const c_void), radio.line, &radio.card, NONE) };
    }
}

/// Joins a network and waits until it works. Windows keeps the password, Kavra does not.
pub fn join(air: &Air, key: &str) -> Result<(), String> {
    let fail = || l("Could not connect. Move closer and try again.", "Bağlanamadım. Yaklaşıp bir daha dene.").to_string();
    let radio = Radio::open().ok_or_else(fail)?;
    let new = air.profile.is_none();
    let name = match &air.profile {
        Some(known) => known.clone(),
        None => {
            let (name, text) = profile(air, key).ok_or_else(|| l("This password is too short.", "Bu şifre çok kısa.").to_string())?;
            if radio.keep(&text) != 0 {
                return Err(fail());
            }
            name
        }
    };
    let done = radio.connect(&name);
    if done == 0 {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(400));
            if radio.now().is_some_and(|now| now == air.ssid) {
                return Ok(());
            }
        }
    }
    note(&format!("wifi: no connection ({done})"));
    if new {
        // A wrong password must not stay behind, or Windows would go on trying it.
        radio.forget(&name);
        if !key.is_empty() {
            return Err(l("That did not work. Is the password right?", "Olmadı. Şifre doğru mu?").into());
        }
    }
    Err(fail())
}
