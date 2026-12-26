import AppKit
import SwiftUI

@main
enum Main {
    @MainActor static let delegate = AppDelegate()

    @MainActor static func main() {
        if CommandLine.arguments.contains(CursorHook.flag) {
            return CursorHook.record(to: FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(LogReader.cursorLog))
        }
        if CommandLine.arguments.contains(Quota.flag) {
            return Quota.watch(to: Store.quotaFile)
        }
        if CommandLine.arguments.contains(Danger.flag), let file = CommandLine.arguments.last {
            print(Danger.check(file))
            return
        }
        if CommandLine.arguments.contains(Guard.flag) {
            return FileHandle.standardOutput.write(Guard.answer(to: FileHandle.standardInput.readDataToEndOfFile()))
        }
        if CommandLine.arguments.contains(Door.flag) {
            return FileHandle.standardOutput.write(Door.wait(FileHandle.standardInput.readDataToEndOfFile()))
        }
        if CommandLine.arguments.contains(Gate.flag), let place = CommandLine.arguments.last {
            let input = FileHandle.standardInput.readDataToEndOfFile()
            return FileHandle.standardOutput.write(Gate.wait(in: URL(fileURLWithPath: place), input: input))
        }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.delegate = delegate
        app.run()
    }
}

final class Panel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect {
        frameRect
    }
}

final class Host: NSHostingView<RootView> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

final class Box: NSView {
    private let store: Store

    init(store: Store) {
        self.store = store
        super.init(frame: .zero)
        let host = Host(rootView: RootView(store: store))
        host.sizingOptions = []
        host.safeAreaRegions = []
        host.autoresizingMask = [.width, .height]
        host.frame = bounds
        addSubview(host)
        registerForDraggedTypes([.fileURL, .string, .png, .tiff])
    }

