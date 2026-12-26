import Foundation

enum PilotNews {
    case step(String), ask(String), choose([String]), done(String), stuck(String)
}

struct Glimpse {
    enum Face {
        case taken(Data, people: Int, watching: Int), refused, failed
    }

    var face: Face
    var idle: Double
    var phone = false
    var locked = false
    var dark = false

    var text: String {
        var lines: [String] = []
        switch face {
        case .taken(_, let people, let watching):
            if people == 0 { lines.append(L("I see nobody in front of the Mac.", "Mac'in önünde kimseyi görmüyorum."))
            } else if watching == 0 { lines.append(L("In front of the Mac: \(people). Nobody is looking at the screen.", "Mac'in önünde \(people) kişi var, ekrana bakan yok."))
            } else { lines.append(L("In front of the Mac: \(people). Looking at the screen: \(watching).", "Mac'in önünde \(people) kişi var, ekrana bakan: \(watching).")) }
        case .refused: lines.append(L("No selfie: on the Mac, allow Kavra under Privacy, Camera.", "Selfie çekemedim: Mac'te Gizlilik, Kamera bölümünden Kavra'ya izin ver."))
        case .failed: lines.append(L("No selfie: the camera did not answer. Another app may be using it.", "Selfie çekemedim: kamera cevap vermedi. Başka bir uygulama kullanıyor olabilir."))
        }
        let past = idle < 60 ? L("\(Int(idle)) seconds ago", "\(Int(idle)) saniye önce") : idle < 3600 ? L("\(Int(idle / 60)) minutes ago", "\(Int(idle / 60)) dakika önce") : L("more than \(Int(idle / 3600)) hours ago", "\(Int(idle / 3600)) saatten uzun süre önce")
        if phone { lines.append(L("The last touch was yours, from the phone.", "Son dokunuş senindi, telefondan."))
        } else if idle < 20 { lines.append(L("Someone is using it now: last touch \(past).", "Şu an biri kullanıyor: son dokunuş \(past)."))
        } else { lines.append(L("Last touch of the keyboard or trackpad: \(past).", "Klavyeye ya da trackpad'e son dokunuş \(past).")) }
        if locked { lines.append(L("The Mac is locked.", "Mac kilitli.")) }
        if dark { lines.append(L("Its screen is off.", "Ekranı kapalı.")) }
        return lines.joined(separator: "\n")
    }
}

protocol RemoteHost: AnyObject {
    var projects: [(name: String, path: String)] { get }
    var shelfFiles: [URL] { get }
    func describe(_ done: @escaping (String) -> Void)
    func report() -> Data?
    func photograph(_ done: @escaping (Data?) -> Void)
    func glimpse(_ done: @escaping (Glimpse) -> Void)
    func lock()
    func play(_ move: Song.Move)
    func loudness(_ step: Int, _ done: @escaping (Int?) -> Void)
    func receive(_ data: Data, name: String)
    func copy(_ text: String)
    func transcribe(_ voice: Data, done: @escaping (String?, String?) -> Void)
    func type(_ text: String, enter: Bool) -> Bool
    func operate(_ goal: String) -> String?
    func answerPilot(_ choice: Int?)
    func stopPilot()
    var liveTool: String? { get }
    func fetchLive(_ done: @escaping (Bool) -> Void)
    func openLive(proof: Live.Proof, chat: Int64, ready: @escaping (String) -> Void, ended: @escaping (Live.End) -> Void) -> String?
    func closeLive()
    func mirror(_ card: [String: Any])
}

final class Remote {
    struct Saved: Codable, Equatable {
        var token = ""
        var bot = ""
        var chat: Int64?
        var on = false
        var menu: Int?
        /// The server of the shared bot. Without it, the bot is the person's own.
        var relay: String?
        var botID: Int64?
        var person: String?
        /// Whether the phone may do things on this Mac, or only look. An own bot may do everything.
        var full: Bool?
    }

    enum Menu: CaseIterable {
        case live, selfie, screen, status, jobs, report, shelf, music, lock

        static let version = 7

        var title: String {
            switch self {
            case .live: return L("Live screen", "Canlı ekran")
            case .selfie: return "Selfie"
            case .status: return L("Status", "Durum")
            case .jobs: return L("Jobs", "İşler")
            case .report: return L("My week", "Karnem")
            case .screen: return L("Photo of the screen", "Ekran fotoğrafı")
            case .shelf: return L("Shelf", "Raf")
            case .music: return L("Music", "Müzik")
            case .lock: return L("Lock", "Kilitle")
            }
        }
    }

    weak var host: RemoteHost?
    var changed: () -> Void = {}
    private(set) var saved = Saved()
    private(set) var link: String?
    private(set) var problem: String?
    private(set) var jobs: [Job] = []

    var base = "https://api.telegram.org"
    var sandbox = true
    private var vault: Vault { Vault(folder: folder.appendingPathComponent("backups")) }
    private let folder: URL
    private let binary: String
    private let sender = DispatchQueue(label: "kavra.remote", qos: .userInitiated)
    private var code = ""
    private var codeEnds = Date.distantPast
    private var round = 0
    private var next = 1
    private var drafts: [Int: (text: String, places: [(name: String, path: String)])] = [:]
    private var follow: Job?
    private(set) var queue = Queue()
    private var beating = false
    private var asked: [String: Int64] = [:]
    private var watching = false
    private var edited: [Int: Date] = [:]
    private var pilotCard = false
    private var liveCard: Int64?
    private var fetching = false
    private(set) var cards: [[String: Any]] = []

    private var file: URL { folder.appendingPathComponent("remote.json") }
    private var queueFile: URL { folder.appendingPathComponent("queue.json") }
    private var asks: URL { folder.appendingPathComponent("asks") }
    private var telegram: Telegram { Telegram(token: saved.token, base: saved.relay ?? base, shared: saved.relay != nil) }
    private var relay: Relay?
    var shared: Bool { saved.relay != nil }
    var full: Bool { !shared || saved.full == true }
    var paired: Bool { saved.chat != nil && !saved.token.isEmpty }
    var active: Bool { saved.on && paired }
    var busy: Bool { jobs.contains { $0.state == .running } }

    init(folder: URL, binary: String) {
        self.folder = folder
        self.binary = binary
        if let data = try? Data(contentsOf: file), let old = try? JSONDecoder().decode(Saved.self, from: data) { saved = old }
        if let data = try? Data(contentsOf: queueFile), let old = try? JSONDecoder().decode(Queue.self, from: data) {
            queue = old
            queue.wake()
            next = max(next, (queue.wishes.map(\.id).max() ?? 0) + 1)
        }
    }

