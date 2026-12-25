//! The Windows taskbar, and the room Kavra Bar keeps for itself. Whatever happens to Kavra, the taskbar comes back.
use crate::config::folder;
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Shell::{SHAppBarMessage, ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowRect, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOWNA};

fn about(window: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: window, ..Default::default() }
}

fn first() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok() }
}

fn bars() -> Vec<HWND> {
    let mut all: Vec<HWND> = first().into_iter().collect();
    let mut after = None;
    while let Ok(next) = unsafe { FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) } {
        if next.is_invalid() || all.len() > 16 {
            break;
        }
        all.push(next);
        after = Some(next);
    }
    all
}

/// Holds the taskbar's own setting while it is hidden, so that it survives a crash.
fn memory() -> PathBuf {
    folder().join("taskbar")
}

fn state(value: u32) {
    if let Some(bar) = first() {
        let mut data = about(bar);
        data.lParam = LPARAM(value as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut data) };
    }
}

pub fn hide() {
    if !memory().exists() {
        let old = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut about(HWND::default())) } as u32;
        let _ = std::fs::create_dir_all(folder());
        if std::fs::write(memory(), old.to_string()).is_err() {
            return;
        }
        // An auto-hidden taskbar takes no room, so windows can use the whole screen.
        state(old | ABS_AUTOHIDE);
    }
    for bar in bars() {
        unsafe {
            if IsWindowVisible(bar).as_bool() {
                let _ = ShowWindow(bar, SW_HIDE);
            }
        }
    }
}

pub fn show() {
    for bar in bars() {
        unsafe {
            if !IsWindowVisible(bar).as_bool() {
                let _ = ShowWindow(bar, SW_SHOWNA);
            }
        }
    }
}

pub fn restore() {
    show();
    if let Ok(old) = std::fs::read_to_string(memory()) {
        state(old.trim().parse().unwrap_or(0));
        let _ = std::fs::remove_file(memory());
    }
}

pub fn hidden() -> bool {
    memory().exists()
}

/// Runs as a second, tiny process: waits until Kavra is gone, however it ended, and brings the taskbar back.
pub fn guard(process: u32) {
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) {
            WaitForSingleObject(process, INFINITE);
            let _ = CloseHandle(process);
        }
    }
    if hidden() {
        restore();
    }
}

/// The free place on the Windows taskbar, just left of the icons beside the clock.
pub struct Tray {
    pub left: i32,
    pub height: i32,
    /// The taskbar hides by itself and is away now.
    pub away: bool,
}

pub fn tray(screen: RECT) -> Option<Tray> {
    let bar = first().filter(|bar| unsafe { IsWindowVisible(*bar).as_bool() })?;
    let place = |window: HWND| {
        let mut place = RECT::default();
        unsafe { GetWindowRect(window, &mut place).ok().map(|_| place) }
    };
    let whole = place(bar)?;
    if whole.right - whole.left < whole.bottom - whole.top || whole.top < (screen.top + screen.bottom) / 2 {
        return None;
    }
    let icons = unsafe { FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), PCWSTR::null()).ok() }.and_then(place).filter(|icons| icons.left > whole.left + (whole.right - whole.left) / 3 && icons.right > icons.left);
    let mut left = icons.map_or(whole.right - 230 * (whole.bottom - whole.top) / 48, |icons| icons.left);
    // Windows 10 shows the weather right beside the icons.
    if let Ok(row) = unsafe { FindWindowExW(Some(bar), None, w!("ReBarWindow32"), PCWSTR::null()) } {
        for name in [w!("DynamicContent1"), w!("DynamicContent2")] {
            for parent in [bar, row] {
                let weather = unsafe { FindWindowExW(Some(parent), None, name, PCWSTR::null()).ok() }.filter(|one| unsafe { IsWindowVisible(*one).as_bool() });
                if let Some(weather) = weather.and_then(place).filter(|weather| weather.right > weather.left && weather.left > whole.left + (whole.right - whole.left) / 2) {
                    left = left.min(weather.left);
                }
            }
        }
    }
    Some(Tray { left, height: whole.bottom - whole.top, away: whole.top > screen.bottom - 10 })
}

/// Asks Windows to keep other windows out of this part of the screen.
pub fn reserve(window: HWND, place: Option<RECT>) {
    let mut data = about(window);
    unsafe {
        match place {
            None => {
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            Some(place) => {
                SHAppBarMessage(ABM_NEW, &mut data);
                data.uEdge = ABE_BOTTOM;
                data.rc = place;
                SHAppBarMessage(ABM_SETPOS, &mut data);
            }
        }
    }
}
