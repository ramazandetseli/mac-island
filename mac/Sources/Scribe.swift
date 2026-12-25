import AVFoundation
import Speech

final class Scribe {
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var spoken = Spoken()
    private var turn = 0
    private var closing = false
    var near = true
    private var said: (String, Bool) -> Void = { _, _ in }
    private var failed: (String) -> Void = { _ in }

    static func prepare() {
        if SFSpeechRecognizer.authorizationStatus() == .notDetermined { SFSpeechRecognizer.requestAuthorization { _ in } }
    }

    func begin(said: @escaping (String, Bool) -> Void, failed: @escaping (String) -> Void) {
        cancel()
        let current = turn
        guard SFSpeechRecognizer.authorizationStatus() == .authorized else {
            Self.prepare()
            return failed(L("On the Mac, allow Kavra under Privacy, Speech Recognition, then try again.", "Mac'te Gizlilik, Konuşma Tanıma bölümünden Kavra'ya izin ver, sonra yeniden dene."))
        }
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: turkish ? "tr-TR" : "en-US")), recognizer.isAvailable else {
            return failed(L("Speech recognition is not ready on the Mac. Check its internet.", "Mac'in ses tanıması şu an hazır değil. İnternetine bak."))
        }
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.addsPunctuation = true
        request.requiresOnDeviceRecognition = near && recognizer.supportsOnDeviceRecognition
        request.contextualStrings = ["Claude", "Kavra", "commit", "push", "build", "README", "API", "terminal", "bug", "Flutter", "Python"]
        self.request = request
        self.said = said
        self.failed = failed
        task = recognizer.recognitionTask(with: request) { result, error in
            DispatchQueue.main.async {
                guard self.turn == current else { return }
                if let result {
                    self.spoken.hear(result.bestTranscription.formattedString)
                    said(self.spoken.text, false)
                }
                if result?.isFinal == true || error != nil { self.finish(current, error) }
            }
        }
    }

    func feed(_ buffer: AVAudioPCMBuffer) {
        guard !closing else { return }
        Ears.lift(buffer)
        request?.append(buffer)
    }

    func feed(_ data: Data) {
        let count = data.count / 2
        guard count > 0, let format = AVAudioFormat(standardFormatWithSampleRate: 16_000, channels: 1),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(count)), let floats = buffer.floatChannelData?[0] else { return }
        buffer.frameLength = AVAudioFrameCount(count)
        let bytes = [UInt8](data)
        for index in 0..<count { floats[index] = Float(Int16(bitPattern: UInt16(bytes[index * 2]) | UInt16(bytes[index * 2 + 1]) << 8)) / 32768 }
        feed(buffer)
    }

    func end(wait: Double = 4) {
        guard request != nil, !closing else { return }
        closing = true
        request?.endAudio()
        let current = turn
        DispatchQueue.main.asyncAfter(deadline: .now() + wait) { self.finish(current, nil) }
    }

    func cancel() {
        turn += 1
        task?.cancel()
        task = nil
        request = nil
        closing = false
        spoken = Spoken()
    }

    private func finish(_ current: Int, _ error: Error?) {
        guard turn == current else { return }
        let (text, said, failed) = (spoken.text, said, failed)
        cancel()
        if text.isEmpty, let error = error as NSError?, error.domain == "kLSRErrorDomain" {
            failed(L("The Mac refused to listen. Turn on Dictation under Keyboard in System Settings.", "Mac sesi dinlemedi. Sistem Ayarları, Klavye bölümünden Dikte'yi aç."))
        } else {
            said(text, true)
        }
    }

    static func sound(_ ogg: Data) -> [AVAudioPCMBuffer]? {
        guard let packets = Ogg.packets(ogg), let first = packets.first, let plain = AVAudioFormat(standardFormatWithSampleRate: 48_000, channels: 1) else { return nil }
        let frames = Ogg.frames(first)
        guard frames > 0 else { return nil }
        var shape = AudioStreamBasicDescription(mSampleRate: 48_000, mFormatID: kAudioFormatOpus, mFormatFlags: 0, mBytesPerPacket: 0, mFramesPerPacket: UInt32(frames),
                                                mBytesPerFrame: 0, mChannelsPerFrame: 1, mBitsPerChannel: 0, mReserved: 0)
        guard let packed = AVAudioFormat(streamDescription: &shape), let converter = AVAudioConverter(from: packed, to: plain) else { return nil }
        var next = 0
        var result: [AVAudioPCMBuffer] = []
        while true {
            guard let room = AVAudioPCMBuffer(pcmFormat: plain, frameCapacity: 48_000) else { return nil }
            var trouble: NSError?
            let state = converter.convert(to: room, error: &trouble) { _, status in
                guard next < packets.count else {
                    status.pointee = .endOfStream
                    return nil
                }
                let packet = packets[next]
                next += 1
                let parcel = AVAudioCompressedBuffer(format: packed, packetCapacity: 1, maximumPacketSize: max(packet.count, 1))
                packet.withUnsafeBytes { parcel.data.copyMemory(from: $0.baseAddress!, byteCount: packet.count) }
                parcel.packetCount = 1
                parcel.byteLength = UInt32(packet.count)
                parcel.packetDescriptions?.pointee = AudioStreamPacketDescription(mStartOffset: 0, mVariableFramesInPacket: 0, mDataByteSize: UInt32(packet.count))
                status.pointee = .haveData
                return parcel
            }
            if room.frameLength > 0 { result.append(room) }
            if state != .haveData { break }
        }
        return result.isEmpty ? nil : result
    }
}