    func start() {
        guard active else { return }
        listen()
        askQueue()
        if saved.menu != Menu.version { greet(L("New: press My week and I send you a picture of your week with AI, ready to share. It has only numbers, no project names.", "Yenilik: Karnem'e bas, yapay zekayla geçen haftanı resim olarak yollayayım. Paylaşabilirsin, içinde proje adı yok, sadece sayılar var.")) }
    }

    func toggle() {
        saved.on.toggle()
        save()
        if saved.on {
            listen()
            askQueue()
        } else { halt() }
        changed()
    }

    enum Try {
        case connected, unreadable, refused, offline
    }

    func connect(_ text: String, done: @escaping (Try) -> Void) {
        guard let token = Telegram.token(in: text) else { return done(.unreadable) }
        let probe = Telegram(token: token, base: base)
        sender.async {
            let (result, code) = probe.call("getMe")
            DispatchQueue.main.async {
                guard let bot = (result as? Telegram.JSON)?["username"] as? String else { return done(code == 401 || code == 404 ? .refused : .offline) }
                self.saved = Saved(token: token, bot: bot, chat: nil, on: true)
                self.save()
                self.invite()
                done(.connected)
            }
        }
    }

    /// Asks the server of the shared bot for a link. Whoever opens it in Telegram within 10 minutes is this Mac's person.
    func share(done: @escaping (Bool) -> Void) {
        guard let home = Relay.home else { return done(false) }
        let secret = shared && saved.relay == home && !saved.token.isEmpty ? saved.token : Relay.secret()
        let ask = Telegram(token: secret, base: home, shared: true)
        let name = Host.current().localizedName ?? "Mac"
        sender.async {
            let result = ask.call("pair", ["name": name]).result as? Telegram.JSON
            DispatchQueue.main.async {
                guard let link = result?["link"] as? String, link.hasPrefix("https://t.me/"), let bot = result?["bot"] as? String else { return done(false) }
                self.halt()
                self.saved = Saved(token: secret, bot: bot, chat: nil, on: true, relay: home, botID: Telegram.number(result?["id"]))
                self.save()
                self.link = link
                self.listen()
                self.changed()
                done(true)
            }
        }
    }

    func allow(_ full: Bool) {
        saved.full = full
        save()
        if full { greet(L("On: from here you can now give jobs, see the screen and get files.", "Açıldı: artık buradan iş verebilir, ekranı görebilir, dosya alabilirsin.")) } else {
            halt()
            listen()
            tell(L("Off: from here you can now only look.", "Kapatıldı: artık buradan sadece bakabilirsin."))
        }
        changed()
    }

    private func closed() {
        tell(L("Your phone may only look for now. To give jobs, see the screen or get files, open Phone connection in Kavra's menu on the Mac and press Allow everything.",
               "Telefonun şimdilik sadece bakabiliyor. İş vermek, ekranı görmek ya da dosya almak için Mac'te Kavra'nın menüsünden Telefon bağlantısı'nı aç, Her şeye izin ver'e bas."))
    }

    func invite() {
        let letters = Array("abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789")
        code = String((0..<20).map { _ in letters.randomElement()! })
        codeEnds = Date().addingTimeInterval(600)
        link = "https://t.me/\(saved.bot)?start=\(code)"
        listen()
        changed()
    }

    func forget() {
        if shared {
            let telegram = telegram
            sender.async { _ = telegram.call("forget") }
        }
        halt()
        saved = Saved()
        link = nil
        try? FileManager.default.removeItem(at: file)
        queue = Queue()
        keepQueue()
        changed()
    }

    func tell(_ text: String, _ buttons: [[Telegram.Button]] = [], menu: Bool = false, done: @escaping (Int64) -> Void = { _ in }) {
        guard let chat = saved.chat, saved.on else { return }
        var body: Telegram.JSON = ["chat_id": chat, "text": Telegram.clip(text), "link_preview_options": ["is_disabled": true]]
        if !buttons.isEmpty { body["reply_markup"] = Self.markup(buttons) }
        if menu {
            let rows = stride(from: 0, to: Menu.allCases.count, by: 2).map { at in Menu.allCases[at..<min(at + 2, Menu.allCases.count)].map { ["text": $0.title] } }
            body["reply_markup"] = ["keyboard": rows, "resize_keyboard": true, "is_persistent": true] as [String: Any]
        }
        let telegram = telegram
        sender.async {
            guard let sent = telegram.call("sendMessage", body).result as? Telegram.JSON, let id = Telegram.number(sent["message_id"]) else { return }
            DispatchQueue.main.async {
                done(id)
                self.keep(id, text, buttons)
            }
        }
    }

    private func keep(_ id: Int64, _ text: String, _ buttons: [[Telegram.Button]]) {
        guard !buttons.contains(where: { $0.contains { $0.app != nil } }), id != liveCard else { return }
        let card: [String: Any] = ["id": id, "text": text, "buttons": buttons.flatMap { $0.map { [$0.title, $0.data] } }]
        host?.mirror(card)
        var old = card
        old["old"] = true
        if let index = cards.firstIndex(where: { $0["id"] as? Int64 == id }) { cards[index] = old } else { cards = (cards + [old]).suffix(12) }
    }

    private func rewrite(_ message: Int64, _ text: String, _ buttons: [[Telegram.Button]] = []) {
        guard let chat = saved.chat else { return }
        keep(message, text, buttons)
        let body: Telegram.JSON = ["chat_id": chat, "message_id": message, "text": Telegram.clip(text), "reply_markup": Self.markup(buttons)]
        let telegram = telegram
        sender.async { _ = telegram.call("editMessageText", body) }
    }

    private static var player: [[Telegram.Button]] {
        [[.init(title: L("Back", "Önceki"), data: "song:back"), .init(title: L("Play or pause", "Çal, durdur"), data: "song:pause"), .init(title: L("Next", "Sıradaki"), data: "song:next")],
         [.init(title: L("Quieter", "Ses kıs"), data: "vol:-10"), .init(title: L("Mute", "Sessiz"), data: "vol:0"), .init(title: L("Louder", "Ses aç"), data: "vol:10")]]
    }

