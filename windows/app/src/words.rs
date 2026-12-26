//! Everything Kavra says, in English and Turkish.
use chrono::{DateTime, Datelike, Days, Local, TimeZone, Timelike};
use kavra_core::{limits::Left, Snapshot};
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::OnceLock;

/// 0 is the language of Windows, 1 is English and 2 is Turkish.
static APP: AtomicU8 = AtomicU8::new(0);
/// What the person chose in Telegram. It has nothing to do with the language on the screen.
static PHONE: AtomicU8 = AtomicU8::new(0);
thread_local! {
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

fn code(language: &str) -> u8 {
    match language {
        "en" => 1,
        "tr" => 2,
        _ => 0,
    }
}

pub fn choose(language: &str) {
    APP.store(code(language), Relaxed);
}

pub fn choose_phone(language: &str) {
    PHONE.store(code(language), Relaxed);
}

/// From here on, this thread writes to the phone.
pub fn to_phone() {
    WRITING.set(true);
}

/// Says something to the phone from a thread that mostly speaks to the screen.
pub fn for_phone<T>(act: impl FnOnce() -> T) -> T {
    let old = WRITING.replace(true);
    let said = act();
    WRITING.set(old);
    said
}

pub fn turkish() -> bool {
    static WINDOWS: OnceLock<bool> = OnceLock::new();
    let windows = || {
        *WINDOWS.get_or_init(|| match std::env::var("KAVRA_LANGUAGE") {
            Ok(language) => language == "tr",
            _ => unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x1f },
        })
    };
    let app = || match APP.load(Relaxed) {
        0 => windows(),
        chosen => chosen == 2,
    };
    match PHONE.load(Relaxed) {
        0 => app(),
        chosen if WRITING.get() => chosen == 2,
        _ => app(),
    }
}

pub fn l<T>(english: T, local: T) -> T {
    if turkish() { local } else { english }
}

pub fn percent(value: u8) -> String {
    l(format!("{value}%"), format!("%{value}"))
}

fn number(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    if turkish() { text.replace('.', ",") } else { text }
}

/// 1.2 M
pub fn short(tokens: u64) -> String {
    let value = tokens as f64;
    for (size, unit) in [(1e9, l("B", "Mr")), (1e6, l("M", "M")), (1e3, l("K", "B"))] {
        if value >= size * 0.9995 {
            return format!("{} {unit}", number(value / size, usize::from(value / size < 9.95)));
        }
    }
    tokens.to_string()
}

/// 1.2 million, never broken over two lines
pub fn long(tokens: u64) -> String {
    let value = tokens as f64;
    for (size, unit) in [(1e9, l("billion", "milyar")), (1e6, l("million", "milyon")), (1e3, l("thousand", "bin"))] {
        if value >= size * 0.9995 {
            let share = value / size;
            let text = number(share, usize::from(size > 1e3 && share < 99.95 || share < 9.95));
            let text = text.strip_suffix(",0").or(text.strip_suffix(".0")).unwrap_or(&text).to_string();
            return format!("{text}\u{a0}{unit}");
        }
    }
    tokens.to_string()
}

fn weekday(date: DateTime<Local>) -> usize {
    date.weekday().num_days_from_sunday() as usize
}

/// The day this many places from the start of a week that ends today.
pub fn day(at: usize) -> DateTime<Local> {
    Local::now().checked_sub_days(Days::new(6 - at as u64)).unwrap_or_else(Local::now)
}

pub fn day_name(date: DateTime<Local>) -> &'static str {
    l(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"])[weekday(date)]
}

fn month(date: DateTime<Local>, whole: bool) -> &'static str {
    let at = date.month0() as usize;
    if whole {
        l(
            ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
            ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"],
        )[at]
    } else {
        l(["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"], ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"])[at]
    }
}

pub fn clock(date: DateTime<Local>) -> String {
    if turkish() {
        return date.format("%H:%M").to_string();
    }
    let (late, hour) = date.hour12();
    format!("{hour}:{:02} {}", date.minute(), if late { "PM" } else { "AM" })
}

