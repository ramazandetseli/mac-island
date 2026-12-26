import Foundation

/// What a person should know before saying yes to a command on the phone: that it leaves the project, goes to the internet,
/// looks at keys and passwords, or hides what it does. It warns. It is no wall, because a command can be written in endless ways.
/// windows/core/src/risk.rs does the same, and shared/risks.json holds both to it.
enum Danger: String {
    /// Nobody can allow this from the phone.
    case secret
    case outside, net, hidden

    static let flag = "--risks"

    /// Where the command would run.
    struct Place {
        var project: String
        var folder: String
        var home: String
    }

    typealias Found = (risk: Danger, part: String)

    static func all(tool: String, detail: String, at place: Place) -> [Found] {
        var all: [Found] = []
        func add(_ risk: Danger, _ found: [String]) {
            var seen: [String] = []
            for one in found.map({ $0.trimmingCharacters(in: .whitespacesAndNewlines) }) where !seen.contains(one) { seen.append(one) }
            if !seen.isEmpty { all.append((risk, Telegram.clip(seen.joined(separator: ", "), 120))) }
        }
        if ["WebFetch", "WebSearch"].contains(tool) {
            add(.net, [link.groups(2, in: detail).first ?? tool])
            return all
        }
        // A file is judged by its name. What is written into it is only text.
        let file = ["Read", "Edit", "MultiEdit", "Write", "NotebookEdit"].contains(tool)
        let text = file ? String(detail.split(separator: "\n", omittingEmptySubsequences: false).first ?? "") : detail
        let plain = String(text.filter { !"\"'`^".contains($0) }.map { $0 == "\\" ? "/" : $0 })

        var secret = secrets.flatMap { $0.groups(0, in: plain) }.map { $0.trimmingCharacters(in: CharacterSet(charactersIn: ";|&(> \n\t")) }
        let ends = env.groups(4, in: plain).map { $0.lowercased() }
        for (name, end) in zip(env.groups(2, in: plain), ends) where !["example", "sample", "template", "dist", "defaults", "test"].contains(where: end.hasSuffix) { secret.append(name) }
        add(.secret, secret)

        if file {
            if leaves(text, place) { add(.outside, [text]) }
            return all
        }
        var folder = place.folder, outside: [String] = []
        look(text, place, &folder, &outside, 0)
        add(.outside, outside + system.groups(2, in: plain))

        let links = link.groups(2, in: plain).filter { near.groups(0, in: $0).isEmpty }
        var found = nets.flatMap { $0.groups(2, in: plain) }
        if links.isEmpty, near.groups(0, in: plain).isEmpty { found += fetch.groups(2, in: plain) }
        add(.net, found + links)
        add(.hidden, hides.groups(2, in: plain))
        return all
    }

