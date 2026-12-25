import AppKit

final class Touch {
    private(set) var used = Date.distantPast
    private var held = false
    private var mission = false

    static var natural: Bool { UserDefaults.standard.object(forKey: "com.apple.swipescrolldirection") as? Bool ?? true }

    static var blockedSwipes: [String] {
        let keys = UserDefaults(suiteName: "com.apple.symbolichotkeys")?.dictionary(forKey: "AppleSymbolicHotKeys") ?? [:]
        return [("79", "left"), ("81", "right"), ("32", "up"), ("33", "down")].filter { (keys[$0.0] as? [String: Any])?["enabled"] as? Bool == false }.map(\.1)
    }

    private var spot: CGPoint { CGEvent(source: nil)?.location ?? .zero }
    private var area: CGRect { CGDisplayBounds(CGMainDisplayID()) }

    func perform(_ act: Act) -> (Double, Double)? {
        guard Hands.allowed else { return nil }
        if act != .press(false) { used = Date() }
        switch act {
        case .move(let x, let y):
            go(CGPoint(x: area.minX + x * (area.width - 1), y: area.minY + y * (area.height - 1)))
            return share
        case .slide(let x, let y):
            let from = spot
            go(CGPoint(x: min(max(from.x + x, area.minX), area.maxX - 1), y: min(max(from.y + y, area.minY), area.maxY - 1)))
            return share
        case .press(let down):
            guard down != held else { return nil }
            held = down
            mouse(down ? .leftMouseDown : .leftMouseUp, spot, 1)
        case .click(let right, let count):
            mission = false
            let place = spot
            mouse(right ? .rightMouseDown : .leftMouseDown, place, count)
            mouse(right ? .rightMouseUp : .leftMouseUp, place, count)
        case .scroll(let x, let y):
            CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: Int32(y), wheel2: Int32(x), wheel3: 0)?.post(tap: .cghidEventTap)
        case .swipe(let way):
            let up = way == "up" || (way == "down" && mission)
            mission = way == "up" ? !mission : false
            arrow(way == "left" ? 123 : way == "right" ? 124 : up ? 126 : 125)
        case .type(let text, let enter):
            put(text)
            if enter { DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { Hands.press((code: 36, command: false, control: false, option: false, shift: false)) } }
        case .key(let keys):
            if let stroke = Command(say: "", keys: keys).stroke { Hands.press(stroke) }
        }
        return nil
    }

    private var share: (Double, Double) {
        let now = spot
        return ((now.x - area.minX) / area.width, (now.y - area.minY) / area.height)
    }

    private func go(_ to: CGPoint) {
        mouse(held ? .leftMouseDragged : .mouseMoved, to, held ? 1 : 0)
    }

    private func mouse(_ type: CGEventType, _ place: CGPoint, _ count: Int) {
        let right = type == .rightMouseDown || type == .rightMouseUp
        let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: place, mouseButton: right ? .right : .left)
        event?.flags = []
        event?.setIntegerValueField(.mouseEventClickState, value: Int64(count))
        event?.post(tap: .cghidEventTap)
    }

    private func arrow(_ code: UInt16) {
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)
            event?.flags = [.maskControl, .maskSecondaryFn, .maskNumericPad]
            event?.post(tap: .cghidEventTap)
        }
    }

    private func put(_ text: String) {
        guard text.count > 24 || text.contains(where: \.isNewline) else { return Hands.write(text) }
        let board = NSPasteboard.general
        let old = (board.pasteboardItems ?? []).map { item in
            let copy = NSPasteboardItem()
            for type in item.types { if let data = item.data(forType: type) { copy.setData(data, forType: type) } }
            return copy
        }
        board.clearContents()
        board.setString(text, forType: .string)
        board.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        let mine = board.changeCount
        Hands.press((code: 9, command: true, control: false, option: false, shift: false))
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
            guard board.changeCount == mine else { return }
            board.clearContents()
            board.writeObjects(old)
        }
    }
}
