import Darwin
import SwiftUI

/// Something Claude Code waits for: a permission, or the answer to a question.
struct Ask: Codable, Equatable, Identifiable {
    struct Question: Codable, Equatable {
        struct Option: Codable, Equatable {
            var label: String
            var about: String
        }

        var text: String
        var many: Bool
        var options: [Option]
    }

    var id: String
    var process: Int32
    var tool: String
    var project: String
    var about: String
    var detail: String
    var deletes: Bool
    var questions: [Question]

    init?(_ input: Data, id: String = UUID().uuidString, process: Int32 = getpid()) {
        guard let raw = try? JSONSerialization.jsonObject(with: input) as? [String: Any], let tool = raw["tool_name"] as? String, tool != "ExitPlanMode" else { return nil }
        let fields = raw["tool_input"] as? [String: Any] ?? [:]
        func text(_ name: String) -> String { fields[name] as? String ?? "" }
        self.id = id
        self.process = process
        self.tool = tool
        project = ((raw["cwd"] as? String ?? "") as NSString).lastPathComponent
        about = text("description")
        deletes = Guard.deletes(text("command"))
        questions = []
        switch tool {
        case "AskUserQuestion":
            detail = ""
            questions = (fields["questions"] as? [[String: Any]] ?? []).compactMap { one in
                guard let text = one["question"] as? String, let options = one["options"] as? [[String: Any]], !options.isEmpty else { return nil }
                return Question(text: text, many: one["multiSelect"] as? Bool ?? false, options: options.map { .init(label: $0["label"] as? String ?? "", about: $0["description"] as? String ?? "") })
            }
            guard !questions.isEmpty, questions.count == (fields["questions"] as? [Any])?.count else { return nil }
        case "Bash": detail = text("command")
        case "Edit":
            func lines(_ name: String, _ sign: String) -> String { text(name).split(separator: "\n", omittingEmptySubsequences: false).map { sign + " " + $0 }.joined(separator: "\n") }
            detail = text("file_path") + "\n" + lines("old_string", "−") + "\n" + lines("new_string", "+")
        case "Write": detail = text("file_path") + "\n" + text("content")
        default:
            let known = ["url", "file_path", "notebook_path", "query"].map(text).filter { !$0.isEmpty }
            detail = known.joined(separator: "\n")
            if known.count != fields.count, let data = try? JSONSerialization.data(withJSONObject: fields, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]) { detail = String(decoding: data, as: UTF8.self) }
        }
        detail = visible(detail)
        about = visible(about)
    }

    var title: String {
        switch tool {
        case "Bash": return L("Claude wants to run a command", "Claude bir komut çalıştırmak istiyor")
        case "Edit", "MultiEdit", "NotebookEdit": return L("Claude wants to change a file", "Claude bir dosyayı değiştirmek istiyor")
        case "Write": return L("Claude wants to write a file", "Claude bir dosya yazmak istiyor")
        case "Read", "Glob", "Grep": return L("Claude wants to read your files", "Claude dosyalarını okumak istiyor")
        case "WebFetch", "WebSearch": return L("Claude wants to look on the web", "Claude internete bakmak istiyor")
        default:
            let name = tool.hasPrefix("mcp__") ? tool.dropFirst(5).replacingOccurrences(of: "__", with: ", ") : tool
            return L("Claude wants to use \(name)", "Claude \(name) aracını kullanmak istiyor")
        }
    }
}

/// Runs beside Claude Code's own question in the terminal. The first answer counts, whether it comes from there or from the notch.
enum Door {
    static let flag = "--door"
    static let job = "KAVRA_JOB"
    static let folder = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Kavra/door")

    struct Answer: Codable {
        /// Nothing here leaves the question to the terminal.
        var allow: Bool?
        var answers: [String: String]?
    }

    static func alive(_ process: Int32) -> Bool { process > 1 && kill(process, 0) == 0 }

    private static var host: Bool {
        (try? String(contentsOf: folder.appendingPathComponent("here"), encoding: .utf8)).flatMap { Int32($0) }.map(alive) ?? false
    }