    private static let flags = "(\\s+-\\S+)*\\s+"
    private static let nets = [
        "(^|[^\\w.-])((ssh|scp|sftp|ftp|telnet|nc|ncat|netcat|socat|npx|bunx|uvx|bitsadmin|start-bitstransfer)(\\.exe|\\.cmd)?)(\\s|$)",
        "(^|[^\\w.-])(git(\\s+-c\\s+\\S+|\\s+-\\S+)*\\s+(push|pull|fetch|clone|ls-remote|submodule))\\b",
        "(^|[^\\w.-])((npm|pnpm|yarn|bun)(\\.cmd)?" + flags + "(i|install|add|ci|publish|update|upgrade|exec|x|dlx|create|login))(\\s|$)",
        "(^|[^\\w.-])((pip3?|pipx|uv|poetry|conda|gem|bundle|composer|brew|winget|choco|scoop|apt|apt-get|dnf|go|cargo|dotnet|flutter|dart)(\\.exe)?" + flags + "(pip\\s+|pub\\s+|mod\\s+)?(install|add|sync|update|upgrade|get|download|fetch|publish|push|restore|tap|require))(\\s|$)",
        "(^|[^\\w.-])(docker" + flags + "(pull|push|run|build|login))\\b",
        "(^|[^\\w.-])(gh" + flags + "[a-z]+)\\b",
    ].map(Rule.init)
    private static let fetch = Rule("(^|[^\\w.-])((curl|wget|iwr|irm|invoke-webrequest|invoke-restmethod|certutil)(\\.exe)?)(\\s|$)")
    private static let link = Rule("\\b(https?|ftp|wss?|ssh|git)://([^\\s/:'\"\\\\)>]+)")
    private static let near = Rule("\\b(localhost|127\\.0\\.0\\.1|0\\.0\\.0\\.0)\\b|\\[::1\\]")
    private static let secrets = [
        "(^|[\\s/~])(\\.ssh|\\.aws|\\.gnupg|\\.kube|\\.azure|\\.netrc|_netrc|\\.npmrc|\\.pypirc|\\.git-credentials|\\.pgpass|\\.vault-token)\\b",
        "\\bid_(rsa|dsa|ecdsa|ed25519)\\b",
        "[\\w.*-]+\\.(pem|p12|pfx|kdbx|jks|keystore|keychain|keychain-db)\\b",
        "/library/keychains\\b",
        "\\bsecurity\\s+(find|dump|export|unlock)-\\S+",
        "\\b(cmdkey|vaultcmd)\\b",
        "/(login data|cookies|key4\\.db|logins\\.json)\\b",
        "/\\.?credentials(\\.json|\\.csv|\\.db)?\\b",
        "\\.docker/config\\.json\\b",
        "[$%]\\{?(env:)?\\w*(api_?key|access_?key|private_?key|token|secret|passw)\\w*",
        "(^|[\\s;|&(])(printenv|get-childitem\\s+env:|gci\\s+env:|dir\\s+env:|ls\\s+env:)",
        "(^|[;|&(]\\s*)env\\s*($|[|>;&])",
    ].map(Rule.init)
    private static let env = Rule("(^|[^\\w])(\\.env(rc)?((\\.[\\w-]+)*))($|[^\\w])")
    private static let hides = Rule("(^|[^\\w.-])(-e(nc|ncodedcommand)?\\s+[a-z0-9+/=]{20,}|base64\\s+(-d|-D|--decode)|frombase64string|xxd\\s+-r|eval|iex|invoke-expression)(\\s|$|\\W)")
    private static let system = Rule("(^|[^\\w.-])((hkcu|hklm|hkey_\\w+)[:\\\\/]|reg(\\.exe)?\\s+(add|import)|setx|schtasks|crontab|set-executionpolicy|new-service|register-scheduledtask|sc(\\.exe)?\\s+(create|config)|defaults\\s+write|systemsetup|csrutil|netsh)")

    private struct Rule {
        let form: NSRegularExpression
        init(_ text: String) { form = try! NSRegularExpression(pattern: text, options: [.caseInsensitive]) }

        /// The same part of every place where it fits. A part that is not there is empty.
        func groups(_ part: Int, in text: String) -> [String] {
            let whole = text as NSString
            return form.matches(in: text, range: NSRange(location: 0, length: whole.length)).map { $0.range(at: part).location == NSNotFound ? "" : whole.substring(with: $0.range(at: part)) }
        }
    }

    // MARK: paths

    /// The words of a command. What stands between quotes stays together, and a sign says where a new command begins.
    private static func words(_ text: String) -> [(word: String, first: Bool)] {
        var all: [(String, Bool)] = [], word = "", quote: Character?, first = true
        func end() {
            guard !word.isEmpty else { return }
            all.append((word, first))
            word = ""
            first = false
        }
        var letters = text.makeIterator()
        while let letter = letters.next() {
            if let open = quote {
                if letter == open { quote = nil } else { word.append(letter) }
            } else if letter == "\"" || letter == "'" {
                quote = letter
            } else if letter == "\\" {
                if let next = letters.next() { word.append(next) }
            } else if letter.isNewline || ";|&()`".contains(letter) {
                end()
                first = true
            } else if letter.isWhitespace || "<>=,{}[]".contains(letter) {
                end()
            } else {
                word.append(letter)
            }
        }
        end()
        return all
    }

    private static func look(_ text: String, _ place: Place, _ folder: inout String, _ found: inout [String], _ deep: Int) {
        let all = words(text)
        var skip = false
        for (at, item) in all.enumerated() {
            if skip { skip = false; continue }
            let word = item.word
            if item.first, ["cd", "pushd", "chdir"].contains(word.lowercased()) {
                if all.indices.contains(at + 1), !all[at + 1].first {
                    let next = all[at + 1].word
                    if let way = full(next, Place(project: place.project, folder: folder, home: place.home)), inside(way, place) { folder = way } else { found.append("cd " + next) }
                    skip = true
                } else {
                    found.append("cd")
                }
                continue
            }
            // A command inside a command, as in: sh -c "cat /etc/hosts"
            if deep < 3, word.contains(where: \.isWhitespace), !way(word) || word.contains(where: { ";|&".contains($0) }) {
                var other = folder
                look(word, place, &other, &found, deep + 1)
                continue
            }
            let here = Place(project: place.project, folder: folder, home: place.home)
            var tries = [word]
            let plain = word.drop { $0 == "-" }
            if let colon = plain.firstIndex(of: ":") {
                let name = plain[..<colon]
                if name.count > 1, !name.contains(where: { "/\\%$".contains($0) }) { tries.append(String(plain[plain.index(after: colon)...])) }
            }
            if let one = tries.first(where: { leaves($0, here) && !(item.first && program($0)) }) { found.append(one) }
        }
    }

