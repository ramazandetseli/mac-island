import AppKit
import Speech
import SwiftUI

@MainActor enum Check {
    static let flag = "--check"
    static let live = "--live"
    static let demo = "--demo"
    private static var last = ""

    static func folder(after flag: String) -> URL? {
        guard let index = CommandLine.arguments.firstIndex(of: flag), CommandLine.arguments.count > index + 1 else { return nil }
        return URL(fileURLWithPath: CommandLine.arguments[index + 1])
    }

    static func follow(_ store: Store, panel: NSPanel, to folder: URL) {
        let state = "mode \(store.mode), size \(store.size), panel \(panel.frame), visible \(panel.isVisible), lively \(store.lively), song \(store.song.map { "\($0.title) / \($0.app) / \($0.playing)" } ?? "-"), prices \(store.quotes.count) \(store.quoteFailed ? "failed" : "ok"), typing allowed \(Hands.allowed), sensor \(store.motion.works), knock \(store.lastKnock?.id ?? "-")"
        if state != last {
            last = state
            let time = Int(Date().timeIntervalSince1970)
            photograph(store, to: folder.appendingPathComponent("live-\(time).png"))
            let file = folder.appendingPathComponent("live.txt")
            let old = (try? String(contentsOf: file, encoding: .utf8)) ?? ""
            try? (old + "\(time) \(state)\n").write(to: file, atomically: true, encoding: .utf8)
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { follow(store, panel: panel, to: folder) }
    }

    static func hear(_ store: Store, in folder: URL) {
        guard let voice = try? Data(contentsOf: folder.appendingPathComponent("voice.ogg")) else { return }
        let recognizer = SFSpeechRecognizer(locale: Locale(identifier: turkish ? "tr-TR" : "en-US"))
        var lines = ["turkish \(turkish), allowed \(SFSpeechRecognizer.authorizationStatus() == .authorized), ready \(recognizer?.isAvailable ?? false), on this Mac \(recognizer?.supportsOnDeviceRecognition ?? false)"]
        let spoken = folder.appendingPathComponent("say.wav")
        let script = "say -v '?' | grep tr_TR; say -v Yelda -o '\(spoken.path)' --data-format=LEI16@16000 'Testleri çalıştır ve hataları düzelt'"
        lines.append(Desk.run("/bin/zsh", ["-c", script]) ?? "no say")
        var samples: [Float] = []
        for buffer in Scribe.sound(voice) ?? [] { samples += Array(UnsafeBufferPointer(start: buffer.floatChannelData![0], count: Int(buffer.frameLength))) }
        lines.append("opus gave \(samples.count) samples")
        try? samples.withUnsafeBytes { Data($0) }.write(to: folder.appendingPathComponent("opus.f32"))
        var tests: [(String, Bool, () -> Void)] = []
        for near in [true, false] {
            tests.append(("say", near, { if let data = try? Data(contentsOf: spoken) { store.scribe.feed(data.dropFirst(44)) } }))
            tests.append(("ogg", near, { (Scribe.sound(voice) ?? []).forEach(store.scribe.feed) }))
        }
        func next() {
            try? lines.joined(separator: "\n").write(to: folder.appendingPathComponent("voice.txt"), atomically: true, encoding: .utf8)
            guard !tests.isEmpty else { return store.scribe.near = true }
            let (name, near, feed) = tests.removeFirst()
            store.scribe.near = near
            let start = Date()
            store.scribe.begin(said: { text, end in
                lines.append("\(name) near \(near) \(String(format: "%.1f", Date().timeIntervalSince(start))) \(end ? "END" : "...") \(text)")
                if end { next() }
            }, failed: { lines.append("\(name) near \(near) failed \($0)"); next() })
            feed()
            store.scribe.end(wait: 20)
        }
        next()
    }

    static func shoot(to folder: URL) {
        let film = Film()
        let start = Date()
        var lines = ["screen allowed \(CGPreflightScreenCaptureAccess())"]
        var pictures = 0
        func note(_ text: String) { DispatchQueue.main.async { lines.append(String(format: "%.2f ", Date().timeIntervalSince(start)) + text) } }
        film.start(video: true, free: { true }, took: { kind, data in note("kind \(kind), \(data.count) bytes" + (kind == 0 ? ", " + data.prefix(4).map { String(format: "%02x", $0) }.joined() : "")) }, failed: { note("failed") })
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
            film.start(video: false, free: { true }, took: { _, data in
                pictures += 1
                note("photo, \(data.count) bytes")
                if pictures == 1 { try? data.write(to: folder.appendingPathComponent("film.jpg")) }
            }, failed: { note("failed") })
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 7) {
            film.stop()
            try? lines.joined(separator: "\n").write(to: folder.appendingPathComponent("film.txt"), atomically: true, encoding: .utf8)
        }
    }

