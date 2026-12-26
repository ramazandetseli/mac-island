//! Kavra's own Start: type a few letters and open an app, a project, a file, a setting or a web page.
use crate::bar::{aside, Act, Bar, Spot};
use crate::config::{folder, home, note, Pin, Settings};
use crate::paint::{font, Area, Colour, Side, AMBER, DIM, EMBER, ICE, LIGHT};
use crate::panel::sign;
use crate::words::{self, l};
use crate::{lock, news, shell, watch, KAVRA, LAUNCH};
use kavra_core::choices::kind;
use kavra_core::dock::Kind;
use kavra_core::market::number;
use kavra_core::search::{fold, score, sum};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_LEFT, VK_LWIN, VK_MENU, VK_RIGHT, VK_RWIN, VK_SHIFT, VK_TAB, VK_UP};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, GetMessageW, PostMessageW, SetWindowsHookExW, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, SetTimer, UnhookWindowsHookEx, WM_KEYDOWN, WM_SYSKEYDOWN, WM_TIMER};

const WIDE: f32 = 620.0;
const TALL: f32 = 470.0;
const COLUMNS: usize = 6;

#[derive(Clone, Debug)]
enum Face {
    /// The icon of an app, by its key.
    App(String),
    /// A sheet with these letters on it.
    Sheet(String),
    Sign(&'static str),
}

#[derive(Clone, Debug)]
struct Found {
    title: String,
    about: String,
    face: Face,
    act: Act,
    score: u32,
}

pub struct Launch {
    pub text: String,
    /// The tiles before anything is typed, and the rows after.
    tiles: Vec<Found>,
    rows: Vec<Found>,
    pub picked: usize,
    pub spots: Vec<Spot>,
    /// The power button that was pressed once.
    sure: &'static str,
    /// The window that was in front before.
    before: HWND,
    since: Instant,
}

/// How often each app was opened from here.
fn usage() -> HashMap<String, u32> {
    std::fs::read(folder().join("usage.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

fn count(key: &str) {
    let mut all = usage();
    *all.entry(key.into()).or_default() += 1;
    let _ = std::fs::write(folder().join("usage.json"), serde_json::to_vec(&all).unwrap_or_default());
}

/// Settings and tools of Windows that people look for.
fn tools() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Wi-Fi", "ms-settings:network-wifi"),
        ("Bluetooth", "ms-settings:bluetooth"),
        (l("Display", "Ekran"), "ms-settings:display"),
        (l("Sound", "Ses"), "ms-settings:sound"),
        (l("Installed apps", "Yüklü uygulamalar"), "ms-settings:appsfeatures"),
        ("Windows Update", "ms-settings:windowsupdate"),
        (l("Battery and power", "Pil ve güç"), "ms-settings:powersleep"),
        (l("Language and keyboard", "Dil ve klavye"), "ms-settings:regionlanguage"),
        (l("Storage", "Depolama"), "ms-settings:storagesense"),
        (l("Wallpaper", "Duvar kağıdı"), "ms-settings:personalization-background"),
        (l("Notifications", "Bildirimler"), "ms-settings:notifications"),
        (l("Mouse", "Fare"), "ms-settings:mousetouchpad"),
        (l("Printers", "Yazıcılar"), "ms-settings:printers"),
        (l("Windows settings", "Windows ayarları"), "ms-settings:"),
        (l("Task Manager", "Görev Yöneticisi"), "taskmgr.exe"),
        (l("Control Panel", "Denetim Masası"), "control.exe"),
        (l("Recycle Bin", "Geri Dönüşüm Kutusu"), "shell:RecycleBinFolder"),
    ]
}

fn web(engine: &str, text: &str) -> String {
    let start = match engine {
        "bing" => "https://www.bing.com/search?q=",
        "duck" => "https://duckduckgo.com/?q=",
        "yandex" => "https://yandex.com.tr/search/?text=",
        _ => "https://www.google.com/search?q=",
    };
    let asked: String = text.bytes().map(|letter| if letter.is_ascii_alphanumeric() || b"-_.~".contains(&letter) { char::from(letter).to_string() } else { format!("%{letter:02X}") }).collect();
    format!("{start}{asked}")
}

/// An address of a page, typed without a search.
fn page(text: &str) -> Option<String> {
    if text.starts_with("https://") || text.starts_with("http://") {
        return Some(text.into());
    }
    let host = text.split('/').next()?;
    let (name, end) = host.rsplit_once('.')?;
    let known = ["com", "net", "org", "io", "dev", "app", "ai", "tr", "co", "me", "tv", "gg", "edu", "gov", "de", "uk", "eu"].contains(&end);
    (known && !name.is_empty() && !text.contains(char::is_whitespace) && name.chars().all(|letter| letter.is_alphanumeric() || ".-".contains(letter))).then(|| format!("https://{text}"))
}

/// Reads the names of the person's files in the background. Only names, and they stay in memory.
fn scan() {
    let old = lock(&KAVRA.names).0;
    if old.is_some_and(|time| time.elapsed() < Duration::from_secs(90)) {
        return;
    }
    lock(&KAVRA.names).0 = Some(Instant::now());
    std::thread::spawn(|| {
        shell::com();
        let known = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads].iter().filter_map(|id| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(shell::taken) }.map(PathBuf::from));
        // Where Windows says they are, for example in OneDrive, and where they usually are.
        let usual = ["Desktop", "Documents", "Downloads"].map(|name| home().join(name));
        let mut seen = std::collections::HashSet::new();
        let mut next: std::collections::VecDeque<(PathBuf, u32)> = known.chain(usual).filter(|path| path.is_dir() && seen.insert(path.to_string_lossy().to_lowercase())).map(|path| (path, 0)).collect();
        let mut all = Vec::new();
        while let Some((place, deep)) = next.pop_front() {
            for one in std::fs::read_dir(place).into_iter().flatten().flatten() {
                let name = one.file_name().to_string_lossy().into_owned();
                let Ok(about) = one.file_type() else { continue };
                if name.starts_with(['.', '~', '$']) || name == "desktop.ini" {
                    continue;
                }
                if about.is_dir() && deep < 4 && !["node_modules", "target", "build", "venv", "__pycache__", "bin", "obj"].contains(&name.as_str()) {
                    next.push_back((one.path(), deep + 1));
                }
                all.push((fold(&name), one.path()));
            }
            if all.len() > 30_000 {
                break;
            }
        }
        lock(&KAVRA.names).1 = all;
        news();
    });
}

