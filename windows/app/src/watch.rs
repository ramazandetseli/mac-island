//! The threads that keep the bar up to date.
use crate::config::{home, note, Settings};
use crate::{lock, media, shell, taskbar, App, Facts, Kavra, Window};
use kavra_core::{limits::Left, logs::Reader, Tool};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorInfo, GetCursorPos, GetWindowRect, SetWindowPos, CURSORINFO, CURSOR_SHOWING, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};

/// The height of the bar's window in the interface's own pixels. The panel opens inside it.
const TALL: f64 = 640.0;

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
}

/// The music controls answer on other threads, so they need the free-threaded kind.
pub fn free() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

pub fn start(app: AppHandle, bar: WebviewWindow) {
    let Ok(window) = bar.hwnd() else { return note("the bar has no window") };
    let window = window.0 as isize;
    app.state::<Kavra>().bar.store(window, Relaxed);
    let run = |work: Box<dyn FnOnce(AppHandle) + Send>| {
        let app = app.clone();
        std::thread::spawn(move || {
            com();
            work(app);
        });
    };
    let own = bar.clone();
    run(Box::new(move |app| windows(app, own, window)));
    run(Box::new(move |app| mouse(app, bar, window)));
    run(Box::new(facts));
    run(Box::new(claude));
    std::thread::spawn({
        let app = app.clone();
        move || {
            free();
            songs(app);
        }
    });
}

fn screen() -> (RECT, f64) {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut about = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut about);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (about.rcMonitor, f64::from(x) / 96.0)
    }
}

/// A game, a film or a presentation that fills the main screen.
fn filled(front: HWND, screen: RECT) -> bool {
    if front.is_invalid() || matches!(shell::class(front).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow") {
        return false;
    }
    let mut place = RECT::default();
    unsafe {
        MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) && GetWindowRect(front, &mut place).is_ok() && place.left <= screen.left && place.top <= screen.top && place.right >= screen.right && place.bottom >= screen.bottom
    }
}

fn touches(id: isize, low: RECT) -> bool {
    let mut place = RECT::default();
    let read = unsafe { GetWindowRect(HWND(id as *mut _), &mut place).is_ok() };
    read && place.left < low.right && place.right > low.left && place.top < low.bottom && place.bottom > low.top + 1
}

