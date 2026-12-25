import Foundation

struct Asset: Codable, Equatable {
    var name: String
    var symbol: String
}

struct Quote: Equatable {
    var name: String
    var price: Double
    var change: Double
}

enum Market {
    static let gram = "GRAM-GOLD-TRY"

    static func defaults(turkish: Bool) -> [Asset] {
        turkish ? [
            Asset(name: "Dolar", symbol: "USDTRY=X"), Asset(name: "Euro", symbol: "EURTRY=X"),
            Asset(name: "Gram altın", symbol: gram), Asset(name: "BIST 100", symbol: "XU100.IS"),
        ] : [
            Asset(name: "EUR/USD", symbol: "EURUSD=X"), Asset(name: "Gold", symbol: "GC=F"),
            Asset(name: "S&P 500", symbol: "^GSPC"), Asset(name: "Bitcoin", symbol: "BTC-USD"),
        ]
    }

    static func load(from url: URL, turkish: Bool) -> [Asset] {
        if let data = try? Data(contentsOf: url) {
            let list = (try? JSONDecoder().decode([Asset].self, from: data)) ?? []
            return Array(list.filter { !$0.symbol.isEmpty }.prefix(8))
        }
        let first = defaults(turkish: turkish)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .withoutEscapingSlashes]
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? encoder.encode(first).write(to: url)
        return first
    }

    static func symbols(for assets: [Asset]) -> [String] {
        Array(Set(assets.flatMap { $0.symbol == gram ? ["GC=F", "USDTRY=X"] : [$0.symbol] })).sorted()
    }

    static func parse(_ data: Data) -> (price: Double, before: Double)? {
        guard let root = (try? JSONSerialization.jsonObject(with: data)) as? JSON,
              let result = ((root["chart"] as? JSON)?["result"] as? [JSON])?.first,
              let meta = result["meta"] as? JSON,
              let price = (meta["regularMarketPrice"] as? NSNumber)?.doubleValue, price > 0 else { return nil }
        let before = ((meta["chartPreviousClose"] ?? meta["previousClose"]) as? NSNumber)?.doubleValue ?? price
        return (price, before > 0 ? before : price)
    }

    static func quotes(_ assets: [Asset], _ found: [String: (price: Double, before: Double)]) -> [Quote] {
        assets.compactMap { asset in
            var value = found[asset.symbol]
            if asset.symbol == gram, let gold = found["GC=F"], let dollar = found["USDTRY=X"] {
                value = (gold.price * dollar.price / 31.1034768, gold.before * dollar.before / 31.1034768)
            }
            return value.map { Quote(name: asset.name, price: $0.price, change: ($0.price / $0.before - 1) * 100) }
        }
    }

    static func number(_ value: Double, digits: Int, turkish: Bool) -> String {
        let format = NumberFormatter()
        format.numberStyle = .decimal
        format.locale = Locale(identifier: turkish ? "tr_TR" : "en_US")
        format.minimumFractionDigits = digits
        format.maximumFractionDigits = digits
        return format.string(from: NSNumber(value: value)) ?? "\(value)"
    }

    static func price(_ value: Double, turkish: Bool) -> String {
        number(value, digits: value >= 1000 ? 0 : value >= 5 ? 2 : 4, turkish: turkish)
    }

    static func fetch(_ assets: [Asset], done: @escaping ([Quote]) -> Void) {
        let group = DispatchGroup()
        let lock = NSLock()
        var found: [String: (price: Double, before: Double)] = [:]
        for symbol in symbols(for: assets) {
            guard let name = symbol.addingPercentEncoding(withAllowedCharacters: .alphanumerics),
                  let url = URL(string: "https://query1.finance.yahoo.com/v8/finance/chart/\(name)?range=1d&interval=1d") else { continue }
            group.enter()
            URLSession.shared.dataTask(with: URLRequest(url: url, timeoutInterval: 10)) { data, _, _ in
                if let value = data.flatMap(parse) { lock.withLock { found[symbol] = value } }
                group.leave()
            }.resume()
        }
        group.notify(queue: .main) { done(quotes(assets, lock.withLock { found })) }
    }
}