    private static func markup(_ rows: [[Telegram.Button]]) -> [String: Any] {
        ["inline_keyboard": rows.map { $0.map { button -> [String: Any] in button.app.map { ["text": button.title, "web_app": ["url": $0]] } ?? ["text": button.title, "callback_data": button.data] } }]
    }

    private func save() {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        guard let data = try? JSONEncoder().encode(saved) else { return }
        try? data.write(to: file, options: .atomic)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }

    private func halt() {
        round += 1
        relay?.stop()
        relay = nil
        host?.closeLive()
        cards = []
        if !queue.wishes.isEmpty { queue.paused = true }
        jobs.forEach { $0.stop() }
        drafts = [:]
        follow = nil
        refuseAll()
    }

    private func listen() {
        round += 1
        let current = round
        let telegram = telegram
        problem = nil
        relay?.stop()
        relay = nil
        if shared {
            relay = Relay(telegram) { [weak self] news in
                guard let self, self.round == current else { return }
                self.take(news, current)
            }
            return
        }
        DispatchQueue.global(qos: .utility).async {
            var offset: Int64 = 0
            var pause = 2.0
            while DispatchQueue.main.sync(execute: { self.round == current }) {
                let (result, code) = telegram.call("getUpdates", ["offset": offset, "timeout": 50, "allowed_updates": ["message", "callback_query"]], wait: 65)
                guard let raw = result as? [Telegram.JSON] else {
                    if code == 401 || code == 404 {
                        return DispatchQueue.main.async { self.lose(current) }
                    }
                    Thread.sleep(forTimeInterval: pause)
                    pause = min(60, pause * 2)
                    continue
                }
                pause = 2
                offset = max(offset, (raw.compactMap { Telegram.number($0["update_id"]) }.max() ?? -1) + 1)
                let news = raw.compactMap(Telegram.Incoming.init)
                if !news.isEmpty { DispatchQueue.main.sync { if self.round == current { news.forEach(self.take) } } }
            }
        }
    }

    private func lose(_ current: Int) {
        guard round == current else { return }
        halt()
        saved.on = false
        if shared { saved = Saved() }
        save()
        problem = L("Telegram no longer accepts the key. Connect your phone again.", "Telegram anahtarı artık kabul etmiyor. Telefonu yeniden bağla.")
        changed()
    }

    private func take(_ news: Relay.News, _ current: Int) {
        switch news {
        case .update(let raw): Telegram.Incoming(raw).map(take)
        case .paired(let chat, let person), .hello(let chat?, let person):
            guard saved.chat == nil else { return }
            link = nil
            saved.chat = chat
            saved.person = person
            save()
            welcome()
            changed()
        case .hello(nil, _) where saved.chat != nil: lose(current)
        case .hello: break
        case .forgotten:
            guard saved.chat == nil else { return lose(current) }
            // Nobody opened the link in time.
            forget()
        }
    }

    private func take(_ news: Telegram.Incoming) {
        guard news.alone, news.chat == news.sender else { return }
        guard let chat = saved.chat else { return pair(news) }
        guard news.chat == chat else { return }
        if let press = news.press {
            let telegram = telegram
            sender.async { _ = telegram.call("answerCallbackQuery", ["callback_query_id": press]) }
            return pressed(news.pressed ?? "", on: news.message ?? 0)
        }
        if let date = news.date, Date().timeIntervalSince(date) > 600 {
            return tell(L("This came while the Mac was off, so I did not do it: \(Telegram.clip(news.text ?? "", 200))\nSend it again if you still want it.",
                          "Bu mesaj Mac kapalıyken gelmiş, yapmadım: \(Telegram.clip(news.text ?? "", 200))\nHâlâ istiyorsan yeniden gönder."))
        }
        if let voice = news.voice { return listen(voice, answers: news.answers) }
        if let file = news.file { return fetch(file, name: news.name) }
        guard let text = news.text?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty else { return }
        if text.hasPrefix("/start") { return welcome() }
        if let menu = Menu.allCases.first(where: { $0.title == text }) {
            follow = nil
            return choose(menu)
        }
        if !full, text.hasPrefix("/is") || text.hasPrefix("/iş") || text.hasPrefix("/job") { return closed() }
        if let job = jobs.first(where: { $0.card != nil && $0.card == news.answers }), job.state != .running {
            follow = nil
            return full ? launch(job, text) : closed()
        }
        if follow != nil { return write(text) }
        if let word = text.split(maxSplits: 1, whereSeparator: \.isWhitespace).first, ["/is", "/iş", "/job"].contains(word.lowercased()) {
            let goal = text.dropFirst(word.count).trimmingCharacters(in: .whitespacesAndNewlines)
            return goal.isEmpty ? tell(L("Write the job after it: /job run the tests", "İşi yanına yaz: /is testleri çalıştır")) : draft(goal)
        }
        host?.copy(news.text ?? text)
        let id = next
        next += 1
        note(id, text, [])
        tell(L("Copied to the Mac's clipboard.", "Mac'in panosuna kopyaladım."), !full ? [] : [[.init(title: L("Give it to Claude as a job", "Claude'a iş olarak ver"), data: "task:\(id)")]])
    }

    private func listen(_ voice: String, answers: Int64?) {
        tell(L("Listening…", "Dinliyorum…")) { message in
            let telegram = self.telegram
            self.sender.async {
                let found = telegram.download(voice)
                DispatchQueue.main.async {
                    guard let found, let host = self.host else { return self.rewrite(message, L("I could not get the voice message. Send it again.", "Sesli mesajı alamadım. Yeniden gönder.")) }
                    host.transcribe(found.data) { text, trouble in self.understand(text ?? "", trouble, message, answers) }
                }
            }
        }
    }

    private func understand(_ text: String, _ trouble: String?, _ message: Int64, _ answers: Int64?) {
        if let trouble { return rewrite(message, trouble) }
        guard !text.isEmpty else { return rewrite(message, L("I heard no words. Try again a little closer.", "Bir söz duyamadım. Biraz yakından yeniden dene.")) }
        let heard = L("I heard:", "Şunu duydum:") + "\n\n" + Telegram.clip(text)
        if let job = jobs.first(where: { $0.card != nil && $0.card == answers }) ?? follow, job.state != .running {
            follow = nil
            rewrite(message, heard)
            return full ? launch(job, text) : closed()
        }
        host?.copy(text)
        let id = next
        next += 1
        note(id, text, [])
        rewrite(message, heard + "\n\n" + L("It is on the Mac's clipboard too.", "Mac'in panosuna da kopyaladım."), !full ? [] : [
            [.init(title: L("Give it to Claude as a job", "Claude'a iş olarak ver"), data: "task:\(id)")],
            [.init(title: L("Type it on the Mac", "Mac'e yaz"), data: "type:\(id)"), .init(title: L("Type and send", "Yaz ve gönder"), data: "send:\(id)")],
        ])
    }

