import AVFoundation
import SwiftUI
import Vision

enum CameraProblem {
    case denied, missing
}

final class Camera: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate {
    var seen: (Mouth?) -> Void = { _ in }
    var tilted: (Double?) -> Void = { _ in }
    var failed: (CameraProblem) -> Void = { _ in }

    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "kavra.camera", qos: .userInitiated)
    private let request = VNDetectFaceLandmarksRequest()
    private let pose: VNDetectFaceRectanglesRequest = {
        let request = VNDetectFaceRectanglesRequest()
        request.revision = VNDetectFaceRectanglesRequestRevision3
        return request
    }()
    private var ready = false
    private var reading = false
    private var glancing = false
    private var glanced = 0.0
    private var wanted: Bool { reading || glancing }

    func start() {
        open { self.reading = true }
    }

    func stop() {
        close { self.reading = false }
    }

    func glance(_ on: Bool) {
        if on { open { self.glancing = true } } else { close { self.glancing = false } }
    }

    private func open(_ change: @escaping () -> Void) {
        queue.async(execute: change)
        AVCaptureDevice.requestAccess(for: .video) { granted in
            self.queue.async {
                guard self.wanted else { return }
                guard granted else { return self.report(.denied) }
                guard self.ready || self.prepare() else { return self.report(.missing) }
                if self.wanted, !self.session.isRunning { self.session.startRunning() }
            }
        }
    }

    private func close(_ change: @escaping () -> Void) {
        queue.async {
            change()
            if !self.wanted, self.session.isRunning { self.session.stopRunning() }
        }
    }

    private func report(_ problem: CameraProblem) {
        DispatchQueue.main.async { self.failed(problem) }
    }

    private func prepare() -> Bool {
        let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .unspecified) ?? AVCaptureDevice.default(for: .video)
        guard let device, let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else { return false }
        let output = AVCaptureVideoDataOutput()
        guard session.canAddOutput(output) else { return false }
        session.beginConfiguration()
        if session.canSetSessionPreset(.vga640x480) { session.sessionPreset = .vga640x480 }
        session.addInput(input)
        session.addOutput(output)
        session.commitConfiguration()
        output.setSampleBufferDelegate(self, queue: queue)
        ready = true
        return true
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput buffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard wanted, let image = CMSampleBufferGetImageBuffer(buffer) else { return }
        let time = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(buffer))
        if glancing, abs(time - glanced) >= 0.5 {
            glanced = time
            try? VNImageRequestHandler(cvPixelBuffer: image, options: [:]).perform([pose])
            let face = pose.results?.max { $0.boundingBox.width < $1.boundingBox.width }
            let tilt = face?.pitch?.doubleValue
            if face == nil || tilt != nil { DispatchQueue.main.async { self.tilted(tilt) } }
        }
        guard reading else { return }
        let size = CGSize(width: CVPixelBufferGetWidth(image), height: CVPixelBufferGetHeight(image))
        try? VNImageRequestHandler(cvPixelBuffer: image, options: [:]).perform([request])
        let face = request.results?.max { $0.boundingBox.width < $1.boundingBox.width }
        let mouth = face?.landmarks.flatMap { self.mouth(in: $0, size: size, time: time) }
        DispatchQueue.main.async { self.seen(mouth) }
    }

    private func mouth(in marks: VNFaceLandmarks2D, size: CGSize, time: Double) -> Mouth? {
        guard let outer = marks.outerLips?.pointsInImage(imageSize: size),
              let inner = marks.innerLips?.pointsInImage(imageSize: size),
              let left = marks.leftEye?.pointsInImage(imageSize: size),
              let right = marks.rightEye?.pointsInImage(imageSize: size),
              !left.isEmpty, !right.isEmpty else { return nil }
        func middle(_ points: [CGPoint]) -> CGPoint {
            CGPoint(x: points.map(\.x).reduce(0, +) / CGFloat(points.count), y: points.map(\.y).reduce(0, +) / CGFloat(points.count))
        }
        return Mouth(time: time, outer: outer, inner: inner, eyes: (middle(left), middle(right)))
    }
}

