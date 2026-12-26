import Foundation

enum Tool: String, CaseIterable, Codable {
    case claude, codex, antigravity, cursor, opencode, copilot, gemini

    var title: String {
        switch self {
        case .claude: return "Claude"
        case .codex: return "Codex"
        case .gemini: return "Gemini"
        case .antigravity: return "Antigravity"
        case .cursor: return "Cursor"
        case .opencode: return "OpenCode"
        case .copilot: return "Copilot"
        }
    }

    /// The name beside the tokens. Claude's are only those of Claude Code; its chats leave none.
    var counted: String { self == .claude ? "Claude Code" : title }

    var homes: [String] {
        switch self {
        case .claude: return [".claude/projects"]
        case .codex: return [".codex/sessions"]
        case .gemini: return [".gemini/tmp"]
        case .antigravity: return LogReader.antigravity.map { ".gemini/" + $0 }
        case .cursor: return [".cursor"]
        case .opencode: return [OpenCode.log]
        case .copilot: return [".copilot/session-state"]
        }
    }
}

struct Tokens: Equatable {
    var input = 0
    var output = 0
    var cached = 0

    var fresh: Int { input + output }

    static func + (a: Tokens, b: Tokens) -> Tokens {
        Tokens(input: a.input + b.input, output: a.output + b.output, cached: a.cached + b.cached)
    }
}

struct Edit: Equatable {
    var file: String
    var text: String
}

struct Session: Equatable {
    var tool: Tool
    var id: String
    var cwd = ""
    var prompt = ""
    var files: [String] = []
    var edits: [Edit] = []
    var date = Date.distantPast
    var done = false
    var turn = 0
    var editTurn = -1

    var key: String { tool.rawValue + id }

    var project: String {
        cwd.isEmpty ? tool.title : (cwd as NSString).lastPathComponent
    }

    var resume: String {
        let folder = "'" + cwd.replacingOccurrences(of: "'", with: "'\\''") + "'"
        switch tool {
        case .claude: return "cd \(folder) && claude --resume \(id)"
        case .codex: return "cd \(folder) && codex resume \(id)"
        case .gemini: return "cd \(folder) && gemini --resume"
        case .opencode: return "cd \(folder) && opencode --session \(id)"
        case .copilot: return "cd \(folder) && copilot --resume=\(id)"
        case .antigravity, .cursor: return "cd \(folder)"
        }
    }

    mutating func begin(_ text: String, at time: Date) {
        prompt = String(text.trimmingCharacters(in: .whitespacesAndNewlines).prefix(400))
        files = []
        done = false
        turn += 1
        date = max(date, time)
    }

    mutating func touch(_ file: String, _ text: String, at time: Date) {
        if editTurn != turn {
            edits = []
            editTurn = turn
        }
        let name = file.hasPrefix(cwd + "/") ? String(file.dropFirst(cwd.count + 1)) : file
        files.removeAll { $0 == name }
        files.append(name)
        if edits.count < 12, !isPrivate(name) {
            edits.append(Edit(file: name, text: String(text.prefix(1500))))
        }
        date = max(date, time)
    }
}

struct Snapshot: Equatable {
    var today: [Tool: Tokens] = [:]
    var week = [Int](repeating: 0, count: 7)
    var sessions: [Session] = []
    var found: [Tool] = []
    var spent: [Tool: Int] = [:]
    /// When each tool last used tokens.
    var last: [Tool: Date] = [:]
    var codex: Left?

    func recent(_ limit: Int) -> [Session] {
        var seen: Set<Tool> = []
        let newest = sessions.filter { seen.insert($0.tool).inserted }.prefix(limit)
        let rest = sessions.filter { !newest.contains($0) }.prefix(limit - newest.count)
        return (newest + rest).sorted { $0.date > $1.date }
    }

    var total: Int { today.values.reduce(0) { $0 + $1.fresh } }
    var latest: Session? { sessions.first }
}

