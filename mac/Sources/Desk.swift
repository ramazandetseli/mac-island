import AppKit
import AVFoundation
import CoreImage
import Speech
import SwiftUI

enum Desk {
    static var idle: Double {
        CGEventType(rawValue: ~0).map { CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: $0) } ?? 0
    }

    static var sinceTouch: Double {
        [CGEventType.keyDown, .leftMouseDown, .rightMouseDown, .scrollWheel].map { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: $0) }.min() ?? 0
    }

    static var locked: Bool {
        (CGSessionCopyCurrentDictionary() as? [String: Any])?["CGSSessionScreenIsLocked"] as? Bool ?? false
    }

    static var power: (percent: Int, charging: Bool)? {
        run("/usr/bin/pmset", ["-g", "batt"]).flatMap(battery)
    }

    static func battery(_ text: String) -> (percent: Int, charging: Bool)? {
        guard let found = text.range(of: "\\d+%", options: .regularExpression), let percent = Int(text[found].dropLast()) else { return nil }
        return (percent, text.contains("AC Power"))
    }

    static func loudness(_ step: Int) -> Int? {
        let change = step == 0
            ? "set volume output muted (not (output muted of (get volume settings)))"
            : "set volume output volume ((output volume of (get volume settings)) + (\(step))) without output muted"
        let script = change + "\nset now to get volume settings\nif output muted of now then return 0\nreturn output volume of now"
        return run("/usr/bin/osascript", ["-e", script]).flatMap { Int($0.trimmingCharacters(in: .whitespacesAndNewlines)) }
    }

    static func plan() -> Left? {
        let folder = FileManager.default.temporaryDirectory
        let shell = ProcessInfo.processInfo.environment["SHELL"] ?? "/bin/zsh"
        let text = run(shell, ["-li", "+m", "-c", "cd '\(folder.path)' && claude -p --no-session-persistence --output-format text /usage < /dev/null"]) ?? ""
        return Left(usage: text)
    }

    static func photo() -> Data? {
        guard CGPreflightScreenCaptureAccess() else {
            DispatchQueue.main.async { CGRequestScreenCaptureAccess() }
            return nil
        }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("kavra-\(UUID().uuidString).jpg")
        defer { try? FileManager.default.removeItem(at: url) }
        _ = run("/usr/sbin/screencapture", ["-x", "-t", "jpg", url.path])
        return try? Data(contentsOf: url)
    }

    static func code(_ text: String) -> NSImage? {
        guard let filter = CIFilter(name: "CIQRCodeGenerator") else { return nil }
        filter.setValue(Data(text.utf8), forKey: "inputMessage")
        filter.setValue("M", forKey: "inputCorrectionLevel")
        guard let image = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 10, y: 10)) else { return nil }
        let piece = NSCIImageRep(ciImage: image)
        let result = NSImage(size: piece.size)
        result.addRepresentation(piece)
        return result
    }

    static func run(_ tool: String, _ words: [String]) -> String? {
        let process = Process()
        let pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = words
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return nil }
        let text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        return text
    }
}

