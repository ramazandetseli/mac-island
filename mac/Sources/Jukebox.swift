import AppKit

final class Jukebox: NSObject {
    var changed: (Song?) -> Void = { _ in }

    private var song: Song? {
        didSet { if song != oldValue { changed(song) } }
    }
    private let queue = DispatchQueue(label: "kavra.music", qos: .userInitiated)
    private var looking = false
    private var feed: Process?
    private var fed = false
    private var failures = 0

    var ready: Bool { song != nil || !running.isEmpty }

    var running: [Player] {
        Player.allCases.filter { !NSRunningApplication.runningApplications(withBundleIdentifier: $0.rawValue).isEmpty }
    }

    func watch(_ on: Bool) {
        guard on != (feed != nil) else { return }
        guard on else {
            let old = feed
            feed = nil
            fed = false
            old?.terminate()
            return
        }
        guard failures < 3 else { return }
        let process = Process()
        let pipe = Pipe()
        let born = Date()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = ["-l", "JavaScript", "-e", Feed.watch, "\(ProcessInfo.processInfo.processIdentifier)"]
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        var buffer = Data()
        pipe.fileHandleForReading.readabilityHandler = { handle in
            let data = handle.availableData
            guard !data.isEmpty else { return handle.readabilityHandler = nil }
            buffer += data
            guard let line = Feed.read(&buffer) else { return }
            DispatchQueue.main.async {
                guard self.feed === process, line.missing != true else { return }
                self.fed = true
                self.song = Song(line)
            }
        }
        process.terminationHandler = { _ in
            DispatchQueue.main.async {
                guard self.feed === process else { return }
                self.feed = nil
                self.failures = Date().timeIntervalSince(born) < 60 ? self.failures + 1 : 0
                if self.failures == 3 { self.fed = false }
                self.watch(true)
            }
        }
        guard (try? process.run()) != nil else { return }
        feed = process
    }

    func start() {
        for player in Player.allCases {
            DistributedNotificationCenter.default().addObserver(self, selector: #selector(heard(_:)), name: Notification.Name(player.channel), object: nil, suspensionBehavior: .deliverImmediately)
        }
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(someoneQuit), name: NSWorkspace.didTerminateApplicationNotification, object: nil)
    }

    func look() {
        let players = running
        guard !fed, song == nil, !looking, !players.isEmpty else { return }
        looking = true
        queue.async {
            let found = players.compactMap { player in Self.run(player.question).flatMap { Song(player: player, answer: $0) } }
            DispatchQueue.main.async {
                self.looking = false
                if self.song == nil { self.song = found.first { $0.playing } ?? found.first }
            }
        }
    }

    func press(_ move: Song.Move, done: @escaping (Bool) -> Void) {
        if fed {
            if Hands.allowed {
                Hands.media(move.key)
                return done(true)
            }
            let before = song
            queue.async { _ = Self.run(Feed.press(move), language: "JavaScript") }
            return DispatchQueue.main.asyncAfter(deadline: .now() + 4) { done(self.song != before) }
        }
        guard let player = song?.player ?? running.first, song == nil || song?.player != nil else { return done(false) }
        guard running.contains(player) else {
            song = nil
            return done(false)
        }
        queue.async {
            let worked = Self.run(player.tell(move.words)) != nil
            DispatchQueue.main.async { done(worked) }
        }
    }

    @objc private func heard(_ note: Notification) {
        guard !fed, let player = Player.allCases.first(where: { $0.channel == note.name.rawValue }) else { return }
        song = Song.newest(Song(player: player, info: note.userInfo ?? [:]), from: player, over: song)
    }

    @objc private func someoneQuit() {
        if !fed, let player = song?.player, !running.contains(player) { song = nil }
    }

    private static func run(_ script: String, language: String = "AppleScript") -> String? {
        let process = Process()
        let pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
        process.arguments = ["-l", language, "-e", script]
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return nil }
        DispatchQueue.global().asyncAfter(deadline: .now() + 60) { if process.isRunning { process.terminate() } }
        let text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        return process.terminationStatus == 0 ? text.trimmingCharacters(in: .newlines) : nil
    }
}