func isPrivate(_ path: String) -> Bool {
    let name = (path as NSString).lastPathComponent.lowercased()
    let hidden = [".pem", ".key", ".p8", ".p12", ".keystore", ".jks"]
    return name.hasPrefix(".env") || name.contains("secret") || name.contains("credential")
        || hidden.contains { name.hasSuffix($0) }
}

private func pool<T>(_ work: () -> T) -> T {
    #if canImport(ObjectiveC)
    return autoreleasepool(invoking: work)
    #else
    return work()
    #endif
}

typealias JSON = [String: Any]

final class LogReader {
    private struct Usage {
        var tool: Tool
        var day: Date
        var tokens: Tokens
        var time: Date
    }

    private struct Cursor {
        var offset: UInt64 = 0
        var rest = Data()
        var modified = Date.distantPast
        var codexTotal = -1
        var count = 0
    }

    private let home: URL
    private let ignored: String
    private var cursors: [String: Cursor] = [:]
    private var usage: [String: Usage] = [:]
    private var sessions: [String: Session] = [:]
    private var codexLeft: Left?
    private var limitsSeen = Date.distantPast
    private var seenGemini: Set<String> = []
    private var opened: [String: Date] = [:]
    static let antigravity = ["antigravity", "antigravity-ide", "antigravity-cli", "antigravity-acp"]
    static let claudeApp = "Library/Application Support/Claude/local-agent-mode-sessions"
    static let cursorLog = "Library/Application Support/Kavra/cursor.jsonl"
    private let precise = ISO8601DateFormatter()
    private let plain = ISO8601DateFormatter()
    private let calendar = Calendar.current

    init(home: URL, ignored: String) {
        self.home = home
        self.ignored = ignored
        precise.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
    }

    func read(now: Date = Date()) -> Snapshot {
        let today = calendar.startOfDay(for: now)
        let oldest = calendar.date(byAdding: .day, value: -6, to: today) ?? today
        let roots: [(Tool, String)] = [
            (.claude, ".claude/projects"),
            (.codex, ".codex/sessions"),
            (.gemini, ".gemini/tmp"),
            (.copilot, ".copilot/session-state"),
        ]
        for (tool, path) in roots {
            for file in logs(in: home.appendingPathComponent(path), since: oldest) {
                if tool == .gemini, !file.url.path.contains("/chats/") { continue }
                scan(file.url, tool: tool, modified: file.modified)
            }
        }
        for room in rooms(now) {
            for file in logs(in: room, since: oldest) { scan(file.url, tool: .claude, modified: file.modified) }
        }
        for file in conversations(since: oldest) where opened[file.url.path] != file.modified {
            let name = file.url.deletingPathExtension().lastPathComponent
            guard let base = Base(file.url), let spends = Antigravity.read(base, name: name, modified: file.modified) else { continue }
            opened[file.url.path] = file.modified
            for spend in spends { record(spend.key, .antigravity, spend.date, spend.tokens) }
            guard let talk = Antigravity.talk(base) else { continue }
            var session = Session(tool: .antigravity, id: name, cwd: talk.folder)
            session.prompt = String(talk.prompt.prefix(400))
            session.turn = talk.turns
            session.date = max(talk.date ?? .distantPast, spends.map(\.date).max() ?? .distantPast)
            sessions[file.url.path] = session
        }
        let log = home.appendingPathComponent(LogReader.cursorLog)
        let changed = (try? FileManager.default.attributesOfItem(atPath: log.path)[.modificationDate]) as? Date
        if let changed, opened[log.path] != changed {
            opened[log.path] = changed
            for spend in CursorHook.spends(in: log) { record(spend.key, .cursor, spend.date, spend.tokens) }
        }
        let shelf = home.appendingPathComponent(OpenCode.log)
        let edited = ["", "-wal"].compactMap { (try? FileManager.default.attributesOfItem(atPath: shelf.path + $0)[.modificationDate]) as? Date }.max()
        if let edited, edited >= oldest, opened[shelf.path] != edited, let book = OpenCode.read(shelf, since: oldest) {
            opened[shelf.path] = edited
            for spend in book.spends { record(spend.key, .opencode, spend.date, spend.tokens) }
            for session in book.sessions { sessions["opencode:" + session.id] = session }
        }
        for (key, session) in sessions where session.tool == .antigravity { sessions[key]?.done = now.timeIntervalSince(session.date) > 45 }
        usage = usage.filter { $0.value.day >= oldest }

        var result = Snapshot()
        result.codex = codexLeft
        for item in usage.values {
            let ago = calendar.dateComponents([.day], from: item.day, to: today).day ?? 0
            if ago == 0 {
                result.today[item.tool] = (result.today[item.tool] ?? Tokens()) + item.tokens
            }
            if (0...6).contains(ago) {
                result.week[6 - ago] += item.tokens.fresh
                result.spent[item.tool, default: 0] += item.tokens.fresh
                result.last[item.tool] = max(result.last[item.tool] ?? .distantPast, item.time)
            }
        }
        result.found = Tool.allCases.filter { tool in result.spent[tool] != nil || tool.homes.contains { FileManager.default.fileExists(atPath: home.appendingPathComponent($0).path) } }
        result.sessions = sessions.values
            .filter { !$0.prompt.isEmpty && $0.cwd != ignored }
            .sorted { $0.date > $1.date }
        return result
    }