    static func taps(in text: String) -> [String] {
        var knocker = Knocker(), rhythm = Rhythm(), found: [String: String] = [:], order: [String] = []
        for line in text.split(separator: "\n") {
            let parts = line.split(separator: ",")
            guard parts.count == 6, parts[1] == "9", let time = Double(parts[2]), let x = Double(parts[3]), let y = Double(parts[4]), let z = Double(parts[5]) else { continue }
            let phase = String(parts[0])
            if found[phase] == nil {
                found[phase] = ""
                order.append(phase)
            }
            switch knocker.feel(x, y, z, at: time) {
            case .knock(let side)?: rhythm.add(side, at: time)
            case .other?: rhythm.clear()
            default: break
            }
            if let knock = rhythm.finish(at: time, longest: { _ in 3 }), knocker.steady { found[phase, default: ""] += " \(knock.side == .left ? "L" : "R")\(knock.count)" }
        }
        return order.map { "\($0):\(found[$0] ?? "")" }
    }

    static func run(_ store: Store, screen: NSScreen?, to folder: URL) {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var lines = [
            "macOS \(ProcessInfo.processInfo.operatingSystemVersionString)",
            "screen \(screen?.frame.size ?? .zero), safe area \(screen?.safeAreaInsets.top ?? 0), visible \(screen?.visibleFrame ?? .zero)",
            "notch \(store.notch), screen sides \(screen?.auxiliaryTopLeftArea ?? .zero) \(screen?.auxiliaryTopRightArea ?? .zero)",
        ]
        lines.append("menus \(Crowd.menus().map { "\(Int($0.minX))-\(Int($0.maxX))" }), icons \(Crowd.icons().map { "\(Int($0.minX))-\(Int($0.maxX))" })")
        for place in ["stand", "probe"] {
            // Recordings of the motion sensor, if there are any: how many taps does the real code find in them?
            let file = folder.deletingLastPathComponent().appendingPathComponent("old/\(place)/motion.csv")
            if let text = try? String(contentsOf: file, encoding: .utf8) { lines += taps(in: text).map { "taps, \(place): " + $0 } }
        }
        let poses: [(String, () -> Void)] = [
            ("1-idle", { store.plan = nil }),
            ("1b-idle-left", {
                store.plan = Left(name: "Claude", five: Left.Window(left: 92), week: Left.Window(left: 90))
                store.quotas = [Left(name: "Gemini", five: Left.Window(left: 100), week: Left.Window(left: 100)), Left(name: "Claude, GPT", five: Left.Window(left: 100))]
            }),
            ("1c-idle-one", {
                store.quotas = []
                store.snapshot = sample
            }),
            ("2-working", {
                store.quotas = [Left(name: "Gemini", five: Left.Window(left: 100), week: Left.Window(left: 100))]
                store.snapshot = sample
                store.working = true
            }),
            ("3-music", {
                store.working = false
                store.song = Song(Feed.Line(title: "Bir şarkı adı", artist: "Sanatçı", app: "Google Chrome", playing: true, missing: nil))
            }),
            ("5-home", {
                store.mode = .home
            }),
            ("6-home-plain", {
                store.song = nil
            }),
            ("7-peek", {
                store.peek = .note("Rafta: ders-notu.pdf")
                store.mode = .peek
            }),
            ("7b-news", {
                store.release = Release(news)
                store.mode = .news
            }),
            ("9-phone", { store.mode = .phone }),
            ("10-knock", {
                store.steady = true
                store.lastKnock = Knock(side: .right, count: 2)
                store.mode = .knock
            }),
            ("8-drop", {
                store.canShelve = true
                store.mode = .hole
            }),
        ]
        for (name, pose) in poses {
            pose()
            lines.append("\(name) \(store.size)")
            photograph(store, to: folder.appendingPathComponent(name + ".png"))
        }
        pages(store, to: folder)
        lines.append("claude logs:\n" + LogReader(home: FileManager.default.homeDirectoryForCurrentUser, ignored: "").inventory())
        for (name, week) in [("card", sample), ("card-real", LogReader(home: FileManager.default.homeDirectoryForCurrentUser, ignored: "").read())] {
            let report = Report(week)
            lines.append("\(name): \(report.days), window \(report.window), projects \(report.projects)\n\(report.title) \(report.story) \(report.span)")
            try? ReportCard.png(report)?.write(to: folder.appendingPathComponent(name + ".png"))
        }
        lines.append("now playing:\n" + listen())
        lines.append("plan: \(String(describing: Desk.plan()))\nraw usage:\n" + (Desk.run("/bin/zsh", ["-li", "+m", "-c", "claude --version; claude -p --no-session-persistence --output-format text /usage < /dev/null 2>&1 | head -40"]) ?? ""))
        lines.append("natural \(Touch.natural), swipes switched off \(Touch.blockedSwipes), tool \(store.liveTool ?? "-"), screen allowed \(CGPreflightScreenCaptureAccess())")
        let settings = folder.appendingPathComponent("settings.json")
        try? Job.settings(binary: Bundle.main.executablePath ?? "", asks: folder.path).write(to: settings)
        lines.append("starts with the phone rules:\n" + (Desk.run("/bin/zsh", ["-li", "+m", "-c", "claude -p --no-session-persistence --settings '\(settings.path)' --permission-mode acceptEdits /usage < /dev/null 2>&1 | head -12"]) ?? ""))
        let reader = LogReader(home: FileManager.default.homeDirectoryForCurrentUser, ignored: "")
        let real = reader.read()
        lines.append("tools \(real.found.map(\.rawValue)), today \(real.today.mapValues(\.fresh)), week \(real.spent)")
        for session in real.recent(8) { lines.append("  \(session.tool.rawValue), folder \(!session.cwd.isEmpty), prompt \(session.prompt.count) letters, \(session.files.count) files, \(since(session.date)), done \(session.done)") }
        lines.append("volume: \(String(describing: Desk.run("/usr/bin/osascript", ["-e", "get volume settings"])))")
        try? lines.joined(separator: "\n").write(to: folder.appendingPathComponent("report.txt"), atomically: true, encoding: .utf8)
    }

