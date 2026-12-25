import Foundation

struct Spoken {
    private var kept: [String] = []
    private var now = ""

    var text: String { (kept + [now]).filter { !$0.isEmpty }.joined(separator: " ") }

    mutating func hear(_ next: String) {
        let old = now.split(separator: " ")
        let new = next.split(separator: " ")
        guard !new.isEmpty else { return }
        if new.count * 2 <= old.count, old[0].lowercased() != new[0].lowercased() { kept.append(now) }
        now = next
    }
}

enum Ogg {
    static func packets(_ data: Data) -> [Data]? {
        let bytes = [UInt8](data)
        var packets: [Data] = []
        var open = Data()
        var at = 0
        while at + 27 <= bytes.count {
            guard bytes[at] == 0x4F, bytes[at + 1] == 0x67, bytes[at + 2] == 0x67, bytes[at + 3] == 0x53 else { return nil }
            let count = Int(bytes[at + 26])
            var body = at + 27 + count
            guard body <= bytes.count else { break }
            if bytes[at + 5] & 1 == 0 { open = Data() }
            for size in bytes[(at + 27)..<(at + 27 + count)] {
                guard body + Int(size) <= bytes.count else { return packets.isEmpty ? nil : voice(packets) }
                open += bytes[body..<(body + Int(size))]
                body += Int(size)
                if size < 255 {
                    packets.append(open)
                    open = Data()
                }
            }
            at = body
        }
        return voice(packets)
    }

    private static func voice(_ packets: [Data]) -> [Data]? {
        guard packets.count > 2, packets[0].starts(with: Data("OpusHead".utf8)) else { return nil }
        return packets.dropFirst(2).filter { !$0.isEmpty }
    }

    static func frames(_ packet: Data) -> Int {
        guard let head = packet.first else { return 0 }
        let kind = Int(head >> 3)
        let each = kind < 12 ? [480, 960, 1920, 2880][kind & 3] : kind < 16 ? [480, 960][kind & 1] : [120, 240, 480, 960][kind & 3]
        switch head & 3 {
        case 0: return each
        case 3: return packet.count > 1 ? each * Int(packet[packet.startIndex + 1] & 63) : 0
        default: return each * 2
        }
    }
}
