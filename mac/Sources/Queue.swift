import Foundation

struct Wish: Codable, Equatable {
    var id: Int
    var name: String
    var path: String
    var prompt: String
    var session: String?
    var backup: URL?
    var tries = 0

    static func split(_ text: String) -> [String] {
        let lines = text.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        let wishes = lines.compactMap { line in
            line.range(of: "^([-•*–]|\\d{1,2}[.)])\\s+", options: .regularExpression).map { String(line[$0.upperBound...]) }
        }
        return wishes.count > 1 && wishes.count == lines.count ? wishes : [text]
    }
}

struct Queue: Codable, Equatable {
    static let most = 20
    static var margin = 90.0
    var wishes: [Wish] = []
    var now: Wish?
    var hold: Date?
    var paused = false

    func holding(_ date: Date = Date()) -> Bool { hold.map { $0 > date } ?? false }
    func ready(_ date: Date = Date()) -> Bool { !paused && !wishes.isEmpty && !holding(date) }

    mutating func wait(_ wish: Wish, until date: Date?, from moment: Date = Date()) {
        var wish = wish
        if wish.session != nil, wish.tries == 0 {
            wish.prompt = "You stopped halfway because the usage limit was reached. Look at what is already done and finish this request:\n\n" + wish.prompt
        }
        wish.tries += 1
        wishes.insert(wish, at: 0)
        hold = max(date ?? .distantPast, moment.addingTimeInterval(date == nil ? 1800 : 0)).addingTimeInterval(Self.margin)
        if wish.tries > 5 { paused = true }
    }

    mutating func wake() {
        if let now { wishes.insert(now, at: 0) }
        now = nil
        paused = !wishes.isEmpty
        if wishes.isEmpty { hold = nil }
    }
}