    static func wait(_ input: Data) -> Data {
        // Jobs from the phone ask on the phone.
        guard ProcessInfo.processInfo.environment[job] == nil, host, let ask = Ask(input), let data = try? JSONEncoder().encode(ask) else { return Data() }
        let raw = try? JSONSerialization.jsonObject(with: input) as? [String: Any]
        let fields = raw?["tool_input"] as? [String: Any] ?? [:]
        let transcript = Transcript(path: raw?["transcript_path"] as? String ?? "", tool: ask.tool, input: fields)
        let file = folder.appendingPathComponent(ask.id + ".json")
        let answer = folder.appendingPathComponent(ask.id + ".answer")
        defer {
            try? FileManager.default.removeItem(at: file)
            try? FileManager.default.removeItem(at: answer)
        }
        guard (try? data.write(to: file, options: .atomic)) != nil else { return Data() }
        let claude = ancestor()
        let command = bare(ask.tool == "Bash" ? ask.detail : "")
        let before = claude.map(children) ?? []
        for step in 1...14_000 {
            Thread.sleep(forTimeInterval: 0.25)
            if let data = try? Data(contentsOf: answer) {
                return (try? JSONDecoder().decode(Answer.self, from: data)).map { reply($0, fields) } ?? Data()
            }
            guard step % 4 == 0 else { continue }
            if getppid() == 1 || !host || transcript.settled() { return Data() }
            // A command that was allowed in the terminal runs as a new process under Claude Code.
            if !command.isEmpty, let claude, children(of: claude).subtracting(before).contains(where: { bare(words(of: $0)).contains(command) }) { return Data() }
        }
        return Data()
    }

    static func reply(_ answer: Answer, _ fields: [String: Any]) -> Data {
        var decision: [String: Any]
        if let answers = answer.answers {
            decision = ["behavior": "allow", "updatedInput": fields.merging(["answers": answers]) { $1 }]
        } else if let allow = answer.allow {
            decision = allow ? ["behavior": "allow"] : ["behavior": "deny", "message": "The user pressed Refuse in Kavra."]
        } else {
            return Data()
        }
        return (try? JSONSerialization.data(withJSONObject: ["hookSpecificOutput": ["hookEventName": "PermissionRequest", "decision": decision] as [String: Any]])) ?? Data()
    }

    private static func about(_ process: Int32) -> (parent: Int32, name: String)? {
        var info = proc_bsdinfo()
        guard proc_pidinfo(process, PROC_PIDTBSDINFO, 0, &info, Int32(MemoryLayout<proc_bsdinfo>.size)) > 0 else { return nil }
        let name = withUnsafeBytes(of: info.pbi_comm) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        return (Int32(info.pbi_ppid), name)
    }

    /// Claude Code starts its helpers through a shell, so that one is skipped.
    private static func ancestor() -> Int32? {
        var process = getppid()
        while process > 1, let about = about(process) {
            if !["sh", "bash", "zsh", "dash"].contains(about.name) { return process }
            process = about.parent
        }
        return nil
    }

    private static func children(of process: Int32) -> Set<Int32> {
        var list = [Int32](repeating: 0, count: 512)
        let count = proc_listchildpids(process, &list, Int32(list.count * MemoryLayout<Int32>.size))
        return Set(list.prefix(max(0, min(Int(count), list.count))).filter { $0 > 0 })
    }

    /// The words a process was started with.
    private static func words(of process: Int32) -> String {
        var name = [CTL_KERN, KERN_PROCARGS2, process]
        var size = 0
        guard sysctl(&name, 3, nil, &size, nil, 0) == 0, size > 4 else { return "" }
        var buffer = [UInt8](repeating: 0, count: size)
        guard sysctl(&name, 3, &buffer, &size, nil, 0) == 0, size > 4 else { return "" }
        return String(decoding: buffer[4..<size], as: UTF8.self)
    }

    /// A command as it looks after a shell has wrapped it in its own quotes.
    private static func bare(_ text: String) -> String {
        String(text.unicodeScalars.filter { !"'\"\\".unicodeScalars.contains($0) && !CharacterSet.whitespacesAndNewlines.contains($0) })
    }

