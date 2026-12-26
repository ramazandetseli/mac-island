import CryptoKit
import Foundation

enum Act: Equatable {
    case move(Double, Double), slide(Double, Double), press(Bool), click(right: Bool, count: Int), scroll(Double, Double)
    case swipe(String), type(String, enter: Bool), key(String)

    init?(_ raw: [String: Any]) {
        func pair(_ name: String, _ limit: ClosedRange<Double>) -> (Double, Double)? {
            guard let list = raw[name] as? [NSNumber], list.count == 2, list.allSatisfy({ $0.doubleValue.isFinite }) else { return nil }
            func fit(_ number: NSNumber) -> Double { min(max(number.doubleValue, limit.lowerBound), limit.upperBound) }
            return (fit(list[0]), fit(list[1]))
        }
        if let to = pair("move", 0...1) { self = .move(to.0, to.1)
        } else if let by = pair("slide", -2000...2000) { self = .slide(by.0, by.1)
        } else if let by = pair("scroll", -4000...4000) { self = .scroll(by.0, by.1)
        } else if let down = raw["press"] as? Bool { self = .press(down)
        } else if let count = raw["click"] as? Int, (0...3).contains(count) { self = .click(right: count == 0, count: max(1, count))
        } else if let way = raw["swipe"] as? String, ["left", "right", "up", "down"].contains(way) { self = .swipe(way)
        } else if let text = raw["type"] as? String, text.count <= 20_000 { self = .type(text, enter: raw["enter"] as? Bool ?? false)
        } else if let keys = raw["key"] as? String, keys.count < 40 { self = .key(keys)
        } else { return nil }
    }
}

struct Pace {
    private(set) var bits = 2_000_000
    private(set) var last = 0
    private var seen = 0
    private var times: [Int: Date] = [:]
    private var quickest = Double.infinity
    private var tuned = Date.distantPast

    var free: Bool { last - seen < 6 }

    mutating func sent(_ now: Date = Date()) -> Int {
        last += 1
        times[last] = now
        return last
    }

    mutating func arrived(_ number: Int, _ now: Date = Date()) -> Int? {
        guard number > seen, number <= last, let left = times[number] else { return nil }
        for old in (seen + 1)...number { times[old] = nil }
        seen = number
        let trip = now.timeIntervalSince(left)
        quickest = min(quickest, trip)
        let old = bits
        if trip > quickest + 0.35, now.timeIntervalSince(tuned) > 1 {
            bits = max(300_000, bits * 7 / 10)
            tuned = now
        } else if trip < quickest + 0.12, now.timeIntervalSince(tuned) > 3 {
            bits = min(5_000_000, bits * 12 / 10)
            tuned = now
        }
        return bits == old ? nil : bits
    }
}

protocol Lens: AnyObject {
    func start(video: Bool, free: @escaping () -> Bool, took: @escaping (UInt8, Data) -> Void, failed: @escaping () -> Void)
    func again()
    func fresh()
    func tune(_ bits: Int)
    func stop()
}

protocol LiveHost: AnyObject {
    var welcome: [String: Any] { get }
    func act(_ act: Act) -> (Double, Double)?
    func write(_ text: String)
    func tap(_ data: String, on card: Int64)
    var cards: [[String: Any]] { get }
    func listen(said: @escaping (String, Bool) -> Void, failed: @escaping (String) -> Void)
    func sound(_ data: Data)
    func hush(keep: Bool)
}

final class Live {
    enum State: Equatable {
        case off, opening, ready, watched
    }

    enum End: Equatable {
        case closed, quiet, blocked(String)
    }

    weak var host: LiveHost?
    var changed: () -> Void = {}
    var patience = 180.0
    private(set) var state = State.off
    private let camera: Lens
    private let hot = DispatchQueue(label: "kavra.live", qos: .userInteractive)
    private var wire: Wire?
    private var tunnel: Tunnel?
    private var line: Line?
    private var pace = Pace()
    private var round = 0
    private var began = Date()
    private var ended: (End) -> Void = { _ in }

    init(camera: Lens) {
        self.camera = camera
    }