    private static var news: [String] {
        [L("Kavra tells you about new versions, shows what is new, and updates itself when you say so.", "Yeni sürüm çıkınca Kavra haber verir, neler geldiğini gösterir, istersen kendini günceller."),
         L("Taps work on a monitor arm and a laptop stand too.", "Vuruşlar artık monitör kolunda ve laptop standında da çalışıyor.")]
    }

    private static var sample: Snapshot {
        var session = Session(tool: .claude, id: "x")
        session.cwd = "/x/shop"
        session.prompt = L("Add a coupon box to the cart and update the total", "Sepete kupon kodu alanı ekle ve toplamı güncelle, sonra testleri çalıştır")
        session.files = ["/x/cart.js", "/x/cart.test.js"]
        session.done = true
        session.date = Date().addingTimeInterval(-840)
        func other(_ tool: Tool, _ folder: String, _ prompt: String, _ hours: Double, _ file: String? = nil) -> Session {
            var next = Session(tool: tool, id: tool.rawValue + "\(hours)", cwd: folder, prompt: prompt, date: Date().addingTimeInterval(-3600 * hours), done: true)
            if let file { next.files = [file] }
            return next
        }
        return Snapshot(today: [.claude: Tokens(input: 812_000, output: 96_000), .antigravity: Tokens(input: 240_000, output: 31_000)],
                        week: [120_000, 400_000, 90_000, 610_000, 300_000, 750_000, 1_179_000],
                        sessions: [session, other(.antigravity, "", L("Find and fix the bug on the login page", "Giriş sayfasındaki hatayı bul ve düzelt"), 3), other(.antigravity, "/x/site", L("Make the menu fit on a phone", "Menüyü telefona uygun yap"), 20),
                                   other(.opencode, "/x/quiz", L("Move the questions into a json file", "Soruları json dosyasına taşı"), 50, "questions.json"), other(.copilot, "/x/api", L("Run the tests", "Testleri çalıştır"), 120)],
                        found: [.claude, .antigravity, .cursor, .opencode, .copilot], spent: [.claude: 2_900_000, .antigravity: 6_100_000, .opencode: 1_240_000, .copilot: 88_000],
                        last: [.claude: Date().addingTimeInterval(-840), .antigravity: Date().addingTimeInterval(-7200), .opencode: Date().addingTimeInterval(-180_000), .copilot: Date().addingTimeInterval(-430_000)])
    }

