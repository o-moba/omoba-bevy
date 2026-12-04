import Foundation
import ImageIO
import PhotosUI
import UIKit
import UniformTypeIdentifiers

// The Rust worker waits on this object. UIKit and the picker delegate stay on the main thread.
private final class FacePhotoResult: @unchecked Sendable {
    let done = DispatchSemaphore(value: 0)
    let destination: URL
    var status: Int32 = -1
    init(_ destination: URL) { self.destination = destination }

    func thumbnail(_ url: URL) -> Int32 {
        guard let src = CGImageSourceCreateWithURL(url as CFURL, nil) else { return -2 }
        let options = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                       kCGImageSourceCreateThumbnailWithTransform: true,
                       kCGImageSourceThumbnailMaxPixelSize: 1024] as CFDictionary
        guard let image = CGImageSourceCreateThumbnailAtIndex(src, 0, options),
              let out = CGImageDestinationCreateWithURL(destination as CFURL, UTType.png.identifier as CFString, 1, nil)
        else { return -2 }
        CGImageDestinationAddImage(out, image, nil)
        return CGImageDestinationFinalize(out) ? 1 : -2
    }
}

@MainActor
private final class FacePhotoPicker: NSObject, PHPickerViewControllerDelegate, UIAdaptivePresentationControllerDelegate {
    private static var active: FacePhotoPicker?
    private let result: FacePhotoResult
    private var handlingSelection = false
    init(result: FacePhotoResult) { self.result = result }

    static func show(_ result: FacePhotoResult) {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard active == nil,
              let scene = scenes.first(where: { $0.activationState == .foregroundActive }),
              var presenter = scene.windows.first(where: { $0.isKeyWindow })?.rootViewController else {
            result.done.signal()
            return
        }
        while let next = presenter.presentedViewController { presenter = next }
        let session = FacePhotoPicker(result: result)
        active = session
        var config = PHPickerConfiguration()
        config.filter = .images
        config.selectionLimit = 1
        let picker = PHPickerViewController(configuration: config)
        picker.delegate = session
        picker.presentationController?.delegate = session
        presenter.present(picker, animated: true)
    }

    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        if !handlingSelection { finish(0) }
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        handlingSelection = true
        picker.dismiss(animated: true)
        guard let provider = results.first?.itemProvider else { finish(0); return }
        let output = result
        provider.loadFileRepresentation(forTypeIdentifier: UTType.image.identifier) { url, _ in
            let status = url.map(output.thumbnail) ?? -2
            DispatchQueue.main.async { self.finish(status) }
        }
    }

    private func finish(_ status: Int32) {
        guard FacePhotoPicker.active === self else { return }
        FacePhotoPicker.active = nil
        result.status = status
        result.done.signal()
    }
}

@_cdecl("omoba_pick_face_photo")
public func omobaPickFacePhoto(_ pointer: UnsafePointer<CChar>) -> Int32 {
    guard !Thread.isMainThread else { return -1 }
    let result = FacePhotoResult(URL(fileURLWithPath: String(cString: pointer)))
    DispatchQueue.main.async { FacePhotoPicker.show(result) }
    result.done.wait()
    return result.status
}