    func open(tool: String, proof: Proof, chat: Int64, ready: @escaping (String) -> Void, ended: @escaping (End) -> Void) {
        close()
        round += 1
        let current = round
        let secret = (0..<4).map { _ in String(format: "%08x", UInt32.random(in: .min ... .max)) }.joined()
        began = Date()
        let start = began
        let wire = Wire(secret: secret, page: { Page.html(mark: $0) }) { [weak self] line in self?.greet(line, round: current, proof: proof, chat: chat, since: start) }
        guard wire.start() else { return ended(.blocked("")) }
        self.wire = wire
        self.ended = ended
        state = .opening
        changed()
        let tunnel = Tunnel()
        self.tunnel = tunnel
        tunnel.start(tool: tool, port: wire.port, secret: secret, up: { host in
            DispatchQueue.main.async {
                guard self.round == current, self.state == .opening else { return }
                self.state = .ready
                self.changed()
                self.expire(current)
                ready(host + "/" + secret)
            }
        }, down: {
            DispatchQueue.main.async { if self.round == current, self.state != .off { self.close(self.state == .opening ? .blocked(tunnel.trouble) : .closed) } }
        })
        DispatchQueue.main.asyncAfter(deadline: .now() + 75) { if self.round == current, self.state == .opening { self.close(.blocked(tunnel.trouble)) } }
    }

    func close(_ end: End = .closed) {
        guard state != .off else { return }
        round += 1
        state = .off
        hot.sync {
            if self.line != nil { self.camera.stop() }
            self.line?.close()
            self.line = nil
        }
        wire?.stop()
        tunnel?.stop()
        wire = nil
        tunnel = nil
        let told = ended
        ended = { _ in }
        told(end)
        changed()
    }

    func show(_ card: [String: Any]) {
        hot.async { self.line?.send(json: ["card": card]) }
    }

    private func expire(_ current: Int) {
        let turn = Date()
        waiting = turn
        DispatchQueue.main.asyncAfter(deadline: .now() + patience) {
            if self.round == current, self.state == .ready, self.waiting == turn { self.close(.quiet) }
        }
    }

    private var waiting = Date.distantPast

    private func greet(_ line: Line, round current: Int, proof: Proof, chat: Int64, since: Date) {
        var known = false
        line.read({ text in
            guard let raw = try? JSONSerialization.jsonObject(with: Data(text.utf8)) as? [String: Any] else { return }
            if known { return self.hear(raw, line) }
            guard let hello = raw["hello"] as? String, Self.trusted(hello, by: proof, chat: chat, since: since) else { return line.close() }
            known = true
            self.join(line, video: raw["video"] as? Bool ?? false, round: current)
        }, sound: { data in
            guard known, data.count <= 65_536 else { return }
            DispatchQueue.main.async { self.host?.sound(data) }
        })
        hot.async {
            guard self.line === line else { return }
            self.line = nil
            self.camera.stop()
            _ = self.host?.act(.press(false))
            DispatchQueue.main.async { self.host?.hush(keep: false) }
            DispatchQueue.main.async {
                guard self.round == current, self.state == .watched else { return }
                self.state = .ready
                self.changed()
                self.expire(current)
            }
        }
    }

    private func join(_ line: Line, video: Bool, round current: Int) {
        let (welcome, cards) = DispatchQueue.main.sync { () -> ([String: Any]?, [[String: Any]]) in
            guard round == current, state == .ready || state == .watched else { return (nil, []) }
            state = .watched
            changed()
            return (host?.welcome, host?.cards ?? [])
        }
        guard let welcome else { return line.close() }
        hot.async {
            if let old = self.line {
                old.send(json: ["taken": true])
                self.camera.stop()
            }
            self.line = line
            self.pace = Pace()
            line.send(json: ["ready": welcome])
            for card in cards { line.send(json: ["card": card]) }
            self.camera.start(video: video, free: { [weak self] in self?.room(line) ?? false },
                              took: { [weak self] kind, data in self?.pass(kind, data, line) },
                              failed: { line.send(json: ["blind": true]) })
        }
    }

    private func room(_ line: Line) -> Bool {
        hot.sync { self.line === line && pace.free }
    }

    private func pass(_ kind: UInt8, _ data: Data, _ line: Line) {
        hot.async {
            guard self.line === line else { return }
            let number = kind == 0 ? 0 : UInt32(self.pace.sent())
            var head = Data([kind])
            withUnsafeBytes(of: number.bigEndian) { head.append(contentsOf: $0) }
            line.send(head + data)
        }
    }