final class LipReader: ObservableObject {
    static let quiz = turkish ? ["bir", "iki", "üç", "geç", "tamam"] : ["one", "two", "three", "skip", "okay"]
    static let rounds = 4

    @Published var mouth: Mouth?
    @Published var speaking = false
    @Published var missed = false
    @Published var problem: CameraProblem?
    @Published var stuck = false
    @Published var step = 0
    @Published var result: (right: Int, total: Int, mixed: String?)?

    var said: (String) -> Void = { _ in }
    var progressed: (Double) -> Void = { _ in }
    var moved: (Gesture) -> Void = { _ in }
    var tilted: (Double?) -> Void = { _ in }
    var blocked: () -> Void = {}

    private struct Old: Codable {
        var words: [String]
        var samples: [[Utterance]]
    }

    private var known: [String: [Utterance]] = [:]
    private var lexicon: Lexicon?
    private let camera = Camera()
    private var listener = Listener()
    private var head = Head()
    private var lesson: [String] = []
    private var fresh: [Utterance]?
    private var context: [String] = []
    private var caught = Date()

    var total: Int { lesson.count * Self.rounds }
    var word: String { lesson.isEmpty ? "" : lesson[step % lesson.count] }

    init() {
        let store = UserDefaults.standard
        if let data = store.data(forKey: "mouth"), let saved = try? JSONDecoder().decode([String: [Utterance]].self, from: data) {
            known = saved
        } else if let data = store.data(forKey: "lexicon"), let old = try? JSONDecoder().decode(Old.self, from: data) {
            known = Dictionary(zip(old.words, old.samples)) { first, _ in first }
        }
        camera.seen = { [weak self] mouth in self?.see(mouth) }
        camera.tilted = { [weak self] tilt in self?.tilted(tilt) }
        camera.failed = { [weak self] problem in
            self?.problem = problem
            self?.blocked()
        }
    }

    func missing(_ words: [String]) -> [String] {
        words.filter { known[$0] == nil }
    }

    func use(_ words: [String]) {
        lexicon = missing(words).isEmpty ? Lexicon(words: words, samples: words.map { known[$0] ?? [] }) : nil
    }

    func start() {
        problem = nil
        listener = Listener()
        head = Head()
        camera.start()
    }

    func stop() {
        camera.stop()
        fresh = nil
        mouth = nil
        speaking = false
    }

    func glance(_ on: Bool) {
        camera.glance(on)
    }

    func train(_ words: [String], among all: [String]) {
        lesson = words
        context = all
        fresh = []
        step = 0
        caught = Date()
        stuck = false
        result = nil
        progressed(0)
    }

    func trainAgain() {
        train(lesson, among: context)
    }

    func undo() {
        guard step > 0, fresh != nil else { return }
        step -= 1
        fresh?.removeLast()
        progressed(Double(step) / Double(total))
    }

    private func see(_ next: Mouth?) {
        mouth = next
        let gesture = fresh == nil ? head.move(next) : nil
        let spoken = listener.hear(fresh == nil && head.moving ? nil : next)
        if let gesture { moved(gesture) }
        if speaking != listener.speaking { speaking = listener.speaking }
        if next == nil { caught = Date() }
        let late = fresh != nil && Date().timeIntervalSince(caught) > 8
        if stuck != late { stuck = late }
        guard let spoken else { return }
        caught = Date()
        if fresh != nil {
            learn(spoken)
        } else if let lexicon, let index = lexicon.match(spoken) {
            said(lexicon.words[index])
        } else {
            miss()
        }
    }

    func miss() {
        missed = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.9) { self.missed = false }
    }

    private func learn(_ spoken: Utterance) {
        fresh?.append(spoken)
        step += 1
        progressed(Double(step) / Double(total))
        guard step == total, let all = fresh else { return }
        for (index, word) in lesson.enumerated() {
            known[word] = stride(from: index, to: all.count, by: lesson.count).map { all[$0] }
        }
        fresh = nil
        result = Lexicon(words: context, samples: context.map { known[$0] ?? [] }).selfTest()
        if let data = try? JSONEncoder().encode(known) { UserDefaults.standard.set(data, forKey: "mouth") }
    }
}
