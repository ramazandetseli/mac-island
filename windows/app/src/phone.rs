//! The phone: Kavra's shared Telegram bot. This computer has a secret of its own at the bot's server, so it only hears and answers its own person.
use crate::config::{folder, home, note};
use crate::words::{self, l};
use crate::{city, jobs, lock, media, shell, watch, wire, Facts, KAVRA};
use base64::{engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}, Engine};
use kavra_core::clean;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use std::thread::{park_timeout, Thread};
use std::time::Duration;
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

/// The server of the shared bot, from the relay folder.
const SHARED: &str = "https://mac-island.ndjdjdkddnndjdkd.workers.dev";

pub fn relay() -> Option<String> {
    let place = std::env::var("KAVRA_RELAY").unwrap_or(SHARED.into());
    wire::fits(&place).then(|| place.trim_end_matches('/').to_string())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub relay: String,
    pub secret: String,
    pub bot: String,
    pub chat: i64,
    pub person: String,
    /// The phone may also give jobs and see the screen, not only the numbers.
    pub full: bool,
}

static SAVED: Mutex<Option<Saved>> = Mutex::new(None);
static LISTENER: OnceLock<Thread> = OnceLock::new();

impl Saved {
    pub fn load() -> Option<Saved> {
        serde_json::from_slice::<Saved>(&std::fs::read(folder().join("phone.json")).ok()?).ok().filter(|saved| !saved.secret.is_empty() && wire::fits(&saved.relay))
    }

    fn keep(&self) {
        let _ = std::fs::create_dir_all(folder());
        let new = folder().join("phone.new");
        if std::fs::write(&new, serde_json::to_vec(self).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(new, folder().join("phone.json"));
        }
    }

    fn post(&self, path: &str, body: &Value) -> Option<Value> {
        let answer = wire::ask(&self.relay, &self.secret, "POST", path, "", body.to_string().as_bytes())?;
        let said: Value = serde_json::from_slice(&answer.body).ok()?;
        (said["ok"] == true).then(|| said["result"].clone())
    }

    pub fn write(&self, text: &str, markup: Option<Value>) {
        self.write_id(text, markup);
    }

    /// Writes and says which message it became.
    pub fn write_id(&self, text: &str, markup: Option<Value>) -> i64 {
        let mut body = json!({ "text": text.chars().take(3500).collect::<String>(), "link_preview_options": { "is_disabled": true } });
        if let Some(markup) = markup {
            body["reply_markup"] = markup;
        }
        self.post("/call/sendMessage", &body).and_then(|sent| sent["message_id"].as_i64()).unwrap_or(0)
    }

    pub fn rewrite(&self, message: i64, text: &str, markup: Option<Value>) {
        let body = json!({ "message_id": message, "text": text.chars().take(3500).collect::<String>(), "reply_markup": markup.unwrap_or(json!({ "inline_keyboard": [] })) });
        self.post("/call/editMessageText", &body);
    }

    fn send_picture(&self, name: &str, data: &[u8]) -> bool {
        let about = STANDARD.encode(json!({ "name": name }).to_string());
        wire::ask(&self.relay, &self.secret, "POST", "/photo", &format!("X-About: {about}\r\n"), data).is_some_and(|answer| answer.code == 200)
    }
}

fn desk() -> String {
    std::env::var("COMPUTERNAME").unwrap_or("Windows".into())
}

// ---- what the settings window does

/// Asks the server for a link. Whoever opens it in Telegram within 10 minutes is this computer's person.
pub fn invite() -> Option<String> {
    let mut bytes = [0u8; 32];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().ok()?;
    let mut saved = Saved { relay: relay()?, secret: URL_SAFE_NO_PAD.encode(bytes), ..Default::default() };
    let told = saved.post("/pair", &json!({ "name": desk() }))?;
    let link = told["link"].as_str().filter(|link| link.starts_with("https://t.me/"))?.to_string();
    saved.bot = told["bot"].as_str()?.into();
    saved.keep();
    Some(link)
}

pub fn allow(full: bool) {
    if let Some(mut saved) = Saved::load() {
        saved.full = full;
        saved.keep();
        saved.write(if full { l("On: from here you can now give jobs and see the screen. Start a job with /job and what you want done.", "Açıldı: artık buradan iş verebilir, ekranı görebilirsin. İş vermek için /is yazıp yanına ne istediğini ekle.") } else { l("Off: from here you can now only look.", "Kapatıldı: artık buradan sadece bakabilirsin.") }, None);
    }
}

