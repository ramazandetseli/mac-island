//! The bar itself: one window that is only as big as what it shows, drawn only when something changes.
use crate::config::{folder, home, note, Pin, Settings};
use crate::launch::Launch;
use crate::quick::Part;
use crate::paint::{font, Area, Colour, Font, Ink, Paint, Pixels, Side, Step, AMBER, DIM, EMBER, ICE, LIGHT};
use crate::words::{self, l};
use crate::{city, lock, media, news, phone, files, shell, taskbar, update, watch, App, Facts, Stage, Window, KAVRA, LAUNCH, LOOK, NEWS, PHONE, SETTINGS};
use kavra_core::choices::Target;
use kavra_core::door::{Answer, Ask};
use kavra_core::market::Quote;
use kavra_core::dock::{Kind, Lens, Row, Shape, Spring};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;

/// So thin that nobody sees it, but it keeps the mouse.
const GLASS: Colour = Colour(0, 0.0042);

const CLOCK: usize = 1;
const LOW: usize = 2;
const OUTSIDE: usize = 3;
const GONE: usize = 4;
const NOTE: usize = 5;
const DONE: usize = 6;
const SNOW: usize = 7;
/// It snows for a while, and then only the snow on the bar stays. So it costs next to nothing.
const SNOWS: Duration = Duration::from_secs(25);
const RESTS: Duration = Duration::from_secs(600);

enum Event {
    Move,
    Leave,
    Down,
    Up,
    Lost,
    Menu,
    Middle,
    /// The wheel: lines up or down.
    Wheel(i32),
    Letter(char),
    Key(u16),
    /// The keyboard went to another window.
    Blur,
    /// Kavra's search. It stays open when it is there already and only takes the place of the menu of Windows.
    Launch(bool),
    Tick(usize),
    News,
    Settings,
    Theme,
    /// Files, and where they fell.
    Drop(Vec<PathBuf>, (i32, i32)),
    Quit,
}

thread_local! {
    // Windows may call the window while the bar is drawing, so what it says waits here.
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}
static CREATED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn hear(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let event = match message {
        WM_MOUSEMOVE => Event::Move,
        WM_MOUSELEAVE => Event::Leave,
        WM_LBUTTONDOWN => Event::Down,
        WM_LBUTTONUP => Event::Up,
        WM_CAPTURECHANGED => Event::Lost,
        WM_RBUTTONUP => Event::Menu,
        WM_MBUTTONUP => Event::Middle,
        WM_MOUSEWHEEL => Event::Wheel(-i32::from((first.0 >> 16) as i16) / 40),
        WM_TIMER => Event::Tick(first.0),
        WM_SETTINGCHANGE | WM_TIMECHANGE => Event::Theme,
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            KAVRA.moved.store(true, Relaxed);
            watch::stir();
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let drop = HDROP(first.0 as *mut _);
            let count = DragQueryFileW(drop, u32::MAX, None);
            let paths = (0..count).map(|at| {
                let mut buffer = [0u16; 1024];
                let size = DragQueryFileW(drop, at, Some(&mut buffer)) as usize;
                PathBuf::from(String::from_utf16_lossy(&buffer[..size]))
            });
            let paths = paths.collect();
            let mut spot = POINT::default();
            GetCursorPos(&mut spot).unwrap_or_default();
            DragFinish(drop);
            Event::Drop(paths, (spot.x, spot.y))
        }
        WM_CLOSE => Event::Quit,
        WM_CHAR => match char::from_u32(first.0 as u32) {
            Some(letter) => Event::Letter(letter),
            None => return LRESULT(0),
        },
        WM_KEYDOWN => Event::Key(first.0 as u16),
        WM_KILLFOCUS => Event::Blur,
        LAUNCH => Event::Launch(first.0 == 1),
        WM_ENDSESSION if first.0 != 0 => {
            taskbar::restore();
            return LRESULT(0);
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        NEWS => Event::News,
        SETTINGS => Event::Settings,
        LOOK | PHONE => {
            if message == LOOK { update::look() } else { phone::reload() }
            return LRESULT(0);
        }
        _ if message == CREATED.load(Relaxed) => {
            // Explorer started again and forgot the room that the bar keeps.
            KAVRA.moved.store(true, Relaxed);
            watch::stir();
            return LRESULT(0);
        }
        _ => return DefWindowProcW(window, message, first, second),
    };
    EVENTS.with_borrow_mut(|events| events.push_back(event));
    LRESULT(0)
}

/// What a click does.
#[derive(Clone, Debug)]
pub enum Act {
    Launch(String),
    Focus(isize),
    Pin(String, bool),
    Close(Vec<isize>),
    Press(&'static str),
    Play(&'static str),
    Folder(String),
    Peek,
    Share,
    Settings,
    /// The Kavra bar alone, or an island on the Windows taskbar.
    Mode(bool),
    Update,
    Later,
    /// The next page of the tour.
    Next,
    Phone,
    /// Claude Code's questions on the island, from the tour.
    Connect,
    /// The tour again, from its first page.
    Tour,
    /// The phone page of the settings.
    Connection,
    /// Turns a feature on or off, by the name it has in the settings.
    Flip(&'static str),
    Allow,
    Refuse,
    /// Leaves the question to the terminal.
    Terminal,
    Choose(usize),
    Chosen,
    Make(Target),
    /// Puts the dropped files, or what was made of them, on the shelf.
    Keep,
    /// Opens a file or a folder.
    Open(PathBuf),
    Show(PathBuf),
    /// Kavra's own search.
    Find,
    Run(Pin),
    Web(String),
    /// A page of the Windows settings, or a tool.
    Start(String),
    Copy(String),
    Power(&'static str),
    /// The search page of the settings.
    Customize,
    /// Files on the shelf, that can be carried away.
    Shelf(Vec<PathBuf>),
    Clear,
    /// Never offer this version again.
    Skip,
    /// Closes the live screen.
    Dark,
    /// A slider: the volume of one app by its key, or of everything.
    Slide(Option<String>),
    Mute(Option<String>, bool),
    /// Plays through another speaker.
    Out(String),
    Radio(bool),
    /// Opens a wireless network in the list, or joins a known one.
    Air(kavra_core::air::Air),
    Join,
    /// Leaves the network.
    Part,
    /// Shows the typed password, or dots.
    Seen,
    /// The newer version, from the line at the top of the panel. True installs it at once.
    Ready(bool),
    /// Installs Claude Code or signs in, in a window of its own.
    Claude,
    /// Never offer that again.
    NoClaude,
    /// The form for ideas and bug reports, in the settings.
    Word,
    Quit,
}

/// A part of the panel or a menu that takes the mouse.
#[derive(Clone, Debug)]
pub struct Spot {
    pub name: String,
    pub area: Area,
    pub act: Option<Act>,
    /// What the panel's last line says while the mouse is here.
    pub hint: String,
}

struct Menu {
    kind: Kind,
    rows: Vec<Option<(String, Act)>>,
    area: Area,
    spots: Vec<Spot>,
}

struct Held {
    key: String,
    from: (f32, f32),
    moving: bool,
    out: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Under {
    Nothing,
    Bar,
    Start,
    App(String),
    Island,
    Tray,
    Clock,
    Desk,
    Launch(Option<usize>),
    Quick(Option<usize>),
    Row(usize),
    Panel(Option<usize>),
}

pub struct Bar {
    window: HWND,
    pub paint: Paint,
    pub settings: Settings,
    stage: Stage,
    apps: Vec<App>,
    icons: HashMap<String, Option<Arc<Pixels>>>,
    pub marks: HashMap<String, Arc<Pixels>>,
    pub facts: Facts,
    pub song: Option<media::Song>,
    pub said: Option<String>,
    pub offer: Option<update::Offer>,
    notice: Option<String>,
    pub door: Door,
    pub hole: Option<files::Hole>,
    pub launch: Option<Launch>,
    pub quick: Option<crate::quick::Quick>,
    pub shelf: Vec<PathBuf>,
    /// When it last began to snow.
    snowing: Instant,
    born: Instant,
    pub quotes: Vec<Quote>,
    /// The files on the shelf under the pressed mouse.
    carried: Option<(Vec<PathBuf>, (f32, f32))>,
    light: bool,

    pill: Vec<(String, String, Colour)>,
    time: (String, String),
    widths: (f32, f32),
    pub tray: crate::tray::Tray,
    icon: f32,
    row: Row,
    left: f32,

    grow: Spring,
    down: Spring,
    rise: Spring,
    mouse: Option<(f32, f32)>,
    tracked: bool,
    named: Option<Kind>,
    pressed: Option<Under>,
    held: Option<Held>,
    menu: Option<Menu>,
    hop: Option<(String, Instant)>,
    pub panel_open: bool,
    pub panel_tall: f32,
    pub spots: Vec<Spot>,
    pub pointed: Option<usize>,

    near: bool,
    touched: Option<Instant>,
    left_at: Option<Instant>,
    leaving: bool,
    shown: bool,
    last: Instant,
    busy: bool,
    pub dirty: bool,
    origin: (f32, f32),
}

/// What Claude Code asks, and how far the answer is.
#[derive(Default)]
pub struct Door {
    pub asks: Vec<Ask>,
    pub page: usize,
    pub ticks: Vec<usize>,
    /// The person said once that the command may delete.
    pub sure: bool,
    pub scroll: usize,
    replies: serde_json::Map<String, serde_json::Value>,
    since: Option<Instant>,
}

struct Look {
    back: Ink,
    rim: Colour,
    shine: Colour,
    ink: Colour,
    faint: Colour,
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        shell::com();
        // Files are carried from the shelf with this.
        let _ = OleInitialize(None);
        let program = GetModuleHandleW(None)?.into();
        CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        let class = WNDCLASSW { lpfnWndProc: Some(hear), hInstance: program, lpszClassName: w!("KavraBar"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        RegisterClassW(&class);
        let styles = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let window = CreateWindowExW(styles, w!("KavraBar"), w!("Kavra Bar"), WS_POPUP, 0, 0, 1, 1, None, None, Some(program), None)?;
        // Windows asks a program that runs as administrator to say who else may talk to it. Explorer's drag and drop needs this.
        DragAcceptFiles(window, true);
        KAVRA.bar.store(window.0 as isize, Relaxed);

        let settings = lock(&KAVRA.settings).clone();
        let stage = watch::stage(settings.taskbar);
        *lock(&KAVRA.stage) = stage;
        let mut bar = Bar::new(window, settings, stage)?;
        bar.snow();
        watch::listen();
        watch::start();
        bar.tick_clock();
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            while let Some(event) = EVENTS.with_borrow_mut(|events| events.pop_front()) {
                bar.take(event);
            }
            if bar.busy || bar.dirty {
                bar.frame();
                if bar.busy {
                    // Waits for the screen's next picture, so a movement costs one drawing for each.
                    let _ = DwmFlush();
                }
            } else {
                let _ = WaitMessage();
            }
        }
    }
}

/// Work that asks Windows for something can take a while, so it runs beside the bar.
pub fn aside(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        shell::com();
        work();
    });
}

impl Bar {
    fn new(window: HWND, settings: Settings, stage: Stage) -> Result<Bar> {
        let mut bar = Bar {
            window,
            paint: Paint::new()?,
            panel_open: settings.welcome,
            settings,
            stage,
            apps: vec![],
            icons: HashMap::new(),
            marks: HashMap::new(),
            facts: Facts::default(),
            song: None,
            said: None,
            offer: None,
            notice: None,
            door: Door::default(),
            hole: None,
            launch: None,
            quick: None,
            shelf: vec![],
            snowing: Instant::now(),
            born: Instant::now(),
            quotes: vec![],
            carried: None,
            light: shell::light(),
            pill: vec![],
            time: Default::default(),
            widths: (54.0, 0.0),
            tray: Default::default(),
            icon: 34.0,
            row: Row::default(),
            left: 0.0,
            grow: Spring::new(420.0, 38.0),
            down: Spring::new(260.0, 32.0),
            rise: Spring::new(300.0, 27.0),
            mouse: None,
            tracked: false,
            named: None,
            pressed: None,
            held: None,
            menu: None,
            hop: None,
            panel_tall: 262.0,
            spots: vec![],
            pointed: None,
            near: false,
            touched: None,
            left_at: None,
            leaving: false,
            shown: false,
            last: Instant::now(),
            busy: false,
            dirty: true,
            origin: (0.0, 0.0),
        };
        if bar.panel_open {
            bar.rise.goal = 1.0;
            bar.busy = true;
        }
        bar.arrange();
        Ok(bar)
    }

    pub fn wide(&self) -> f32 {
        (self.stage.screen.right - self.stage.screen.left) as f32 / self.stage.scale
    }

    pub fn floor(&self) -> f32 {
        (self.stage.floor - self.stage.screen.top) as f32 / self.stage.scale
    }

    /// The space under the bar.
    pub fn edge(&self) -> f32 {
        if self.stage.small.is_some() { 0.0 } else { 8.0 }
    }

    pub fn tall(&self) -> f32 {
        self.stage.small.map_or(self.icon + 18.0, |(_, tall)| tall as f32 / self.stage.scale)
    }

    pub fn wake(&mut self) {
        if !self.busy {
            self.busy = true;
            self.last = Instant::now();
        }
    }

    fn timer(&self, id: usize, wait: u32) {
        unsafe { SetTimer(Some(self.window), id, wait, None) };
    }

    fn stop(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.window), id);
        }
    }

