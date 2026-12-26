import AppKit
import ApplicationServices

/// The menus on the left and the icons on the right need the room beside the notch too.
enum Crowd {
    /// Whether a menu or an icon stands within `reach` of the notch. All places are measured from the top left corner of the main screen.
    static func near(notch: ClosedRange<CGFloat>, reach: CGFloat) -> Bool {
        let wide = (notch.lowerBound - reach)...(notch.upperBound + reach)
        return (menus() + icons()).contains { $0.maxX > wide.lowerBound && $0.minX < wide.upperBound }
    }

    static func icons() -> [CGRect] {
        let own = getpid()
        let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
        return all.compactMap { window in
            guard window[kCGWindowLayer as String] as? Int == Int(CGWindowLevelForKey(.statusWindow)), window[kCGWindowOwnerPID as String] as? Int32 != own,
                  let bounds = window[kCGWindowBounds as String] as? NSDictionary, let place = CGRect(dictionaryRepresentation: bounds), place.minY < 10, place.height < 60, place.width < 400 else { return nil }
            return place
        }
    }

    static func menus() -> [CGRect] {
        guard AXIsProcessTrusted(), let app = NSWorkspace.shared.menuBarOwningApplication else { return [] }
        let root = AXUIElementCreateApplication(app.processIdentifier)
        AXUIElementSetMessagingTimeout(root, 0.3)
        func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
            var found: CFTypeRef?
            return AXUIElementCopyAttributeValue(element, name as CFString, &found) == .success ? found : nil
        }
        guard let bar = value(root, "AXMenuBar"), CFGetTypeID(bar) == AXUIElementGetTypeID(), let items = value(bar as! AXUIElement, "AXChildren") as? [AXUIElement] else { return [] }
        return items.compactMap { item in
            guard let spot = value(item, "AXPosition"), let measure = value(item, "AXSize"), CFGetTypeID(spot) == AXValueGetTypeID(), CFGetTypeID(measure) == AXValueGetTypeID() else { return nil }
            var place = CGRect.zero
            AXValueGetValue(spot as! AXValue, .cgPoint, &place.origin)
            AXValueGetValue(measure as! AXValue, .cgSize, &place.size)
            return place.width > 1 ? place : nil
        }
    }
}