pub fn forget() {
    if let Some(saved) = Saved::load() {
        saved.post("/forget", &json!({}));
    }
    let _ = std::fs::remove_file(folder().join("phone.json"));
}

/// The code for the phone's camera, as the path of an SVG picture and how many squares it is wide.
pub fn code(link: &str) -> Option<(String, i32)> {
    let code = qrcodegen::QrCode::encode_text(link, qrcodegen::QrCodeEcc::Medium).ok()?;
    let size = code.size();
    let path = (0..size).flat_map(|y| (0..size).map(move |x| (x, y))).filter(|(x, y)| code.get_module(*x, *y)).map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect();
    Some((path, size))
}

// ---- the line to the phone

pub fn start() {
    let _ = LISTENER.set(std::thread::spawn(listen).thread().clone());
}

/// The settings window has changed something.
pub fn reload() {
    let new = Saved::load();
    let old = std::mem::replace(&mut *lock(&SAVED), new.clone());
    if !new.as_ref().is_some_and(|new| new.full) {
        std::thread::spawn(jobs::stop_all);
    }
    if old.map(|old| old.secret) != new.map(|new| new.secret) {
        wire::cut();
    }
    if let Some(listener) = LISTENER.get() {
        listener.unpark();
    }
}

fn listen() {
    shell::com();
    let mut pause = 2;
    loop {
        let Some(saved) = Saved::load() else {
            *lock(&SAVED) = None;
            park_timeout(Duration::from_secs(86_400));
            continue;
        };
        *lock(&SAVED) = Some(saved.clone());
        if let Some(mut line) = wire::listen(&saved.relay, &saved.secret) {
            while let Some(text) = line.hear() {
                pause = 2;
                if let Ok(news) = serde_json::from_str::<Value>(&text) {
                    take(&news);
                }
            }
            if line.ended == 4001 && Saved::load().is_some_and(|now| now.secret == saved.secret) {
                // Disconnected, or nobody opened the link in time.
                let _ = std::fs::remove_file(folder().join("phone.json"));
                continue;
            }
        }
        park_timeout(Duration::from_secs(pause));
        pause = (pause * 2).min(60);
    }
}

pub fn connected() -> bool {
    paired().is_some()
}

pub fn paired() -> Option<Saved> {
    lock(&SAVED).clone().filter(|saved| saved.chat != 0)
}

fn take(news: &Value) {
    if !news["update"].is_null() {
        return update(&news["update"]);
    }
    let about = if news["paired"].is_null() { &news["hello"] } else { &news["paired"] };
    let Some(chat) = about["chat"].as_i64() else { return };
    let Some(mut saved) = lock(&SAVED).clone().filter(|saved| saved.chat == 0) else { return };
    (saved.chat, saved.person) = (chat, about["person"].as_str().unwrap_or("").into());
    saved.keep();
    *lock(&SAVED) = Some(saved.clone());
    welcome(&saved);
}

fn titles() -> [&'static str; 6] {
    [l("Jobs", "İşler"), l("Status", "Durum"), l("My week", "Karnem"), l("Photo of the screen", "Ekran fotoğrafı"), l("Music", "Müzik"), l("Lock", "Kilitle")]
}

fn welcome(saved: &Saved) {
    let keys: Vec<Vec<Value>> = titles().chunks(2).map(|row| row.iter().map(|title| json!({ "text": title })).collect()).collect();
    let name = desk();
    let text = l(
        format!("Connected to {name}. I tell you when a job is done and when a limit runs low. Use the buttons for the rest. What you write here is copied to the computer's clipboard, and a file you send goes to its Downloads."),
        format!("{name} bağlandı. İş bitince ve limit azalınca haber veririm. Gerisi için alttaki düğmeleri kullan. Buraya yazdığın bilgisayarın panosuna kopyalanır, gönderdiğin dosya İndirilenler'e gider."),
    );
    saved.write(&text, Some(json!({ "keyboard": keys, "resize_keyboard": true, "is_persistent": true })));
}

fn player() -> Value {
    let button = |title: &str, data: &str| json!({ "text": title, "callback_data": data });
    json!({ "inline_keyboard": [
        [button(l("Back", "Önceki"), "song:back"), button(l("Play or pause", "Çal, durdur"), "song:toggle"), button(l("Next", "Sıradaki"), "song:next")],
        [button(l("Quieter", "Ses kıs"), "vol:down"), button(l("Mute", "Sessiz"), "vol:mute"), button(l("Louder", "Ses aç"), "vol:up")],
    ] })
}