fn place(path: &std::path::Path) -> String {
    let text = path.parent().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default();
    let home = home().to_string_lossy().into_owned();
    text.strip_prefix(&home).map(|rest| rest.trim_start_matches('\\').to_string()).filter(|rest| !rest.is_empty()).unwrap_or(text)
}

fn projects() -> Vec<Found> {
    let mut seen = std::collections::HashSet::new();
    let sessions = lock(&KAVRA.facts).snapshot.sessions.clone();
    let all = sessions.into_iter().filter(|work| !work.cwd.is_empty() && seen.insert(work.cwd.to_lowercase()));
    all.map(|work| {
        let name = work.cwd.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(&work.cwd).to_string();
        Found { title: name, about: format!("{}, {}", work.tool.title(), words::ago(work.at)), face: Face::Sign("folder"), act: Act::Open(PathBuf::from(&work.cwd)), score: 0 }
    })
    .collect()
}

fn app(pin: &Pin, score: u32) -> Found {
    Found { title: pin.name.clone(), about: l("App", "Uygulama").into(), face: Face::App(pin.key.clone()), act: Act::Run(pin.clone()), score }
}

fn tiles(settings: &Settings) -> Vec<Found> {
    let used = usage();
    let pins = settings.pins.clone().unwrap_or_default();
    let known = lock(&KAVRA.known).clone();
    let mut all: Vec<Pin> = known.iter().filter(|pin| used.contains_key(&pin.key)).cloned().collect();
    all.sort_by_key(|pin| std::cmp::Reverse(used.get(&pin.key).copied().unwrap_or(0)));
    for pin in pins.iter().chain(known.iter()) {
        if !all.iter().any(|old| old.key == pin.key) {
            all.push(pin.clone());
        }
    }
    all.truncate(COLUMNS * 2);
    all.iter().map(|pin| app(pin, 0)).collect()
}

