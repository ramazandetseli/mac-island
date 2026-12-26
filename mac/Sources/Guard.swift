import Foundation

/// Letters that nobody sees, or that turn a line around, could hide what a command really does. So they are named.
func visible(_ text: String) -> String {
    var shown = ""
    for letter in text.replacingOccurrences(of: "\r\n", with: "\n").unicodeScalars {
        let hides: Bool
        switch letter.value {
        case 9, 10: hides = false
        case 0..<32, 127..<160, 0x200B...0x200F, 0x2028...0x202E, 0x2060...0x206F, 0xFEFF, 0xE0000...0xE007F: hides = true
        default: hides = false
        }
        if hides { shown += String(format: "⟨%04X⟩", letter.value) } else { shown.unicodeScalars.append(letter) }
    }
    return shown
}

enum Guard {
    static let flag = "--guard"

    private static let patterns = [
        "(^|[^\\w.-])(rm|rmdir|unlink|shred|srm|trash|truncate|mkfs\\S*|diskutil|sudo|doas|dd)(\\s|;|&|\\||\\)|$)",
        "\\s-delete\\b",
        "\\bgit\\b[^;&|]*\\b(clean|restore)\\b",
        "\\bgit\\b[^;&|]*\\breset\\b[^;&|]*--(hard|merge)",
        "\\bgit\\b[^;&|]*\\bcheckout\\b[^;&|]*\\s(--|\\.|-f|--force)(\\s|$)",
        "\\bgit\\b[^;&|]*\\bstash\\s+(drop|clear)",
        "\\bgit\\b[^;&|]*\\bbranch\\b[^;&|]*\\s(-D|-d|--delete)",
        "\\bgit\\b[^;&|]*\\bpush\\b[^;&|]*(\\s-f\\b|--force|--delete|--mirror)",
        "\\bos\\.(remove|unlink|rmdir|removedirs)\\b|\\brmtree\\b|\\.unlink\\(|\\b(rm|rmdir|unlink)Sync\\b|\\bfs(\\.promises)?\\.(rm|rmdir|unlink)\\b|\\bremoveItem\\b|\\bFile\\.delete\\b|\\bFileUtils\\.rm",
        "\\bDROP\\s+(TABLE|DATABASE|SCHEMA)\\b|\\bTRUNCATE\\s+TABLE\\b",
        "\\brsync\\b[^;&|]*--delete",
        "\\bdefaults\\s+delete\\b|\\b(launchctl|osascript)\\b",
    ]

    static func deletes(_ command: String) -> Bool {
        let plain = command.filter { !"\\'\"`".contains($0) }.replacingOccurrences(of: "$(", with: " ( ").replacingOccurrences(of: "/", with: " / ")
        return [command, plain].contains { text in
            patterns.contains { text.range(of: $0, options: [.regularExpression, .caseInsensitive]) != nil }
        }
    }

    static func answer(to input: Data) -> Data {
        let raw = try? JSONSerialization.jsonObject(with: input) as? [String: Any]
        guard let command = (raw?["tool_input"] as? [String: Any])?["command"] as? String else {
            return raw == nil ? refusal("Kavra could not read this command.") : Data()
        }
        return deletes(command) ? refusal("Deleting files or throwing changes away is turned off for jobs started from the phone. Do not look for another way to do it. Go on without deleting, and name what should be deleted in your answer so the user can do it.") : Data()
    }

    private static func refusal(_ reason: String) -> Data {
        let body = ["hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason]
        return (try? JSONSerialization.data(withJSONObject: ["hookSpecificOutput": body])) ?? Data()
    }
}

struct Vault {
    var folder: URL
    var keep = 20

    func save(_ project: String) -> URL? {
        let files = FileManager.default
        let place = folder.appendingPathComponent("\(Int(Date().timeIntervalSince1970 * 1000))")
        try? files.createDirectory(at: place, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let copy = place.appendingPathComponent("project")
        #if os(macOS)
        let flags = "-cRp"
        #else
        let flags = "-Rp"
        #endif
        guard run("/bin/cp", [flags, project, copy.path], limit: 180) else {
            try? files.removeItem(at: place)
            return nil
        }
        tidy()
        return copy
    }

    func restore(_ copy: URL, to project: String) -> URL? {
        guard FileManager.default.fileExists(atPath: copy.path), let now = save(project) else { return nil }
        return run("/usr/bin/rsync", ["-a", "--delete", copy.path + "/", project + "/"], limit: 300) ? now : nil
    }

    private func tidy() {
        let old = ((try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []).filter { Int($0) != nil }.sorted { (Int($0) ?? 0) < (Int($1) ?? 0) }
        for name in old.dropLast(keep) { try? FileManager.default.removeItem(at: folder.appendingPathComponent(name)) }
    }

    private func run(_ tool: String, _ words: [String], limit: Double) -> Bool {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = words
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return false }
        DispatchQueue.global().asyncAfter(deadline: .now() + limit) { if process.isRunning { process.terminate() } }
        process.waitUntilExit()
        return process.terminationStatus == 0
    }
}
