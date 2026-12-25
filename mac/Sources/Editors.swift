import Foundation

struct Spend {
    var key: String
    var date: Date
    var tokens: Tokens
}

enum Antigravity {
    static func fields(_ data: Data) -> [Int: [(number: UInt64, bytes: Data)]]? {
        var result: [Int: [(number: UInt64, bytes: Data)]] = [:]
        let bytes = [UInt8](data)
        var position = 0

        func varint() -> UInt64? {
            var value: UInt64 = 0
            var shift: UInt64 = 0
            while position < bytes.count, shift < 64 {
                let byte = bytes[position]
                position += 1
                value |= UInt64(byte & 0x7f) << shift
                if byte < 0x80 { return value }
                shift += 7
            }
            return nil
        }

        while position < bytes.count {
            guard let key = varint(), key >> 3 > 0, key >> 3 < 1 << 29 else { return nil }
            let field = Int(key >> 3)
            switch key & 7 {
            case 0:
                guard let value = varint() else { return nil }
                result[field, default: []].append((value, Data()))
            case 2:
                guard let length = varint(), length <= UInt64(bytes.count - position) else { return nil }
                result[field, default: []].append((0, Data(bytes[position..<position + Int(length)])))
                position += Int(length)
            case 1: position += 8
            case 5: position += 4
            default: return nil
            }
        }
        return result
    }

    static func call(_ row: Data) -> (id: String, date: Date?, step: Int?, tokens: Tokens)? {
        guard let root = fields(row), let chat = root[1].flatMap({ fields($0[0].bytes) }),
              let usage = chat[4].flatMap({ fields($0[0].bytes) }) else { return nil }
        func count(_ field: Int) -> Int { Int(min(usage[field]?.first?.number ?? 0, 1 << 40)) }
        let tokens = Tokens(input: count(2) + count(4), output: max(count(3), count(9) + count(10)), cached: count(5))
        guard tokens.fresh + tokens.cached > 0 else { return nil }
        let id = usage[11]?.first.flatMap { String(data: $0.bytes, encoding: .utf8) } ?? ""
        let start = chat[9].flatMap { fields($0[0].bytes) }?[4]?.first.flatMap { time($0.bytes) }
        var step: Int?
        if let first = root[2]?.first {
            step = first.bytes.isEmpty ? Int(min(first.number, 1 << 40)) : first.bytes.first.map(Int.init)
            if first.bytes.count > 1, let byte = first.bytes.first, byte >= 0x80 {
                step = Int(byte & 0x7f) | Int(first.bytes[first.bytes.startIndex + 1] & 0x7f) << 7
            }
        }
        return (id, start, step, tokens)
    }

    static func time(_ data: Data) -> Date? {
        guard let seconds = fields(data)?[1]?.first?.number, seconds > 1_600_000_000, seconds < 5_000_000_000 else { return nil }
        return Date(timeIntervalSince1970: Double(seconds))
    }

    static func read(_ base: Base, name: String, modified: Date) -> [Spend]? {
        var result: [Spend] = []
        let whole = base.ask("SELECT idx, data FROM gen_metadata ORDER BY idx") { row in
            guard let call = call(row.data(1)) else { return }
            var date = call.date
            if date == nil, let step = call.step {
                _ = base.ask("SELECT metadata FROM steps WHERE idx = ?", Int64(step)) { date = fields($0.data(0))?[1]?.first.flatMap { time($0.bytes) } }
            }
            let id = call.id.isEmpty ? "row\(row.number(0))" : call.id
            result.append(Spend(key: "antigravity:\(name):\(id)", date: date ?? modified, tokens: call.tokens))
        }
        return whole ? result : nil
    }
}

enum CursorHook {
    static let flag = "--count-cursor-tokens"

