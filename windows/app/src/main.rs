#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("Kavra Bar is for Windows. The Mac app is in the mac folder.");

mod commands;
mod config;
mod media;
mod shell;
mod taskbar;
mod watch;

use config::{Pin, Settings};
use kavra_core::{limits::Left, Snapshot};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows::Win32::System::Threading::CreateMutexW;

#[derive(Clone, PartialEq, Serialize)]
pub struct Window {
    pub id: isize,
    pub title: String,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct App {
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub pinned: bool,
    pub front: bool,
    pub windows: Vec<Window>,
    #[serde(skip)]
    pub open: String,
}

#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Facts {
    pub snapshot: Snapshot,
    pub lefts: Vec<Left>,
    /// The icons of the AI tools, by tool.
    pub marks: HashMap<String, String>,
}

#[derive(Default)]
pub struct Kavra {
    pub settings: Mutex<Settings>,
    pub apps: Mutex<Vec<App>>,
    pub installed: Mutex<Vec<Pin>>,
    pub icons: Mutex<HashMap<String, Option<String>>>,
    pub facts: Mutex<Facts>,
    pub claude: Mutex<Option<Left>>,
    pub song: Mutex<Option<media::Song>>,
    /// The parts of the bar's window that take the mouse, in the interface's own pixels.
    pub areas: Mutex<Vec<[f64; 4]>>,
    /// The last window in front that is not ours.
    pub front: AtomicIsize,
    pub bar: AtomicIsize,
    /// Until when the Windows taskbar stays visible although it is set to hide.
    pub peek: AtomicI64,
    pub moved: AtomicBool,
    /// Something fills the whole screen, such as a game.
    pub full: AtomicBool,
    /// The bar was called over it with the mouse.
    pub called: AtomicBool,
    pub asked: AtomicBool,
}

pub fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|broken| broken.into_inner())
}

impl Kavra {
    pub fn icon(&self, key: &str, open: &str) -> Option<String> {
        if let Some(known) = lock(&self.icons).get(key) {
            return known.clone();
        }
        let icon = shell::icon(open);
        lock(&self.icons).insert(key.into(), icon.clone());
        icon
    }
}

/// The check script looks inside the interface through this port. Every window has to start with the same words.
pub fn browser() -> String {
    let base = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
    std::env::var("KAVRA_CHECK_PORT").ok().and_then(|port| port.parse::<u16>().ok()).map_or_else(|| base.into(), |port| format!("{base} --remote-debugging-port={port}"))
}

fn make_bar(app: &tauri::App) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, "bar", WebviewUrl::App("bar.html".into()))
        .title("Kavra")
        .additional_browser_args(&browser())
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .resizable(false)
        .visible(false)
        .build()
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    match words.get(1).map(String::as_str) {
        Some("--guard") => return taskbar::guard(words.get(2).and_then(|id| id.parse().ok()).unwrap_or(0)),
        Some("--restore") => return taskbar::restore(),
        _ => {}
    }
    let only = unsafe { CreateMutexW(None, false, w!("KavraBar")) };
    if only.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }
    std::panic::set_hook(Box::new(|trouble| config::note(&format!("panic: {trouble}"))));
    let _ = std::fs::create_dir_all(config::folder());
    if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program).arg("--guard").arg(std::process::id().to_string()).spawn();
    }

    let result = tauri::Builder::default()
        .manage(Kavra { settings: Mutex::new(Settings::load()), ..Kavra::default() })
        .invoke_handler(tauri::generate_handler![
            commands::begin,
            commands::save,
            commands::hits,
            commands::fresh,
            commands::launch,
            commands::focus,
            commands::toggle,
            commands::close,
            commands::pin,
            commands::order,
            commands::all_apps,
            commands::icon,
            commands::press,
            commands::peek,
            commands::play,
            commands::share,
            commands::open_folder,
            commands::open_settings,
            commands::site,
            commands::quit,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                if window.label() == "bar" {
                    commands::dropped(window.app_handle(), paths);
                }
            }
        })
        .setup(|app| {
            let bar = make_bar(app)?;
            watch::start(app.handle().clone(), bar);
            Ok(())
        })
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| match event {
            tauri::RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
            tauri::RunEvent::Exit => {
                taskbar::reserve(HWND(app.state::<Kavra>().bar.load(Relaxed) as *mut _), None);
                taskbar::restore();
            }
            _ => {}
        }),
        Err(trouble) => config::note(&format!("start: {trouble}")),
    }
}
