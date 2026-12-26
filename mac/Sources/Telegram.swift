import Foundation

struct Telegram {
    typealias JSON = [String: Any]

    struct Button: Equatable {
        var title: String
        var data = ""
        var app: String?
    }

    struct Incoming: Equatable {
        var update: Int64
        var chat: Int64
        var sender: Int64
        var alone: Bool
        var date: Date?
        var text: String?
        var pressed: String?
        var press: String?
        var message: Int64?
        var answers: Int64?
        var file: String?
        var name: String?
        var voice: String?
        /// Set by the shared bot for a button of its menu.
        var feature: String?

        init?(_ raw: JSON) {
            guard let update = Telegram.number(raw["update_id"]) else { return nil }
            self.update = update
            feature = raw["feature"] as? String
            let query = raw["callback_query"] as? JSON
            guard let message = (query?["message"] ?? raw["message"]) as? JSON, let place = message["chat"] as? JSON,
                  let chat = Telegram.number(place["id"]), let from = (query ?? message)["from"] as? JSON, let sender = Telegram.number(from["id"]) else { return nil }
            self.chat = chat
            self.sender = sender
            alone = place["type"] as? String == "private"
            self.message = Telegram.number(message["message_id"])
            if let query {
                pressed = query["data"] as? String
                press = query["id"] as? String
                return
            }
            date = Telegram.number(message["date"]).map { Date(timeIntervalSince1970: Double($0)) }
            text = (message["text"] ?? message["caption"]) as? String
            answers = Telegram.number((message["reply_to_message"] as? JSON)?["message_id"])
            if let note = message["voice"] as? JSON {
                voice = note["file_id"] as? String
            } else if let document = message["document"] as? JSON {
                file = document["file_id"] as? String
                name = document["file_name"] as? String
            } else if let photo = (message["photo"] as? [JSON])?.last {
                file = photo["file_id"] as? String
            }
        }
    }

    var token: String
    var base = "https://api.telegram.org"
    /// The token is this Mac's own secret, and base is the server of the shared bot.
    var shared = false

    func request(_ path: String, wait: Double) -> URLRequest {
        var request = URLRequest(url: URL(string: shared ? "\(base)/\(path)" : "\(base)/bot\(token)/\(path)")!, timeoutInterval: wait)
        if shared { request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization") }
        return request
    }

    static func number(_ value: Any?) -> Int64? { (value as? NSNumber)?.int64Value }

    static func token(in text: String) -> String? {
        text.range(of: "\\b\\d{6,12}:[A-Za-z0-9_-]{30,50}", options: .regularExpression).map { String(text[$0]) }
    }

    func call(_ method: String, _ body: JSON = [:], wait: Double = 20) -> (result: Any?, code: Int) {
        var request = self.request(shared && !["pair", "forget", "state"].contains(method) ? "call/" + method : method, wait: wait)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        return answer(to: request, wait: wait)
    }

    func upload(_ method: String, field: String, chat: Int64, data: Data, name: String, caption: String = "") -> Bool {
        if shared {
            var request = self.request(field, wait: 180)
            request.httpMethod = "POST"
            request.setValue((try? JSONSerialization.data(withJSONObject: ["name": name, "caption": caption]))?.base64EncodedString(), forHTTPHeaderField: "X-About")
            request.httpBody = data
            return answer(to: request, wait: 180).result != nil
        }
        let border = "kavra-\(UUID().uuidString)"
        var body = Data()
        for (key, value) in [("chat_id", "\(chat)"), ("caption", String(caption.prefix(900)))] {
            body += Data("--\(border)\r\nContent-Disposition: form-data; name=\"\(key)\"\r\n\r\n\(value)\r\n".utf8)
        }
        let safe = name.replacingOccurrences(of: "\"", with: "'").filter { !$0.isNewline }
        body += Data("--\(border)\r\nContent-Disposition: form-data; name=\"\(field)\"; filename=\"\(safe)\"\r\nContent-Type: application/octet-stream\r\n\r\n".utf8)
        body += data + Data("\r\n--\(border)--\r\n".utf8)
        var request = self.request(method, wait: 180)
        request.httpMethod = "POST"
        request.setValue("multipart/form-data; boundary=\(border)", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        return answer(to: request, wait: 180).result != nil
    }

    func download(_ file: String) -> (data: Data, name: String)? {
        if shared {
            let found = fetch(request("file/" + (file.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? file), wait: 120), wait: 120)
            return found.code == 200 ? found.data.map { ($0, found.name.removingPercentEncoding ?? "") } : nil
        }
        guard let info = call("getFile", ["file_id": file]).result as? JSON, let path = info["file_path"] as? String,
              let url = URL(string: "\(base)/file/bot\(token)/\(path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? path)"),
              let data = fetch(URLRequest(url: url, timeoutInterval: 120), wait: 120).data else { return nil }
        return (data, (path as NSString).lastPathComponent)
    }

    private func answer(to request: URLRequest, wait: Double) -> (result: Any?, code: Int) {
        let (data, code, _) = fetch(request, wait: wait)
        let json = data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? JSON
        return (json?["ok"] as? Bool == true ? json?["result"] : nil, code)
    }

    private func fetch(_ request: URLRequest, wait: Double) -> (data: Data?, code: Int, name: String) {
        let done = DispatchSemaphore(value: 0)
        var found: (Data?, Int, String) = (nil, 0, "")
        let task = Self.session.dataTask(with: request) { data, response, _ in
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            found = (code == 0 || (code >= 400 && data == nil) ? nil : data, code, (response as? HTTPURLResponse)?.value(forHTTPHeaderField: "X-Name") ?? "")
            done.signal()
        }
        task.resume()
        if done.wait(timeout: .now() + wait + 5) == .timedOut {
            task.cancel()
            return (nil, 0, "")
        }
        return found
    }

    private static let session = URLSession(configuration: .ephemeral)

    static func clip(_ text: String, _ limit: Int = 4000) -> String {
        text.count <= limit ? text : String(text.prefix(limit - 1)) + "…"
    }
}
