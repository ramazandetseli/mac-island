import SwiftUI

/// Counts this Mac once a day, and takes ideas and bug reports to whoever builds Kavra.
enum Alive {
    private static let last = "counted"

    /// What to send, or nothing when today is counted already. Only whether it is the first time this week and this month, no name and no number.
    static func count(last: String, now: Date, version: String) -> [String: Any]? {
        var calendar = Calendar(identifier: .iso8601)
        calendar.timeZone = TimeZone(identifier: "UTC")!
        // A clock that was wrong once must not silence it for years.
        let before = day(last).flatMap { $0 <= now ? $0 : nil }
        if let before, calendar.isDate(before, inSameDayAs: now) { return nil }
        func same(_ part: Calendar.Component) -> Bool { before.map { calendar.isDate($0, equalTo: now, toGranularity: part) } ?? false }
        return ["os": "mac", "version": version, "week": !same(.weekOfYear), "month": !same(.month), "first": before == nil]
    }

    private static func form() -> DateFormatter {
        let form = DateFormatter()
        form.locale = Locale(identifier: "en_US_POSIX")
        form.timeZone = TimeZone(identifier: "UTC")
        form.dateFormat = "yyyy-MM-dd"
        return form
    }

    static func day(_ text: String) -> Date? { form().date(from: text) }

    static func count() {
        // The machines that build and try Kavra are nobody.
        let own = UserDefaults.standard.string(forKey: "relay") != nil
        guard ProcessInfo.processInfo.environment["CI"] == nil || own, let body = count(last: UserDefaults.standard.string(forKey: last) ?? "", now: Date(), version: Updater.version) else { return }
        let today = form().string(from: Date())
        post("alive", body) { if $0 { UserDefaults.standard.set(today, forKey: last) } }
    }

    static func write(bug: Bool, text: String, contact: String, done: @escaping (Bool) -> Void) {
        post("word", ["kind": bug ? "bug" : "idea", "text": text, "contact": contact, "os": "mac", "version": Updater.version], done)
    }

    private static func post(_ door: String, _ body: [String: Any], _ done: @escaping (Bool) -> Void) {
        guard let home = Relay.home, let url = URL(string: home + "/" + door), let data = try? JSONSerialization.data(withJSONObject: body) else { return done(false) }
        var request = URLRequest(url: url, timeoutInterval: 20)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = data
        URLSession(configuration: .ephemeral).dataTask(with: request) { _, answer, _ in
            DispatchQueue.main.async { done((answer as? HTTPURLResponse)?.statusCode == 200) }
        }.resume()
    }

    /// For the check: the same days as in windows/core/src/alive.rs.
    static var trial: String {
        func said(_ last: String, _ today: String) -> String {
            guard let now = day(today)?.addingTimeInterval(3600), let body = count(last: last, now: now, version: "1.2.3") else { return "none" }
            return ["week", "month", "first"].map { body[$0] as? Bool == true ? "1" : "0" }.joined()
        }
        return [said("", "2026-12-26"), said("2026-12-26", "2026-12-26"), said("2026-12-26", "2026-12-27"), said("2026-12-27", "2026-12-28"), said("2026-12-31", "2027-01-01"), said("2099-01-01", "2026-12-26")].joined(separator: " ")
    }
}

/// Ideas and bug reports.
struct WordPage: View {
    @ObservedObject var store: Store
    @State private var bug = false
    @State private var text = ""
    @State private var contact = ""
    @State private var sending = false
    @State private var note = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("It goes straight to the person who builds Kavra, with your Kavra version and that it is a Mac. Nothing else goes along.", "Doğrudan Kavra'yı geliştirene gider. Yanında sadece Kavra sürümün ve Mac olduğu gider."))
                .font(.system(size: 12)).foregroundStyle(Color.dim).fixedSize(horizontal: false, vertical: true)
            Pick(all: [(L("An idea", "Öneri"), !bug, { bug = false }), (L("A bug", "Hata"), bug, { bug = true })])
            field(bug ? L("What happened, and what did you do before?", "Ne oldu, öncesinde ne yapmıştın?") : L("What would make Kavra better?", "Kavra'da ne olsa güzel olur?"), $text, lines: 6...10)
            field(L("Telegram name or mail, if you want an answer", "Cevap istersen Telegram adın ya da e-postan"), $contact, lines: 1...1)
            HStack(spacing: 12) {
                Button(L("Send", "Gönder")) {
                    sending = true
                    note = L("Sending…", "Gönderiyorum…")
                    Alive.write(bug: bug, text: String(text.prefix(2000)), contact: String(contact.prefix(100))) { good in
                        sending = false
                        note = good ? L("Thank you, it has arrived.", "Teşekkürler, ulaştı.") : L("That did not go through. Is there internet?", "Gönderemedim. İnternet var mı?")
                        if good { text = "" }
                    }
                }
                .buttonStyle(Pill(strong: true))
                .disabled(sending || text.trimmingCharacters(in: .whitespacesAndNewlines).count < 3)
                Text(note).font(.system(size: 12)).foregroundStyle(Color.dim)
            }
        }
    }

    @ViewBuilder private func field(_ hint: String, _ value: Binding<String>, lines: ClosedRange<Int>) -> some View {
        Group {
            // The check draws without a window, where a field cannot be drawn.
            if store.posing { Text(hint).foregroundStyle(Color.dim).frame(maxWidth: .infinity, minHeight: CGFloat(lines.lowerBound) * 16, alignment: .topLeading) } else {
                TextField(hint, text: value, axis: .vertical).textFieldStyle(.plain).lineLimit(lines).foregroundStyle(Color.light)
            }
        }
        .font(.system(size: 13))
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .background(RoundedRectangle(cornerRadius: 9).fill(Color.light.opacity(0.07)))
    }
}
