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

/// How much of the screen's bottom the Windows taskbar covers.
pub fn height(screen: RECT) -> i32 {
    let Some(bar) = first().filter(|bar| unsafe { IsWindowVisible(*bar).as_bool() } && !hidden()) else { return 0 };
    let auto = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut about(HWND::default())) } as u32 & ABS_AUTOHIDE != 0;
    let mut place = RECT::default();
    let read = unsafe { GetWindowRect(bar, &mut place).is_ok() };
    if auto || !read || place.right - place.left < place.bottom - place.top || place.top < (screen.top + screen.bottom) / 2 {
        return 0;
    }
    (screen.bottom - place.top).clamp(0, (screen.bottom - screen.top) / 4)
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
