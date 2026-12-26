import Foundation

final class Job {
    enum State {
        case running, finished, failed, stopped, waiting
    }

    enum Event: Equatable {
        case session(String)
        case doing(String, file: String?)
        case finished(String, failed: Bool)
        case limit(Date?), clear, paid(Date?)
    }

    let id: Int
    let name: String
    let path: String
    var session: String?
    private(set) var state = State.running
    private(set) var doing = ""
    private(set) var answer = ""
    private(set) var files: Set<String> = []
    private(set) var over = Date()
    var card: Int64?
    var backup: URL?
    var wish: Wish?
    var prompt = ""
    private(set) var renews: Date?
    private var limited = false

    var changed: (Job) -> Void = { _ in }
    var ended: (Job) -> Void = { _ in }

    private var process: Process?
    private var round = 0

    init(id: Int, name: String, path: String, session: String? = nil, closed: Bool = false) {
        if closed { state = .finished }
        self.id = id
        self.name = name
        self.path = path
        self.session = session
    }

    func prepare() -> Int {
        round += 1
        state = .running
        doing = ""
        answer = ""
        limited = false
        renews = nil
        process = nil
        return round
    }

    func run(_ prompt: String, folder: URL, settings: URL, ticket current: Int) {
        guard round == current, state == .running else { return }
        let input = folder.appendingPathComponent("prompt-\(UUID().uuidString).txt")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? prompt.write(to: input, atomically: true, encoding: .utf8)
        guard let stdin = try? FileHandle(forReadingFrom: input) else { return end(.failed, current) }
        let process = Process()
        let pipe = Pipe()
        let shell = ProcessInfo.processInfo.environment["SHELL"] ?? "/bin/zsh"
        process.executableURL = URL(fileURLWithPath: ["zsh", "bash"].contains((shell as NSString).lastPathComponent) ? shell : "/bin/zsh")
        process.arguments = ["-li", "+m", "-c", Self.command(resume: session, settings: settings.path)]
        process.currentDirectoryURL = URL(fileURLWithPath: path)
        process.standardInput = stdin
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else {
            try? FileManager.default.removeItem(at: input)
            return end(.failed, current)
        }
        self.process = process
        DispatchQueue.global(qos: .userInitiated).async {
            var rest = Data()
            while true {
                let data = pipe.fileHandleForReading.availableData
                if data.isEmpty { break }
                rest += data
                while let line = rest.firstIndex(of: 10) {
                    let events = Self.events(in: Data(rest[..<line]))
                    rest = Data(rest[(line + 1)...])
                    if !events.isEmpty { DispatchQueue.main.async { if self.round == current { events.forEach(self.take) } } }
                }
            }
            process.waitUntilExit()
            try? FileManager.default.removeItem(at: input)
            DispatchQueue.main.async { self.end(.failed, current) }
        }
    }

    func stop() {
        guard state == .running else { return }
        process?.terminate()
        end(.stopped, round)
    }

    private func take(_ event: Event) {
        guard state == .running else { return }
        switch event {
        case .session(let id): session = id
        case .doing(let text, let file):
            if let file { files.insert(file) }
            guard text != doing else { return }
            doing = text
            changed(self)
        case .finished(let text, let failed):
            answer = text
            end(!failed ? .finished : limited ? .waiting : .failed, round)
        case .limit(let date):
            limited = true
            renews = date
        case .clear: limited = false
        case .paid(let date):
            renews = date
            process?.terminate()
            end(.waiting, round)
        }
    }

    private func end(_ next: State, _ current: Int) {
        guard round == current, state == .running else { return }
        state = next
        over = Date()
        ended(self)
    }

