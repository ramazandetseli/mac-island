import SwiftUI

final class Pilot: ObservableObject {
    @Published var goal = ""
    @Published var hearing = false
    @Published var busy = false
    @Published var note: String?
    @Published var plan: Plan?
    @Published var chosen: Int?
    @Published var waiting = false

    var alive: () -> Void = {}
    var news: (PilotNews) -> Void = { _ in }
    var coding: () -> String = { "" }
    var strongest: () -> Bool = { false }

    private let folder: URL
    private let eyes = Eyes()
    private let ears = Ears()
    private let queue = DispatchQueue(label: "kavra.pilot", qos: .userInitiated)
    private var done: [String] = []
    private var rejected: [String] = []
    private var turn = 0
    private var moves = 0
    private var clean = true
    private(set) var trail: [Step] = []
    private(set) var origin = ""
    /// The goal came from the phone, so what is said about it goes there too.
    var phone = false
    private var tongue: Bool { phone ? Tongue.phoneTurkish : turkish }
    private func say(_ english: String, _ local: String) -> String { tongue ? local : english }

    init(folder: URL) {
        self.folder = folder
        ears.heard = { [weak self] words in self?.goal = words }
        ears.finished = { [weak self] words in self?.begin(words) }
        ears.failed = { [weak self] in
            self?.hearing = false
            self?.note = L("Allow the microphone and speech recognition in System Settings, Privacy and Security.",
                           "Sistem Ayarları, Gizlilik ve Güvenlik bölümünden mikrofona ve konuşma tanımaya izin ver.")
        }
    }

    var scene: Scene { eyes.scene }
    var offer: String? {
        guard let plan, plan.done == true, clean, !trail.isEmpty, trail.count <= 40, !goal.isEmpty else { return nil }
        let raw = (plan.name?.isEmpty == false ? plan.name : nil) ?? goal.split(separator: " ").prefix(3).joined(separator: " ")
        let name = raw.lowercased(with: Locale(identifier: turkish ? "tr" : "en")).filter { $0.isLetter || $0 == " " }
        let words = name.split(separator: " ").prefix(3).joined(separator: " ")
        return words.count > 2 ? String(words.prefix(28)) : nil
    }
    var chosenOption: Option? { chosen.flatMap { index in plan.flatMap { $0.options.indices.contains(index) ? $0.options[index] : nil } } }

    func hear() {
        reset()
        hearing = true
        ears.start()
    }

    func hearingEnded() {
        guard hearing else { return }
        ears.stop()
    }

    func begin(_ words: String) {
        hearing = false
        goal = words
        done = []
        rejected = []
        moves = 0
        if words.isEmpty {
            note = self.say("I didn't hear anything. Hold ⌥ and whisper closer to the Mac.", "Bir şey duyamadım. ⌥ tuşunu basılı tut, Mac'e yakın fısılda.")
        } else {
            ponder()
        }
    }

    func suggest() {
        reset()
        done = []
        rejected = []
        moves = 0
        ponder()
    }

    func stop() {
        reset()
    }

    private func reset() {
        turn += 1
        ears.cancel()
        hearing = false
        busy = false
        note = nil
        plan = nil
        chosen = nil
        waiting = false
        goal = ""
        trail = []
        clean = true
    }

    private func ponder() {
        turn += 1
        let current = turn
        busy = true
        note = nil
        plan = nil
        chosen = nil
        waiting = false
        alive()
        let goal = goal.isEmpty ? nil : goal
        let done = done
        let rejected = rejected
        let coding = coding()
        let model = strongest() ? "opus" : "sonnet"
        queue.async {
            guard self.eyes.look() else { return self.fail(current) }
            let scene = self.eyes.scene
            let prompt = Plan.prompt(goal: goal, scene: scene, done: done, rejected: rejected, coding: coding, language: self.tongue ? "Turkish" : "English")
            let answer = think(prompt, command: Quiz.command(preferred: .claude, model: model), folder: self.folder)
            guard let plan = answer.flatMap({ Plan.parse($0, scene: scene) }) else { return self.fail(current) }
            DispatchQueue.main.async {
                guard self.turn == current else { return }
                self.alive()
                self.busy = false
                self.plan = plan
                if plan.done == true { return self.news(.done(plan.say)) }
                if plan.options.isEmpty { return self.news(.stuck(plan.say)) }
                if goal != nil, plan.options.count == 1 { self.choose(0) } else { self.news(.choose(plan.options.map(\.label))) }
            }
        }
    }