    fn tick_clock(&mut self) {
        let now = chrono::Local::now();
        let rest = 60_000 - (now.timestamp_millis() % 60_000) as u32;
        self.timer(CLOCK, rest + 40);
        let time = (words::clock(now), words::date(now));
        if time != self.time {
            self.time = time;
            self.arrange();
        }
    }

    /// Where everything is when nothing is magnified.
    fn arrange(&mut self) {
        let now = chrono::Local::now().timestamp();
        self.pill.clear();
        if crate::live::watched() {
            self.pill.push((String::new(), l("Your phone is watching", "Telefon izliyor").into(), AMBER));
        } else if let Some(notice) = &self.notice {
            self.pill.push((String::new(), notice.clone(), ICE));
        } else if !self.door.asks.is_empty() && !self.panel_open {
            self.pill.push((String::new(), l("Claude asks", "Claude soruyor").into(), AMBER));
        } else if self.settings.limits {
            for left in self.facts.lefts.iter().take(3) {
                if let Some(least) = left.least(now) {
                    self.pill.push((left.tool.clone(), words::percent(least), tint(least)));
                }
            }
        }
        if self.pill.is_empty() {
            let total: u64 = self.facts.snapshot.rows.iter().map(|row| row.today.fresh()).sum();
            self.pill.push((String::new(), if total > 0 { words::short(total) } else { "Kavra".into() }, LIGHT));
        }
        let mut width = 24.0 + 10.0 * (self.pill.len() - 1) as f32;
        for (tool, text, _) in self.pill.clone() {
            width += self.paint.measure(&text, font(12.0, 600), 400.0).0 + if tool.is_empty() { 0.0 } else { self.mark_width(&tool) + 5.0 };
        }
        let clock = self.paint.measure(&self.time.0.clone(), font(13.0, 600), 400.0).0.max(self.paint.measure(&self.time.1.clone(), font(11.0, 400), 400.0).0) + 6.0;
        self.widths = (width.ceil().max(54.0), clock.ceil());
        let tray = self.tray_width();
        self.icon = self.settings.icon as f32;
        loop {
            let whole = self.stage.small.is_none();
            let shape = Shape {
                icon: self.icon,
                gap: self.settings.gap as f32,
                start: whole && self.settings.start,
                island: (!whole || self.settings.island).then_some(self.widths.0),
                tray: tray.filter(|_| whole && self.settings.tray),
                clock: (whole && self.settings.clock).then_some(self.widths.1),
                desk: whole && self.settings.desk,
            };
            self.row = Row::new(if whole { self.apps.len() } else { 0 }, &shape);
            if !whole {
                self.row.items.retain(|item| item.kind == Kind::Island);
            }
            // With very many open apps the icons get smaller instead of leaving the screen.
            if self.row.width <= self.wide() - 16.0 || self.icon <= 16.0 {
                break;
            }
            self.icon -= 1.0;
        }
        self.left = match self.stage.small {
            // The right end of the island touches the icons beside the clock.
            Some((right, _)) => (right - self.stage.screen.left) as f32 / self.stage.scale - self.row.items.last().map_or(0.0, |item| item.to),
            None => ((self.wide() - self.row.width) / 2.0).round(),
        };
        self.dirty = true;
    }

    /// Signal, speaker and battery stand side by side. What this computer does not have takes no room.
    fn tray_width(&mut self) -> Option<f32> {
        let share = self.tray.battery.map(|(left, _)| self.paint.measure(&words::percent(left), font(11.0, 600), 100.0).0);
        let wide = 18.0 + self.tray.sound.map_or(0.0, |_| 24.0) + share.map_or(0.0, |text| 9.0 + 23.0 + 5.0 + text);
        (self.tray != Default::default()).then_some(wide.ceil())
    }

    fn mark_width(&mut self, tool: &str) -> f32 {
        if self.marks.contains_key(tool) { 16.0 } else { self.paint.measure(&title(&self.facts, tool), font(10.0, 600), 200.0).0 }
    }

    fn lens(&self) -> Lens {
        Lens { mouse: self.mouse.map(|(x, _)| x - self.left), more: (self.settings.grow as f32 - 1.0) * self.grow.value, reach: self.icon * 2.6 + self.settings.gap as f32 }
    }

    /// The left end and the width of a thing on the bar, as it is now.
    pub fn place(&self, kind: Kind) -> Option<(f32, f32)> {
        let item = self.row.items.iter().find(|item| item.kind == kind)?;
        let lens = self.lens();
        let (from, to) = (self.left + lens.place(&self.row, item.from), self.left + lens.place(&self.row, item.to));
        Some((from, to - from))
    }

    fn ends(&self) -> (f32, f32) {
        let lens = self.lens();
        (self.left + lens.place(&self.row, 0.0), self.left + lens.place(&self.row, self.row.width))
    }

    /// The part of the screen above and on the bar that belongs to it while icons may grow.
    fn zone(&self) -> Area {
        if self.stage.small.is_some() {
            let (x, wide) = self.place(Kind::Island).unwrap_or_default();
            return Area::new(x, self.floor() - self.tall(), wide, self.tall());
        }
        let (from, to) = self.ends();
        let tall = if self.grow.goal > 0.0 || self.grow.value > 0.0 { self.tall().max(self.icon * self.settings.grow as f32 + 11.0) } else { self.tall() };
        let top = self.floor() - self.edge() - tall - 4.0;
        Area::new(from - 6.0, top, to - from + 12.0, self.floor() - top)
    }