pub fn date(date: DateTime<Local>) -> String {
    l(format!("{}, {} {}", day_name(date), month(date, false), date.day()), format!("{} {} {}", date.day(), month(date, false), day_name(date)))
}

pub fn ago(at: i64) -> String {
    let minutes = ((Local::now().timestamp() - at).max(0) + 30) / 60;
    match minutes {
        0 => l("now", "şimdi").into(),
        1..60 => l(format!("{minutes} min ago"), format!("{minutes} dk önce")),
        60..1440 => l(format!("{} h ago", minutes / 60), format!("{} sa önce", minutes / 60)),
        1440..2880 => l("yesterday", "dün").into(),
        _ => l(format!("{} days ago", minutes / 1440), format!("{} gün önce", minutes / 1440)),
    }
}

pub fn limits(left: &Left) -> String {
    let now = Local::now();
    let part = |title: &str, window: &Option<kavra_core::limits::Window>| {
        let window = window.as_ref()?;
        let time = window.renews.filter(|at| *at > now.timestamp()).and_then(|at| Local.timestamp_opt(at, 0).earliest());
        let time = time.map(|time| {
            let day = if (time - now).num_hours() < 20 { String::new() } else { format!("{} ", date(time)) };
            l(format!(", renews {day}{}", clock(time)), format!(", yenilenme {day}{}", clock(time)))
        });
        Some(format!("{title} {}{}", percent(window.left), time.unwrap_or_default()))
    };
    [part(l("5 hours", "5 saat"), &left.five), part(l("Week", "Hafta"), &left.week)].into_iter().flatten().collect::<Vec<_>>().join("   ")
}

/// How much of Claude's five hour limit is gone. It moves soonest, so it shows that a chat was counted.
pub fn five() -> u8 {
    let left = crate::lock(&crate::KAVRA.claude).clone();
    let window = left.and_then(|left| left.five);
    window.filter(|window| window.renews.is_none_or(|time| time > Local::now().timestamp())).map_or(0, |window| 100 - window.left.min(100))
}

/// What Claude took, with the chats that leave no tokens here.
pub fn share() -> Option<String> {
    let share = crate::lock(&crate::KAVRA.share).clone();
    let (now, week) = (percent(five()), percent(share.used()?));
    Some(l(format!("Claude: 5 hour limit {now} used, weekly {week}, chats included"), format!("Claude: 5 saatlik limit {now}, haftalık {week} dolu, sohbetler dahil")))
}

pub fn title(snapshot: &Snapshot) -> String {
    let total = long(snapshot.days.iter().sum());
    l(format!("This week I used {total} tokens of AI."), format!("Bu hafta yapay zekaya {total} token harcadım."))
}

pub fn story(snapshot: &Snapshot) -> String {
    let novels = snapshot.days.iter().sum::<u64>() / 100_000;
    let most = snapshot.days.iter().max().copied().unwrap_or(0);
    let busy = snapshot.days.iter().rposition(|tokens| *tokens == most).unwrap_or(6);
    let name = l(
        ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
        ["pazardı", "pazartesiydi", "salıydı", "çarşambaydı", "perşembeydi", "cumaydı", "cumartesiydi"],
    )[weekday(day(busy))];
    let long = if novels > 1 { l(format!("About as long as {novels} novels. "), format!("Yaklaşık {novels} roman uzunluğunda. ")) } else { String::new() };
    let work = snapshot.projects;
    let work = if work > 1 { l(format!(" and I worked on {work}\u{a0}projects"), format!(", {work}\u{a0}projede çalıştım")) } else { String::new() };
    l(format!("{long}My busiest day was {name}{work}."), format!("{long}En yoğun günüm {name}{work}."))
}

pub fn span() -> String {
    let (from, to) = (day(0), day(6));
    let same = from.month() == to.month();
    if turkish() {
        let first = if same { format!("{}–", from.day()) } else { format!("{} {} – ", from.day(), month(from, true)) };
        format!("{first}{} {} {}", to.day(), month(to, true), to.year())
    } else {
        let last = if same { format!("–{}", to.day()) } else { format!(" – {} {}", month(to, true), to.day()) };
        format!("{} {}{last}, {}", month(from, true), from.day(), to.year())
    }
}