    required init?(coder: NSCoder) { nil }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways], owner: self, userInfo: nil))
    }

    override func mouseEntered(with event: NSEvent) {
        store.hover()
    }

    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
        guard sender.draggingSource == nil else { return [] }
        let types = sender.draggingPasteboard.types ?? []
        store.dragIn(files: types.contains(.fileURL) || (!types.contains(.string) && (types.contains(.png) || types.contains(.tiff))))
        return .copy
    }

    override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation {
        guard sender.draggingSource == nil else { return [] }
        store.aim(shelf: convert(sender.draggingLocation, from: nil).x > bounds.midX + HoleView.shelfEdge)
        return .copy
    }

    override func draggingExited(_ sender: NSDraggingInfo?) {
        if sender?.draggingSource == nil { store.dragOut() }
    }

    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        let board = sender.draggingPasteboard
        let files = board.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? []
        let text = files.isEmpty ? board.string(forType: .string) : nil
        var image: Data?
        if files.isEmpty, text == nil, let data = board.data(forType: .png) ?? board.data(forType: .tiff) {
            image = NSBitmapImageRep(data: data)?.representation(using: .png, properties: [:])
        }
        guard !files.isEmpty || text != nil || image != nil else {
            store.dragOut()
            return false
        }
        if store.overShelf {
            store.keep(files, image: image)
        } else {
            store.swallow(text: text, files: files, image: image)
        }
        return true
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private let store = Store()
    private var panel: Panel?
    private var status: NSStatusItem?
    private let settings = SettingsWindow()

    func applicationDidFinishLaunching(_ notification: Notification) {
        if let folder = Check.folder(after: Check.flag) {
            measure()
            Check.run(store, screen: screen, to: folder)
            exit(0)
        }
        if let folder = Check.folder(after: Check.demo) {
            Check.play(store, to: folder)
            exit(0)
        }
        let panel = Panel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.level = NSWindow.Level(rawValue: NSWindow.Level.mainMenu.rawValue + 3)
        panel.collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]
        panel.contentView = Box(store: store)
        self.panel = panel

        store.resize = { [weak self] size in self?.place(size) }
        store.mouseInside = { [weak self] in self.map { $0.mouse(in: $0.store.room, margin: 10) } ?? false }
        store.mouseOnNotch = { [weak self] in self.map { $0.mouse(in: $0.store.size, margin: 0) } ?? false }

        NotificationCenter.default.addObserver(self, selector: #selector(measure), name: NSApplication.didChangeScreenParametersNotification, object: nil)
        measure()
        panel.orderFrontRegardless()
        store.showSettings = { [weak self] in self.map { $0.settings.show($0.store) } }
        store.measureCrowd = { [weak self] in self?.crowd() }
        for name in [NSWorkspace.didActivateApplicationNotification, NSWorkspace.activeSpaceDidChangeNotification] {
            NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(crowdSoon), name: name, object: nil)
        }
        Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in self?.crowd() }.tolerance = 2
        NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak self] _ in self?.store.woke() }
        crowdSoon()
        addEditing()
        addMenu()
        store.start()
        if let folder = Check.folder(after: Check.live) {
            Check.follow(store, panel: panel, to: folder)
            Check.shoot(to: folder)
            Check.hear(store, in: folder)
        }
    }

    private var screen: NSScreen? {
        NSScreen.screens.first { $0.safeAreaInsets.top > 0 } ?? NSScreen.main
    }

    /// The middle of the real notch, which can be half a point beside the middle of the screen.
    private var middle: CGFloat = 0

    @objc private func measure() {
        guard let screen else { return }
        middle = screen.frame.midX
        if screen.safeAreaInsets.top > 0, let left = screen.auxiliaryTopLeftArea, let right = screen.auxiliaryTopRightArea {
            store.notch = CGSize(width: screen.frame.width - left.width - right.width, height: screen.safeAreaInsets.top)
            middle = screen.frame.minX + left.width + store.notch.width / 2
        } else {
            store.notch = CGSize(width: 120, height: max(24, screen.frame.maxY - screen.visibleFrame.maxY))
        }
        place(store.size)
    }

    @objc private func crowdSoon() {
        for wait in [0.15, 0.8] { store.later(wait) { [weak self] in self?.crowd() } }
    }

    private var asking = false

    /// Steps back when the menus or the icons beside the clock reach the numbers, and comes back when they are gone.
    private func crowd() {
        guard let screen, screen == NSScreen.screens.first, store.mode == .closed, !store.badges.isEmpty || store.lively, !asking else { return }
        asking = true
        let notch = (middle - store.notch.width / 2)...(middle + store.notch.width / 2)
        let reach = store.wings + 4
        // Without the right to see the menus, a mouse in the bar beside the notch means that someone wants them.
        let spot = NSEvent.mouseLocation
        let wants = !AXIsProcessTrusted() && spot.y > screen.frame.maxY - store.notch.height && !notch.contains(spot.x)
        DispatchQueue.global(qos: .utility).async {
            let near = wants || Crowd.near(notch: notch, reach: reach)
            DispatchQueue.main.async {
                self.asking = false
                if near != self.store.crowded {
                    self.store.crowded = near
                    self.place(self.store.size)
                }
                if wants { self.store.later(0.6) { self.crowd() } }
            }
        }
    }

    private func place(_ size: CGSize) {
        guard let screen else { return }
        let size = store.mode == .closed ? store.room : size
        let glow: CGFloat = store.mode == .closed ? 6 : 24
        let left = (middle - size.width / 2 - glow).rounded(.down)
        let width = (middle - left) * 2
        let height = size.height + glow
        let frame = NSRect(x: left, y: screen.frame.maxY - height, width: width, height: height)
        panel?.setFrame(frame, display: true)
    }

    private func mouse(in size: CGSize, margin: CGFloat) -> Bool {
        guard let screen else { return false }
        let area = NSRect(x: middle - size.width / 2, y: screen.frame.maxY - size.height, width: size.width, height: size.height + 1)
        return area.insetBy(dx: -margin, dy: -margin).contains(NSEvent.mouseLocation)
    }

    private func addEditing() {
        let edit = NSMenu(title: "Edit")
        edit.addItem(NSMenuItem(title: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x"))
        edit.addItem(NSMenuItem(title: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c"))
        edit.addItem(NSMenuItem(title: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v"))
        edit.addItem(NSMenuItem(title: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a"))
        let item = NSMenuItem()
        item.submenu = edit
        let main = NSMenu()
        main.addItem(item)
        NSApplication.shared.mainMenu = main
    }

    private func addMenu() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.image = NSImage(systemSymbolName: "circle.circle", accessibilityDescription: "Kavra")
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        status = item
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        func add(_ title: String, _ action: Selector, _ key: String = "") {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
            item.target = self
            menu.addItem(item)
        }
        if let release = store.release, release.newer(than: Updater.version) {
            add(L("Update to \(release.version)…", "\(release.version) sürümüne güncelle…"), #selector(showNews))
            menu.addItem(.separator())
        }
        if store.live.state != .off { add(L("Stop showing my screen to the phone", "Ekranı telefona göstermeyi kes"), #selector(closeLive)) }
        if !store.remote.paired { add(L("Connect my phone…", "Telefonumu bağla…"), #selector(showPhone)) }
        add(L("Settings…", "Ayarlar…"), #selector(showSettings), ",")
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(title: L("Quit Kavra", "Kavra'dan çık"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
    }

    @objc private func showSettings() { store.showSettings() }
    @objc private func showNews() { store.showNews() }
    @objc private func closeLive() { store.closeLive() }
    @objc private func showPhone() { store.showPhone() }
}
