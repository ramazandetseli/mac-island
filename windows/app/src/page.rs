//! The settings window. It is a web page in a process of its own, so its browser is in memory only while the window is open.
use crate::config::{note, Pin, Settings};
use crate::{phone, shell, update, words::l, LOOK, PHONE, SETTINGS};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{State, WebviewUrl, WebviewWindowBuilder};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

#[derive(Default)]
struct Known(Mutex<Vec<Pin>>);

fn tell(message: u32) {
    unsafe {
        if let Ok(bar) = FindWindowW(w!("KavraBar"), PCWSTR::null()) {
            let _ = PostMessageW(Some(bar), message, WPARAM(0), LPARAM(0));
        }
    }
}

fn change(act: impl FnOnce(&mut Settings)) {
    let mut settings = Settings::load();
    act(&mut settings);
    settings.save();
    tell(SETTINGS);
}

#[tauri::command]
fn begin() -> Value {
    json!({ "settings": Settings::load(), "version": update::VERSION, "tab": std::env::args().nth(2), "phone": phone::relay().is_some(), "claude": crate::door::has_claude(), "turkish": crate::words::turkish() })
}

#[tauri::command]
fn save(change: Value) {
    match Settings::load().with(&change) {
        Some(next) => self::change(|settings| *settings = next),
        None => note("settings: a field did not fit"),
    }
}

/// Changes the language and says which one it is now. The page loads itself again with it.
#[tauri::command]
fn tongue(window: tauri::WebviewWindow, language: String) -> bool {
    crate::words::choose(&language);
    change(|settings| settings.language = language);
    let _ = window.set_title(l("Kavra settings", "Kavra ayarları"));
    crate::words::turkish()
}

#[derive(Serialize)]
struct Entry {
    key: String,
    name: String,
    pinned: bool,
}

#[tauri::command(async)]
fn all_apps(known: State<Known>) -> Vec<Entry> {
    shell::com();
    let pins = Settings::load().pins.unwrap_or_default();
    let mut all = pins.clone();
    all.extend(shell::installed().into_iter().filter(|app| !pins.iter().any(|pin| pin.key == app.key)));
    let entries = all.iter().enumerate().map(|(at, app)| Entry { key: app.key.clone(), name: app.name.clone(), pinned: at < pins.len() }).collect();
    *crate::lock(&known.0) = all;
    entries
}

#[tauri::command(async)]
fn icon(known: State<Known>, key: String) -> Option<String> {
    shell::com();
    let open = crate::lock(&known.0).iter().find(|app| app.key == key).map(|app| app.open.clone())?;
    shell::picture_url(&shell::icon(&open)?)
}

#[tauri::command]
fn pin(known: State<Known>, key: String, on: bool) {
    let app = crate::lock(&known.0).iter().find(|app| app.key == key).cloned();
    change(|settings| settings.pin(&key, app.filter(|_| on)));
}

#[tauri::command(async)]
fn site() {
    shell::com();
    shell::open("https://github.com/ramazandetseli/mac-island");
}

/// Says whether there is a newer version. The bar shows what is new in it.
#[tauri::command(async)]
fn look() -> &'static str {
    match update::ask() {
        None => "unknown",
        Some(release) if release.newer(update::VERSION) => {
            tell(LOOK);
            "newer"
        }
        _ => "current",
    }
}

#[tauri::command(async)]
fn phone_now() -> Value {
    phone::Saved::load().map_or(Value::Null, |saved| json!({ "connected": saved.chat != 0, "person": saved.person, "bot": saved.bot, "full": saved.full }))
}

#[tauri::command(async)]
fn phone_connect() -> Value {
    let Some(link) = phone::invite() else { return Value::Null };
    tell(PHONE);
    let (path, size) = phone::code(&link).unwrap_or_default();
    json!({ "link": link, "path": path, "size": size })
}

#[tauri::command(async)]
fn phone_allow(on: bool) {
    phone::allow(on);
    tell(PHONE);
}

#[tauri::command(async)]
fn phone_forget() {
    phone::forget();
    tell(PHONE);
}

#[tauri::command(async)]
fn telegram(link: String) {
    if link.starts_with("https://t.me/") {
        shell::com();
        shell::open(&link);
    }
}

#[tauri::command]
fn assets() -> Vec<kavra_core::market::Asset> {
    crate::config::assets()
}

#[tauri::command]
fn save_assets(list: Vec<kavra_core::market::Asset>) {
    let _ = std::fs::create_dir_all(crate::config::folder());
    let _ = std::fs::write(crate::config::folder().join("market.json"), serde_json::to_vec_pretty(&list).unwrap_or_default());
}

/// Claude Code's questions on the island. Says whether its settings could be changed.
#[tauri::command(async)]
fn door(on: bool) -> bool {
    let done = crate::door::connect(on);
    if done {
        change(|settings| settings.door = on);
    }
    done
}

/// The end of the log, as it would be sent.
#[tauri::command(async)]
fn log() -> String {
    crate::alive::log()
}

#[tauri::command(async)]
fn word(bug: bool, text: String, contact: String, log: bool) -> bool {
    crate::alive::send(bug, &text, &contact, log)
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    tell(WM_CLOSE);
    app.exit(0);
}

pub fn run() {
    let title = l("Kavra settings", "Kavra ayarları");
    if let Ok(open) = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(title)) } {
        return shell::focus(open.0 as isize);
    }
    // The check script looks inside the page through this port.
    let port = std::env::var("KAVRA_CHECK_PORT").ok().and_then(|port| port.parse::<u16>().ok()).map(|port| format!(" --remote-debugging-port={port}")).unwrap_or_default();
    let build = tauri::Builder::default()
        .manage(Known::default())
        .invoke_handler(tauri::generate_handler![begin, save, tongue, all_apps, icon, pin, site, look, door, assets, save_assets, phone_now, phone_connect, phone_allow, phone_forget, telegram, log, word, quit])
        .setup(move |app| {
            // A small laptop with big letters has less room than the window would like.
            let room = app.primary_monitor()?.map_or(620.0, |screen| screen.size().height as f64 / screen.scale_factor() - 90.0);
            let window = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(format!("settings.html?lang={}", l("en", "tr")).into()))
                .title(title)
                .additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection{port}"))
                .inner_size(780.0, room.clamp(440.0, 620.0))
                .min_inner_size(640.0, 440.0)
                .center()
                .theme(Some(tauri::Theme::Dark))
                .background_color(tauri::webview::Color(13, 16, 23, 255))
                .build()?;
            shell::focus(window.hwnd()?.0 as isize);
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(trouble) = build {
        note(&format!("settings window: {trouble}"));
    }
}