    private func note(_ id: Int, _ text: String, _ places: [(name: String, path: String)]) {
        drafts[id] = (text, places)
        if drafts.count > 20, let old = drafts.keys.min() { drafts[old] = nil }
    }

    func write(_ text: String) {
        guard active else { return }
        if let job = follow, job.state != .running {
            follow = nil
            return launch(job, text)
        }
        draft(text)
    }

    func tap(_ data: String, on card: Int64) {
        guard active, cards.contains(where: { $0["id"] as? Int64 == card && ($0["buttons"] as? [[String]])?.contains { $0.last == data } == true }) else { return }
        pressed(data, on: card)
    }

    private func pair(_ news: Telegram.Incoming) {
        guard !code.isEmpty, Date() < codeEnds, news.text == "/start " + code else { return }
        code = ""
        link = nil
        saved.chat = news.chat
        saved.on = true
        save()
        welcome()
        changed()
    }

    private func greet(_ text: String) {
        saved.menu = Menu.version
        save()
        tell(text, menu: true)
    }

    private func welcome() {
        if !full {
            return greet(L("Connected to \(Host.current().localizedName ?? "your Mac"). I tell you when a job is done and when a limit runs low. Use the buttons for the rest. What you write here is copied to the Mac's clipboard.\n\nTo give jobs, see the screen or get files too, press Allow everything in Kavra on the Mac.",
                           "\(Host.current().localizedName ?? "Mac'in") bağlandı. İş bitince ve limit azalınca haber veririm. Gerisi için alttaki düğmeleri kullan. Buraya yazdığın Mac'in panosuna kopyalanır.\n\nİş vermek, ekranı görmek ve dosya almak da istersen Mac'te Kavra'dan Her şeye izin ver'e bas."))
        }
        greet(L("Connected to your Mac. What you write here is copied to the Mac's clipboard. To give Claude a job, start with /job. Use the buttons for the rest.",
               "Mac'ine bağlandın. Buraya yazdığın her şey Mac'in panosuna kopyalanır. Claude'a iş vermek için başına /is yaz. Gerisi için alttaki düğmeleri kullan."))
    }

    private func choose(_ menu: Menu) {
        if !full, [.live, .selfie, .screen, .shelf].contains(menu) { return closed() }
        switch menu {
        case .live: showLive()
        case .status:
            host?.describe { text in self.tell(text) }
        case .jobs:
            guard !jobs.isEmpty || !queue.wishes.isEmpty else { return tell(L("No jobs yet. Start one with /job and what you want done.", "Henüz iş yok. Başlatmak için /is yazıp yanına ne istediğini ekle.")) }
            for job in jobs.suffix(5) where job.state != .waiting { report(job) }
            if !queue.wishes.isEmpty { showQueue() }
        case .report:
            guard let data = host?.report(), let chat = saved.chat else { return tell(L("No tokens in the last 7 days, so there is nothing to draw.", "Son 7 günde token yok, çizecek bir şey çıkmadı.")) }
            let telegram = telegram
            sender.async {
                if !telegram.upload("sendPhoto", field: "photo", chat: chat, data: data, name: "kavra.png") { DispatchQueue.main.async { self.tell(L("I could not send the picture. Try again.", "Resmi gönderemedim. Yeniden dene.")) } }
            }
        case .selfie: glimpse()
        case .screen:
            glimpse { seen in
                guard !seen.dark else { return }
                self.photograph()
            }
        case .shelf:
            let files = host?.shelfFiles.prefix(8) ?? []
            guard !files.isEmpty else { return tell(L("The shelf is empty. Send me a file or photo and I put it there.", "Raf boş. Bana dosya ya da fotoğraf gönderirsen rafa koyarım.")) }
            tell(L("Which one should I send you?", "Hangisini göndereyim?"), files.enumerated().map { [Telegram.Button(title: Telegram.clip($1.lastPathComponent, 40), data: "file:\($0)")] })
        case .music:
            tell(L("Music", "Müzik"), Self.player)
        case .lock:
            host?.lock()
            tell(L("Locking the Mac. Coding jobs go on; I cannot use the screen until you unlock it.", "Mac'i kilitliyorum. Kod işleri devam eder, ekranı ise sen açana kadar kullanamam."))
        }
    }

    private func pressed(_ data: String, on message: Int64) {
        let parts = data.split(separator: ":").map(String.init)
        let first = parts.dropFirst().first ?? ""
        if !full, !["song", "vol", "drop", "stop", "no", "dark", "halt"].contains(parts.first ?? "") { return closed() }
        switch parts.first {
        case "go", "now", "line":
            guard let id = Int(first), let draft = drafts.removeValue(forKey: id), let index = parts.last.flatMap(Int.init) else { return }
            guard draft.places.indices.contains(index) else {
                rewrite(message, L("On the Mac's screen: ", "Mac'in ekranında: ") + draft.text)
                if let refusal = host?.operate(draft.text) { tell(refusal) } else { pilotCard = true }
                return
            }
            let place = draft.places[index]
            let texts = Wish.split(draft.text)
            let running = jobs.filter { $0.state == .running }
            if texts.count > 1 || parts[0] == "line" || queue.holding() || running.contains(where: { $0.path == place.path }) {
                return enqueue(texts, place, message)
            }
            if !running.isEmpty, parts[0] == "go" {
                drafts[id] = draft
                var row = [Telegram.Button(title: L("Put it in line", "Sıraya koy"), data: "line:\(id):\(index)")]
                if running.count < 3 { row.append(.init(title: L("Start now", "Şimdi başlat"), data: "now:\(id):\(index)")) }
                return rewrite(message, place.name + ": " + draft.text + "\n\n" + L("Another job is running.", "Şu an başka bir iş çalışıyor."), [row, [.init(title: L("Cancel", "Vazgeç"), data: "drop:\(id)")]])
            }
            guard running.count < 3 else { return tell(L("Three jobs are already running. Stop one first.", "Zaten üç iş çalışıyor. Önce birini durdur.")) }
            rewrite(message, place.name + ": " + draft.text)
            launch(add(Job(id: next, name: place.name, path: place.path)), draft.text)
        case "qgo":
            queue.paused = false
            for index in queue.wishes.indices { queue.wishes[index].tries = min(queue.wishes[index].tries, 1) }
            keepQueue()
            pump()
            showQueue(on: message)
        case "qwait":
            queue.paused = true
            keepQueue()
            showQueue(on: message)
        case "qdel":
            queue.wishes.removeAll { "\($0.id)" == first }
            keepQueue()
            showQueue(on: message)
        case "qnone":
            let old = queue.wishes
            queue.wishes = []
            queue.hold = nil
            queue.paused = false
            keepQueue()
            rewrite(message, old.isEmpty ? L("Nothing is waiting.", "Sırada iş yok.") : L("I emptied the line. These will not run:", "Sırayı boşalttım. Bunlar yapılmayacak:") + "\n\n" + list(old))
        case "task":
            guard let id = Int(first), let old = drafts.removeValue(forKey: id) else { return rewrite(message, L("This is too old. Send the text again.", "Bu eskimiş. Metni yeniden gönder.")) }
            draft(old.text, on: message)
        case "type", "send":
            guard let id = Int(first), let old = drafts[id] else { return rewrite(message, L("This is too old. Send it again.", "Bu eskimiş. Yeniden gönder.")) }
            let done = host?.type(old.text, enter: parts[0] == "send") == true
            if done { drafts[id] = nil }
            tell(done ? L("Typed where the cursor is on the Mac.", "Mac'te imlecin olduğu yere yazdım.") : L("I could not type. The Mac is locked, or Kavra is not allowed under Privacy, Accessibility.", "Yazamadım. Mac kilitli ya da Gizlilik, Erişilebilirlik izni kapalı."))
        case "drop":
            if let id = Int(first) { drafts[id] = nil }
            rewrite(message, L("Cancelled.", "Vazgeçildi."))
        case "stop": job(first)?.stop()
        case "more":
            guard let job = job(first), job.state != .running else { return }
            follow = job
            tell(L("Write what comes next in \(job.name).", "\(job.name) için sıradaki isteğini yaz."))
        case "diff": if let job = job(first) { changes(job) }
        case "yes", "no": decide(first, parts.first == "yes", message)
        case "file":
            guard let files = host?.shelfFiles, let index = Int(first), files.indices.contains(index), let chat = saved.chat else { return }
            let telegram = telegram
            sender.async {
                let size = (try? FileManager.default.attributesOfItem(atPath: files[index].path)[.size] as? NSNumber)??.intValue ?? 0
                let sent = size > 0 && size < 49_000_000 && (try? Data(contentsOf: files[index])).map { telegram.upload("sendDocument", field: "document", chat: chat, data: $0, name: files[index].lastPathComponent) } == true
                if !sent { DispatchQueue.main.async { self.tell(L("I could not send it. The limit is 50 MB.", "Gönderemedim. En fazla 50 MB olabilir.")) } }
            }
        case "song": if let move = Song.Move(rawValue: "music " + first) { host?.play(move) }
        case "vol":
            guard let step = Int(first), abs(step) <= 10 else { return }
            host?.loudness(step) { now in
                self.rewrite(message, now.map { L("Volume \($0)%", "Ses %\($0)") } ?? L("This speaker's volume cannot be changed from here.", "Bu hoparlörün sesi buradan ayarlanamıyor."), Self.player)
            }
        case "tool":
            guard !fetching else { return }
            fetching = true
            rewrite(message, L("Downloading…", "İndiriyorum…"))
            host?.fetchLive { good in
                self.fetching = false
                self.rewrite(message, good ? L("Ready.", "Hazır.") : L("I could not download it. Check the Mac's internet and try again.", "İndiremedim. Mac'in internetine bakıp yeniden dene."))
                if good { self.showLive() }
            }
        case "dark": host?.closeLive()
        case "undo":
            guard let job = job(first), job.state != .running, job.backup != nil else { return }
            tell(L("Put \(job.name) back to how it was before this job? Your own changes since then go too, but I keep a copy of today's state.",
                   "\(job.name) bu işten önceki haline dönsün mü? O zamandan beri senin yaptıkların da geri alınır, ama şimdiki halini saklarım."),
                 [[.init(title: L("Yes, undo", "Evet, geri al"), data: "back:\(job.id)"), .init(title: L("No", "Hayır"), data: "drop:0")]])
        case "back":
            guard let job = job(first), job.state != .running, let copy = job.backup else { return }
            rewrite(message, L("Undoing…", "Geri alıyorum…"))
            let vault = vault
            DispatchQueue.global(qos: .userInitiated).async {
                let now = vault.restore(copy, to: job.path)
                DispatchQueue.main.async {
                    guard let now else { return self.rewrite(message, L("I could not undo it. Nothing was lost: the copy is in \(copy.path)", "Geri alamadım. Bir şey kaybolmadı, yedek burada: \(copy.path)")) }
                    job.backup = now
                    self.rewrite(message, L("\(job.name) is back to how it was before the job.", "\(job.name) işten önceki haline döndü."), [[.init(title: L("Redo", "Geri almaktan vazgeç"), data: "undo:\(job.id)")]])
                }
            }
        case "pilot":
            guard pilotCard else { return }
            rewrite(message, first == "x" ? L("Skipped.", "Atlandı.") : L("Going on.", "Devam ediyorum."))
            host?.answerPilot(Int(first))
        case "halt":
            pilotCard = false
            host?.stopPilot()
            rewrite(message, L("Stopped.", "Durduruldu."))
        default: break
        }
    }

    private func glimpse(_ then: @escaping (Glimpse) -> Void = { _ in }) {
        host?.glimpse { seen in
            if case .taken(let data, _, _) = seen.face, let chat = self.saved.chat {
                let telegram = self.telegram
                self.sender.async { if !telegram.upload("sendPhoto", field: "photo", chat: chat, data: data, name: "selfie.jpg", caption: seen.text) { DispatchQueue.main.async { self.tell(seen.text) } } }
            } else {
                self.tell(seen.text)
            }
            then(seen)
        }
    }

    private func photograph() {
        host?.photograph { data in
            guard let data, let chat = self.saved.chat else {
                return self.tell(L("I could not take a picture of the screen. Allow Kavra under Privacy, Screen Recording on the Mac.",
                                   "Ekranın fotoğrafını çekemedim. Mac'te Gizlilik, Ekran Kaydı bölümünden Kavra'ya izin ver."))
            }
            let telegram = self.telegram
            self.sender.async { _ = telegram.upload("sendPhoto", field: "photo", chat: chat, data: data, name: "mac.jpg") }
        }
    }

    private func showLive() {
        guard let chat = saved.chat, let host else { return }
        guard host.liveTool != nil else {
            return tell(L("The live screen needs cloudflared, Cloudflare's free connection tool. It carries the picture from the Mac to your phone and needs no account. Shall I download it to the Mac? About 20 MB.",
                          "Canlı ekran için cloudflared lazım: Cloudflare'ın ücretsiz bağlantı programı. Görüntüyü Mac'ten telefona o taşıyor, hesap istemiyor. Mac'e indireyim mi? Yaklaşık 20 MB."),
                        [[.init(title: L("Download", "İndir"), data: "tool"), .init(title: L("No", "Hayır"), data: "drop:0")]])
        }
        host.closeLive()
        let refusal = host.openLive(proof: saved.relay == nil ? .key(saved.token) : .bot(saved.botID ?? 0), chat: chat, ready: { link in
            self.tell(L("The live screen is ready. If the page does not load, wait a minute and press Reload.", "Canlı ekran hazır. Sayfa açılmazsa bir dakika bekleyip Yeniden Yükle'ye bas."), [[.init(title: L("Open the screen", "Ekranı aç"), app: link)], [.init(title: L("Close it", "Kapat"), data: "dark")]]) { self.liveCard = $0 }
        }, ended: { end in
            let text: String
            switch end {
            case .closed: text = L("The live screen is closed.", "Canlı ekran kapandı.")
            case .quiet: text = L("Nobody was watching for 3 minutes, so I closed the live screen.", "3 dakika kimse izlemedi, canlı ekranı kapattım.")
            case .blocked(let trouble):
                text = L("I could not open the connection. Try again; if it fails once more, connect the Mac to your phone's hotspot.", "Bağlantıyı açamadım. Bir daha dene; yine olmazsa Mac'i telefonunun internetine bağla.") + (trouble.isEmpty ? "" : "\n\n" + trouble)
            }
            if let card = self.liveCard { self.rewrite(card, text) } else if case .blocked = end { self.tell(text) }
            self.liveCard = nil
        })
        tell(refusal ?? L("Opening the live screen. This can take up to a minute.", "Canlı ekranı açıyorum, bir dakikayı bulabilir."))
    }

    private func job(_ id: String) -> Job? { jobs.first { "\($0.id)" == id } }

    private func draft(_ text: String, on message: Int64? = nil) {
        let id = next
        next += 1
        let places = Array((host?.projects ?? []).prefix(8))
        note(id, text, places)
        var rows = places.enumerated().map { [Telegram.Button(title: Telegram.clip($1.name, 40), data: "go:\(id):\($0)")] }
        rows.append([.init(title: L("On the Mac's screen", "Mac'in ekranında"), data: "go:\(id):99"), .init(title: L("Cancel", "Vazgeç"), data: "drop:\(id)")])
        let count = Wish.split(text).count
        let question = count > 1 ? L("\(count) jobs, one after another. Where?", "\(count) iş, sırayla yapacağım. Nerede yapayım?") : L("Where should I do it?", "Nerede yapayım?")
        if count > 1 { rows[rows.count - 1].removeFirst() }
        if let message { rewrite(message, question + "\n\n" + Telegram.clip(text, 300), rows) } else { tell(question, rows) }
    }

    @discardableResult private func add(_ job: Job) -> Job {
        next = max(next, job.id) + 1
        jobs.append(job)
        if jobs.count > 20, let old = jobs.firstIndex(where: { $0.state != .running }) { jobs.remove(at: old) }
        return job
    }

    private func keepQueue() {
        if queue.wishes.isEmpty, queue.now == nil {
            queue = Queue()
            try? FileManager.default.removeItem(at: queueFile)
        } else if let data = try? JSONEncoder().encode(queue) {
            try? data.write(to: queueFile, options: .atomic)
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: queueFile.path)
        }
        beat()
        changed()
    }

    private func beat() {
        guard !beating, active, !queue.wishes.isEmpty else { return }
        beating = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 15) {
            self.beating = false
            self.pump()
            self.beat()
        }
    }

