import Foundation
import Vision
import ImageIO
import CoreImage
import UniformTypeIdentifiers

// blurwords <picture.png> <right edge, device px> [words file]: blurs each real word left of the edge (the built
// half), in place. A real word: one of the words file's "real = neutral" lines, a ticket prefix (XYZ) blurring its keys
// too (default: pictures/neutral-words.local.txt, this Mac's own list, which git ignores).
let a = CommandLine.arguments
let path = a[1], edge = CGFloat(Double(a[2])!)
let wordsFile = a.count > 3 ? a[3] : URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .appendingPathComponent("../../pictures/neutral-words.local.txt").path
let words = ((try? String(contentsOfFile: wordsFile, encoding: .utf8)) ?? "").split(separator: "\n").compactMap { line -> String? in
    let pair = line.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false).first ?? ""
    guard pair.contains("=") else { return nil }
    let word = pair.split(separator: "=", maxSplits: 1).first?.trimmingCharacters(in: .whitespaces) ?? ""
    return word.isEmpty ? nil : NSRegularExpression.escapedPattern(for: word)
}
if words.isEmpty { print("no real words in \(wordsFile): nothing to blur"); exit(1) }
let real = try! NSRegularExpression(pattern: words.joined(separator: "|"), options: [.caseInsensitive])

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
let url = URL(fileURLWithPath: path)
let source = CGImageSourceCreateWithURL(url as CFURL, nil)!
let image = CGImageSourceCreateImageAtIndex(source, 0, nil)!
let w = CGFloat(image.width), h = CGFloat(image.height)
var boxes: [CGRect] = []
for (s, text, tile) in lines(image, right: Int(edge)) {
    for m in real.matches(in: s, range: NSRange(s.startIndex..., in: s)) {
        guard let range = Range(m.range, in: s), let box = try? text.boundingBox(for: range)?.boundingBox else { continue }
        // the box is in the tile, from its bottom; CI counts from the picture's bottom
        let r = CGRect(x: tile.minX + box.minX * tile.width - 6, y: h - tile.maxY + box.minY * tile.height - 6,
                       width: box.width * tile.width + 12, height: box.height * tile.height + 12)
        if r.minX < edge { boxes.append(r); print("blur \(s[range])") }
    }
}
var out = CIImage(cgImage: image)
for r in boxes {
    out = out.cropped(to: r).clampedToExtent().applyingGaussianBlur(sigma: 9).cropped(to: r).composited(over: out)
}
let context = CIContext(options: [.workingColorSpace: CGColorSpace(name: CGColorSpace.sRGB)!])
let made = context.createCGImage(out, from: CGRect(x: 0, y: 0, width: w, height: h))!
let temp = URL(fileURLWithPath: path + ".tmp.png")
let dest = CGImageDestinationCreateWithURL(temp as CFURL, UTType.png.identifier as CFString, 1, nil)!
CGImageDestinationAddImage(dest, made, [kCGImagePropertyDPIWidth: 144, kCGImagePropertyDPIHeight: 144] as CFDictionary)
CGImageDestinationFinalize(dest)
_ = try! FileManager.default.replaceItemAt(url, withItemAt: temp)