fn windows(app: AppHandle, own: WebviewWindow, bar: isize) {
    let kavra = app.state::<Kavra>();
    let handle = HWND(bar as *mut _);
    if lock(&kavra.settings).pins.is_none() {
        let pins = shell::taskbar_pins();
        let mut settings = lock(&kavra.settings);
        settings.pins = Some(pins);
        settings.save();
    }
    let mut order: Vec<String> = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut sent: Vec<App> = Vec::new();
    let (mut spot, mut kept, mut shown, mut covered) = (None, None, None, false);
    loop {
        let settings: Settings = lock(&kavra.settings).clone();
        let peeking = kavra.peek.load(Relaxed) > chrono::Local::now().timestamp();
        if settings.taskbar && !peeking {
            taskbar::hide();
        }

        // Where the bar stands, and the room it asks for.
        let (screen, scale) = screen();
        let floor = screen.bottom - taskbar::height(screen);
        let tall = ((TALL * scale) as i32).min(floor - screen.top);
        let place = (screen.left, floor - tall, screen.right - screen.left, tall);
        let room = (settings.hide == "never").then(|| RECT { left: screen.left, right: screen.right, top: floor - ((settings.icon + 30.0) * scale) as i32, bottom: floor });
        let front = shell::front();
        let full = if shell::ours(front) { kavra.full.load(Relaxed) } else { filled(front, screen) };
        if kavra.full.swap(full, Relaxed) != full {
            let _ = app.emit("full", full);
        }
        let full = full && !kavra.called.load(Relaxed);
        // Windows moves windows by itself when the free part of the screen changes, so the real place counts.
        let mut real = RECT::default();
        let stayed = unsafe { GetWindowRect(handle, &mut real).is_ok() } && (real.left, real.top, real.right - real.left, real.bottom - real.top) == place;
        if !stayed || spot != Some(place) || shown != Some(!full) || kavra.moved.swap(false, Relaxed) {
            unsafe {
                let _ = SetWindowPos(handle, Some(HWND_TOPMOST), place.0, place.1, place.2, place.3, SWP_NOACTIVATE);
            }
            if shown != Some(!full) {
                let _ = if full { own.hide() } else { own.show() };
            }
            (spot, shown) = (Some(place), Some(!full));
        } else if !full {
            unsafe {
                let _ = SetWindowPos(handle, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
        }
        if kept != Some(room) {
            if kept.is_some_and(|old: Option<RECT>| old.is_some()) || room.is_none() {
                taskbar::reserve(handle, None);
            }
            if room.is_some() {
                taskbar::reserve(handle, room);
            }
            kept = Some(room);
        }

        // What is open.
        let open = shell::windows();
        if !front.is_invalid() && !shell::ours(front) {
            kavra.front.store(front.0 as isize, Relaxed);
        }
        let front = kavra.front.load(Relaxed);
        let low = RECT { left: screen.left, right: screen.right, top: floor - ((settings.icon + 26.0) * scale) as i32, bottom: floor };
        let now = open.iter().any(|one| one.id == front && touches(one.id, low));
        if now != covered {
            covered = now;
            let _ = app.emit("covered", covered);
        }
        order.retain(|key| open.iter().any(|one| one.key == *key));
        for one in &open {
            if !order.contains(&one.key) {
                order.push(one.key.clone());
            }
        }
        let pins = settings.pins.unwrap_or_default();
        let mut apps: Vec<App> = pins.iter().map(|pin| App { key: pin.key.clone(), name: pin.name.clone(), icon: None, pinned: true, front: false, windows: vec![], open: pin.open.clone() }).collect();
        for key in order.iter().filter(|key| !pins.iter().any(|pin| pin.key == **key)) {
            let Some(one) = open.iter().find(|one| one.key == *key) else { continue };
            let name = names.entry(key.clone()).or_insert_with(|| shell::title(&one.open).unwrap_or_else(|| one.title.clone())).clone();
            apps.push(App { key: key.clone(), name, icon: None, pinned: false, front: false, windows: vec![], open: one.open.clone() });
        }
        for app in &mut apps {
            let mut mine: Vec<Window> = open.iter().filter(|one| one.key == app.key).map(|one| Window { id: one.id, title: one.title.clone() }).collect();
            mine.sort_by_key(|window| window.id);
            app.front = mine.iter().any(|window| window.id == front);
            app.windows = mine;
            app.icon = kavra.icon(&app.key, &app.open);
        }
        if apps != sent {
            *lock(&kavra.apps) = apps.clone();
            let _ = app.emit("apps", &apps);
            sent = apps;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Only the visible parts of the window take the mouse. Everywhere else a click goes to what is behind.
fn mouse(app: AppHandle, bar: WebviewWindow, window: isize) {
    let kavra = app.state::<Kavra>();
    let handle = HWND(window as *mut _);
    let (mut inside, mut near, mut down) = (None, false, false);
    let (mut held, mut gone): (Option<Instant>, Option<Instant>) = (None, None);
    loop {
        let mut point = POINT::default();
        let mut place = RECT::default();
        let read = unsafe { GetCursorPos(&mut point).is_ok() && GetWindowRect(handle, &mut place).is_ok() };
        let close = read && point.x >= place.left && point.x < place.right && point.y >= place.top && point.y <= place.bottom + 200;
        if read {
            let scale = screen().1;
            let (x, y) = (f64::from(point.x - place.left) / scale, f64::from(point.y - place.top) / scale);
            let now = lock(&kavra.areas).iter().any(|[left, top, wide, tall]| x >= *left && x < left + wide && y >= *top && y < top + tall);
            if inside != Some(now) {
                let _ = bar.set_ignore_cursor_events(!now);
                if inside == Some(true) {
                    let _ = app.emit("away", ());
                }
                inside = Some(now);
            }
            let icon = lock(&kavra.settings).icon;
            if kavra.full.load(Relaxed) {
                // Over a game the bar comes only when a visible mouse rests at the very bottom for a moment.
                let bottom = close && point.y >= place.bottom - 2 && pointer();
                held = if bottom { held.or_else(|| Some(Instant::now())) } else { None };
                if !kavra.called.load(Relaxed) && held.is_some_and(|time| time.elapsed() > Duration::from_millis(250)) {
                    kavra.called.store(true, Relaxed);
                    let _ = bar.show();
                }
                let busy = near || now || lock(&kavra.areas).len() > 1;
                gone = if busy { None } else { gone.or_else(|| Some(Instant::now())) };
                if gone.is_some_and(|time| time.elapsed() > Duration::from_millis(1200)) && kavra.called.swap(false, Relaxed) {
                    let _ = bar.hide();
                }
            } else {
                kavra.called.store(false, Relaxed);
            }
            let ready = !kavra.full.load(Relaxed) || kavra.called.load(Relaxed);
            let edge = ready && close && if near { y > f64::from(place.bottom - place.top) / scale - icon - 40.0 } else { point.y >= place.bottom - 2 };
            if edge != near {
                near = edge;
                let _ = app.emit("near", near);
            }
            let pressed = unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) < 0 || GetAsyncKeyState(VK_RBUTTON.0.into()) < 0 };
            if pressed && !down && !now {
                let _ = app.emit("elsewhere", ());
            }
            down = pressed;
        }
        std::thread::sleep(Duration::from_millis(if close { 10 } else { 50 }));
    }
}

/// Games that turn with the mouse hide it.
fn pointer() -> bool {
    let mut about = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut about).is_ok() && about.flags == CURSOR_SHOWING }
}

fn facts(app: AppHandle) {
    let kavra = app.state::<Kavra>();
    let mut reader = Reader::new(home(), &std::env::temp_dir().to_string_lossy());
    let mut looked: Option<Instant> = None;
    let mut marks = HashMap::new();
    loop {
        if looked.is_none_or(|time| time.elapsed() > Duration::from_secs(600)) {
            looked = Some(Instant::now());
            let installed = shell::installed();
            for tool in Tool::ALL {
                let name = tool.title().to_lowercase();
                if let Some(found) = installed.iter().find(|app| app.name.to_lowercase() == name) {
                    if let Some(icon) = kavra.icon(&found.key, &found.open) {
                        marks.insert(name, icon);
                    }
                }
            }
            if !installed.is_empty() {
                *lock(&kavra.installed) = installed;
            }
        }
        let snapshot = reader.read(chrono::Local::now());
        let lefts: Vec<Left> = lock(&kavra.claude).clone().into_iter().chain(reader.codex.clone()).collect();
        let next = Facts { snapshot, lefts, marks: marks.clone() };
        let changed = {
            let mut facts = lock(&kavra.facts);
            let changed = *facts != next;
            *facts = next.clone();
            changed
        };
        if changed {
            let _ = app.emit("facts", next);
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Asks Claude Code how much of the limits is used. This does not call a model.
fn claude(app: AppHandle) {
    let kavra = app.state::<Kavra>();
    let mut last: Option<Instant> = None;
    loop {
        let wait = if kavra.asked.swap(false, Relaxed) { 60 } else { 300 };
        if lock(&kavra.settings).limits && last.is_none_or(|time| time.elapsed() > Duration::from_secs(wait)) {
            last = Some(Instant::now());
            let found = usage().and_then(|text| Left::from_usage(&text, chrono::Local::now()));
            if found.is_some() {
                *lock(&kavra.claude) = found;
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn usage() -> Option<String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new("cmd")
        .args(["/D", "/C", "claude -p --no-session-persistence --output-format text /usage"])
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
}

fn songs(app: AppHandle) {
    let kavra = app.state::<Kavra>();
    loop {
        let song = media::now();
        let changed = std::mem::replace(&mut *lock(&kavra.song), song.clone()) != song;
        if changed {
            let _ = app.emit("media", song);
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
}