fn find(text: &str, settings: &Settings) -> Vec<Found> {
    let asked = fold(text.trim());
    let mut all: Vec<Found> = Vec::new();
    if asked.is_empty() {
        return all;
    }
    if let Some(value) = sum(text) {
        let (whole, digits) = (value.fract().abs() < 1e-9, if value.abs() < 0.01 { 6 } else { 4 });
        let mut shown = number(value, if whole { 0 } else { digits }, words::turkish());
        if !whole {
            shown = shown.trim_end_matches('0').to_string();
        }
        all.push(Found { title: shown.clone(), about: l("Enter copies it", "Enter'a basınca kopyalanır").into(), face: Face::Sheet("=".into()), act: Act::Copy(shown), score: 500 });
    }
    if let Some(page) = page(text.trim()) {
        all.push(Found { title: text.trim().into(), about: l("Open this page", "Bu sayfayı aç").into(), face: Face::Sheet("WWW".into()), act: Act::Web(page), score: 400 });
    }
    let used = usage();
    let known = lock(&KAVRA.known).clone();
    all.extend(known.iter().filter_map(|pin| {
        let fits = score(&fold(&pin.name), &asked);
        (fits > 0).then(|| app(pin, fits * 2 + used.get(&pin.key).copied().unwrap_or(0).min(20) * 3 + 6))
    }));
    // Letters that are only spread over a name count when nothing better is there.
    if all.iter().any(|found| found.score >= 100) {
        all.retain(|found| found.score >= 100);
    }
    all.extend(tools().into_iter().filter_map(|(name, open)| {
        let fits = score(&fold(name), &asked);
        (fits >= 50).then(|| Found { title: name.into(), about: "Windows".into(), face: Face::Sign("gear"), act: Act::Start(open.into()), score: fits * 2 })
    }));
    if settings.find_projects {
        all.extend(projects().into_iter().filter_map(|found| {
            let fits = score(&fold(&found.title), &asked);
            (fits >= 50).then(|| Found { score: fits * 2 + 3, ..found })
        }));
    }
    if settings.find_files && asked.chars().count() > 1 {
        let names = lock(&KAVRA.names);
        let mut files: Vec<(u32, &PathBuf)> = names.1.iter().filter_map(|(name, path)| Some((score(name, &asked), path)).filter(|(fits, _)| *fits >= 50)).collect();
        files.sort_by_key(|(fits, path)| (std::cmp::Reverse(*fits), path.as_os_str().len()));
        all.extend(files.into_iter().take(4).map(|(fits, path)| {
            let end = kind(path).to_uppercase().chars().take(4).collect::<String>();
            Found { title: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(), about: place(path), face: if end.is_empty() || path.is_dir() { Face::Sign("folder") } else { Face::Sheet(end) }, act: Act::Open(path.clone()), score: fits }
        }));
    }
    all.sort_by_key(|found| std::cmp::Reverse(found.score));
    all.truncate(6);
    let name = match settings.engine.as_str() {
        "bing" => "Bing",
        "duck" => "DuckDuckGo",
        "yandex" => "Yandex",
        _ => "Google",
    };
    all.push(Found { title: text.trim().into(), about: l(format!("Search with {name}"), format!("{name}'da ara").replace("Bing'da", "Bing'de").replace("Yandex'da", "Yandex'te")), face: Face::Sheet("WWW".into()), act: Act::Web(web(&settings.engine, text.trim())), score: 0 });
    all
}

