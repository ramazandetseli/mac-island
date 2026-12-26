import AppKit
import CryptoKit
import SwiftUI

/// A newer version on GitHub, with what is new in it.
struct Release: Equatable {
    var version: String
    var news: [String]
    var file: URL
    var digest: String
    /// macOS forgets the permissions, because this copy was not signed here.
    var forgets = false

    /// Only for the pictures of the check.
    init(_ news: [String]) {
        (version, self.news, file, digest, forgets) = ("9.9.9", news, Self.place, "", true)
    }

    static let place = URL(string: "https://api.github.com/repos/ramazandetseli/mac-island/releases/latest")!

    init?(_ data: Data, turkish: Bool) {
        guard let raw = try? JSONSerialization.jsonObject(with: data) as? [String: Any], let tag = raw["tag_name"] as? String,
              let asset = (raw["assets"] as? [[String: Any]])?.first(where: { $0["name"] as? String == "Kavra-mac.dmg" }),
              let link = (asset["browser_download_url"] as? String).flatMap(URL.init(string:)),
              let digest = asset["digest"] as? String, digest.hasPrefix("sha256:"), digest.count == 71 else { return nil }
        version = tag.hasPrefix("v") ? String(tag.dropFirst()) : tag
        file = link
        self.digest = String(digest.dropFirst(7)).lowercased()
        news = Self.news(in: raw["body"] as? String ?? "", turkish: turkish)
    }

    /// The release text has one list for each language.
    static func news(in text: String, turkish: Bool) -> [String] {
        var here = false, found: [String] = []
        for line in text.split(whereSeparator: \.isNewline).map({ $0.trimmingCharacters(in: .whitespaces) }) {
            if line.hasPrefix("## ") { here = line == (turkish ? "## Türkçe" : "## English") }
            if here, line.hasPrefix("- ") { found.append(line.dropFirst(2).replacingOccurrences(of: "**", with: "")) }
        }
        return Array(found.prefix(6))
    }

    func newer(than old: String) -> Bool {
        let (new, now) = (Self.numbers(version), Self.numbers(old))
        return new.count == 3 && now.count == 3 && now.lexicographicallyPrecedes(new)
    }

    private static func numbers(_ version: String) -> [Int] { version.split(separator: ".").compactMap { Int($0) } }
}

final class Updater: NSObject, URLSessionDownloadDelegate {
    enum Trouble { case offline, broken, place }

    private var moved: (Double) -> Void = { _ in }
    private var done: (URL?) -> Void = { _ in }

