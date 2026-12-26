//! What is on the island when it is open: the latest work, the tokens, the week and the song.
use crate::bar::{tint, title, Act, Bar, Spot, SMALL};
use crate::city::City;
use crate::paint::{font, Area, Colour, Ink, Paint, Side, Step, AMBER, DIM, EMBER, ICE, LIGHT};
use crate::phone;
use crate::files::Hole;
use kavra_core::choices::{choices, kind, Target};
use kavra_core::door::Choice;
use kavra_core::market;
use std::path::{Path, PathBuf};
use crate::update::Offer;
use crate::words::{self, l};

pub const WIDE: f32 = 610.0;
const HINT: Colour = Colour(0xb8c2d4, 1.0);

/// Small signs, drawn in a square of 24.
pub fn sign(paint: &Paint, name: &str, area: Area, colour: Colour) {
    let unit = 18.0 / 24.0;
    let (left, top) = (area.x + area.w / 2.0 - 9.0, area.y + area.h / 2.0 - 9.0);
    let at = |x: f32, y: f32| (left + x * unit, top + y * unit);
    let lines = |all: &[(f32, f32, f32, f32)]| all.iter().for_each(|(a, b, c, d)| paint.line(at(*a, *b), at(*c, *d), 1.4, colour));
    let arrow = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        let (start, one, two) = (at(a.0, a.1), at(b.0, b.1), at(c.0, c.1));
        paint.shape(start, &[Step::Line(one.0, one.1), Step::Line(two.0, two.1)], colour);
    };
    match name {
        "share" => lines(&[(12.0, 15.0, 12.0, 4.0), (8.0, 7.5, 12.0, 3.5), (12.0, 3.5, 16.0, 7.5), (8.0, 11.0, 5.0, 11.0), (5.0, 10.2, 5.0, 20.8), (5.0, 20.0, 19.0, 20.0), (19.0, 20.8, 19.0, 10.2), (19.0, 11.0, 16.0, 11.0)]),
        "gear" => lines(&[(4.0, 7.0, 13.0, 7.0), (17.0, 7.0, 20.0, 7.0), (4.0, 17.0, 7.0, 17.0), (11.0, 17.0, 20.0, 17.0), (15.0, 4.5, 15.0, 9.5), (9.0, 14.5, 9.0, 19.5)]),
        "pause" => lines(&[(8.5, 5.5, 8.5, 18.5), (15.5, 5.5, 15.5, 18.5)]),
        "find" => {
            let round: Vec<(f32, f32)> = (0..=16).map(|step| (step as f32 / 16.0 * std::f32::consts::TAU).sin_cos()).map(|(sin, cos)| (10.5 + 6.0 * cos, 10.5 + 6.0 * sin)).collect();
            round.windows(2).for_each(|two| paint.line(at(two[0].0, two[0].1), at(two[1].0, two[1].1), 1.5, colour));
            lines(&[(15.0, 15.0, 20.0, 20.0)]);
        }
        "folder" => lines(&[(4.0, 6.0, 9.5, 6.0), (9.5, 6.0, 11.5, 8.0), (11.5, 8.0, 20.0, 8.0), (20.0, 7.3, 20.0, 18.7), (20.0, 18.0, 4.0, 18.0), (4.0, 18.7, 4.0, 5.3)]),
        "play" => arrow((8.0, 5.5), (18.5, 12.0), (8.0, 18.5)),
        "next" => {
            arrow((6.0, 6.0), (14.0, 12.0), (6.0, 18.0));
            lines(&[(18.0, 6.0, 18.0, 18.0)]);
        }
        _ => {
            arrow((18.0, 6.0), (10.0, 12.0), (18.0, 18.0));
            lines(&[(6.0, 6.0, 6.0, 18.0)]);
        }
    }
}

fn folder(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("")
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Glance,
    Door,
    Menu,
    Phone,
}

/// How many lines of a command show at once.
const SEEN: usize = 12;

