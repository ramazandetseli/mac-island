import AppKit
import ApplicationServices

enum Hands {
    static var allowed: Bool { AXIsProcessTrusted() }

    static func askPermission() {
        _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
    }

    static var inTool: Bool {
        let id = NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? ""
        return Command.groups["code"]?.contains { id.hasPrefix($0) } ?? false
    }

    static func perform(_ command: Command) -> Bool {
        if let text = command.type {
            write(text)
            guard command.enter == true else { return true }
            guard inTool else { return false }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { if inTool { press(36, []) } }
        } else if let stroke = command.stroke {
            if stroke.code == 36, !inTool { return false }
            press(stroke)
        }
        return true
    }

    static func press(_ stroke: (code: UInt16, command: Bool, control: Bool, option: Bool, shift: Bool)) {
        var flags: CGEventFlags = []
        if stroke.command { flags.insert(.maskCommand) }
        if stroke.control { flags.insert(.maskControl) }
        if stroke.option { flags.insert(.maskAlternate) }
        if stroke.shift { flags.insert(.maskShift) }
        press(stroke.code, flags)
    }

    static func write(_ text: String) {
        var rest = Substring(text.split(whereSeparator: \.isNewline).joined(separator: " "))
        while !rest.isEmpty {
            let units = Array(rest.prefix(8).utf16)
            rest = rest.dropFirst(8)
            for down in [true, false] {
                let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)
                event?.flags = []
                event?.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
                event?.post(tap: .cghidEventTap)
            }
        }
    }

    static func media(_ key: Int) {
        for down in [true, false] {
            let state = down ? 0xA : 0xB
            NSEvent.otherEvent(with: .systemDefined, location: .zero, modifierFlags: NSEvent.ModifierFlags(rawValue: UInt(state << 8)), timestamp: 0, windowNumber: 0,
                               context: nil, subtype: 8, data1: key << 16 | state << 8, data2: -1)?.cgEvent?.post(tap: .cghidEventTap)
        }
    }

    private static func press(_ code: UInt16, _ flags: CGEventFlags) {
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
            event?.flags = flags
            event?.post(tap: .cghidEventTap)
        }
    }
}

final class OptionKey {
    var tapped: () -> Void = {}
    var held: () -> Void = {}
    var released: () -> Void = {}
    private var monitor: Any?
    private var press = 0
    private var pressed = false
    private var holding = false

    func start() {
        stop()
        monitor = NSEvent.addGlobalMonitorForEvents(matching: [.flagsChanged, .keyDown]) { [weak self] event in
            self?.see(event)
        }
    }

    func stop() {
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
        pressed = false
        holding = false
    }

    private func see(_ event: NSEvent) {
        guard event.type == .flagsChanged, event.keyCode == 61 else {
            if !holding { pressed = false }
            return
        }
        if event.modifierFlags.contains(.option) {
            press += 1
            pressed = true
            let current = press
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                guard self.pressed, self.press == current else { return }
                self.holding = true
                self.held()
            }
        } else {
            if holding { released() } else if pressed { tapped() }
            pressed = false
            holding = false
        }
    }
}
