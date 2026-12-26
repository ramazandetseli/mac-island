//! The live screen on the phone: Kavra opens a page for one person, films the screen while somebody looks, and closes it again.
use crate::config::note;
use crate::phone::Saved;
use crate::words::l;
use crate::{film, lock, news, shell, touch, tray, tunnel};
use kavra_core::live::{act, trusted, Act, Pace, SEAL};
use kavra_core::wire::{random, Line, Wire};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// The same page as on the Mac.
const PAGE: &str = include_str!("../../../mac/Sources/Page.swift");
/// Closes when nobody has looked for this long.
const PATIENCE: Duration = Duration::from_secs(180);

struct Viewer {
    line: Line,
    pace: Mutex<Pace>,
    /// The phone needs a picture that stands on its own.
    fresh: AtomicBool,
    bits: AtomicU32,
    /// Which screen.
    screen: AtomicUsize,
    video: bool,
}

struct Room {
    number: u32,
    _wire: Wire,
    _tunnel: Option<tunnel::Tunnel>,
    ready: bool,
    card: i64,
    viewer: Option<Arc<Viewer>>,
    alone: Instant,
}

static ROOM: Mutex<Option<Room>> = Mutex::new(None);
static NUMBER: AtomicU32 = AtomicU32::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn on() -> bool {
    lock(&ROOM).is_some()
}

pub fn watched() -> bool {
    lock(&ROOM).as_ref().is_some_and(|room| room.viewer.is_some())
}

fn page(mark: &str) -> String {
    // Git may have given the file the line ends of Windows.
    let all = PAGE.replace("\r\n", "\n");
    let inside = all.split_once("#\"\"\"\n").and_then(|(_, rest)| rest.split_once("\n\"\"\"#")).map_or("", |(page, _)| page);
    inside.replace("MARK", mark).replace("TONGUE", l("en", "tr")).replace("SYSTEM", "windows")
}

fn button(text: &str, data: &str) -> Value {
    json!({ "text": text, "callback_data": data })
}

/// The check script has no Telegram and no tunnel. It only gets around them when the bot is on this computer too.
fn playing(saved: &Saved) -> Option<[u8; 32]> {
    let seal = std::env::var("KAVRA_SEAL").ok().filter(|_| saved.relay.starts_with("http://127.0.0.1"))?;
    let bytes: Vec<u8> = (0..seal.len() / 2).filter_map(|at| u8::from_str_radix(seal.get(at * 2..at * 2 + 2)?, 16).ok()).collect();
    bytes.try_into().ok()
}

/// Everything here runs on a thread that writes to the phone.
pub fn open(saved: &Saved) {
    if shell::locked() {
        return saved.write(l("The computer is locked, so there is no screen to show. Unlock it there first.", "Bilgisayar kilitli, gösterecek ekran yok. Önce kilidi oradan aç."), None);
    }
    let seal = playing(saved);
    if seal.is_none() && !tunnel::tool().exists() {
        let text = l(
            "The live screen needs cloudflared, Cloudflare's free connection tool. It carries the picture from the computer to your phone and needs no account. Shall I download it to the computer? About 65 MB.",
            "Canlı ekran için cloudflared lazım: Cloudflare'ın ücretsiz bağlantı programı. Görüntüyü bilgisayardan telefona o taşıyor, hesap istemiyor. Bilgisayara indireyim mi? Yaklaşık 65 MB.",
        );
        return saved.write(text, Some(json!({ "inline_keyboard": [[button(l("Download", "İndir"), "tool"), button(l("No", "Hayır"), "drop:0")]] })));
    }
    close("");
    let number = NUMBER.fetch_add(1, Relaxed) + 1;
    let (secret, since) = (random(16), chrono::Local::now().timestamp());
    let mine = saved.clone();
    let wire = Wire::start(secret.clone(), |mark| crate::words::for_phone(|| page(mark)), move |line| greet(line, number, &mine, seal.unwrap_or(SEAL), since));
    let Ok(wire) = wire.map_err(|trouble| note(&format!("live: {trouble}"))) else { return };
    let port = wire.port;
    let tunnel = if seal.is_none() {
        saved.write(l("Opening the live screen. This can take up to a minute.", "Canlı ekranı açıyorum, bir dakikayı bulabilir."), None);
        let (up, down, secret) = (saved.clone(), saved.clone(), secret.clone());
        let started = tunnel::Tunnel::start(
            port,
            move |host| {
                let (saved, link) = (up.clone(), format!("{host}/{secret}"));
                std::thread::spawn(move || {
                    crate::words::to_phone();
                    tunnel::wait(&link);
                    ready(&saved, number, &link);
                });
            },
            move |trouble| crate::words::for_phone(|| fail(&down, number, &trouble)),
        );
        match started {
            Ok(tunnel) => Some(tunnel),
            Err(trouble) => return blocked(saved, &trouble),
        }
    } else {
        None
    };
    *lock(&ROOM) = Some(Room { number, _wire: wire, _tunnel: tunnel, ready: false, card: 0, viewer: None, alone: Instant::now() });
    news();
    if seal.is_some() {
        ready(saved, number, &format!("http://127.0.0.1:{port}/{secret}"));
    }
    watch(saved.clone(), number);
}