fn update(update: &Value) {
    let Some(saved) = paired() else { return };
    let query = &update["callback_query"];
    let message = if query.is_null() { &update["message"] } else { &query["message"] };
    if message["chat"]["id"].as_i64() != Some(saved.chat) || message["chat"]["type"] != "private" {
        return;
    }
    if !query.is_null() {
        saved.post("/call/answerCallbackQuery", &json!({ "callback_query_id": query["id"] }));
        let data = query["data"].as_str().unwrap_or("");
        if !data.starts_with("song:") && !data.starts_with("vol:") {
            if !saved.full && !data.starts_with("drop") && !data.starts_with("stop") && !data.starts_with("no:") {
                return closed(&saved);
            }
            // Some of it takes time, and the line has to go on listening.
            let (data, message) = (data.to_string(), message["message_id"].as_i64().unwrap_or(0));
            std::thread::spawn(move || jobs::press(&saved, &data, message));
            return;
        }
        match data {
            "song:back" => drop(media::play("back")),
            "song:toggle" => drop(media::play("toggle")),
            "song:next" => drop(media::play("next")),
            volume => shell::volume(volume.strip_prefix("vol:").unwrap_or("")),
        }
        return;
    }
    let document = &message["document"];
    let photo = message["photo"].as_array().and_then(|sizes| sizes.last());
    if let Some(id) = document["file_id"].as_str().or(photo.and_then(|photo| photo["file_id"].as_str())) {
        return fetch(&saved, id, document["file_name"].as_str());
    }
    let Some(text) = message["text"].as_str().map(str::trim).filter(|text| !text.is_empty()) else {
        return saved.write(l("I understand text, pictures and files here.", "Burada yazı, resim ve dosyadan anlarım."), None);
    };
    if text.starts_with("/start") {
        return welcome(&saved);
    }
    match titles().iter().position(|title| *title == text) {
        Some(0) => jobs::list(&saved),
        Some(1) => saved.write(&status(), None),
        Some(2) => {
            let (facts, marks) = (lock(&KAVRA.facts).clone(), lock(&KAVRA.marks).clone());
            if facts.snapshot.days.iter().all(|day| *day == 0) {
                return saved.write(l("No tokens in the last 7 days, so there is nothing to draw.", "Son 7 günde token yok, çizecek bir şey çıkmadı."), None);
            }
            let card = city::card(&facts, &marks).map_err(|trouble| note(&format!("card: {trouble}"))).ok().and_then(|card| shell::png(&card));
            if !card.is_some_and(|card| saved.send_picture("kavra.png", &card)) {
                saved.write(l("I could not send the picture. Try again.", "Resmi gönderemedim. Yeniden dene."), None);
            }
        }
        Some(3) if !saved.full => closed(&saved),
        Some(3) => {
            if !shell::photograph().and_then(|screen| shell::png(&screen)).is_some_and(|png| saved.send_picture("windows.png", &png)) {
                saved.write(l("I could not take the picture. The computer may be locked.", "Fotoğrafı çekemedim. Bilgisayar kilitli olabilir."), None);
            }
        }
        Some(4) => saved.write(l("Music", "Müzik"), Some(player())),
        Some(5) => {
            shell::lock_desk();
            saved.write(l("Locking the computer.", "Bilgisayarı kilitliyorum."), None);
        }
        _ if !saved.full && ["/job", "/is", "/iş"].iter().any(|word| text.starts_with(word)) => closed(&saved),
        _ if saved.full && jobs::hear(&saved, text) => {}
        _ => {
            let copied = arboard::Clipboard::new().and_then(|mut board| board.set_text(text));
            saved.write(if copied.is_ok() { l("Copied to the computer's clipboard.", "Bilgisayarın panosuna kopyaladım.") } else { l("The clipboard was busy. Send it again.", "Pano meşguldü. Yeniden gönder.") }, saved.full.then(|| jobs::offer(text)));
        }
    }
}

fn closed(saved: &Saved) {
    saved.write(
        l("Your phone may only look for now. To give jobs and see the screen, open Phone in Kavra's settings on the computer and switch it on.", "Telefonun şimdilik sadece bakabiliyor. İş vermek ve ekranı görmek için bilgisayarda Kavra'nın ayarlarından Telefon'u aç, izni ver."),
        None,
    );
}