impl Bar {
    pub fn show_launch(&mut self) {
        if self.launch.is_some() {
            return self.close_launch(true);
        }
        self.close_all();
        if self.settings.find_files {
            scan();
        }
        let front = shell::front();
        // Whoever comes from the menu of Windows goes back to the window before it.
        let before = if shell::class(front) == "Windows.UI.Core.CoreWindow" { HWND::default() } else { front };
        let tiles = tiles(&self.settings);
        self.launch = Some(Launch { text: String::new(), tiles, rows: vec![], picked: 0, spots: vec![], sure: "", before, since: Instant::now() });
        self.want_icons();
        self.show_now();
        shell::focus(self.window().0 as isize);
        self.watch_outside();
        self.wake();
    }

    pub fn close_launch(&mut self, back: bool) {
        let Some(launch) = self.launch.take() else { return };
        self.pointed = None;
        if back && !launch.before.is_invalid() && !shell::ours(launch.before) {
            shell::focus(launch.before.0 as isize);
        }
        self.decide();
        self.wake();
    }

    fn want_icons(&self) {
        let Some(launch) = &self.launch else { return };
        let all = launch.tiles.iter().chain(&launch.rows).filter_map(|found| match &found.act {
            Act::Run(pin) => Some((pin.key.clone(), pin.open.clone())),
            _ => None,
        });
        watch::want(all.collect());
    }

    pub fn renew_launch(&mut self) {
        let settings = self.settings.clone();
        if let Some(launch) = &mut self.launch {
            launch.rows = find(&launch.text, &settings);
            launch.tiles = tiles(&settings);
            launch.picked = launch.picked.min(if launch.text.trim().is_empty() { launch.tiles.len() } else { launch.rows.len() }.saturating_sub(1));
            self.dirty = true;
        }
    }

    pub fn letter(&mut self, letter: char) {
        let Some(launch) = &mut self.launch else { return };
        match letter {
            '\u{1b}' if !launch.text.is_empty() => launch.text.clear(),
            '\u{1b}' => return self.close_launch(true),
            '\r' => return self.enter(),
            '\u{8}' => drop(launch.text.pop()),
            // Ctrl and backspace take the last word.
            '\u{7f}' => {
                let short = launch.text.trim_end().rfind(' ').map_or(0, |at| at + 1);
                launch.text.truncate(short);
            }
            '\u{16}' => {
                let more = arboard::Clipboard::new().and_then(|mut board| board.get_text()).unwrap_or_default();
                launch.text.extend(more.lines().next().unwrap_or("").chars().filter(|letter| !letter.is_control()).take(200));
            }
            letter if letter.is_control() => return,
            letter if launch.text.chars().count() < 200 => launch.text.push(letter),
            _ => return,
        }
        launch.picked = 0;
        launch.sure = "";
        self.renew_launch();
        self.want_icons();
    }

    pub fn key(&mut self, key: u16) {
        let Some(launch) = &mut self.launch else { return };
        let grid = launch.text.trim().is_empty();
        let many = if grid { launch.tiles.len() } else { launch.rows.len() };
        let step = if grid { COLUMNS } else { 1 };
        let at = launch.picked;
        launch.picked = match VIRTUAL_KEY(key) {
            VK_DOWN if at + step < many => at + step,
            VK_UP => at.checked_sub(step).unwrap_or(at),
            VK_RIGHT if grid && at + 1 < many => at + 1,
            VK_LEFT if grid => at.saturating_sub(1),
            VK_TAB if many > 0 => (at + 1) % many,
            _ => at,
        };
        self.dirty = true;
    }

    fn enter(&mut self) {
        let act = self.launch.as_ref().and_then(|launch| if launch.text.trim().is_empty() { &launch.tiles } else { &launch.rows }.get(launch.picked)).map(|found| found.act.clone());
        if let Some(act) = act {
            self.pick(act);
        }
    }