fn here<T>(number: u32, act: impl FnOnce(&mut Room) -> T) -> Option<T> {
    lock(&ROOM).as_mut().filter(|room| room.number == number).map(act)
}

fn ready(saved: &Saved, number: u32, link: &str) {
    if here(number, |room| (room.ready, room.alone) = (true, Instant::now())).is_none() {
        return;
    }
    let text = l("The live screen is ready. If the page does not load, wait a minute and press Reload.", "Canlı ekran hazır. Sayfa açılmazsa bir dakika bekleyip Yeniden Yükle'ye bas.");
    let card = saved.write_id(text, Some(json!({ "inline_keyboard": [[{ "text": l("Open the screen", "Ekranı aç"), "web_app": { "url": link } }], [button(l("Close it", "Kapat"), "dark")]] })));
    here(number, |room| room.card = card);
}

fn blocked(saved: &Saved, trouble: &str) {
    note(&format!("tunnel: {trouble}"));
    let text = l("I could not open the connection. Try again; if it fails once more, connect the computer to your phone's hotspot.", "Bağlantıyı açamadım. Bir daha dene; yine olmazsa bilgisayarı telefonunun internetine bağla.");
    saved.write(&if trouble.is_empty() { text.into() } else { format!("{text}\n\n{trouble}") }, None);
}

/// The tunnel has ended by itself.
fn fail(saved: &Saved, number: u32, trouble: &str) {
    match here(number, |room| room.ready) {
        Some(true) => close(l("The connection ended. Press Live screen to open a new one.", "Bağlantı bitti. Yenisi için Canlı ekran'a bas.")),
        Some(false) => {
            close("");
            blocked(saved, trouble);
        }
        None => {}
    }
}

/// Closes the way in, and writes why under the old button.
pub fn close(why: &str) {
    let room = lock(&ROOM).take();
    if let Some(room) = room {
        if let Some(viewer) = &room.viewer {
            viewer.line.close();
        }
        // First the way in is gone, and only then does the phone say so.
        let card = room.card;
        drop(room);
        if let Some(saved) = crate::phone::paired().filter(|_| card != 0 && !why.is_empty()) {
            saved.rewrite(card, why, None);
        }
        touch::perform(&Act::Press(false), RECT::default());
        news();
    }
}

/// From the island, the settings or the phone.
pub fn dark() {
    std::thread::spawn(|| {
        crate::words::to_phone();
        close(l("The live screen is closed.", "Canlı ekran kapandı."));
    });
}

