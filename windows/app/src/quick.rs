//! What a click on the network or the speaker opens: the volume of everything, or the networks around.
use crate::air::{self, View};
use crate::bar::{aside, Act, Bar, Spot};
use crate::paint::{font, Area, Colour, Side, AMBER, DIM, EMBER, ICE, LIGHT};
use crate::panel::sign;
use crate::sound::{self, Sound};
use crate::words::{percent, l};
use crate::{lock, news, shell, watch, KAVRA};
use kavra_core::air::{fits, Air, Lock};
use kavra_core::dock::Kind;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::thread::{park_timeout, Thread};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

const WIDE: f32 = 336.0;
const MOST: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Net,
    Sound,
    Battery,
}

/// What the panel and the thread behind it share.
#[derive(Default)]
struct Shared {
    sound: Option<Sound>,
    looked: bool,
    view: View,
    /// The slider as it moves: the app, or nothing for the speaker.
    wish: Option<(Option<String>, u8)>,
    /// The network that is open in the list.
    asking: Option<Air>,
    joining: bool,
    trouble: Option<String>,
    thread: Option<Thread>,
}

static SHARED: LazyLock<Mutex<Shared>> = LazyLock::new(Mutex::default);
/// Grows with every panel, so the thread of an old one ends.
static TURN: AtomicU32 = AtomicU32::new(0);

pub struct Quick {
    pub part: Part,
    pub spots: Vec<Spot>,
    /// The slider under the pressed mouse, and where it is.
    slide: Option<(Option<String>, Area)>,
    level: Option<(Option<String>, u8, Instant)>,
    /// The password while it is typed. It is never written down, and gone when this closes.
    key: String,
    seen: bool,
    /// The window that had the keyboard before.
    before: Option<HWND>,
    since: Instant,
}

impl Drop for Quick {
    fn drop(&mut self) {
        let mut key = std::mem::take(&mut self.key).into_bytes();
        key.iter_mut().for_each(|letter| *letter = 0);
        std::hint::black_box(&key);
    }
}

fn watch(part: Part, turn: u32) {
    let mut scanned: Option<Instant> = None;
    let mut looked: Option<Instant> = None;
    while TURN.load(Relaxed) == turn {
        let wish = lock(&SHARED).wish.take();
        if let Some((app, level)) = wish {
            sound::set(app.as_deref(), level);
        }
        if looked.is_none_or(|time| time.elapsed() > Duration::from_millis(if part == Part::Sound { 1000 } else { 1800 })) {
            looked = Some(Instant::now());
            if part == Part::Sound {
                let found = sound::look();
                watch::want(found.iter().flat_map(|sound| &sound.apps).filter(|voice| !voice.key.is_empty()).map(|voice| (voice.key.clone(), voice.open.clone())).collect());
                let mut shared = lock(&SHARED);
                shared.sound = found;
                shared.looked = true;
            } else {
                let scan = scanned.is_none_or(|time| time.elapsed() > Duration::from_secs(12));
                if scan {
                    scanned = Some(Instant::now());
                }
                let view = air::look(scan);
                lock(&SHARED).view = view;
            }
            watch::rouse();
            news();
        }
        park_timeout(Duration::from_millis(300));
    }
}

fn stir() {
    if let Some(thread) = &lock(&SHARED).thread {
        thread.unpark();
    }
}

impl Bar {
    /// Which of the signs beside the clock is at this place.
    pub fn tray_part(&self, x: f32) -> Part {
        let x = x - self.place(Kind::Tray).map_or(0.0, |(from, _)| from);
        let after = if self.tray.sound.is_some() { 46.5 } else { 22.5 };
        if self.tray.battery.is_some() && x >= after {
            Part::Battery
        } else if self.tray.sound.is_some() && x >= 22.5 {
            Part::Sound
        } else {
            Part::Net
        }
    }

