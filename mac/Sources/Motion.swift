import AppKit
import IOKit
import IOKit.hid
import SwiftUI
import UniformTypeIdentifiers

final class Motion {
    var felt: (Knocker.Sound, Double) -> Void = { _, _ in }
    var rested: (Bool) -> Void = { _ in }
    private(set) var works = true
    private var thread: Thread?
    private var loop: CFRunLoop?
    private var knocker = Knocker()
    private var heard = 0
    private let buffer = UnsafeMutablePointer<UInt8>.allocate(capacity: 64)

    func start() {
        guard thread == nil else { return }
        let fresh = Thread { [weak self] in self?.listen() }
        fresh.qualityOfService = .userInteractive
        thread = fresh
        fresh.start()
    }

    func stop() {
        thread?.cancel()
        thread = nil
        if let loop { CFRunLoopStop(loop) }
        loop = nil
    }

    private func listen() {
        let mine = Thread.current
        guard let service = Self.gyroscope(), let device = IOHIDDeviceCreate(kCFAllocatorDefault, service), IOHIDDeviceOpen(device, 0) == kIOReturnSuccess else {
            return DispatchQueue.main.async { if self.thread === mine { self.works = false } }
        }
        IOObjectRelease(service)
        loop = CFRunLoopGetCurrent()
        knocker = Knocker()
        DispatchQueue.main.async { self.rested(false) }
        IOHIDDeviceRegisterInputReportCallback(device, buffer, 64, { context, _, _, _, _, report, length in
            guard let context, length >= 18 else { return }
            Unmanaged<Motion>.fromOpaque(context).takeUnretainedValue().take(report)
        }, Unmanaged.passUnretained(self).toOpaque())
        IOHIDDeviceScheduleWithRunLoop(device, CFRunLoopGetCurrent(), CFRunLoopMode.defaultMode.rawValue)
        while !mine.isCancelled {
            heard = 0
            CFRunLoopRunInMode(.defaultMode, 2, false)
            if heard < 100, !mine.isCancelled { Self.wake(every: 2500) }
        }
        IOHIDDeviceUnscheduleFromRunLoop(device, CFRunLoopGetCurrent(), CFRunLoopMode.defaultMode.rawValue)
        IOHIDDeviceClose(device, 0)
    }

    private func take(_ report: UnsafePointer<UInt8>) {
        heard += 1
        func value(_ at: Int) -> Double {
            let bits = UInt32(report[at]) | UInt32(report[at + 1]) << 8 | UInt32(report[at + 2]) << 16 | UInt32(report[at + 3]) << 24
            return Double(Int32(bitPattern: bits)) / 65536
        }
        let time = ProcessInfo.processInfo.systemUptime
        let before = knocker.steady
        let sound = knocker.feel(value(6), value(10), value(14), at: time)
        let steady = knocker.steady
        if steady != before { DispatchQueue.main.async { self.rested(steady) } }
        guard let sound else { return }
        DispatchQueue.main.async { self.felt(sound, time) }
    }

    /// Only a MacBook with Apple's chip has this sensor.
    static let present: Bool = {
        guard let sensor = gyroscope() else { return false }
        IOObjectRelease(sensor)
        return true
    }()

    private static func gyroscope() -> io_service_t? {
        var list: io_iterator_t = 0
        guard IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("AppleSPUHIDDevice"), &list) == KERN_SUCCESS else { return nil }
        defer { IOObjectRelease(list) }
        while true {
            let item = IOIteratorNext(list)
            guard item != 0 else { return nil }
            if number(item, "PrimaryUsagePage") == 0xFF00, number(item, "PrimaryUsage") == 9 { return item }
            IOObjectRelease(item)
        }
    }

    private static func wake(every microseconds: Int32) {
        var list: io_iterator_t = 0
        guard IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("AppleSPUHIDDriver"), &list) == KERN_SUCCESS else { return }
        defer { IOObjectRelease(list) }
        while true {
            let item = IOIteratorNext(list)
            guard item != 0 else { return }
            defer { IOObjectRelease(item) }
            let up = IOOptionBits(kIORegistryIterateRecursively | kIORegistryIterateParents)
            let usage = IORegistryEntrySearchCFProperty(item, kIOServicePlane, "PrimaryUsage" as CFString, kCFAllocatorDefault, up) as? Int
            guard usage == nil || usage == 9 else { continue }
            for (name, value) in [("SensorPropertyReportingState", 1), ("SensorPropertyPowerState", 1), ("ReportInterval", microseconds)] {
                IORegistryEntrySetCFProperty(item, name as CFString, NSNumber(value: value))
            }
        }
    }

    private static func number(_ item: io_service_t, _ name: String) -> Int? {
        IORegistryEntryCreateCFProperty(item, name as CFString, kCFAllocatorDefault, 0)?.takeRetainedValue() as? Int
    }
}

