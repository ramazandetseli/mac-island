import AVFoundation
import CoreImage
import Vision

final class Snap: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate {
    private let queue = DispatchQueue(label: "kavra.snap", qos: .userInitiated)
    private var session: AVCaptureSession?
    private var waiting: [(Glimpse.Face) -> Void] = []
    private var began = Date()
    private var looked = Date.distantPast
    private var rounds = 0
    private var people = 0
    private var watching = 0

    static func prepare() {
        if AVCaptureDevice.authorizationStatus(for: .video) == .notDetermined { AVCaptureDevice.requestAccess(for: .video) { _ in } }
    }

    func shoot(_ done: @escaping (Glimpse.Face) -> Void) {
        guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized else {
            Self.prepare()
            return done(.refused)
        }
        queue.async {
            self.waiting.append(done)
            guard self.session == nil else { return }
            let session = AVCaptureSession()
            let output = AVCaptureVideoDataOutput()
            let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .unspecified) ?? AVCaptureDevice.default(for: .video)
            guard let device, let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input), session.canAddOutput(output) else { return self.end(.failed) }
            session.beginConfiguration()
            if session.canSetSessionPreset(.hd1280x720) { session.sessionPreset = .hd1280x720 }
            session.addInput(input)
            session.addOutput(output)
            session.commitConfiguration()
            output.setSampleBufferDelegate(self, queue: self.queue)
            self.session = session
            self.began = Date()
            self.looked = .distantPast
            self.rounds = 0
            self.people = 0
            self.watching = 0
            session.startRunning()
            self.queue.asyncAfter(deadline: .now() + 8) { if self.session === session { self.end(.failed) } }
        }
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput buffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard session != nil, Date().timeIntervalSince(began) > 1.2, Date().timeIntervalSince(looked) > 0.3, let image = CMSampleBufferGetImageBuffer(buffer) else { return }
        looked = Date()
        rounds += 1
        let request = VNDetectFaceRectanglesRequest()
        request.revision = VNDetectFaceRectanglesRequestRevision3
        try? VNImageRequestHandler(cvPixelBuffer: image, options: [:]).perform([request])
        let faces = request.results ?? []
        people = max(people, faces.count)
        watching = max(watching, faces.filter { abs($0.yaw?.doubleValue ?? 1) < 0.45 && abs($0.pitch?.doubleValue ?? 1) < 0.5 }.count)
        guard rounds == 4 else { return }
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        guard let data = CIContext().jpegRepresentation(of: CIImage(cvPixelBuffer: image), colorSpace: space, options: [:]) else { return end(.failed) }
        end(.taken(data, people: people, watching: watching))
    }

    private func end(_ face: Glimpse.Face) {
        session?.stopRunning()
        session = nil
        let told = waiting
        waiting = []
        DispatchQueue.main.async { told.forEach { $0(face) } }
    }
}