    pub fn show_quick(&mut self, part: Part) {
        self.close_quick(false);
        self.close_all();
        let turn = TURN.fetch_add(1, Relaxed) + 1;
        *lock(&SHARED) = Shared::default();
        self.quick = Some(Quick { part, spots: vec![], slide: None, level: None, key: String::new(), seen: false, before: None, since: Instant::now() });
        let thread = std::thread::spawn(move || {
            shell::com();
            watch(part, turn);
        });
        lock(&SHARED).thread = Some(thread.thread().clone());
        self.show_now();
        self.watch_outside();
        self.wake();
    }

    pub fn close_quick(&mut self, back: bool) {
        let Some(quick) = self.quick.take() else { return };
        TURN.fetch_add(1, Relaxed);
        stir();
        self.pointed = None;
        if let Some(before) = quick.before.filter(|before| back && !before.is_invalid() && !shell::ours(*before)) {
            shell::focus(before.0 as isize);
        }
        self.decide();
        self.wake();
    }

    /// Pressing on a slider moves it at once.
    pub fn grab(&mut self, at: usize, x: f32) -> bool {
        let Some(quick) = &mut self.quick else { return false };
        let Some(Spot { act: Some(Act::Slide(app)), area, .. }) = quick.spots.get(at) else { return false };
        quick.slide = Some((app.clone(), *area));
        self.slide(x)
    }

    pub fn slide(&mut self, x: f32) -> bool {
        let Some(quick) = &mut self.quick else { return false };
        let Some((app, area)) = quick.slide.clone() else { return false };
        let level = ((x - area.x) / area.w * 100.0).round().clamp(0.0, 100.0) as u8;
        self.loud(app, level);
        true
    }

    fn loud(&mut self, app: Option<String>, level: u8) {
        if let Some(quick) = &mut self.quick {
            quick.level = Some((app.clone(), level, Instant::now()));
        }
        lock(&SHARED).wish = Some((app, level));
        stir();
        self.dirty = true;
    }

    pub fn drop_slide(&mut self) -> bool {
        self.quick.as_mut().is_some_and(|quick| quick.slide.take().is_some())
    }

    /// The wheel over the speaker or its panel.
    pub fn turn_wheel(&mut self, lines: i32) -> bool {
        let (_, x, y) = self.cursor();
        let under = self.under(x, y);
        let on_sign = matches!(under, crate::bar::Under::Tray) && self.tray_part(x) == Part::Sound;
        if !on_sign && !(self.quick.as_ref().is_some_and(|quick| quick.part == Part::Sound) && matches!(under, crate::bar::Under::Quick(_))) {
            return false;
        }
        let now = self.quick.as_ref().and_then(|quick| quick.level.clone()).filter(|(app, _, since)| app.is_none() && since.elapsed() < Duration::from_millis(1500)).map(|(_, level, _)| level).or(self.tray.sound).unwrap_or(0);
        let level = (i32::from(now) - lines * 2 / 3).clamp(0, 100) as u8;
        if self.quick.is_some() {
            self.loud(None, level);
        } else {
            self.tray.sound = Some(level);
            lock(&KAVRA.tray).sound = Some(level);
            aside(move || sound::set(None, level));
            self.dirty = true;
        }
        true
    }