    private func pump() {
        guard active, !busy, queue.ready() else { return }
        let wish = queue.wishes.removeFirst()
        guard FileManager.default.fileExists(atPath: wish.path) else {
            keepQueue()
            tell(L("I skipped a job because its folder is gone: ", "Klasörü bulunamadığı için bir işi atladım: ") + wish.name)
            return pump()
        }
        queue.hold = nil
        queue.now = wish
        let job = jobs.first { $0.id == wish.id && $0.state != .running } ?? add(Job(id: wish.id, name: wish.name, path: wish.path, session: wish.session))
        job.wish = wish
        keepQueue()
        launch(job, wish.prompt)
    }

    private func enqueue(_ texts: [String], _ place: (name: String, path: String), _ message: Int64) {
        let room = Queue.most - queue.wishes.count
        for text in texts.prefix(room) {
            queue.wishes.append(Wish(id: next, name: place.name, path: place.path, prompt: text))
            next += 1
        }
        keepQueue()
        if texts.count > room { tell(L("The line holds \(Queue.most) jobs. I left out the last \(texts.count - room).", "Sıraya en fazla \(Queue.most) iş sığıyor. Son \(texts.count - room) işi almadım.")) }
        showQueue(on: message)
        pump()
    }

    private func list(_ wishes: [Wish]) -> String {
        wishes.enumerated().map { "\($0 + 1). \($1.name): " + Telegram.clip(($1.tries > 0 ? $1.prompt.components(separatedBy: "\n\n").dropFirst().joined(separator: " ") : $1.prompt).replacingOccurrences(of: "\n", with: " "), 110) }.joined(separator: "\n")
    }

