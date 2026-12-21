import Vision
import XCTest

@MainActor
final class PracticeCapture: XCTestCase {
  let app = XCUIApplication(bundleIdentifier: "space.ekza.omoba.beta")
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
    try VNImageRequestHandler(cgImage: XCTUnwrap(screen.image.cgImage)).perform([request])
    let text = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(
      separator: " "
    ).lowercased()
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
    app.launch()
    sleep(3)
    let home = try snapshot("home")
    guard home.contains("release") && home.contains("офлайн") && home.contains("ботов") else {
      throw Stop(reason: "home")
    }
    try point(630, 257).tap()
    sleep(1)
    let draft = try snapshot("draft")
    guard draft.contains("начать") && draft.contains("трениров") else {
      throw Stop(reason: "draft")
    }
    try point(150, 234).tap()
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
    guard !equipped.contains("магазин") && equipped.contains("рывок") else {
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