/// Closes a room where nobody is, and one that has not come up.
fn watch(saved: Saved, number: u32) {
    std::thread::spawn(move || {
        crate::words::to_phone();
        let begin = Instant::now();
        while let Some((ready, idle)) = here(number, |room| (room.ready, room.viewer.is_none().then(|| room.alone.elapsed()))) {
            if !ready && begin.elapsed() > Duration::from_secs(100) {
                fail(&saved, number, "");
            } else if ready && idle.is_some_and(|time| time > PATIENCE) {
                close(l("Nobody was watching for 3 minutes, so I closed the live screen.", "3 dakika kimse izlemedi, canlı ekranı kapattım."));
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}

pub fn fetch(saved: &Saved, message: i64) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    saved.rewrite(message, l("Downloading…", "İndiriyorum…"), None);
    let done = tunnel::download().map_err(|trouble| note(&format!("cloudflared: {trouble}"))).is_ok();
    BUSY.store(false, Relaxed);
    saved.rewrite(message, if done { l("Ready.", "Hazır.") } else { l("I could not download it. Check the computer's internet and try again.", "İndiremedim. Bilgisayarın internetine bakıp yeniden dene.") }, None);
    if done {
        open(saved);
    }
}

// ---- somebody opens the page

fn greet(line: Line, number: u32, saved: &Saved, seal: [u8; 32], since: i64) {
    crate::words::to_phone();
    let mut viewer: Option<Arc<Viewer>> = None;
    line.read(|text, body| {
        let Some(raw) = text.then(|| serde_json::from_slice::<Value>(&body).ok()).flatten() else { return };
        if let Some(viewer) = &viewer {
            return hear(&raw, viewer, saved);
        }
        let known = raw["hello"].as_str().is_some_and(|hello| trusted(hello, &seal, saved.bot_id, saved.chat, since, chrono::Local::now().timestamp()));
        let allowed = crate::phone::paired().is_some_and(|now| now.full && now.chat == saved.chat);
        if !known || !allowed {
            return line.close();
        }
        viewer = join(&line, number, raw["video"] == true);
        if viewer.is_none() {
            line.close();
        }
    });
    if let Some(viewer) = viewer {
        let left = here(number, |room| {
            let mine = room.viewer.as_ref().is_some_and(|now| Arc::ptr_eq(now, &viewer));
            if mine {
                (room.viewer, room.alone) = (None, Instant::now());
            }
            mine
        });
        if left == Some(true) {
            touch::perform(&Act::Press(false), RECT::default());
            news();
        }
    }
}

fn join(line: &Line, number: u32, video: bool) -> Option<Arc<Viewer>> {
    let viewer = Arc::new(Viewer { line: line.clone(), pace: Mutex::new(Pace::new(Instant::now())), fresh: AtomicBool::new(true), bits: AtomicU32::new(2_000_000), screen: AtomicUsize::new(0), video });
    let old = here(number, |room| room.viewer.replace(viewer.clone()))?;
    if let Some(old) = old {
        old.line.say(&json!({ "taken": true }).to_string());
        std::thread::sleep(Duration::from_millis(100));
        old.line.close();
    }
    line.say(&welcome(0).to_string());
    news();
    let (mine, camera) = (viewer.clone(), number);
    std::thread::spawn(move || {
        shell::com();
        show(&mine, camera);
    });
    Some(viewer)
}

fn welcome(screen: usize) -> Value {
    let all = film::screens();
    let wide = all.get(screen).map_or(1920, |place| place.right - place.left);
    json!({ "ready": { "width": wide, "natural": true, "hands": true, "locked": shell::locked(), "screens": all.len() } })
}

fn hear(raw: &Value, viewer: &Arc<Viewer>, saved: &Saved) {
    if !raw["beat"].is_null() {
        return viewer.line.say(r#"{"beat":1}"#);
    }
    if let Some(number) = raw["got"].as_u64() {
        if let Some(bits) = lock(&viewer.pace).arrived(number as u32, Instant::now()) {
            viewer.bits.store(bits, Relaxed);
        }
        return;
    }
    if !raw["fresh"].is_null() {
        return viewer.fresh.store(true, Relaxed);
    }
    if let Some(text) = raw["job"].as_str().filter(|text| !text.is_empty()) {
        crate::jobs::draft(saved, text);
        return;
    }
    let Some(act) = act(raw) else { return };
    let all = film::screens();
    if act == Act::Screen {
        let next = (viewer.screen.load(Relaxed) + 1) % all.len().max(1);
        viewer.screen.store(next, Relaxed);
        return viewer.line.say(&welcome(next).to_string());
    }
    let Some(place) = all.get(viewer.screen.load(Relaxed)).or(all.first()) else { return };
    if let Some((x, y)) = touch::perform(&act, *place) {
        viewer.line.say(&json!({ "at": [x, y] }).to_string());
    }
}

/// Films until the viewer has gone.
fn show(viewer: &Arc<Viewer>, number: u32) {
    let mut eye: Option<film::Eye> = None;
    let mut coder: Option<film::Coder> = None;
    let (mut video, mut blind, mut told, mut bits) = (viewer.video, 0, Vec::new(), 0);
    let mut last = Instant::now();
    while here(number, |room| room.viewer.as_ref().is_some_and(|now| Arc::ptr_eq(now, viewer))) == Some(true) {
        // Fewer pictures on the battery.
        let step = Duration::from_millis(if !video { 200 } else if tray::saving() { 80 } else { 45 });
        std::thread::sleep(step.saturating_sub(last.elapsed()).max(Duration::from_millis(4)));
        if !lock(&viewer.pace).free() {
            continue;
        }
        let passed = std::mem::replace(&mut last, Instant::now()).elapsed();
        let all = film::screens();
        let Some(place) = all.get(viewer.screen.load(Relaxed)).or(all.first()).copied() else { continue };
        if eye.as_ref().is_none_or(|eye| eye.place != place) {
            (eye, coder) = (film::Eye::new(place), None);
            viewer.fresh.store(true, Relaxed);
        }
        let seen = eye.as_mut().and_then(film::Eye::look);
        let (Some(eye), Some(new)) = (eye.as_ref(), seen) else {
            // The lock screen and Windows' own questions cannot be filmed. It goes on by itself afterwards.
            blind += 1;
            if blind == 20 {
                viewer.line.say(r#"{"blind":true}"#);
            }
            viewer.fresh.store(true, Relaxed);
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        blind = 0;
        if !new && !viewer.fresh.load(Relaxed) {
            continue;
        }
        let whole = viewer.fresh.swap(false, Relaxed);
        let send = |kind: u8, body: &[u8]| {
            let number = if kind == 0 { 0 } else { lock(&viewer.pace).sent(Instant::now()) };
            let mut frame = Vec::with_capacity(body.len() + 5);
            frame.push(kind);
            frame.extend(number.to_be_bytes());
            frame.extend(body);
            viewer.line.send(&frame);
        };
        if video {
            let wanted = viewer.bits.load(Relaxed);
            if coder.is_none() {
                bits = wanted;
                match film::Coder::new(film::fit(eye.size(), 1920), bits, 22) {
                    Ok(new) => coder = Some(new),
                    Err(trouble) => {
                        note(&format!("film: {trouble}"));
                        video = false;
                    }
                }
            }
            if let Some(coder) = &mut coder {
                if wanted != bits {
                    bits = wanted;
                    coder.tune(bits);
                }
                match coder.film(eye, whole, passed.as_nanos() as i64 / 100) {
                    Ok(pictures) => {
                        for (shape, body, key) in pictures {
                            if let Some(shape) = shape.filter(|shape| key && *shape != told) {
                                send(0, &shape);
                                told = shape;
                            }
                            send(if key { 1 } else { 2 }, &body);
                        }
                    }
                    Err(trouble) => {
                        note(&format!("film: {trouble}"));
                        video = false;
                    }
                }
            }
        }
        if !video {
            match film::still(eye, 1280) {
                Ok(picture) => send(3, &picture),
                Err(trouble) => note(&format!("still: {trouble}")),
            }
        }
    }
}
