//! The threads that keep the bar up to date. They sleep until Windows says that something happened.
use crate::config::{home, note};
use crate::{lock, media, news, phone, shell, taskbar, App, Facts, Stage, Window, KAVRA};
use kavra_core::{limits::Left, logs::Reader, Tool};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::thread::{park_timeout, sleep, Thread};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed, SetWindowPos, HWND_TOPMOST, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};

static STIRRED: AtomicBool = AtomicBool::new(true);
/// A window has a new title. Some programs change theirs many times a second, so this one waits.
static TITLED: AtomicBool = AtomicBool::new(false);
static WINDOWS: OnceLock<Thread> = OnceLock::new();

/// Wakes the thread that knows the open windows.
pub fn stir() {
    if !STIRRED.swap(true, Relaxed) {
        if let Some(thread) = WINDOWS.get() {
            thread.unpark();
        }
    }
}

/// Wakes the threads behind the panel.
pub fn rouse() {
    for thread in lock(&KAVRA.sleepers).iter() {
        thread.unpark();
    }
}

/// Windows calls this when a window comes, goes or changes its place in the order. It has to run on a thread that reads messages.
pub fn listen() {
    unsafe extern "system" fn heard(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, child: i32, _: u32, _: u32) {
        // Only whole windows count, not the parts inside them.
        if object == 0 && child == 0 && !window.is_invalid() && windows::Win32::UI::WindowsAndMessaging::GetAncestor(window, windows::Win32::UI::WindowsAndMessaging::GA_ROOT) == window {
            if event == 0x800C {
                TITLED.store(true, Relaxed);
            } else {
                stir();
            }
        }
    }
    // The front window, minimizing, destroying, showing, hiding, new titles and cloaking.
    for (from, to) in [(0x3, 0x3), (0x16, 0x17), (0x8001, 0x8003), (0x800C, 0x800C), (0x8017, 0x8018)] {
        unsafe { SetWinEventHook(from, to, None, Some(heard), 0, 0, 2) };
    }
}

pub fn start() {
    let _ = WINDOWS.set(std::thread::spawn(windows).thread().clone());
    std::thread::spawn(crate::update::watch);
    let panel = [std::thread::spawn(prices), std::thread::spawn(facts), std::thread::spawn(claude), std::thread::spawn(songs), std::thread::spawn(crate::tray::watch)];
    lock(&KAVRA.sleepers).extend(panel.iter().map(|one| one.thread().clone()));
}

fn screen() -> (RECT, f32) {
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut about = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut about);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        // The check script plays a small laptop with this.
        let more = std::env::var("KAVRA_SCALE").ok().and_then(|text| text.parse::<f32>().ok()).unwrap_or(1.0);
        (about.rcMonitor, x as f32 / 96.0 * more)
    }
}

pub fn stage(only: bool) -> Stage {
    let (screen, scale) = screen();
    let stage = Stage { screen, scale, floor: screen.bottom, small: None, away: false };
    if only {
        return stage;
    }
    match taskbar::tray(screen) {
        Some(tray) => Stage { small: Some((tray.left - (4.0 * scale) as i32, tray.height)), away: tray.away, ..stage },
        // The taskbar is on another side of the screen, so the island stands in the corner.
        None => Stage { small: Some((screen.right - (12.0 * scale) as i32, (44.0 * scale) as i32)), ..stage },
    }
}

/// A game, a film or a presentation that fills the main screen.
fn filled(front: HWND, screen: RECT) -> bool {
    if front.is_invalid() || matches!(shell::class(front).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow") {
        return false;
    }
    let mut place = RECT::default();
    // A normal window that is as big as it can be reaches a little over the edges. A game or a film ends exactly there.
    let big = unsafe { IsZoomed(front).as_bool() && GetWindowRect(front, &mut place).is_ok() } && place.left < screen.left && place.top < screen.top;
    !big && unsafe {
        MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) && GetWindowRect(front, &mut place).is_ok() && place.left <= screen.left && place.top <= screen.top && place.right >= screen.right && place.bottom >= screen.bottom
    }
}

fn touches(window: HWND, low: RECT) -> bool {
    let mut place = RECT::default();
    let read = unsafe { GetWindowRect(window, &mut place).is_ok() && !IsIconic(window).as_bool() };
    read && place.left < low.right && place.right > low.left && place.top < low.bottom && place.bottom > low.top + 1
}

