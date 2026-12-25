use crate::config::{folder, home, note, Pin, Settings};
use crate::{lock, media, shell, taskbar, App, Kavra};
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

/// Work that asks Windows for something can take a while, so it runs beside the interface.
fn aside(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        crate::watch::com();
        work();
    });
}

#[tauri::command]
pub fn begin(kavra: State<Kavra>) -> Value {
    let facts = lock(&kavra.facts).clone();
    json!({
        "settings": *lock(&kavra.settings),
        "state": { "apps": *lock(&kavra.apps), "snapshot": facts.snapshot, "lefts": facts.lefts, "marks": facts.marks, "media": *lock(&kavra.song) },
    })
}

fn change(app: &AppHandle, act: impl FnOnce(&mut Settings)) {
    let kavra = app.state::<Kavra>();
    let next = {
        let mut settings = lock(&kavra.settings);
        act(&mut settings);
        settings.save();
        settings.clone()
    };
    kavra.moved.store(true, Relaxed);
    let _ = app.emit("settings", next);
}

#[tauri::command]
pub fn save(app: AppHandle, change: Value) {
    let old = lock(&app.state::<Kavra>().settings).clone();
    let Some(next) = old.with(&change) else { return note("settings: a field did not fit") };
    if next.autostart != old.autostart {
        shell::autostart(next.autostart);
    }
    if old.taskbar && !next.taskbar {
        taskbar::restore();
    }
    self::change(&app, |settings| *settings = Settings { pins: settings.pins.take(), ..next });
}

#[tauri::command]
pub fn hits(kavra: State<Kavra>, areas: Vec<[f64; 4]>) {
    *lock(&kavra.areas) = areas;
}

#[tauri::command]
pub fn fresh(kavra: State<Kavra>) {
    kavra.asked.store(true, Relaxed);
}

fn find(kavra: &Kavra, key: &str) -> Option<App> {
    lock(&kavra.apps).iter().find(|app| app.key == key).cloned()
}

#[tauri::command]
pub fn launch(kavra: State<Kavra>, key: String) {
    if let Some(app) = find(&kavra, &key) {
        aside(move || {
            if !shell::open(&app.open) {
                note(&format!("could not open {}", app.name));
            }
        });
    }
}

#[tauri::command]
pub fn focus(window: isize) {
    shell::focus(window);
}

/// A click on an app: the front window goes down, any other window comes up.
#[tauri::command]
pub fn toggle(kavra: State<Kavra>, window: isize) {
    if kavra.front.load(Relaxed) == window {
        shell::minimize(window);
    } else {
        shell::focus(window);
    }
}

#[tauri::command]
pub fn close(window: isize) {
    shell::close(window);
}

#[tauri::command]
pub fn pin(app: AppHandle, key: String, on: bool) {
    let kavra = app.state::<Kavra>();
    let known = find(&kavra, &key).map(|app| Pin { key: app.key, name: app.name, open: app.open }).or_else(|| lock(&kavra.installed).iter().find(|app| app.key == key).cloned());
    change(&app, |settings| {
        let pins = settings.pins.get_or_insert_default();
        pins.retain(|pin| pin.key != key);
        if let Some(pin) = known.filter(|_| on) {
            pins.push(pin);
        }
    });
}

pub fn dropped(app: &AppHandle, paths: &[PathBuf]) {
    let (app, paths) = (app.clone(), paths.to_vec());
    aside(move || {
        let new: Vec<Pin> = paths.iter().filter_map(|path| shell::pin(path)).collect();
        change(&app, |settings| {
            let pins = settings.pins.get_or_insert_default();
            pins.retain(|pin| !new.iter().any(|one| one.key == pin.key));
            pins.extend(new);
        });
    });
}

