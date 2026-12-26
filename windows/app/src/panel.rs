//! What is on the island when it is open: the latest work, the tokens, the week and the song.
use crate::bar::{tint, title, Act, Bar, Spot, SMALL};
use crate::city::City;
use crate::paint::{font, Area, Colour, Ink, Paint, Side, Step, AMBER, DIM, ICE, LIGHT};
use crate::phone;
use crate::update::Offer;
use crate::words::{self, l};

pub const WIDE: f32 = 610.0;
const HINT: Colour = Colour(0xb8c2d4, 1.0);

/// Small signs, drawn in a square of 24.
fn sign(paint: &Paint, name: &str, area: Area, colour: Colour) {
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

impl Bar {
    pub fn panel_height(&mut self) -> f32 {
        if self.settings.welcome {
            return 262.0;
        }
        if self.settings.tour > 0 {
            let (_, text) = self.tour_words();
            return 134.0 + self.paint.measure(text, font(13.0, 400).wrap(), 530.0).1;
        }
        if let Some(offer) = self.offer.clone() {
            return 132.0 + offer.release.news.iter().map(|line| self.news_height(line)).sum::<f32>();
        }
        let snapshot = &self.facts.snapshot;
        118.0 + (25.0 + snapshot.sessions.len() as f32 * 45.0).max(131.0 + snapshot.rows.len() as f32 * 23.0).max(170.0)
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
            self.paint.text(&row.title, Area::new(table, place.y, 90.0, 23.0), font(13.0, 500), if row.week > 0 { LIGHT } else { DIM });
            let cells = [(some(today), if today > 0 { LIGHT } else { DIM }), (some(row.week), DIM), (least.map_or("–".into(), words::percent), least.map_or(DIM, tint))];
            for (edge, (text, colour)) in columns.iter().zip(cells) {
                self.paint.text(&text, Area::new(edge - 70.0, place.y, 70.0, 23.0), font(13.0, 500).side(Side::Right), colour);
            }
        }

        let top = y + 35.0 + snapshot.rows.len() as f32 * 23.0;
        if snapshot.days.iter().any(|day| *day > 0) {
            let city = City { left: table, ground: top + 74.0, width: 262.0, columns: 4, pane: (4.0, 4.0), gap: (3.0, 3.0), side: 3.0, most: 36, glow: false };
            let middles = city.draw(&self.paint, &snapshot.days, 1.0);
            for (day, middle) in middles.into_iter().enumerate() {
                self.paint.text(words::day_name(words::day(day)), Area::new(middle - 20.0, top + 77.0, 40.0, 15.0), font(10.0, 400).side(Side::Middle), if day == 6 { LIGHT } else { DIM });
            }
        }
        let light = Ink::Blend((table, 0.0), (right, 0.0), vec![(0.0, AMBER.solid(0.5)), (0.5, LIGHT.solid(0.5)), (1.0, ICE.solid(0.5))]);
        self.paint.fill(Area::new(table, top + 74.0, 262.0, 1.0), 0.0, light);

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
        self.paint.text(&l(format!("{total} tokens today"), format!("Bugün {total} token")), place, SMALL, DIM);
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
        let mut x = left;
        for (at, (name, text, act)) in all.into_iter().enumerate() {
            let wide = self.paint.measure(text, font(12.0, 600), 400.0).0 + 28.0;
            let place = Area::new(x, y, wide, 30.0);
            let on = self.hot(name, place, Some(act), String::new());
            let back = match (at == 0, on) {
                (true, true) => Colour(0xffffff, 1.0),
                (true, false) => LIGHT,
                (false, true) => LIGHT.solid(0.2),
                (false, false) => LIGHT.solid(0.13),
            };
            self.paint.fill(place, 15.0, back);
            self.paint.text(text, place, font(12.0, 600).side(Side::Middle), if at > 0 { LIGHT } else { Colour(0x0b0d13, 1.0) });
            x += wide + 8.0;
        }
    }

    /// Without the shared bot there is nothing to say about the phone.
    pub fn tour_pages(&self) -> u32 {
        if phone::relay().is_some() { 3 } else { 2 }
    }

    fn tour_words(&self) -> (&'static str, &'static str) {
        match self.settings.tour {
            1 => (l("What is left stands on the island", "Kalan limitin adanın üstünde"), l("The percentage is what is left of your AI limits. Click the island for your latest work, your tokens and your week. The arrow at the top makes a picture of your week to share.", "Yüzde, yapay zeka limitinden ne kaldığını gösterir. Adaya tıkla: son işlerin, token'ların ve haftan açılır. Üstteki ok, haftanı paylaşabileceğin bir resim yapar.")),
            2 => (l("Right-click to change things", "Değiştirmek için sağ tıkla"), l("A right click on the island opens the settings and changes between the Windows taskbar and the Kavra bar. On the Kavra bar you drag icons to move them, or out of it to remove them.", "Adaya sağ tıklayınca ayarlar açılır, Windows çubuğu ile Kavra barı arasında da oradan geçersin. Kavra barında ikonları sürükleyerek yerini değiştir, dışarı çekerek çıkar.")),
            _ => (l("Take it with you", "Telefonundan da takip et"), l("Kavra's Telegram bot tells you when a job is done or a limit runs low, and shows your week. It answers only about your own computer. You scan one code: no account, no key.", "Kavra'nın Telegram botu iş bitince ve limit azalınca haber verir, karneni gösterir. Sana sadece kendi bilgisayarını anlatır. Bir kod okutman yeter: hesap da anahtar da istemez.")),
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
        match page {
            3 => self.pills(left, foot, vec![("phone", l("Connect my phone", "Telefonumu bağla"), Act::Phone), ("next", l("Not now", "Şimdi değil"), Act::Next)]),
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
