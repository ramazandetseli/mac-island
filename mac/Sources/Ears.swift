import AVFoundation
import Speech

final class Ears {
    var heard: (String) -> Void = { _ in }
    var finished: (String) -> Void = { _ in }
    var failed: () -> Void = {}

    private let engine = AVAudioEngine()
    private var recognizer: SFSpeechRecognizer? { SFSpeechRecognizer(locale: Locale(identifier: turkish ? "tr-TR" : "en-US")) }
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var words = ""
    private var turn = 0
    private var wanted = false

    func start() {
        turn += 1
        let current = turn
        wanted = true
        words = ""
        SFSpeechRecognizer.requestAuthorization { status in
            AVCaptureDevice.requestAccess(for: .audio) { granted in
                DispatchQueue.main.async {
                    guard self.wanted, self.turn == current else { return }
                    guard status == .authorized, granted, self.listen(current) else {
                        self.wanted = false
                        return self.failed()
                    }
                }
            }
        }
    }

    func stop() {
        guard wanted else { return }
        wanted = false
        let current = turn
        silence()
        request?.endAudio()
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { self.finish(current) }
    }

    func cancel() {
        turn += 1
        wanted = false
        silence()
        task?.cancel()
        task = nil
        request = nil
    }

    private func finish(_ current: Int) {
        guard turn == current else { return }
        let result = words
        cancel()
        finished(result)
    }

    private func silence() {
        guard engine.isRunning else { return }
        engine.stop()
        engine.inputNode.removeTap(onBus: 0)
    }

    private func listen(_ current: Int) -> Bool {
        guard let recognizer, recognizer.isAvailable else { return false }
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.requiresOnDeviceRecognition = recognizer.supportsOnDeviceRecognition
        self.request = request
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0, format.channelCount > 0 else { return false }
        input.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in
            Ears.lift(buffer)
            request.append(buffer)
        }
        engine.prepare()
        guard (try? engine.start()) != nil else {
            input.removeTap(onBus: 0)
            return false
        }
        task = recognizer.recognitionTask(with: request) { result, error in
            DispatchQueue.main.async {
                guard self.turn == current else { return }
                if let result {
                    self.words = result.bestTranscription.formattedString
                    self.heard(self.words)
                }
                if !self.wanted, error != nil || result?.isFinal == true { self.finish(current) }
            }
        }
        return true
    }

    static func lift(_ buffer: AVAudioPCMBuffer) {
        guard let channels = buffer.floatChannelData else { return }
        let count = Int(buffer.frameLength)
        for channel in 0..<Int(buffer.format.channelCount) {
            var peak: Float = 0
            for index in 0..<count { peak = max(peak, abs(channels[channel][index])) }
            let gain = min(6, peak > 0.002 ? 0.5 / peak : 1)
            if gain > 1 { for index in 0..<count { channels[channel][index] *= gain } }
        }
    }
}