fn name(file: &Path) -> String {
    file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The lines of a command, broken where the box ends.
fn lines(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for line in text.replace('\t', "    ").split('\n').take(5000) {
        let letters: Vec<char> = line.chars().collect();
        if letters.is_empty() {
            all.push(String::new());
        }
        all.extend(letters.chunks(80).map(|part| part.iter().collect::<String>()));
    }
    all
}

fn row(option: &Choice) -> f32 {
    if option.about.is_empty() { 38.0 } else { 50.0 }
}

fn wish(tool: &str) -> String {
    match tool {
        "Bash" | "PowerShell" => l("Claude wants to run a command", "Claude bir komut çalıştırmak istiyor").into(),
        "Edit" | "MultiEdit" | "NotebookEdit" => l("Claude wants to change a file", "Claude bir dosyayı değiştirmek istiyor").into(),
        "Write" => l("Claude wants to write a file", "Claude bir dosya yazmak istiyor").into(),
        "Read" | "Glob" | "Grep" => l("Claude wants to read your files", "Claude dosyalarını okumak istiyor").into(),
        "WebFetch" | "WebSearch" => l("Claude wants to look on the web", "Claude internete bakmak istiyor").into(),
        _ => {
            let name = tool.strip_prefix("mcp__").unwrap_or(tool).replace("__", ", ");
            l(format!("Claude wants to use {name}"), format!("Claude {name} aracını kullanmak istiyor"))
        }
    }
}

/// How high a line at the top of the panel is.
const STRIP: f32 = 44.0;

impl Bar {
    /// What the panel says at its top: that a newer version waits, and that Claude is not connected.
    fn strips(&self) -> Vec<(&'static str, String, Vec<(&'static str, &'static str, Act)>)> {
        use std::sync::atomic::Ordering::Relaxed;
        let mut all = Vec::new();
        if let Some(release) = crate::lock(&crate::KAVRA.ready).as_ref() {
            let version = &release.version;
            all.push(("ready", l(format!("Update: Kavra {version} is here"), format!("Güncelleme var: Kavra {version}")), vec![("ready now", l("Update", "Güncelle"), Act::Ready(true))]));
        }
        let missing = crate::KAVRA.missing.load(Relaxed);
        if missing != 0 && self.settings.limits && self.settings.offer_claude {
            let text = if missing == 1 { l("To see Claude's limit, Kavra needs Claude Code", "Claude limitini görmek için Claude Code lazım") } else { l("To see Claude's limit, sign in to Claude Code", "Claude limitini görmek için Claude Code'a giriş yap") };
            let name = if missing == 1 { l("Install", "Kur") } else { l("Sign in", "Giriş yap") };
            all.push(("claude", text.to_string(), vec![("claude", name, Act::Claude), ("no claude", l("No need", "Gerek yok"), Act::NoClaude)]));
        }
        all
    }

    /// How full Claude's limits are: the name, the share that is used, and what to say about it.
    fn fills(&self) -> Vec<(&'static str, u8, String)> {
        let now = chrono::Local::now().timestamp();
        let Some(left) = self.facts.lefts.iter().find(|left| left.tool == "claude") else { return Vec::new() };
        let hint = words::limits(left);
        [(l("5 hours", "5 saat"), &left.five), (l("Week", "Hafta"), &left.week)]
            .into_iter()
            .filter_map(|(name, window)| window.as_ref().map(|window| (name, if window.renews.is_some_and(|time| time <= now) { 0 } else { 100 - window.left.min(100) }, hint.clone())))
            .collect()
    }

    pub fn panel_height(&mut self) -> f32 {
        if self.settings.welcome {
            return 262.0;
        }
        if !self.door.asks.is_empty() {
            return self.door_height();
        }
        if let Some(hole) = &self.hole {
            return if hole.made.len() + hole.files.len() > 0 { 150.0 } else { 0.0 };
        }
        if self.settings.tour > 0 {
            let (_, text) = self.tour_words();
            return 134.0 + self.paint.measure(text, font(13.0, 400).wrap(), 530.0).1;
        }
        if let Some(offer) = self.offer.clone() {
            return 132.0 + offer.release.news.iter().map(|line| self.news_height(line)).sum::<f32>();
        }
        let snapshot = &self.facts.snapshot;
        118.0 + self.strips().len() as f32 * STRIP + self.below() + (25.0 + snapshot.sessions.len() as f32 * 45.0).max(131.0 + self.fills().len() as f32 * 19.0 + if self.fills().is_empty() { 0.0 } else { 26.0 } + snapshot.rows.len() as f32 * 23.0).max(170.0)
    }

    fn hot(&mut self, name: &str, area: Area, act: Option<Act>, hint: String) -> bool {
        let on = self.pointed == Some(self.spots.len());
        self.spots.push(Spot { name: name.into(), area, act, hint });
        on
    }

    fn tool(&mut self, name: &str, right: &mut f32, y: f32, act: Option<Act>, hint: &str) {
        *right -= 30.0;
        let area = Area::new(*right, y, 30.0, 28.0);
        *right -= 6.0;
        let quiet = act.is_none();
        if self.hot(name, area, act, hint.into()) && !quiet {
            self.paint.fill(area, 8.0, Colour(0xffffff, 0.12));
        }
        sign(&self.paint, name, area, LIGHT.solid(if quiet { 0.35 } else { 1.0 }));
    }

    pub fn draw_panel(&mut self, area: Area) {
        if self.settings.welcome {
            return self.draw_welcome(area);
        }
        if !self.door.asks.is_empty() {
            return self.draw_door(area);
        }
        if let Some(hole) = self.hole.clone() {
            return self.draw_hole(area, &hole);
        }
        if self.settings.tour > 0 {
            return self.draw_tour(area);
        }
        if let Some(offer) = self.offer.clone() {
            return self.draw_offer(area, &offer);
        }
        let snapshot = self.facts.snapshot.clone();
        let (left, right, y) = (area.x + 22.0, area.x + area.w - 22.0, area.y + 18.0);

        let mut edge = right;
        self.tool("gear", &mut edge, y, Some(Act::Settings), l("Settings", "Ayarlar"));
        self.tool("share", &mut edge, y, snapshot.days.iter().any(|day| *day > 0).then_some(Act::Share), l("Make a picture of my week", "Haftamın karnesini hazırla"));
        let head = snapshot.sessions.first().map(|work| folder(&work.cwd)).filter(|name| !name.is_empty()).unwrap_or("Kavra").to_string();
        self.paint.text(&head, Area::new(left, y, edge - left, 28.0), font(13.0, 600), LIGHT);

        let mut y = y;
        for (name, text, pills) in self.strips() {
            y += STRIP;
            let place = Area::new(left - 8.0, y - 6.0, right - left + 16.0, STRIP - 8.0);
            self.paint.fill(place, 11.0, AMBER.solid(0.13));
            let news = name == "ready";
            if news && self.hot("ready", place, Some(Act::Ready(false)), l("See what is new", "Yenilikleri gör").into()) {
                self.paint.fill(place, 11.0, AMBER.solid(0.08));
            }
            self.paint.fill(Area::new(place.x + 14.0, place.y + place.h / 2.0, 0.0, 0.0).grown(3.0), 3.0, AMBER);
            let mut edge = place.x + place.w - 5.0;
            for (at, (name, text, act)) in pills.into_iter().enumerate() {
                let wide = self.paint.measure(text, font(12.0, 600), 300.0).0 + 26.0;
                let pill = Area::new(edge - wide, place.y + 4.0, wide, place.h - 8.0);
                let on = self.hot(name, pill, Some(act), String::new());
                self.paint.fill(pill, pill.h / 2.0, LIGHT.solid(if at == 0 { if on { 1.0 } else { 0.92 } } else if on { 0.2 } else { 0.12 }));
                self.paint.text(text, pill, font(12.0, 600).side(Side::Middle), if at == 0 { Colour(0x0b0d13, 1.0) } else { LIGHT });
                edge -= wide + 6.0;
            }
            self.paint.text(&text, Area::new(place.x + 27.0, place.y, edge - place.x - 32.0, place.h), font(12.5, 600), LIGHT);
        }

        let table = right - 262.0;
        let (y, wide) = (y + 40.0, table - 26.0 - left);
        self.paint.text(l("Latest work", "Son işler"), Area::new(left, y, wide, 16.0), SMALL, DIM);
        if snapshot.sessions.is_empty() {
            let text = l("Start an AI coding tool in any project. Your work shows up here.", "Bir projede yapay zeka aracı başlat. İşin burada görünür.");
            self.paint.text(text, Area::new(left, y + 25.0, wide.min(240.0), 80.0), font(13.0, 400).wrap(), DIM);
        }
        for (at, work) in snapshot.sessions.iter().enumerate() {
            let place = Area::new(left - 8.0, y + 25.0 + at as f32 * 45.0, wide + 16.0, 45.0);
            let open = !work.cwd.is_empty();
            if self.hot("work", place, open.then(|| Act::Folder(work.cwd.clone())), work.cwd.clone()) && open {
                self.paint.fill(place, 9.0, Colour(0xffffff, 0.08));
            }
            self.paint.text(work.prompt.lines().next().unwrap_or(""), Area::new(left, place.y + 4.0, wide, 20.0), font(13.0, 500), LIGHT);
            let name = title(&self.facts, &work.tool.title().to_lowercase());
            let about: Vec<String> = [name, folder(&work.cwd).into(), words::ago(work.at), work.file.clone()].into_iter().filter(|part| !part.is_empty()).collect();
            self.paint.text(&about.join(", "), Area::new(left, place.y + 23.0, wide, 17.0), font(11.0, 400), DIM);
        }

        let columns = [table + 140.0, table + 206.0, right];
        self.paint.text("Token", Area::new(table, y, 100.0, 16.0), SMALL, DIM);
        for (edge, text) in columns.iter().zip([l("Today", "Bugün"), l("7 days", "7 gün"), l("Left", "Kalan")]) {
            self.paint.text(text, Area::new(edge - 70.0, y, 70.0, 16.0), SMALL.side(Side::Right), DIM);
        }
        let now = chrono::Local::now().timestamp();
        for (at, row) in snapshot.rows.iter().enumerate() {
            let place = Area::new(table, y + 25.0 + at as f32 * 23.0, 262.0, 23.0);
            let limits = self.facts.lefts.iter().find(|left| left.tool == row.tool).cloned();
            let least = limits.as_ref().and_then(|left| left.least(now));
            if let Some(limits) = &limits {
                self.hot("row", place, None, format!("{}: {}", row.title, words::limits(limits)));
            }
            let today = row.today.fresh();
            let some = |tokens: u64| if tokens > 0 { words::short(tokens) } else { "–".into() };
            // Claude's tokens are only those of Claude Code. Its chats leave none here; the bars below show them.
            let name = if row.tool == "claude" { "Claude Code" } else { &row.title };
            self.paint.text(name, Area::new(table, place.y, 90.0, 23.0), font(13.0, 500), if row.week > 0 { LIGHT } else { DIM });
            let cells = [(some(today), if today > 0 { LIGHT } else { DIM }), (some(row.week), DIM), (least.map_or("–".into(), words::percent), least.map_or(DIM, tint))];
            for (edge, (text, colour)) in columns.iter().zip(cells) {
                self.paint.text(&text, Area::new(edge - 70.0, place.y, 70.0, 23.0), font(13.0, 500).side(Side::Right), colour);
            }
        }

        let mut top = y + 35.0 + snapshot.rows.len() as f32 * 23.0;
        let fills = self.fills();
        if !fills.is_empty() {
            self.paint.text(l("Claude's limit, chats included", "Claude limiti, sohbetler dahil"), Area::new(table, top, 262.0, 16.0), SMALL, DIM);
            for (at, (name, used, hint)) in fills.iter().enumerate() {
                let place = Area::new(table, top + 20.0 + at as f32 * 19.0, 262.0, 19.0);
                self.hot("fill", place, None, hint.clone());
                self.paint.text(name, Area::new(table, place.y, 60.0, place.h), font(12.0, 500), DIM);
                let track = Area::new(table + 58.0, place.y + 7.0, 160.0, 5.0);
                self.paint.fill(track, 2.5, LIGHT.solid(0.13));
                if *used > 0 {
                    let colour = match used { 90.. => EMBER, 75.. => AMBER, _ => ICE };
                    self.paint.fill(Area { w: (track.w * f32::from(*used) / 100.0).max(5.0), ..track }, 2.5, colour);
                }
                self.paint.text(&words::percent(*used), Area::new(right - 44.0, place.y, 44.0, place.h), font(12.0, 500).side(Side::Right), LIGHT);
            }
            top += 26.0 + fills.len() as f32 * 19.0;
        }
        let days = if snapshot.days.iter().any(|day| *day > 0) { snapshot.days } else { crate::lock(&crate::KAVRA.share).week(chrono::Local::now()).map(|day| day * 1000) };
        if days.iter().any(|day| *day > 0) {
            let city = City { left: table, ground: top + 74.0, width: 262.0, columns: 4, pane: (4.0, 4.0), gap: (3.0, 3.0), side: 3.0, most: 36, glow: false };
            let middles = city.draw(&self.paint, &days, 1.0);
            for (day, middle) in middles.into_iter().enumerate() {
                self.paint.text(words::day_name(words::day(day)), Area::new(middle - 20.0, top + 77.0, 40.0, 15.0), font(10.0, 400).side(Side::Middle), if day == 6 { LIGHT } else { DIM });
            }
        }
        let light = Ink::Blend((table, 0.0), (right, 0.0), vec![(0.0, AMBER.solid(0.5)), (0.5, LIGHT.solid(0.5)), (1.0, ICE.solid(0.5))]);
        self.paint.fill(Area::new(table, top + 74.0, 262.0, 1.0), 0.0, light);

        self.draw_below(left, area.y + area.h - 52.0 - self.below(), right - left);
        let y = area.y + area.h - 44.0;
        let mut edge = right;
        if let Some(song) = self.song.clone() {
            self.tool("next", &mut edge, y, Some(Act::Play("next")), "");
            self.tool(if song.playing { "pause" } else { "play" }, &mut edge, y, Some(Act::Play("toggle")), "");
            self.tool("back", &mut edge, y, Some(Act::Play("back")), "");
        }
        let hint = self.pointed.and_then(|at| self.spots.get(at)).map(|spot| spot.hint.clone()).filter(|hint| !hint.is_empty());
        let place = Area::new(left, y, edge - left, 28.0);
        if let Some(text) = self.said.clone().or(hint) {
            return self.paint.text(&text, place, SMALL, HINT);
        }
        if let Some(song) = &self.song {
            let wide = self.paint.measure(&song.title, font(12.0, 500), 2000.0).0.min(place.w);
            self.paint.text(&song.title, place, font(12.0, 500), LIGHT);
            return self.paint.text(&song.artist, Area::new(left + wide + 7.0, y, place.w - wide - 7.0, 28.0), SMALL, DIM);
        }
        let total = words::short(snapshot.rows.iter().map(|row| row.today.fresh()).sum());
        let text = l(format!("{total} tokens today"), format!("Bugün {total} token"));
        self.paint.text(&text, place, SMALL, DIM);
    }

    fn draw_welcome(&mut self, area: Area) {
        let left = area.x + 26.0;
        self.paint.text(l("Welcome to Kavra", "Kavra'ya hoş geldin"), Area::new(left, area.y + 22.0, 500.0, 30.0), font(21.0, 600), LIGHT);
        let texts = [
            l("Your taskbar can stay as it is. Then Kavra is this small island beside the clock.", "Windows çubuğun olduğu gibi kalabilir. O zaman Kavra, saatin yanındaki bu küçük ada olur."),
            l(
                "Or Kavra becomes your only bar, with your apps, a clock and icons that grow under the mouse. The Windows taskbar comes back when you close Kavra. To change your mind, right-click the island.",
                "Ya da tek barın Kavra olur: uygulamaların, saatin ve üstüne gelince büyüyen ikonlar. Kavra'yı kapatınca Windows çubuğu geri gelir. Fikrini değiştirirsen adaya sağ tıkla.",
            ),
        ];
        let mut y = area.y + 62.0;
        for text in texts {
            let tall = self.paint.measure(text, font(13.0, 400).wrap(), 500.0).1;
            self.paint.text(text, Area::new(left, y, 500.0, tall + 2.0), font(13.0, 400).wrap(), HINT);
            y += tall + 10.0;
        }
        let foot = area.y + area.h - 52.0;
        self.pills(left, foot, vec![("keep", l("Keep my taskbar", "Windows çubuğum kalsın"), Act::Mode(false)), ("only", l("Use the Kavra bar", "Kavra barını kullan"), Act::Mode(true))]);
    }

    /// A row of buttons. The first one is the one that most people want.
    fn pills(&mut self, left: f32, y: f32, all: Vec<(&str, &str, Act)>) {
        self.row_of_pills(left, y, all, true);
    }

    fn row_of_pills(&mut self, left: f32, y: f32, all: Vec<(&str, &str, Act)>, strong: bool) {
        let mut x = left;
        for (at, (name, text, act)) in all.into_iter().enumerate() {
            let wide = self.paint.measure(text, font(12.0, 600), 400.0).0 + 28.0;
            let place = Area::new(x, y, wide, 30.0);
            let on = self.hot(name, place, Some(act), String::new());
            let first = strong && at == 0;
            let back = match (first, on) {
                (true, true) => Colour(0xffffff, 1.0),
                (true, false) => LIGHT,
                (false, true) => LIGHT.solid(0.2),
                (false, false) => LIGHT.solid(0.13),
            };
            self.paint.fill(place, 15.0, back);
            self.paint.text(text, place, font(12.0, 600).side(Side::Middle), if !first { LIGHT } else { Colour(0x0b0d13, 1.0) });
            x += wide + 8.0;
        }
    }

    /// The height of the prices and the shelf.
    fn below(&self) -> f32 {
        let prices = if self.settings.market { self.quotes.len().max(1).div_ceil(4) as f32 * 42.0 + 8.0 } else { 0.0 };
        prices + if self.shelf.is_empty() { 0.0 } else { 74.0 }
    }

    fn draw_below(&mut self, left: f32, mut y: f32, wide: f32) {
        if self.settings.market {
            if self.quotes.is_empty() {
                self.paint.text(l("Asking for the prices…", "Fiyatlar soruluyor…"), Area::new(left, y, wide, 34.0), SMALL, DIM);
            }
            for (at, quote) in self.quotes.clone().iter().enumerate() {
                let place = Area::new(left + (at % 4) as f32 * wide / 4.0, y + (at / 4) as f32 * 42.0, wide / 4.0 - 10.0, 34.0);
                self.paint.text(&quote.name, Area { h: 15.0, ..place }, font(11.0, 400), DIM);
                let (price, line) = (market::price(quote.price, words::turkish()), Area { y: place.y + 15.0, h: 19.0, ..place });
                let taken = self.paint.measure(&price, font(13.0, 600), 200.0).0;
                self.paint.text(&price, line, font(13.0, 600), LIGHT);
                let change = market::number(quote.change.abs(), 2, words::turkish());
                let change = format!("{}{}", if quote.change > 0.004 { "+" } else if quote.change < -0.004 { "−" } else { "" }, l(format!("{change}%"), format!("%{change}")));
                self.paint.text(&change, Area { x: line.x + taken + 7.0, w: line.w - taken - 7.0, ..line }, font(11.0, 500), if quote.change < -0.004 { EMBER } else { ICE });
            }
            y += self.quotes.len().max(1).div_ceil(4) as f32 * 42.0 + 8.0;
        }
        if self.shelf.is_empty() {
            return;
        }
        let shelf = self.shelf.clone();
        let mut x = left;
        let mut tiles: Vec<(String, Vec<PathBuf>)> = shelf.iter().rev().take(if shelf.len() > 5 { 4 } else { 5 }).map(|file| (name(file), vec![file.clone()])).collect();
        if shelf.len() > 1 {
            tiles.insert(0, (l(format!("All {}", shelf.len()), format!("Hepsi, {}", shelf.len())), shelf.clone()));
        }
        for (title, files) in tiles {
            let place = Area::new(x, y, 78.0, 62.0);
            if self.hot("shelf", place, Some(Act::Shelf(files.clone())), l("Drag it where you need it", "İstediğin yere sürükle").into()) {
                self.paint.fill(place, 9.0, Colour(0xffffff, 0.1));
            }
            let end = if files.len() > 1 { files.len().to_string() } else { kind(&files[0]).to_uppercase().chars().take(4).collect() };
            let sheet = Area::new(x + 25.0, y + 6.0, 28.0, 34.0);
            self.paint.fill(sheet, 5.0, if files.len() > 1 { ICE.solid(0.3) } else { Colour(0xffffff, 0.16) });
            self.paint.text(&end, sheet, font(9.0, 700).side(Side::Middle), LIGHT);
            self.paint.text(&title, Area::new(x + 3.0, y + 43.0, 72.0, 15.0), font(10.0, 400).side(Side::Middle), DIM);
            x += 82.0;
        }
        let text = l("Clear", "Boşalt");
        let place = Area::new(left + wide - 70.0, y + 16.0, 70.0, 28.0);
        let on = self.hot("clear", place, Some(Act::Clear), l("Takes them off the shelf. The files stay where they are.", "Raftan kaldırır, dosyalar yerinde kalır.").into());
        self.paint.fill(place, 14.0, LIGHT.solid(if on { 0.2 } else { 0.13 }));
        self.paint.text(text, place, font(12.0, 600).side(Side::Middle), LIGHT);
    }

    fn draw_hole(&mut self, area: Area, hole: &Hole) {
        let (left, wide) = (area.x + 26.0, area.w - 52.0);
        let foot = area.y + area.h - 52.0;
        let names = |files: &[PathBuf]| if files.len() == 1 { name(&files[0]) } else { l(format!("{} files", files.len()), format!("{} dosya", files.len())) };
        let (title, text) = if hole.working {
            (names(&hole.files), l("Working on it…", "Üzerinde çalışıyorum…").to_string())
        } else if let Some(trouble) = &hole.trouble {
            (names(&hole.files), trouble.clone())
        } else if !hole.made.is_empty() {
            (names(&hole.made), l("Ready. It is next to the original.", "Hazır. Asıl dosyanın yanında.").to_string())
        } else {
            (names(&hole.files), l("What shall I do with it? The original always stays.", "Ne yapayım? Asıl dosya hep yerinde kalır.").to_string())
        };
        self.paint.text(&title, Area::new(left, area.y + 20.0, wide, 26.0), font(17.0, 600), LIGHT);
        self.paint.text(&text, Area::new(left, area.y + 50.0, wide, 38.0), font(13.0, 400).wrap(), if hole.trouble.is_some() { AMBER } else { HINT });
        if hole.working {
            return;
        }
        let keep = ("keep", l("Keep on the shelf", "Rafta tut"), Act::Keep);
        if let Some(first) = hole.made.first() {
            return self.pills(left, foot, vec![("open", l("Open", "Aç"), Act::Open(first.clone())), ("show", l("Show in its folder", "Klasöründe göster"), Act::Show(first.clone())), keep]);
        }
        let mut all = Vec::new();
        if hole.trouble.is_none() {
            for target in choices(&hole.files) {
                let text = match target {
                    Target::Pdf if hole.files.len() > 1 => l("One PDF with all of them", "Hepsi tek PDF'te"),
                    Target::Pdf => "PDF",
                    Target::Jpg => "JPG",
                    Target::Png => "PNG",
                    Target::Pictures => l("Pictures, one per page", "Resim, her sayfa ayrı"),
                    Target::Text => l("The text in it", "İçindeki yazı"),
                };
                all.push(("make", text, Act::Make(target)));
            }
        }
        all.push(keep);
        all.push(("later", l("Close", "Kapat"), Act::Later));
        self.quiet_pills(left, foot, all);
    }

    fn door_height(&mut self) -> f32 {
        let Some(ask) = self.door.asks.first().cloned() else { return 0.0 };
        match ask.questions.get(self.door.page) {
            Some(question) => 98.0 + self.paint.measure(&question.text, font(15.0, 600).wrap(), 560.0).1 + question.options.iter().map(row).sum::<f32>(),
            None => 132.0 + if ask.about.is_empty() { 0.0 } else { 20.0 } + lines(&ask.detail).len().min(SEEN) as f32 * 16.0,
        }
    }

    fn draw_door(&mut self, area: Area) {
        let Some(ask) = self.door.asks.first().cloned() else { return };
        let (left, wide) = (area.x + 25.0, 560.0);
        let foot = area.y + area.h - 48.0;
        let name = if ask.questions.len() > 1 { format!("{}/{}", self.door.page + 1, ask.questions.len()) } else { ask.project.clone() };
        let terminal = ("terminal", l("Answer in the terminal", "Terminalde cevapla"), Act::Terminal);
        if let Some(question) = ask.questions.get(self.door.page) {
            let tall = self.paint.measure(&question.text, font(15.0, 600).wrap(), wide).1;
            self.paint.text(&question.text, Area::new(left, area.y + 20.0, wide, tall + 2.0), font(15.0, 600).wrap(), LIGHT);
            let mut y = area.y + 30.0 + tall;
            for (at, option) in question.options.iter().enumerate() {
                let place = Area::new(left, y, wide, row(option) - 6.0);
                let (on, ticked) = (self.hot("option", place, Some(Act::Choose(at)), String::new()), self.door.ticks.contains(&at));
                self.paint.fill(place, 10.0, if ticked { ICE.solid(0.22) } else { Colour(0xffffff, if on { 0.16 } else { 0.09 }) });
                let one = Area::new(place.x + 13.0, place.y, place.w - 26.0, place.h);
                self.paint.text(&option.label, if option.about.is_empty() { one } else { Area { y: one.y + 5.0, h: 18.0, ..one } }, font(13.0, 500), if ticked { ICE } else { LIGHT });
                if !option.about.is_empty() {
                    self.paint.text(&option.about, Area { y: one.y + 23.0, h: 16.0, ..one }, font(11.0, 400), DIM);
                }
                y += row(option);
            }
            let mut all = vec![terminal];
            if question.many {
                all.insert(0, ("chosen", l("Done", "Tamam"), Act::Chosen));
                return self.pills(left, foot, all);
            }
            return self.quiet_pills(left, foot, all);
        }
        let title = if ask.deletes { l("Careful: this command can delete files", "Dikkat: bu komut dosya silebilir").to_string() } else { wish(&ask.tool) };
        self.paint.text(&title, Area::new(left, area.y + 18.0, wide - 130.0, 22.0), font(15.0, 600), if ask.deletes { EMBER } else { LIGHT });
        self.paint.text(&name, Area::new(left + wide - 130.0, area.y + 18.0, 130.0, 22.0), font(12.0, 400).side(Side::Right), DIM);
        let mut y = area.y + 44.0;
        if !ask.about.is_empty() {
            self.paint.text(&ask.about, Area::new(left, y - 2.0, wide, 18.0), font(12.0, 400), DIM);
            y += 20.0;
        }
        let all = lines(&ask.detail);
        self.door.scroll = self.door.scroll.min(all.len().saturating_sub(SEEN));
        let shown = all.len().min(SEEN);
        self.paint.fill(Area::new(left, y, wide, shown as f32 * 16.0 + 16.0), 9.0, Colour(0xffffff, 0.08));
        for (at, line) in all.iter().skip(self.door.scroll).take(SEEN).enumerate() {
            let colour = if line.starts_with('+') { ICE } else if line.starts_with('−') { AMBER } else { LIGHT };
            self.paint.text(line, Area::new(left + 11.0, y + 8.0 + at as f32 * 16.0, wide - 22.0, 16.0), font(12.0, 400).code(), colour);
        }
        let mut buttons = vec![("allow", if self.door.sure { l("Yes, it may delete", "Eminim, silebilir") } else { l("Allow", "İzin ver") }, Act::Allow), ("refuse", l("Refuse", "Reddet"), Act::Refuse), terminal];
        if ask.deletes {
            buttons.swap(0, 1);
        }
        self.pills(left, foot, buttons);
        if all.len() > SEEN {
            let place = format!("{}–{} / {}", self.door.scroll + 1, self.door.scroll + SEEN, all.len());
            self.paint.text(&l(format!("{place}, scroll for more"), format!("{place}, kaydır")), Area::new(left + wide - 190.0, foot, 190.0, 30.0), font(11.0, 400).side(Side::Right), DIM);
        }
    }

    fn quiet_pills(&mut self, left: f32, y: f32, all: Vec<(&str, &str, Act)>) {
        self.row_of_pills(left, y, all, false);
    }

    fn tour_list(&self) -> Vec<Page> {
        let mut all = vec![Page::Glance];
        if crate::door::has_claude() {
            all.push(Page::Door);
        }
        all.push(Page::Menu);
        // Without the shared bot there is nothing to say about the phone.
        if phone::relay().is_some() {
            all.push(Page::Phone);
        }
        all
    }

    pub fn tour_pages(&self) -> u32 {
        self.tour_list().len() as u32
    }

    fn tour_page(&self) -> Page {
        let all = self.tour_list();
        all[(self.settings.tour.max(1) as usize - 1).min(all.len() - 1)]
    }

    fn tour_words(&self) -> (&'static str, &'static str) {
        match self.tour_page() {
            Page::Glance => (l("What is left stands on the island", "Kalan limitin adanın üstünde"), l("The percentage is what is left of your AI limits. Click the island for your latest work, your tokens and your week. The arrow at the top makes a picture of your week to share.", "Yüzde, yapay zeka limitinden ne kaldığını gösterir. Adaya tıkla: son işlerin, token'ların ve haftan açılır. Üstteki ok, haftanı paylaşabileceğin bir resim yapar.")),
            Page::Door => (l("Answer Claude from here", "Claude'a buradan cevap ver"), l("When Claude Code asks for permission or has a question, press the answer on the island. The terminal still asks too. This adds one line to Claude Code's settings, and you can turn it off at any time.", "Claude Code izin isteyince ya da soru sorunca cevabına adadan bas. Terminal de sormaya devam eder. Bunun için Claude Code'un ayarına bir satır eklenir, istediğin zaman kapatırsın.")),
            Page::Menu => (l("Right-click to change things", "Değiştirmek için sağ tıkla"), l("A right click on the island turns features on and off, opens the settings, and changes between the Windows taskbar and the Kavra bar.", "Adaya sağ tıklayınca özellikleri açıp kapatırsın, ayarlara girersin, Windows çubuğu ile Kavra barı arasında geçersin.")),
            Page::Phone => (l("Take it with you", "Telefonundan da takip et"), l("Kavra's Telegram bot tells you when a job is done or a limit runs low, and shows your week. It answers only about your own computer. You scan one code: no account, no key.", "Kavra'nın Telegram botu iş bitince ve limit azalınca haber verir, karneni gösterir. Sana sadece kendi bilgisayarını anlatır. Bir kod okutman yeter: hesap da anahtar da istemez.")),
        }
    }

    fn draw_tour(&mut self, area: Area) {
        let left = area.x + 26.0;
        let (title, text) = self.tour_words();
        let (page, last) = (self.settings.tour, self.tour_pages());
        self.paint.text(title, Area::new(left, area.y + 22.0, 500.0, 28.0), font(19.0, 600), LIGHT);
        self.paint.text(&format!("{page}/{last}"), Area::new(area.x + area.w - 86.0, area.y + 22.0, 60.0, 28.0), font(12.0, 400).side(Side::Right), DIM);
        let tall = self.paint.measure(text, font(13.0, 400).wrap(), 530.0).1;
        self.paint.text(text, Area::new(left, area.y + 60.0, 530.0, tall + 2.0), font(13.0, 400).wrap(), HINT);
        let foot = area.y + area.h - 52.0;
        match self.tour_page() {
            Page::Door if !self.settings.door => self.pills(left, foot, vec![("connect", l("Connect Claude Code", "Claude Code'u bağla"), Act::Connect), ("next", l("Not now", "Şimdi değil"), Act::Next)]),
            Page::Phone => self.pills(left, foot, vec![("phone", l("Connect my phone", "Telefonumu bağla"), Act::Phone), ("next", l("Not now", "Şimdi değil"), Act::Next)]),
            _ if page >= last => self.pills(left, foot, vec![("next", l("Start", "Başla"), Act::Next)]),
            _ => self.pills(left, foot, vec![("next", l("Next", "Devam"), Act::Next), ("end", l("Skip", "Geç"), Act::Later)]),
        }
    }

    fn news_height(&mut self, line: &str) -> f32 {
        self.paint.measure(line, font(13.0, 400).wrap(), 530.0).1 + 7.0
    }

    fn draw_offer(&mut self, area: Area, offer: &Offer) {
        let left = area.x + 26.0;
        let version = &offer.release.version;
        self.paint.text(&l(format!("Kavra {version} is ready"), format!("Kavra {version} hazır")), Area::new(left, area.y + 22.0, 500.0, 28.0), font(19.0, 600), LIGHT);
        let mut y = area.y + 62.0;
        for line in &offer.release.news {
            let tall = self.news_height(line);
            self.paint.fill(Area::new(left, y + 6.0, 5.0, 5.0), 2.5, AMBER);
            self.paint.text(line, Area::new(left + 15.0, y, 530.0, tall), font(13.0, 400).wrap(), HINT);
            y += tall;
        }
        let foot = area.y + area.h - 52.0;
        if let Some(share) = offer.share {
            let text = if share < 1.0 { let share = words::percent((share * 100.0) as u8); l(format!("Downloading, {share}"), format!("İndiriliyor, {share}")) } else { l("Installing. Kavra opens again by itself.".into(), "Kuruluyor. Kavra kendiliğinden yeniden açılacak.".into()) };
            return self.paint.text(&text, Area::new(left, foot, 500.0, 30.0), font(13.0, 500), ICE);
        }
        let first = if offer.trouble { l("It stopped. Try again", "Yarıda kaldı. Yeniden dene") } else { l("Update", "Güncelle") };
        self.pills(left, foot, vec![("update", first, Act::Update), ("later", l("Later", "Sonra"), Act::Later), ("skip", l("Skip this version", "Bu sürümü atla"), Act::Skip)]);
    }
}