    static var version: String { Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.0.0" }

    static func look(at place: URL, _ found: @escaping (Release?) -> Void) {
        let request = URLRequest(url: place, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
        URLSession(configuration: .ephemeral).dataTask(with: request) { data, _, _ in
            var release = data.flatMap { Release($0, turkish: turkish) }
            release?.forgets = own() == nil
            DispatchQueue.main.async { found(release) }
        }.resume()
    }

    /// Fetches the new version, checks it and puts it next to the running one. Then a small helper swaps the two after Kavra has ended.
    func install(_ release: Release, moved: @escaping (Double) -> Void, failed: @escaping (Trouble) -> Void) {
        let app = Bundle.main.bundleURL
        let shelf = app.deletingLastPathComponent()
        guard app.pathExtension == "app", !app.path.contains("/AppTranslocation/"), FileManager.default.isWritableFile(atPath: shelf.path) else { return failed(.place) }
        self.moved = moved
        done = { image in
            guard let image else { return DispatchQueue.main.async { failed(.offline) } }
            let fresh = Self.unpack(image, release, beside: app)
            try? FileManager.default.removeItem(at: image)
            DispatchQueue.main.async {
                guard let fresh, Self.swap(app, for: fresh) else { return failed(.broken) }
                NSApplication.shared.terminate(nil)
            }
        }
        URLSession(configuration: .ephemeral, delegate: self, delegateQueue: nil).downloadTask(with: release.file).resume()
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
        guard totalBytesExpectedToWrite > 0 else { return }
        let share = Double(totalBytesWritten) / Double(totalBytesExpectedToWrite)
        DispatchQueue.main.async { self.moved(share) }
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        let code = (downloadTask.response as? HTTPURLResponse)?.statusCode ?? 200
        let kept = FileManager.default.temporaryDirectory.appendingPathComponent("Kavra-\(UUID().uuidString).dmg")
        let good = code == 200 && (try? FileManager.default.moveItem(at: location, to: kept)) != nil
        finish(good ? kept : nil)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        session.finishTasksAndInvalidate()
        if error != nil { finish(nil) }
    }

    private func finish(_ file: URL?) {
        let end = done
        done = { _ in }
        end(file)
    }

    private static func run(_ tool: String, _ words: [String]) -> String? {
        let process = Process(), pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = words
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        return process.terminationStatus == 0 ? String(decoding: data, as: UTF8.self) : nil
    }

    private static func unpack(_ image: URL, _ release: Release, beside app: URL) -> URL? {
        guard let data = try? Data(contentsOf: image, options: .mappedIfSafe), SHA256.hash(data: data).map({ String(format: "%02x", $0) }).joined() == release.digest else { return nil }
        let files = FileManager.default
        let mount = files.temporaryDirectory.appendingPathComponent("Kavra-\(UUID().uuidString)")
        guard (try? files.createDirectory(at: mount, withIntermediateDirectories: true)) != nil,
              run("/usr/bin/hdiutil", ["attach", image.path, "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", mount.path]) != nil else { return nil }
        defer {
            _ = run("/usr/bin/hdiutil", ["detach", mount.path, "-force"])
            try? files.removeItem(at: mount)
        }
        let inside = mount.appendingPathComponent("Kavra.app")
        guard let about = NSDictionary(contentsOf: inside.appendingPathComponent("Contents/Info.plist")),
              about["CFBundleIdentifier"] as? String == Bundle.main.bundleIdentifier, about["CFBundleShortVersionString"] as? String == release.version,
              run("/usr/bin/codesign", ["--verify", "--strict", inside.path]) != nil else { return nil }
        let fresh = app.deletingLastPathComponent().appendingPathComponent(".Kavra-\(release.version).app")
        try? files.removeItem(at: fresh)
        guard run("/usr/bin/ditto", [inside.path, fresh.path]) != nil else { return nil }
        sign(fresh)
        return fresh
    }

    private static func own() -> String? {
        let line = run("/usr/bin/security", ["find-identity", "-p", "codesigning"])?.split(separator: "\n").first { $0.contains("\"Kavra Local\"") }
        return line?.split(separator: " ").dropFirst().first.map(String.init)
    }

    /// Someone who builds Kavra has a certificate of their own. With it macOS keeps the permissions, without it they have to be given again.
    private static func sign(_ app: URL) {
        if let name = own(), run("/usr/bin/codesign", ["--force", "--sign", name, app.path]) != nil { return }
        guard let id = Bundle.main.bundleIdentifier else { return }
        for right in ["Accessibility", "ScreenCapture"] { _ = run("/usr/bin/tccutil", ["reset", right, id]) }
    }

    private static func swap(_ old: URL, for new: URL) -> Bool {
        let script = """
        while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
        old="$2.old"
        rm -rf "$old"
        mv "$2" "$old" && { mv "$3" "$2" || mv "$old" "$2"; }
        rm -rf "$old"
        shift 3
        open "$1"
        """
        let process = Process()
        process.executableURL = URL(fileURLWithPath: "/bin/sh")
        process.arguments = ["-c", script, "kavra", "\(getpid())", old.path, new.path, old.path]
        return (try? process.run()) != nil
    }
}

struct NewsView: View {
    @ObservedObject var store: Store

    static func height(_ release: Release?) -> CGFloat {
        guard let release else { return 120 }
        return 104 + release.news.reduce(0) { $0 + ($1.count > 64 ? 38 : 22) } + (release.forgets ? 34 : 0)
    }

    var body: some View {
        if let release = store.release {
            VStack(alignment: .leading, spacing: 10) {
                Text(L("Kavra \(release.version) is ready", "Kavra \(release.version) hazır")).font(.system(size: 17, weight: .semibold)).foregroundStyle(Color.light)
                VStack(alignment: .leading, spacing: 5) {
                    ForEach(release.news, id: \.self) { line in
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Circle().fill(Color.amber).frame(width: 5, height: 5).offset(y: -2)
                            Text(line).font(.system(size: 13)).foregroundStyle(Color(red: 0.72, green: 0.76, blue: 0.83)).lineLimit(2).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                if release.forgets {
                    Text(L("macOS will ask for Kavra's permissions again after this.", "Bundan sonra macOS, Kavra'nın izinlerini bir kez daha sorar.")).font(.system(size: 12)).foregroundStyle(Color(red: 0.55, green: 0.6, blue: 0.68))
                }
                Spacer(minLength: 0)
                HStack(spacing: 8) {
                    if let share = store.loading {
                        Text(share < 1 ? L("Downloading, \(percent(Int(share * 100)))", "İndiriliyor, \(percent(Int(share * 100)))") : L("Installing. Kavra opens again by itself.", "Kuruluyor. Kavra kendiliğinden yeniden açılacak."))
                            .font(.system(size: 12)).monospacedDigit().foregroundStyle(Color.ice).frame(height: 26)
                    } else {
                        Button(L("Update", "Güncelle")) { store.update() }.buttonStyle(Pill(strong: true))
                        Button(L("Later", "Sonra")) { store.change(.closed) }.buttonStyle(Pill(strong: false))
                        Spacer(minLength: 0)
                        Button(L("Skip this version", "Bu sürümü atla")) { store.skipUpdate() }.buttonStyle(Pill(strong: false))
                    }
                }
            }
            .padding(.horizontal, 26)
            .padding(.top, 8)
            .padding(.bottom, 18)
        }
    }
}

extension Store {
    private static let skipped = "skippedVersion"
    /// Kavra --update takes the newest version without a question.
    static let atOnce = "--update"

    /// Asks GitHub when Kavra starts and every hour after that. It goes by the clock on the wall, because a sleeping Mac stops every timer.
    func keepLooking() {
        if Date().timeIntervalSince(updateLooked) > Self.pause { lookForUpdate() }
        if counted { Alive.count() }
        later(min(300, Self.pause)) { self.keepLooking() }
    }

    /// The check script makes it shorter with -lookEvery.
    private static let pause = UserDefaults.standard.object(forKey: "lookEvery").flatMap { Double("\($0)") } ?? 3600

    /// The network needs a moment after the Mac wakes up.
    func woke() {
        later(20) { if Date().timeIntervalSince(self.updateLooked) > Self.pause { self.lookForUpdate() } }
    }

    func lookForUpdate(asked: Bool = false) {
        guard updatesOn || asked else { return }
        if asked { updateNote = L("Looking…", "Bakıyorum…") }
        let place = UserDefaults.standard.string(forKey: "releases").flatMap(URL.init(string:)) ?? Release.place
        Updater.look(at: place) { found in
            guard let found else {
                if asked { self.updateNote = L("I could not ask GitHub. Is there internet?", "GitHub'a soramadım. İnternet var mı?") }
                return
            }
            self.updateLooked = Date()
            guard found.newer(than: Updater.version) else {
                self.updateNote = L("Kavra is up to date.", "Kavra güncel.")
                return
            }
            self.updateNote = L("Version \(found.version) is ready.", "\(found.version) sürümü hazır.")
            self.release = found
            if CommandLine.arguments.contains(Self.atOnce) { return self.update() }
            if !asked {
                guard UserDefaults.standard.string(forKey: Self.skipped) != found.version else { return }
                // Whoever pressed Later is asked again a day after.
                if let old = self.updateOffered, old.version == found.version, Date().timeIntervalSince(old.date) < 86_400 { return }
            }
            self.offerUpdate(tries: asked ? 1 : 40)
        }
    }

    /// Waits until the notch is free, so that it does not interrupt anything.
    private func offerUpdate(tries: Int) {
        guard let release else { return }
        if mode == .closed || mode == .home || tries == 1 {
            updateOffered = (release.version, Date())
            return change(.news)
        }
        if tries > 1 { later(15) { self.offerUpdate(tries: tries - 1) } }
    }

    /// A newer version, for as long as it is not installed. The notch says so at the top when it opens.
    var fresher: Release? {
        release.flatMap { $0.newer(than: Updater.version) && updatesOn && UserDefaults.standard.string(forKey: Self.skipped) != $0.version ? $0 : nil }
    }

    func showNews() { if release != nil { change(.news) } }

    func skipUpdate() {
        UserDefaults.standard.set(release?.version, forKey: Self.skipped)
        change(.closed)
    }

    func update() {
        guard let release, loading == nil else { return }
        loading = 0
        updater.install(release) { self.loading = $0 } failed: { trouble in
            self.loading = nil
            self.change(.closed)
            switch trouble {
            case .place: NSWorkspace.shared.open(URL(string: "https://github.com/ramazandetseli/mac-island/releases/latest")!)
            case .offline: self.show(.note(L("The download stopped. Try again later.", "İndirme yarıda kaldı. Sonra yeniden dene.")), for: 8)
            case .broken: self.show(.note(L("The new version did not pass the check, so I kept this one.", "Yeni sürüm kontrolden geçmedi, eskisini bıraktım.")), for: 8)
            }
        }
    }
}
