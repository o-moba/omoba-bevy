// Inspect the game image itself, independently of the text stored in Bevy.
// Use the level prefix and the two colored bars to exclude the kill feed and target HUD.
import AppKit
import Foundation
import Vision

func hasEnemyName(_ image: CGImage) throws -> Bool {
  let w = 874
  let h = 402
  guard
    let context = CGContext(
      data: nil, width: w, height: h, bitsPerComponent: 8,
      bytesPerRow: 4 * w, space: CGColorSpaceCreateDeviceRGB(),
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
    let pixels = context.data?.assumingMemoryBound(to: UInt8.self)
  else { return false }
  context.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
  let request = VNRecognizeTextRequest()
  request.recognitionLanguages = ["ru-RU", "en-US"]
  request.usesLanguageCorrection = false
  try VNImageRequestHandler(cgImage: image).perform([request])
  for observation in request.results ?? [] {
    guard let text = observation.topCandidates(1).first?.string,
      text.range(of: #"^\s*\d{1,2}\s+[А-Яа-яЁё]{2,}"#, options: .regularExpression) != nil
    else { continue }
    let x = Int(observation.boundingBox.minX * CGFloat(w))
    let y = Int((1 - observation.boundingBox.midY) * CGFloat(h))
    guard x + 19 < w, y + 29 < h else { continue }
    var hp = 0
    var mana = 0
    for j in (y + 8)...(y + 29) {
      for i in x..<(x + 19) {
        let p = 4 * (j * w + i)
        let (r, g, b) = (pixels[p], pixels[p + 1], pixels[p + 2])
        if j <= y + 19 && r > 190 && g < 125 && b < 125 { hp += 1 }
        if j > y + 16 && r < 110 && g > 65 && b > 160 { mana += 1 }
      }
    }
    if hp > 25 && mana > 8 { return true }
  }
  return false
}

let files = CommandLine.arguments.dropFirst()
guard !files.isEmpty else { exit(2) }
for file in files {
  let found = try autoreleasepool {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: file) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
    else { return false }
    return try hasEnemyName(image)
  }
  if found {
    print(
      "Visible Cyrillic name above red HP and blue mana in \(URL(fileURLWithPath: file).lastPathComponent)"
    )
    exit(0)
  }
}
print("No readable Cyrillic opponent plate confirmed. Review the combat frames.")
exit(1)