    // MARK: Claude Code's settings

    static func settings(_ old: Data?, command: String?) -> Data? {
        var root: [String: Any] = [:]
        if let old, !old.isEmpty {
            guard let found = (try? JSONSerialization.jsonObject(with: old)) as? [String: Any] else { return nil }
            root = found
        }
        guard root["hooks"] == nil || root["hooks"] is [String: Any] else { return nil }
        var hooks = root["hooks"] as? [String: Any] ?? [:]
        guard hooks["PermissionRequest"] == nil || hooks["PermissionRequest"] is [[String: Any]] else { return nil }
        var groups = (hooks["PermissionRequest"] as? [[String: Any]] ?? []).filter { group in
            !(group["hooks"] as? [[String: Any]] ?? []).contains { ($0["command"] as? String ?? "").contains(" " + flag) }
        }
        if let command { groups.append(["matcher": "", "hooks": [["type": "command", "command": command, "timeout": 3600] as [String: Any]]]) }
        hooks["PermissionRequest"] = groups.isEmpty ? nil : groups
        root["hooks"] = hooks.isEmpty ? nil : hooks
        return try? JSONSerialization.data(withJSONObject: root, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    }

    static func connect(_ on: Bool, home: URL, binary: String, backup: URL) -> Bool {
        let file = home.appendingPathComponent(".claude/settings.json")
        let files = FileManager.default
        guard files.fileExists(atPath: file.deletingLastPathComponent().path) else { return false }
        let old = try? Data(contentsOf: file)
        if old == nil { guard on, !files.fileExists(atPath: file.path) else { return !on } }
        if (try? files.destinationOfSymbolicLink(atPath: file.path)) != nil { return false }
        // If Kavra is deleted, the line does nothing instead of failing.
        let program = "'" + binary.replacingOccurrences(of: "'", with: "'\\''") + "'"
        let command = "if [ -x \(program) ]; then exec \(program) \(flag); fi"
        guard let next = settings(old, command: on ? command : nil) else { return false }
        func same(_ data: Data?) -> NSDictionary? { data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? NSDictionary }
        if let old, same(old) == same(next) { return true }
        if let old, on {
            try? files.createDirectory(at: backup.deletingLastPathComponent(), withIntermediateDirectories: true)
            guard (try? old.write(to: backup, options: .atomic)) != nil else { return false }
        }
        return (try? next.write(to: file, options: .atomic)) != nil
    }
}

/// Finds out from Claude Code's own log whether the terminal has already answered.
struct Transcript {
    var path: String
    var tool: String
    var input: [String: Any]

    func settled() -> Bool {
        guard let handle = FileHandle(forReadingAtPath: path) else { return false }
        defer { try? handle.close() }
        let size = (try? handle.seekToEnd()) ?? 0
        try? handle.seek(toOffset: size > 400_000 ? size - 400_000 : 0)
        guard let data = try? handle.readToEnd() else { return false }
        return Self.settled(String(decoding: data, as: UTF8.self), tool: tool, input: input)
    }

    static func settled(_ text: String, tool: String, input: [String: Any]) -> Bool {
        var call: String?
        var done = Set<String>()
        for line in text.split(separator: "\n") where line.contains("tool_") {
            guard let row = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else { continue }
            for part in (row["message"] as? [String: Any])?["content"] as? [[String: Any]] ?? [] {
                if part["type"] as? String == "tool_use", part["name"] as? String == tool, let id = part["id"] as? String, (part["input"] as? NSDictionary)?.isEqual(to: input) == true { call = id }
                if part["type"] as? String == "tool_result", let id = part["tool_use_id"] as? String { done.insert(id) }
            }
        }
        return call.map(done.contains) ?? false
    }
}

struct DoorView: View {
    @ObservedObject var store: Store

    static func height(_ ask: Ask, _ page: Int) -> CGFloat {
        guard ask.questions.indices.contains(page) else {
            return 108 + box(ask) + (ask.about.isEmpty ? 0 : 20)
        }
        let question = ask.questions[page]
        return 88 + (question.text.count > 62 ? 18 : 0) + question.options.reduce(0) { $0 + row($1) + 6 }
    }

