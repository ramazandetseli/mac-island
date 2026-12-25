import Foundation

struct Command: Codable, Equatable {
    var say: String
    var type: String?
    var enter: Bool?
    var keys: String?
    var action: String?
    var goal: String?
    var steps: [Step]?
    var apps: [String]?
    var confirm: Bool?

    var summary: String { type ?? keys ?? action ?? "" }

    var waits: Bool {
        confirm == true || (rehearsal.map { $0.option.risk(in: $0.scene) != .free } ?? false)
    }

    static let groups: [String: [String]] = [
        "code": [
            "com.apple.Terminal", "com.googlecode.iterm2", "com.mitchellh.ghostty", "dev.warp", "net.kovidgoyal.kitty",
            "com.github.wez.wezterm", "com.microsoft.VSCode", "com.todesktop", "com.google.antigravity", "com.anthropic",
            "dev.zed", "com.jetbrains", "com.google.android.studio", "com.apple.dt.Xcode", "com.openai.codex", "ai.opencode",
        ],
        "browser": [
            "com.apple.Safari", "com.google.Chrome", "company.thebrowser", "com.microsoft.edgemac", "org.mozilla.firefox",
            "com.brave.Browser", "com.operasoftware", "com.vivaldi",
        ],
    ]

    func fits(id: String, name: String) -> Bool {
        guard let apps else { return true }
        return apps.contains { app in
            if let group = Self.groups[app] { return group.contains { id.hasPrefix($0) } }
            return app.lowercased() == name.lowercased() || (app.contains(".") && id.hasPrefix(app))
        }
    }

    var music: Song.Move? { action.flatMap(Song.Move.init) }

    static func active(_ list: [Command], id: String, name: String, first: Command, music: Bool = true) -> [Command] {
        let fitting = list.filter { $0.fits(id: id, name: name) && (music || $0.music == nil) }
        let own = fitting.filter { $0.apps != nil }
        let shared = fitting.filter { command in command.apps == nil && !own.contains { $0.say == command.say } }
        let all = own + shared
        return Array(((all.contains { $0.say == first.say } ? [] : [first]) + all).prefix(18))
    }

    static func upgrade(_ list: [Command], from version: Int, turkish: Bool) -> [Command] {
        let fresh = defaults(turkish: turkish)
        let songs = fresh.filter { new in new.music != nil && !list.contains { $0.say == new.say } }
        guard version < 3 else { return Array((list + songs).prefix(120)) }
        let moved = list.map { old -> Command in
            guard old.apps == nil else { return old }
            return fresh.first { new in
                var plain = new
                plain.apps = nil
                return plain == old
            } ?? old
        }
        let added = fresh.filter { new in new.apps != nil && new.apps != ["code"] && !list.contains { $0.say == new.say } }
        return Array((moved + added + songs).prefix(120))
    }

    static func defaults(turkish: Bool) -> [Command] {
        func say(_ english: String, _ local: String) -> String { turkish ? local : english }
        func prompt(_ phrase: String, _ text: String) -> Command { Command(say: phrase, type: text, enter: true, apps: ["code"]) }
        func press(_ phrase: String, _ keys: String, _ apps: [String]? = nil, wait: Bool? = nil) -> Command {
            Command(say: phrase, keys: keys, apps: apps, confirm: wait)
        }
        let zoom = ["us.zoom"]
        let teams = ["com.microsoft.teams"]
        let figma = ["com.figma"]
        let cutters = ["com.apple.FinalCut", "com.blackmagic-design.DaVinciResolve"]
        let premiere = ["com.adobe.PremierePro"]
        let pages = ["browser", "com.apple.Preview"]
        return [
            prompt(say("keep going", "yola devam"), say("Continue.", "Devam et.")),
            prompt(say("write a test", "test oluştur"), say("Write a test for the last change and run it.", "Son değişiklik için test yaz ve çalıştır.")),
            prompt(say("find the bug", "hatayı bul"), say("Find the root cause of the last error and fix it with the smallest change.", "Son hatanın kök nedenini bul ve en küçük değişiklikle düzelt.")),
            prompt(say("explain this", "bunu açıkla"), say("Explain your last change briefly and simply.", "Son yaptığın değişikliği kısaca ve basitçe açıkla.")),
            prompt(say("make it simple", "sadeleştir"), say("Simplify the code you just changed without changing its behavior.", "Son değiştirdiğin kodu davranışını bozmadan sadeleştir.")),
            press(say("approve", "onayla"), "return", ["code"]),
            press(say("stop now", "durdur"), "escape", ["code"]),
            Command(say: say("ask me", "bana sor"), action: "ask", apps: ["code"]),
            Command(say: say("convert this", "bunu dönüştür"), action: "convert", apps: ["com.apple.finder"]),
            Command(say: say("next song", "sıradaki şarkı"), action: Song.Move.next.rawValue),
            Command(say: say("stop the music", "müziği durdur"), action: Song.Move.pause.rawValue),
            press(say("save the file", "dosyayı kaydet"), "cmd+s"),
            press(say("undo that", "bunu geri al"), "cmd+z"),
            press(say("new tab", "başka sekme"), "cmd+t", ["browser"]),
            press(say("close the tab", "sayfayı kapat"), "cmd+w", ["browser"]),
            press(say("go back", "öncekine dön"), "cmd+left", ["browser"]),
            press(say("scroll down", "aşağı kaydır"), "pagedown", pages),
            press(say("move up", "yukarı çık"), "pageup", pages),
            press(say("microphone", "mikrofon"), "cmd+shift+a", zoom, wait: true),
            press(say("my camera", "kamera düğmesi"), "cmd+shift+v", zoom, wait: true),
            press(say("raise my hand", "söz istiyorum"), "alt+y", zoom),
            press(say("microphone", "mikrofon"), "cmd+shift+m", teams, wait: true),
            press(say("my camera", "kamera düğmesi"), "cmd+shift+o", teams, wait: true),
            press(say("raise my hand", "söz istiyorum"), "cmd+shift+k", teams),
            press(say("move tool", "taşıma aracı"), "v", figma),
            press(say("pen tool", "kalemi seç"), "p", figma),
            press(say("add text", "metin kutusu"), "t", figma),
            press(say("new frame", "yeni çerçeve"), "f", figma),
            press(say("show everything", "uzaktan göster"), "shift+1", figma),
            press(say("make a copy", "bunu kopyala"), "cmd+d", figma),
            press(say("cut here", "buradan kes"), "cmd+b", cutters),
            press(say("play or stop", "oynat durdur"), "space", cutters),
            press(say("cut here", "buradan kes"), "cmd+k", premiere),
            press(say("play or stop", "oynat durdur"), "space", premiere),
        ]
    }