    static func command(resume: String?, settings: String) -> String {
        func quote(_ text: String) -> String { "'" + text.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        let note = "The user reads your answer on a phone. End with a short plain-text summary in the user's language. Never delete files or throw changes away; name what should be deleted instead."
        let old = resume.map { " --resume " + quote($0) } ?? ""
        return "export \(Door.job)=1; exec claude -p --setting-sources user --strict-mcp-config --output-format stream-json --verbose --permission-mode acceptEdits --append-system-prompt " + quote(note) + " --settings " + quote(settings) + old
    }

    static func settings(binary: String, asks: String, sandbox: Bool = true) -> Data {
        func quote(_ text: String) -> String { "'" + text.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        let ask: [String: Any] = ["type": "command", "command": quote(binary) + " " + Gate.flag + " " + quote(asks), "timeout": Int(Gate.patience) + 60]
        let look: [String: Any] = ["type": "command", "command": quote(binary) + " " + Guard.flag, "timeout": 20, "onFailure": "block"]
        let secrets = ["~/.ssh/**", "~/.aws/**", "~/.gnupg/**", "~/.kube/**", "~/.netrc", "~/.npmrc", "~/Library/**", "**/.env", "**/.env.*", "**/*.pem", "**/*.p12"]
        var all: [String: Any] = [
            "hooks": [
                "PreToolUse": [["matcher": "Bash|Monitor", "hooks": [look]] as [String: Any]],
                "PermissionRequest": [["matcher": "", "hooks": [ask]] as [String: Any]],
            ],
            "permissions": ["deny": secrets.flatMap { ["Read(\($0))", "Edit(\($0))"] }],
        ]
        if sandbox {
            all["sandbox"] = [
                "enabled": true, "failIfUnavailable": true, "allowUnsandboxedCommands": false, "autoAllowBashIfSandboxed": false,
                "filesystem": ["allowWrite": ["~/.npm", "~/.cache", "~/Library/Caches"]],
                "network": ["allowedDomains": ["registry.npmjs.org", "pypi.org", "files.pythonhosted.org"]],
            ] as [String: Any]
        }
        return (try? JSONSerialization.data(withJSONObject: all, options: [.prettyPrinted, .withoutEscapingSlashes])) ?? Data()
    }

    static func events(in line: Data) -> [Event] {
        guard let raw = try? JSONSerialization.jsonObject(with: line) as? [String: Any] else { return [] }
        switch raw["type"] as? String {
        case "system" where raw["subtype"] as? String == "init":
            return (raw["session_id"] as? String).map { [.session($0)] } ?? []
        case "assistant" where raw["parent_tool_use_id"] is NSNull || raw["parent_tool_use_id"] == nil:
            let parts = (raw["message"] as? [String: Any])?["content"] as? [[String: Any]] ?? []
            return parts.compactMap { part in
                if part["type"] as? String == "text", let text = part["text"] as? String, !text.isEmpty { return .doing(Telegram.clip(text, 280), file: nil) }
                guard part["type"] as? String == "tool_use", let tool = part["name"] as? String else { return nil }
                let input = part["input"] as? [String: Any] ?? [:]
                let file = ["Edit", "Write", "NotebookEdit"].contains(tool) ? (input["file_path"] ?? input["notebook_path"]) as? String : nil
                return .doing(describe(tool, input), file: file)
            }
        case "result":
            let failed = raw["is_error"] as? Bool ?? (raw["subtype"] as? String != "success")
            return [.finished(raw["result"] as? String ?? "", failed: failed)]
        case "rate_limit_event":
            guard let info = raw["rate_limit_info"] as? [String: Any] else { return [] }
            let date = (info["resetsAt"] as? NSNumber).map { Date(timeIntervalSince1970: $0.doubleValue) }
            if info["isUsingOverage"] as? Bool == true { return [.paid(date)] }
            return [info["status"] as? String == "rejected" ? .limit(date) : .clear]
        default: return []
        }
    }

    static func describe(_ tool: String, _ input: [String: Any]) -> String {
        for key in ["command", "file_path", "notebook_path", "url", "pattern", "query", "description"] {
            if let text = input[key] as? String, !text.isEmpty { return tool + ": " + Telegram.clip(text, 280) }
        }
        return tool
    }
}

enum Gate {
    static let flag = "--approve"
    static let patience = 1500.0

    struct Ask: Codable, Equatable {
        var tool: String
        var detail: String
        var session: String
        var cwd: String
    }

    static func wait(in folder: URL, input: Data, patience: Double = Gate.patience) -> Data {
        let id = UUID().uuidString
        let ask = folder.appendingPathComponent(id + ".json")
        let answer = folder.appendingPathComponent(id + ".answer")
        defer {
            try? FileManager.default.removeItem(at: ask)
            try? FileManager.default.removeItem(at: answer)
        }
        guard let request = read(input), let data = try? JSONEncoder().encode(request), (try? data.write(to: ask, options: .atomic)) != nil else {
            return reply(false, turkish ? "Kavra bu isteği telefona iletemedi." : "Kavra could not pass this to the phone.")
        }
        let end = Date().addingTimeInterval(patience)
        while Date() < end {
            if let text = try? String(contentsOf: answer, encoding: .utf8) {
                let yes = text == "yes"
                return reply(yes, turkish ? "Kullanıcı buna telefondan izin vermedi." : "The user did not allow this from the phone.")
            }
            Thread.sleep(forTimeInterval: 0.3)
        }
        return reply(false, turkish ? "Telefondan cevap gelmedi." : "No answer came from the phone.")
    }

    static func read(_ input: Data) -> Ask? {
        guard let raw = try? JSONSerialization.jsonObject(with: input) as? [String: Any], let tool = raw["tool_name"] as? String else { return nil }
        let fields = raw["tool_input"] as? [String: Any] ?? [:]
        // The whole wish, not only its title: a file is more than its name.
        let shown = ["command", "file_path", "notebook_path", "url", "content", "old_string", "new_string", "new_source"]
        var detail = shown.compactMap { fields[$0] as? String }.joined(separator: "\n")
        let all = Set(fields.keys).isSubset(of: shown + ["description", "timeout"])
        if detail.isEmpty || !all, let data = try? JSONSerialization.data(withJSONObject: fields, options: [.prettyPrinted, .sortedKeys]) { detail = String(decoding: data, as: UTF8.self) }
        return Ask(tool: tool, detail: visible(detail), session: raw["session_id"] as? String ?? "", cwd: raw["cwd"] as? String ?? "")
    }

    static func reply(_ yes: Bool, _ reason: String) -> Data {
        let decision: [String: Any] = yes ? ["behavior": "allow"] : ["behavior": "deny", "message": reason]
        return (try? JSONSerialization.data(withJSONObject: ["hookSpecificOutput": ["hookEventName": "PermissionRequest", "decision": decision] as [String: Any]])) ?? Data()
    }
}