extension Store: RemoteHost {
    var projects: [(name: String, path: String)] {
        let files = FileManager.default
        let home = files.homeDirectoryForCurrentUser
        var paths = snapshot.sessions.map(\.cwd)
        for place in ["Projects", "Developer", "Code", "dev"] {
            let found = (try? files.contentsOfDirectory(at: home.appendingPathComponent(place), includingPropertiesForKeys: [.contentModificationDateKey], options: .skipsHiddenFiles)) ?? []
            func date(_ url: URL) -> Date { (try? url.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast }
            paths += found.sorted { date($0) > date($1) }.map(\.path)
        }
        var seen: Set<String> = [home.path, "/", ""]
        return paths.compactMap { path in
            var folder: ObjCBool = false
            guard seen.insert(path).inserted, files.fileExists(atPath: path, isDirectory: &folder), folder.boolValue else { return nil }
            return ((path as NSString).lastPathComponent, path)
        }
    }

    /// What this Mac can do right now, for the list in relay/features.js. "off" is added when the phone may only look.
    var abilities: [String: String] {
        let sees = CGPreflightScreenCaptureAccess() ? "on" : "permission"
        let hands = Hands.allowed ? "on" : "permission"
        let camera = AVCaptureDevice.default(for: .video) == nil ? "hardware" : [.denied, .restricted].contains(AVCaptureDevice.authorizationStatus(for: .video)) ? "permission" : "on"
        let speech = [.denied, .restricted].contains(SFSpeechRecognizer.authorizationStatus())
        return [
            "live_screen_view": sees, "screenshot": sees, "remote_control": hands, "selfie": camera,
            "screen_jobs": hasClaude ? hands : "setup", "process_management": hasClaude ? "on" : "setup",
            "voice_message": speech ? "permission" : "on", "file_management": "on", "file_receive": "on", "clipboard": "on",
            "system_monitoring": "on", "weekly_report": "on", "music_control": "on", "lock_computer": "on",
            "lip_reading": camera != "on" ? camera : commandsOn ? "on" : "switched_off",
            "body_taps": Motion.present ? (knocksOn ? "on" : "switched_off") : "hardware",
            "own_bar": "unsupported", "own_search": "unsupported",
        ]
    }

    var shelfFiles: [URL] { shelf.filter { FileManager.default.fileExists(atPath: $0.path) } }

    func describe(_ done: @escaping (String) -> Void) {
        let front = NSWorkspace.shared.frontmostApplication?.localizedName ?? ""
        DispatchQueue.global(qos: .userInitiated).async {
            let power = Desk.power
            DispatchQueue.main.async {
                let text: String = Tongue.toPhone {
                var lines: [String] = []
                if let power { lines.append(L("Battery \(power.percent)%", "Pil %\(power.percent)") + (power.charging ? L(", plugged in", ", şarjda") : "")) }
                lines.append(Desk.locked ? L("Locked", "Kilitli") : L("Unlocked, \(front) in front", "Açık, önde \(front) var"))
                for job in self.remote.jobs where job.state == .running { lines.append(L("Working: \(job.name)", "Çalışıyor: \(job.name)") + (job.doing.isEmpty ? "" : "\n  " + Telegram.clip(job.doing, 120))) }
                if let latest = self.snapshot.latest, !self.remote.jobs.contains(where: { $0.session == latest.id && $0.state == .running }) {
                    lines.append((self.working ? L("\(latest.tool.title) is working on \(latest.project)", "\(latest.tool.title), \(latest.project) üzerinde çalışıyor") : L("Last: \(latest.project)", "Son iş: \(latest.project)")) + "\n  " + Telegram.clip(latest.prompt, 160))
                }
                for left in [Tool.claude, .codex, .antigravity].flatMap(self.lefts) { lines.append(L("Left in ", "Kalan ") + left.text(renews: true)) }
                if self.snapshot.total > 0 { lines.append(L("Tokens today: ", "Bugünkü token: ") + short(self.snapshot.total, turkish: turkish)) }
                if let text = self.spent.text { lines.append(P("Claude's limit: ", "Claude limitin: ") + text) }
                if let song = self.showsSong { lines.append((song.playing ? L("Playing: ", "Çalıyor: ") : L("Paused: ", "Duraklatıldı: ")) + song.title) }
                return lines.joined(separator: "\n")
                }
                done(text)
            }
        }
    }

    func report() -> Data? {
        let report = Report(snapshot)
        return report.total > 0 ? MainActor.assumeIsolated { ReportCard.png(report) } : nil
    }

    func shareReport() {
        guard let data = report() else { return }
        let form = DateFormatter()
        form.locale = Locale(identifier: "en_US_POSIX")
        form.dateFormat = "yyyy-MM-dd"
        let drops = folder.appendingPathComponent("drops")
        let url = drops.appendingPathComponent((turkish ? "karne-" : "my-week-") + form.string(from: Date()) + ".png")
        try? FileManager.default.createDirectory(at: drops, withIntermediateDirectories: true)
        guard (try? data.write(to: url, options: .atomic)) != nil else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setData(data, forType: .png)
        shelf = [url] + shelf.filter { $0 != url }.prefix(19)
        notice = L("Your week is on the clipboard and the shelf.", "Karnen panoda ve rafta. İstediğin yere yapıştır.")
        resize(size)
        NSWorkspace.shared.open(url)
    }

    func photograph(_ done: @escaping (Data?) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let data = Desk.photo()
            DispatchQueue.main.async { done(data) }
        }
    }

    func glimpse(_ done: @escaping (Glimpse) -> Void) {
        let idle = Desk.idle
        let phone = Date().timeIntervalSince(touch.used) < idle + 2
        let (locked, dark) = (Desk.locked, CGDisplayIsAsleep(CGMainDisplayID()) != 0)
        snap.shoot { done(Glimpse(face: $0, idle: idle, phone: phone, locked: locked, dark: dark)) }
    }

    func lock() {
        if Hands.allowed { return Hands.press((code: 12, command: true, control: true, option: false, shift: false)) }
        DispatchQueue.global().async { _ = Desk.run("/usr/bin/pmset", ["displaysleepnow"]) }
    }

    func play(_ move: Song.Move) { press(move) }