    pub fn quick_act(&mut self, act: Act) {
        match act {
            Act::Mute(app, on) => aside(move || {
                sound::mute(app.as_deref(), on);
                if let Some(sound) = sound::look() {
                    lock(&SHARED).sound = Some(sound);
                }
                watch::rouse();
                news();
            }),
            Act::Out(id) => aside(move || {
                sound::send(&id);
                if let Some(sound) = sound::look() {
                    lock(&SHARED).sound = Some(sound);
                }
                watch::rouse();
                news();
            }),
            Act::Radio(on) => {
                lock(&SHARED).view = View::Asking;
                aside(move || {
                    air::turn(on);
                    std::thread::sleep(Duration::from_millis(600));
                    let view = air::look(true);
                    lock(&SHARED).view = view;
                    news();
                });
            }
            Act::Air(air) => {
                let mut shared = lock(&SHARED);
                if shared.joining {
                    return;
                }
                shared.trouble = None;
                let again = shared.asking.as_ref().is_some_and(|old| old.ssid == air.ssid);
                shared.asking = (!again).then(|| air.clone());
                drop(shared);
                if let Some(quick) = &mut self.quick {
                    quick.key.clear();
                    quick.seen = false;
                }
                if again {
                    return;
                }
                if air.profile.is_some() && !air.on {
                    return self.join();
                }
                if air.lock != Lock::Open && air.lock != Lock::Veiled && !air.on {
                    // The password needs the keyboard.
                    let before = shell::front();
                    if let Some(quick) = &mut self.quick {
                        quick.before.get_or_insert(before);
                        quick.since = Instant::now();
                    }
                    shell::focus(self.window().0 as isize);
                }
            }
            Act::Join => self.join(),
            Act::Seen => {
                if let Some(quick) = &mut self.quick {
                    quick.seen = !quick.seen;
                }
            }
            Act::Part => {
                lock(&SHARED).asking = None;
                aside(|| {
                    air::leave();
                    std::thread::sleep(Duration::from_millis(700));
                    let view = air::look(false);
                    lock(&SHARED).view = view;
                    watch::rouse();
                    news();
                });
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn join(&mut self) {
        let key = self.quick.as_ref().map(|quick| quick.key.clone()).unwrap_or_default();
        let mut shared = lock(&SHARED);
        let Some(air) = shared.asking.clone().filter(|_| !shared.joining) else { return };
        if air.profile.is_none() && !fits(air.lock, &key) {
            shared.trouble = Some(l("A Wi-Fi password has at least 8 letters.", "Wi-Fi şifresi en az 8 harf olur.").into());
            return self.dirty = true;
        }
        (shared.joining, shared.trouble) = (true, None);
        drop(shared);
        aside(move || {
            let result = air::join(&air, &key);
            let view = air::look(false);
            let mut shared = lock(&SHARED);
            shared.joining = false;
            shared.view = view;
            match result {
                Ok(()) => shared.asking = None,
                Err(trouble) => shared.trouble = Some(trouble),
            }
            drop(shared);
            watch::rouse();
            news();
        });
        self.dirty = true;
    }

    /// Whether the letter was for this panel.
    pub fn quick_letter(&mut self, letter: char) -> bool {
        if self.quick.is_none() {
            return false;
        }
        match letter {
            '\u{1b}' => self.close_quick(true),
            '\r' => self.join(),
            letter => {
                let typing = lock(&SHARED).asking.as_ref().is_some_and(|air| air.profile.is_none());
                let Some(quick) = self.quick.as_mut().filter(|_| typing) else { return true };
                match letter {
                    '\u{8}' => drop(quick.key.pop()),
                    '\u{7f}' => quick.key.clear(),
                    '\u{16}' => {
                        let more = arboard::Clipboard::new().and_then(|mut board| board.get_text()).unwrap_or_default();
                        quick.key.extend(more.trim().chars().filter(|letter| !letter.is_control()).take(127));
                    }
                    letter if !letter.is_control() && quick.key.chars().count() < 127 => quick.key.push(letter),
                    _ => {}
                }
                lock(&SHARED).trouble = None;
                self.dirty = true;
            }
        }
        true
    }

    /// The keyboard went elsewhere.
    pub fn quick_blur(&mut self) {
        if self.quick.as_ref().is_some_and(|quick| quick.before.is_some() && quick.since.elapsed() > Duration::from_millis(400)) {
            self.close_quick(false);
        }
    }

    fn quick_tall(&self, part: Part) -> f32 {
        let shared = lock(&SHARED);
        58.0 + match part {
            Part::Sound => match &shared.sound {
                Some(sound) => 50.0 + if sound.outs.len() > 1 { 30.0 + sound.outs.len().min(5) as f32 * 34.0 } else { 0.0 } + if sound.apps.is_empty() { 0.0 } else { 30.0 + sound.apps.len().min(5) as f32 * 40.0 } + 8.0,
                None => 46.0,
            },
            _ => match &shared.view {
                View::On(all) if !all.is_empty() => {
                    let open = shared.asking.as_ref().filter(|asking| all.iter().take(MOST).any(|air| air.ssid == asking.ssid));
                    all.len().min(MOST) as f32 * 40.0 + open.map_or(0.0, |_| if shared.trouble.is_some() { 72.0 } else { 50.0 }) + 10.0
                }
                View::Hidden => 100.0,
                _ => 56.0,
            },
        }
    }

    pub fn quick_area(&self) -> Area {
        let part = self.quick.as_ref().map_or(Part::Net, |quick| quick.part);
        let (x, wide) = self.place(Kind::Tray).unwrap_or((self.wide(), 0.0));
        let middle = x + if part == Part::Sound { 34.0 } else { 9.0_f32.min(wide) };
        let tall = self.quick_tall(part);
        let floor = self.floor() - self.edge() - self.tall() - 10.0;
        Area::new((middle - WIDE / 2.0).clamp(8.0, (self.wide() - WIDE - 8.0).max(8.0)).round(), (floor - tall).max(8.0).round(), WIDE, tall)
    }

    pub fn draw_quick(&mut self) {
        // The place depends on which panel it is, so it comes first.
        let area = self.quick_area();
        let Some(mut quick) = self.quick.take() else { return };
        quick.spots.clear();
        self.paint.fill(Area::new(area.x, area.y + area.h, area.w, 14.0), 0.0, Colour(0, 0.0042));
        self.paint.shadow(area, 18.0, 16.0, 0.42);
        self.paint.fill(area, 18.0, Colour(0x0b0d13, 1.0));
        self.paint.frame(area, 18.0, 1.0, Colour(0xffffff, 0.09));
        self.paint.clip(area);
        let (left, right) = (area.x + 18.0, area.x + area.w - 18.0);
        let title = if quick.part == Part::Sound { l("Sound", "Ses") } else { "Wi-Fi" };
        self.paint.text(title, Area::new(left, area.y + 14.0, 160.0, 28.0), font(15.0, 600), LIGHT);
        let page = if quick.part == Part::Sound { "ms-settings:sound" } else { "ms-settings:network-wifi" };
        let gear = Area::new(right - 26.0, area.y + 14.0, 30.0, 28.0);
        self.quick_spot(&mut quick, "gear", gear, Some(Act::Start(page.into())), 8.0);
        sign(&self.paint, "gear", gear, DIM);
        if quick.part == Part::Sound { self.draw_sound(&mut quick, area) } else { self.draw_air(&mut quick, area) }
        self.paint.unclip();
        self.quick = Some(quick);
    }

    fn quick_spot(&mut self, quick: &mut Quick, name: &str, area: Area, act: Option<Act>, round: f32) -> bool {
        let on = self.pointed == Some(quick.spots.len());
        if on && act.is_some() && !matches!(act, Some(Act::Slide(_))) {
            self.paint.fill(area, round, Colour(0xffffff, 0.09));
        }
        quick.spots.push(Spot { name: name.into(), area, act, hint: String::new() });
        on
    }

    fn slider(&mut self, quick: &mut Quick, name: &str, area: Area, app: Option<String>, level: u8, mute: bool) -> u8 {
        let held = quick.slide.as_ref().is_some_and(|(held, _)| *held == app);
        // What was just chosen counts until Windows has said the same.
        let own = quick.level.as_ref().filter(|(own, _, since)| *own == app && (held || since.elapsed() < Duration::from_millis(1200))).map(|(_, level, _)| *level);
        let level = own.unwrap_or(level);
        let on = self.quick_spot(quick, name, area, Some(Act::Slide(app)), 0.0) || held;
        let (middle, end) = (area.y + area.h / 2.0, area.w * f32::from(level) / 100.0);
        self.paint.fill(Area::new(area.x, middle - 2.5, area.w, 5.0), 2.5, Colour(0xffffff, 0.14));
        let ink = if mute && own.is_none() { DIM } else { ICE };
        self.paint.fill(Area::new(area.x, middle - 2.5, end.max(2.5), 5.0), 2.5, ink);
        self.paint.fill(Area::new(area.x + end, middle, 0.0, 0.0).grown(if on { 8.0 } else { 6.5 }), 8.0, LIGHT);
        level
    }

    fn draw_sound(&mut self, quick: &mut Quick, area: Area) {
        let (sound, looked) = {
            let shared = lock(&SHARED);
            (shared.sound.clone(), shared.looked)
        };
        let (left, wide) = (area.x + 18.0, area.w - 36.0);
        let mut y = area.y + 50.0;
        let Some(sound) = sound else {
            let text = if looked { l("No speaker is connected.", "Bağlı bir hoparlör yok.") } else { l("Looking…", "Bakıyorum…") };
            return self.paint.text(text, Area::new(left, y, wide, 30.0), font(13.0, 400), DIM);
        };
        let place = Area::new(left - 6.0, y + 4.0, 34.0, 32.0);
        self.quick_spot(quick, "mute", place, Some(Act::Mute(None, !sound.mute)), 9.0);
        self.draw_speaker(place.x + 9.0, place.y + 16.0, if sound.mute { 0 } else { sound.level.max(1) }, LIGHT, DIM);
        let level = self.slider(quick, "volume", Area::new(left + 40.0, y + 4.0, wide - 90.0, 32.0), None, sound.level, sound.mute);
        self.paint.text(&percent(level), Area::new(left + wide - 44.0, y + 4.0, 44.0, 32.0), font(13.0, 600).side(Side::Right), LIGHT);
        y += 50.0;
        if sound.outs.len() > 1 {
            self.paint.text(l("Where it plays", "Nereden çalsın"), Area::new(left, y + 6.0, wide, 16.0), font(11.0, 500), DIM);
            y += 30.0;
            for (id, name, used) in sound.outs.iter().take(5) {
                let place = Area::new(left - 8.0, y, wide + 16.0, 32.0);
                self.quick_spot(quick, "out", place, Some(Act::Out(id.clone())), 9.0);
                self.draw_tick(place, *used);
                self.paint.text(name, Area::new(left + 22.0, y, wide - 24.0, 32.0), font(13.0, if *used { 600 } else { 400 }), if *used { LIGHT } else { DIM });
                y += 34.0;
            }
        }
        if !sound.apps.is_empty() {
            self.paint.text(l("Apps", "Uygulamalar"), Area::new(left, y + 6.0, wide, 16.0), font(11.0, 500), DIM);
            y += 30.0;
            for voice in sound.apps.iter().take(5) {
                let place = Area::new(left - 6.0, y + 2.0, 36.0, 34.0);
                self.quick_spot(quick, "mute app", place, Some(Act::Mute(Some(voice.key.clone()), !voice.mute)), 9.0);
                let icon = Area::new(place.x + 6.0, place.y + 5.0, 24.0, 24.0);
                let solid = if voice.mute { 0.35 } else { 1.0 };
                match self.icon_of(&voice.key).and_then(|pixels| self.paint.picture(&format!("quick {}", voice.key), &pixels, 24.0)) {
                    Some(picture) => self.paint.put(&picture, icon, solid),
                    None => self.draw_speaker(icon.x + 4.0, icon.y + 12.0, if voice.mute { 0 } else { 60 }, DIM, DIM),
                }
                self.paint.text(&voice.name, Area::new(left + 40.0, y, wide - 90.0, 16.0), font(11.5, 500), if voice.mute { DIM } else { LIGHT });
                let level = self.slider(quick, &format!("app {}", voice.name), Area::new(left + 40.0, y + 14.0, wide - 90.0, 22.0), Some(voice.key.clone()), voice.level, voice.mute);
                self.paint.text(&percent(level), Area::new(left + wide - 44.0, y + 10.0, 44.0, 26.0), font(12.0, 500).side(Side::Right), DIM);
                y += 40.0;
            }
        }
    }

    fn draw_tick(&mut self, place: Area, on: bool) {
        if on {
            let (x, y) = (place.x + 9.0, place.y + place.h / 2.0);
            self.paint.line((x, y), (x + 4.0, y + 4.0), 1.6, ICE);
            self.paint.line((x + 4.0, y + 4.0), (x + 11.0, y - 4.0), 1.6, ICE);
        }
    }

    fn draw_switch(&mut self, quick: &mut Quick, place: Area, on: bool) {
        self.quick_spot(quick, "radio", place, Some(Act::Radio(!on)), 11.0);
        self.paint.fill(place, 11.0, if on { ICE } else { Colour(0xffffff, 0.2) });
        self.paint.fill(Area::new(if on { place.x + place.w - 11.0 } else { place.x + 11.0 }, place.y + 11.0, 0.0, 0.0).grown(8.0), 8.0, LIGHT);
    }

    fn pill(&mut self, quick: &mut Quick, name: &str, text: &str, right: f32, y: f32, act: Option<Act>) -> f32 {
        let wide = self.paint.measure(text, font(12.0, 600), 300.0).0 + 26.0;
        let place = Area::new(right - wide, y, wide, 32.0);
        let quiet = act.is_none();
        self.paint.fill(place, 16.0, LIGHT.solid(if quiet { 0.3 } else { 1.0 }));
        self.quick_spot(quick, name, place, act, 16.0);
        self.paint.text(text, place, font(12.0, 600).side(Side::Middle), Colour(0x0b0d13, 1.0));
        place.x
    }

    fn draw_air(&mut self, quick: &mut Quick, area: Area) {
        let (view, asking, joining, trouble) = {
            let shared = lock(&SHARED);
            (shared.view.clone(), shared.asking.clone(), shared.joining, shared.trouble.clone())
        };
        let (left, wide) = (area.x + 18.0, area.w - 36.0);
        let mut y = area.y + 50.0;
        if matches!(view, View::On(_) | View::Off | View::Hidden) {
            self.draw_switch(quick, Area::new(area.x + area.w - 92.0, area.y + 17.0, 40.0, 22.0), view != View::Off);
        }
        let say = match &view {
            View::Asking => l("Looking…", "Bakıyorum…"),
            View::Without if self.tray.net.is_some() => l("Connected with a cable.", "Kabloyla bağlı."),
            View::Without => l("This computer has no Wi-Fi.", "Bu bilgisayarda Wi-Fi yok."),
            View::Off => l("Wi-Fi is off.", "Wi-Fi kapalı."),
            View::Hidden => l("Windows shows the networks only to apps that may use the location. Allow it for desktop apps.", "Windows ağları sadece konum izni olan uygulamalara gösteriyor. Masaüstü uygulamalarına izin ver."),
            View::On(all) if all.is_empty() => l("No network is near.", "Yakında ağ yok."),
            View::On(_) => "",
        };
        if !say.is_empty() {
            self.paint.text(say, Area::new(left, y, wide, 52.0), font(13.0, 400).wrap(), DIM);
            if view == View::Hidden {
                self.pill(quick, "location", l("Open the setting", "Ayarı aç"), left + wide, area.y + area.h - 46.0, Some(Act::Start("ms-settings:privacy-location".into())));
            }
            return;
        }
        let View::On(all) = view else { return };
        for air in all.iter().take(MOST) {
            let open = asking.as_ref().is_some_and(|asking| asking.ssid == air.ssid);
            let place = Area::new(left - 8.0, y, wide + 16.0, 38.0);
            // A school or a company wants more than a password, which only Windows itself can ask for.
            let act = if air.lock == Lock::Other && air.profile.is_none() { Act::Start("ms-settings:network-wifi".into()) } else { Act::Air(air.clone()) };
            self.quick_spot(quick, &format!("air {}", air.name()), place, Some(act), 10.0);
            for bar in 0..4u8 {
                let tall = 4.0 + 3.0 * f32::from(bar);
                self.paint.fill(Area::new(left + 4.5 * f32::from(bar), y + 25.5 - tall, 3.0, tall), 1.0, if bar >= air.bars() { LIGHT.solid(0.2) } else if air.on { ICE } else { LIGHT });
            }
            let about = match air {
                _ if open && joining => l("Connecting…", "Bağlanıyor…"),
                air if air.on => l("Connected", "Bağlı"),
                air if air.profile.is_some() => l("Known", "Kayıtlı"),
                air if air.lock == Lock::Open => l("No password", "Şifresiz"),
                _ => "",
            };
            let room = if about.is_empty() { 20.0 } else { self.paint.measure(about, font(11.5, 400), 200.0).0 + 10.0 };
            self.paint.text(&air.name(), Area::new(left + 28.0, y, wide - 28.0 - room, 38.0), font(13.5, if air.on { 600 } else { 400 }), LIGHT);
            self.paint.text(about, Area::new(left + wide - 130.0, y, 130.0, 38.0), font(11.5, 400).side(Side::Right), if air.on { ICE } else if air.lock == Lock::Open { AMBER } else { DIM });
            if about.is_empty() {
                let (x, y) = (left + wide - 12.0, y + 19.0);
                self.paint.fill(Area::new(x, y - 1.0, 10.0, 7.5), 1.8, DIM);
                self.paint.frame(Area::new(x + 2.0, y - 6.0, 6.0, 9.0), 3.0, 1.4, DIM);
            }
            y += 40.0;
            if !open {
                continue;
            }
            let line = y + 4.0;
            if air.on {
                self.pill(quick, "leave", l("Disconnect", "Bağlantıyı kes"), left + wide, line, Some(Act::Part));
            } else if air.profile.is_none() && matches!(air.lock, Lock::Open | Lock::Veiled) {
                let end = self.pill(quick, "join", l("Connect", "Bağlan"), left + wide, line, (!joining).then_some(Act::Join));
                self.paint.text(l("Others can listen in here.", "Burada başkaları dinleyebilir."), Area::new(left + 28.0, line, end - left - 34.0, 32.0), font(11.5, 400), DIM);
            } else if air.profile.is_none() {
                let end = self.pill(quick, "join", l("Connect", "Bağlan"), left + wide, line, (!joining && fits(air.lock, &quick.key)).then_some(Act::Join));
                let field = Area::new(left + 24.0, line, end - left - 32.0, 32.0);
                self.paint.fill(field, 10.0, Colour(0xffffff, 0.09));
                let look = Area::new(field.x + field.w - 30.0, field.y + 3.0, 26.0, 26.0);
                self.quick_spot(quick, "seen", look, Some(Act::Seen), 7.0);
                self.paint.frame(Area::new(look.x + 5.0, look.y + 8.5, 16.0, 9.0), 4.5, 1.4, if quick.seen { ICE } else { DIM });
                self.paint.fill(Area::new(look.x + 13.0, look.y + 13.0, 0.0, 0.0).grown(2.2), 2.2, if quick.seen { ICE } else { DIM });
                let text = Area::new(field.x + 11.0, field.y, field.w - 44.0, 32.0);
                let shown = if quick.seen { quick.key.clone() } else { "•".repeat(quick.key.chars().count()) };
                let end = self.paint.measure(&shown, font(13.0, 500), 4000.0).0;
                let over = (end - text.w + 4.0).max(0.0);
                if shown.is_empty() {
                    self.paint.text(l("Password", "Şifre"), text, font(13.0, 400), DIM);
                }
                self.paint.clip(text);
                self.paint.text(&shown, Area { x: text.x - over, w: end + 40.0, ..text }, font(13.0, 500), LIGHT);
                self.paint.unclip();
                self.paint.fill(Area::new(text.x + end - over + 1.0, text.y + 8.0, 1.5, 16.0), 0.0, ICE);
            }
            if let Some(trouble) = &trouble {
                self.paint.text(trouble, Area::new(left + 28.0, line + 36.0, wide - 28.0, 18.0), font(11.5, 400), EMBER);
            }
            y += if trouble.is_some() { 72.0 } else { 50.0 };
        }
    }
}