fn status() -> String {
    watch::rouse();
    let Facts { snapshot, lefts } = lock(&KAVRA.facts).clone();
    let mut lines = vec![desk()];
    if let Some((percent, plugged)) = shell::battery() {
        let share = words::percent(percent);
        lines.push(if plugged { l(format!("Battery {share}, plugged in"), format!("Pil {share}, prizde")) } else { l(format!("Battery {share}"), format!("Pil {share}")) });
    }
    lines.push(String::new());
    for left in &lefts {
        let mut name = left.tool.clone();
        name.replace_range(..1, &name[..1].to_uppercase());
        lines.push(format!("{name}: {}", words::limits(left)));
    }
    let total = words::short(snapshot.rows.iter().map(|row| row.today.fresh()).sum());
    lines.push(l(format!("{total} tokens today"), format!("Bugün {total} token")));
    lines.push(String::new());
    lines.push(if snapshot.working { l("Working now:", "Şu an çalışıyor:") } else { l("Latest work:", "Son işler:") }.into());
    for work in snapshot.sessions.iter().take(3) {
        let prompt: String = work.prompt.lines().next().unwrap_or("").chars().take(120).collect();
        lines.push(format!("{prompt}\n  {}, {}", project(&work.cwd, work.tool.title()), words::ago(work.at)));
    }
    if snapshot.sessions.is_empty() {
        lines.push(l("Nothing yet.", "Henüz yok.").into());
    }
    lines.join("\n")
}

fn project(cwd: &str, tool: &str) -> String {
    cwd.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(tool).into()
}

fn fetch(saved: &Saved, id: &str, name: Option<&str>) {
    let id: String = id.chars().filter(|letter| letter.is_ascii_alphanumeric() || "-_".contains(*letter)).collect();
    let Some(answer) = wire::ask(&saved.relay, &saved.secret, "GET", &format!("/file/{id}"), "", &[]).filter(|answer| answer.code == 200) else {
        return saved.write(l("I could not get the file. The limit is 20 MB.", "Dosyayı alamadım. En fazla 20 MB olabilir."), None);
    };
    let place = home().join("Downloads").join("Kavra");
    let _ = std::fs::create_dir_all(&place);
    let name = clean(name.unwrap_or(&answer.name));
    let (stem, end) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(stem, end)| (stem, format!(".{end}")));
    let Some(path) = (1..1000).map(|at| place.join(if at == 1 { name.clone() } else { format!("{stem} {at}{end}") })).find(|path| !path.exists()) else { return };
    let done = std::fs::write(&path, &answer.body).is_ok();
    // Tells Windows that it came from outside, so it asks before it runs a program.
    let _ = std::fs::write(format!("{}:Zone.Identifier", path.display()), "[ZoneTransfer]\r\nZoneId=3\r\n");
    saved.write(if done { l("It is in Downloads, in the Kavra folder.", "İndirilenler'de, Kavra klasöründe.") } else { l("I could not save it. Is the disk full?", "Kaydedemedim. Disk dolu olabilir mi?") }, None);
}

/// Tells the island and the phone when a job is done, and the phone when a limit runs low.
pub fn saw(old: &Facts, new: &Facts) {
    let now = chrono::Local::now().timestamp();
    let done = new.snapshot.sessions.iter().filter(|work| work.done && now - work.at < 300);
    let done: Vec<_> = done.filter(|work| old.snapshot.sessions.iter().any(|before| before.id == work.id && before.tool == work.tool && !before.done)).collect();
    if let Some(work) = done.first().filter(|_| lock(&KAVRA.settings).done) {
        let name: String = project(&work.cwd, work.tool.title()).chars().take(24).collect();
        *lock(&KAVRA.notice) = Some(l(format!("Done: {name}"), format!("Bitti: {name}")));
        crate::news();
    }
    let Some(saved) = paired() else { return };
    let mut news = Vec::new();
    for work in done {
        let prompt: String = work.prompt.chars().take(300).collect();
        let name = project(&work.cwd, work.tool.title());
        news.push(l(format!("Done: {name}\n\n{prompt}"), format!("Bitti: {name}\n\n{prompt}")));
    }
    for left in &new.lefts {
        let before = old.lefts.iter().find(|before| before.tool == left.tool).and_then(|before| before.least(now));
        if let (Some(before), Some(least)) = (before, left.least(now)) {
            if [10u8, 25].into_iter().any(|line| least <= line && before > line) {
                let share = words::percent(least);
                news.push(l(format!("{} limit: {share} left", left.tool), format!("{} limiti azaldı, kalan: {share}", left.tool)));
            }
        }
    }
    if !news.is_empty() {
        std::thread::spawn(move || news.iter().for_each(|text| saved.write(text, None)));
    }
}
