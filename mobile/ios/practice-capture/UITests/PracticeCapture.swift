import UIKit
import Vision
import XCTest

@MainActor
final class PracticeCapture: XCTestCase {
  let bundle = ProcessInfo.processInfo.environment["OMOBA_TEST_TARGET"] ?? ""
  lazy var app = XCUIApplication(bundleIdentifier: bundle)
  var preview: Bool { bundle.hasSuffix(".OMOBAPracticePreview") }
  var words: [(String, CGPoint)] = []
  struct Stop: Error { let reason: String }

  func point(_ x: CGFloat, _ y: CGFloat) throws -> XCUICoordinate {
    guard app.state == .runningForeground, app.frame.size == CGSize(width: 874, height: 402) else {
      throw Stop(reason: "Expected OMOBA at 874 x 402")
    }
    return app.coordinate(withNormalizedOffset: CGVector(dx: x / 874, dy: y / 402))
  }

  func snapshot(_ name: String) throws -> String {
    _ = try point(0, 0)
    let screen = XCUIScreen.main.screenshot()
    let image = XCTAttachment(screenshot: screen)
    image.name = name
    image.lifetime = .keepAlways
    add(image)
    let request = VNRecognizeTextRequest()
    request.recognitionLanguages = ["ru-RU", "en-US"]
    request.usesLanguageCorrection = false
    // Normalize the phone's landscape orientation before reading OCR boxes.
    let frame = screen.image
    let upright = UIGraphicsImageRenderer(size: frame.size).image { _ in
      frame.draw(in: CGRect(origin: .zero, size: frame.size))
    }
    try VNImageRequestHandler(cgImage: XCTUnwrap(upright.cgImage)).perform([request])
    words = (request.results ?? []).compactMap { observation in
      guard let text = observation.topCandidates(1).first?.string else { return nil }
      let box = observation.boundingBox
      return (text.lowercased(), CGPoint(x: box.midX * 874, y: (1 - box.midY) * 402))
    }
    if name.hasPrefix("home") || name == "draft" {
      for (label, center) in words where label.contains("тренировка") || label == "воин" {
        print("Layout marker at \(center)")
      }
    }
    let text = words.map { $0.0 }.joined(separator: " ")
    print("Practice checkpoint: \(name)")
    return text
  }

  func advance(_ seconds: Double) throws {
    try point(170, 289).press(
      forDuration: 0.08, thenDragTo: point(221, 239), withVelocity: .fast,
      thenHoldForDuration: seconds)
  }

  func testPractice() throws {
    continueAfterFailure = false
    // The installed Release app owns all game state and receives real touch events.
    guard preview || bundle == "space.ekza.omoba.beta" else { throw Stop(reason: "bundle") }
    if preview {
      app.launchEnvironment["OMOBA_LANGUAGE"] = "ru"
      app.launchEnvironment["OMOBA_OFFLINE_PRACTICE"] = "1"
    }
    app.launch()
    sleep(3)
    var home = try snapshot("home")
    // On a fresh install the first pipeline compilation can outlast the splash.
    for attempt in 1...8 {
      if home.contains("release") && home.contains("тренировка") { break }
      sleep(1)
      home = try snapshot("home-\(attempt)")
    }
    guard home.contains("release"),
      let practice = words.first(where: {
        $0.0.contains("тренировка") && $0.1.x > 555 && $0.1.x < 695 && $0.1.y > 130 && $0.1.y < 300
      })
    else {
      throw Stop(reason: "home")
    }
    try point(practice.1.x, practice.1.y).tap()
    sleep(1)
    let draft = try snapshot("draft")
    guard draft.contains("начать") && draft.contains("трениров") else {
      throw Stop(reason: "draft")
    }
    if preview {
      let names = words.filter { $0.1.x < 510 && $0.1.y > 205 && $0.1.y < 370 }
      guard names.count >= 6, let warrior = names.first(where: { $0.0 == "воин" }) else {
        throw Stop(reason: "missing hero captions")
      }
      try point(warrior.1.x, warrior.1.y - 30).tap()
    } else {
      try point(150, 234).tap()
    }
    sleep(1)
    try point(735, 44).tap()
    sleep(4)
    var hud = try snapshot("arena")
    if hud.contains("первый матч") || hud.contains("понятно") {
      try point(692, 50).tap()
      sleep(1)
      hud = try snapshot("play")
    }
    guard hud.contains("practice") || hud.contains("атк") else { throw Stop(reason: "arena") }
    sleep(1)
    try point(54, 150).tap()
    sleep(1)
    let shop = try snapshot("shop")
    guard shop.contains("магазин") && shop.contains("клинок") else { throw Stop(reason: "shop") }
    try point(152, 120).tap()
    sleep(1)
    let item = try snapshot("item")
    guard item.contains("куплено") else { throw Stop(reason: "purchase") }
    try point(787, 30).tap()
    sleep(1)
    let equipped = try snapshot("equipped")
    guard
      !equipped.contains("магазин")
        && (equipped.contains("practice") || equipped.contains("атк") || equipped.contains("рывок"))
    else {
      throw Stop(reason: "shop close")
    }
    // Leave the fountain northward to avoid colliding with the first tower.
    try point(170, 289).press(
      forDuration: 0.08, thenDragTo: point(170, 220), withVelocity: .fast, thenHoldForDuration: 0.83
    )
    try advance(14.7)
    _ = try snapshot("middle")
    for i in 0..<2 {
      try point(757, 320).press(forDuration: 2.2)
      try point(647, 346).tap()
      try point(662, 283).tap()
      try point(700, 238).tap()
      try point(756, 210).tap()
      _ = try snapshot("fight-\(i)")
      if i == 0 { try advance(1.3) }
    }
    sleep(2)
    let final = try snapshot("finish")
    guard final.contains("fps") || final.contains("practice") || final.contains("рывок") else {
      throw Stop(reason: "missing match HUD")
    }
  }
}
