import CryptoKit
import Foundation

final class Line {
    private let socket: Int32
    private let queue = DispatchQueue(label: "kavra.line", qos: .userInteractive)
    private let guardian = NSLock()
    private var open = true

    init(_ socket: Int32) {
        self.socket = socket
    }

    func send(_ text: String) { send(1, Data(text.utf8)) }
    func send(_ data: Data) { send(2, data) }

    func send(json: [String: Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: json) else { return }
        send(1, data)
    }

    func close() {
        guardian.lock()
        defer { guardian.unlock() }
        if open { _ = shutdown(socket, Int32(SHUT_RDWR)) }
        open = false
    }

    func read(_ heard: (String) -> Void, sound: (Data) -> Void = { _ in }) {
        var whole = Data()
        var raw = false
        while let head = Wire.take(2, from: socket) {
            let code = head[0] & 15
            var count = Int(head[1] & 127)
            guard head[1] & 128 != 0 else { break }
            if count > 125 {
                guard let more = Wire.take(count == 126 ? 2 : 8, from: socket), more.count == 2 || more.prefix(4).allSatisfy({ $0 == 0 }) else { break }
                count = more.reduce(0) { $0 << 8 | Int($1) }
            }
            guard count + whole.count <= 262_144, let mask = Wire.take(4, from: socket), var body = Wire.take(count, from: socket) else { break }
            for index in body.indices { body[index] ^= mask[index & 3] }
            if code == 8 { break }
            if code == 9 { send(10, Data(body)) }
            guard code < 3 else { continue }
            if code != 0 { raw = code == 2 }
            whole += body
            guard head[0] & 128 != 0 else { continue }
            if raw { sound(whole) } else { heard(String(decoding: whole, as: UTF8.self)) }
            whole = Data()
        }
        close()
        queue.sync {}
    }

    private func send(_ code: UInt8, _ body: Data) {
        let frame = Self.head(code, body.count) + body
        queue.async {
            if !Wire.give(frame, to: self.socket) { self.close() }
        }
    }

    private static func head(_ code: UInt8, _ count: Int) -> Data {
        var head = Data([128 | code])
        if count < 126 {
            head.append(UInt8(count))
        } else if count < 65536 {
            head.append(126)
            withUnsafeBytes(of: UInt16(count).bigEndian) { head.append(contentsOf: $0) }
        } else {
            head.append(127)
            withUnsafeBytes(of: UInt64(count).bigEndian) { head.append(contentsOf: $0) }
        }
        return head
    }
}

final class Wire {
    private(set) var port: UInt16 = 0
    private let secret: String
    private let page: (String) -> String
    private let joined: (Line) -> Void
    private var socket: Int32 = -1

    init(secret: String, page: @escaping (String) -> String, joined: @escaping (Line) -> Void) {
        self.secret = secret
        self.page = page
        self.joined = joined
    }