    private var known: (rooms: [URL], date: Date) = ([], .distantPast)

    /// The Claude app gives each task that works on this Mac a folder of its own, with the same logs in it.
    private func rooms(_ now: Date) -> [URL] {
        if now.timeIntervalSince(known.date) < 30 { return known.rooms }
        let files = FileManager.default
        var level = [home.appendingPathComponent(LogReader.claudeApp)]
        for _ in 0..<3 { level = level.flatMap { (try? files.contentsOfDirectory(at: $0, includingPropertiesForKeys: nil)) ?? [] } }
        known = (level.map { $0.appendingPathComponent(".claude/projects") }.filter { files.fileExists(atPath: $0.path) }, now)
        return known.rooms
    }

    /// Counts for the check, and nothing of what was written: how many files, how new, and the tokens of each day.
    func inventory(now: Date = Date()) -> String {
        _ = read(now: now)
        var lines: [String] = []
        for root in [home.appendingPathComponent(".claude/projects")] + rooms(now) {
            let all = logs(in: root, since: .distantPast)
            let newest = all.last.map { Int(now.timeIntervalSince($0.modified) / 60) }
            lines.append("  \(root == home.appendingPathComponent(".claude/projects") ? "claude code" : "claude app"): \(all.count) files, newest \(newest.map { "\($0) min ago" } ?? "-")")
        }
        let days = Dictionary(grouping: usage.values.filter { $0.tool == .claude }) { calendar.dateComponents([.day], from: $0.day, to: calendar.startOfDay(for: now)).day ?? 0 }
        for (ago, items) in days.sorted(by: { $0.key < $1.key }) {
            let sum = items.reduce(Tokens()) { $0 + $1.tokens }
            lines.append("  \(ago) days ago: \(items.count) answers, in \(sum.input), out \(sum.output), cached \(sum.cached)")
        }
        return lines.joined(separator: "\n")
    }

