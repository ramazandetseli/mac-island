import Foundation

struct Focus {
    enum Event {
        case slipped, returned
    }

    static let minutes = 25
    static let patience = 30.0

    let start: Date
    private(set) var slips = 0
    private var first: [Double] = []
    private var base: Double?
    private var away: Date?
    private var warned: Date?
    private var last: Date?
    private var steady = 0

    init(start: Date) {
        self.start = start
    }

    func left(at now: Date) -> Int {
        max(0, Int((Double(Self.minutes * 60) - now.timeIntervalSince(start)).rounded(.up)))
    }

    mutating func look(_ tilt: Double?, at now: Date) -> Event? {
        if let last, now.timeIntervalSince(last) > 5 {
            away = nil
            warned = nil
            steady = 0
        }
        last = now
        guard let base else {
            if let tilt { first.append(tilt) }
            if first.count == 10 { self.base = first.sorted()[5] }
            return nil
        }
        if let tilt, abs(tilt - base) < 0.35 {
            self.base = base + (tilt - base) * 0.01
            guard away != nil else { return nil }
            steady += 1
            guard steady >= 4 else { return nil }
            let event: Event? = warned == nil ? nil : .returned
            away = nil
            warned = nil
            steady = 0
            return event
        }
        steady = 0
        guard let away else {
            self.away = now
            return nil
        }
        if let warned {
            guard now.timeIntervalSince(warned) >= 60 else { return nil }
            self.warned = now
            return .slipped
        }
        guard now.timeIntervalSince(away) >= Self.patience else { return nil }
        warned = now
        slips += 1
        return .slipped
    }
}