/// Every half second a glance at the front window, which costs nothing. The whole list only when something happened.
fn windows() {
    shell::com();
    let handle = HWND(KAVRA.bar.load(Relaxed) as *mut _);
    if lock(&KAVRA.settings).pins.is_none() {
        let pins = shell::taskbar_pins();
        crate::change(|settings| settings.pins = Some(pins));
    }
    let mut order: Vec<String> = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut known: Vec<isize> = Vec::new();
    let mut kept: Option<Option<RECT>> = None;
    let mut looked: Option<Instant> = None;
    loop {
        let settings = lock(&KAVRA.settings).clone();
        let peeking = KAVRA.peek.load(Relaxed) > chrono::Local::now().timestamp();
        if settings.taskbar && !peeking {
            taskbar::hide();
        }
        let mut fresh = false;

        let stage = stage(settings.taskbar);
        fresh |= std::mem::replace(&mut *lock(&KAVRA.stage), stage) != stage;
        let deep = |more: f64| RECT { left: stage.screen.left, right: stage.screen.right, top: stage.floor - ((settings.icon + more) * f64::from(stage.scale)) as i32, bottom: stage.floor };
        let room = (settings.taskbar && settings.hide == "never").then(|| deep(30.0));
        if KAVRA.moved.swap(false, Relaxed) {
            kept = None;
        }
        if kept != Some(room) {
            if room.is_none() || kept.flatten().is_some() {
                taskbar::reserve(handle, None);
            }
            if room.is_some() {
                taskbar::reserve(handle, room);
            }
            kept = Some(room);
        }

        let front = shell::front();
        let ours = shell::ours(front);
        let mut raise = stage.small.is_some();
        if !front.is_invalid() && !ours && KAVRA.front.swap(front.0 as isize, Relaxed) != front.0 as isize {
            stir();
            raise = true;
        }
        if !ours && !front.is_invalid() {
            crate::launch::replace(front);
        }
        // The Windows taskbar comes to the top with every click on it, so the island follows.
        if raise {
            unsafe {
                let _ = SetWindowPos(handle, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
            }
        }
        if !ours {
            let full = filled(front, stage.screen);
            fresh |= KAVRA.full.swap(full, Relaxed) != full;
        }
        let front = KAVRA.front.load(Relaxed);

        if STIRRED.swap(false, Relaxed) || looked.is_none_or(|time| time.elapsed() > Duration::from_secs(if TITLED.load(Relaxed) { 2 } else { 15 })) {
            TITLED.store(false, Relaxed);
            looked = Some(Instant::now());
            let open = shell::windows();
            known = open.iter().map(|one| one.id).collect();
            order.retain(|key| open.iter().any(|one| one.key == *key));
            for one in &open {
                if !order.contains(&one.key) {
                    order.push(one.key.clone());
                }
            }
            let pins = settings.pins.clone().unwrap_or_default();
            let mut apps: Vec<App> = pins.iter().map(|pin| App { key: pin.key.clone(), name: pin.name.clone(), pinned: true, front: false, windows: vec![], open: pin.open.clone() }).collect();
            for key in order.iter().filter(|key| !pins.iter().any(|pin| pin.key == **key)) {
                let Some(one) = open.iter().find(|one| one.key == *key) else { continue };
                let name = names.entry(key.clone()).or_insert_with(|| shell::title(&one.open).unwrap_or_else(|| one.title.clone())).clone();
                apps.push(App { key: key.clone(), name, pinned: false, front: false, windows: vec![], open: one.open.clone() });
            }
            for app in &mut apps {
                let mut mine: Vec<Window> = open.iter().filter(|one| one.key == app.key).map(|one| Window { id: one.id, title: one.title.clone() }).collect();
                mine.sort_by_key(|window| window.id);
                app.front = mine.iter().any(|window| window.id == front);
                app.windows = mine;
                icon(&app.key, &app.open);
            }
            fresh |= std::mem::replace(&mut *lock(&KAVRA.apps), apps.clone()) != apps;
        }
        let covered = known.contains(&front) && touches(HWND(front as *mut _), deep(26.0));
        fresh |= KAVRA.covered.swap(covered, Relaxed) != covered;
        if fresh {
            news();
        }
        if !STIRRED.load(Relaxed) {
            park_timeout(Duration::from_millis(if crate::tray::saving() { 1000 } else { 500 }));
        }
        if STIRRED.load(Relaxed) {
            // Windows says many things at once. A short wait hears them all.
            sleep(Duration::from_millis(90));
        }
    }
}

/// Reads an icon once and keeps it.
fn icon(key: &str, open: &str) -> Option<Arc<crate::paint::Pixels>> {
    if let Some(known) = lock(&KAVRA.icons).get(key) {
        return known.clone();
    }
    let icon = shell::icon(open).map(Arc::new);
    lock(&KAVRA.icons).insert(key.into(), icon.clone());
    icon
}

/// Reads these icons in the background, for the search.
pub fn want(all: Vec<(String, String)>) {
    let all: Vec<_> = all.into_iter().filter(|(key, _)| !lock(&KAVRA.icons).contains_key(key)).collect();
    if !all.is_empty() {
        std::thread::spawn(move || {
            shell::com();
            for (key, open) in all {
                icon(&key, &open);
            }
            news();
        });
    }
}

fn facts() {
    shell::com();
    let mut reader = Reader::new(home(), &std::env::temp_dir().to_string_lossy());
    let mut looked: Option<Instant> = None;
    loop {
        if looked.is_none_or(|time| time.elapsed() > Duration::from_secs(3600)) {
            looked = Some(Instant::now());
            let installed = shell::installed();
            *lock(&KAVRA.known) = installed.clone();
            news();
            for tool in Tool::ALL {
                let name = tool.title().to_lowercase();
                if let Some(mark) = installed.iter().find(|app| app.name.to_lowercase() == name).and_then(|found| icon(&found.key, &found.open)) {
                    lock(&KAVRA.marks).insert(name, mark);
                }
            }
        }
        let snapshot = reader.read(chrono::Local::now());
        let busy = snapshot.working || KAVRA.looked_at.load(Relaxed);
        let lefts: Vec<Left> = lock(&KAVRA.claude).clone().into_iter().chain(reader.codex.clone()).collect();
        let next = Facts { snapshot, lefts };
        let old = std::mem::replace(&mut *lock(&KAVRA.facts), next.clone());
        if old != next {
            news();
            phone::saw(&old, &next);
        }
        park_timeout(Duration::from_secs(match (busy, crate::tray::saving()) {
            (true, false) => 4,
            (true, true) => 8,
            (false, false) => 20,
            (false, true) => 60,
        }));
    }
}

/// Asks Claude Code how much of the limits is used. This does not call a model. It only asks again after Claude did something.
fn claude() {
    let place = crate::config::folder().join("share.json");
    if let Some(kept) = std::fs::read(&place).ok().and_then(|data| serde_json::from_slice(&data).ok()) {
        *lock(&KAVRA.share) = kept;
    }
    let mut last: Option<Instant> = None;
    let mut before = None;
    let mut chatted = false;
    loop {
        let used = lock(&KAVRA.facts).snapshot.rows.iter().find(|row| row.tool == "claude").map(|row| row.week);
        let chatting = lock(&KAVRA.apps).iter().any(|app| app.front && app.name.eq_ignore_ascii_case("claude"));
        let wait = match KAVRA.looked_at.load(Relaxed) {
            true => 45,
            // Whoever writes to Claude wants to see the number move.
            _ if chatting || chatted => 90,
            _ if used != before => 600,
            // The chats of the Claude app lower the share too, and leave no trace here.
            _ if crate::tray::saving() => 3600,
            _ => 900,
        };
        if lock(&KAVRA.settings).limits && last.is_none_or(|time| time.elapsed() > Duration::from_secs(wait)) {
            last = Some(Instant::now());
            before = used;
            chatted = false;
            let found = usage().and_then(|text| Left::from_usage(&text, chrono::Local::now()));
            // Only what has never worked counts as missing. One silent moment does not.
            let missing = if found.is_some() || lock(&KAVRA.claude).is_some() { 0 } else if shell::on_path("claude").is_none() { 1 } else { 2 };
            if KAVRA.missing.swap(missing, Relaxed) != missing {
                news();
            }
            if let Some(found) = found {
                *lock(&KAVRA.claude) = Some(found.clone());
                if lock(&KAVRA.share).read(&found, chrono::Local::now()) {
                    let _ = std::fs::write(&place, serde_json::to_vec(&*lock(&KAVRA.share)).unwrap_or_default());
                }
                let old = lock(&KAVRA.facts).clone();
                let lefts = &mut lock(&KAVRA.facts).lefts;
                lefts.retain(|left| left.tool != found.tool);
                lefts.insert(0, found.clone());
                news();
                phone::saw(&old, &Facts { snapshot: Default::default(), lefts: vec![found] });
            }
        }
        chatted |= chatting;
        park_timeout(Duration::from_secs(if KAVRA.looked_at.load(Relaxed) || chatting || chatted { 30 } else { 60 }));
    }
}

/// Opens a window where the person sees everything: it installs Claude Code with the package manager of Windows, and then Claude's page asks to sign in.
pub fn connect_claude() {
    let quote = |path: &std::path::Path| format!("\"{}\"", path.display());
    let done = crate::words::l("Done. You can close this window.", "Tamam. Bu pencereyi kapatabilirsin.");
    let line = match shell::on_path("claude") {
        Some(claude) => format!("{} auth login", quote(&claude)),
        None => {
            let links = std::env::var_os("LOCALAPPDATA").map(|place| std::path::Path::new(&place).join("Microsoft\\WinGet\\Links\\claude.exe")).unwrap_or_default();
            format!("winget install --id Anthropic.ClaudeCode --exact --source winget && {} auth login", quote(&links))
        }
    };
    const WINDOW: u32 = 0x10;
    let line = format!("/D /S /C \"title Claude Code & {line} & echo. & echo {done} & pause\"");
    if let Err(trouble) = Command::new("cmd").raw_arg(line).current_dir(home()).creation_flags(WINDOW).spawn() {
        note(&format!("claude: {trouble}"));
    }
}

fn usage() -> Option<String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let claude = crate::shell::on_path("claude")?;
    let mut child = Command::new("cmd")
        .raw_arg(format!("/D /S /C \"\"{}\" -p --no-session-persistence --output-format text /usage\"", claude.display()))
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|trouble| note(&format!("usage: {trouble}")))
        .ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            return None;
        }
        sleep(Duration::from_millis(200));
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
}