    static func save(_ list: [Command], to url: URL) -> Bool {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .withoutEscapingSlashes]
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard let data = try? encoder.encode(list) else { return false }
        return (try? data.write(to: url, options: .atomic)) != nil
    }

    var rehearsal: (option: Option, scene: Scene)? {
        guard let steps, !steps.isEmpty, steps.count <= 40 else { return nil }
        var scene = Scene(app: "", window: "", items: [], apps: [])
        var option = Option(label: say, steps: [])
        for step in steps {
            var next = step
            if step.do == "click" {
                guard let mark = Step.mark(step.value) else { return nil }
                next.value = "\(scene.items.count)"
                scene.items.append(Item(role: mark.role, title: mark.name, name: mark.name))
            }
            if step.do == "open" { scene.apps.append(step.value) }
            guard Option(label: "x", steps: [next]).valid(in: scene) else { return nil }
            option.steps.append(next)
        }
        return (option, scene)
    }

    static func load(from url: URL, turkish: Bool) -> [Command]? {
        guard FileManager.default.fileExists(atPath: url.path) else {
            let first = defaults(turkish: turkish)
            _ = save(first, to: url)
            return first
        }
        guard let data = try? Data(contentsOf: url),
              let list = try? JSONDecoder().decode([Command].self, from: data) else { return nil }
        let clean = list.filter { !$0.say.isEmpty && ($0.type != nil || ["ask", "pilot", "convert"].contains($0.action ?? "") || $0.music != nil || $0.rehearsal != nil || $0.stroke != nil) }
        let clash = clean.indices.contains { a in
            clean.indices.contains { b in
                a < b && clean[a].say == clean[b].say
                    && (clean[a].apps == nil && clean[b].apps == nil || !Set(clean[a].apps ?? []).isDisjoint(with: clean[b].apps ?? []))
            }
        }
        return clean.count == list.count && !clean.isEmpty && clean.count <= 120 && !clash ? clean : nil
    }

    var stroke: (code: UInt16, command: Bool, control: Bool, option: Bool, shift: Bool)? {
        guard let keys else { return nil }
        var parts = keys.lowercased().split(separator: "+").map(String.init)
        guard let last = parts.popLast(), let code = Self.codes[last],
              parts.allSatisfy({ ["cmd", "ctrl", "alt", "shift"].contains($0) }) else { return nil }
        return (code, parts.contains("cmd"), parts.contains("ctrl"), parts.contains("alt"), parts.contains("shift"))
    }

    private static let codes: [String: UInt16] = [
        "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13,
        "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23, "9": 25, "7": 26,
        "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "return": 36, "l": 37, "j": 38, "k": 40, "n": 45,
        "m": 46, "tab": 48, "space": 49, "delete": 51, "escape": 53, "left": 123, "right": 124, "down": 125, "up": 126, "pagedown": 121, "pageup": 116,
    ]
}
