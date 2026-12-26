import SwiftUI

/// Snow in the open notch around New Year. It only falls while the panel is open, so it costs nothing the rest of the time.
struct Snow: View {
    private let start = Date()

    static func falls(on date: Date) -> Bool {
        let day = Calendar(identifier: .gregorian).dateComponents([.month, .day], from: date)
        return (day.month == 12 && (day.day ?? 0) >= 15) || (day.month == 1 && (day.day ?? 9) <= 3)
    }

    /// A number between 0 and 1 that always belongs to the same flake.
    private static func chance(_ flake: UInt32, _ what: UInt32) -> Double {
        var mixed = (flake &* 0x9e37_79b9) ^ (what &* 0x85eb_ca6b)
        mixed = (mixed ^ (mixed >> 15)) &* 0x2c1b_3c6d
        mixed = (mixed ^ (mixed >> 12)) &* 0x297a_2d39
        return Double(mixed >> 8) / Double(1 << 24)
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 20)) { moment in
            Canvas { paper, size in
                let time = moment.date.timeIntervalSince(start)
                for flake in 0..<UInt32(min(110, max(16, size.width * size.height / 1500))) {
                    let radius = 0.8 + Self.chance(flake, 1) * 1.3
                    let high = size.height + 8
                    let y = (Self.chance(flake, 2) * high + time * (9 + radius * 9)).truncatingRemainder(dividingBy: high) - 4
                    let swing = sin(time * (0.5 + Self.chance(flake, 3)) + Self.chance(flake, 4) * 6.3) * 5
                    let x = Self.chance(flake, 5) * size.width + swing
                    paper.fill(Path(ellipseIn: CGRect(x: x - radius, y: y - radius, width: radius * 2, height: radius * 2)), with: .color(.white.opacity(0.18 + Self.chance(flake, 6) * 0.35)))
                }
            }
        }
        .allowsHitTesting(false)
    }
}