    private func showQueue(on message: Int64? = nil, _ title: String? = nil) {
        guard !queue.wishes.isEmpty else {
            if let message { rewrite(message, L("Nothing is waiting.", "Sırada iş yok.")) }
            return
        }
        let count = queue.wishes.count
        var text = title ?? L("Waiting in line: \(count)", "Sırada \(count) iş var")
        if title == nil {
            if queue.paused { text += "\n" + L("The line is stopped.", "Sıra durduruldu.")
            } else if queue.holding(), let hold = queue.hold { text += "\n" + L("Your Claude limit is used up. I go on at \(clock(hold)).", "Claude limitin dolu. Devam edeceğim saat: \(clock(hold))")
            } else { text += "\n" + L("I do them one after another.", "Birbiri ardına yapıyorum.") }
        }
        text += "\n\n" + list(queue.wishes)
        let marks = queue.wishes.prefix(8).enumerated().map { Telegram.Button(title: L("Remove \($0 + 1)", "Çıkar: \($0 + 1)"), data: "qdel:\($1.id)") }
        var rows = stride(from: 0, to: marks.count, by: 4).map { Array(marks[$0..<min($0 + 4, marks.count)]) }
        rows.append([queue.paused ? .init(title: L("Go on", "Devam et"), data: "qgo") : .init(title: L("Stop the line", "Sırayı durdur"), data: "qwait"),
                     .init(title: L("Remove all", "Hepsini çıkar"), data: "qnone")])
        if let message { rewrite(message, text, rows) } else { tell(text, rows) }
    }

