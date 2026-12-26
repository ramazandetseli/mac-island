import Foundation

/// The way to the bot that everybody shares. The server behind it is in the relay folder.
/// This Mac shows a secret of its own there, so it only hears and answers its own person.
final class Relay: NSObject, URLSessionWebSocketDelegate {
    enum News {
        case hello(chat: Int64?, person: String), paired(chat: Int64, person: String), update(Telegram.JSON), language(String), forgotten
    }

    struct Invitation {
        var link: String, bot: String, id: Int64
    }

    /// Someone who runs a bot like it can put its address here: defaults write com.ramazan.kavra relay https://…
    private static let shared = "https://mac-island.ndjdjdkddnndjdkd.workers.dev"

    static var home: String? {
        let place = UserDefaults.standard.string(forKey: "relay") ?? shared
        guard let url = URL(string: place), let host = url.host, url.scheme == "https" || (url.scheme == "http" && host == "127.0.0.1") else { return nil }
        return place.hasSuffix("/") ? String(place.dropLast()) : place
    }

    /// The name that this Mac has in Telegram.
    static var desk: String { Foundation.Host.current().localizedName ?? "Mac" }

    static func secret() -> String {
        var bytes = [UInt8](repeating: 0, count: 32)
        for index in bytes.indices { bytes[index] = .random(in: .min ... .max) }
        return Data(bytes).base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    private let request: URLRequest
    private let heard: (News) -> Void
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)
    private var task: URLSessionWebSocketTask?
    private var ended = false
    private var pause = 2.0
    private var turn = 0
    private var alive = Date()

    /// Everything happens on the main thread.
    init(_ telegram: Telegram, heard: @escaping (News) -> Void) {
        var request = telegram.request("listen", wait: 30)
        request.url = URL(string: telegram.base.replacingOccurrences(of: "http", with: "ws", options: .anchored) + "/listen")
        self.request = request
        self.heard = heard
        super.init()
        open()
    }

    func stop() {
        ended = true
        task?.cancel(with: .goingAway, reason: nil)
        session.invalidateAndCancel()
    }

    private func open() {
        guard !ended else { return }
        turn += 1
        alive = Date()
        let task = session.webSocketTask(with: request)
        self.task = task
        task.resume()
        listen(task)
        beat(turn)
    }

    private func listen(_ task: URLSessionWebSocketTask) {
        task.receive { [weak self] result in
            DispatchQueue.main.async {
                guard let self, self.task === task, !self.ended else { return }
                guard case .success(let message) = result else { return self.lost(task) }
                self.alive = Date()
                self.pause = 2
                if case .string(let text) = message, text != "pong", let raw = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? Telegram.JSON { self.take(raw) }
                self.listen(task)
            }
        }
    }

    private func take(_ raw: Telegram.JSON) {
        for place in [raw, raw["paired"] as? Telegram.JSON ?? [:], raw["hello"] as? Telegram.JSON ?? [:]] { (place["language"] as? String).map { heard(.language($0)) } }
        if var update = raw["update"] as? Telegram.JSON {
            // Which button it was, whatever language it was in.
            update["feature"] = raw["feature"]
            return heard(.update(update))
        }
        if let about = raw["paired"] as? Telegram.JSON, let chat = Telegram.number(about["chat"]) { return heard(.paired(chat: chat, person: about["person"] as? String ?? "")) }
        if let about = raw["hello"] { heard(.hello(chat: Telegram.number((about as? Telegram.JSON)?["chat"]), person: (about as? Telegram.JSON)?["person"] as? String ?? "")) }
    }

    private func lost(_ task: URLSessionWebSocketTask) {
        if task.closeCode.rawValue == 4001 { return heard(.forgotten) }
        self.task = nil
        turn += 1
        DispatchQueue.main.asyncAfter(deadline: .now() + pause) { [weak self] in self?.open() }
        pause = min(60, pause * 2)
    }

    /// A word now and then keeps the way open, and tells when it is broken.
    private func beat(_ current: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 45) { [weak self] in
            guard let self, self.turn == current, !self.ended, let task = self.task else { return }
            if Date().timeIntervalSince(self.alive) > 100 {
                task.cancel(with: .goingAway, reason: nil)
                return self.lost(task)
            }
            task.send(.string("ping")) { _ in }
            self.beat(current)
        }
    }
}