/// Asks for the prices while the panel is open, once a minute.
fn prices() {
    use kavra_core::market::{path, quotes, read, symbols};
    let mut last: Option<(Instant, Vec<kavra_core::market::Asset>)> = None;
    loop {
        if lock(&KAVRA.settings).market && KAVRA.looked_at.load(Relaxed) {
            let assets = crate::config::assets();
            if last.as_ref().is_none_or(|(time, old)| time.elapsed() > Duration::from_secs(60) || *old != assets) {
                let found: HashMap<String, (f64, f64)> = std::thread::scope(|scope| {
                    let all: Vec<_> = symbols(&assets).into_iter().map(|symbol| scope.spawn(move || {
                        let answer = crate::wire::ask("https://query1.finance.yahoo.com", "", "GET", &path(&symbol), "", &[])?;
                        Some((symbol, read(&answer.body)?))
                    })).collect();
                    all.into_iter().filter_map(|one| one.join().ok().flatten()).collect()
                });
                let next = quotes(&assets, &found);
                if next.is_empty() {
                    note("prices: no answer");
                } else {
                    *lock(&KAVRA.quotes) = next;
                    news();
                }
                last = Some((Instant::now(), assets));
            }
            park_timeout(Duration::from_secs(5));
        } else {
            park_timeout(Duration::from_secs(3600));
        }
    }
}

/// The song is only on the panel, so nobody asks for it while the panel is closed.
fn songs() {
    shell::free();
    loop {
        if !KAVRA.looked_at.load(Relaxed) {
            park_timeout(Duration::from_secs(3600));
            continue;
        }
        let song = if lock(&KAVRA.settings).music { media::now() } else { None };
        if std::mem::replace(&mut *lock(&KAVRA.song), song.clone()) != song {
            news();
        }
        park_timeout(Duration::from_millis(1200));
    }
}