    func start() -> Bool {
        #if canImport(Darwin)
        let kind = SOCK_STREAM
        #else
        let kind = Int32(SOCK_STREAM.rawValue)
        #endif
        let made = Foundation.socket(AF_INET, kind, 0)
        guard made >= 0 else { return false }
        var place = sockaddr_in()
        place.sin_family = sa_family_t(AF_INET)
        place.sin_addr.s_addr = in_addr_t(0x7F00_0001).bigEndian
        var size = socklen_t(MemoryLayout<sockaddr_in>.size)
        let ready = withUnsafeMutablePointer(to: &place) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(made, $0, size) == 0 && listen(made, 16) == 0 && getsockname(made, $0, &size) == 0 }
        }
        guard ready else {
            _ = Foundation.close(made)
            return false
        }
        socket = made
        port = UInt16(bigEndian: place.sin_port)
        Thread.detachNewThread { [self] in
            while true {
                let guest = accept(made, nil, nil)
                if guest < 0 { break }
                Self.limit(guest, seconds: 25)
                Thread.detachNewThread { self.serve(guest) }
            }
        }
        return true
    }

    func stop() {
        guard socket >= 0 else { return }
        _ = shutdown(socket, Int32(SHUT_RDWR))
        _ = Foundation.close(socket)
        socket = -1
    }

    private func serve(_ guest: Int32) {
        defer { _ = Foundation.close(guest) }
        guard let head = Self.head(from: guest) else { return }
        let rows = head.components(separatedBy: "\r\n")
        let words = rows[0].split(separator: " ")
        guard words.count == 3, words[0] == "GET" else { return }
        var fields: [String: String] = [:]
        for row in rows.dropFirst() {
            guard let colon = row.firstIndex(of: ":") else { continue }
            fields[row[..<colon].lowercased()] = row[row.index(after: colon)...].trimmingCharacters(in: .whitespaces)
        }
        let path = String(words[1].prefix { $0 != "?" })
        switch path {
        case "/" + secret:
            let mark = UUID().uuidString
            let host = fields["host"].flatMap { $0.range(of: "^[A-Za-z0-9.:-]+$", options: .regularExpression) == nil ? nil : $0 } ?? "localhost"
            let rules = "default-src 'none'; script-src https://telegram.org 'nonce-\(mark)'; style-src 'unsafe-inline'; connect-src wss://\(host) ws://127.0.0.1:\(port); frame-ancestors https://web.telegram.org; base-uri 'none'; form-action 'none'"
            Self.answer(guest, "200 OK", page(mark), ["Content-Type: text/html; charset=utf-8", "Content-Security-Policy: " + rules])
        case "/" + secret + "/ok":
            Self.answer(guest, "200 OK", "kavra", ["Content-Type: text/plain"])
        case "/" + secret + "/line":
            guard fields["upgrade"]?.lowercased() == "websocket", let key = fields["sec-websocket-key"] else { return Self.answer(guest, "400 Bad Request", "", []) }
            let proof = Data(Insecure.SHA1.hash(data: Data((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").utf8))).base64EncodedString()
            guard Self.give(Data("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: \(proof)\r\n\r\n".utf8), to: guest) else { return }
            joined(Line(guest))
        default:
            Self.answer(guest, "404 Not Found", "", [])
        }
    }

    private static func answer(_ guest: Int32, _ state: String, _ body: String, _ fields: [String]) {
        let head = ["HTTP/1.1 " + state, "Content-Length: \(body.utf8.count)", "Cache-Control: no-store", "Referrer-Policy: no-referrer", "X-Content-Type-Options: nosniff", "Connection: close"] + fields
        _ = give(Data((head.joined(separator: "\r\n") + "\r\n\r\n" + body).utf8), to: guest)
    }

    private static func head(from guest: Int32) -> String? {
        var data = Data()
        while data.count < 16_384, let byte = take(1, from: guest) {
            data += byte
            if data.suffix(4) == Data([13, 10, 13, 10]) { return String(decoding: data, as: UTF8.self) }
        }
        return nil
    }

    private static func limit(_ guest: Int32, seconds: Int) {
        var patience = timeval(tv_sec: .init(seconds), tv_usec: 0)
        let size = socklen_t(MemoryLayout<timeval>.size)
        _ = setsockopt(guest, SOL_SOCKET, SO_RCVTIMEO, &patience, size)
        _ = setsockopt(guest, SOL_SOCKET, SO_SNDTIMEO, &patience, size)
        var yes: Int32 = 1
        _ = setsockopt(guest, Int32(IPPROTO_TCP), TCP_NODELAY, &yes, 4)
        #if canImport(Darwin)
        _ = setsockopt(guest, SOL_SOCKET, SO_NOSIGPIPE, &yes, 4)
        #endif
    }

    static func take(_ count: Int, from guest: Int32) -> [UInt8]? {
        var bytes = [UInt8](repeating: 0, count: count)
        var done = 0
        while done < count {
            let got = bytes.withUnsafeMutableBytes { recv(guest, $0.baseAddress! + done, count - done, 0) }
            guard got > 0 else { return nil }
            done += got
        }
        return bytes
    }

    static func give(_ data: Data, to guest: Int32) -> Bool {
        #if canImport(Darwin)
        let quiet: Int32 = 0
        #else
        let quiet = Int32(MSG_NOSIGNAL)
        #endif
        return data.withUnsafeBytes { bytes in
            var done = 0
            while done < bytes.count {
                let sent = Foundation.send(guest, bytes.baseAddress! + done, bytes.count - done, quiet)
                guard sent > 0 else { return false }
                done += sent
            }
            return true
        }
    }
}