    /// Programs of the system are run from outside, and that is what they are for.
    private static func program(_ word: String) -> Bool {
        ["/bin/", "/usr/bin/", "/usr/sbin/", "/sbin/", "/usr/local/bin/", "/opt/homebrew/bin/"].contains { word.lowercased().hasPrefix($0) } && !word.contains("/../")
    }

    private static let roots: Set<String> = ["users", "volumes", "etc", "private", "tmp", "var", "usr", "bin", "sbin", "opt", "library", "system", "applications", "dev", "home", "root", "mnt", "proc", "cores", "network"]

    /// Whether a word is a path that says itself where it leads.
    private static func way(_ word: String) -> Bool {
        if word.contains("://") { return false }
        if word == "/" { return true }
        let parts = word.split(separator: "/", omittingEmptySubsequences: false).map { $0.lowercased() }
        let start = parts.first ?? ""
        return start.isEmpty && parts.count > 1 && roots.contains(parts[1]) || start == "~" || variable(start) != nil || parts.contains("..")
    }

    private enum Base { case home, temp }

    /// The places that a command can name without saying where they are.
    private static func variable(_ start: String) -> Base? {
        let name = start.trimmingCharacters(in: CharacterSet(charactersIn: "${}"))
        guard name != start else { return nil }
        return name == "home" ? .home : name == "tmpdir" ? .temp : nil
    }

    /// The whole path, without its turns. Nothing when it cannot be known.
    private static func full(_ word: String, _ place: Place) -> String? {
        let cut = word.firstIndex(of: "/")
        let start = String(cut.map { word[..<$0] } ?? word[...]), rest = cut.map { String(word[word.index(after: $0)...]) } ?? ""
        let base: String
        if let known = variable(start.lowercased()) {
            base = (known == .home ? place.home : "/tmp") + "/" + rest
        } else if start.hasPrefix("$") || word == "-" {
            return nil
        } else if start == "~" {
            base = place.home + "/" + rest
        } else {
            base = word.hasPrefix("/") ? word : place.folder + "/" + word
        }
        var parts: [Substring] = []
        for part in base.split(separator: "/") where part != "." {
            if part == ".." { _ = parts.popLast() } else { parts.append(part) }
        }
        return "/" + parts.joined(separator: "/")
    }

    private static func inside(_ way: String, _ place: Place) -> Bool {
        var project = place.project.lowercased()
        while project.count > 1, project.hasSuffix("/") { project.removeLast() }
        return way.lowercased() == project || way.lowercased().hasPrefix(project + "/")
    }

    /// Whether a path leads out of the project to something that matters.
    private static func leaves(_ word: String, _ place: Place) -> Bool {
        guard way(word) else { return false }
        guard let way = full(word, place) else { return true }
        let small = way.lowercased()
        if ["/dev/null", "/dev/stdin", "/dev/stdout", "/dev/stderr", "/dev/tty", "/usr/bin/env"].contains(small) { return false }
        if ["/tmp", "/private/tmp", "/var/folders", "/private/var/folders", "/dev/fd"].contains(where: { small == $0 || small.hasPrefix($0 + "/") }) { return false }
        return !inside(way, place)
    }

    /// `Kavra --risks <risks.json>`: says which cases come out differently than they should.
    static func check(_ file: String) -> String {
        guard let data = FileManager.default.contents(atPath: file), let raw = try? JSONSerialization.jsonObject(with: data) as? [String: Any], let cases = raw["unix"] as? [[String]] else { return "cannot read \(file)" }
        let place = Place(project: "/Users/ann/My Shop", folder: "/Users/ann/My Shop", home: "/Users/ann")
        let wrong = cases.compactMap { one -> String? in
            let found = all(tool: one[0], detail: one[1], at: place)
            return found.map(\.risk.rawValue).joined(separator: " ") == one[2] ? nil : "\(one[1]): \(found), not \(one[2])"
        }
        return wrong.isEmpty ? "ALL OK \(cases.count), days \(Alive.trial)" : wrong.joined(separator: "\n")
    }
}