    func loudness(_ step: Int, _ done: @escaping (Int?) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let now = Desk.loudness(step)
            DispatchQueue.main.async { done(now) }
        }
    }

    func receive(_ data: Data, name: String) {
        let drops = folder.appendingPathComponent("drops")
        try? FileManager.default.createDirectory(at: drops, withIntermediateDirectories: true)
        let base = (name as NSString).deletingPathExtension
        let url = Choices.free(drops, base.isEmpty ? name : base, (name as NSString).pathExtension) { FileManager.default.fileExists(atPath: $0.path) }
        guard (try? data.write(to: url)) != nil else { return }
        // Tells macOS that it came from outside, so it asks before it runs a program.
        let mark = Data("0081;\(String(Int(Date().timeIntervalSince1970), radix: 16));Kavra;".utf8)
        _ = mark.withUnsafeBytes { setxattr(url.path, "com.apple.quarantine", $0.baseAddress, mark.count, 0, 0) }
        keep([url], image: nil)
    }

    func transcribe(_ voice: Data, done: @escaping (String?, String?) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async {
            let sound = Scribe.sound(voice)
            DispatchQueue.main.async {
                guard let sound else { return done(nil, P("I could not open this voice message.", "Bu sesli mesajı açamadım.")) }
                Tongue.toPhone { self.scribe.begin(said: { text, end in if end { done(text, nil) } }, failed: { done(nil, $0) }) }
                sound.forEach(self.scribe.feed)
                self.scribe.end(wait: 60)
            }
        }
    }

    func type(_ text: String, enter: Bool) -> Bool {
        guard Hands.allowed, !Desk.locked else { return false }
        _ = touch.perform(.type(text, enter: enter))
        return true
    }

    func operate(_ goal: String) -> String? { steer(to: goal) }

    func answerPilot(_ choice: Int?) {
        guard steered else { return }
        guard let choice else { return pilot.skip() }
        if pilot.chosen != nil { pilot.go() } else { pilot.choose(choice) }
    }

    func stopPilot() {
        if steered { closePilot() }
    }
}

struct PhoneView: View {
    @ObservedObject var store: Store

    var body: some View {
        HStack(alignment: .top, spacing: 20) {
            if let link = store.remote.link, let code = Desk.code(link) {
                Image(nsImage: code).resizable().frame(width: 168, height: 168).background(Color.light)
                    .help(link)
            }
            VStack(alignment: .leading, spacing: 10) {
                Text(title).font(.system(size: 15, weight: .medium)).foregroundStyle(Color.light)
                Text(store.phoneNote ?? steps)
                    .font(.system(size: 12))
                    .foregroundStyle(store.phoneNote == nil ? Color.dim : Color.amber)
                    .lineLimit(8)
                Spacer(minLength: 0)
                HStack(spacing: 8) { buttons }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 22)
        .padding(.top, 14)
        .padding(.bottom, 20)
    }

    private var title: String {
        if store.remote.link != nil { return L("Scan this with your phone", "Bunu telefonunla okut") }
        return store.remote.paired ? L("Your phone is connected", "Telefonun bağlı") : L("Control this Mac from your phone", "Bu Mac'i telefondan yönet")
    }

    private var steps: String {
        if store.remote.link != nil {
            return L("Point the camera at the code, open Telegram and press Start. The code works for 10 minutes.", "Kamerayı koda tut, Telegram'ı aç, Başlat'a bas. Kod 10 dakika geçerli.")
        }
        if store.remote.paired, store.remote.shared {
            let who = store.remote.saved.person ?? ""
            return (who.isEmpty ? "" : L("Person: \(who). ", "Bağlı kişi: \(who). ")) + "Bot: @\(store.remote.saved.bot)\n"
                + (store.remote.full ? L("Your phone may do everything: give jobs, see and use the screen, get files. Whoever runs the shared bot could in theory do the same.", "Telefonun her şeyi yapabilir: iş verir, ekranı görür ve kullanır, dosya alır. Ortak botu işleten kişi de teoride bunları yapabilir.")
                    : L("Your phone may look: news when a job is done, limits, your week, music. Jobs, the screen and files are closed. If you open them, whoever runs the shared bot could in theory use them too.", "Telefonun bakabilir: iş bitince haber, limitler, karne, müzik. İş vermek, ekran ve dosyalar kapalı. Açarsan, ortak botu işleten kişi de teoride bunları kullanabilir."))
        }
        if store.remote.paired {
            return L("Bot: @\(store.remote.saved.bot)\nWrite to it from Telegram. Keep the lid open, or the Mac sleeps.", "Bot: @\(store.remote.saved.bot)\nTelegram'dan ona yaz. Kapağı açık bırak, yoksa Mac uyur.")
        }
        if Relay.home != nil, !store.ownBot {
            return L("Get news when a job is done, see your limits and run this Mac from Telegram. You only reach your own Mac. One scan, no account, no key.", "İş bitince haber al, limitlerine bak, bu Mac'i Telegram'dan yönet. Sadece kendi Mac'ine ulaşırsın. Bir kod okut, yeter: hesap da anahtar da istemez.")
        }
        return L("1. Open BotFather in Telegram and send /newbot.\n2. Give it a name, then a user name that ends in bot.\n3. Press Enter the key and type or paste what it gives you.",
                 "1. Telegram'da BotFather'ı aç, /newbot yaz.\n2. Bir ad ver, sonra sonu bot ile biten bir kullanıcı adı.\n3. Anahtarı gir'e bas, verdiği anahtarı yaz ya da yapıştır.")
    }

    @ViewBuilder private var buttons: some View {
        if let link = store.remote.link {
            Button(L("Open Telegram here", "Bu Mac'te aç")) { URL(string: link).map { _ = NSWorkspace.shared.open($0) } }.buttonStyle(Pill(strong: false))
            Button(L("Close", "Kapat")) { store.closePilot() }.buttonStyle(Pill(strong: false))
        } else if store.remote.paired {
            if store.remote.shared {
                Button(store.remote.full ? L("Only look", "Sadece baksın") : L("Allow everything", "Her şeye izin ver")) { store.remote.allow(!store.remote.full) }.buttonStyle(Pill(strong: false))
            }
            Button(L("Disconnect", "Bağlantıyı kaldır")) { store.remote.forget() }.buttonStyle(Pill(strong: false))
            Button(L("Close", "Kapat")) { store.closePilot() }.buttonStyle(Pill(strong: true))
        } else if Relay.home != nil, !store.ownBot {
            Button(L("Connect", "Bağla")) { store.sharePhone() }.buttonStyle(Pill(strong: true))
            Button(L("Use my own bot", "Kendi botumu kullan")) { store.ownBot = true }.buttonStyle(Pill(strong: false))
            Button(L("Close", "Kapat")) { store.closePilot() }.buttonStyle(Pill(strong: false))
        } else {
            Button(L("Open BotFather", "BotFather'ı aç")) { URL(string: "https://t.me/BotFather").map { _ = NSWorkspace.shared.open($0) } }.buttonStyle(Pill(strong: false))
            Button(L("Enter the key", "Anahtarı gir")) { store.enterKey() }.buttonStyle(Pill(strong: true))
            Button(L("Close", "Kapat")) { store.closePilot() }.buttonStyle(Pill(strong: false))
        }
    }
}

extension Store: LiveHost {
    private var tools: URL { folder.appendingPathComponent("tools") }

