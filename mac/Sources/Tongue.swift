import Foundation

/// The two languages of Kavra. The one on the screen is chosen on this Mac, the one in Telegram by the person there.
enum Tongue: String, CaseIterable {
    case auto, en, tr

    static var app = Tongue(rawValue: UserDefaults.standard.string(forKey: "language") ?? "") ?? .auto {
        didSet { UserDefaults.standard.set(app.rawValue, forKey: "language") }
    }
    /// Empty until the person has said something in Telegram.
    static var phone = Tongue.auto

    private static let system = Locale.preferredLanguages.first?.hasPrefix("tr") ?? false
    private static let mark = "kavra.phone"

    static var phoneTurkish: Bool { phone == .auto ? screenTurkish : phone == .tr }
    private static var screenTurkish: Bool { app == .auto ? system : app == .tr }
    fileprivate static var now: Bool { Thread.current.threadDictionary[mark] == nil ? screenTurkish : phoneTurkish }

    /// Words that the screen and the phone share are said in the language of the phone in here.
    static func toPhone<T>(_ say: () -> T) -> T {
        let words = Thread.current.threadDictionary
        guard words[mark] == nil else { return say() }
        words[mark] = true
        defer { words.removeObject(forKey: mark) }
        return say()
    }

    var title: String {
        switch self {
        case .auto: return L("As in macOS", "macOS gibi")
        case .en: return "English"
        case .tr: return "Türkçe"
        }
    }
}

var turkish: Bool { Tongue.now }

func L(_ english: String, _ local: String) -> String { turkish ? local : english }

/// For the phone.
func P(_ english: String, _ local: String) -> String { Tongue.phoneTurkish ? local : english }