/// The new order of the bar. An app that was open without a pin keeps its place only while it is open.
#[tauri::command]
pub fn order(app: AppHandle, keys: Vec<String>) {
    change(&app, |settings| {
        if let Some(pins) = &mut settings.pins {
            pins.sort_by_key(|pin| keys.iter().position(|key| *key == pin.key).unwrap_or(usize::MAX));
        }
    });
}

#[derive(Serialize)]
pub struct Entry {
    key: String,
    name: String,
    icon: Option<String>,
    pinned: bool,
}

#[tauri::command(async)]
pub fn all_apps(kavra: State<Kavra>) -> Vec<Entry> {
    crate::watch::com();
    let all = shell::installed();
    if !all.is_empty() {
        *lock(&kavra.installed) = all;
    }
    let pins = lock(&kavra.settings).pins.clone().unwrap_or_default();
    let icons = lock(&kavra.icons).clone();
    let entry = |pin: &Pin, pinned: bool| Entry { key: pin.key.clone(), name: pin.name.clone(), icon: icons.get(&pin.key).cloned().flatten(), pinned };
    let installed = lock(&kavra.installed);
    pins.iter().map(|pin| entry(pin, true)).chain(installed.iter().filter(|app| !pins.iter().any(|pin| pin.key == app.key)).map(|app| entry(app, false))).collect()
}

#[tauri::command(async)]
pub fn icon(kavra: State<Kavra>, key: String) -> Option<String> {
    crate::watch::com();
    let open = lock(&kavra.installed).iter().find(|app| app.key == key).map(|app| app.open.clone())?;
    kavra.icon(&key, &open)
}

#[tauri::command]
pub fn press(what: String) {
    shell::press(&what);
}

#[tauri::command]
pub fn peek(kavra: State<Kavra>) {
    kavra.peek.store(chrono::Local::now().timestamp() + 15, Relaxed);
    taskbar::show();
}

#[tauri::command]
pub fn play(what: String) {
    std::thread::spawn(move || {
        crate::watch::free();
        let _ = media::play(&what);
    });
}

/// Keeps the picture of the week in Pictures and puts it on the clipboard.
#[tauri::command(async)]
pub fn share(picture: String) -> Result<(), String> {
    let data = base64::engine::general_purpose::STANDARD.decode(picture).map_err(|trouble| trouble.to_string())?;
    let image = tauri::image::Image::from_bytes(&data).map_err(|trouble| trouble.to_string())?;
    let desk = home().join("Pictures");
    let desk = if desk.is_dir() { desk } else { folder() };
    let path = desk.join(format!("Kavra {}.png", chrono::Local::now().format("%F")));
    std::fs::write(&path, &data).map_err(|trouble| trouble.to_string())?;
    let copied = arboard::Clipboard::new().and_then(|mut board| board.set_image(arboard::ImageData { width: image.width() as usize, height: image.height() as usize, bytes: image.rgba().into() }));
    if let Err(trouble) = copied {
        note(&format!("clipboard: {trouble}"));
    }
    aside(move || {
        shell::open(&path.to_string_lossy());
    });
    Ok(())
}

#[tauri::command]
pub fn open_folder(path: String) {
    aside(move || {
        if Path::new(&path).is_dir() {
            shell::open(&path);
        }
    });
}

#[tauri::command(async)]
pub fn open_settings(app: AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let window = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings.html".into()))
        .title("Kavra")
        .additional_browser_args(&crate::browser())
        .inner_size(780.0, 620.0)
        .min_inner_size(640.0, 440.0)
        .center()
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::webview::Color(13, 16, 23, 255))
        .build();
    match window {
        // The bar never takes the front, so the new window has to come forward by itself.
        Ok(window) => {
            if let Ok(handle) = window.hwnd() {
                shell::focus(handle.0 as isize);
            }
        }
        Err(trouble) => note(&format!("settings window: {trouble}")),
    }
}

#[tauri::command]
pub fn site() {
    aside(|| {
        shell::open("https://github.com/ramazandetseli/mac-island");
    });
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