    private static func photograph(_ store: Store, to url: URL) {
        let view = ZStack {
            Color(red: 0.45, green: 0.5, blue: 0.56)
            RootView(store: store)
        }
        let renderer = ImageRenderer(content: view.frame(width: 640, height: 420))
        renderer.scale = 2
        guard let image = renderer.cgImage else { return }
        try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: url)
    }

    /// The settings, page by page, in the language that is on now.
    private static func pages(_ store: Store, to folder: URL, _ name: String = "settings") {
        store.posing = true
        store.readAssets()
        store.snapshot = sample
        store.plan = Left(name: "Claude", five: Left.Window(left: 64), week: Left.Window(left: 88))
        store.quotas = [Left(name: "Gemini", five: Left.Window(left: 77), week: Left.Window(left: 91))]
        for page in SettingsView.Page.allCases {
            store.section = page
            let renderer = ImageRenderer(content: SettingsView(store: store))
            renderer.scale = 2
            if let image = renderer.cgImage { try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: folder.appendingPathComponent("\(name)-\(page.rawValue).png")) }
        }
    }

    /// Pictures of the interface alone, for the film on GitHub, and a test of what is written into Claude Code's settings.
    static func play(_ store: Store, to folder: URL) {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        store.notch = CGSize(width: 180, height: 32)
        func ask(_ tool: String, _ input: [String: Any]) -> Ask? {
            (try? JSONSerialization.data(withJSONObject: ["tool_name": tool, "cwd": "/x/shop", "tool_input": input] as [String: Any])).flatMap { Ask($0) }
        }
        let poses: [(String, () -> Void)] = [
            ("idle", {
                store.snapshot = sample
                store.plan = Left(name: "Claude", five: Left.Window(left: 64), week: Left.Window(left: 88))
                store.quotas = [Left(name: "Gemini", five: Left.Window(left: 77), week: Left.Window(left: 91))]
            }),
            ("working", { store.working = true }),
            ("ask", {
                store.asks = [ask("Bash", ["command": "npm install stripe && npm run build", "description": "Add the payment library and build the shop"])].compactMap { $0 }
                store.mode = .door
            }),
            ("delete", { store.asks = [ask("Bash", ["command": "rm -rf dist node_modules", "description": "Start with a clean folder"])].compactMap { $0 } }),
            ("edit", { store.asks = [ask("Edit", ["file_path": "/x/shop/cart.js", "old_string": "let total = price", "new_string": "let total = price - discount"])].compactMap { $0 } }),
            ("question", {
                store.asks = [ask("AskUserQuestion", ["questions": [["question": "Where should the discount code go?", "header": "Place", "multiSelect": false, "options": [
                    ["label": "In the cart", "description": "People see it before they pay"], ["label": "On the payment page", "description": "One step less in the cart"],
                ]] as [String: Any]]])].compactMap { $0 }
            }),
            ("news", {
                store.asks = []
                store.release = Release(news)
                store.mode = .news
            }),
            ("crowded", {
                store.plan = Left(name: "Claude", five: Left.Window(left: 14), week: Left.Window(left: 88))
                store.crowded = true
                store.mode = .closed
            }),
            ("home", {
                store.crowded = false
                store.asks = []
                store.working = false
                store.mode = .home
            }),
        ] + TourView.Page.allCases.map { page in
            ("tour-\(page)", {
                store.mode = .tour
                store.tour = page
            })
        }
        var lines: [String] = []
        for (name, pose) in poses {
            pose()
            lines.append("\(name) \(Int(store.size.width)) \(Int(store.size.height))")
            let renderer = ImageRenderer(content: RootView(store: store).frame(width: 700, height: 460))
            renderer.scale = 2
            if let image = renderer.cgImage { try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: folder.appendingPathComponent(name + ".png")) }
        }
        let spoken = Tongue.app
        for language in [Tongue.en, .tr] {
            Tongue.app = language
            pages(store, to: folder, "settings-" + language.rawValue)
        }
        Tongue.app = spoken
        let home = folder.appendingPathComponent("home"), file = home.appendingPathComponent(".claude/settings.json"), backup = folder.appendingPathComponent("backup.json")
        func now() -> NSDictionary? { (try? Data(contentsOf: file)).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? NSDictionary }
        func check(_ good: Bool, _ text: String) { lines.append((good ? "ok   " : "FAIL ") + text) }
        check(!Door.connect(true, home: home, binary: "/x/Kavra", backup: backup) && now() == nil, "without Claude Code nothing is written")
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        check(Door.connect(true, home: home, binary: "/x/Kavra", backup: backup) && Door.connect(false, home: home, binary: "/x/Kavra", backup: backup) && now()?.count == 0, "a new settings file is made and emptied")
        let own = Data(#"{"model":"opus","permissions":{"deny":["Read(.env)"]},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}],"PermissionRequest":[{"matcher":"Bash","hooks":[{"type":"command","command":"mine"}]}]}}"#.utf8)
        try? own.write(to: file)
        let before = now()
        let on = Door.connect(true, home: home, binary: "/x/It's/Kavra", backup: backup) && Door.connect(true, home: home, binary: "/x/It's/Kavra", backup: backup)
        check(on && ((now()?["hooks"] as? NSDictionary)?["PermissionRequest"] as? [Any])?.count == 2 && now()?["model"] as? String == "opus", "the line is added once and the rest stays")
        check((try? Data(contentsOf: backup)) != nil, "the old settings are kept")
        check(Door.connect(false, home: home, binary: "/x/It's/Kavra", backup: backup) && now() == before, "turning it off gives the old settings back")
        try? Data("{ broken".utf8).write(to: file)
        check(!Door.connect(true, home: home, binary: "/x/Kavra", backup: backup) && (try? String(contentsOf: file, encoding: .utf8)) == "{ broken", "broken settings are left alone")
        try? lines.joined(separator: "\n").write(to: folder.appendingPathComponent("report.txt"), atomically: true, encoding: .utf8)
    }

    private static func listen() -> String {
        let process = Process()
        let pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = ["-l", "JavaScript", "-e", Feed.watch, "\(ProcessInfo.processInfo.processIdentifier)"]
        process.standardOutput = pipe
        process.standardError = pipe
        guard (try? process.run()) != nil else { return "osascript did not start" }
        DispatchQueue.global().asyncAfter(deadline: .now() + 6) { process.terminate() }
        return String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    }
}