    var liveTool: String? { Tunnel.find(in: tools) }

    func fetchLive(_ done: @escaping (Bool) -> Void) {
        Tunnel.download(to: tools) { good in DispatchQueue.main.async { done(good) } }
    }

    func openLive(proof: Live.Proof, chat: Int64, ready: @escaping (String) -> Void, ended: @escaping (Live.End) -> Void) -> String? {
        if Desk.locked {
            return P("The Mac is locked, so there is no screen to show. Unlock it there first. To stop it locking by itself, turn on Keep the screen on for my phone in Kavra's menu.",
                     "Mac kilitli, gösterecek ekran yok. Önce kilidi oradan aç. Kendi kendine kilitlenmesin istersen Kavra'nın menüsünden Telefon için ekran hep açık kalsın'ı seç.")
        }
        guard CGPreflightScreenCaptureAccess() else {
            CGRequestScreenCaptureAccess()
            return P("On the Mac, allow Kavra under Privacy, Screen Recording, open Kavra again, then press Live screen.", "Mac'te Gizlilik, Ekran Kaydı bölümünden Kavra'ya izin ver, Kavra'yı kapatıp aç, sonra yine Canlı ekran'a bas.")
        }
        guard let tool = liveTool else { return P("The connection tool is missing.", "Bağlantı programı bulunamadı.") }
        DispatchQueue.global().async { _ = Desk.run("/usr/bin/caffeinate", ["-u", "-t", "2"]) }
        live.open(tool: tool, proof: proof, chat: chat, ready: ready, ended: ended)
        return nil
    }

    func closeLive() { live.close() }

    func mirror(_ card: [String: Any]) { live.show(card) }

    var cards: [[String: Any]] { remote.cards }

    func write(_ text: String) { remote.write(text) }

    func tap(_ data: String, on card: Int64) { remote.tap(data, on: card) }

    func act(_ act: Act) -> (Double, Double)? { touch.perform(act) }

    func listen(said: @escaping (String, Bool) -> Void, failed: @escaping (String) -> Void) { Tongue.toPhone { scribe.begin(said: said, failed: failed) } }

    func sound(_ data: Data) { scribe.feed(data) }

    func hush(keep: Bool) { if keep { scribe.end() } else { scribe.cancel() } }

    var welcome: [String: Any] {
        ["width": CGDisplayBounds(CGMainDisplayID()).width, "natural": Touch.natural, "hands": Hands.allowed, "locked": Desk.locked]
    }
}