struct KnockView: View {
    @ObservedObject var store: Store

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(L("Tap beside the trackpad", "Trackpad'in yanındaki boşluğa vur")).font(.system(size: 15, weight: .medium)).foregroundStyle(Color.light)
            HStack(alignment: .top, spacing: 14) {
                side(.left, L("Left side", "Sol boşluk"))
                side(.right, L("Right side", "Sağ boşluk"))
            }
            Text(note).font(.system(size: 12)).foregroundStyle(store.motion.works && store.steady ? Color.dim : Color.amber).lineLimit(2)
            Spacer(minLength: 0)
            HStack(spacing: 8) {
                Button(store.knocksOn ? L("Turn off", "Kapat, vuruşları dinleme") : L("Turn on", "Vuruşları aç")) { store.toggleKnocks() }.buttonStyle(Pill(strong: !store.knocksOn))
                Button(L("Close", "Tamam")) { store.closePilot() }.buttonStyle(Pill(strong: store.knocksOn))
            }
        }
        .padding(.horizontal, 22)
        .padding(.top, 14)
        .padding(.bottom, 20)
    }

    private var note: String {
        if !store.motion.works { return L("This Mac's motion sensor cannot be read, so taps do not work here.", "Bu Mac'in hareket sensörü okunamıyor, vuruşlar burada çalışmaz.") }
        if !store.steady { return L("The Mac is moving, so taps wait. They work again a few seconds after you put it on a table.", "Mac hareketli, vuruşlar bekliyor. Masaya koyunca birkaç saniyede yine çalışır.") }
        if let last = store.lastKnock { return L("Felt: \(last.count) on the \(last.side == .left ? "left" : "right")", "Algılandı: \(last.side == .left ? "solda" : "sağda") \(last.count) vuruş") }
        return L("While this panel is open, taps only light up here.", "Bu panel açıkken vuruşlar sadece burada yanar, iş yapmaz.")
    }

    @MainActor private func side(_ side: Knock.Side, _ title: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.system(size: 12)).foregroundStyle(Color.dim)
            ForEach(1...3, id: \.self) { count in
                let knock = Knock(side: side, count: count)
                Button { store.assign(knock) } label: {
                    HStack(spacing: 8) {
                        HStack(spacing: 3) { ForEach(0..<count, id: \.self) { _ in Circle().fill(Color.ice).frame(width: 5, height: 5) } }.frame(width: 23, alignment: .leading)
                        Text(store.deeds[knock.id].map(Deed.title) ?? L("Nothing", "Boş")).lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(store.deeds[knock.id] == nil ? Color.dim : Color.light)
                    .padding(.horizontal, 10)
                    .frame(height: 30)
                    .background(RoundedRectangle(cornerRadius: 9).fill(store.lastKnock == knock ? Color.ice.opacity(0.35) : Color.white.opacity(0.09)))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(title + " \(count)")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

@MainActor final class DeedMenu: NSObject {
    private var picked: String?

    static func ask(_ current: String?, commands: [String]) -> (chosen: Bool, deed: String?) {
        let target = DeedMenu()
        let menu = NSMenu()
        func add(_ title: String, _ value: String, to menu: NSMenu) {
            let item = NSMenuItem(title: title, action: #selector(choose(_:)), keyEquivalent: "")
            item.target = target
            item.representedObject = value
            item.state = value == (current ?? "none") ? .on : .off
            menu.addItem(item)
        }
        add(L("Nothing", "Boş"), "none", to: menu)
        menu.addItem(.separator())
        let own = commands.isEmpty ? [] : [(title: L("My commands", "Komutlarım"), deeds: commands.map { "say:" + $0 })]
        for group in Deed.groups + own {
            let item = NSMenuItem(title: group.title, action: nil, keyEquivalent: "")
            let list = NSMenu()
            for deed in group.deeds { add(Deed.title(deed), deed, to: list) }
            item.submenu = list
            menu.addItem(item)
        }
        menu.addItem(.separator())
        add(L("Open an app…", "Uygulama aç…"), "app", to: menu)
        menu.popUp(positioning: nil, at: NSEvent.mouseLocation, in: nil)
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        guard let picked = target.picked else { return (false, nil) }
        if picked == "app" {
            let panel = NSOpenPanel()
            panel.directoryURL = URL(fileURLWithPath: "/Applications")
            panel.allowedContentTypes = [.application]
            NSApplication.shared.activate(ignoringOtherApps: true)
            guard panel.runModal() == .OK, let url = panel.url else { return (false, nil) }
            return (true, "open:" + url.path)
        }
        return (true, picked == "none" ? nil : picked)
    }

    @objc private func choose(_ item: NSMenuItem) {
        picked = item.representedObject as? String
    }
}
