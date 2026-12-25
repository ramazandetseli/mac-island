import AppKit
import SwiftUI

enum Mode {
    case closed, peek, home, quiz, hole, train, listen, pilot, phone, knock, door, tour
}

enum Peek: Equatable {
    case question(String)
    case finished(String, Int)
    case ready
    case broken
    case note(String)
}

let turkish = Locale.preferredLanguages.first?.hasPrefix("tr") ?? false

func L(_ english: String, _ local: String) -> String {
    turkish ? local : english
}

final class Store: ObservableObject {
    @Published var mode = Mode.closed
    @Published var snapshot = Snapshot()
    @Published var notch = CGSize(width: 180, height: 32)
    @Published var peek: Peek?
    @Published var quiz: Quiz?
    @Published var quizProject = ""
    @Published var picked: Int?
    @Published var asking = false
    @Published var working = false
    @Published var notice: String?
    @Published var swallowed: Date?
    @Published var choices: [Choice] = []
    @Published var converting = false
    @Published var page = 0
    @Published var stage = ""
    @Published var studying = false
    @Published var marketOn = UserDefaults.standard.bool(forKey: "marketOn") {
        didSet { UserDefaults.standard.set(marketOn, forKey: "marketOn") }
    }
    @Published var quotes: [Quote] = []
    @Published var quoteFailed = false
    private var quoted: Date?
    private var assets: [Asset] = []
    private var fetching = false
    private var chapters: [String] = []
    private var chapter = 0
    private var waitingQuizzes: [Quiz] = []
    private var asked: [String] = []
    private var lesson = 0
    var marketFile: URL { folder.appendingPathComponent("market.json") }
    var shown: [Choice] { Array(choices.dropFirst(page * 3).prefix(3)) }
    @Published var outcome: String?
    @Published var song: Song?
    @Published var musicOn = UserDefaults.standard.object(forKey: "musicOn") as? Bool ?? true {
        didSet { UserDefaults.standard.set(musicOn, forKey: "musicOn") }
    }
    let jukebox = Jukebox()
    let remote: Remote
    let touch = Touch()
    let snap = Snap()
    let scribe = Scribe()
    let motion = Motion()
    private var rhythm = Rhythm()
    @Published var lastKnock: Knock?
    @Published var steady = false
    @Published var asks: [Ask] = []
    @Published var doorPage = 0
    @Published var ticks: Set<Int> = []
    @Published var sure = false
    @Published var doorOn = UserDefaults.standard.bool(forKey: "door") {
        didSet { UserDefaults.standard.set(doorOn, forKey: "door") }
    }
    var replies: [String: String] = [:]
    var doorShown = Date.distantPast
    var doorTicking = false
    var doorWatch: DispatchSourceFileSystemObject?
    @Published var tour = TourView.Page.hello
    @Published var knocksOn = UserDefaults.standard.bool(forKey: "knocks") {
        didSet { UserDefaults.standard.set(knocksOn, forKey: "knocks") }
    }
    @Published var deeds = UserDefaults.standard.dictionary(forKey: "deeds") as? [String: String] ?? ["left2": "song:music pause", "right2": "space:right", "left3": "volume:0", "right3": "notch"] {
        didSet { UserDefaults.standard.set(deeds, forKey: "deeds") }
    }
    lazy var live = Live(camera: Film())
    @Published var watched = false
    var light: Process?
    @Published var bright = UserDefaults.standard.bool(forKey: "bright") {
        didSet {
            UserDefaults.standard.set(bright, forKey: "bright")
            stayAwake()
        }
    }
    @Published var phoneNote: String?
    @Published var phoneTick = 0
    var steered = false
    @Published var plan: Left?
    @Published var volume: Int?
    private var planned = Date.distantPast
    private var planSeen = Date.distantPast
    var planText: String? {
        plan.map { L("Left in ", "Kalan ") + $0.text() }
    }
    @Published var limitsOn = UserDefaults.standard.object(forKey: "limitsOn") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(limitsOn, forKey: "limitsOn")
            resize(size)
        }
    }
    @Published var quotaOn = UserDefaults.standard.bool(forKey: "quotaOn") {
        didSet { UserDefaults.standard.set(quotaOn, forKey: "quotaOn") }
    }
    @Published var quotas: [Left] = []
    static let quotaFile = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Kavra/antigravity-quota.json")
    let hasAntigravity = FileManager.default.fileExists(atPath: FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent(".gemini/antigravity").path)

    func lefts(of tool: Tool) -> [Left] {
        switch tool {
        case .claude: return plan.map { [$0] } ?? []
        case .codex: return snapshot.codex.map { [$0] } ?? []
        case .antigravity: return quotas
        default: return []
        }
    }

    var badges: [(tool: Tool, left: Int)] {
        guard limitsOn else { return [] }
        return [Tool.claude, .codex, .antigravity].compactMap { tool in
            lefts(of: tool).first?.least().map { (tool, $0) }
        }
    }
    private var awake: NSObjectProtocol?
    @Published var shelf: [URL] = (UserDefaults.standard.stringArray(forKey: "shelf") ?? []).map { URL(fileURLWithPath: $0) } {
        didSet { UserDefaults.standard.set(shelf.map(\.path), forKey: "shelf") }
    }
    @Published var canShelve = false
    @Published var overShelf = false
    @Published var minutes = 0
    @Published var slips = 0
    @Published var headOn = false
    @Published var headWanted = UserDefaults.standard.object(forKey: "headWanted") as? Bool ?? true {
        didSet { UserDefaults.standard.set(headWanted, forKey: "headWanted") }
    }
    private var focus: Focus?
    private var nudge = -1
    var focusing: Bool { minutes > 0 }
    var showsSong: Song? { musicOn ? song : nil }
    @Published var copied = false
    private var offered: [URL] = []
    @Published var scores: [String: Score] = [:]
    @Published var auto = UserDefaults.standard.object(forKey: "auto") as? Bool ?? true {
        didSet { UserDefaults.standard.set(auto, forKey: "auto") }
    }

    @Published var lipsOn = UserDefaults.standard.bool(forKey: "lips") {
        didSet { UserDefaults.standard.set(lipsOn, forKey: "lips") }
    }
    @Published var commandsOn = UserDefaults.standard.bool(forKey: "commandsOn") {
        didSet { UserDefaults.standard.set(commandsOn, forKey: "commandsOn") }
    }
    @Published var cursorOn = UserDefaults.standard.object(forKey: "cursorOn") as? Bool ?? true {
        didSet { UserDefaults.standard.set(cursorOn, forKey: "cursorOn") }
    }
    @Published var commands: [Command] = []
    @Published var pending: Command?
    @Published var placeName = ""
    @Published var leaning: Int?
    @Published var progress = 0.0

    @Published var strongest = UserDefaults.standard.bool(forKey: "strongest") {
        didSet { UserDefaults.standard.set(strongest, forKey: "strongest") }
    }

    let lips = LipReader()
    let pilot: Pilot
    var resize: (CGSize) -> Void = { _ in }
    var mouseInside: () -> Bool = { false }
    var mouseOnNotch: () -> Bool = { false }
    private var hovering = false
    private var checkingPower = false
    private var volumeShown = 0

    let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Kavra")
    private let queue = DispatchQueue(label: "kavra.logs", qos: .utility)
    private lazy var reader = LogReader(home: FileManager.default.homeDirectoryForCurrentUser, ignored: folder.path)
    private var finished: [String: Int] = [:]
    private var ready = false
    private var lastQuiz = Date.distantPast
    private var step = 0
    private var hold = Date.distantPast
    private var watching = false
    private var filming = false
    private var leaned = Date.distantPast
    private var teachingCommands = false
    private let option = OptionKey()
    var commandsFile: URL { folder.appendingPathComponent("commands.json") }
    private var library: [Command] = []
    private var place = ""
    private var controls: [String] { [LipReader.quiz[3], LipReader.quiz[4]] }
    private var commandWords: [String] { commands.map(\.say) + controls }
    private var knownWords: [String] { commandWords.filter { lips.missing([$0]).isEmpty } }
    var untaught: [String] { lips.missing(commands.map(\.say)) }

    init() {
        pilot = Pilot(folder: folder)
        remote = Remote(folder: folder, binary: Bundle.main.executablePath ?? "")
        if let data = UserDefaults.standard.data(forKey: "scores"),
           let saved = try? JSONDecoder().decode([String: Score].self, from: data) {
            scores = saved
        }
        lips.said = { [weak self] word in self?.hear(word) }
        lips.moved = { [weak self] gesture in
            self?.hear(LipReader.quiz[gesture == .nod ? 4 : 3])
        }
        lips.tilted = { [weak self] tilt in self?.look(tilt) }
        lips.blocked = { [weak self] in self?.loseCamera() }
        jukebox.changed = { [weak self] song in
            withAnimation(.easeOut(duration: 0.2)) { self?.song = song }
            self?.refit()
        }
        lips.progressed = { [weak self] value in self?.progress = value }
        option.tapped = { [weak self] in self?.toggleListening() }
        option.held = { [weak self] in self?.startPilot(listening: true) }
        option.released = { [weak self] in self?.pilot.hearingEnded() }
        pilot.alive = { [weak self] in
            guard let self else { return }
            self.hold = Date().addingTimeInterval(self.steered ? 900 : 40)
        }
        pilot.news = { [weak self] news in
            guard let self, self.steered else { return }
            self.remote.hear(news)
            switch news {
            case .done, .stuck:
                self.steered = false
                self.hold = Date().addingTimeInterval(20)
            default: break
            }
        }
        remote.host = self
        live.host = self
        live.changed = { [weak self] in self?.liveChanged() }
        remote.changed = { [weak self] in self?.phoneChanged() }
        pilot.coding = { [weak self] in self?.snapshot.latest?.prompt ?? "" }
        pilot.strongest = { [weak self] in self?.strongest ?? false }
    }

    var project: String { snapshot.latest?.project ?? "Kavra" }
    var score: Score { scores[quiz == nil ? project : quizProject] ?? Score() }
    var canAsk: Bool { snapshot.sessions.contains { !$0.edits.isEmpty } }

    var wing: CGFloat { notch.height + 26 }
    var lively: Bool { watched || working || asking || converting || quiz != nil || focusing || showsSong?.playing == true }
    var resting: Bool { mode == .closed && !lively && badges.isEmpty }
    var counts: Bool { focusing || badges.count == 1 || (badges.isEmpty && lively) }
    /// The first limit stands left of the notch and the others right of it.
    private func reach(lively: Bool, counts: Bool) -> CGFloat {
        let sign = notch.height + 1
        let left = (lively ? sign : 0) + (badges.isEmpty ? 0 : Badge.width)
        let right = (counts ? sign : 0) + CGFloat(max(0, badges.count - 1)) * Badge.width
        return max(left, right) + 7
    }
    /// Both sides are always equally wide, so the notch and the light under it stay in the middle.
    var side: CGFloat { resting ? 0 : reach(lively: lively, counts: counts) }
    var room: CGSize { mode == .closed ? CGSize(width: notch.width + reach(lively: true, counts: true) * 2, height: notch.height + 3) : size }

    var size: CGSize {
        switch mode {
        case .closed: return CGSize(width: notch.width + side * 2, height: notch.height + 3)
        case .peek: return CGSize(width: notch.width + wing * 2 + 40, height: notch.height + 40)
        case .home:
let rowsOfWork = max(CGFloat(snapshot.recent(Self.jobs).count) * 40 + 24, CGFloat(snapshot.found.count) * 23 + 110, 120)
            let rows = CGFloat(max(1, (quotes.count + 3) / 4))
            let prices: CGFloat = marketOn ? rows * 40 + 30 : 0
            let rest: CGFloat = (showsSong == nil ? 0 : 50) + (shelf.isEmpty ? 0 : 68) + (focusing ? 48 : 0)
            return CGSize(width: 610, height: notch.height + 84 + rowsOfWork + prices + rest)
        case .quiz: return CGSize(width: 560, height: notch.height + (picked == nil ? 206 : 268) + (lipsOn ? 14 : 0))
        case .hole: return CGSize(width: canShelve && choices.isEmpty ? 580 : 460, height: notch.height + (choices.count > 3 ? 214 : 200))
        case .train: return CGSize(width: 440, height: notch.height + 216)
        case .phone: return CGSize(width: 460, height: notch.height + 236)
        case .knock: return CGSize(width: 500, height: notch.height + 284)
        case .door: return CGSize(width: 540, height: notch.height + (asks.first.map { DoorView.height($0, doorPage) } ?? 120))
        case .tour: return CGSize(width: TourView.size.width, height: notch.height + TourView.size.height)
        case .pilot: return CGSize(width: 560, height: notch.height + 262)
        case .listen: return CGSize(width: 520, height: notch.height + 96 + CGFloat((commands.count + 2) / 3) * 26 + (pending?.steps == nil ? 0 : 84))
        }
    }

    func start() {
        refresh()
        jukebox.start()
        remote.start()
        motion.rested = { [weak self] steady in
            self?.steady = steady
            if !steady { self?.rhythm.clear() }
        }
        motion.felt = { [weak self] sound, time in self?.feel(sound, at: time) }
        if knocksOn { motion.start() }
        if remote.active { prepareSenses() }
        keepLimits()
        if quotaOn { connectQuota(true) }
        stayAwake()
        jukebox.watch(musicOn)
        if cursorOn { connectCursor(true) }
        if commandsOn { waitForPermission() }
        openDoor()
        if !UserDefaults.standard.bool(forKey: "toured") { later(1.2) { if self.mode == .closed { self.startTour() } } }
    }

    private func refresh() {
        queue.async { [weak self] in
            guard let self else { return }
            let next = self.reader.read()
            DispatchQueue.main.async { self.receive(next) }
            self.queue.asyncAfter(deadline: .now() + 3) { self.refresh() }
        }
    }

    private func receive(_ next: Snapshot) {
        let before = side
        if next != snapshot { snapshot = next }
        if side != before { resize(size) }
        let busy = next.latest.map { !$0.done && Date().timeIntervalSince($0.date) < 180 } ?? false
        if busy != working { working = busy }
        for session in next.sessions where session.tool != .antigravity && session.done && finished[session.id] != session.turn {
            let isNew = ready && Date().timeIntervalSince(session.date) < 60
            finished[session.id] = session.turn
            if isNew { completed(session) }
        }
        ready = true
    }

    private func completed(_ session: Session) {
        if remote.owns(session.id) { return }
        let gone = Desk.idle > 60
        if gone { remote.finished(session) }
        let changed = session.editTurn == session.turn && !session.edits.isEmpty
        if auto, changed, !(gone && remote.active), quiz == nil, !studying, !focusing, !asking, Date().timeIntervalSince(lastQuiz) > 600 {
            ask(session, open: false)
        } else if mode == .closed {
            show(.finished(session.project, session.files.count))
        }
    }

    func askNow() {
        if let session = snapshot.sessions.first(where: { !$0.edits.isEmpty }) {
            ask(session, open: true)
        }
    }

    private func ask(_ session: Session, open: Bool) {
        guard !asking, !studying else { return }
        asking = true
        notice = nil
        DispatchQueue.global(qos: .userInitiated).async { [folder] in
            let made = Quiz.ask(session, folder: folder, language: turkish ? "Turkish" : "English")
            DispatchQueue.main.async {
                self.asking = false
                guard !self.studying else { return }
                guard let made else {
                    if open {
                        self.notice = L("No question came back. Check that \(session.tool.rawValue) works in Terminal.",
                                        "Soru gelmedi. Terminalde \(session.tool.rawValue) çalışıyor mu, bak.")
                    }
                    return
                }
                self.lastQuiz = Date()
                self.quizProject = session.project
                self.picked = nil
                self.quiz = made
                if self.mode == .home {
                    self.change(.quiz)
                } else if self.lipsOn, self.mode == .closed || self.mode == .peek {
                    self.hold = Date().addingTimeInterval(25)
                    self.change(.quiz)
                    self.watch()
                } else if self.mode == .closed || self.mode == .peek {
                    self.show(.question(session.edits.last?.file ?? session.project))
                }
            }
        }
    }

    func pick(_ index: Int) {
        guard let quiz, picked == nil else { return }
        leaning = nil
        var score = scores[quizProject] ?? Score()
        score.total += 1
        if index == quiz.answer { score.right += 1 }
        withAnimation(.spring(response: 0.5, dampingFraction: 0.75)) {
            scores[quizProject] = score
            picked = index
        }
        if let data = try? JSONEncoder().encode(scores) { UserDefaults.standard.set(data, forKey: "scores") }
        resize(size)
    }

    func endQuiz() {
        if studying { return nextQuestion() }
        change(mouseInside() ? .home : .closed)
        quiz = nil
        picked = nil
        leaning = nil
    }

    func endStudy() {
        change(mouseInside() ? .home : .closed)
        forgetStudy()
    }

    private func forgetStudy() {
        lesson += 1
        studying = false
        fetching = false
        waitingQuizzes = []
        chapters = []
        quiz = nil
        picked = nil
        leaning = nil
    }

    private func startStudy(_ text: String, name: String) {
        forgetStudy()
        studying = true
        quizProject = name
        chapters = Reader.chunks(text, size: 5000).shuffled()
        chapter = 0
        asked = []
        hold = Date().addingTimeInterval(120)
        change(.quiz)
        watch()
        fetchQuestions()
    }

    private func fetchQuestions() {
        guard studying, !fetching, !chapters.isEmpty else { return }
        fetching = true
        let current = lesson
        let prompt = Reader.questionPrompt(chapters[chapter % chapters.count], asked: asked)
        chapter += 1
        DispatchQueue.global(qos: .userInitiated).async { [folder] in
            let answer = think(prompt, command: Quiz.command(preferred: .claude, model: "sonnet"), folder: folder)
            let made = answer.map(Reader.questions) ?? []
            DispatchQueue.main.async {
                guard self.lesson == current else { return }
                self.fetching = false
                if made.isEmpty, self.quiz == nil {
                    self.endStudy()
                    let text = L("No questions came back. Is your AI tool signed in?", "Soru gelmedi. AI aracında oturum açık mı?")
                    if self.mode == .home { self.notice = text } else { self.show(.note(text)) }
                    return
                }
                self.waitingQuizzes += made
                self.asked += made.map(\.question)
                if self.quiz == nil { self.nextQuestion() }
            }
        }
    }

    private func nextQuestion() {
        hold = Date().addingTimeInterval(120)
        withAnimation(.easeOut(duration: 0.2)) {
            picked = nil
            leaning = nil
            quiz = waitingQuizzes.isEmpty ? nil : waitingQuizzes.removeFirst()
        }
        resize(size)
        if waitingQuizzes.count < 2 { fetchQuestions() }
    }

    private func hear(_ word: String) {
        if mode == .listen { return obey(word) }
        if mode == .pilot { return steer(word) }
        if mode == .hole {
            guard let index = LipReader.quiz.firstIndex(of: word), !converting else { return }
            if index == 3, choices.count > 3 { return morePages() }
            return index < 3 ? convert(index) : change(.closed)
        }
        guard mode == .quiz, let index = LipReader.quiz.firstIndex(of: word) else { return }
        if studying, index == 3, quiz == nil || picked != nil { return endStudy() }
        guard let quiz else { return }
        hold = max(hold, Date().addingTimeInterval(studying ? 90 : 15))
        if picked == nil, quiz.options.indices.contains(index) {
            leaning = index
            let current = Date()
            leaned = current
            later(1.4) {
                if self.mode == .quiz, self.leaned == current, self.leaning == index { self.pick(index) }
            }
        } else if picked == nil, index == 4, let leaning {
            pick(leaning)
        } else if picked == nil, index == 3 {
            endQuiz()
        } else if picked != nil, index == 4 {
            endQuiz()
        } else {
            lips.miss()
        }
    }

    private func obey(_ word: String) {
        hold = Date().addingTimeInterval(20)
        if word == LipReader.quiz[4] {
            if let pending { run(pending) } else { change(.closed) }
        } else if word == LipReader.quiz[3] {
            pending = nil
            resize(size)
        } else if let command = commands.first(where: { $0.say == word }) {
            notice = nil
            pending = command
            let current = Date()
            leaned = current
            resize(size)
            if command.waits { return }
            later(1.4) {
                if self.mode == .listen, self.leaned == current, self.pending == command { self.run(command) }
            }
        }
    }

    private func run(_ command: Command) {
        pending = nil
        hold = Date().addingTimeInterval(20)
        if command.action == "ask" {
            change(.closed)
            askNow()
        } else if command.action == "convert" {
            convertSelection()
        } else if command.action == "pilot" {
            startPilot(listening: false)
        } else if let move = command.music {
            press(move)
        } else if command.steps != nil {
            enterPilot()
            pilot.replay(command)
        } else if !Hands.allowed {
            notice = L("Allow Kavra in System Settings, Accessibility.", "Sistem Ayarları, Erişilebilirlik bölümünden Kavra'ya izin ver.")
        } else if !Hands.perform(command) {
            notice = L("Return is only pressed in coding tools.", "Enter'a sadece kod araçlarında basıyorum.")
        } else {
            notice = L("Done: \(command.say)", "Yapıldı: \(command.say)")
        }
    }

    private func steer(_ word: String) {
        guard let index = LipReader.quiz.firstIndex(of: word) else { return }
        hold = Date().addingTimeInterval(40)
        switch index {
        case 0 where pilot.offer != nil: learn()
        case 0...2: pilot.choose(index)
        case 3: pilot.skip()
        default:
            if pilot.chosen != nil { pilot.go() } else { change(.closed) }
        }
    }

    func startPilot(listening: Bool) {
        guard commandsOn, [.closed, .peek, .home, .listen, .pilot].contains(mode) else { return }
        enterPilot()
        if listening { pilot.hear() } else { pilot.suggest() }
    }

    private func phoneChanged() {
        phoneTick += 1
        if remote.active { prepareSenses() }
        phoneNote = remote.problem
        if mode == .phone { resize(size) }
        stayAwake()
    }

    private func prepareSenses() {
        Snap.prepare()
        Scribe.prepare()
    }

    func showKnocks() {
        lastKnock = nil
        change(.knock)
        motion.start()
    }

    func toggleKnocks() {
        knocksOn.toggle()
        if knocksOn, !Hands.allowed { Hands.askPermission() }
    }

    @MainActor func assign(_ knock: Knock) {
        let answer = DeedMenu.ask(deeds[knock.id], commands: commands.map(\.say))
        if answer.chosen { deeds[knock.id] = answer.deed }
    }

    private func feel(_ sound: Knocker.Sound, at time: Double) {
        guard case .knock(let side) = sound, Desk.sinceTouch > 0.4 else { return rhythm.clear() }
        rhythm.add(side, at: time)
        settle(time)
        later(Rhythm.pause + 0.03) { self.settle(ProcessInfo.processInfo.systemUptime) }
    }

    private func settle(_ time: Double) {
        let panel = mode == .knock
        guard let knock = rhythm.finish(at: time, longest: { side in panel ? 3 : (1...3).last { self.deeds[side.rawValue + "\($0)"] != nil } ?? 0 }) else { return }
        // The jolt of lifting the Mac comes just before the movement, so every tap waits a moment to see if it goes on.
        later(max(0, rhythm.last + 0.45 - time)) { self.obey(knock, in: panel) }
    }

    private func obey(_ knock: Knock, in panel: Bool) {
        guard steady else { return }
        if panel {
            withAnimation(.easeOut(duration: 0.15)) { lastKnock = knock }
        } else if knocksOn, let text = deeds[knock.id], let deed = Deed(text) {
            perform(deed, named: Deed.title(text))
        }
    }

    private func perform(_ deed: Deed, named name: String) {
        if Desk.locked { return }
        if deed.types, !Hands.allowed {
            Hands.askPermission()
            return show(.note(L("Allow Kavra under Accessibility", "Erişilebilirlik izni gerekiyor")))
        }
        switch deed {
        case .song(let move): Song.Move(rawValue: move).map(press)
        case .volume(let step): louder(step)
        case .keys(let keys): Command(say: "", keys: keys).stroke.map(Hands.press)
        case .space(let way): _ = touch.perform(.swipe(way))
        case .notch: return change(mode == .home ? .closed : .home)
        case .ask: return askNow()
        case .focus: if focusing { return } else { startFocus() }
        case .whisper: return startPilot(listening: false)
        case .photo: return DispatchQueue.global(qos: .userInitiated).async { _ = Desk.run("/usr/sbin/screencapture", ["-ic"]) }
        case .lock: return lock()
        case .open(let path): NSWorkspace.shared.openApplication(at: URL(fileURLWithPath: path), configuration: NSWorkspace.OpenConfiguration())
        case .say(let words):
            _ = loadCommands()
            guard let command = commands.first(where: { $0.say == words }) else { return show(.note(L("That command is gone", "Bu komut silinmiş"))) }
            run(command)
            return
        }
        if mode == .closed || mode == .peek { show(.note(name), for: 1.2) }
    }

    func showPhone() {
        phoneNote = remote.problem
        change(.phone)
    }

    @MainActor func enterKey() {
        let alert = NSAlert()
        alert.messageText = L("Enter the key from BotFather", "BotFather'ın verdiği anahtarı gir")
        alert.informativeText = L("It looks like 123456789:AAH… You can also paste the whole message with ⌘V.", "123456789:AAH… gibi görünür. Mesajın tamamını ⌘V ile de yapıştırabilirsin.")
        let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 400, height: 24))
        field.placeholderString = "123456789:AAH…"
        field.stringValue = Telegram.token(in: NSPasteboard.general.string(forType: .string) ?? "") ?? ""
        alert.accessoryView = field
        alert.addButton(withTitle: L("Connect", "Bağla"))
        alert.addButton(withTitle: L("Cancel", "Vazgeç"))
        alert.window.initialFirstResponder = field
        NSApplication.shared.activate(ignoringOtherApps: true)
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        phoneNote = L("Asking Telegram…", "Telegram'a soruyorum…")
        remote.connect(field.stringValue) { result in
            switch result {
            case .connected: self.phoneNote = nil
            case .unreadable: self.phoneNote = L("That is not a whole key. It starts with numbers, then a colon, then about 35 letters and numbers.", "Bu tam bir anahtar değil. Önce rakamlar, sonra iki nokta, sonra 35 kadar harf ve rakam olmalı.")
            case .refused: self.phoneNote = L("Telegram does not know this key. A letter may be missing or wrong.", "Telegram bu anahtarı tanımadı. Bir harfi eksik ya da yanlış olabilir.")
            case .offline: self.phoneNote = L("I could not reach Telegram. This network may block it. Try your phone's hotspot.", "Telegram'a ulaşamadım. Bu ağ engelliyor olabilir. Telefonunun internetini paylaşıp dene.")
            }
        }
    }

    private func liveChanged() {
        withAnimation(.easeOut(duration: 0.2)) { watched = live.state == .watched }
        refit()
        stayAwake()
    }

    private func shine(_ wanted: Bool) {
        guard wanted != (light != nil) else { return }
        light?.terminate()
        light = nil
        guard wanted else { return }
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/caffeinate")
        process.arguments = ["-d", "-w", "\(ProcessInfo.processInfo.processIdentifier)"]
        if (try? process.run()) != nil { light = process }
    }

    private func stayAwake() {
        let wanted = remote.active && (remote.busy || Desk.power.map { $0.charging || $0.percent > 20 } ?? true)
        if wanted, awake == nil {
            awake = ProcessInfo.processInfo.beginActivity(options: [.idleSystemSleepDisabled], reason: "Kavra is controlled from a phone")
        } else if !wanted, let held = awake {
            ProcessInfo.processInfo.endActivity(held)
            awake = nil
        }
        shine(live.state != .off || (wanted && bright))
        guard !checkingPower, remote.active else { return }
        checkingPower = true
        later(60) {
            self.checkingPower = false
            self.stayAwake()
        }
    }

    func steer(to goal: String) -> String? {
        if Desk.locked { return L("The Mac is locked, so I cannot use its screen. Coding jobs still work.", "Mac kilitli, ekranını kullanamam. Kod işleri yine de çalışır.") }
        if !Hands.allowed { return L("Allow Kavra under Accessibility on the Mac first.", "Önce Mac'te Erişilebilirlik bölümünden Kavra'ya izin ver.") }
        guard [.closed, .peek, .home, .listen].contains(mode) else { return L("The Mac is in the middle of something else.", "Mac şu an başka bir şeyin ortasında.") }
        pilot.stop()
        steered = true
        enterPilot()
        pilot.begin(goal)
        return nil
    }

    private func enterPilot() {
        pending = nil
        hold = Date().addingTimeInterval(60)
        if mode != .pilot {
            change(.pilot)
            idle()
        }
    }

    func learn() {
        guard let name = pilot.offer, var list = Command.load(from: commandsFile, turkish: turkish) else { return }
        let moves = ["open", "url"].contains(pilot.trail.first?.do ?? "")
        let command = Command(say: name, goal: pilot.goal, steps: pilot.trail, apps: moves || pilot.origin.isEmpty ? nil : [pilot.origin])
        list.removeAll { $0.say == name && $0.steps != nil }
        let taken = list.contains { $0.say == name } || LipReader.quiz.contains(name)
        guard !taken, command.rehearsal != nil, Command.save(list + [command], to: commandsFile), loadCommands() else {
            pilot.note = L("I could not save this one.", "Bunu kaydedemedim.")
            return
        }
        teach([name], among: Array(Set(knownWords + controls + [name])).sorted())
    }

    func toggleCursor() {
        cursorOn.toggle()
        connectCursor(cursorOn)
    }

    private func connectCursor(_ on: Bool) {
        guard let binary = Bundle.main.executablePath, binary.contains(".app/") else { return }
        let backup = folder.appendingPathComponent("cursor-hooks-backup.json")
        queue.async {
            _ = CursorHook.connect(on, home: FileManager.default.homeDirectoryForCurrentUser, binary: binary, backup: backup)
        }
    }

    func closePilot() {
        change(.closed)
    }

    func toggleListening() {
        if mode == .listen || mode == .pilot { return change(.closed) }
        guard commandsOn, mode == .closed || mode == .peek || mode == .home else { return }
        guard loadCommands() else { return show(.broken) }
        if !lips.missing(controls).isEmpty || untaught.count == commands.count { return trainCommands(all: false) }
        pending = nil
        notice = nil
        hold = Date().addingTimeInterval(20)
        change(.listen)
        idle()
    }

    private func idle() {
        later(1) {
            guard self.mode == .listen || self.mode == .pilot else { return }
            if self.mode == .listen, self.place != NSWorkspace.shared.frontmostApplication?.bundleIdentifier ?? "" { return self.change(.closed) }
            if Date() < self.hold || (self.mode == .pilot && (self.pilot.busy || self.pilot.hearing)) { self.idle() } else { self.change(.closed) }
        }
    }

    private func loadCommands() -> Bool {
        let settings = UserDefaults.standard
        let version = settings.integer(forKey: "commandSet")
        let old = version < 4 && FileManager.default.fileExists(atPath: commandsFile.path)
        guard var list = Command.load(from: commandsFile, turkish: turkish) else { return false }
        if old {
            let backup = folder.appendingPathComponent("commands-backup.json")
            guard FileManager.default.fileExists(atPath: backup.path) || Command.save(list, to: backup) else { return false }
            list = Command.upgrade(list, from: version, turkish: turkish)
            guard Command.save(list, to: commandsFile) else { return false }
        }
        settings.set(4, forKey: "commandSet")
        library = list
        let front = NSWorkspace.shared.frontmostApplication
        place = front?.bundleIdentifier ?? ""
        placeName = front?.localizedName ?? ""
        commands = Command.active(list, id: place, name: placeName, first: Command(say: L("what now", "üç öneri sun"), action: "pilot"), music: jukebox.ready)
        return true
    }

    func toggleCommands() {
        if commandsOn {
            commandsOn = false
            option.stop()
            if mode == .listen { change(.closed) }
        } else if !loadCommands() {
            show(.broken)
        } else if lips.missing(controls).isEmpty, untaught.count < commands.count {
            enableCommands()
        } else {
            trainCommands(all: false)
        }
    }

    private func enableCommands() {
        commandsOn = true
        if !Hands.allowed { Hands.askPermission() }
        waitForPermission()
        show(.ready)
    }

    private func waitForPermission() {
        guard commandsOn else { return }
        if Hands.allowed { return option.start() }
        later(2) { self.waitForPermission() }
    }

    func editCommands() {
        _ = loadCommands()
        NSWorkspace.shared.open(commandsFile)
    }

    func toggleLips() {
        if lipsOn {
            lipsOn = false
            syncCamera()
        } else if lips.missing(LipReader.quiz).isEmpty {
            lipsOn = true
            syncCamera()
        } else {
            trainQuiz()
        }
    }

    func trainQuiz() {
        teachingCommands = false
        change(.train)
        lips.train(LipReader.quiz, among: LipReader.quiz)
    }

    func trainCommands(all: Bool) {
        guard loadCommands() else { return show(.broken) }
        teach(all ? commandWords : lips.missing(commandWords), among: commandWords)
    }

    private func teach(_ words: [String], among all: [String]) {
        guard !words.isEmpty else { return }
        teachingCommands = true
        change(.train)
        lips.train(words, among: all)
    }

    func endTraining(use: Bool) {
        change(.closed)
        guard use else { return }
        if teachingCommands { enableCommands() } else { lipsOn = true }
    }

    private func syncCamera() {
        if mode != .hole, !choices.isEmpty { choices = [] }
        let choosing = mode == .hole && !choices.isEmpty && (lipsOn || commandsOn) && lips.missing(LipReader.quiz).isEmpty
        if mode == .quiz || choosing { lips.use(LipReader.quiz) }
        if mode == .pilot { lips.use(LipReader.quiz) }
        if mode == .listen { lips.use(knownWords) }
        if mode != .pilot { pilot.stop() }
        lips.glance(focusing && headOn)
        if mode != .pilot { steered = false }
        let needed = mode == .train || mode == .listen || (mode == .pilot && !steered) || choosing || (mode == .quiz && lipsOn)
        guard needed != filming else { return }
        filming = needed
        if needed { lips.start() } else { lips.stop() }
    }

    func show(_ value: Peek, for seconds: Double = 5) {
        peek = value
        change(.peek)
        let current = step
        later(seconds) { if self.mode == .peek, self.step == current { self.change(.closed) } }
    }

    private func refit() {
        if mode == .home { resize(size) }
    }

    private func keepLimits() {
        refreshPlan()
        if plan != nil, Date().timeIntervalSince(planSeen) > 3600 { plan = nil }
        let next = quotaOn ? Quota.load(Self.quotaFile).flatMap { Date().timeIntervalSince($0.date) < 7 * 86400 ? $0.lefts : nil } ?? [] : []
        if next != quotas { quotas = next }
        resize(size)
        warn()
        later(60) { self.keepLimits() }
    }

    private func warn() {
        guard limitsOn else { return }
        var alarm = UserDefaults.standard.data(forKey: "alarm").flatMap { try? JSONDecoder().decode(Alarm.self, from: $0) } ?? Alarm()
        let news = alarm.news([Tool.claude, .codex, .antigravity].flatMap(lefts))
        guard !news.isEmpty else { return }
        UserDefaults.standard.set(try? JSONEncoder().encode(alarm), forKey: "alarm")
        if let first = news.first { tell(first) }
        remote.tell(news.joined(separator: "\n"))
    }

    func toggleQuota() {
        connectQuota(!quotaOn)
    }

    private func connectQuota(_ on: Bool) {
        guard let binary = Bundle.main.executablePath, binary.contains(".app/") else { return }
        let backup = folder.appendingPathComponent("antigravity-config-backup.json")
        queue.async {
            let done = Quota.connect(on, home: FileManager.default.homeDirectoryForCurrentUser, binary: binary, backup: backup)
            DispatchQueue.main.async {
                let changed = self.quotaOn != on
                if done { self.quotaOn = on }
                if done, !on { self.quotas = [] }
                self.resize(self.size)
                guard changed || !done else { return }
                self.tell(!done ? L("I could not change Antigravity's settings.", "Antigravity ayarını değiştiremedim.")
                    : on ? L("Done. Keep Antigravity open, its limit shows up in a minute.", "Tamam. Antigravity açık kalsın, limiti bir dakikaya gelir.")
                    : L("Removed from Antigravity.", "Antigravity'den kaldırdım."))
            }
        }
    }

    func refreshPlan() {
        guard Date().timeIntervalSince(planned) > 300 else { return }
        planned = Date()
        DispatchQueue.global(qos: .utility).async {
            let found = Desk.plan()
            DispatchQueue.main.async {
                guard let found else { return }
                self.plan = found
                self.planSeen = Date()
                self.resize(self.size)
            }
        }
    }

    func louder(_ step: Int) {
        loudness(step) { now in
            self.volume = now
            self.volumeShown += 1
            let shown = self.volumeShown
            self.later(2) { if self.volumeShown == shown { self.volume = nil } }
        }
    }

    func press(_ move: Song.Move) {
        jukebox.press(move) { worked in
            guard !worked else {
                if self.mode == .listen { self.notice = L("Done", "Yapıldı") }
                return
            }
            self.notice = Hands.allowed
                ? L("Allow Kavra in System Settings, Privacy, Automation.", "Sistem Ayarları, Gizlilik, Otomasyon bölümünden Kavra'ya izin ver.")
                : L("Allow Kavra in System Settings, Accessibility.", "Sistem Ayarları, Erişilebilirlik bölümünden Kavra'ya izin ver.")
            if !Hands.allowed { Hands.askPermission() }
        }
    }

    func toggleMusic() {
        musicOn.toggle()
        jukebox.watch(musicOn)
        refit()
        if musicOn, mode == .home { jukebox.look() }
    }

    func startFocus() {
        focus = Focus(start: Date())
        slips = 0
        headOn = headWanted
        notice = nil
        withAnimation(.easeOut(duration: 0.2)) { minutes = Focus.minutes }
        refit()
        syncCamera()
        if let focus { tick(focus.start) }
    }

    func endFocus() {
        focus = nil
        headOn = false
        withAnimation(.easeOut(duration: 0.2)) { minutes = 0 }
        refit()
        syncCamera()
    }

    func restHead() {
        headOn = false
        syncCamera()
    }

    private func tick(_ start: Date) {
        guard let focus, focus.start == start else { return }
        let left = focus.left(at: Date())
        guard left > 0 else {
            let text = slips == 0
                ? L("25 minutes done. Take a break.", "25 dakika bitti. Biraz ara ver.")
                : L("25 minutes done, drifted \(slips)x. Take a break.", "25 dakika bitti, \(slips) kez daldın. Ara ver.")
            endFocus()
            return tell(text)
        }
        if (left + 59) / 60 != minutes { minutes = (left + 59) / 60 }
        later(1) { self.tick(start) }
    }

    private func tell(_ text: String) {
        if mode == .closed || mode == .peek { return show(.note(text), for: 12) }
        if mode == .home { return notice = text }
        later(3) { self.tell(text) }
    }

    private func look(_ tilt: Double?) {
        guard headOn, let event = focus?.look(tilt, at: Date()) else { return }
        slips = focus?.slips ?? 0
        if event == .slipped, mode == .closed || mode == .peek {
            show(.note(L("On your phone? Back to the screen.", "Telefona mı daldın? Ekrana dön.")), for: 10)
            nudge = step
        } else if event == .returned, mode == .peek, nudge == step {
            change(.closed)
        }
    }

    private func loseCamera() {
        guard focusing, headOn else { return }
        restHead()
        tell(L("No camera, only the timer runs.", "Kamera yok, sadece sayaç çalışıyor."))
    }

    func aim(shelf: Bool) {
        let over = shelf && canShelve && mode == .hole && choices.isEmpty && swallowed == nil
        if over != overShelf { overShelf = over }
    }

    func keep(_ files: [URL], image: Data?) {
        let kept = files.isEmpty ? image.flatMap(save).map { [$0] } ?? [] : files
        guard let first = kept.first else { return dragOut() }
        shelf = Array((kept + shelf.filter { !kept.contains($0) }).prefix(20))
        overShelf = false
        show(.note(kept.count == 1 ? L("On the shelf: \(first.lastPathComponent)", "Rafta: \(first.lastPathComponent)") : L("\(kept.count) files on the shelf", "\(kept.count) dosya rafta")))
    }

    func taken(_ files: [URL]) {
        withAnimation(.easeOut(duration: 0.2)) { shelf.removeAll { files.contains($0) } }
        refit()
    }

    func clearShelf() {
        taken(shelf)
    }

    @MainActor func airDrop() {
        NSApplication.shared.activate(ignoringOtherApps: true)
        guard let service = NSSharingService(named: .sendViaAirDrop), service.canPerform(withItems: shelf) else {
            notice = L("AirDrop is not available right now.", "AirDrop şu an kullanılamıyor.")
            return
        }
        service.perform(withItems: shelf)
    }

    private func save(_ image: Data) -> URL? {
        let drops = folder.appendingPathComponent("drops")
        let url = drops.appendingPathComponent("\(Int(Date().timeIntervalSince1970 * 1000)).png")
        try? FileManager.default.createDirectory(at: drops, withIntermediateDirectories: true)
        return (try? image.write(to: url)) == nil ? nil : url
    }

    func hover() {
        hold = .distantPast
        guard !hovering, mode == .closed || mode == .peek else { return }
        hovering = true
        dwell(0)
    }

    private func dwell(_ ticks: Int) {
        later(0.1) {
            guard self.mode == .closed || self.mode == .peek, self.mouseInside() else {
                self.hovering = false
                return
            }
            guard ticks == 4 else { return self.dwell(self.mouseOnNotch() ? ticks + 1 : 0) }
            self.hovering = false
            self.change(self.quiz == nil ? .home : .quiz)
            self.watch()
        }
    }

    private func watch() {
        guard !watching else { return }
        watching = true
        check()
    }

    private func check() {
        later(0.3) {
            guard self.mode == .home || self.mode == .quiz else {
                self.watching = false
                return
            }
            if self.mouseInside() || Date() < self.hold {
                self.check()
                return
            }
            self.watching = false
            self.change(.closed)
            if self.studying { self.forgetStudy() }
            self.notice = nil
            self.leaning = nil
            if self.picked != nil {
                self.quiz = nil
                self.picked = nil
            }
        }
    }

    func dragIn(files: Bool = false) {
        guard !converting else { return }
        canShelve = files
        overShelf = false
        swallowed = nil
        choices = []
        page = 0
        outcome = nil
        change(.hole)
    }

    func morePages() {
        hold = Date().addingTimeInterval(16)
        withAnimation(.easeOut(duration: 0.15)) { page = (page + 1) * 3 < choices.count ? page + 1 : 0 }
    }

    func dragOut() {
        if mode == .hole, swallowed == nil { change(.closed) }
    }

    func swallow(text: String?, files: [URL], image: Data?) {
        var files = files
        if files.isEmpty, let url = image.flatMap(save) { files = [url] }
        let prompt = Hole.prompt(text: text, files: files, session: snapshot.latest, turkish: turkish)
        copy(prompt)
        copied = true
        swallowed = Date()
        offer(text == nil ? files : [])
    }

    private func offer(_ files: [URL]) {
        let found = Choices.all(for: files, turkish: turkish)
        guard !found.isEmpty else {
            return later(2.6) { if self.mode == .hole, self.choices.isEmpty { self.change(.closed) } }
        }
        offered = files
        hold = Date().addingTimeInterval(16)
        page = 0
        later(1.1) {
            guard self.mode == .hole, self.swallowed != nil else { return }
            let before = self.size
            withAnimation(.easeOut(duration: 0.2)) { self.choices = found }
            self.resize(CGSize(width: max(before.width, self.size.width), height: max(before.height, self.size.height)))
            self.later(0.3) { self.resize(self.size) }
            self.syncCamera()
            self.linger()
        }
    }

    private func linger() {
        later(0.5) {
            guard self.mode == .hole, !self.choices.isEmpty else { return }
            if self.mouseInside() || Date() < self.hold { self.linger() } else { self.change(.closed) }
        }
    }

    func convert(_ index: Int) {
        guard !converting, shown.indices.contains(index), let first = offered.first else { return }
        let target = shown[index].target
        let files = offered
        let spare = folder.appendingPathComponent("converted")
        let name = first.deletingPathExtension().lastPathComponent
        converting = true
        stage = target == .study ? L("Reading…", "Okuyorum…") : L("Working…", "Hazırlıyorum…")
        outcome = nil
        hold = Date().addingTimeInterval(12)
        DispatchQueue.global(qos: .userInitiated).async { [folder] in
            if target == .study || target == .translate {
                let text = Convert.words(in: first)
                if target == .study {
                    return DispatchQueue.main.async {
                        self.converting = false
                        if let text, text.count > 200, self.mode == .hole { self.startStudy(text, name: name) } else { self.finish([], target) }
                    }
                }
                guard let text, text.count <= 200_000 else {
                    return DispatchQueue.main.async { self.finish([], target, long: text != nil) }
                }
                let result = Reader.translate(text, language: turkish ? "Turkish" : "English", folder: folder) { ready, all in
                    DispatchQueue.main.async { self.stage = L("Translating, \(ready) of \(all) parts", "Çeviriyorum, \(all) parçadan \(ready)") }
                }
                let made = result.map { Convert.book($0, near: first, spare: spare) } ?? []
                return DispatchQueue.main.async { self.finish(made, target) }
            }
            let made = Convert.run(files, to: target, spare: spare)
            DispatchQueue.main.async { self.finish(made, target) }
        }
    }

    private func finish(_ made: [URL], _ target: Target, long: Bool = false) {
        converting = false
        hold = Date().addingTimeInterval(8)
        let text: String
        if made.count == 1 {
            text = L("Ready: \(made[0].lastPathComponent)", "Hazır: \(made[0].lastPathComponent)")
        } else if !made.isEmpty {
            text = L("\(made.count) files are ready", "\(made.count) dosya hazır")
        } else if long {
            text = L("Too long to translate in one go. Split it first.", "Tek seferde çevirmek için çok uzun. Önce böl.")
        } else {
            switch target {
            case .shrink: text = L("It is already as small as I can make it.", "Bundan daha küçük yapamadım.")
            case .gif: text = L("That did not work. A GIF can be two minutes at most.", "Olmadı. GIF en fazla iki dakika olabilir.")
            case .study: text = L("There is not enough text in it for questions.", "İçinde soru soracak kadar yazı yok.")
            case .translate: text = L("The translation failed. Is your AI tool signed in?", "Çeviri olmadı. AI aracında oturum açık mı?")
            default: text = L("That did not work. The file may be locked, empty or need another app.", "Olmadı. Dosya kilitli ya da boş olabilir, belki başka bir uygulama gerekiyor.")
            }
        }
        outcome = text
        if !made.isEmpty { NSWorkspace.shared.activateFileViewerSelecting(made) }
        if mode == .closed || mode == .peek { show(.note(text)) }
    }

    func toggleMarket() {
        marketOn.toggle()
        if mode == .home { resize(size) }
        refreshMarket()
    }

    func editMarket() {
        assets = Market.load(from: marketFile, turkish: turkish)
        quoted = nil
        NSWorkspace.shared.open(marketFile)
    }

    private func refreshMarket() {
        guard marketOn, mode == .home else { return }
        if let quoted, Date().timeIntervalSince(quoted) < 60 { return }
        assets = Market.load(from: marketFile, turkish: turkish)
        quoted = Date()
        Market.fetch(assets) { found in
            self.quoteFailed = found.isEmpty
            if !found.isEmpty { self.quotes = found }
            if self.mode == .home { self.resize(self.size) }
        }
        later(62) { self.refreshMarket() }
    }

    private func convertSelection() {
        DispatchQueue.global(qos: .userInitiated).async {
            let files = Convert.finderSelection()
            DispatchQueue.main.async {
                guard self.mode == .listen else { return }
                guard !Choices.all(for: files, turkish: turkish).isEmpty else {
                    self.notice = L("Select a PDF, document or picture in Finder first.", "Önce Finder'da bir PDF, belge ya da resim seç.")
                    return
                }
                self.dragIn()
                self.copied = false
                self.swallowed = Date()
                self.offer(files)
            }
        }
    }

    static let jobs = 5

    func copyResume(_ session: Session) {
        copy(session.resume)
        notice = L("Copied. Paste it in Terminal.", "Kopyalandı. Terminale yapıştır.")
    }

    func openFolder(_ session: Session) {
        guard !session.cwd.isEmpty else { return }
        NSWorkspace.shared.open(URL(fileURLWithPath: session.cwd))
    }

    func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    func change(_ next: Mode) {
        step += 1
        let current = step
        let before = size
        var target = CGSize.zero
        withAnimation(.spring(response: 0.42, dampingFraction: 0.78)) {
            mode = next
            target = size
        }
        if next != .knock, !knocksOn { motion.stop() }
        syncCamera()
        if next == .home {
            if !mouseInside() { hold = Date().addingTimeInterval(6) }
            watch()
            let there = shelf.filter { FileManager.default.fileExists(atPath: $0.path) }
            if there != shelf { shelf = there }
            refreshMarket()
            if musicOn { jukebox.look() }
            refreshPlan()
        }
        resize(CGSize(width: max(before.width, target.width), height: max(before.height, target.height)))
        later(0.6) { if self.step == current { self.resize(self.size) } }
    }

    func later(_ seconds: Double, _ work: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: work)
    }
}