    private func askQueue() {
        guard !queue.wishes.isEmpty else { return }
        queue.paused = true
        keepQueue()
        showQueue(L("Kavra was closed while jobs were waiting. Shall I go on?", "Sırada iş varken Kavra kapanmıştı. Devam edeyim mi?"))
    }

    private func settle(_ job: Job) {
        let queued = job.wish != nil
        if queued { queue.now = nil }
        defer { job.wish = nil }
        switch job.state {
        case .waiting:
            var wish = job.wish ?? Wish(id: job.id, name: job.name, path: job.path, prompt: job.prompt)
            wish.session = job.session
            wish.backup = job.backup
            queue.wait(wish, until: job.renews)
            keepQueue()
            let time = clock(queue.hold ?? Date())
            tell(queue.paused
                ? L("The Claude limit keeps stopping \(job.name). Press Go on under Jobs when you want me to try again.", "\(job.name) sürekli limite takılıyor. Yeniden denememi istersen İşler'den Devam et'e bas.")
                : L("Your Claude limit is used up. I go on with \(job.name) at \(time), from where it stopped.", "Claude limitin doldu. \(job.name) işine kaldığım yerden devam edeceğim, saat: \(time)"),
                 [[.init(title: L("Do not go on", "Devam etme"), data: "qdel:\(wish.id)")]])
        case .failed where queued && !queue.wishes.isEmpty, .stopped where queued && !queue.wishes.isEmpty:
            queue.paused = true
            keepQueue()
            if active { showQueue(L("That job did not finish, so I stopped the line. Shall I go on with the rest?", "Bu iş bitmediği için sırayı durdurdum. Kalanlarla devam edeyim mi?")) }
        default:
            keepQueue()
            DispatchQueue.main.async { self.pump() }
        }
    }

    private func clock(_ date: Date) -> String { Left.clock(date) }