    private static func row(_ option: Ask.Question.Option) -> CGFloat { option.about.isEmpty ? 32 : 46 }

    private static func box(_ ask: Ask) -> CGFloat {
        CGFloat(min(lines(ask), 8)) * 15 + 18
    }

    private static func lines(_ ask: Ask) -> Int {
        max(1, ask.detail.split(separator: "\n", omittingEmptySubsequences: false).reduce(0) { $0 + 1 + $1.count / 64 })
    }

    var body: some View {
        if let ask = store.asks.first {
            VStack(alignment: .leading, spacing: 10) {
                if ask.questions.indices.contains(store.doorPage) {
                    question(ask, ask.questions[store.doorPage])
                } else {
                    permission(ask)
                }
            }
            .padding(.horizontal, 22)
            .padding(.top, 8)
            .padding(.bottom, 18)
            .id(ask.id + "\(store.doorPage)")
            .transition(.opacity)
        }
    }

    @ViewBuilder private func permission(_ ask: Ask) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(ask.deletes ? L("Careful: this command can delete files", "Dikkat: bu komut dosya silebilir") : ask.title)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(ask.deletes ? Color.ember : Color.light)
            if !ask.about.isEmpty { Text(ask.about).font(.system(size: 12)).foregroundStyle(Color.dim).lineLimit(1) }
        }
        Group {
            if Self.lines(ask) > 8 { ScrollView { detail(ask) } } else { detail(ask) }
        }
        .frame(height: Self.box(ask), alignment: .top)
        .background(RoundedRectangle(cornerRadius: 9).fill(Color.white.opacity(0.08)))
        Spacer(minLength: 0)
        HStack(spacing: 8) {
            Button(ask.deletes && store.sure ? L("Yes, it may delete", "Eminim, silebilir") : L("Allow", "İzin ver")) { store.allow(ask) }.buttonStyle(Pill(strong: !ask.deletes))
            Button(L("Refuse", "Reddet")) { store.answer(ask, .init(allow: false)) }.buttonStyle(Pill(strong: ask.deletes))
            Spacer(minLength: 0)
            Button(L("Answer in the terminal", "Terminalde cevapla")) { store.answer(ask, .init()) }.buttonStyle(Pill(strong: false))
        }
    }

    private func detail(_ ask: Ask) -> some View {
        Text(ask.detail)
            .font(.system(size: 12, design: .monospaced))
            .foregroundStyle(Color.light)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(9)
    }

    @ViewBuilder private func question(_ ask: Ask, _ question: Ask.Question) -> some View {
        Text(question.text)
            .font(.system(size: 15, weight: .semibold))
            .foregroundStyle(Color.light)
            .lineLimit(2)
            .minimumScaleFactor(0.85)
        VStack(spacing: 6) {
            ForEach(question.options.indices, id: \.self) { index in
                let option = question.options[index]
                let on = store.ticks.contains(index)
                Button { store.tick(index, ask, question) } label: {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(option.label).font(.system(size: 13, weight: .medium)).foregroundStyle(on ? Color.ice : Color.light)
                        if !option.about.isEmpty { Text(option.about).font(.system(size: 11)).foregroundStyle(Color.dim) }
                    }
                    .lineLimit(1)
                    .padding(.horizontal, 12)
                    .frame(maxWidth: .infinity, minHeight: Self.row(option), alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: 10).fill(on ? Color.ice.opacity(0.22) : Color.white.opacity(0.09)))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        Spacer(minLength: 0)
        HStack(spacing: 8) {
            if question.many { Button(L("Done", "Tamam")) { store.answered(ask, question) }.buttonStyle(Pill(strong: true)).disabled(store.ticks.isEmpty) }
            Spacer(minLength: 0)
            Button(L("Answer in the terminal", "Terminalde cevapla")) { store.answer(ask, .init()) }.buttonStyle(Pill(strong: false))
        }
    }
}
