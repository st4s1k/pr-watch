import Foundation
import ImageIO
import CoreGraphics

// match <old.png> <x0> <y0> <w> <h> <candidate.png>...: finds where the old picture's region (device px) sits in a
// candidate, by two rows of pixels; prints candidate and offset in device px.
struct Img { let w: Int; let h: Int; let px: [UInt8] }
func load(_ path: String) -> Img? {
    guard let s = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let i = CGImageSourceCreateImageAtIndex(s, 0, nil) else { return nil }
    let w = i.width, h = i.height
    var px = [UInt8](repeating: 0, count: w * h * 4)
    let ctx = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.draw(i, in: CGRect(x: 0, y: 0, width: w, height: h))
    return Img(w: w, h: h, px: px)
}
let a = CommandLine.arguments
let old = load(a[1])!
let x0 = Int(a[2])!, y0 = Int(a[3])!, rw = Int(a[4])!, rh = Int(a[5])!
func row(_ m: Img, _ x: Int, _ y: Int, _ n: Int) -> ArraySlice<UInt8> { m.px[(y * m.w + x) * 4 ..< (y * m.w + x + n) * 4] }
// rows with the most change along them
func busy(_ y: Int) -> Int { var c = 0; for x in 1..<rw { let p = (y * old.w + x0 + x) * 4; if abs(Int(old.px[p]) - Int(old.px[p - 4])) > 20 { c += 1 } }; return c }
var rows = Array(stride(from: y0 + 4, to: y0 + rh - 4, by: 3)).sorted { busy($0) > busy($1) }
let r1 = rows[0], r2 = rows.first { abs($0 - r1) > 40 } ?? rows[1]
let n = min(rw, 400)
let tol = 10
func same(_ m: Img, _ mx: Int, _ my: Int, _ oy: Int) -> Bool {
    let o = row(old, x0, oy, n), c = row(m, mx, my, n)
    var bad = 0
    for (p, q) in zip(o, c) where abs(Int(p) - Int(q)) > tol { bad += 1; if bad > n / 20 { return false } }
    return true
}
for path in a.dropFirst(6) {
    guard let m = load(path) else { continue }
    var found = false
    for my in 0..<m.h where !found {
        let ty = my - (r1 - y0)
        if ty < 0 { continue }
        for mx in 0...max(0, m.w - n) {
            let p = (my * m.w + mx) * 4, q = (r1 * old.w + x0) * 4
            if abs(Int(m.px[p]) - Int(old.px[q])) > tol || abs(Int(m.px[p + 1]) - Int(old.px[q + 1])) > tol { continue }
            if same(m, mx, my, r1) {
                let y2 = ty + (r2 - y0)
                if y2 >= 0 && y2 < m.h && mx + n <= m.w && same(m, mx, y2, r2) {
                    var hh = 0; while ty + hh < m.h && y0 + hh < old.h && same(m, mx, ty + hh, y0 + hh) { hh += 1 }
                    print("\(path)\t\(mx),\(ty) h \(hh)"); found = true; break
                }
            }
        }
    }
}