    private func conversations(since: Date) -> [(url: URL, modified: Date)] {
        var found: [(url: URL, modified: Date)] = []
        for app in Self.antigravity {
            for part in ["conversations", "implicit"] {
                let folder = home.appendingPathComponent(".gemini/\(app)/\(part)")
                for name in (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [] where name.hasSuffix(".db") {
                    let url = folder.appendingPathComponent(name)
                    let times = ["", "-wal"].compactMap {
                        (try? FileManager.default.attributesOfItem(atPath: url.path + $0)[.modificationDate]) as? Date
                    }
                    if let modified = times.max(), modified >= since { found.append((url, modified)) }
                }
            }
        }
        return found
    }

    private func logs(in root: URL, since: Date) -> [(url: URL, modified: Date)] {
        let keys: [URLResourceKey] = [.contentModificationDateKey]
        guard let walker = FileManager.default.enumerator(at: root, includingPropertiesForKeys: keys) else { return [] }
        var found: [(url: URL, modified: Date)] = []
        for case let url as URL in walker where ["jsonl", "json"].contains(url.pathExtension) {
            let modified = (try? url.resourceValues(forKeys: Set(keys)))?.contentModificationDate ?? .distantPast
            if modified >= since { found.append((url, modified)) }
        }
        return found.sorted { $0.modified < $1.modified }
    }

    private func scan(_ url: URL, tool: Tool, modified: Date) {
        let path = url.path
        var cursor = cursors[path] ?? Cursor()
        guard modified != cursor.modified else { return }
        defer { cursors[path] = cursor }
        cursor.modified = modified

        if url.pathExtension == "json" {
            guard tool == .gemini,
                  let data = try? Data(contentsOf: url),
                  let root = (try? JSONSerialization.jsonObject(with: data)) as? JSON else { return }
            gemini(root["messages"] as? [JSON] ?? [], url: url)
            return
        }

        guard let handle = try? FileHandle(forReadingFrom: url) else { return }
        defer { try? handle.close() }
        let size = (try? handle.seekToEnd()) ?? 0
        if size < cursor.offset {
            cursor.offset = 0
            cursor.rest = Data()
        }
        try? handle.seek(toOffset: cursor.offset)

        var more = true
        while more {
            more = pool {
                guard let chunk = try? handle.read(upToCount: 1 << 22), !chunk.isEmpty else { return false }
                cursor.offset += UInt64(chunk.count)
                var lines = (cursor.rest + chunk).split(separator: 10, omittingEmptySubsequences: false)
                cursor.rest = Data(lines.removeLast())
                for line in lines where !line.isEmpty {
                    parse(line, url: url, tool: tool, cursor: &cursor)
                }
                return true
            }
        }
    }

    private func parse(_ line: Data, url: URL, tool: Tool, cursor: inout Cursor) {
        if tool == .claude, line.range(of: Data("\"tool_use_id\"".utf8)) != nil,
           line.range(of: Data("\"bashEditDiff\"".utf8)) == nil { return }
        guard let row = (try? JSONSerialization.jsonObject(with: line)) as? JSON else { return }
        switch tool {
        case .claude: claude(row, url: url)
        case .codex: codex(row, url: url, cursor: &cursor)
        case .gemini:
            let set = (row["$set"] as? JSON)?["messages"] as? [JSON]
            gemini(set ?? [row], url: url)
        case .copilot: copilot(row, url: url)
        case .antigravity, .cursor, .opencode: break
        }
    }

    private func copilot(_ row: JSON, url: URL) {
        guard let body = row["data"] as? JSON else { return }
        let time = date(row["timestamp"])
        var session = sessions[url.path] ?? Session(tool: .copilot, id: url.deletingLastPathComponent().lastPathComponent)
        defer { sessions[url.path] = session }
        switch row["type"] as? String {
        case "session.start":
            session.id = body["sessionId"] as? String ?? session.id
            session.cwd = (body["context"] as? JSON)?["cwd"] as? String ?? session.cwd
        case "user.message":
            if let text = body["content"] as? String, !text.isEmpty { session.begin(text, at: time) }
        case "session.usage_record":
            guard let raw = body["usage"] as? JSON else { return }
            let cached = int(raw["cacheReadTokens"])
            record("copilot:\(url.path):\(row["id"] as? String ?? "\(time.timeIntervalSince1970)")", .copilot, time,
                   Tokens(input: max(0, int(raw["inputTokens"]) - cached), output: int(raw["outputTokens"]), cached: cached))
            session.date = max(session.date, time)
        case "tool.execution_start":
            guard ["edit", "create"].contains(body["toolName"] as? String ?? ""), let input = body["arguments"] as? JSON, let file = input["path"] as? String else { return }
            session.touch(file, input["new_str"] as? String ?? input["file_text"] as? String ?? "", at: time)
        case "assistant.turn_end", "session.shutdown": session.done = true
        case "assistant.turn_start": session.done = false
        default: break
        }
    }

    private func claude(_ row: JSON, url: URL) {
        guard let message = row["message"] as? JSON else { return }
        let time = date(row["timestamp"])
        let type = row["type"] as? String

        if type == "assistant", let raw = message["usage"] as? JSON {
            let tokens = Tokens(
                input: int(raw["input_tokens"]) + int(raw["cache_creation_input_tokens"]),
                output: int(raw["output_tokens"]),
                cached: int(raw["cache_read_input_tokens"])
            )
            let id = message["id"] as? String ?? row["uuid"] as? String ?? ""
            let key = "claude:\(id):\(row["requestId"] as? String ?? "")"
            if tokens.output >= usage[key]?.tokens.output ?? 0 {
                record(key, .claude, time, tokens)
            }
        }

        let side = row["isSidechain"] as? Bool ?? false
        if side || url.path.contains("/subagents/") { return }

        let id = row["sessionId"] as? String ?? url.deletingPathExtension().lastPathComponent
        var session = sessions[url.path] ?? Session(tool: .claude, id: id)
        if session.cwd.isEmpty { session.cwd = row["cwd"] as? String ?? "" }

        if type == "user", let diff = (row["toolUseResult"] as? JSON)?["bashEditDiff"] as? JSON {
            let files = diff["files"] as? [JSON] ?? []
            for item in files {
                guard let file = item["filePath"] as? String else { continue }
                let lines = (item["hunks"] as? [JSON] ?? []).flatMap { $0["lines"] as? [String] ?? [] }
                session.touch(file, lines.joined(separator: "\n"), at: time)
            }
        } else if type == "user" {
            let hidden = row["isMeta"] as? Bool ?? false || row["isCompactSummary"] as? Bool ?? false
            let text = plainText(message["content"])
            if hidden || text.isEmpty { return }
            if text.hasPrefix("[Request interrupted") {
                session.done = true
            } else {
                session.begin(text, at: time)
            }
        } else if type == "assistant" {
            for block in message["content"] as? [JSON] ?? [] where block["type"] as? String == "tool_use" {
                let input = block["input"] as? JSON ?? [:]
                guard let file = input["file_path"] as? String else { continue }
                switch block["name"] as? String {
                case "Edit": session.touch(file, change(input), at: time)
                case "MultiEdit":
                    let all = (input["edits"] as? [JSON] ?? []).map(change).joined(separator: "\n")
                    session.touch(file, all, at: time)
                case "Write": session.touch(file, input["content"] as? String ?? "", at: time)
                default: break
                }
            }
            if let reason = message["stop_reason"] as? String { session.done = reason == "end_turn" }
            session.date = max(session.date, time)
        }
        sessions[url.path] = session
    }

    private func codex(_ row: JSON, url: URL, cursor: inout Cursor) {
        guard let body = row["payload"] as? JSON else { return }
        let time = date(row["timestamp"])
        var session = sessions[url.path] ?? Session(tool: .codex, id: "")
        defer { sessions[url.path] = session }

        switch row["type"] as? String {
        case "session_meta":
            if session.id.isEmpty { session.id = body["id"] as? String ?? "" }
            if session.cwd.isEmpty { session.cwd = body["cwd"] as? String ?? "" }
        case "turn_context":
            if let cwd = body["cwd"] as? String { session.cwd = cwd }
        case "event_msg":
            switch body["type"] as? String {
            case "user_message":
                let text = body["message"] as? String ?? ""
                session.begin(text.components(separatedBy: "## My request for Codex:").last ?? text, at: time)
            case "task_complete", "turn_complete", "turn_aborted":
                session.done = true
                session.date = max(session.date, time)
            case "token_count":
                if let limits = body["rate_limits"] as? JSON, time >= limitsSeen, let left = Left(codex: limits, at: time) {
                    codexLeft = left
                    limitsSeen = time
                }
                guard let info = body["info"] as? JSON, let last = info["last_token_usage"] as? JSON else { return }
                let total = int((info["total_token_usage"] as? JSON)?["total_tokens"])
                if total == cursor.codexTotal { return }
                cursor.codexTotal = total
                cursor.count += 1
                let cached = int(last["cached_input_tokens"])
                let tokens = Tokens(
                    input: max(0, int(last["input_tokens"]) - cached),
                    output: int(last["output_tokens"]),
                    cached: cached
                )
                record("codex:\(url.path):\(cursor.count)", .codex, time, tokens)
            default: break
            }
        case "response_item":
            guard body["name"] as? String == "apply_patch", let patch = body["input"] as? String else { return }
            for (file, text) in split(patch: patch) { session.touch(file, text, at: time) }
        default: break
        }
    }

    private func gemini(_ messages: [JSON], url: URL) {
        let folder = url.deletingLastPathComponent().deletingLastPathComponent()
        var session = sessions[url.path] ?? Session(tool: .gemini, id: url.deletingPathExtension().lastPathComponent)
        if session.cwd.isEmpty {
            let root = try? String(contentsOf: folder.appendingPathComponent(".project_root"), encoding: .utf8)
            session.cwd = root?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        }
        for message in messages {
            guard let id = message["id"] as? String, let type = message["type"] as? String else { continue }
            let key = "gemini:\(url.path):\(id)"
            let time = date(message["timestamp"])
            if type == "user" {
                let text = plainText(message["content"])
                if !text.isEmpty, seenGemini.insert(key).inserted { session.begin(text, at: time) }
            } else if type == "gemini" {
                if let raw = message["tokens"] as? JSON {
                    let cached = int(raw["cached"])
                    let tokens = Tokens(
                        input: max(0, int(raw["input"]) - cached) + int(raw["tool"]),
                        output: int(raw["output"]) + int(raw["thoughts"]),
                        cached: cached
                    )
                    record(key, .gemini, time, tokens)
                }
                let calls = message["toolCalls"] as? [JSON] ?? []
                for call in calls {
                    let args = call["args"] as? JSON ?? [:]
                    guard let file = args["file_path"] as? String,
                          let callID = call["id"] as? String,
                          ["replace", "write_file"].contains(call["name"] as? String ?? ""),
                          seenGemini.insert(key + callID).inserted else { continue }
                    session.touch(file, args["content"] as? String ?? change(args), at: time)
                }
                session.done = calls.isEmpty && !plainText(message["content"]).isEmpty
                session.date = max(session.date, time)
            }
        }
        sessions[url.path] = session
    }

    private func record(_ key: String, _ tool: Tool, _ time: Date, _ tokens: Tokens) {
        let day = usage[key]?.day ?? calendar.startOfDay(for: time)
        usage[key] = Usage(tool: tool, day: day, tokens: tokens, time: time)
    }

    private func change(_ input: JSON) -> String {
        let old = (input["old_string"] as? String ?? "").split(separator: "\n").map { "- " + $0 }
        let new = (input["new_string"] as? String ?? "").split(separator: "\n").map { "+ " + $0 }
        return (old + new).joined(separator: "\n")
    }

    private func split(patch: String) -> [(String, String)] {
        var result: [(String, String)] = []
        for line in patch.components(separatedBy: "\n") {
            if let mark = ["*** Update File: ", "*** Add File: "].first(where: { line.hasPrefix($0) }) {
                result.append((String(line.dropFirst(mark.count)), ""))
            } else if !line.hasPrefix("***"), !result.isEmpty {
                result[result.count - 1].1 += line + "\n"
            }
        }
        return result
    }

    private func plainText(_ content: Any?) -> String {
        let parts: [String]
        if let text = content as? String {
            parts = [text]
        } else {
            parts = (content as? [JSON] ?? []).compactMap { $0["text"] as? String }
        }
        return parts.filter { !$0.hasPrefix("<") }.joined(separator: "\n")
    }

    private func date(_ value: Any?) -> Date {
        guard let text = value as? String else { return .distantPast }
        return precise.date(from: text) ?? plain.date(from: text) ?? .distantPast
    }

    private func int(_ value: Any?) -> Int {
        (value as? NSNumber)?.intValue ?? 0
    }
}
