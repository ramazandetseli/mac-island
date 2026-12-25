import Foundation

struct Knock: Hashable {
    enum Side: String, CaseIterable {
        case left, right
    }

    var side: Side
    var count: Int

    var id: String { side.rawValue + "\(count)" }

    static let all = Side.allCases.flatMap { side in (1...3).map { Knock(side: side, count: $0) } }
}

struct Knocker {
    enum Sound: Equatable {
        case knock(Knock.Side), other
    }

    private var still: (x: Double, y: Double, z: Double)?
    private var began: Double?
    private var sum = (lean: 0.0, x: 0.0, z: 0.0, top: 0.0)
    private var deaf = -1.0
    private var last = -1.0
    private var shaking = 0.0

    mutating func feel(_ x: Double, _ y: Double, _ z: Double, at time: Double) -> Sound? {
        let gap = min(max(time - last, 0.0005), 0.05)
        last = time
        guard var base = still else {
            still = (x, y, z)
            return nil
        }
        let move = (x: x - base.x, y: y - base.y, z: z - base.z)
        let size = (move.x * move.x + move.y * move.y + move.z * move.z).squareRoot()
        if began == nil, time >= deaf, size > 4.5 {
            began = time
            sum = (0, 0, 0, 0)
        }
        if let start = began {
            sum.lean += abs(move.x) * move.z
            sum.x += move.x * move.x
            sum.z += move.z * move.z
            sum.top = max(sum.top, abs(move.x))
            guard time - start >= 0.0225 else { return nil }
            began = nil
            let lean = sum.lean / sum.x
            let real = sum.top > 7.5 && abs(lean) > 0.045 && (sum.z / sum.x).squareRoot() > 0.11 && shaking < 3
            deaf = start + 0.12
            return real ? .knock(lean < 0 ? .left : .right) : .other
        }
        let ease = gap / (0.2 + gap)
        base.x += move.x * ease
        base.y += move.y * ease
        base.z += move.z * ease
        still = base
        if time >= deaf { shaking += (size - shaking) * gap / (0.3 + gap) }
        return nil
    }
}

struct Rhythm {
    static let pause = 0.42
    private(set) var side: Knock.Side?
    private(set) var count = 0
    private var last = -1.0

    mutating func add(_ side: Knock.Side, at time: Double) {
        if self.side != side || time - last > Self.pause { count = 0 }
        self.side = side
        count += 1
        last = time
    }

    mutating func clear() {
        side = nil
        count = 0
    }

    mutating func finish(at time: Double, longest: (Knock.Side) -> Int) -> Knock? {
        guard let side, count > 0, count == longest(side) || time - last > Self.pause else { return nil }
        let knock = Knock(side: side, count: count)
        clear()
        return knock.count <= 3 ? knock : nil
    }
}

enum Deed: Equatable {
    case song(String), volume(Int), keys(String), space(String), notch, ask, focus, whisper, photo, lock, open(String), say(String)

    init?(_ text: String) {
        let parts = text.split(separator: ":", maxSplits: 1).map(String.init)
        let rest = parts.count > 1 ? parts[1] : ""
        switch parts.first {
        case "song": self = .song(rest)
        case "volume": self = .volume(Int(rest) ?? 0)
        case "keys": self = .keys(rest)
        case "space": self = .space(rest)
        case "notch": self = .notch
        case "ask": self = .ask
        case "focus": self = .focus
        case "whisper": self = .whisper
        case "photo": self = .photo
        case "lock": self = .lock
        case "open": self = .open(rest)
        case "say": self = .say(rest)
        default: return nil
        }
    }

    static var groups: [(title: String, deeds: [String])] {
        [
            (L("Music and sound", "Müzik ve ses"), ["song:music pause", "song:music next", "song:music back", "volume:10", "volume:-10", "volume:0"]),
            (L("Windows", "Pencereler"), ["space:left", "space:right", "space:up", "keys:cmd+tab"]),
            (L("Editing", "Düzenleme"), ["keys:cmd+c", "keys:cmd+v", "keys:cmd+z", "keys:cmd+s", "photo"]),
            (L("AI tools", "Yapay zeka"), ["keys:return", "keys:escape", "ask", "whisper"]),
            ("Kavra", ["notch", "focus", "lock"]),
        ]
    }

    static func title(_ text: String) -> String {
        if text.hasPrefix("open:") { return L("Open ", "Aç: ") + ((String(text.dropFirst(5)) as NSString).lastPathComponent as NSString).deletingPathExtension }
        if text.hasPrefix("say:") { return String(text.dropFirst(4)) }
        let names: [String: (String, String)] = [
            "song:music pause": ("Play or pause", "Çal, durdur"), "song:music next": ("Next song", "Sıradaki şarkı"), "song:music back": ("Previous song", "Önceki şarkı"),
            "volume:10": ("Louder", "Sesi aç"), "volume:-10": ("Quieter", "Sesi kıs"), "volume:0": ("Mute", "Sessiz"),
            "space:left": ("Window on the left", "Soldaki pencere"), "space:right": ("Window on the right", "Sağdaki pencere"), "space:up": ("All windows", "Tüm pencereler"),
            "keys:cmd+tab": ("Last app", "Önceki uygulama"), "keys:cmd+c": ("Copy", "Kopyala"), "keys:cmd+v": ("Paste", "Yapıştır"), "keys:cmd+z": ("Undo", "Geri al"), "keys:cmd+s": ("Save", "Kaydet"),
            "photo": ("Copy a part of the screen", "Ekrandan parça kopyala"), "keys:return": ("Press Enter", "Enter'a bas"), "keys:escape": ("Press Esc", "Esc'ye bas"),
            "ask": ("Ask me about my code", "Kodumdan soru sor"), "whisper": ("Whisper control", "Fısıltıyla yönet"), "notch": ("Open the notch", "Çentiği aç"),
            "focus": ("Start focus, 25 min", "Odaklan, 25 dk"), "lock": ("Lock the Mac", "Mac'i kilitle"),
        ]
        return names[text].map { L($0.0, $0.1) } ?? text
    }

    var types: Bool {
        switch self {
        case .keys, .space, .lock: return true
        default: return false
        }
    }
}