    private func launch(_ job: Job, _ prompt: String) {
        job.prompt = prompt
        try? FileManager.default.createDirectory(at: asks, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let settings = folder.appendingPathComponent("remote-settings.json")
        try? Job.settings(binary: binary, asks: asks.path, sandbox: sandbox).write(to: settings, options: .atomic)
        job.changed = { [weak self] job in self?.progress(job) }
        job.ended = { [weak self] job in
            self?.edited[job.id] = nil
            if let card = job.card { self?.rewrite(card, self?.line(job) ?? "") }
            if job.state != .waiting { self?.report(job) }
            self?.settle(job)
            self?.changed()
        }
        job.card = nil
        let ticket = job.prepare()
        report(job)
        let vault = vault
        let kept = job.wish?.backup
        DispatchQueue.global(qos: .userInitiated).async {
            let copy = kept.flatMap { FileManager.default.fileExists(atPath: $0.path) ? $0 : nil } ?? vault.save(job.path)
            DispatchQueue.main.async {
                guard let copy else {
                    if job.state == .running { job.stop() }
                    return self.tell(L("I could not back up \(job.name), so I did not start.", "\(job.name) yedeklenemedi, bu yüzden başlamadım."))
                }
                job.backup = copy
                job.run(prompt, folder: self.folder, settings: settings, ticket: ticket)
                if job.state == .running { self.watch() }
                self.changed()
            }
        }
    }

    private func line(_ job: Job) -> String {
        switch job.state {
        case .running: return L("Working on \(job.name)", "\(job.name) üzerinde çalışıyor") + (job.doing.isEmpty ? "" : "\n\n" + job.doing)
        case .finished: return L("Done: \(job.name)", "Bitti: \(job.name)")
        case .failed: return L("Did not finish: \(job.name)", "Tamamlanamadı: \(job.name)")
        case .stopped: return L("Stopped: \(job.name)", "Durduruldu: \(job.name)")
        case .waiting: return L("Waiting for the limit: \(job.name)", "Limit bekliyor: \(job.name)")
        }
    }

    private func report(_ job: Job) {
        guard job.state != .running else {
            return tell(line(job), [[.init(title: L("Stop", "Durdur"), data: "stop:\(job.id)")]]) { job.card = $0; if job.state != .running { self.rewrite($0, self.line(job)) } }
        }
        var text = line(job)
        if !job.answer.isEmpty { text += "\n\n" + job.answer }
        if job.state == .failed, job.answer.isEmpty { text += "\n\n" + L("Is Claude Code installed and signed in on the Mac?", "Mac'te Claude Code kurulu ve oturumu açık mı?") }
        if !job.files.isEmpty { text += "\n\n" + L("\(job.files.count) files changed", "\(job.files.count) dosya değişti") }
        var row = [Telegram.Button(title: L("Go on", "Devam et"), data: "more:\(job.id)")]
        if !job.files.isEmpty { row.append(.init(title: L("Changes", "Değişiklikler"), data: "diff:\(job.id)")) }
        let undo = job.backup == nil ? [] : [[Telegram.Button(title: L("Undo", "Geri al"), data: "undo:\(job.id)")]]
        tell(text, [row] + undo) { job.card = $0 }
    }

    private func progress(_ job: Job) {
        if queue.now?.id == job.id, queue.now?.session != job.session {
            queue.now?.session = job.session
            keepQueue()
        }
        guard let card = job.card, Date().timeIntervalSince(edited[job.id] ?? .distantPast) > 4 else { return }
        edited[job.id] = Date()
        rewrite(card, line(job), [[.init(title: L("Stop", "Durdur"), data: "stop:\(job.id)")]])
    }

    private func changes(_ job: Job) {
        DispatchQueue.global(qos: .userInitiated).async {
            let process = Process()
            let pipe = Pipe()
            process.executableURL = URL(fileURLWithPath: "/usr/bin/git")
            process.arguments = ["-C", job.path, "diff", "--no-ext-diff", "--no-color", "--stat", "-p"]
            process.standardOutput = pipe
            process.standardError = FileHandle.nullDevice
            var text = ""
            if (try? process.run()) != nil {
                text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
                process.waitUntilExit()
            }
            DispatchQueue.main.async {
                let names = job.files.map { ($0 as NSString).lastPathComponent }.sorted().joined(separator: "\n")
                self.tell(text.isEmpty ? L("Files changed:\n", "Değişen dosyalar:\n") + names : text)
            }
        }
    }

    private func watch() {
        guard !watching else { return }
        watching = true
        for old in (try? FileManager.default.contentsOfDirectory(at: asks, includingPropertiesForKeys: nil)) ?? [] { try? FileManager.default.removeItem(at: old) }
        look()
    }

    private func look() {
        let waiting = (try? FileManager.default.contentsOfDirectory(at: asks, includingPropertiesForKeys: nil)) ?? []
        for file in waiting where file.pathExtension == "json" {
            let id = file.deletingPathExtension().lastPathComponent
            guard asked[id] == nil, UUID(uuidString: id) != nil, let data = try? Data(contentsOf: file), let ask = try? JSONDecoder().decode(Gate.Ask.self, from: data) else { continue }
            asked[id] = 0
            let name = jobs.first { $0.session == ask.session }?.name ?? (ask.cwd as NSString).lastPathComponent
            let whole = ask.detail.count < 3000
            let refuse = Telegram.Button(title: L("Refuse", "Reddet"), data: "no:\(id)")
            tell(L("\(name) asks for permission", "\(name) izin istiyor") + "\n\n\(ask.tool)\n"
                    + (whole ? ask.detail : Telegram.clip(ask.detail, 2800) + "\n\n" + L("Too long to show in full, so it cannot be allowed from the phone.", "Tamamı buraya sığmıyor, bu yüzden telefondan izin verilemez.")),
                 [whole ? [.init(title: L("Allow", "İzin ver"), data: "yes:\(id)"), refuse] : [refuse]]) { self.asked[id] = $0 }
        }
        guard busy else {
            watching = false
            asked = [:]
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.7) { self.look() }
    }

    private func decide(_ id: String, _ yes: Bool, _ message: Int64) {
        let ask = asks.appendingPathComponent(id + ".json")
        guard UUID(uuidString: id) != nil, let data = try? Data(contentsOf: ask), let request = try? JSONDecoder().decode(Gate.Ask.self, from: data) else {
            return rewrite(message, L("This request is over.", "Bu isteğin süresi geçmiş."))
        }
        let yes = yes && request.detail.count < 3000
        try? (yes ? "yes" : "no").write(to: asks.appendingPathComponent(id + ".answer"), atomically: true, encoding: .utf8)
        rewrite(message, (yes ? L("Allowed", "İzin verdin") : L("Refused", "Reddettin")) + "\n\n\(request.tool)\n\(request.detail)")
    }

    private func refuseAll() {
        let waiting = (try? FileManager.default.contentsOfDirectory(at: asks, includingPropertiesForKeys: nil)) ?? []
        for file in waiting where file.pathExtension == "json" {
            try? "no".write(to: file.deletingPathExtension().appendingPathExtension("answer"), atomically: true, encoding: .utf8)
        }
    }

    private func fetch(_ file: String, name: String?) {
        let telegram = telegram
        sender.async {
            let found = telegram.download(file)
            DispatchQueue.main.async {
                guard let found else { return self.tell(L("I could not get the file. The limit is 20 MB.", "Dosyayı alamadım. En fazla 20 MB olabilir.")) }
                let clean = ((name ?? found.name) as NSString).lastPathComponent.trimmingCharacters(in: CharacterSet(charactersIn: ". ").union(.controlCharacters))
                self.host?.receive(found.data, name: clean.isEmpty ? "dosya" : String(clean.suffix(120)))
                self.tell(L("On the Mac's shelf.", "Mac'in rafında."))
            }
        }
    }

    func hear(_ news: PilotNews) {
        guard pilotCard else { return }
        let stop = Telegram.Button(title: L("Stop", "Durdur"), data: "halt")
        switch news {
        case .step(let text): tell(text, [[stop]])
        case .ask(let text):
            tell(L("Shall I do this?", "Bunu yapayım mı?") + "\n\n" + text, [[.init(title: L("Do it", "Yap"), data: "pilot:0"), .init(title: L("Skip", "Atla"), data: "pilot:x"), stop]])
        case .choose(let options):
            tell(L("Which one?", "Hangisi?"), options.enumerated().map { [.init(title: Telegram.clip($1, 60), data: "pilot:\($0)")] } + [[stop]])
        case .done(let text), .stuck(let text):
            pilotCard = false
            tell(text)
        }
    }

    func finished(_ session: Session) {
        guard active, !owns(session.id) else { return }
        jobs.removeAll { $0.session == session.id }
        let text = L("Done: \(session.project)", "Bitti: \(session.project)") + "\n\n" + Telegram.clip(session.prompt, 300)
            + (session.files.isEmpty ? "" : "\n\n" + L("\(session.files.count) files changed", "\(session.files.count) dosya değişti"))
        guard session.tool == .claude, FileManager.default.fileExists(atPath: session.cwd) else { return tell(text) }
        let job = Job(id: next, name: session.project, path: session.cwd, session: session.id, closed: true)
        next += 1
        jobs.append(job)
        if jobs.count > 20, let old = jobs.firstIndex(where: { $0.state != .running }) { jobs.remove(at: old) }
        tell(text, full ? [[.init(title: L("Go on", "Devam et"), data: "more:\(job.id)")]] : []) { job.card = $0 }
    }

    func owns(_ session: String) -> Bool {
        jobs.contains { $0.session == session && ($0.state == .running || Date().timeIntervalSince($0.over) < 90) }
    }
}