    /// Does what was chosen and closes, unless it has to ask once more.
    pub fn pick(&mut self, act: Act) {
        if let Act::Power(what) = act {
            let Some(launch) = &mut self.launch else { return };
            if ["restart", "off"].contains(&what) && launch.sure != what {
                launch.sure = what;
                self.dirty = true;
                return;
            }
        }
        self.close_launch(false);
        self.act(act);
    }

    /// The window lost the keyboard, so somebody went on elsewhere.
    pub fn blur(&mut self) {
        if self.launch.as_ref().is_some_and(|launch| launch.since.elapsed() > Duration::from_millis(400)) {
            self.close_launch(false);
        }
    }

    pub fn launch_area(&self) -> Area {
        let (x, _) = self.place(Kind::Start).or(self.place(Kind::Island)).unwrap_or((self.wide() / 2.0, 0.0));
        let wide = WIDE.min(self.wide() - 24.0);
        let left = if self.place(Kind::Start).is_some() { x - 12.0 } else { x - wide + 90.0 };
        let floor = self.floor() - self.edge() - self.tall() - 12.0;
        let tall = TALL.min(floor - 12.0);
        Area::new(left.clamp(12.0, (self.wide() - wide - 12.0).max(12.0)).round(), (floor - tall).round(), wide, tall)
    }

