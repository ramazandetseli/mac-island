import AppKit
import AVFoundation
import CoreText
import ImageIO
import PDFKit
import Vision

enum Convert {
    static func run(_ files: [URL], to target: Target, spare: URL) -> [URL] {
        guard let first = files.first else { return [] }
        let name = first.deletingPathExtension().lastPathComponent
        switch target {
        case .merge:
            return write(near: first, name + (turkish ? " birleşik" : " merged"), "pdf", spare: spare) { merge(files)?.write(to: $0) ?? false }
        case .pdf where Choices.pictures.contains(first.pathExtension.lowercased()):
            return write(near: first, name, "pdf", spare: spare) { album(files)?.write(to: $0) ?? false }
        default:
            return files.flatMap { one($0, to: target, spare: spare) }
        }
    }

    private static func one(_ file: URL, to target: Target, spare: URL) -> [URL] {
        let name = file.deletingPathExtension().lastPathComponent
        let kind = file.pathExtension.lowercased()
        switch target {
        case .word:
            return write(near: file, name, "docx", spare: spare) { url in
                if kind == "pages" { return iWork("Pages", file, url, "Microsoft Word") }
                guard let text = kind == "pdf" ? read(pdf: file, styled: true) : document(file) else { return false }
                let range = NSRange(location: 0, length: text.length)
                let data = try? text.data(from: range, documentAttributes: [.documentType: NSAttributedString.DocumentType.officeOpenXML])
                return data.map { save($0, url) } ?? false
            }
        case .text:
            return write(near: file, name, "txt", spare: spare) { url in
                words(in: file).map { save(Data($0.utf8), url) } ?? false
            }
        case .shrink:
            return write(near: file, name + (turkish ? " küçük" : " small"), "pdf", spare: spare) { url in
                guard let pdf = PDFDocument(url: file), !pdf.isLocked,
                      pdf.write(to: url, withOptions: [.optimizeImagesForScreenOption: true, .saveImagesAsJPEGOption: true]) else { return false }
                return Double(size(url)) < Double(size(file)) * 0.95
            }
        case .gif:
            return write(near: file, name, "gif", spare: spare) { gif(file, to: $0) }
        case .video:
            return write(near: file, name + (turkish ? " küçük" : " small"), "mp4", spare: spare) { film(file, to: $0) }
        case .jpg, .png:
            return write(near: file, name, target.rawValue, spare: spare) { url in
                guard let image = NSImage(contentsOf: file) else { return false }
                return picture(image, target).map { save($0, url) } ?? false
            }
        case .images:
            guard let pdf = PDFDocument(url: file), pdf.pageCount > 0 else { return [] }
            if pdf.pageCount == 1 {
                return write(near: file, name, "png", spare: spare) { url in
                    pdf.page(at: 0).flatMap { picture(shot($0), .png) }.map { save($0, url) } ?? false
                }
            }
            return write(near: file, name + (turkish ? " sayfalar" : " pages"), "", spare: spare) { folder in
                guard (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil else { return false }
                return (0..<pdf.pageCount).allSatisfy { index in
                    autoreleasepool {
                        let url = folder.appendingPathComponent(String(format: "%03d.png", index + 1))
                        return pdf.page(at: index).flatMap { picture(shot($0), .png) }.map { save($0, url) } ?? false
                    }
                }
            }
        case .pdf:
            return write(near: file, name, "pdf", spare: spare) { url in
                let app = Choices.office[kind] ?? "Pages"
                if iWork(app, file, url, "PDF") || libre(file, url) { return true }
                guard Choices.office[kind] == nil, kind != "pages", let text = document(file) else { return false }
                return typeset(text, to: url)
            }
        case .merge, .study, .translate:
            return []
        }
    }

    static func words(in file: URL) -> String? {
        let kind = file.pathExtension.lowercased()
        let text: String?
        if kind == "pdf" {
            text = read(pdf: file, styled: false)?.string
        } else if Choices.pictures.contains(kind) {
            text = NSImage(contentsOf: file).flatMap { $0.cgImage(forProposedRect: nil, context: nil, hints: nil) }.map(recognize)
        } else if Choices.notes.contains(kind) {
            text = try? String(contentsOf: file, encoding: .utf8)
        } else {
            text = document(file)?.string
        }
        guard let text, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
        return text
    }

    static func book(_ text: String, near file: URL, spare: URL) -> [URL] {
        let result = NSMutableAttributedString(string: "")
        for line in text.components(separatedBy: "\n") where !line.trimmingCharacters(in: .whitespaces).isEmpty {
            let head = line.hasPrefix("#")
            let words = head ? line.drop { $0 == "#" || $0 == " " } : Substring(line)
            let font = NSFont(name: head ? "Arial-BoldMT" : "ArialMT", size: head ? 14 : 11) ?? NSFont.systemFont(ofSize: 11)
            let style = NSMutableParagraphStyle()
            style.paragraphSpacing = 8
            result.append(NSAttributedString(string: words + "\n", attributes: [.font: font, .paragraphStyle: style]))
        }
        let name = file.deletingPathExtension().lastPathComponent + (turkish ? " Türkçe" : " English")
        return write(near: file, name, "docx", spare: spare) { url in
            let data = try? result.data(from: NSRange(location: 0, length: result.length), documentAttributes: [.documentType: NSAttributedString.DocumentType.officeOpenXML])
            return data.map { save($0, url) } ?? false
        }
    }

    private static func size(_ url: URL) -> Int {
        ((try? FileManager.default.attributesOfItem(atPath: url.path))?[.size] as? NSNumber)?.intValue ?? 0
    }

    private static func gif(_ file: URL, to url: URL) -> Bool {
        let movie = AVURLAsset(url: file)
        let seconds = CMTimeGetSeconds(movie.duration)
        guard seconds > 0, seconds <= 120 else { return false }
        let (frames, step) = Choices.rate(seconds)
        guard let output = CGImageDestinationCreateWithURL(url as CFURL, "com.compuserve.gif" as CFString, frames, nil) else { return false }
        CGImageDestinationSetProperties(output, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]] as CFDictionary)
        let camera = AVAssetImageGenerator(asset: movie)
        camera.appliesPreferredTrackTransform = true
        camera.maximumSize = CGSize(width: 720, height: 720)
        camera.requestedTimeToleranceBefore = CMTime(seconds: step / 2, preferredTimescale: 600)
        camera.requestedTimeToleranceAfter = CMTime(seconds: step / 2, preferredTimescale: 600)
        let delay = [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFDelayTime: step]] as CFDictionary
        var last: CGImage?
        for index in 0..<frames {
            autoreleasepool {
                if let image = try? camera.copyCGImage(at: CMTime(seconds: Double(index) * step, preferredTimescale: 600), actualTime: nil) { last = image }
                if let last { CGImageDestinationAddImage(output, last, delay) }
            }
        }
        return last != nil && CGImageDestinationFinalize(output)
    }

    private static func film(_ file: URL, to url: URL) -> Bool {
        guard let export = AVAssetExportSession(asset: AVURLAsset(url: file), presetName: AVAssetExportPreset1280x720) else { return false }
        export.outputURL = url
        export.outputFileType = .mp4
        export.shouldOptimizeForNetworkUse = true
        let wait = DispatchSemaphore(value: 0)
        export.exportAsynchronously { wait.signal() }
        wait.wait()
        return export.status == .completed
    }

    private static func write(near file: URL, _ name: String, _ kind: String, spare: URL, _ work: (URL) -> Bool) -> [URL] {
        let temporary = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: temporary) }
        try? FileManager.default.createDirectory(at: temporary, withIntermediateDirectories: true)
        let made = temporary.appendingPathComponent(kind.isEmpty ? "result" : "result." + kind)
        guard work(made), FileManager.default.fileExists(atPath: made.path) else { return [] }
        for folder in [file.deletingLastPathComponent(), spare] {
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let place = Choices.free(folder, name, kind) { FileManager.default.fileExists(atPath: $0.path) }
            if (try? FileManager.default.moveItem(at: made, to: place)) != nil { return [place] }
        }
        return []
    }

    private static func save(_ data: Data, _ url: URL) -> Bool {
        (try? data.write(to: url)) != nil
    }

    private static func document(_ file: URL) -> NSAttributedString? {
        try? NSAttributedString(url: file, options: [:], documentAttributes: nil)
    }

    private static func merge(_ files: [URL]) -> PDFDocument? {
        let result = PDFDocument()
        for file in files {
            guard let pdf = PDFDocument(url: file), !pdf.isLocked else { return nil }
            for index in 0..<pdf.pageCount {
                if let page = pdf.page(at: index)?.copy() as? PDFPage { result.insert(page, at: result.pageCount) }
            }
        }
        return result.pageCount > 0 ? result : nil
    }

    private static func album(_ files: [URL]) -> PDFDocument? {
        let result = PDFDocument()
        for file in files {
            guard let page = NSImage(contentsOf: file).flatMap({ PDFPage(image: $0) }) else { return nil }
            result.insert(page, at: result.pageCount)
        }
        return result
    }

    private static func shot(_ page: PDFPage) -> NSImage {
        let box = page.bounds(for: .cropBox).size
        let turned = page.rotation % 180 != 0
        let scale = 2.5
        return page.thumbnail(of: CGSize(width: (turned ? box.height : box.width) * scale, height: (turned ? box.width : box.height) * scale), for: .cropBox)
    }

    private static func picture(_ image: NSImage, _ target: Target) -> Data? {
        guard let pixels = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else { return nil }
        let bitmap = NSBitmapImageRep(cgImage: pixels)
        return target == .jpg ? bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.9]) : bitmap.representation(using: .png, properties: [:])
    }

    private static func recognize(_ image: CGImage) -> String {
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        let known = (try? request.supportedRecognitionLanguages()) ?? []
        let wanted = (turkish ? ["tr-TR", "en-US"] : ["en-US"]).filter { known.contains($0) }
        if !wanted.isEmpty { request.recognitionLanguages = wanted }
        try? VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
        return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
    }

    private static func read(pdf file: URL, styled: Bool) -> NSAttributedString? {
        guard let pdf = PDFDocument(url: file), !pdf.isLocked else { return nil }
        let result = NSMutableAttributedString(string: "")
        let plain = NSFont(name: "Arial", size: 11) ?? NSFont.systemFont(ofSize: 11)
        for index in 0..<pdf.pageCount {
            autoreleasepool {
                guard let page = pdf.page(at: index) else { return }
                var text = NSMutableAttributedString(attributedString: page.attributedString ?? NSAttributedString(string: ""))
                if text.string.filter({ $0.isLetter || $0.isNumber }).count < 8,
                   let image = shot(page).cgImage(forProposedRect: nil, context: nil, hints: nil) {
                    text = NSMutableAttributedString(string: recognize(image), attributes: [.font: plain])
                }
                if styled { tidy(text, plain) }
                flow(text)
                if index > 0 { result.append(NSAttributedString(string: styled ? "\u{0C}" : "\n\n")) }
                result.append(text)
            }
        }
        return result.string.contains { $0.isLetter || $0.isNumber } ? result : nil
    }

    private static func tidy(_ text: NSMutableAttributedString, _ plain: NSFont) {
        let whole = NSRange(location: 0, length: text.length)
        var fonts: [(NSRange, NSFont)] = []
        text.enumerateAttribute(.font, in: whole) { value, range, _ in
            let old = value as? NSFont ?? plain
            let name = old.fontName.lowercased()
            let bold = name.contains("bold") || name.contains("black") || name.contains("heavy")
            let slanted = name.contains("italic") || name.contains("oblique")
            let face = bold ? (slanted ? "Arial-BoldItalicMT" : "Arial-BoldMT") : (slanted ? "Arial-ItalicMT" : "ArialMT")
            let size = min(72, max(6, (old.pointSize * 2).rounded() / 2))
            fonts.append((range, NSFont(name: face, size: size) ?? plain))
        }
        text.setAttributes([:], range: whole)
        for (range, font) in fonts { text.addAttribute(.font, value: font, range: range) }
    }

    private static func flow(_ text: NSMutableAttributedString) {
        let lines = text.string.components(separatedBy: "\n")
        let joins = Choices.joins(lines)
        var end = text.length
        for index in lines.indices.reversed() {
            let start = end - (lines[index] as NSString).length
            if index > 0, joins[index - 1] {
                let split = lines[index - 1].hasSuffix("-") && lines[index].first?.isLowercase == true
                text.replaceCharacters(in: NSRange(location: start - (split ? 2 : 1), length: split ? 2 : 1), with: split ? "" : " ")
            }
            end = start - 1
        }
    }

    private static func typeset(_ text: NSAttributedString, to url: URL) -> Bool {
        var paper = CGRect(x: 0, y: 0, width: 595, height: 842)
        guard text.length > 0, let context = CGContext(url as CFURL, mediaBox: &paper, nil) else { return false }
        let setter = CTFramesetterCreateWithAttributedString(text)
        var start = 0
        while start < text.length {
            context.beginPDFPage(nil)
            let frame = CTFramesetterCreateFrame(setter, CFRange(location: start, length: 0), CGPath(rect: paper.insetBy(dx: 64, dy: 64), transform: nil), nil)
            CTFrameDraw(frame, context)
            context.endPDFPage()
            let shown = CTFrameGetVisibleStringRange(frame).length
            if shown == 0 { break }
            start += shown
        }
        context.closePDF()
        return start >= text.length
    }

    private static func iWork(_ app: String, _ file: URL, _ url: URL, _ format: String) -> Bool {
        let place = ["com.apple.iWork.\(app)", "com.apple.\(app)"].compactMap { NSWorkspace.shared.urlForApplication(withBundleIdentifier: $0) }.first
        guard let place, !place.path.contains("\"") else { return false }
        let script = """
        on run argv
            set source to POSIX file (item 1 of argv)
            set target to POSIX file (item 2 of argv)
            with timeout of 120 seconds
                tell application "\(place.path)"
                    set opened to open source
                    try
                        export opened to target as \(format)
                    end try
                    close opened saving no
                end tell
            end timeout
        end run
        """
        let beside = file.deletingLastPathComponent().appendingPathComponent("Kavra-\(UUID().uuidString)." + url.pathExtension)
        for target in [url, beside] {
            _ = launch("/usr/bin/osascript", ["-e", script, file.path, target.path])
            guard FileManager.default.fileExists(atPath: target.path) else { continue }
            return target == url || (try? FileManager.default.moveItem(at: target, to: url)) != nil
        }
        return false
    }

    private static func libre(_ file: URL, _ url: URL) -> Bool {
        let tool = "/Applications/LibreOffice.app/Contents/MacOS/soffice"
        guard FileManager.default.isExecutableFile(atPath: tool) else { return false }
        let folder = url.deletingLastPathComponent()
        guard launch(tool, ["--headless", "--convert-to", "pdf", "--outdir", folder.path, file.path]) else { return false }
        let made = folder.appendingPathComponent(file.deletingPathExtension().lastPathComponent + ".pdf")
        return made.path == url.path || (try? FileManager.default.moveItem(at: made, to: url)) != nil
    }

    static func finderSelection() -> [URL] {
        let script = """
        set found to ""
        tell application "Finder"
            repeat with one in (get selection)
                set found to found & POSIX path of (one as alias) & linefeed
            end repeat
        end tell
        return found
        """
        let pipe = Pipe()
        guard launch("/usr/bin/osascript", ["-e", script], output: pipe) else { return [] }
        let text = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        return text.split(separator: "\n").map { URL(fileURLWithPath: String($0)) }
    }

    private static func launch(_ tool: String, _ words: [String], output: Pipe? = nil) -> Bool {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = words
        process.standardOutput = output ?? FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        guard (try? process.run()) != nil else { return false }
        DispatchQueue.global().asyncAfter(deadline: .now() + 150) { if process.isRunning { process.terminate() } }
        process.waitUntilExit()
        return process.terminationStatus == 0
    }
}
