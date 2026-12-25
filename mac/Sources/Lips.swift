import Foundation

struct Mouth: Equatable {
    var time: Double
    var outer: [CGPoint]
    var inner: [CGPoint]
    var shape: [Double]
    var place: CGPoint
    var unit: Double

    init?(time: Double, outer: [CGPoint], inner: [CGPoint], eyes: (CGPoint, CGPoint)) {
        let (left, right) = eyes.0.x < eyes.1.x ? eyes : (eyes.1, eyes.0)
        let dx = Double(right.x - left.x)
        let dy = Double(right.y - left.y)
        let unit = (dx * dx + dy * dy).squareRoot()
        guard unit > 20, outer.count > 3, inner.count > 3 else { return nil }
        let angle = -atan2(dy, dx)
        let center = CGPoint(
            x: outer.map { Double($0.x) }.reduce(0, +) / Double(outer.count),
            y: outer.map { Double($0.y) }.reduce(0, +) / Double(outer.count)
        )
        func level(_ point: CGPoint) -> CGPoint {
            let x = Double(point.x) - Double(center.x)
            let y = Double(point.y) - Double(center.y)
            return CGPoint(x: (x * cos(angle) - y * sin(angle)) / unit, y: (x * sin(angle) + y * cos(angle)) / unit)
        }
        func span(_ values: [Double]) -> Double { (values.max() ?? 0) - (values.min() ?? 0) }

        self.time = time
        self.unit = unit
        place = CGPoint(x: (left.x + right.x) / 2, y: (left.y + right.y) / 2)
        self.outer = outer.map(level)
        self.inner = inner.map(level)
        shape = [
            span(self.inner.map { Double($0.y) }),
            span(self.inner.map { Double($0.x) }),
            span(self.outer.map { Double($0.y) }),
            span(self.outer.map { Double($0.x) }),
        ]
    }
}

enum Gesture {
    case nod, shake
}

struct Head {
    private var track: [(time: Double, x: Double, y: Double)] = []
    private var size = 0.0

    var moving: Bool {
        guard let last = track.last else { return false }
        let recent = track.filter { $0.time > last.time - 0.5 }
        return max(span(recent.map(\.x)), span(recent.map(\.y))) > 0.2
    }

    mutating func move(_ mouth: Mouth?) -> Gesture? {
        guard let mouth else {
            track = []
            return nil
        }
        if let last = track.last, mouth.time - last.time > 0.4 { track = [] }
        size = size == 0 ? mouth.unit : size + (mouth.unit - size) * 0.05
        track.append((mouth.time, Double(mouth.place.x) / size, Double(mouth.place.y) / size))
        track.removeAll { $0.time < mouth.time - 1.7 }
        let across = track.map(\.x)
        let down = track.map(\.y)
        var found: Gesture?
        if swings(down) >= 3, span(across) < span(down) * 0.6 { found = .nod }
        if swings(across) >= 3, span(down) < span(across) * 0.6 { found = .shake }
        if found != nil { track = [] }
        return found
    }

    private func span(_ values: [Double]) -> Double {
        (values.max() ?? 0) - (values.min() ?? 0)
    }

    private func swings(_ values: [Double]) -> Int {
        guard var low = values.first else { return 0 }
        var high = low
        var rising: Bool?
        var count = 0
        for value in values {
            low = min(low, value)
            high = max(high, value)
            if rising != true, value - low > 0.14 {
                rising = true
                high = value
                count += 1
            } else if rising != false, high - value > 0.14 {
                rising = false
                low = value
                count += 1
            }
        }
        return count
    }
}

struct Utterance: Codable, Equatable {
    var frames: [[Double]]
    var length: Double

    init?(_ track: [(time: Double, shape: [Double])]) {
        guard let first = track.first, let last = track.last, last.time - first.time >= 0.2 else { return nil }
        length = last.time - first.time
        frames = []
        var index = 0
        for step in 0..<24 {
            let time = first.time + length * Double(step) / 23
            while index < track.count - 2, track[index + 1].time < time { index += 1 }
            let a = track[index]
            let b = track[index + 1]
            let part = b.time > a.time ? min(1, max(0, (time - a.time) / (b.time - a.time))) : 0
            frames.append(zip(zip(a.shape, b.shape), first.shape).map { $0.0 + ($0.1 - $0.0) * part - $1 })
        }
    }
}

struct Listener {
    private var track: [(time: Double, shape: [Double])] = []
    private var energy = 0.0
    private var noise = 0.25
    private var started: Double?
    private var moved = 0.0