    pub fn draw_launch(&mut self) {
        let Some(mut launch) = self.launch.take() else { return };
        launch.spots.clear();
        let area = self.launch_area();
        // The mouse may cross the gap to the bar.
        self.paint.fill(Area::new(area.x, area.y + area.h, area.w, 14.0), 0.0, Colour(0, 0.0042));
        self.paint.shadow(area, 22.0, 18.0, 0.45);
        self.paint.fill(area, 22.0, Colour(0x0b0d13, 1.0));
        self.paint.frame(area, 22.0, 1.0, Colour(0xffffff, 0.09));
        let (left, wide) = (area.x + 22.0, area.w - 44.0);

        let field = Area::new(left, area.y + 20.0, wide, 46.0);
        self.paint.fill(field, 14.0, Colour(0xffffff, 0.08));
        sign(&self.paint, "find", Area::new(field.x + 8.0, field.y, 34.0, field.h), DIM);
        let line = Area::new(field.x + 46.0, field.y, field.w - 60.0, field.h);
        if launch.text.is_empty() {
            self.paint.text(l("Search apps, projects, files, or type a sum", "Uygulama, proje, dosya ara ya da hesap yaz"), line, font(15.0, 400), DIM);
        }
        let end = self.paint.measure(&launch.text, font(15.0, 500), 4000.0).0;
        let over = (end - line.w + 4.0).max(0.0);
        self.paint.clip(line);
        self.paint.text(&launch.text, Area { x: line.x - over, w: end + 40.0, ..line }, font(15.0, 500), LIGHT);
        self.paint.unclip();
        self.paint.fill(Area::new(line.x + end - over + 1.0, field.y + 13.0, 1.5, 20.0), 0.0, ICE);

        let mut y = field.y + field.h + 16.0;
        if launch.text.trim().is_empty() {
            self.paint.text(l("Your apps", "Uygulamaların"), Area::new(left, y, wide, 16.0), font(12.0, 500), DIM);
            y += 22.0;
            let cell = wide / COLUMNS as f32;
            for (at, found) in launch.tiles.clone().iter().enumerate() {
                let place = Area::new(left + (at % COLUMNS) as f32 * cell, y + (at / COLUMNS) as f32 * 88.0, cell, 84.0);
                let picked = at == launch.picked;
                self.spot(&mut launch, place, at, found, picked);
                self.draw_face(&found.face, Area::new(place.x + (cell - 40.0) / 2.0, place.y + 10.0, 40.0, 40.0));
                self.paint.text(&found.title, Area::new(place.x + 5.0, place.y + 56.0, cell - 10.0, 18.0), font(11.5, 400).side(Side::Middle), LIGHT);
            }
            y += launch.tiles.len().div_ceil(COLUMNS) as f32 * 88.0 + 8.0;
            let projects = if self.settings.find_projects { projects() } else { vec![] };
            if !projects.is_empty() && y + 70.0 < area.y + area.h - 54.0 {
                self.paint.text(l("Your projects", "Projelerin"), Area::new(left, y, wide, 16.0), font(12.0, 500), DIM);
                let cell = wide / 3.0;
                for (at, found) in projects.iter().take(3).enumerate() {
                    let place = Area::new(left + at as f32 * cell, y + 20.0, cell - 6.0, 46.0);
                    self.spot(&mut launch, place, usize::MAX, found, false);
                    self.draw_face(&found.face, Area::new(place.x + 8.0, place.y + 9.0, 28.0, 28.0));
                    self.paint.text(&found.title, Area::new(place.x + 42.0, place.y + 6.0, place.w - 48.0, 18.0), font(12.5, 500), LIGHT);
                    self.paint.text(&found.about, Area::new(place.x + 42.0, place.y + 24.0, place.w - 48.0, 15.0), font(10.5, 400), DIM);
                }
            }
        } else {
            for (at, found) in launch.rows.clone().iter().enumerate() {
                let place = Area::new(left, y + at as f32 * 45.0, wide, 43.0);
                let picked = at == launch.picked;
                self.spot(&mut launch, place, at, found, picked);
                self.draw_face(&found.face, Area::new(place.x + 10.0, place.y + 7.5, 28.0, 28.0));
                self.paint.text(&found.title, Area::new(place.x + 50.0, place.y, place.w * 0.58 - 50.0, place.h), font(14.0, 500), LIGHT);
                self.paint.text(&found.about, Area::new(place.x + place.w * 0.58 + 8.0, place.y, place.w * 0.42 - 20.0, place.h), font(12.0, 400).side(Side::Right), DIM);
            }
        }

        let foot = area.y + area.h - 48.0;
        self.paint.fill(Area::new(left, foot - 8.0, wide, 1.0), 0.0, Colour(0xffffff, 0.08));
        let mut x = left - 10.0;
        for (what, text) in [("lock", l("Lock", "Kilitle")), ("sleep", l("Sleep", "Uyku")), ("restart", l("Restart", "Yeniden başlat")), ("off", l("Shut down", "Kapat"))] {
            let sure = launch.sure == what;
            let text = if sure { l("Press again", "Bir daha bas") } else { text };
            let wide = self.paint.measure(text, font(12.0, 500), 300.0).0 + 22.0;
            let place = Area::new(x, foot, wide, 30.0);
            if self.pointed == Some(launch.spots.len()) {
                self.paint.fill(place, 9.0, Colour(0xffffff, 0.1));
            }
            launch.spots.push(Spot { name: what.into(), area: place, act: Some(Act::Power(what)), hint: String::new() });
            self.paint.text(text, place, font(12.0, 500).side(Side::Middle), if sure { EMBER } else { DIM });
            x += wide + 2.0;
        }
        let place = Area::new(left + wide - 34.0, foot, 34.0, 30.0);
        if self.pointed == Some(launch.spots.len()) {
            self.paint.fill(place, 9.0, Colour(0xffffff, 0.1));
        }
        launch.spots.push(Spot { name: "gear".into(), area: place, act: Some(Act::Customize), hint: String::new() });
        sign(&self.paint, "gear", place, DIM);
        self.launch = Some(launch);
    }

    fn spot(&mut self, launch: &mut Launch, place: Area, at: usize, found: &Found, picked: bool) {
        let on = self.pointed == Some(launch.spots.len());
        if on || picked {
            self.paint.fill(place, 11.0, Colour(0xffffff, if on { 0.12 } else { 0.08 }));
        }
        let name = if at == usize::MAX { "project" } else { "found" };
        launch.spots.push(Spot { name: format!("{name} {}", found.title), area: place, act: Some(found.act.clone()), hint: String::new() });
    }

