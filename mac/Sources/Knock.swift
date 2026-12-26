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

    typealias Turn = SIMD3<Double>

    /// The Mac stands on something firm. On a lap, in a hand or in a bag it never stops turning a little, and there a jolt feels like a tap.
    private(set) var steady = false
    private var restless = 1.0
    private var slow = Turn.zero
    private var smooth = Turn.zero
    private var jolted = -1.0
    private var quiet = -1.0

    private var still: Turn?
    private var began: Double?
    private var sum = (lean: 0.0, x: 0.0, z: 0.0, top: 0.0)
    private var deaf = -1.0
    private var last = -1.0
    private var shaking = 0.0

    private var recent: [Turn] = []
    private var strike: (match: Double, side: Knock.Side)?
    private var felt = -1.0
    private var doubt: Double?

    mutating func feel(_ x: Double, _ y: Double, _ z: Double, at time: Double) -> Sound? {
        let turn = Turn(x, y, z)
        let gap = min(max(time - last, 0.0005), 0.05)
        last = time
        guard still != nil else {
            still = turn
            slow = turn
            smooth = turn
            return nil
        }
        rest(turn, at: time, gap)
        let floating = float(turn)
        let firm = desk(turn, at: time, gap)
        var side = floating
        if case .knock(let found)? = firm { side = found }
        if let side, time - felt > 0.12 {
            felt = time
            doubt = nil
            return steady ? .knock(side) : .other
        }
        // On a stand the first rule cannot name a tap, but the second may still do so a moment later.
        if firm == .other, time - felt > 0.3 { doubt = doubt ?? time }
        if let since = doubt, time - since > 0.04 {
            doubt = nil
            return .other
        }
        return nil
    }

    /// On a desk a tap is a hard jolt, and the first 22 milliseconds tell its side.
    private mutating func desk(_ turn: Turn, at time: Double, _ gap: Double) -> Sound? {
        let base = still ?? turn
        let move = turn - base
        let size = Self.length(move)
        if began == nil, time >= deaf, size > 4.5 {
            began = time
            sum = (0, 0, 0, 0)
        }
        if let start = began {
            sum.lean += abs(move.x) * move.z
            sum.x += move.x * move.x
            sum.z += move.z * move.z
            sum.top = max(sum.top, abs(move.x))
            jolted = time
            guard time - start >= 0.0225 else { return nil }
            began = nil
            let lean = sum.lean / sum.x
            let real = sum.top > 7.5 && abs(lean) > 0.045 && (sum.z / sum.x).squareRoot() > 0.11 && shaking < 3
            deaf = start + 0.12
            return real ? .knock(lean < 0 ? .left : .right) : .other
        }
        still = base + move * (gap / (0.2 + gap))
        if time >= deaf { shaking += (size - shaking) * gap / (0.3 + gap) }
        return nil
    }

    /// On a stand or a monitor arm a tap is five times weaker and the Mac swings for a second after it.
    /// The first 20 milliseconds still have a shape of their own, which neither the swinging nor typing has.
    private mutating func float(_ turn: Turn) -> Knock.Side? {
        recent.append(turn)
        if recent.count > 17 { recent.removeFirst() }
        guard recent.count == 17 else { return nil }
        let before = recent[0..<6].reduce(.zero, +) / 6
        let now = recent[8...].map { $0 - before }
        let size = now.reduce(0) { $0 + ($1 * $1).sum() }.squareRoot()
        var found: (match: Double, side: Knock.Side)?
        if size > 5.5 {
            let sharp = zip(now, now.dropFirst()).map { Self.length($1 - $0) }.max() ?? 0
            for (side, shape) in Self.shapes {
                let match = zip(now, shape).reduce(0) { $0 + ($1.0 * $1.1).sum() } / size
                if match > 0.86, sharp > 0.15 * size, match > found?.match ?? 0 { found = (match, side) }
            }
        }
        defer { strike = found }
        // The best match is the one just before it gets worse.
        guard let strike, found.map({ $0.match <= strike.match }) ?? true else { return nil }
        found = nil
        return strike.side
    }

    private static func length(_ turn: Turn) -> Double { (turn * turn).sum().squareRoot() }

    /// What a tap on each side looks like, 2.5 milliseconds from one to the next. Recorded on a MacBook Air M2 on a monitor arm.
    private static let shapes: [(Knock.Side, [Turn])] = [
        (.left, [
            Turn(0, -0.01, 0), Turn(0.06, -0.06, -0.02), Turn(0.22, -0.19, -0.07), Turn(0.39, -0.32, -0.14), Turn(0.23, -0.43, -0.17),
            Turn(0.11, -0.42, -0.1), Turn(0.11, -0.32, 0), Turn(0.05, -0.15, 0.06), Turn(0.01, -0.14, 0.09),
        ]),
        (.right, [
            Turn(0.01, 0, 0), Turn(0.06, 0, 0), Turn(0.49, 0.3, 0.06), Turn(0.44, 0.11, 0.11), Turn(0.21, 0.32, 0.11),
            Turn(-0.08, 0.37, 0.06), Turn(0.13, 0.22, -0.01), Turn(0.17, 0.06, -0.08), Turn(0.02, 0.13, -0.1),
        ]),
    ].map { side, shape in
        let size = shape.reduce(0) { $0 + ($1 * $1).sum() }.squareRoot()
        return (side, shape.map { $0 / size })
    }

    /// Follows the slow turning. A tap shakes the Mac but leaves it where it was, so the moment after one does not count, unless the shaking goes on.
    private mutating func rest(_ turn: Turn, at time: Double, _ gap: Double) {
        // Slow enough to overlook the four swings a second of a monitor arm.
        smooth += (turn - smooth) * (gap / (0.35 + gap))
        if time - jolted > 0.12 { quiet = time }
        guard quiet == time || time - quiet > 0.35 else { return }
        restless += (min(Self.length(smooth - slow), 1) - restless) * gap / (0.7 + gap)
        slow += (turn - slow) * (gap / ((restless < 0.3 ? 4 : 1) + gap))
        // A desk and a monitor arm stay under 0.12 here, a Mac in the hands goes far above.
        steady = restless < (steady ? 0.22 : 0.16)
    }
}

struct Rhythm {
    static let pause = 0.5
    private(set) var side: Knock.Side?
    private(set) var count = 0
    private(set) var last = -1.0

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
    case song(String), volume(Int), keys(String), space(String), notch, focus, whisper, photo, lock, open(String), say(String)

    init?(_ text: String) {
        let parts = text.split(separator: ":", maxSplits: 1).map(String.init)
        let rest = parts.count > 1 ? parts[1] : ""
        switch parts.first {
        case "song": self = .song(rest)
        case "volume": self = .volume(Int(rest) ?? 0)
        case "keys": self = .keys(rest)
        case "space": self = .space(rest)
        case "notch": self = .notch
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
            (L("AI tools", "Yapay zeka"), ["keys:return", "keys:escape", "whisper"]),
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
            "whisper": ("Whisper control", "Fısıltıyla yönet"), "notch": ("Open the notch", "Çentiği aç"),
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
