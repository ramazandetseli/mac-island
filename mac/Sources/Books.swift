import Foundation
import SQLite3

final class Base {
    private var base: OpaquePointer?

    private var copy: URL?

    init?(_ url: URL) {
        if open(url, "mode=ro") { return }
        let files = FileManager.default
        let desk = files.temporaryDirectory.appendingPathComponent("kavra-\(UUID().uuidString)")
        copy = desk
        guard (try? files.createDirectory(at: desk, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])) != nil,
              (try? files.copyItem(at: url, to: desk.appendingPathComponent("base"))) != nil else { return nil }
        try? files.copyItem(atPath: url.path + "-wal", toPath: desk.path + "/base-wal")
        guard open(desk.appendingPathComponent("base"), "mode=rw") else { return nil }
    }

    deinit {
        sqlite3_close(base)
        if let copy { try? FileManager.default.removeItem(at: copy) }
    }

    private func open(_ url: URL, _ way: String) -> Bool {
        let path = url.path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? url.path
        let access = way == "mode=ro" ? SQLITE_OPEN_READONLY : SQLITE_OPEN_READWRITE
        if sqlite3_open_v2("file:\(path)?\(way)", &base, access | SQLITE_OPEN_URI, nil) == SQLITE_OK {
            sqlite3_busy_timeout(base, 300)
            if sqlite3_exec(base, "SELECT count(*) FROM sqlite_master", nil, nil, nil) == SQLITE_OK { return true }
        }
        sqlite3_close(base)
        base = nil
        return false
    }

    struct Row {
        fileprivate let row: OpaquePointer?
        func number(_ at: Int32) -> Int64 { sqlite3_column_int64(row, at) }
        func text(_ at: Int32) -> String { sqlite3_column_text(row, at).map { String(cString: $0) } ?? "" }
        func data(_ at: Int32) -> Data { sqlite3_column_blob(row, at).map { Data(bytes: $0, count: Int(sqlite3_column_bytes(row, at))) } ?? Data() }
        func json(_ at: Int32) -> JSON { (try? JSONSerialization.jsonObject(with: data(at))) as? JSON ?? [:] }
    }

    func ask(_ question: String, _ number: Int64? = nil, each: (Row) -> Void) -> Bool {
        var row: OpaquePointer?
        defer { sqlite3_finalize(row) }
        guard sqlite3_prepare_v2(base, question, -1, &row, nil) == SQLITE_OK else { return false }
        if let number { sqlite3_bind_int64(row, 1, number) }
        while true {
            switch sqlite3_step(row) {
            case SQLITE_ROW: each(Row(row: row))
            case SQLITE_DONE: return true
            default: return false
            }
        }
    }
}

extension Antigravity {
    static func talk(_ base: Base) -> (prompt: String, date: Date?, turns: Int, folder: String)? {
        var prompt = ""
        var date: Date?
        var turns = 0
        var folder = ""
        _ = base.ask("SELECT count(*) FROM steps WHERE step_type = 14") { turns = Int($0.number(0)) }
        _ = base.ask("SELECT step_payload FROM steps WHERE step_type = 14 ORDER BY idx DESC LIMIT 1") { row in
            guard let root = fields(row.data(0)) else { return }
            let words = root[19]?.first.flatMap { fields($0.bytes) }
            prompt = words?[2]?.first.map { String(decoding: $0.bytes, as: UTF8.self) } ?? ""
            date = root[5]?.first.flatMap { fields($0.bytes) }?[1]?.first.flatMap { time($0.bytes) }
        }
        _ = base.ask("SELECT data FROM trajectory_metadata_blob LIMIT 1") { row in
            guard let root = fields(row.data(0)) else { return }
            let inner = root[1]?.first.flatMap { fields($0.bytes) }
            let links = ((root[7] ?? []) + (inner?[1] ?? [])).compactMap { String(data: $0.bytes, encoding: .utf8) }
            folder = links.first { $0.hasPrefix("file://") }.flatMap { URL(string: $0)?.path } ?? ""
        }
        let clean = prompt.trimmingCharacters(in: .whitespacesAndNewlines)
        return clean.isEmpty ? nil : (clean, date, turns, folder)
    }
}

enum OpenCode {
    static let log = ".local/share/opencode/opencode.db"

    static func read(_ url: URL, since: Date) -> (spends: [Spend], sessions: [Session])? {
        guard let base = Base(url) else { return nil }
        let start = Int64(since.timeIntervalSince1970 * 1000)
        var spends: [Spend] = []
        var events: [(time: Int64, session: String, folder: String, change: (inout Session, Date) -> Void)] = []
        func count(_ value: Any?) -> Int { (value as? NSNumber)?.intValue ?? 0 }
        let first = base.ask("""
            SELECT m.id, m.session_id, m.type, m.time_created, m.data, s.directory FROM session_message m JOIN session_v2 s ON s.id = m.session_id
            WHERE m.time_created >= ? AND s.parent_id IS NULL AND m.type IN ('user', 'assistant', 'idle')
            """, start) { row in
            let data = row.json(4)
            let kind = row.text(2)
            events.append((row.number(3), row.text(1), row.text(5), { session, time in
                if kind == "user", let text = data["text"] as? String { session.begin(text, at: time) }
                if kind == "idle" { session.done = true }
                session.date = max(session.date, time)
            }))
        }
        guard first else { return nil }
        _ = base.ask("SELECT id, time_created, data FROM session_message WHERE time_created >= ? AND type IN ('assistant', 'compaction')", start) { row in
            guard let raw = row.json(2)["tokens"] as? JSON else { return }
            let cache = raw["cache"] as? JSON
            let tokens = Tokens(input: count(raw["input"]) + count(cache?["write"]), output: count(raw["output"]) + count(raw["reasoning"]), cached: count(cache?["read"]))
            spends.append(Spend(key: "opencode:" + row.text(0), date: Date(timeIntervalSince1970: Double(row.number(1)) / 1000), tokens: tokens))
        }
        _ = base.ask("SELECT p.session_id, p.time_created, p.data, s.directory FROM session_part p JOIN session_v2 s ON s.id = p.session_id WHERE p.time_created >= ? AND s.parent_id IS NULL AND p.type = 'tool'", start) { row in
            let data = row.json(2)
            guard ["edit", "write"].contains(data["name"] as? String ?? ""), let input = (data["state"] as? JSON)?["input"] as? JSON,
                  let file = (input["filePath"] ?? input["path"]) as? String else { return }
            let old = (input["oldString"] as? String ?? "").split(separator: "\n").map { "- " + $0 }
            let new = (input["newString"] as? String ?? input["content"] as? String ?? "").split(separator: "\n").map { "+ " + $0 }
            events.append((row.number(1), row.text(0), row.text(3), { session, time in session.touch(file, (old + new).joined(separator: "\n"), at: time) }))
        }
        var sessions: [String: Session] = [:]
        for event in events.sorted(by: { $0.time < $1.time }) {
            var session = sessions[event.session] ?? Session(tool: .opencode, id: event.session, cwd: event.folder)
            event.change(&session, Date(timeIntervalSince1970: Double(event.time) / 1000))
            sessions[event.session] = session
        }
        return (spends, Array(sessions.values))
    }
}