    static func line(from input: Data, now: Date) -> String? {
        guard let row = (try? JSONSerialization.jsonObject(with: input)) as? JSON,
              let id = row["generation_id"] as? String, id.count <= 80,
              id.allSatisfy({ $0.isLetter || $0.isNumber || $0 == "-" }) else { return nil }
        func count(_ name: String) -> Int { max(0, (row[name] as? NSNumber)?.intValue ?? 0) }
        let cached = count("cache_read_tokens")
        let input = max(0, count("input_tokens") - cached)
        let output = count("output_tokens")
        guard input + output + cached > 0 else { return nil }
        return "{\"id\":\"\(id)\",\"at\":\(Int(now.timeIntervalSince1970)),\"input\":\(input),\"output\":\(output),\"cached\":\(cached)}\n"
    }

    static func record(to log: URL) {
        if let line = line(from: FileHandle.standardInput.readDataToEndOfFile(), now: Date()) {
            try? FileManager.default.createDirectory(at: log.deletingLastPathComponent(), withIntermediateDirectories: true)
            if !FileManager.default.fileExists(atPath: log.path) { _ = FileManager.default.createFile(atPath: log.path, contents: nil) }
            if let handle = try? FileHandle(forWritingTo: log) {
                _ = try? handle.seekToEnd()
                try? handle.write(contentsOf: Data(line.utf8))
                try? handle.close()
            }
        }
        print("{}")
    }

    static func spends(in log: URL) -> [Spend] {
        guard let text = try? String(contentsOf: log, encoding: .utf8) else { return [] }
        return text.split(separator: "\n").compactMap { line in
            guard let row = (try? JSONSerialization.jsonObject(with: Data(line.utf8))) as? JSON,
                  let id = row["id"] as? String, let at = row["at"] as? Double else { return nil }
            func count(_ name: String) -> Int { (row[name] as? NSNumber)?.intValue ?? 0 }
            return Spend(key: "cursor:\(id)", date: Date(timeIntervalSince1970: at), tokens: Tokens(input: count("input"), output: count("output"), cached: count("cached")))
        }
    }

    static func hooks(_ old: Data?, command: String?) -> Data? {
        var root: JSON = ["version": 1]
        if let old {
            guard let found = (try? JSONSerialization.jsonObject(with: old)) as? JSON else { return nil }
            root = found
        }
        guard root["hooks"] == nil || root["hooks"] is JSON else { return nil }
        var hooks = root["hooks"] as? JSON ?? [:]
        guard hooks["stop"] == nil || hooks["stop"] is [JSON] else { return nil }
        let before = hooks["stop"] as? [JSON] ?? []
        var stop = before.filter { !(($0["command"] as? String) ?? "").hasSuffix(flag) }
        if let command { stop.append(["command": command, "timeout": 5]) }
        hooks["stop"] = stop.isEmpty ? nil : stop
        root["hooks"] = hooks
        return try? JSONSerialization.data(withJSONObject: root, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    }

    static func connect(_ on: Bool, home: URL, binary: String, backup: URL) -> Bool {
        let folder = home.appendingPathComponent(".cursor")
        let file = folder.appendingPathComponent("hooks.json")
        guard FileManager.default.fileExists(atPath: folder.path) else { return false }
        let old = try? Data(contentsOf: file)
        if old == nil, FileManager.default.fileExists(atPath: file.path) || !on { return false }
        if (try? FileManager.default.destinationOfSymbolicLink(atPath: file.path)) != nil { return false }
        let command = "'" + binary.replacingOccurrences(of: "'", with: "'\\''") + "' " + flag
        if on, let old, String(decoding: old, as: UTF8.self).contains(binary), String(decoding: old, as: UTF8.self).contains(flag) { return true }
        guard let next = hooks(old, command: on ? command : nil) else { return false }
        if let old, !FileManager.default.fileExists(atPath: backup.path) {
            try? FileManager.default.createDirectory(at: backup.deletingLastPathComponent(), withIntermediateDirectories: true)
            guard (try? old.write(to: backup)) != nil else { return false }
        }
        return (try? next.write(to: file, options: .atomic)) != nil
    }
}