    private func hear(_ raw: [String: Any], _ line: Line) {
        if raw["beat"] != nil { return line.send(json: ["beat": 1]) }
        if let number = raw["got"] as? Int {
            return hot.async {
                guard self.line === line else { return }
                if let bits = self.pace.arrived(number) { self.camera.tune(bits) }
                self.camera.again()
            }
        }
        if raw["fresh"] != nil { return hot.async { if self.line === line { self.camera.fresh() } } }
        if let voice = raw["voice"] as? String {
            return DispatchQueue.main.async {
                guard voice == "start" else { return self.host?.hush(keep: voice == "stop") ?? () }
                self.host?.listen(said: { line.send(json: ["said": $0, "end": $1]) }, failed: { line.send(json: ["deaf": $0]) })
            }
        }
        if let text = raw["job"] as? String, !text.isEmpty { return DispatchQueue.main.async { self.host?.write(text) } }
        if let data = raw["tap"] as? String, let card = Telegram.number(raw["on"]) { return DispatchQueue.main.async { self.host?.tap(data, on: card) } }
        guard let act = Act(raw) else { return }
        hot.async {
            guard self.line === line, let spot = self.host?.act(act) else { return }
            line.send(json: ["at": [spot.0, spot.1]])
        }
    }

    /// How Telegram proves who opened the page: with the own bot's key, or with its signature when the bot is shared and nobody here has the key.
    enum Proof {
        case key(String), bot(Int64)
    }

    /// Telegram's own public key, from core.telegram.org/bots/webapps
    static var seal = "e7bf03a2fa4602af4580703d88dda5bb59f32ed8b02a56c187fe7d34caed242d"

    private static func signed(_ text: String, _ signature: String?) -> Bool {
        guard var letters = signature?.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/") else { return false }
        while letters.count % 4 != 0 { letters += "=" }
        let bytes = stride(from: 0, to: seal.count, by: 2).compactMap { UInt8(seal.dropFirst($0).prefix(2), radix: 16) }
        guard let data = Data(base64Encoded: letters), let key = try? Curve25519.Signing.PublicKey(rawRepresentation: Data(bytes)) else { return false }
        return key.isValidSignature(data, for: Data(text.utf8))
    }

    static func trusted(_ hello: String, by proof: Proof, chat: Int64, since: Date, now: Date = Date()) -> Bool {
        var fields: [String: String] = [:]
        for part in hello.split(separator: "&") {
            let sides = part.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false).map { $0.replacingOccurrences(of: "+", with: " ").removingPercentEncoding ?? "" }
            guard sides.count == 2, fields.updateValue(sides[1], forKey: sides[0]) == nil else { return false }
        }
        guard let hash = fields.removeValue(forKey: "hash"), hash.count == 64 else { return false }
        func text(_ fields: [String: String]) -> String { fields.sorted { $0.key < $1.key }.map { $0.key + "=" + $0.value }.joined(separator: "\n") }
        switch proof {
        case .bot(let id): guard signed("\(id):WebAppData\n" + text(fields.filter { $0.key != "signature" }), fields["signature"]) else { return false }
        case .key(let token):
        let key = SymmetricKey(data: Data(HMAC<SHA256>.authenticationCode(for: Data(token.utf8), using: SymmetricKey(data: Data("WebAppData".utf8)))))
        func fits(_ fields: [String: String]) -> Bool {
            let mine = HMAC<SHA256>.authenticationCode(for: Data(text(fields).utf8), using: key).map { String(format: "%02x", $0) }.joined()
            return zip(mine.utf8, hash.lowercased().utf8).reduce(0) { $0 | ($1.0 ^ $1.1) } == 0
        }
        guard fits(fields) || fits(fields.filter { $0.key != "signature" }) else { return false }
        }
        guard let when = fields["auth_date"].flatMap(Double.init), when > since.timeIntervalSince1970 - 300, when < now.timeIntervalSince1970 + 300,
              let user = fields["user"].flatMap({ try? JSONSerialization.jsonObject(with: Data($0.utf8)) }) as? [String: Any] else { return false }
        return Telegram.number(user["id"]) == chat
    }
}
