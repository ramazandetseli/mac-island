import Foundation

final class Tunnel {
    private static let maker = "=anchor apple generic and certificate leaf[subject.OU] = \"68WVV388M8\""
    private static let release = "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-darwin-"
    private var process: Process?
    private var rope: Pipe?
    private let guardian = NSLock()
    private var said = ""

    var trouble: String {
        guardian.lock()
        defer { guardian.unlock() }
        return Self.trouble(in: said)
    }

    static func find(in folder: URL) -> String? {
        [folder.appendingPathComponent("cloudflared").path, "/opt/homebrew/bin/cloudflared", "/usr/local/bin/cloudflared"]
            .first { FileManager.default.isExecutableFile(atPath: $0) }
    }

    static func download(to folder: URL, done: @escaping (Bool) -> Void) {
        #if arch(arm64)
        let link = release + "arm64.tgz"
        #else
        let link = release + "amd64.tgz"
        #endif
        URLSession.shared.downloadTask(with: URL(string: link)!) { file, response, _ in
            let files = FileManager.default
            let desk = files.temporaryDirectory.appendingPathComponent("kavra-\(UUID().uuidString)")
            defer { try? files.removeItem(at: desk) }
            guard let file, (response as? HTTPURLResponse)?.statusCode == 200, (try? files.createDirectory(at: desk, withIntermediateDirectories: true)) != nil,
                  run("/usr/bin/tar", ["-xzf", file.path, "-C", desk.path, "cloudflared"]) else { return done(false) }
            let tool = desk.appendingPathComponent("cloudflared")
            guard run("/usr/bin/codesign", ["--verify", "--strict", "-R", maker, tool.path]) else { return done(false) }
            let place = folder.appendingPathComponent("cloudflared")
            try? files.createDirectory(at: folder, withIntermediateDirectories: true)
            try? files.removeItem(at: place)
            done((try? files.moveItem(at: tool, to: place)) != nil)
        }.resume()
    }

    func start(tool: String, port: UInt16, secret: String, up: @escaping (String) -> Void, down: @escaping () -> Void) {
        let process = Process()
        let rope = Pipe()
        let voice = Pipe()
        process.executableURL = URL(fileURLWithPath: "/bin/sh")
        process.arguments = ["-c", "exec 3<&0; \"$0\" \"$@\" 3<&- & tool=$!; { read end <&3; kill $tool; } 2>/dev/null & rope=$!; wait $tool; kill $rope 2>/dev/null",
                             tool, "tunnel", "--no-autoupdate", "--config", "/dev/null", "--protocol", "http2", "--url", "http://127.0.0.1:\(port)"]
        process.standardInput = rope
        process.standardOutput = voice
        process.standardError = voice
        process.terminationHandler = { _ in down() }
        guard (try? process.run()) != nil else { return down() }
        self.process = process
        self.rope = rope
        DispatchQueue.global(qos: .userInitiated).async {
            var told = false
            while true {
                let data = voice.fileHandleForReading.availableData
                if data.isEmpty { break }
                self.guardian.lock()
                self.said = String((self.said + String(decoding: data, as: UTF8.self)).suffix(20_000))
                let text = self.said
                self.guardian.unlock()
                if told { continue }
                guard let host = Self.host(in: text), text.contains("Registered tunnel connection") else { continue }
                told = true
                DispatchQueue.global(qos: .userInitiated).async {
                    Self.wait(for: host + "/" + secret + "/ok")
                    up(host)
                }
            }
        }
    }

    func stop() {
        process?.terminationHandler = nil
        try? rope?.fileHandleForWriting.close()
        process = nil
        rope = nil
    }

    static func trouble(in text: String) -> String {
        let row = text.split(whereSeparator: \.isNewline).last { $0.contains(" ERR ") } ?? ""
        return String((row.components(separatedBy: " ERR ").last ?? "").prefix(200))
    }

    static func host(in text: String) -> String? {
        var rest = Substring(text)
        while let found = rest.range(of: "https://[a-z0-9-]+\\.trycloudflare\\.com", options: .regularExpression) {
            if rest[found] != "https://api.trycloudflare.com" { return String(rest[found]) }
            rest = rest[found.upperBound...]
        }
        return nil
    }

    private static func wait(for link: String) {
        guard let url = URL(string: link), let name = url.host else { return }
        let keeper = ask(["+short", "NS", "trycloudflare.com"]).split(whereSeparator: \.isNewline).first.map(String.init)
        if let keeper {
            let end = Date().addingTimeInterval(35)
            while Date() < end {
                Thread.sleep(forTimeInterval: 2)
                if ask(["@" + keeper, "+short", "+norecurse", "A", name]).range(of: "^[0-9.]+$", options: [.regularExpression]) != nil { break }
            }
        } else {
            Thread.sleep(forTimeInterval: 10)
        }
        for _ in 0..<4 {
            Thread.sleep(forTimeInterval: 1.5)
            let done = DispatchSemaphore(value: 0)
            var fine = false
            URLSession(configuration: .ephemeral).dataTask(with: URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 4)) { data, _, _ in
                fine = data == Data("kavra".utf8)
                done.signal()
            }.resume()
            done.wait()
            if fine { return }
        }
    }

    private static func ask(_ words: [String]) -> String {
        let process = Process()
        let pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: "/usr/bin/dig")
        process.arguments = ["+time=2", "+tries=1"] + words
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return "" }
        let text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()
        return process.terminationStatus == 0 ? text.trimmingCharacters(in: .whitespacesAndNewlines).components(separatedBy: "\n")[0] : ""
    }

    private static func run(_ tool: String, _ words: [String]) -> Bool {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = words
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return false }
        process.waitUntilExit()
        return process.terminationStatus == 0
    }
}