    pub fn cursor(&self) -> (POINT, f32, f32) {
        let mut point = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut point);
        }
        (point, (point.x - self.stage.screen.left) as f32 / self.stage.scale, (point.y - self.stage.screen.top) as f32 / self.stage.scale)
    }

    pub fn under(&self, x: f32, y: f32) -> Under {
        if let Some(quick) = self.quick.as_ref().filter(|_| self.quick_area().holds(x, y)) {
            return Under::Quick(quick.spots.iter().rposition(|spot| spot.area.holds(x, y)));
        }
        if let Some(launch) = self.launch.as_ref().filter(|_| self.launch_area().holds(x, y)) {
            return Under::Launch(launch.spots.iter().position(|spot| spot.area.holds(x, y)));
        }
        if let Some(menu) = self.menu.as_ref().filter(|menu| menu.area.holds(x, y)) {
            return menu.spots.iter().position(|spot| spot.area.holds(x, y)).map_or(Under::Nothing, Under::Row);
        }
        if self.panel_open && self.rise.value > 0.6 && self.panel_area().1.holds(x, y) {
            return Under::Panel(self.spots.iter().rposition(|spot| spot.area.holds(x, y)));
        }
        if !self.zone().holds(x, y) {
            return Under::Nothing;
        }
        let half = self.settings.gap as f32 / 2.0;
        for item in &self.row.items {
            let Some((from, wide)) = self.place(item.kind) else { continue };
            if x < from - half || x > from + wide + half {
                continue;
            }
            let high = if item.grows() { wide + 11.0 } else { self.tall() };
            if y < self.floor() - self.edge() - high - 4.0 {
                return Under::Bar;
            }
            return match item.kind {
                Kind::Start => Under::Start,
                Kind::App(at) => self.apps.get(at).map_or(Under::Bar, |app| Under::App(app.key.clone())),
                Kind::Island => Under::Island,
                Kind::Tray => Under::Tray,
                Kind::Clock => Under::Clock,
                Kind::Desk => Under::Desk,
                Kind::Line => Under::Bar,
            };
        }
        Under::Bar
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Move => self.moved(),
            Event::Leave => {
                self.tracked = false;
                if self.held.is_none() {
                    self.away();
                }
            }
            Event::Down => self.press(),
            Event::Up => self.release(),
            Event::Lost => {
                self.drop_slide();
                if self.held.take().is_some_and(|held| held.moving) {
                    self.refresh();
                }
            }
            Event::Menu => self.context(),
            Event::Middle => {
                let (_, x, y) = self.cursor();
                if let Under::App(key) = self.under(x, y) {
                    self.act(Act::Launch(key));
                }
            }
            Event::Wheel(lines) => {
                if !self.turn_wheel(lines) && self.panel_open && !self.door.asks.is_empty() {
                    self.door.scroll = self.door.scroll.saturating_add_signed(lines as isize);
                    self.dirty = true;
                }
            }
            Event::Letter(letter) => {
                if !self.quick_letter(letter) {
                    self.letter(letter);
                }
            }
            Event::Key(key) => self.key(key),
            Event::Blur => {
                self.quick_blur();
                self.blur();
            }
            Event::Launch(stay) => {
                if self.launch.is_none() || !stay {
                    self.show_launch();
                } else {
                    shell::focus(self.window.0 as isize);
                }
            }
            Event::Tick(CLOCK) => self.tick_clock(),
            Event::Tick(LOW) => self.look_low(),
            Event::Tick(OUTSIDE) => self.outside(),
            Event::Tick(GONE) => {
                self.stop(GONE);
                if self.leaving {
                    self.down.goal = 1.0;
                    self.wake();
                }
            }
            Event::Tick(NOTE) => {
                self.stop(NOTE);
                self.said = None;
                self.dirty = true;
            }
            Event::Tick(SNOW) => {
                if self.winter() && self.shown && !crate::tray::saving() && self.snowing.elapsed() < SNOWS {
                    self.dirty = true;
                    self.timer(SNOW, 66);
                } else {
                    self.timer(SNOW, 60_000);
                    if self.winter() && !crate::tray::saving() && self.snowing.elapsed() > RESTS {
                        self.snow();
                    }
                }
            }
            Event::Tick(DONE) => {
                self.stop(DONE);
                self.notice = None;
                self.arrange();
            }
            Event::Tick(_) => {}
            Event::News => self.refresh(),
            Event::Settings => {
                let next = Settings::load();
                words::choose(&next.language);
                let old = std::mem::replace(&mut *lock(&KAVRA.settings), next.clone());
                if next.autostart != old.autostart {
                    shell::autostart(next.autostart);
                }
                if next.door != old.door {
                    crate::door::stir();
                }
                if old.taskbar && !next.taskbar {
                    taskbar::restore();
                }
                watch::stir();
                watch::rouse();
                if next.language != old.language {
                    self.menu = None;
                    self.tick_clock();
                }
                phone::state();
                self.refresh();
            }
            Event::Theme => {
                self.light = shell::light();
                self.tick_clock();
                self.dirty = true;
            }
            Event::Drop(paths, spot) if self.stage.small.is_some() || self.on_island(spot) => {
                files::drop_in(paths);
            }
            Event::Drop(paths, _) => aside(move || {
                let new: Vec<Pin> = paths.iter().filter_map(|path| shell::pin(path)).collect();
                crate::change(|settings| new.into_iter().for_each(|pin| settings.pin(&pin.key.clone(), Some(pin))));
            }),
            Event::Quit => unsafe { PostQuitMessage(0) },
        }
    }

    /// Takes over what the threads and the settings window have found.
    pub fn refresh(&mut self) {
        if self.held.as_ref().is_some_and(|held| held.moving) {
            return;
        }
        self.settings = lock(&KAVRA.settings).clone();
        self.stage = *lock(&KAVRA.stage);
        self.apps = lock(&KAVRA.apps).clone();
        self.facts = lock(&KAVRA.facts).clone();
        self.icons = lock(&KAVRA.icons).clone();
        self.marks = lock(&KAVRA.marks).clone();
        self.song = lock(&KAVRA.song).clone();
        self.tray = *lock(&KAVRA.tray);
        if let Some(said) = lock(&KAVRA.said).take() {
            self.said = Some(said);
            self.timer(NOTE, 5000);
        }
        self.quotes = lock(&KAVRA.quotes).clone();
        self.shelf = lock(&KAVRA.shelf).clone();
        self.renew_launch();
        let hole = lock(&KAVRA.hole).clone();
        if hole != self.hole && (hole.is_some() || self.panel_open) {
            // Whoever closed it while it was working wants to see what came of it.
            let new = self.hole.as_ref().is_none_or(|old| old.working) && hole.as_ref().is_some_and(|hole| !hole.working);
            self.hole = hole;
            if new && !self.panel_open {
                self.menu = None;
                self.open_panel(true);
            }
        }
        let asks = lock(&KAVRA.asks).clone();
        if asks.first() != self.door.asks.first() {
            let new = asks.first().is_some_and(|ask| !self.door.asks.contains(ask));
            self.door = Door { asks, since: Some(Instant::now()), ..Door::default() };
            if self.door.asks.is_empty() {
                self.open_panel(false);
            } else if new && !self.panel_open && !KAVRA.full.load(Relaxed) && self.menu.is_none() && !self.settings.welcome {
                self.open_panel(true);
            }
        } else {
            self.door.asks = asks;
        }
        let free = !self.panel_open && !self.settings.welcome && !KAVRA.full.load(Relaxed) && self.menu.is_none();
        // After a change of the mode the tour waits until the island stands in its new place.
        if free && self.settings.tour > 0 && self.settings.taskbar == self.stage.small.is_none() {
            self.open_panel(true);
        }
        let offer = lock(&KAVRA.offer).clone();
        if offer.is_some() {
            if self.panel_open && self.offer.is_some() {
                self.offer = offer;
            } else if free && !self.panel_open && offer != self.offer && offer.as_ref().is_some_and(|offer| offer.share.is_none()) {
                self.open_panel(true);
            }
        }
        if let Some(notice) = lock(&KAVRA.notice).take() {
            self.notice = Some(notice);
            self.timer(DONE, 7000);
        }
        if self.hop.as_ref().is_some_and(|(key, _)| self.apps.iter().any(|app| app.key == *key && !app.windows.is_empty())) {
            self.hop = None;
        }
        if self.stage.small.is_some() {
            self.near = false;
        }
        self.arrange();
        if KAVRA.full.load(Relaxed) && !self.near {
            self.menu = None;
            self.open_panel(false);
        }
        if self.wanted() && self.stage.small.is_none() { self.timer(LOW, 100) } else { self.stop(LOW) }
        self.decide();
    }

    // ---- hiding

    fn wanted(&self) -> bool {
        if self.stage.small.is_some() {
            return KAVRA.full.load(Relaxed) || self.stage.away;
        }
        KAVRA.full.load(Relaxed) || self.settings.hide == "always" || self.settings.hide == "covered" && KAVRA.covered.load(Relaxed)
    }

    /// A button on Claude Code's question.
    fn answer(&mut self, act: Act) {
        // Right after it opens, a click was meant for something else.
        if self.door.since.is_some_and(|since| since.elapsed() < Duration::from_millis(500)) {
            return;
        }
        let Some(ask) = self.door.asks.first().cloned() else { return };
        let question = ask.questions.get(self.door.page);
        let answer = match act {
            Act::Allow if ask.deletes && !self.door.sure => {
                (self.door.sure, self.door.since, self.dirty) = (true, Some(Instant::now()), true);
                return;
            }
            Act::Allow => Answer { allow: Some(true), answers: None },
            Act::Refuse => Answer { allow: Some(false), answers: None },
            Act::Choose(at) if question.is_some_and(|question| question.many) => {
                let ticks = &mut self.door.ticks;
                if ticks.contains(&at) { ticks.retain(|tick| *tick != at) } else { ticks.push(at) }
                self.dirty = true;
                return;
            }
            Act::Choose(_) | Act::Chosen => {
                if let Act::Choose(at) = act {
                    self.door.ticks = vec![at];
                }
                let Some(question) = question.filter(|_| !self.door.ticks.is_empty()) else { return };
                self.door.ticks.sort();
                let labels: Vec<String> = self.door.ticks.iter().filter_map(|at| question.options.get(*at)).map(|option| option.label.clone()).collect();
                self.door.replies.insert(question.text.clone(), labels.join(", ").into());
                if self.door.page + 1 < ask.questions.len() {
                    self.door.page += 1;
                    self.door.ticks.clear();
                    self.pointed = None;
                    self.wake();
                    return;
                }
                Answer { allow: None, answers: Some(self.door.replies.clone()) }
            }
            _ => Answer::default(),
        };
        crate::door::say(&ask, &answer);
    }

    pub fn decide(&mut self) {
        let full = KAVRA.full.load(Relaxed);
        let hide = self.wanted() && !self.near && self.mouse.is_none() && !self.panel_open && self.launch.is_none() && self.quick.is_none() && self.menu.is_none() && self.held.is_none() && (full || !self.settings.welcome);
        if !hide {
            self.leaving = false;
            if self.down.goal > 0.0 {
                self.down.goal = 0.0;
                self.wake();
            }
        } else if self.down.goal == 0.0 && !self.leaving {
            self.leaving = true;
            self.timer(GONE, if full { 30 } else { 450 });
        }
    }

    /// Runs only while the bar may hide: is the mouse at the very bottom, or has it left the bar?
    fn look_low(&mut self) {
        let full = KAVRA.full.load(Relaxed);
        let (point, _, y) = self.cursor();
        let screen = self.stage.screen;
        let inside = point.x >= screen.left && point.x < screen.right;
        if self.near {
            if inside && y > self.floor() - self.icon - 40.0 {
                self.left_at = None;
            } else if self.left_at.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(if full { 900 } else { 0 }) {
                (self.near, self.left_at, self.touched) = (false, None, None);
            }
        } else if inside && point.y >= self.stage.floor - 2 && point.y < screen.bottom && (!full || pointer()) {
            // Over a game the mouse has to rest at the bottom for a moment.
            if !full || self.touched.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(200) {
                self.near = true;
            }
        } else {
            self.touched = None;
        }
        self.decide();
    }

    // ---- the mouse

    fn away(&mut self) {
        self.grow.goal = 0.0;
        self.named = None;
        self.pointed = None;
        self.pressed = None;
        self.wake();
    }

    fn moved(&mut self) {
        if !self.tracked {
            let mut about = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window, dwHoverTime: 0 };
            self.tracked = unsafe { TrackMouseEvent(&mut about).is_ok() };
        }
        let (_, x, y) = self.cursor();
        if self.held.is_some() {
            return self.drag(x, y);
        }
        if self.slide(x) {
            return;
        }
        if let Some((all, from)) = self.carried.clone() {
            if (x - from.0).hypot(y - from.1) > 6.0 {
                (self.carried, self.pressed) = (None, None);
                unsafe {
                    let _ = ReleaseCapture();
                }
                if files::carry(self.window, &all) {
                    files::change(|shelf| shelf.retain(|file| !all.contains(file)));
                }
            }
            return;
        }
        let under = self.under(x, y);
        let pointed = match under {
            Under::Row(at) | Under::Panel(Some(at)) | Under::Launch(Some(at)) | Under::Quick(Some(at)) => Some(at),
            _ => None,
        };
        if pointed != self.pointed {
            self.pointed = pointed;
            self.dirty = true;
        }
        let on = matches!(under, Under::Bar | Under::Start | Under::App(_) | Under::Island | Under::Tray | Under::Clock | Under::Desk);
        if !on || self.panel_open || self.menu.is_some() || self.launch.is_some() || self.quick.is_some() {
            if self.grow.goal > 0.0 || self.named.is_some() {
                self.grow.goal = 0.0;
                self.named = None;
                self.wake();
            }
            return;
        }
        if self.mouse.is_none() {
            self.snow();
        }
        self.mouse = Some((x, y));
        self.grow.goal = 1.0;
        self.named = match &under {
            Under::Start => Some(Kind::Start),
            Under::App(key) => self.apps.iter().position(|app| app.key == *key).map(Kind::App),
            _ => None,
        };
        self.decide();
        self.wake();
        self.dirty = true;
    }

    fn press(&mut self) {
        let (_, x, y) = self.cursor();
        let under = self.under(x, y);
        if !matches!(under, Under::Row(_)) {
            self.menu = None;
        }
        if self.launch.is_some() && !matches!(under, Under::Launch(_)) {
            self.close_launch(under == Under::Start);
            if under == Under::Start {
                // This click only closes it.
                self.pressed = None;
                return;
            }
        }
        if let Some(part) = self.quick.as_ref().map(|quick| quick.part).filter(|_| !matches!(under, Under::Quick(_))) {
            self.close_quick(false);
            if under == Under::Tray && self.tray_part(x) == part {
                // This click only closes it.
                self.pressed = None;
                return;
            }
        }
        // Over a program that runs as administrator the search may open without the keyboard. A click on it brings that.
        if matches!(under, Under::Launch(_)) && shell::front() != self.window {
            shell::focus(self.window.0 as isize);
        }
        if let Under::Quick(Some(at)) = under {
            if self.grab(at, x) {
                unsafe { SetCapture(self.window) };
            }
        }
        if !matches!(under, Under::Panel(_) | Under::Island) && !self.settings.welcome {
            self.open_panel(false);
        }
        if let Under::App(key) = &under {
            self.held = Some(Held { key: key.clone(), from: (x, y), moving: false, out: false });
            unsafe { SetCapture(self.window) };
        }
        if let Under::Panel(Some(at)) = &under {
            if let Some(Act::Shelf(all)) = self.spots.get(*at).and_then(|spot| spot.act.clone()) {
                self.carried = Some((all, (x, y)));
                unsafe { SetCapture(self.window) };
            }
        }
        self.pressed = Some(under);
        self.dirty = true;
    }

    fn drag(&mut self, x: f32, y: f32) {
        let Some(held) = &mut self.held else { return };
        if !held.moving {
            if (x - held.from.0).hypot(y - held.from.1) < 7.0 {
                return;
            }
            held.moving = true;
            self.grow.goal = 0.0;
            self.named = None;
        }
        self.mouse = Some((x, y));
        let floor = self.floor();
        let tall = self.tall();
        let Some(held) = &mut self.held else { return };
        held.out = floor - y > tall + 110.0;
        let from = self.apps.iter().position(|app| app.key == held.key);
        let over = self.row.items.iter().find_map(|item| match item.kind {
            Kind::App(at) if (x - self.left - (item.from + item.to) / 2.0).abs() < self.icon / 2.0 => Some(at),
            _ => None,
        });
        if let (Some(from), Some(to)) = (from, over.filter(|to| Some(*to) != from)) {
            let app = self.apps.remove(from);
            self.apps.insert(to, app);
        }
        self.wake();
        self.dirty = true;
    }

    fn release(&mut self) {
        let held = self.held.take();
        self.carried = None;
        let slid = self.drop_slide();
        unsafe {
            let _ = ReleaseCapture();
        }
        let (_, x, y) = self.cursor();
        let pressed = self.pressed.take();
        self.dirty = true;
        if slid {
            return;
        }
        if let Some(held) = held.filter(|held| held.moving) {
            if held.out {
                self.act(Act::Pin(held.key, false));
            } else {
                let keys: Vec<String> = self.apps.iter().map(|app| app.key.clone()).collect();
                crate::change(|settings| {
                    if let Some(pins) = &mut settings.pins {
                        pins.sort_by_key(|pin| keys.iter().position(|key| *key == pin.key).unwrap_or(usize::MAX));
                    }
                });
            }
            self.mouse = None;
            return;
        }
        let under = self.under(x, y);
        if pressed.as_ref() != Some(&under) {
            return;
        }
        match under {
            Under::Start if self.settings.launcher => self.show_launch(),
            Under::Start => self.act(Act::Press("start")),
            Under::Desk => self.act(Act::Press("desktop")),
            Under::Launch(Some(at)) => {
                if let Some(act) = self.launch.as_ref().and_then(|launch| launch.spots.get(at)).and_then(|spot| spot.act.clone()) {
                    self.pick(act);
                }
            }
            Under::Tray => match self.tray_part(x) {
                Part::Battery => self.act(Act::Start("ms-settings:powersleep".into())),
                part => self.show_quick(part),
            },
            Under::Quick(Some(at)) => {
                if let Some(act) = self.quick.as_ref().and_then(|quick| quick.spots.get(at)).and_then(|spot| spot.act.clone()) {
                    if matches!(act, Act::Start(_)) {
                        self.close_quick(false);
                    }
                    self.act(act);
                }
            }
            Under::Clock => self.act(Act::Press("news")),
            Under::Island => {
                self.menu = None;
                self.open_panel(!self.panel_open);
            }
            Under::App(key) => self.click(&key),
            Under::Row(at) => {
                let act = self.menu.as_ref().and_then(|menu| menu.spots.get(at)).and_then(|spot| spot.act.clone());
                if let Some(Act::Flip(name)) = act {
                    // The menu stays, so that more than one can be changed.
                    return self.act(Act::Flip(name));
                }
                self.menu = None;
                self.pointed = None;
                if let Some(act) = act {
                    self.act(act);
                }
                self.decide();
            }
            Under::Panel(Some(at)) => {
                if let Some(act) = self.spots.get(at).and_then(|spot| spot.act.clone()) {
                    self.act(act);
                }
            }
            _ => {}
        }
    }

    fn click(&mut self, key: &str) {
        let Some((at, app)) = self.apps.iter().enumerate().find(|(_, app)| app.key == key).map(|(at, app)| (at, app.clone())) else { return };
        match app.windows.as_slice() {
            [] => self.act(Act::Launch(app.key)),
            // The front window goes down, any other window comes up.
            [one] if KAVRA.front.load(Relaxed) == one.id => shell::minimize(one.id),
            [one] => self.act(Act::Focus(one.id)),
            many => self.show_menu(Kind::App(at), rows(many)),
        }
    }

    fn on_island(&self, spot: (i32, i32)) -> bool {
        let x = (spot.0 - self.stage.screen.left) as f32 / self.stage.scale;
        let y = (spot.1 - self.stage.screen.top) as f32 / self.stage.scale;
        self.place(Kind::Island).is_some_and(|(from, wide)| x >= from && x < from + wide) || self.panel_open && self.panel_area().1.holds(x, y)
    }

    fn context(&mut self) {
        let (_, x, y) = self.cursor();
        let kind = match self.under(x, y) {
            Under::App(key) => {
                let Some(at) = self.apps.iter().position(|app| app.key == key) else { return };
                let app = self.apps[at].clone();
                let mut all = rows(&app.windows);
                if !all.is_empty() {
                    all.push(None);
                }
                all.push(Some((if app.windows.is_empty() { l("Open", "Aç") } else { l("New window", "Yeni pencere") }.into(), Act::Launch(key.clone()))));
                all.push(Some((if app.pinned { l("Remove from the bar", "Bardan çıkar") } else { l("Keep in the bar", "Barda tut") }.into(), Act::Pin(key, !app.pinned))));
                if !app.windows.is_empty() {
                    let text = if app.windows.len() > 1 { l("Close all windows", "Tüm pencereleri kapat") } else { l("Close window", "Pencereyi kapat") };
                    all.push(Some((text.into(), Act::Close(app.windows.iter().map(|window| window.id).collect()))));
                }
                return self.show_menu(Kind::App(at), all);
            }
            Under::Start => Kind::Start,
            Under::Tray => Kind::Tray,
            Under::Clock => Kind::Clock,
            Under::Island => Kind::Island,
            Under::Bar => self.row.items.last().map_or(Kind::Line, |item| item.kind),
            _ => return,
        };
        let mode = Some(if self.settings.taskbar { (l("Go back to the Windows taskbar", "Windows çubuğuna dön").into(), Act::Mode(false)) } else { (l("Use the Kavra bar", "Kavra barına geç").into(), Act::Mode(true)) });
        if self.stage.small.is_some() || kind == Kind::Island {
            let mut all = vec![Some((l("Search", "Ara").into(), Act::Find)), mode, None];
            if crate::live::on() {
                all.insert(0, Some((l("Stop showing my screen to the phone", "Ekranı telefona göstermeyi kes").into(), Act::Dark)));
            }
            if crate::door::has_claude() {
                all.push(Some((l("Answer Claude Code from here", "Claude Code'a buradan cevap ver").into(), Act::Flip("door"))));
            }
            for (name, text) in [
                ("limits", l("Show what is left of my limits", "Kalan limitlerimi göster")),
                ("music", l("Show music", "Müziği göster")),
                ("market", l("Show prices", "Piyasayı göster")),
                ("done", l("Tell me when a job is done", "İş bitince haber ver")),
                ("season", l("Snow around New Year", "Yılbaşında kar yağsın")),
                ("updates", l("Tell me about new versions", "Yeni sürüm çıkınca haber ver")),
                ("autostart", l("Open when Windows starts", "Windows açılınca başlat")),
            ] {
                all.push(Some((text.into(), Act::Flip(name))));
            }
            all.push(None);
            if phone::relay().is_some() {
                all.push(Some((if phone::connected() { l("Phone connection…", "Telefon bağlantısı…") } else { l("Connect my phone…", "Telefonumu bağla…") }.into(), Act::Connection)));
            }
            all.push(Some((l("Send an idea or a bug…", "Öneri ya da hata yaz…").into(), Act::Word)));
            all.push(Some((l("Show me around", "Turu tekrar göster").into(), Act::Tour)));
            all.push(Some((l("Settings", "Ayarlar").into(), Act::Settings)));
            all.push(Some((l("Quit Kavra", "Kavra'yı kapat").into(), Act::Quit)));
            return self.show_menu(kind, all);
        }
        let mut all = vec![
            Some((l("Quick settings", "Hızlı ayarlar").into(), Act::Press("quick"))),
            Some((l("Notifications", "Bildirimler").into(), Act::Press("news"))),
            Some((l("Show the desktop", "Masaüstünü göster").into(), Act::Press("desktop"))),
        ];
        all.push(Some((l("Windows taskbar for 15 seconds", "Windows çubuğunu 15 saniye göster").into(), Act::Peek)));
        all.extend([None, mode, Some((l("Bar settings", "Bar ayarları").into(), Act::Settings)), Some((l("Quit Kavra", "Kavra'yı kapat").into(), Act::Quit))]);
        self.show_menu(kind, all);
    }

    fn show_menu(&mut self, kind: Kind, rows: Vec<Option<(String, Act)>>) {
        self.close_quick(false);
        self.open_panel(false);
        self.pointed = None;
        self.named = None;
        self.grow.goal = 0.0;
        let wide = rows.iter().flatten().map(|(text, _)| text.clone()).collect::<Vec<_>>().iter().map(|text| self.paint.measure(text, font(13.0, 400), 600.0).0).fold(0.0, f32::max);
        let wide = (wide + 32.0 + if switches(&rows) { 20.0 } else { 0.0 }).ceil().clamp(190.0, 320.0);
        let tall = 10.0 + rows.iter().map(|row| if row.is_some() { 31.0 } else { 11.0 }).sum::<f32>();
        let item = self.row.items.iter().find(|item| item.kind == kind);
        let middle = item.map_or(self.wide() / 2.0, |item| self.left + (item.from + item.to) / 2.0);
        let area = Area::new((middle - wide / 2.0).clamp(8.0, (self.wide() - wide - 8.0).max(8.0)).round(), (self.floor() - self.edge() - self.tall() - 10.0 - tall).round(), wide, tall);
        let mut y = area.y + 5.0;
        let mut spots = Vec::new();
        for row in &rows {
            if let Some((text, act)) = row {
                spots.push(Spot { name: text.clone(), area: Area::new(area.x + 5.0, y, wide - 10.0, 31.0), act: Some(act.clone()), hint: String::new() });
            }
            y += if row.is_some() { 31.0 } else { 11.0 };
        }
        self.menu = Some(Menu { kind, rows, area, spots });
        self.watch_outside();
        self.wake();
    }

    pub fn open_panel(&mut self, on: bool) {
        if on == self.panel_open {
            return;
        }
        self.panel_open = on;
        self.rise.goal = f32::from(on);
        self.pointed = None;
        KAVRA.looked_at.store(on, Relaxed);
        if on {
            self.snow();
            self.offer = lock(&KAVRA.offer).clone();
            self.hole = lock(&KAVRA.hole).clone();
            self.grow.goal = 0.0;
            self.named = None;
            watch::rouse();
            self.watch_outside();
        } else {
            lock(&KAVRA.hole).take_if(|hole| !hole.working);
            if !self.door.asks.is_empty() {
                // The question waits. A click on the island brings it back.
                self.arrange();
            } else if self.settings.tour > 0 {
                self.settings.tour = 0;
                crate::change(|settings| settings.tour = 0);
            } else {
                // Whoever closes it wants it later, unless it is already coming.
                lock(&KAVRA.offer).take_if(|offer| offer.share.is_none());
            }
        }
        self.wake();
    }

    // ---- a click anywhere else closes what is open

    pub fn watch_outside(&self) {
        unsafe {
            GetAsyncKeyState(VK_LBUTTON.0.into());
            GetAsyncKeyState(VK_RBUTTON.0.into());
        }
        self.timer(OUTSIDE, 50);
    }

    fn outside(&mut self) {
        if !self.panel_open && self.menu.is_none() && self.launch.is_none() && self.quick.is_none() {
            return self.stop(OUTSIDE);
        }
        let pressed = unsafe { [VK_LBUTTON, VK_RBUTTON].iter().fold(false, |all, key| GetAsyncKeyState(key.0.into()) != 0 || all) };
        if pressed && unsafe { WindowFromPoint(self.cursor().0) } != self.window {
            self.menu = None;
            self.close_launch(false);
            self.close_quick(false);
            if !self.settings.welcome {
                self.open_panel(false);
            }
            self.decide();
            self.wake();
        }
    }

    fn winter(&self) -> bool {
        use chrono::Datelike;
        let today = chrono::Local::now();
        self.settings.season && kavra_core::season::snows(today.month(), today.day())
    }

    /// Lets it snow for a while.
    fn snow(&mut self) {
        if self.winter() {
            if self.snowing.elapsed() > SNOWS {
                self.snowing = Instant::now();
            }
            self.timer(SNOW, 66);
        }
    }

    /// The falling flakes inside an area, and what already lies on its upper edge.
    fn draw_snow(&self, area: Area, round: f32, lies: bool) {
        if !self.winter() {
            return;
        }
        let since = self.snowing.elapsed().as_secs_f32();
        let still = crate::tray::saving();
        let share = if still { 0.0 } else { (since / 1.5).min((SNOWS.as_secs_f32() - since) / 3.0).clamp(0.0, 1.0) };
        if share > 0.0 {
            self.paint.clip(area);
            let count = (area.w * area.h / 900.0).clamp(12.0, 90.0) as u32;
            for (x, y, size, solid) in kavra_core::season::flakes(count, area.w, area.h, self.born.elapsed().as_secs_f32()) {
                self.paint.fill(Area::new(area.x + x, area.y + y, 0.0, 0.0).grown(size), size, Colour(0xffffff, solid * share));
            }
            self.paint.unclip();
        }
        if lies {
            let (left, wide, step) = (area.x + round * 0.7, area.w - round * 1.4, 13.0);
            let hills = kavra_core::season::drift(wide, step);
            let unit = wide / (hills.len() - 1) as f32;
            let base = area.y + 1.2;
            let mut steps = Vec::new();
            for (at, high) in hills.iter().enumerate().skip(1) {
                let (x, before) = (left + at as f32 * unit, hills[at - 1]);
                let middle = x - unit / 2.0;
                let top = base - (before + high) / 2.0;
                steps.push(Step::Bend(middle - unit / 2.0, top, middle, top));
                steps.push(Step::Bend(x, top, x, base - high));
            }
            self.paint.shape((left, base), &steps, Colour(0xf4f8ff, 0.95));
        }
    }

    pub fn close_all(&mut self) {
        self.menu = None;
        self.close_quick(false);
        self.open_panel(false);
        self.pointed = None;
        self.named = None;
        self.grow.goal = 0.0;
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    pub fn icon_of(&self, key: &str) -> Option<Arc<Pixels>> {
        self.icons.get(key).cloned().flatten()
    }

    /// A hidden bar has to be there before it can take the keyboard.
    pub fn show_now(&mut self) {
        self.decide();
        self.down.jump();
        self.dirty = true;
        self.frame();
    }

    pub fn act(&mut self, act: Act) {
        match act {
            Act::Launch(key) => {
                let Some(app) = self.apps.iter().find(|app| app.key == key).cloned() else { return };
                if app.windows.is_empty() {
                    self.hop = Some((key, Instant::now()));
                    self.wake();
                }
                aside(move || {
                    if !shell::open(&app.open) {
                        note(&format!("could not open {}", app.name));
                    }
                });
            }
            Act::Focus(window) => shell::focus(window),
            Act::Close(windows) => {
                // Windows does not let a normal program close one that runs as administrator, such as the Task Manager.
                let kept: Vec<isize> = windows.into_iter().filter(|window| !shell::close(*window)).collect();
                if !kept.is_empty() {
                    aside(move || shell::close_as_admin(&kept));
                }
            }
            Act::Pin(key, on) => {
                let pin = self.apps.iter().find(|app| app.key == key).filter(|_| on).map(|app| Pin { key: app.key.clone(), name: app.name.clone(), open: app.open.clone() });
                crate::change(|settings| settings.pin(&key, pin));
            }
            Act::Press(what) => shell::press(what),
            Act::Play(what) => {
                std::thread::spawn(move || {
                    shell::free();
                    let _ = media::play(what);
                    watch::rouse();
                });
            }
            Act::Folder(path) => {
                aside(move || {
                    if std::path::Path::new(&path).is_dir() {
                        shell::open(&path);
                    }
                });
            }
            Act::Peek => {
                KAVRA.peek.store(chrono::Local::now().timestamp() + 15, Relaxed);
                taskbar::show();
            }
            Act::Settings => {
                self.open_panel(false);
                settings_window(None);
            }
            Act::Mode(only) => {
                // Closes first, so that the panel does not travel across the screen.
                self.open_panel(false);
                self.rise.jump();
                crate::change(|settings| {
                    settings.tour = settings.welcome.into();
                    (settings.welcome, settings.taskbar) = (false, only);
                });
                if !only {
                    taskbar::restore();
                }
                KAVRA.moved.store(true, Relaxed);
            }
            Act::Share => {
                let (facts, marks) = (self.facts.clone(), self.marks.clone());
                aside(move || {
                    let done = share(&facts, &marks);
                    let text = if done.is_some() { l("Your week is on the clipboard and in Pictures.", "Karnen panoda ve Resimler klasöründe.") } else { l("I could not save the picture.", "Resmi kaydedemedim.") };
                    *lock(&KAVRA.said) = Some(text.into());
                    news();
                });
            }
            Act::Find => self.show_launch(),
            Act::Customize => settings_window(Some("search")),
            Act::Run(_) | Act::Web(_) | Act::Start(_) | Act::Copy(_) | Act::Power(_) => self.launched(act),
            Act::Make(target) => files::make(target),
            Act::Keep => {
                if let Some(hole) = self.hole.take() {
                    files::put(if hole.made.is_empty() { hole.files } else { hole.made });
                }
                *lock(&KAVRA.hole) = None;
                self.wake();
            }
            Act::Open(path) => aside(move || {
                shell::open(&path.to_string_lossy());
            }),
            Act::Show(path) => aside(move || files::show(&path)),
            Act::Shelf(all) => {
                if let [one] = all.as_slice() {
                    self.act(Act::Open(one.clone()));
                }
            }
            Act::Clear => files::change(Vec::clear),
            Act::Allow | Act::Refuse | Act::Terminal | Act::Choose(_) | Act::Chosen => self.answer(act),
            Act::Update => update::begin(),
            Act::Next => {
                let last = self.tour_pages();
                if self.settings.tour >= last { self.open_panel(false) } else { crate::change(|settings| settings.tour += 1) }
            }
            Act::Tour => crate::change(|settings| settings.tour = 1),
            Act::Connection => settings_window(Some("phone")),
            Act::Word => settings_window(Some("word")),
            Act::Flip(name) => {
                let mut on = false;
                crate::change(|settings| {
                    if let Some(switch) = settings.switch(name) {
                        *switch = !*switch;
                        on = *switch;
                    }
                });
                if name == "autostart" {
                    shell::autostart(on);
                }
                if name == "music" || name == "market" {
                    watch::rouse();
                }
                if name == "season" {
                    self.settings.season = on;
                    self.snowing = Instant::now().checked_sub(SNOWS * 2).unwrap_or(self.snowing);
                    self.snow();
                }
                if name == "door" {
                    aside(move || {
                        if !crate::door::connect(on) && on {
                            crate::change(|settings| settings.door = false);
                            *lock(&KAVRA.notice) = Some(l("Claude Code's settings did not change", "Claude Code'un ayarı değişmedi").into());
                            news();
                        }
                        crate::door::stir();
                    });
                }
                self.dirty = true;
            }
            Act::Connect => {
                self.act(Act::Next);
                self.act(Act::Flip("door"));
            }
            Act::Phone => {
                self.act(Act::Next);
                settings_window(Some("phone"));
            }
            Act::Later => self.open_panel(false),
            Act::Skip => {
                if let Some(offer) = self.offer.clone() {
                    crate::change(|settings| settings.skipped = offer.release.version);
                    *lock(&KAVRA.ready) = None;
                }
                self.open_panel(false);
            }
            Act::Dark => crate::live::dark(),
            Act::Slide(_) => {}
            Act::Ready(now) => {
                update::show(now);
                self.offer = lock(&KAVRA.offer).clone();
                self.wake();
            }
            Act::Claude => aside(crate::watch::connect_claude),
            Act::NoClaude => crate::change(|settings| settings.offer_claude = false),
            Act::Mute(..) | Act::Out(_) | Act::Radio(_) | Act::Air(_) | Act::Join | Act::Part | Act::Seen => self.quick_act(act),
            Act::Quit => unsafe { PostQuitMessage(0) },
        }
    }

    // ---- drawing

    fn look(&self) -> Look {
        let name = match self.settings.look.as_str() {
            "auto" if self.light => "day",
            "auto" => "night",
            other => other,
        };
        let solid = self.settings.solid as f32;
        let flat = |colour: u32| Ink::Flat(Colour(colour, solid));
        let night = Look { back: flat(0x11141c), rim: Colour(0xffffff, 0.07), shine: Colour(0xffffff, 0.1), ink: LIGHT, faint: Colour(0xa3acbd, 1.0) };
        match name {
            "day" => Look { back: flat(0xf4f6fa), rim: Colour(0x141e32, 0.1), shine: Colour(0xffffff, 0.9), ink: Colour(0x161a22, 1.0), faint: Colour(0x5a6373, 1.0) },
            "dusk" => {
                let (top, bottom) = (self.floor() - self.edge() - self.tall(), self.floor() - self.edge());
                Look { back: Ink::Blend((0.0, top), (0.0, bottom), vec![(0.0, Colour(0x1d2444, solid)), (0.74, Colour(0x4a3a55, solid)), (1.0, Colour(0x96604a, solid))]), faint: Colour(0xc9c3d2, 1.0), ..night }
            }
            "custom" => {
                let tint = u32::from_str_radix(&self.settings.tint[1..], 16).unwrap_or(0x2b3a55);
                let bright = (tint >> 16 & 255) as f32 * 0.3 + (tint >> 8 & 255) as f32 * 0.59 + (tint & 255) as f32 * 0.11 > 150.0;
                if bright {
                    Look { back: flat(tint), rim: Colour(0x141e32, 0.12), shine: Colour(0xffffff, 0.5), ink: Colour(0x161a22, 1.0), faint: Colour(0x48505f, 1.0) }
                } else {
                    Look { back: flat(tint), ..night }
                }
            }
            _ => night,
        }
    }

    /// Where the panel ends up, and what is visible of it now.
    pub fn panel_area(&self) -> (Area, Area) {
        let (x, w) = self.place(Kind::Island).unwrap_or((self.wide() / 2.0, 0.0));
        let t = self.rise.value;
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let wide = crate::panel::WIDE.min(self.wide() - 24.0);
        let goal = (x + w / 2.0 - wide / 2.0).clamp(12.0, (self.wide() - 12.0 - wide).max(12.0));
        let (top, round) = (self.floor() - self.edge() - self.tall() + 5.0, self.round());
        let foot = self.floor() - self.edge() - self.tall() - 9.0;
        let (base, roof) = (mix(top + round, foot), mix(top, foot - self.panel_tall));
        (Area::new(goal, roof, wide, self.panel_tall), Area::new(mix(x, goal), roof, mix(w, wide), base - roof))
    }

    fn round(&self) -> f32 {
        ((self.tall() - 10.0) / 2.0).min(self.settings.round as f32 * 0.62)
    }

    pub fn frame(&mut self) {
        let now = Instant::now();
        let time = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        if self.busy {
            let moving = [self.grow.step(time), self.down.step(time), self.rise.step(time)].contains(&true);
            if self.hop.as_ref().is_some_and(|(_, since)| since.elapsed() > Duration::from_millis(1500)) {
                self.hop = None;
            }
            self.busy = moving || self.hop.is_some();
        }
        self.dirty = false;
        if self.grow.value == 0.0 && self.grow.goal == 0.0 && self.held.is_none() && self.mouse.is_some() {
            self.mouse = None;
            self.decide();
        }
        if self.down.value > 0.999 && self.down.goal > 0.0 {
            if self.shown {
                self.shown = false;
                unsafe {
                    let _ = ShowWindow(self.window, SW_HIDE);
                }
            }
            return self.report();
        }
        if let Err(trouble) = self.draw() {
            note(&format!("drawing: {trouble}"));
        }
        if !self.busy {
            self.report();
        }
    }

    fn draw(&mut self) -> Result<()> {
        if self.panel_open || self.rise.value > 0.0 {
            self.panel_tall = self.panel_height();
        }
        let floor = self.floor();
        let (from, to) = self.ends();
        let bar = Area::new(from, floor - self.edge() - self.tall(), to - from, self.tall());
        let mut scene = bar.grown(26.0).with(self.zone());
        let raised = self.rise.value > 0.0 || self.rise.goal > 0.0;
        if raised {
            scene = scene.with(self.panel_area().1.grown(14.0));
        }
        let label = self.label();
        if let Some((area, _)) = &label {
            scene = scene.with(area.grown(16.0));
        }
        if let Some(menu) = &self.menu {
            scene = scene.with(menu.area.grown(18.0));
        }
        if self.launch.is_some() {
            scene = scene.with(self.launch_area().grown(20.0));
        }
        if self.quick.is_some() {
            scene = scene.with(self.quick_area().grown(18.0));
        }
        if self.hop.is_some() {
            scene = scene.with(Area::new(from, bar.y - self.icon * 0.4, 1.0, 1.0));
        }
        if let (Some(_), Some((x, y))) = (self.held.as_ref().filter(|held| held.moving), self.mouse) {
            scene = scene.with(Area::new(x, y, 0.0, 0.0).grown(self.icon));
        }
        let drop = self.down.value.max(0.0) * (self.tall() + self.edge() + 4.0);
        scene.y += drop;
        // Whole pixels, so that nothing gets blurred, and nothing outside the screen.
        let scale = self.stage.scale;
        let snap = |value: f32| (value * scale).floor() / scale;
        let (left, top) = (snap(scene.x.max(0.0)), snap(scene.y.max(0.0)));
        let (right, bottom) = ((scene.x + scene.w).min(self.wide()), (scene.y + scene.h).min(floor));
        let scene = Area::new(left, top - drop, (right - left).max(1.0), (bottom - top).max(1.0));

        self.paint.begin(scene, scale)?;
        self.paint.fade = 1.0;
        if self.stage.small.is_none() {
            self.draw_bar(bar);
        }
        if self.settings.island || self.stage.small.is_some() {
            self.draw_island(raised);
        }
        if self.stage.small.is_none() {
            self.draw_tray();
            self.draw_clock();
        }
        self.draw_held();
        if let Some((area, text)) = label {
            self.paint.shadow(area, 8.0, 12.0, 0.4);
            self.paint.fill(area, 8.0, Colour(0x0b0d13, 1.0));
            self.paint.frame(area, 8.0, 1.0, Colour(0xffffff, 0.09));
            self.paint.text(&text, Area::new(area.x + 10.0, area.y, area.w - 19.0, area.h), font(12.0, 500), LIGHT);
        }
        self.draw_menu();
        self.draw_launch();
        self.draw_quick();
        self.paint.end()?;
        let at = POINT { x: self.stage.screen.left + (left * scale).round() as i32, y: self.stage.screen.top + (top * scale).round() as i32 };
        self.origin = (left, top);
        self.paint.show(self.window, at)?;
        if !self.shown {
            self.shown = true;
            unsafe {
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
        }
        Ok(())
    }

    fn draw_bar(&mut self, bar: Area) {
        let look = self.look();
        let round = (self.settings.round as f32).min(bar.h / 2.0);
        self.paint.fill(self.zone(), 0.0, GLASS);
        self.paint.shadow(bar, round, 16.0, 0.34);
        self.paint.fill(bar, round, look.back.clone());
        self.paint.frame(bar, round, 1.0, look.rim);
        self.paint.line((bar.x + round, bar.y + 0.5), (bar.x + bar.w - round, bar.y + 0.5), 1.0, look.shine);
        self.draw_snow(bar, round, true);
        let ground = self.floor() - self.edge();
        for item in self.row.items.clone() {
            let Some((x, wide)) = self.place(item.kind) else { continue };
            match item.kind {
                Kind::Line => self.paint.fill(Area::new(x, ground - 11.0 - self.icon, 1.0, self.icon), 0.0, look.faint.solid(0.28)),
                Kind::Desk => {
                    let on = self.mouse.is_some_and(|(mouse, _)| mouse > x - 4.0) && self.grow.goal > 0.0;
                    let tall = self.icon * if on { 1.0 } else { 0.6 };
                    self.paint.fill(Area::new(x + 3.0, ground - self.tall() / 2.0 - tall / 2.0, 2.0, tall), 1.0, if on { look.ink } else { look.faint.solid(0.55) });
                }
                Kind::Start => {
                    let area = Area::new(x, ground - 11.0 - wide, wide, wide);
                    self.draw_dots(area, look.ink);
                }
                Kind::App(at) => {
                    let Some(app) = self.apps.get(at).cloned() else { continue };
                    if self.held.as_ref().is_some_and(|held| held.moving && held.key == app.key) {
                        continue;
                    }
                    let hop = self.hop.as_ref().filter(|(key, _)| *key == app.key).map_or(0.0, |(_, since)| (since.elapsed().as_secs_f32() / 0.5 * std::f32::consts::PI).sin().abs());
                    let solid = if self.pressed == Some(Under::App(app.key.clone())) { 0.7 } else { 1.0 };
                    self.draw_icon(&app, Area::new(x, ground - 11.0 - wide - hop * self.icon * 0.24, wide, wide), solid);
                    let count = app.windows.len().min(3) as f32;
                    let start = x + wide / 2.0 - (count * 4.0 + (count - 1.0) * 3.0) / 2.0;
                    for light in 0..count as usize {
                        let light = Area::new(start + light as f32 * 7.0, ground - 9.0, 4.0, 5.0);
                        if app.front {
                            self.paint.fill(light.grown(3.0), 3.5, AMBER.solid(0.12));
                            self.paint.fill(light.grown(1.5), 2.0, AMBER.solid(0.25));
                        }
                        self.paint.fill(light, 0.0, if app.front { AMBER } else { look.faint.solid(0.75) });
                    }
                }
                _ => {}
            }
        }
    }

    fn draw_dots(&self, area: Area, colour: Colour) {
        let unit = area.w * 0.62 / 24.0;
        let (left, top) = (area.x + area.w * 0.19, area.y + area.h * 0.19);
        for at in 0..9 {
            let (x, y) = (left + (5 + at % 3 * 7) as f32 * unit, top + (5 + at / 3 * 7) as f32 * unit);
            self.paint.fill(Area::new(x, y, 0.0, 0.0).grown(1.6 * unit), 1.6 * unit, colour);
        }
    }

    fn draw_icon(&mut self, app: &App, area: Area, solid: f32) {
        let biggest = self.icon * self.settings.grow as f32;
        let pixels = self.icons.get(&app.key).cloned().flatten();
        match pixels.and_then(|pixels| self.paint.picture(&app.key, &pixels, biggest)) {
            Some(picture) => self.paint.put(&picture, area, solid),
            None => {
                let ink = self.look().ink;
                self.paint.fill(area, area.w * 0.24, Colour(0x949eb0, 0.28 * solid));
                self.paint.text(&app.name.chars().take(1).collect::<String>().to_uppercase(), area, font((area.w * 0.5).round(), 600).side(Side::Middle), ink);
            }
        }
    }

    fn draw_held(&mut self) {
        let (Some(held), Some((x, y))) = (self.held.as_ref().filter(|held| held.moving), self.mouse) else { return };
        let solid = if held.out { 0.45 } else { 1.0 };
        let Some(app) = self.apps.iter().find(|app| app.key == held.key).cloned() else { return };
        let y = y.min(self.floor() - self.edge() - 11.0 - self.icon / 2.0);
        self.draw_icon(&app, Area::new(x, y, 0.0, 0.0).grown(self.icon / 2.0), solid);
    }

    pub fn draw_speaker(&mut self, x: f32, middle: f32, sound: u8, ink: Colour, faint: Colour) {
        let cone = [Step::Line(x + 3.0, middle - 2.5), Step::Line(x + 7.0, middle - 6.0), Step::Line(x + 7.0, middle + 6.0), Step::Line(x + 3.0, middle + 2.5), Step::Line(x, middle + 2.5)];
        self.paint.shape((x, middle - 2.5), &cone, ink);
        if sound == 0 {
            self.paint.line((x + 9.5, middle - 2.5), (x + 14.5, middle + 2.5), 1.5, ink);
            self.paint.line((x + 14.5, middle - 2.5), (x + 9.5, middle + 2.5), 1.5, ink);
        } else {
            for (at, from) in [(0.0, 0), (1.0, 50)] {
                let tall = 4.0 + 5.0 * at;
                self.paint.fill(Area::new(x + 9.5 + 3.5 * at, middle - tall / 2.0, 1.6, tall), 0.8, if sound > from { ink } else { faint.solid(0.35) });
            }
        }
    }

    fn draw_tray(&mut self) {
        let Some((from, wide)) = self.place(Kind::Tray) else { return };
        let look = self.look();
        let middle = (self.floor() - self.edge() - self.tall() / 2.0).round();
        // The sign under the mouse, or the one whose panel is open.
        let under = self.mouse.map(|(x, _)| x).filter(|x| self.grow.goal > 0.0 && (from - 4.0..from + wide + 4.0).contains(x)).map(|x| self.tray_part(x));
        if let Some(part) = self.quick.as_ref().map(|quick| quick.part).or(under) {
            let after = if self.tray.sound.is_some() { 46.5 } else { 22.5 };
            let (one, two) = match part {
                Part::Net => (-5.0, 22.5),
                Part::Sound => (22.5, 46.5),
                Part::Battery => (after, wide + 5.0),
            };
            self.paint.fill(Area::new(from + one, middle - 15.0, two - one, 30.0), 8.0, look.ink.solid(0.12));
        }
        let mut x = from;
        let bars = self.tray.net.unwrap_or(0);
        for at in 0..4u8 {
            let tall = 4.0 + 3.0 * f32::from(at);
            self.paint.fill(Area::new(x + 4.5 * f32::from(at), middle + 6.5 - tall, 3.0, tall), 1.0, if at < bars { look.ink } else { look.faint.solid(0.35) });
        }
        if self.tray.net.is_none() {
            for (one, two) in [((x, middle - 6.0), (x + 6.0, middle)), ((x + 6.0, middle - 6.0), (x, middle))] {
                self.paint.line(one, two, 1.6, EMBER);
            }
        }
        x += 18.0;
        if let Some(sound) = self.tray.sound {
            x += 9.0;
            self.draw_speaker(x, middle, sound, look.ink, look.faint);
            x += 15.0;
        }
        if let Some((left, plugged)) = self.tray.battery {
            x += 9.0;
            let case = Area::new(x + 0.5, middle - 5.5, 20.0, 11.0);
            self.paint.frame(case, 3.5, 1.2, look.faint.solid(0.9));
            self.paint.fill(Area::new(x + 21.5, middle - 2.0, 1.6, 4.0), 0.8, look.faint.solid(0.9));
            let colour = if plugged { ICE } else if left <= 10 { EMBER } else if left <= 25 { AMBER } else { look.ink };
            self.paint.fill(Area::new(case.x + 2.2, case.y + 2.2, (case.w - 4.4) * f32::from(left) / 100.0, case.h - 4.4), 1.5, colour);
            let place = Area::new(x + 23.0 + 5.0, middle - 8.0, 44.0, 16.0);
            self.paint.text(&words::percent(left), place, font(11.0, 600), look.ink);
        }
    }

    fn draw_clock(&mut self) {
        let Some((x, wide)) = self.place(Kind::Clock) else { return };
        let look = self.look();
        let top = self.floor() - self.edge() - self.tall() / 2.0 - 16.0;
        let (time, date) = self.time.clone();
        self.paint.text(&time, Area::new(x - 10.0, top, wide + 7.0, 17.0), font(13.0, 600).side(Side::Right), look.ink);
        self.paint.text(&date, Area::new(x - 10.0, top + 17.0, wide + 7.0, 14.0), font(11.0, 400).side(Side::Right), look.faint);
    }

    /// Kavra's notch, turned upside down: it grows out of the bar into the panel.
    fn draw_island(&mut self, raised: bool) {
        let Some((x, w)) = self.place(Kind::Island) else { return };
        let (whole, seen) = self.panel_area();
        let (t, round) = (self.rise.value, self.round());
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let bottom = self.floor() - self.edge() - 5.0;
        let (left, right, roof, base) = (seen.x, seen.x + seen.w, seen.y, seen.y + seen.h);
        let r = mix(round, 24.0);
        let f = (x - left).min(right - x - w).clamp(0.0, 13.0);
        let lift = r.min((base - roof).max(0.0) / 2.0);
        let steps = [
            Step::Line(x, base + f),
            Step::Bend(x, base, x - f, base),
            Step::Line((x - f).min(left + lift), base),
            Step::Bend(left, base, left, base - lift),
            Step::Line(left, roof + r),
            Step::Bend(left, roof, left + r, roof),
            Step::Line(right - r, roof),
            Step::Bend(right, roof, right, roof + r),
            Step::Line(right, base - lift),
            Step::Bend(right, base, (x + w + f).max(right - lift), base),
            Step::Line(x + w + f, base),
            Step::Bend(x + w, base, x + w, base + f),
            Step::Line(x + w, bottom - round),
            Step::Bend(x + w, bottom, x + w - round, bottom),
            Step::Line(x + round, bottom),
            Step::Bend(x, bottom, x, bottom - round),
        ];
        if raised {
            self.paint.shadow(seen, r, 12.0, 0.3 * t.clamp(0.0, 1.0));
        }
        self.paint.shape((x, bottom - round), &steps, Colour(0, 1.0));
        // The horizon along the upper edge.
        let share = mix(if self.facts.snapshot.working { 0.62 } else { 0.3 }, 0.5);
        let (from, to) = (left + seen.w / 2.0 * (1.0 - share), left + seen.w / 2.0 * (1.0 + share));
        for (thick, solid) in [(7.0, 0.07), (4.5, 0.13), (1.5, 1.0)] {
            let ink = Ink::Blend((from, 0.0), (to, 0.0), vec![(0.0, AMBER.solid(solid)), (0.5, LIGHT.solid(solid)), (1.0, ICE.solid(solid))]);
            self.paint.fill(Area::new(from - thick / 2.0, roof + 0.7 - thick / 2.0, to - from + thick, thick), thick / 2.0, ink);
        }
        if self.stage.small.is_some() || t > 0.3 {
            self.draw_snow(if t > 0.3 { seen } else { Area::new(x, roof, w, bottom - roof) }, r, t <= 0.3 || t > 0.98);
        }
        self.draw_pill(x, w, bottom);
        let shown = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
        self.spots.clear();
        if raised && shown > 0.0 {
            self.paint.clip(seen);
            self.paint.fade = shown;
            self.draw_panel(whole);
            self.paint.fade = 1.0;
            self.paint.unclip();
        }
    }

    fn draw_pill(&mut self, x: f32, w: f32, bottom: f32) {
        let tall = self.tall() - 10.0;
        let top = bottom - tall;
        let parts = self.pill.clone();
        if let [(tool, text, colour)] = parts.as_slice() {
            if tool.is_empty() {
                return self.paint.text(text, Area::new(x, top, w, tall), font(12.0, 600).side(Side::Middle), *colour);
            }
        }
        let mut widths = Vec::new();
        for (tool, text, _) in &parts {
            widths.push((self.mark_width(tool), self.paint.measure(text, font(12.0, 600), 400.0).0));
        }
        let all: f32 = widths.iter().map(|(mark, text)| mark + 5.0 + text).sum::<f32>() + 10.0 * (parts.len() - 1) as f32;
        let mut at = x + (w - all) / 2.0;
        for ((tool, text, colour), (mark, wide)) in parts.iter().zip(widths) {
            let place = Area::new(at.round(), (top + tall / 2.0 - 8.0).round(), 16.0, 16.0);
            if !self.draw_mark(tool, place) {
                self.paint.text(&title(&self.facts, tool), Area::new(at, top, mark + 1.0, tall), font(10.0, 600), DIM);
            }
            self.paint.text(text, Area::new(at + mark + 5.0, top, wide + 2.0, tall), font(12.0, 600), *colour);
            at += mark + 5.0 + wide + 10.0;
        }
    }

    pub fn draw_mark(&mut self, tool: &str, area: Area) -> bool {
        let Some(pixels) = self.marks.get(tool).cloned() else { return false };
        let Some(picture) = self.paint.picture(&format!("mark {tool}"), &pixels, area.w) else { return false };
        self.paint.put(&picture, area, 1.0);
        true
    }

    /// The name above the icon under the mouse.
    fn label(&mut self) -> Option<(Area, String)> {
        let kind = self.named.filter(|_| self.settings.names && self.held.is_none() && self.menu.is_none() && !self.panel_open && self.down.value < 0.01)?;
        let text = match kind {
            Kind::App(at) => self.apps.get(at)?.name.clone(),
            _ => l("Start", "Başlat").into(),
        };
        let (x, icon) = self.place(kind)?;
        let wide = (self.paint.measure(&text, font(12.0, 500), 400.0).0 + 21.0).ceil().min(260.0);
        let left = (x + icon / 2.0 - wide / 2.0).clamp(6.0, (self.wide() - wide - 6.0).max(6.0));
        Some((Area::new(left.round(), (self.floor() - self.edge() - 11.0 - icon - 39.0).round(), wide, 27.0), text))
    }

    fn draw_menu(&mut self) {
        let Some(menu) = self.menu.take() else { return };
        let area = menu.area;
        // The mouse may cross the gap between the menu and the bar.
        self.paint.fill(Area::new(area.x, area.y + area.h, area.w, 14.0), 0.0, GLASS);
        self.paint.shadow(area, 12.0, 15.0, 0.42);
        self.paint.fill(area, 12.0, Colour(0x0b0d13, 1.0));
        self.paint.frame(area, 12.0, 1.0, Colour(0xffffff, 0.09));
        let mut y = area.y + 5.0;
        let mut at = 0;
        let indent = if switches(&menu.rows) { 20.0 } else { 0.0 };
        for row in &menu.rows {
            if let Some((text, act)) = row {
                let place = Area::new(area.x + 5.0, y, area.w - 10.0, 31.0);
                if self.pointed == Some(at) {
                    self.paint.fill(place, 8.0, Colour(0xffffff, 0.1));
                }
                if let Act::Flip(name) = act {
                    if self.settings.clone().switch(name).is_some_and(|on| *on) {
                        let (x, y) = (place.x + 10.0, y + 16.0);
                        self.paint.line((x, y), (x + 4.0, y + 4.0), 1.6, ICE);
                        self.paint.line((x + 4.0, y + 4.0), (x + 11.0, y - 4.0), 1.6, ICE);
                    }
                }
                self.paint.text(text, Area::new(place.x + 10.0 + indent, y, place.w - 18.0 - indent, 31.0), font(13.0, 400), LIGHT);
                at += 1;
                y += 31.0;
            } else {
                self.paint.fill(Area::new(area.x + 13.0, y + 5.0, area.w - 26.0, 1.0), 0.0, Colour(0xffffff, 0.09));
                y += 11.0;
            }
        }
        self.menu = Some(menu);
    }

    /// Writes down what is on the screen, for the check script only.
    fn report(&self) {
        if std::env::var_os("KAVRA_CHECK_PORT").is_none() {
            return;
        }
        let scale = self.stage.scale;
        let point = |area: Area| serde_json::json!([(area.x + area.w / 2.0) * scale, (area.y + area.h / 2.0) * scale]);
        let spots = |all: &[Spot]| all.iter().map(|spot| serde_json::json!({ "name": spot.name, "at": point(spot.area) })).collect::<Vec<_>>();
        let items = self.row.items.iter().filter_map(|item| {
            let (x, wide) = self.place(item.kind)?;
            let name = match item.kind {
                Kind::App(at) => self.apps.get(at).map(|app| app.key.clone())?,
                other => format!("{other:?}").to_lowercase(),
            };
            Some(serde_json::json!({ "key": name, "wide": wide, "at": point(Area::new(x, self.floor() - self.edge() - 11.0 - self.icon, wide, self.icon)) }))
        });
        let mut areas = vec![self.zone()];
        areas.extend(self.panel_open.then(|| self.panel_area().0));
        areas.extend(self.menu.as_ref().map(|menu| menu.area));
        areas.extend(self.launch.is_some().then(|| self.launch_area()));
        areas.extend(self.quick.is_some().then(|| self.quick_area()));
        // How far something reaches over an edge of the screen.
        let over = areas.iter().map(|area| (-area.x).max(-area.y).max(area.x + area.w - self.wide())).fold(0.0, f32::max);
        let state = serde_json::json!({
            "date": self.time.1, "over": over, "saving": crate::tray::saving(), "tray": [self.tray.net.map(i32::from), self.tray.sound.map(i32::from), self.tray.battery.map(|(left, _)| i32::from(left))],
            "ready": lock(&KAVRA.ready).as_ref().map(|release| release.version.clone()), "missing": KAVRA.missing.load(Relaxed), "quick": self.quick.as_ref().map(|quick| spots(&quick.spots)), "items": items.collect::<Vec<_>>(), "icon": self.icon, "grow": self.grow.value, "down": self.down.value, "rise": self.rise.value, "shown": self.shown, "full": KAVRA.full.load(Relaxed),
            "name": self.named.is_some(), "menu": self.menu.as_ref().map(|menu| spots(&menu.spots)), "panel": spots(&self.spots), "pill": self.pill.iter().map(|(tool, text, _)| format!("{tool} {text}")).collect::<Vec<_>>(),
            "said": self.said, "ask": self.door.asks.first().map(|ask| &ask.detail), "sure": self.door.sure, "winter": self.winter(), "snows": self.snowing.elapsed() < SNOWS && !crate::tray::saving(), "find": self.launch.as_ref().map(|launch| serde_json::json!({ "text": launch.text, "picked": launch.picked, "spots": spots(&launch.spots) })), "hole": self.hole.as_ref().map(|hole| serde_json::json!({ "working": hole.working, "made": hole.made, "trouble": hole.trouble })), "shelf": self.shelf, "quotes": self.quotes.iter().map(|quote| format!("{} {}", quote.name, quote.price)).collect::<Vec<_>>(), "page": self.door.page, "offer": self.offer.as_ref().map(|offer| serde_json::json!({ "version": offer.release.version, "share": offer.share, "trouble": offer.trouble })), "look": self.settings.look, "small": self.stage.small.is_some(), "welcome": self.settings.welcome, "limits": self.settings.limits, "tour": self.settings.tour, "bottom": self.stage.floor, "days": self.facts.snapshot.days, "works": self.facts.snapshot.sessions.iter().map(|work| work.cwd.clone()).collect::<Vec<_>>(),
            "apps": self.apps.iter().map(|app| serde_json::json!({ "key": app.key, "name": app.name, "pinned": app.pinned, "windows": app.windows.len(), "icon": self.icons.get(&app.key).is_some_and(|icon| icon.is_some()) })).collect::<Vec<_>>(),
            "around": self.menu.as_ref().map(|menu| format!("{:?}", menu.kind)), "origin": self.origin,
        });
        let _ = std::fs::write(folder().join("state.new"), state.to_string());
        let _ = std::fs::rename(folder().join("state.new"), folder().join("state.json"));
    }
}

fn settings_window(tab: Option<&str>) {
    if let Err(trouble) = std::env::current_exe().and_then(|program| std::process::Command::new(program).arg("--settings").args(tab).spawn()) {
        note(&format!("settings: {trouble}"));
    }
}

fn switches(rows: &[Option<(String, Act)>]) -> bool {
    rows.iter().flatten().any(|(_, act)| matches!(act, Act::Flip(_)))
}

fn rows(windows: &[Window]) -> Vec<Option<(String, Act)>> {
    windows.iter().map(|window| Some((window.title.clone(), Act::Focus(window.id)))).collect()
}

pub fn tint(left: u8) -> Colour {
    match left {
        ..=10 => EMBER,
        ..=25 => AMBER,
        _ => LIGHT,
    }
}

pub fn title(facts: &Facts, tool: &str) -> String {
    facts.snapshot.rows.iter().find(|row| row.tool == tool).map_or_else(|| tool.to_string(), |row| row.title.clone())
}

pub const SMALL: Font = Font { size: 12.0, weight: 400, side: Side::Left, wrap: false, code: false };

/// Games that turn with the mouse hide it.
fn pointer() -> bool {
    let mut about = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe { GetCursorInfo(&mut about).is_ok() && about.flags.0 != 0 }
}

/// Keeps the picture of the week in Pictures and puts it on the clipboard.
fn share(facts: &Facts, marks: &HashMap<String, Arc<Pixels>>) -> Option<()> {
    let card = city::card(facts, marks).map_err(|trouble| note(&format!("card: {trouble}"))).ok()?;
    let desk = home().join("Pictures");
    let desk = if desk.is_dir() { desk } else { folder() };
    let path = desk.join(format!("Kavra {}.png", chrono::Local::now().format("%F")));
    std::fs::write(&path, shell::png(&card)?).ok()?;
    let copied = arboard::Clipboard::new().and_then(|mut board| board.set_image(arboard::ImageData { width: card.width as usize, height: card.height as usize, bytes: card.data.into() }));
    if let Err(trouble) = copied {
        note(&format!("clipboard: {trouble}"));
    }
    shell::open(&path.to_string_lossy());
    Some(())
}