    fn draw_face(&mut self, face: &Face, area: Area) {
        match face {
            Face::App(key) => {
                let pixels = self.icon_of(key);
                match pixels.and_then(|pixels| self.paint.picture(&format!("find {} {key}", area.w), &pixels, area.w)) {
                    Some(picture) => self.paint.put(&picture, area, 1.0),
                    None => self.paint.fill(area, area.w * 0.24, Colour(0xffffff, 0.1)),
                }
            }
            Face::Sheet(end) => {
                self.paint.fill(Area::new(area.x + area.w * 0.1, area.y, area.w * 0.8, area.h), 5.0, Colour(0xffffff, 0.15));
                self.paint.text(end, area, font(8.5, 700).side(Side::Middle), AMBER);
            }
            Face::Sign(name) => sign(&self.paint, name, area, AMBER),
        }
    }

    /// What Kavra's search can do and nothing else on the bar.
    pub fn launched(&mut self, act: Act) {
        match act {
            Act::Run(pin) => aside(move || {
                count(&pin.key);
                if !shell::open(&pin.open) {
                    note(&format!("could not open {}", pin.name));
                }
            }),
            Act::Web(page) | Act::Start(page) => aside(move || {
                shell::open(&page);
            }),
            Act::Copy(text) => {
                let done = arboard::Clipboard::new().and_then(|mut board| board.set_text(text.clone())).is_ok();
                *lock(&KAVRA.notice) = done.then(|| l(format!("Copied: {text}"), format!("Kopyalandı: {text}")));
                news();
            }
            Act::Power("lock") => shell::lock_desk(),
            Act::Power(what) => aside(move || {
                use std::os::windows::process::CommandExt;
                let mut command = match what {
                    "sleep" => std::process::Command::new("rundll32.exe"),
                    _ => std::process::Command::new("shutdown.exe"),
                };
                command.args(match what {
                    "sleep" => &["powrprof.dll,SetSuspendState", "0,1,0"][..],
                    "restart" => &["/r", "/t", "0"][..],
                    _ => &["/s", "/hybrid", "/t", "0"][..],
                });
                if let Err(trouble) = command.creation_flags(0x0800_0000).spawn() {
                    note(&format!("power: {trouble}"));
                }
            }),
            _ => {}
        }
    }
}

// ---- the Windows key

/// Our own keys carry this, so the hook lets them pass.
const OURS: usize = 0x4b61_7672;
/// The Windows key that is down and that Windows does not know of yet, and when it last said so.
static HELD: AtomicU32 = AtomicU32::new(0);
static SAID: AtomicU32 = AtomicU32::new(0);
/// It was used up by a shortcut of ours, so its end is not for Windows either.
static USED: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);

fn wanted() -> bool {
    // Windows waits for every key, so this never waits for anybody.
    if let Ok(settings) = KAVRA.settings.try_lock() {
        WANTED.store(settings.taskbar && settings.launcher && settings.winkey, Relaxed);
    }
    WANTED.load(Relaxed) && !KAVRA.full.load(Relaxed) && KAVRA.peek.load(Relaxed) <= chrono::Local::now().timestamp()
}

fn open_search() {
    let _ = unsafe { PostMessageW(Some(HWND(KAVRA.bar.load(Relaxed) as *mut _)), LAUNCH, WPARAM(0), LPARAM(0)) };
}

/// Says a key again after the Windows key, in the right order.
fn say_again(windows: u32, key: &KBDLLHOOKSTRUCT) {
    let press = |code: u32, scan: u32, more: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(code as u16), wScan: scan as u16, dwFlags: if more { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: OURS, ..Default::default() } } };
    let all = [press(windows, 0x5b, true), press(key.vkCode, key.scanCode, key.flags.0 & 1 != 0)];
    unsafe { SendInput(&all, std::mem::size_of::<INPUT>() as i32) };
}

