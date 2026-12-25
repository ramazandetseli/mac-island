import Foundation

enum Target: String {
    case word, pdf, images, text, jpg, png, merge, shrink, study, translate, gif, video
}

struct Choice: Equatable {
    var target: Target
    var label: String
}

enum Choices {
    static let pictures = ["png", "jpg", "jpeg", "heic", "gif", "webp", "tiff", "tif", "bmp"]
    static let movies = ["mov", "mp4", "m4v"]
    static let notes = ["txt", "md"]
    static let writing = ["docx", "doc", "rtf", "odt", "pages"]
    static let office = ["pptx": "Keynote", "ppt": "Keynote", "key": "Keynote", "xlsx": "Numbers", "xls": "Numbers", "numbers": "Numbers"]

    static func all(for files: [URL], turkish: Bool) -> [Choice] {
        func say(_ english: String, _ local: String) -> String { turkish ? local : english }
        let kinds = Set(files.map { $0.pathExtension.lowercased() })
        guard !kinds.isEmpty else { return [] }
        let study = Choice(target: .study, label: say("Quiz me on it (AI)", "Bana soru sor, ders modu (AI)"))
        let translate = Choice(target: .translate, label: say("Translate to English, Word (AI)", "Türkçeye çevir, Word (AI)"))
        let word = Choice(target: .word, label: say("Word, text only", "Word, sadece yazılar"))
        let shrink = Choice(target: .shrink, label: say("Smaller PDF", "PDF'i küçült"))
        let text = Choice(target: .text, label: say("Plain text", "Düz metin"))
        if kinds == ["pdf"] {
            if files.count > 1 { return [Choice(target: .merge, label: say("Merge into one PDF", "Tek PDF'te birleştir")), word, shrink] }
            return [study, word, translate, shrink, Choice(target: .images, label: say("Pictures, one per page", "Resim, her sayfa ayrı")), text]
        }
        if kinds.isSubset(of: movies) {
            return [Choice(target: .gif, label: say("GIF, good for a README", "GIF, README için")), Choice(target: .video, label: say("Smaller MP4", "Küçük MP4"))]
        }
        if kinds.isSubset(of: notes) { return files.count == 1 ? [study, translate] : [] }
        if kinds.isSubset(of: pictures) {
            let other: Target = kinds.isSubset(of: ["jpg", "jpeg"]) ? .png : .jpg
            return [
                Choice(target: .pdf, label: files.count > 1 ? say("One PDF with all of them", "Hepsi tek PDF'te") : "PDF"),
                Choice(target: other, label: other.rawValue.uppercased()),
                Choice(target: .text, label: say("The text in the picture", "Resimdeki yazı")),
            ]
        }
        if kinds.isSubset(of: writing) {
            let readable = !kinds.contains("pages")
            var result = [Choice(target: .pdf, label: "PDF")]
            if readable, files.count == 1 { result += [study, translate] }
            if kinds != ["docx"] { result.append(Choice(target: .word, label: "Word")) }
            if readable { result.append(text) }
            return result
        }
        if kinds.allSatisfy({ office[$0] != nil }) { return [Choice(target: .pdf, label: "PDF")] }
        return []
    }

    static func rate(_ seconds: Double) -> (frames: Int, step: Double) {
        let step = max(0.1, seconds / 300)
        return (max(1, Int(seconds / step)), step)
    }

    static func free(_ folder: URL, _ name: String, _ kind: String, taken: (URL) -> Bool) -> URL {
        func path(_ name: String) -> URL { folder.appendingPathComponent(kind.isEmpty ? name : name + "." + kind) }
        var result = path(name)
        var number = 2
        while taken(result) {
            result = path("\(name) \(number)")
            number += 1
        }
        return result
    }

    static func joins(_ lines: [String]) -> [Bool] {
        let clean = lines.map { $0.trimmingCharacters(in: .whitespaces) }
        let lengths = clean.map(\.count).filter { $0 > 0 }.sorted()
        guard let long = lengths.isEmpty ? nil : lengths[lengths.count * 4 / 5], long > 25 else { return lines.map { _ in false } }
        return clean.indices.map { index in
            guard index + 1 < clean.count, let start = clean[index + 1].first, let end = clean[index].last else { return false }
            let next = clean[index + 1]
            let listed = "•●▪◦–—*-".contains(start) || next.range(of: "^(\\d{1,2}|[a-zA-Z])[.)]\\s", options: .regularExpression) != nil
            if listed { return false }
            if start.isLowercase, clean[index].count > long / 3 { return true }
            return clean[index].count * 4 >= long * 3 && !".:!?".contains(end)
        }
    }
}
