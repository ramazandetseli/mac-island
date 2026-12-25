import AppKit
import ApplicationServices

final class Eyes {
    private(set) var scene = Scene(app: "", window: "", items: [], apps: [])
    private(set) var pid: pid_t = 0
    private(set) var bundle = ""
    private var elements: [AXUIElement] = []
    private var places: [String: URL] = [:]

    private static let pressable = [
        "AXButton", "AXLink", "AXCheckBox", "AXRadioButton", "AXPopUpButton", "AXMenuButton", "AXTextField",
        "AXTextArea", "AXComboBox", "AXSearchField", "AXTab", "AXCell", "AXDisclosureTriangle",
    ]

    private static let fields = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"]

    func look() -> Bool {
        guard let app = NSWorkspace.shared.frontmostApplication else { return false }
        let id = (app.bundleIdentifier ?? "").lowercased()
        if ["password", "bitwarden", "keychain", "lastpass", "keepass", "dashlane", "authenticator"].contains(where: id.contains) { return false }
        pid = app.processIdentifier
        bundle = app.bundleIdentifier ?? ""
        elements = []
        let root = AXUIElementCreateApplication(pid)
        AXUIElementSetMessagingTimeout(root, 0.5)
        AXUIElementSetAttributeValue(root, "AXManualAccessibility" as CFString, kCFBooleanTrue)

        var items: [Item] = []
        let window = element(root, "AXFocusedWindow") ?? element(root, "AXMainWindow")
        var queue = window.map { [$0] } ?? []
        var next = 0
        var reading = 0
        let limit = Date().addingTimeInterval(3)
        while next < queue.count, next < 3000, items.count < 160, Date() < limit {
            let current = queue[next]
            next += 1
            let role = text(current, "AXRole") ?? ""
            if text(current, "AXSubrole") == "AXSecureTextField" { continue }
            if let children = value(current, "AXChildren") as? [AXUIElement] { queue.append(contentsOf: children.prefix(200)) }
            let press = Self.pressable.contains(role)
            guard press || (role == "AXStaticText" && reading < 50) else { continue }
            let title = title(of: current, role: role)
            if role == "AXCell" && title.isEmpty { continue }
            if !press {
                if title.count < 3 { continue }
                reading += 1
            }
            items.append(Item(role: String(role.dropFirst(2)).lowercased(), title: title, name: Self.fields.contains(role) ? label(of: current) : title))
            elements.append(current)
        }
        if places.isEmpty { findApps() }
        scene = Scene(
            app: app.localizedName ?? "",
            window: String((window.flatMap { text($0, "AXTitle") } ?? "").prefix(120)),
            items: items,
            apps: places.keys.sorted()
        )
        return true
    }

    func run(_ option: Option, while wanted: () -> Bool) -> Bool {
        var expected = pid
        for step in option.steps {
            guard wanted() else { return false }
            let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
            guard front == expected else { return false }
            switch step.do {
            case "open":
                guard let url = places[step.value] else { return false }
                NSWorkspace.shared.openApplication(at: url, configuration: NSWorkspace.OpenConfiguration())
                Thread.sleep(forTimeInterval: 1.6)
                expected = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
            case "url":
                guard let url = URL(string: step.value) else { return false }
                NSWorkspace.shared.open(url)
                Thread.sleep(forTimeInterval: 2.2)
                expected = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
            case "click":
                guard let index = Int(step.value), elements.indices.contains(index) else { return false }
                let target = elements[index]
                let field = ["textfield", "textarea", "combobox", "searchfield"].contains(scene.items[index].role)
                guard field || title(of: target, role: text(target, "AXRole") ?? "") == scene.items[index].title else { return false }
                let focused = AXUIElementSetAttributeValue(target, "AXFocused" as CFString, kCFBooleanTrue) == .success
                let pressed = field ? focused : AXUIElementPerformAction(target, "AXPress" as CFString) == .success
                guard pressed else { return false }
                Thread.sleep(forTimeInterval: 0.6)
            case "type":
                let whole = AXUIElementCreateSystemWide()
                if let field = element(whole, "AXFocusedUIElement"), text(field, "AXSubrole") == "AXSecureTextField" { return false }
                Hands.write(step.value)
                Thread.sleep(forTimeInterval: 0.4)
            case "key":
                guard let stroke = Command(say: "", keys: step.value).stroke else { return false }
                Hands.press(stroke)
                Thread.sleep(forTimeInterval: 0.6)
            default:
                return false
            }
        }
        return true
    }

    func locate(_ step: Step) -> Step? {
        guard step.do == "click" else { return step }
        guard let mark = Step.mark(step.value) else { return nil }
        let matches = scene.items.indices.filter { scene.items[$0].role == mark.role && scene.items[$0].name == mark.name }
        return matches.count == 1 ? Step(do: "click", value: "\(matches[0])") : nil
    }

    func marked(_ steps: [Step]) -> [Step] {
        steps.map { step in
            guard step.do == "click", let index = Int(step.value), scene.items.indices.contains(index) else { return step }
            return Step(do: "click", value: scene.items[index].role + "|" + scene.items[index].name)
        }
    }

    private func findApps() {
        let home = FileManager.default.homeDirectoryForCurrentUser.path
        for folder in ["/System/Applications", "/System/Applications/Utilities", "/Applications", home + "/Applications"] {
            for name in (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? [] where name.hasSuffix(".app") {
                places[String(name.dropLast(4))] = URL(fileURLWithPath: folder + "/" + name)
            }
        }
        places["Safari"] = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Safari")
        places["Finder"] = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.finder")
        places["Kavra"] = nil
    }

    private func label(of element: AXUIElement) -> String {
        let name = text(element, "AXTitle") ?? text(element, "AXDescription") ?? text(element, "AXPlaceholderValue") ?? text(element, "AXHelp") ?? ""
        return String(name.split(whereSeparator: \.isWhitespace).joined(separator: " ").prefix(100))
    }

    private func title(of element: AXUIElement, role: String) -> String {
        let name = label(of: element)
        let content = text(element, "AXValue") ?? ""
        let raw: String
        switch role {
        case "AXTextArea": raw = name + " " + content.suffix(700)
        case "AXTextField", "AXComboBox", "AXSearchField", "AXStaticText": raw = name + " " + content.prefix(160)
        default: raw = name.isEmpty ? String(content.prefix(80)) : String(name.prefix(100))
        }
        return raw.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var result: CFTypeRef?
        return AXUIElementCopyAttributeValue(element, name as CFString, &result) == .success ? result : nil
    }

    private func text(_ element: AXUIElement, _ name: String) -> String? {
        guard let found = value(element, name) as? String, !found.isEmpty else { return nil }
        return found
    }

    private func element(_ parent: AXUIElement, _ name: String) -> AXUIElement? {
        guard let found = value(parent, name), CFGetTypeID(found) == AXUIElementGetTypeID() else { return nil }
        return (found as! AXUIElement)
    }
}
