import AppKit
import CoreImage
import CoreMedia
import ImageIO
import ScreenCaptureKit
import VideoToolbox

final class Film: NSObject, Lens, SCStreamOutput, SCStreamDelegate {
    private let queue = DispatchQueue(label: "kavra.film", qos: .userInteractive)
    private var feed: SCStream?
    private var coder: VTCompressionSession?
    private var free: () -> Bool = { false }
    private var took: (UInt8, Data) -> Void = { _, _ in }
    private var failed: () -> Void = {}
    private var video = true
    private var last: CVPixelBuffer?
    private var behind = false
    private var whole = true
    private var told: Data?
    private var bits = 2_000_000
    private var round = 0
    private let painter = CIContext()

    func start(video: Bool, free: @escaping () -> Bool, took: @escaping (UInt8, Data) -> Void, failed: @escaping () -> Void) {
        queue.async {
            self.end()
            self.video = video
            self.free = free
            self.took = took
            self.failed = failed
            self.bits = 2_000_000
            let current = self.round
            Task {
                do {
                    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
                    guard let display = content.displays.first(where: { $0.displayID == CGMainDisplayID() }) ?? content.displays.first else { throw CocoaError(.featureUnsupported) }
                    let ratio = Double(display.height) / Double(display.width)
                    let setup = SCStreamConfiguration()
                    setup.width = video ? 1920 : 1280
                    setup.height = Int(Double(setup.width) * ratio / 2) * 2
                    setup.minimumFrameInterval = CMTime(value: 1, timescale: video ? 24 : 6)
                    setup.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
                    setup.showsCursor = true
                    setup.queueDepth = 5
                    let stream = SCStream(filter: SCContentFilter(display: display, excludingWindows: []), configuration: setup, delegate: self)
                    try stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: self.queue)
                    try await stream.startCapture()
                    self.queue.async {
                        if self.round == current { self.feed = stream } else { stream.stopCapture { _ in } }
                    }
                } catch {
                    self.queue.async { if self.round == current { failed() } }
                }
            }
        }
    }

    func again() {
        queue.async { if self.behind { self.shoot() } }
    }

    func fresh() {
        queue.async {
            self.whole = true
            self.shoot()
        }
    }

    func tune(_ bits: Int) {
        queue.async {
            self.bits = bits
            self.apply()
        }
    }

    func stop() {
        queue.async { self.end() }
    }

    private func end() {
        round += 1
        feed?.stopCapture { _ in }
        feed = nil
        if let coder { VTCompressionSessionInvalidate(coder) }
        coder = nil
        last = nil
        told = nil
        behind = false
        whole = true
        took = { _, _ in }
        free = { false }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen, let image = sample.imageBuffer,
              let notes = (CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]])?.first,
              notes[.status] as? Int == SCFrameStatus.complete.rawValue else { return }
        last = image
        shoot()
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        queue.async { if self.feed === stream { self.failed() } }
    }

    private func shoot() {
        guard let image = last else { return }
        guard free() else {
            behind = true
            return
        }
        behind = false
        guard video else {
            let space = CGColorSpace(name: CGColorSpace.sRGB)!
            let quality = [CIImageRepresentationOption(rawValue: kCGImageDestinationLossyCompressionQuality as String): 0.5]
            if let data = painter.jpegRepresentation(of: CIImage(cvPixelBuffer: image), colorSpace: space, options: quality) { took(3, data) }
            return
        }
        if coder == nil { build(CVPixelBufferGetWidth(image), CVPixelBufferGetHeight(image)) }
        guard let coder else { return failed() }
        let order = whole ? [kVTEncodeFrameOptionKey_ForceKeyFrame: true] as CFDictionary : nil
        whole = false
        let current = round
        let time = CMTime(value: Int64(ProcessInfo.processInfo.systemUptime * 1000), timescale: 1000)
        VTCompressionSessionEncodeFrame(coder, imageBuffer: image, presentationTimeStamp: time, duration: .invalid, frameProperties: order, infoFlagsOut: nil) { state, _, sample in
            guard state == noErr, let sample else { return }
            self.queue.async { if self.round == current { self.pass(sample) } }
        }
    }

    private func build(_ width: Int, _ height: Int) {
        VTCompressionSessionCreate(allocator: nil, width: Int32(width), height: Int32(height), codecType: kCMVideoCodecType_H264, encoderSpecification: nil,
                                   imageBufferAttributes: nil, compressedDataAllocator: nil, outputCallback: nil, refcon: nil, compressionSessionOut: &coder)
        guard let coder else { return }
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_RealTime, value: kCFBooleanTrue)
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_AllowFrameReordering, value: kCFBooleanFalse)
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_ProfileLevel, value: kVTProfileLevel_H264_ConstrainedBaseline_AutoLevel)
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_MaxKeyFrameInterval, value: 100_000 as CFNumber)
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_ExpectedFrameRate, value: 24 as CFNumber)
        apply()
        VTCompressionSessionPrepareToEncodeFrames(coder)
    }

    private func apply() {
        guard let coder else { return }
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_AverageBitRate, value: bits as CFNumber)
        VTSessionSetProperty(coder, key: kVTCompressionPropertyKey_DataRateLimits, value: [bits / 4, 1] as CFArray)
    }

    private func pass(_ sample: CMSampleBuffer) {
        guard let block = sample.dataBuffer, let data = try? block.dataBytes(), let format = sample.formatDescription else { return }
        let notes = (CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[CFString: Any]])?.first
        let key = !(notes?[kCMSampleAttachmentKey_NotSync] as? Bool ?? false)
        let boxes = CMFormatDescriptionGetExtension(format, extensionKey: kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms) as? [String: Any]
        if key, let shape = boxes?["avcC"] as? Data, shape != told {
            told = shape
            took(0, shape)
        }
        took(key ? 1 : 2, data)
    }
}
