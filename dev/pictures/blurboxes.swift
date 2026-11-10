import Foundation
import ImageIO
import CoreImage
import UniformTypeIdentifiers

// blurboxes <picture.png> x,y,w,h ...: blurs each box (device px from the top left, as readwords.swift gives them),
// 6 px around it too, in place; the picture keeps its dpi. Used by board-window/src/pictures/realwords.rs, through swifttool.rs.
let args = CommandLine.arguments
guard args.count >= 2 else { FileHandle.standardError.write("blurboxes <picture.png> x,y,w,h ...\n".data(using: .utf8)!); exit(2) }
let url = URL(fileURLWithPath: args[1])
guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
    FileHandle.standardError.write("blurboxes: \(args[1]) is not a picture\n".data(using: .utf8)!); exit(2)
}
let height = CGFloat(image.height)
var out = CIImage(cgImage: image)
for given in args.dropFirst(2) {
    let n = given.split(separator: ",").compactMap { Double($0) }
    guard n.count == 4 else { FileHandle.standardError.write("blurboxes: \(given) is not x,y,w,h\n".data(using: .utf8)!); exit(2) }
    let box = CGRect(x: n[0] - 6, y: height - n[1] - n[3] - 6, width: n[2] + 12, height: n[3] + 12)   // CI counts from the bottom
    out = out.cropped(to: box).clampedToExtent().applyingGaussianBlur(sigma: 9).cropped(to: box).composited(over: out)
}
let context = CIContext(options: [.workingColorSpace: CGColorSpace(name: CGColorSpace.sRGB)!])
let made = context.createCGImage(out, from: CGRect(x: 0, y: 0, width: image.width, height: image.height))!
let temp = URL(fileURLWithPath: args[1] + ".blur.png")
let dest = CGImageDestinationCreateWithURL(temp as CFURL, UTType.png.identifier as CFString, 1, nil)!
CGImageDestinationAddImage(dest, made, CGImageSourceCopyPropertiesAtIndex(source, 0, nil))   // its dpi
guard CGImageDestinationFinalize(dest) else { FileHandle.standardError.write("blurboxes: not written\n".data(using: .utf8)!); exit(1) }
_ = try FileManager.default.replaceItemAt(url, withItemAt: temp)
