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
        store.measureCrowd = { [weak self] in self?.crowd() }
        for name in [NSWorkspace.didActivateApplicationNotification, NSWorkspace.activeSpaceDidChangeNotification] {
            NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(crowdSoon), name: name, object: nil)
        }
        Timer.scheduledTimer(withTimeInterval: 5, repeats: true) { [weak self] _ in self?.crowd() }.tolerance = 2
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
        if store.hasClaude {
            let door = NSMenuItem(title: L("Answer Claude Code from the notch", "Claude Code'a çentikten cevap ver"), action: #selector(toggleDoor), keyEquivalent: "")
            door.target = self
            door.state = store.doorOn ? .on : .off
            menu.addItem(door)
        }
        let lips = NSMenuItem(title: L("Answer with my lips (uses the camera)", "Dudakla cevapla (kamera açılır)"), action: #selector(toggleLips), keyEquivalent: "")
        lips.target = self
        lips.state = store.lipsOn ? .on : .off
        menu.addItem(lips)
        let commands = NSMenuItem(title: L("Control the Mac with lips and whispers (right ⌥)", "Mac'i dudak ve fısıltıyla yönet (sağ ⌥)"), action: #selector(toggleCommands), keyEquivalent: "")
        commands.target = self
        commands.state = store.commandsOn ? .on : .off
        menu.addItem(commands)
        let model = NSMenuItem(title: L("Use the strongest model (slower)", "En güçlü modeli kullan (daha yavaş)"), action: #selector(toggleModel), keyEquivalent: "")
        model.target = self
        model.state = store.strongest ? .on : .off
        menu.addItem(model)
        let cursor = NSMenuItem(title: L("Count Cursor tokens", "Cursor token'larını say"), action: #selector(toggleCursor), keyEquivalent: "")
        cursor.target = self
        cursor.state = store.cursorOn ? .on : .off
        menu.addItem(cursor)
        let limits = NSMenuItem(title: L("Show what is left of my AI limits in the notch", "Kalan AI limitlerini çentikte göster"), action: #selector(toggleLimits), keyEquivalent: "")
        limits.target = self
        limits.state = store.limitsOn ? .on : .off
        menu.addItem(limits)
        if store.hasAntigravity {
            let quota = NSMenuItem(title: L("Antigravity limit too (adds a small helper to Antigravity)", "Antigravity limitini de göster (Antigravity'ye küçük bir yardımcı ekler)"), action: #selector(toggleQuota), keyEquivalent: "")
            quota.target = self
            quota.state = store.quotaOn ? .on : .off
            menu.addItem(quota)
        }
        let market = NSMenuItem(title: L("Show prices", "Piyasayı göster"), action: #selector(toggleMarket), keyEquivalent: "")
        market.target = self
        market.state = store.marketOn ? .on : .off
        menu.addItem(market)
        let music = NSMenuItem(title: L("Show music", "Müziği göster"), action: #selector(toggleMusic), keyEquivalent: "")
        music.target = self
        music.state = store.musicOn ? .on : .off
        menu.addItem(music)
        menu.addItem(.separator())
        if store.remote.paired {
            let phone = NSMenuItem(title: L("Control from my phone", "Telefondan yönet"), action: #selector(togglePhone), keyEquivalent: "")
            phone.target = self
            phone.state = store.remote.active ? .on : .off
            menu.addItem(phone)
            let bright = NSMenuItem(title: L("Keep the screen on for my phone", "Telefon için ekran hep açık kalsın"), action: #selector(toggleBright), keyEquivalent: "")
            bright.target = self
            bright.state = store.bright ? .on : .off
            menu.addItem(bright)
            if store.live.state != .off {
                let dark = NSMenuItem(title: L("Stop showing my screen to the phone", "Ekranı telefona göstermeyi kes"), action: #selector(closeLive), keyEquivalent: "")
                dark.target = self
                menu.addItem(dark)
            }
        }
        let snow = NSMenuItem(title: L("Snow around New Year", "Yılbaşında kar yağsın"), action: #selector(toggleSeason), keyEquivalent: "")
        snow.target = self
        snow.state = store.season ? .on : .off
        menu.addItem(snow)
        let updates = NSMenuItem(title: L("Tell me about new versions", "Yeni sürüm çıkınca haber ver"), action: #selector(toggleUpdates), keyEquivalent: "")
        updates.target = self
        updates.state = store.updatesOn ? .on : .off
        menu.addItem(updates)
        let languages = NSMenu()
        for language in Tongue.allCases {
            let item = NSMenuItem(title: language.title, action: #selector(chooseLanguage), keyEquivalent: "")
            item.target = self
            item.representedObject = language.rawValue
            item.state = Tongue.app == language ? .on : .off
            languages.addItem(item)
        }
        let language = NSMenuItem(title: L("Language", "Dil"), action: nil, keyEquivalent: "")
        language.submenu = languages
        menu.addItem(language)
        for (title, action) in [
            (store.remote.paired ? L("Phone connection…", "Telefon bağlantısı…") : L("Connect my phone…", "Telefonu bağla…"), #selector(showPhone)),
            (L("Tap beside the trackpad…", "Trackpad'in yanına vurma…"), #selector(showKnocks)),
            (L("Edit commands…", "Komutları düzenle…"), #selector(editCommands)),
            (L("Edit price list…", "Piyasa listesini düzenle…"), #selector(editMarket)),
            (L("Teach quiz words again", "Soru kelimelerini yeniden öğret"), #selector(teachQuiz)),
            (L("Teach commands again", "Komutları yeniden öğret"), #selector(teachCommands)),
            (L("Show me around", "Turu tekrar göster"), #selector(showTour)),
            (L("Look for a new version", "Yeni sürüm var mı, bak"), #selector(lookForUpdate)),
        ] {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
            item.target = self
            menu.addItem(item)
        }
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(title: L("Quit Kavra", "Kavra'dan çık"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
    }

    @objc private func chooseLanguage(_ item: NSMenuItem) {
        (item.representedObject as? String).flatMap(Tongue.init).map(store.speak)
    }

    @objc private func toggleDoor() {
        store.toggleDoor()
    }

    @objc private func lookForUpdate() {
        store.lookForUpdate(asked: true)
    }

    @objc private func toggleSeason() {
        store.season.toggle()
    }

    @objc private func toggleUpdates() {
        store.updatesOn.toggle()
    }

    @objc private func showTour() {
        store.startTour()
    }

    @objc private func toggleLips() {
        store.toggleLips()
    }

    @objc private func toggleCommands() {
        store.toggleCommands()
    }

    @objc private func toggleModel() {
        store.strongest.toggle()
    }

    @objc private func toggleMarket() {
        store.toggleMarket()
    }

    @objc private func togglePhone() {
        store.remote.toggle()
    }

    @objc private func toggleBright() {
        store.bright.toggle()
    }

    @objc private func closeLive() {
        store.closeLive()
    }

    @objc private func showKnocks() {
        store.showKnocks()
    }

    @objc private func showPhone() {
        store.showPhone()
    }

    @objc private func toggleMusic() {
        store.toggleMusic()
    }

    @objc private func editMarket() {
        store.editMarket()
    }

    @objc private func toggleLimits() {
        store.limitsOn.toggle()
    }

    @objc private func toggleQuota() {
        store.toggleQuota()
    }

    @objc private func toggleCursor() {
        store.toggleCursor()
    }

    @objc private func editCommands() {
        store.editCommands()
    }

    @objc private func teachQuiz() {
        store.trainQuiz()
    }

    @objc private func teachCommands() {
        store.trainCommands(all: true)
    }
}