/// The Windows key alone opens Kavra's search. Windows only hears of the key when another one follows, so its own menu cannot come up.
/// Together with another key it does what it always does.
unsafe extern "system" fn hook(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let pass = || CallNextHookEx(None, code, what, about);
    if code < 0 {
        return pass();
    }
    let key = &*(about.0 as *const KBDLLHOOKSTRUCT);
    if key.dwExtraInfo == OURS {
        return pass();
    }
    let windows = [VK_LWIN.0 as u32, VK_RWIN.0 as u32].contains(&key.vkCode);
    let down = matches!(what.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let held = HELD.load(Relaxed);
    if windows && down {
        if held == 0 {
            // Already down for Windows, or for a shortcut of ours.
            if USED.load(Relaxed) && key.time.wrapping_sub(SAID.load(Relaxed)) < 1500 {
                SAID.store(key.time, Relaxed);
                return LRESULT(1);
            }
            USED.store(false, Relaxed);
            if GetAsyncKeyState(key.vkCode as i32) < 0 || !wanted() {
                return pass();
            }
            HELD.store(key.vkCode, Relaxed);
        }
        SAID.store(key.time, Relaxed);
        return LRESULT(1);
    }
    if windows {
        if held != 0 {
            HELD.store(0, Relaxed);
            open_search();
            return LRESULT(1);
        }
        return if USED.swap(false, Relaxed) { LRESULT(1) } else { pass() };
    }
    if held == 0 || !down {
        return pass();
    }
    HELD.store(0, Relaxed);
    // A key that is held repeats itself. One that has been silent for long was let go where nobody saw it, such as on the lock screen.
    if key.time.wrapping_sub(SAID.load(Relaxed)) > 1500 {
        return pass();
    }
    match key.vkCode as u8 {
        b'L' => {
            // Windows keeps this one for itself and may not take it from a program.
            USED.store(true, Relaxed);
            std::thread::spawn(shell::lock_desk);
        }
        // The other way into the search of Windows.
        b'S' if [VK_SHIFT, VK_CONTROL, VK_MENU].iter().all(|other| GetAsyncKeyState(other.0.into()) >= 0) => {
            USED.store(true, Relaxed);
            open_search();
        }
        _ => say_again(held, key),
    }
    LRESULT(1)
}

pub fn start() {
    // Windows waits for this thread with every key, so it does nothing else.
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let place = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0).map_err(|trouble| note(&format!("windows key: {trouble}"))).ok();
        let mut now = place();
        // After a slow moment, such as waking from sleep, Windows drops a hook without a word. So it is put in place again and again.
        SetTimer(None, 0, 20_000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_TIMER && HELD.load(Relaxed) == 0 {
                if let Some(old) = now.take() {
                    let _ = UnhookWindowsHookEx(old);
                }
                now = place();
            }
        }
    });
}

/// Over a program that runs as administrator Kavra does not hear the keys. When the menu of Windows comes up there, the search takes its place.
pub fn replace(front: HWND) {
    if shell::class(front) != "Windows.UI.Core.CoreWindow" || !wanted() {
        return;
    }
    let mut id = 0;
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(front, Some(&mut id)) };
    let program = shell::file_of(id).unwrap_or_default().to_lowercase();
    if ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "searchui.exe"].iter().any(|name| program.ends_with(name)) {
        // Once is enough. If the menu will not go, it is better left alone than flickering.
        static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
        if lock(&LAST).replace(Instant::now()).is_some_and(|time| time.elapsed() < Duration::from_secs(2)) {
            return;
        }
        // The same key sends the menu away again. Only then does Windows give the keyboard to somebody else.
        let press = |flags: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_LWIN, wScan: 0x5b, dwFlags: KEYEVENTF_EXTENDEDKEY | flags, dwExtraInfo: OURS, ..Default::default() } } };
        unsafe { SendInput(&[press(KEYBD_EVENT_FLAGS(0)), press(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32) };
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(30));
            if shell::front() != front {
                break;
            }
        }
        let _ = unsafe { PostMessageW(Some(HWND(KAVRA.bar.load(Relaxed) as *mut _)), LAUNCH, WPARAM(1), LPARAM(0)) };
    }
}
