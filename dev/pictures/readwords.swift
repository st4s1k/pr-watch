import Foundation
import Vision
import ImageIO

// readwords <picture.png> < pattern: the words of the picture that match the pattern (a regular expression, given on
// stdin), one JSON object a line: {"word", "x", "y", "w", "h"}, the box in device px from the top left. The Mac's own
// text reading (Vision): headless, no window. A tile it cannot read stops it with why: no words is not a clean
// picture. Used by board-window/src/pictures/realwords.rs, through swifttool.rs.
let args = CommandLine.arguments
guard args.count == 2 else { FileHandle.standardError.write("readwords <picture.png> < pattern\n".data(using: .utf8)!); exit(2) }
let given = String(data: FileHandle.standardInput.readDataToEndOfFile(), encoding: .utf8) ?? ""
guard let pattern = try? NSRegularExpression(pattern: given.trimmingCharacters(in: .newlines)) else {
    FileHandle.standardError.write("readwords: not a regular expression: \(given)\n".data(using: .utf8)!); exit(2)
}
guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
    FileHandle.standardError.write("readwords: \(args[1]) is not a picture\n".data(using: .utf8)!); exit(2)
}

func stop(_ why: String) -> Never { FileHandle.standardError.write("readwords: \(why)\n".data(using: .utf8)!); exit(1) }

// Reads in tiles of 1000 device px: on a wide picture, small text is missed whole otherwise. Across, they overlap by
// 500, so a word up to 500 px wide (a full name is about 180) is whole in one; down by 150, lines are short.
let width = image.width, height = image.height, tile = 1000, across = 500, down = 850
var y = 0, lastRow = false
while !lastRow {
    let top = max(0, min(y, height - tile))                         // the last tile ends at the edge
    lastRow = top + tile >= height
    var x = 0, lastTile = false
    while !lastTile {
        let left = max(0, min(x, width - tile))
        lastTile = left + tile >= width
        let part = CGRect(x: left, y: top, width: min(tile, width), height: min(tile, height))
        guard let crop = image.cropping(to: part) else { stop("cannot cut \(part) from \(args[1])") }
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        request.usesLanguageCorrection = false                      // a login or a key is not a word to correct
        do { try VNImageRequestHandler(cgImage: crop).perform([request]) } catch { stop("cannot read \(args[1]): \(error)") }
        for line in request.results ?? [] {
            guard let text = line.topCandidates(1).first else { continue }
            let s = text.string
            for match in pattern.matches(in: s, range: NSRange(s.startIndex..., in: s)) {
                guard let range = Range(match.range, in: s),
                      let box = try? text.boundingBox(for: range)?.boundingBox else { continue }
                let found: [String: Any] = [                    // Vision's box is in the tile, from its bottom
                    "word": String(s[range]), "x": Int(part.minX + box.minX * part.width),
                    "y": Int(part.minY + (1 - box.maxY) * part.height),
                    "w": Int((box.width * part.width).rounded(.up)), "h": Int((box.height * part.height).rounded(.up))]
                let data = try! JSONSerialization.data(withJSONObject: found, options: [.sortedKeys])
                print(String(data: data, encoding: .utf8)!)
            }
        }
        x += across
    }
    y += down
}
