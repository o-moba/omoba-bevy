// Record one USB screen and its playback audio. Never request a camera or microphone.
import AVFoundation
import CoreMediaIO
import Foundation

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data((message + "\n").utf8))
  exit(1)
}

final class Take: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate,
  AVCaptureAudioDataOutputSampleBufferDelegate
{
  let writer: AVAssetWriter
  let audio: AVAssetWriterInput
  let video: AVAssetWriterInput
  let frames: AVAssetWriterInputPixelBufferAdaptor
  let startFile: String
  let clock = CMClockGetHostTimeClock()
  var origin: CMTime?
  var lastAudio = CMTime.zero
  var lastVideo = CMTime.invalid
  var done = false
  var count = 0
  var hasAudio = false

  init(_ url: URL) throws {
    startFile = url.path + ".go"
    writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
    writer.shouldOptimizeForNetworkUse = true
    video = AVAssetWriterInput(
      mediaType: .video,
      outputSettings: [
        AVVideoCodecKey: AVVideoCodecType.h264,
        AVVideoWidthKey: 2622, AVVideoHeightKey: 1206,
        AVVideoCompressionPropertiesKey: [
          AVVideoAverageBitRateKey: 15_000_000,
          AVVideoMaxKeyFrameIntervalKey: 60,
          AVVideoAllowFrameReorderingKey: false,
        ],
      ])
    frames = AVAssetWriterInputPixelBufferAdaptor(
      assetWriterInput: video, sourcePixelBufferAttributes: nil)
    audio = AVAssetWriterInput(
      mediaType: .audio,
      outputSettings: [
        AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48000,
        AVNumberOfChannelsKey: 2, AVEncoderBitRateKey: 160000,
      ])
    for track in [video, audio] {
      track.expectsMediaDataInRealTime = true
      writer.add(track)
    }
    super.init()
  }

  func captureOutput(
    _ output: AVCaptureOutput, didOutput sample: CMSampleBuffer,
    from connection: AVCaptureConnection
  ) {
    if done { return }
    let now = CMClockGetTime(clock)
    if let pixel = CMSampleBufferGetImageBuffer(sample) {
      guard CVPixelBufferGetWidth(pixel) == 2622, CVPixelBufferGetHeight(pixel) == 1206 else {
        if origin != nil { done = true }
        return
      }
      if origin == nil {
        guard FileManager.default.fileExists(atPath: startFile) else { return }
        guard writer.startWriting() else { fail("Cannot start video writer") }
        writer.startSession(atSourceTime: .zero)
        origin = now
      }
      guard let origin, video.isReadyForMoreMediaData else { return }
      let t = now - origin
      if lastVideo.isValid && (t - lastVideo).seconds < 0.012 { return }
      guard frames.append(pixel, withPresentationTime: t) else { fail("Cannot write a frame") }
      lastVideo = t
      count += 1
    } else if let origin, audio.isReadyForMoreMediaData {
      // Each PCM packet contains several samples. Keep their internal clock
      // and resync after an interruption instead of creating overlapping edits.
      var timing = CMSampleTimingInfo()
      guard CMSampleBufferGetSampleTimingInfo(sample, at: 0, timingInfoOut: &timing) == noErr else {
        return
      }
      let elapsed = now - origin
      let start = (elapsed - lastAudio).seconds > 0.10 ? elapsed : lastAudio
      timing.presentationTimeStamp = start
      timing.decodeTimeStamp = .invalid
      var retimed: CMSampleBuffer?
      let status = CMSampleBufferCreateCopyWithNewTiming(
        allocator: kCFAllocatorDefault,
        sampleBuffer: sample, sampleTimingEntryCount: 1, sampleTimingArray: &timing,
        sampleBufferOut: &retimed)
      guard status == noErr, let retimed, audio.append(retimed) else {
        fail("Cannot write playback audio")
      }
      lastAudio = start + CMSampleBufferGetDuration(sample)
      hasAudio = true
    }
  }
}

guard CommandLine.arguments.count == 3 else {
  fail("Expected a USB device name and a new output path")
}
let destination = URL(fileURLWithPath: CommandLine.arguments[2])
let name = CommandLine.arguments[1]
var prop = CMIOObjectPropertyAddress(
  mSelector: UInt32(kCMIOHardwarePropertyAllowScreenCaptureDevices),
  mScope: UInt32(kCMIOObjectPropertyScopeGlobal), mElement: UInt32(kCMIOObjectPropertyElementMain))
var yes: UInt32 = 1
guard
  CMIOObjectSetPropertyData(CMIOObjectID(kCMIOObjectSystemObject), &prop, 0, nil, 4, &yes) == noErr
else {
  fail("Unable to discover USB displays")
}
func spin(_ delay: Double) { RunLoop.current.run(until: Date(timeIntervalSinceNow: delay)) }
let discovery = AVCaptureDevice.DiscoverySession(
  deviceTypes: [.external], mediaType: nil, position: .unspecified)
func screen() -> AVCaptureDevice? {
  let matches = discovery.devices.filter { $0.hasMediaType(.muxed) && $0.localizedName == name }
  return matches.count == 1 ? matches[0] : nil
}
for _ in 0..<50 {
  if screen() != nil { break }
  spin(0.2)
}
guard let device = screen() else { fail("Expected one matching USB screen") }
let session = AVCaptureSession()
let take = try Take(destination)
let queue = DispatchQueue(label: "omoba.screen")
let image = AVCaptureVideoDataOutput()
let sound = AVCaptureAudioDataOutput()
session.beginConfiguration()
let source = try AVCaptureDeviceInput(device: device)
guard session.canAddInput(source) else { fail("Cannot open USB screen") }
session.addInput(source)
for output in [image as AVCaptureOutput, sound] {
  guard session.canAddOutput(output) else { fail("Cannot open USB output") }
  session.addOutput(output)
}
image.alwaysDiscardsLateVideoFrames = true
image.videoSettings = [
  kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
]
image.setSampleBufferDelegate(take, queue: queue)
sound.setSampleBufferDelegate(take, queue: queue)
session.commitConfiguration()
session.startRunning()
FileManager.default.createFile(atPath: destination.path + ".ready", contents: nil)
let start = Date()
while Date().timeIntervalSince(start) < 200
  && !FileManager.default.fileExists(atPath: destination.path + ".stop")
{
  spin(0.1)
  if queue.sync(execute: { take.done }) { break }
}
session.stopRunning()
queue.sync { take.done = true }
guard take.count > 0 else { fail("No landscape frames captured") }
take.video.markAsFinished()
take.audio.markAsFinished()
take.writer.finishWriting {
  guard take.writer.status == .completed else { fail("Could not finish recording") }
  print("Captured \(take.count) frames. Audio present: \(take.hasAudio)")
  exit(0)
}
RunLoop.current.run()
