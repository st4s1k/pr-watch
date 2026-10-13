import Foundation
import Vision
import ImageIO

// Prints each picture's recognised text lines, with the line's left x (0..1), so the two halves can be told apart.

// Reads the picture in tiles of 1000 device px (overlapping by 150): on a wide picture, small text is missed whole.
func lines(_ image: CGImage, right: Int) -> [(String, VNRecognizedText, CGRect)] {
    var found: [(String, VNRecognizedText, CGRect)] = []
    let W = image.width, H = image.height, step = 850, size = 1000
    var y = 0
    while y < H {
        var x = 0
        while x < min(W, right) {
            let r = CGRect(x: max(0, min(x, W - size)), y: max(0, min(y, H - size)), width: min(size, W), height: min(size, H))  // the last tile ends at the edge
            if let crop = image.cropping(to: r) {
                let request = VNRecognizeTextRequest()
                request.recognitionLevel = .accurate
                request.usesLanguageCorrection = false
                try? VNImageRequestHandler(cgImage: crop).perform([request])
                for item in request.results ?? [] {
                    if let text = item.topCandidates(1).first { found.append((text.string, text, r)) }
                }
            }
            x += step
        }
        y += step
    }
    return found
}
for path in CommandLine.arguments.dropFirst() {
    let url = URL(fileURLWithPath: path) as CFURL
    guard let source = CGImageSourceCreateWithURL(url, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else { print("!! \(path)"); continue }
    print("== \(path)")
    for (s, text, tile) in lines(image, right: image.width) {
        let box = (try? text.boundingBox(for: s.startIndex..<s.endIndex)?.boundingBox) ?? .zero
        print(String(format: "%.2f\t", (tile.minX + box.minX * tile.width) / CGFloat(image.width)) + s)
    }
}