    var speaking: Bool { started != nil }

    mutating func hear(_ mouth: Mouth?) -> Utterance? {
        guard let mouth, let last = track.last, mouth.time - last.time < 0.3 else {
            track = mouth.map { [($0.time, $0.shape)] } ?? []
            started = nil
            energy = 0
            return nil
        }
        let gap = mouth.time - last.time
        guard gap > 0 else { return nil }
        let blend = 1 - exp(-gap / 0.065)
        let shape = zip(last.shape, mouth.shape).map { $0 + ($1 - $0) * blend }
        let speed = zip(last.shape, shape).map { abs($0 - $1) }.reduce(0, +) / gap
        energy += (speed - energy) * blend
        track.append((mouth.time, shape))

        guard let start = started else {
            noise = min(0.5, noise + (energy - noise) * gap * (energy > noise ? 0.4 : 2))
            if energy > max(0.9, noise * 3.5) {
                started = mouth.time - 0.2
                moved = mouth.time
            }
            track.removeAll { $0.time < mouth.time - 0.3 }
            return nil
        }
        if energy > max(0.5, noise * 2) { moved = mouth.time }
        guard mouth.time - moved > 0.4 else { return nil }
        let word = track.filter { $0.time >= start && $0.time <= moved + 0.05 }
        started = nil
        track = [(mouth.time, shape)]
        return moved - start > 2.6 ? nil : Utterance(word)
    }
}

struct Lexicon: Codable {
    var words: [String]
    var samples: [[Utterance]]
    private var scale: [Double]
    private var limit: Double

    init(words: [String], samples: [[Utterance]]) {
        self.words = words
        self.samples = samples
        let frames = samples.flatMap { $0 }.flatMap(\.frames)
        scale = (0..<4).map { axis in
            let values = frames.map { $0[axis] }
            let mean = values.reduce(0, +) / Double(max(values.count, 1))
            let spread = values.map { ($0 - mean) * ($0 - mean) }.reduce(0, +) / Double(max(values.count, 1))
            return max(0.01, spread.squareRoot())
        }
        limit = .infinity
        var own: [Double] = []
        for (word, group) in samples.enumerated() {
            for index in group.indices { own.append(distances(to: group[index], without: (word, index))[word]) }
        }
        own.sort()
        if !own.isEmpty { limit = own[own.count * 9 / 10] * 1.6 }
    }

    func match(_ spoken: Utterance) -> Int? {
        let all = distances(to: spoken, without: nil)
        let order = all.indices.sorted { all[$0] < all[$1] }
        guard order.count > 1, all[order[0]] < limit, all[order[0]] < all[order[1]] * 0.86 else { return nil }
        return order[0]
    }

    func selfTest() -> (right: Int, total: Int, mixed: String?) {
        var right = 0
        var total = 0
        var mixed: [String: Int] = [:]
        for (word, group) in samples.enumerated() {
            for index in group.indices {
                let all = distances(to: group[index], without: (word, index))
                let best = all.indices.min { all[$0] < all[$1] } ?? word
                total += 1
                if best == word {
                    right += 1
                } else {
                    mixed[[words[word], words[best]].sorted().joined(separator: " / "), default: 0] += 1
                }
            }
        }
        return (right, total, mixed.max { $0.value < $1.value }?.key)
    }

    private func distances(to spoken: Utterance, without skip: (Int, Int)?) -> [Double] {
        samples.enumerated().map { word, group in
            let near = group.indices
                .filter { index in skip.map { $0 != (word, index) } ?? true }
                .map { warp(group[$0], spoken) }
                .sorted()
                .prefix(2)
            return near.isEmpty ? .infinity : near.reduce(0, +) / Double(near.count)
        }
    }

    private func warp(_ a: Utterance, _ b: Utterance) -> Double {
        let count = a.frames.count
        var before = [Double](repeating: .infinity, count: count + 1)
        before[0] = 0
        for i in 1...count {
            var row = [Double](repeating: .infinity, count: count + 1)
            for j in max(1, i - 6)...min(count, i + 6) {
                var cost = 0.0
                for axis in 0..<4 {
                    let gap = (a.frames[i - 1][axis] - b.frames[j - 1][axis]) / scale[axis]
                    cost += gap * gap
                }
                row[j] = cost.squareRoot() + min(before[j], before[j - 1], row[j - 1])
            }
            before = row
        }
        return before[count] / Double(count) + 0.3 * abs(log(a.length / b.length))
    }
}