    private func fail(_ current: Int) {
        DispatchQueue.main.async {
            guard self.turn == current else { return }
            self.busy = false
            let text = self.say("No usable answer came back. Try saying it another way.", "İşe yarar bir cevap gelmedi. Başka türlü söylemeyi dene.")
            self.note = text
            self.news(.stuck(text))
        }
    }

    func choose(_ index: Int) {
        guard !busy, let plan, plan.options.indices.contains(index) else { return }
        chosen = index
        alive()
        waiting = plan.options[index].risk(in: scene) != .free
        let detail = plan.options[index].label + "\n" + plan.options[index].explain(in: scene, turkish: self.tongue)
        news(waiting ? .ask(detail) : .step(detail))
        guard !waiting else { return }
        let current = turn
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.4) {
            if self.turn == current, self.chosen == index, !self.busy { self.go() }
        }
    }

    func skip() {
        guard !busy, let plan else { return }
        rejected += (chosenOption.map { [$0] } ?? plan.options).map(\.label)
        ponder()
    }

    func go() {
        guard !busy, let option = chosenOption else { return }
        guard Hands.allowed else {
            note = self.say("Allow Kavra in System Settings, Accessibility.", "Sistem Ayarları, Erişilebilirlik bölümünden Kavra'ya izin ver.")
            return
        }
        turn += 1
        moves += 1
        let current = turn
        let marks = eyes.marked(option.steps)
        if trail.isEmpty { origin = eyes.bundle }
        busy = true
        waiting = false
        alive()
        queue.async {
            let worked = self.eyes.run(option) { DispatchQueue.main.sync { self.turn == current } }
            DispatchQueue.main.async {
                guard self.turn == current else { return }
                if worked { self.trail += marks } else { self.clean = false }
                self.done.append(option.label + (worked ? "" : " (did not work, the screen may have changed)"))
                if self.moves >= 15 {
                    self.busy = false
                    self.plan = nil
                    let text = self.say("I stopped after 15 moves. Tell me how to go on.", "15 adımdan sonra durdum. Nasıl devam edeyim, söyle.")
                    self.note = text
                    self.news(.stuck(text))
                } else {
                    self.ponder()
                }
            }
        }
    }

    func replay(_ command: Command) {
        reset()
        guard let steps = command.steps else { return }
        guard Hands.allowed else {
            note = self.say("Allow Kavra in System Settings, Accessibility.", "Sistem Ayarları, Erişilebilirlik bölümünden Kavra'ya izin ver.")
            return
        }
        goal = command.goal ?? command.say
        done = []
        rejected = []
        moves = 0
        clean = false
        turn += 1
        let current = turn
        busy = true
        alive()
        queue.async {
            let wanted = { DispatchQueue.main.sync { self.turn == current } }
            for (index, step) in steps.enumerated() {
                var next: Step?
                for attempt in 0..<5 where next == nil {
                    guard wanted() else { return }
                    if attempt > 0 { Thread.sleep(forTimeInterval: 0.8) }
                    if self.eyes.look() { next = self.eyes.locate(step) }
                }
                let option = next.map { Option(label: "x", steps: [$0]) }
                guard let option, option.valid(in: self.eyes.scene), option.risk(in: self.eyes.scene) != .never, self.eyes.run(option, while: wanted) else {
                    DispatchQueue.main.async {
                        guard self.turn == current else { return }
                        self.done.append("replayed the first \(index) of \(steps.count) saved steps, then the screen looked different")
                        self.ponder()
                    }
                    return
                }
            }
            DispatchQueue.main.async {
                guard self.turn == current else { return }
                self.busy = false
                self.alive()
                self.plan = Plan(say: self.say("Done: \(command.say)", "Yapıldı: \(command.say)"), options: [], done: true)
            }
        }
    }
}
