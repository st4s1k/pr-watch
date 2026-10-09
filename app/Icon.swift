// The icons: the app's, a pull-request glyph on a blue-to-teal square (PR Watch --icon draws it for
// bin/build-app.sh), and the menu bar's, the same glyph as a template with its marks.
import AppKit

func drawGlyph(in rect: NSRect, color: NSColor, weight: CGFloat) {
    // drawn on a 100 x 100 grid, y down (the image is flipped)
    let unit = rect.width / 100
    func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: rect.minX + x * unit, y: rect.minY + y * unit) }
    color.setStroke()
    let path = NSBezierPath()
    path.lineWidth = weight * unit
    path.lineCapStyle = .round
    path.lineJoinStyle = .round
    for (x, y) in [(28.0, 20.0), (28.0, 80.0), (72.0, 80.0)] {
        path.appendOval(in: NSRect(x: p(x - 9, y - 9).x, y: p(x - 9, y - 9).y, width: 18 * unit, height: 18 * unit))
    }
    path.move(to: p(28, 29)); path.line(to: p(28, 71))
    path.move(to: p(72, 71)); path.line(to: p(72, 38))
    path.curve(to: p(56, 20), controlPoint1: p(72, 26), controlPoint2: p(66, 20))
    path.line(to: p(48, 20))
    path.move(to: p(56, 11)); path.line(to: p(47, 20)); path.line(to: p(56, 29))
    path.stroke()
}

func appIcon(size: CGFloat) -> NSImage {
    NSImage(size: NSSize(width: size, height: size), flipped: true) { bounds in
        let inset = bounds.width * 0.1
        let square = bounds.insetBy(dx: inset, dy: inset)
        let shape = NSBezierPath(roundedRect: square, xRadius: square.width * 0.225, yRadius: square.width * 0.225)
        NSGradient(starting: NSColor(red: 0.11, green: 0.39, blue: 0.93, alpha: 1),
                   ending: NSColor(red: 0.05, green: 0.65, blue: 0.64, alpha: 1))?.draw(in: shape, angle: 90)
        drawGlyph(in: square.insetBy(dx: square.width * 0.2, dy: square.width * 0.2), color: .white, weight: 8)
        return true
    }
}

/// What the menu-bar icon says in its bottom right corner: shut down (a red power badge). Manual only greys it.
enum MenuBadge { case off }

/// The menu-bar glyph, a template the menu bar tints and greys. A badge (shut down) or a critical error's red
/// dot top right keep their colours in both menu-bar appearances, so the image draws its own: the glyph in the menu
/// bar's text colour at draw time (never the dashboard's theme), faded when greyed, and each mark with a ring cut out
/// of the glyph so it reads on it. Drawn on the 100 x 100 grid of the accepted mockup, the badge moved in to fit.
func menuBarIcon(badge: MenuBadge? = nil, dot: Bool = false, grey: Bool = false) -> NSImage {
    let image = NSImage(size: NSSize(width: 18, height: 18), flipped: true) { bounds in
        let unit = bounds.width / 100
        func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: bounds.minX + x * unit, y: bounds.minY + y * unit) }
        func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> NSBezierPath {
            NSBezierPath(ovalIn: NSRect(x: p(x - r, y - r).x, y: p(x - r, y - r).y, width: 2 * r * unit, height: 2 * r * unit))
        }
        func mark(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat, ring: CGFloat, _ fill: NSColor) {
            NSGraphicsContext.current?.compositingOperation = .clear       // the ring: the menu bar shows through
            circle(x, y, r + ring).fill()
            NSGraphicsContext.current?.compositingOperation = .sourceOver
            fill.setFill()
            circle(x, y, r).fill()
        }
        let plain = badge == nil && !dot
        let ink: NSColor = plain ? .black : NSColor.labelColor.withAlphaComponent(grey ? 0.45 : 1)
        drawGlyph(in: bounds.insetBy(dx: 1.5, dy: 1.5), color: ink, weight: 10)
        if badge == .off {
            mark(80, 80, 20, ring: 3, NSColor(red: 0.90, green: 0.33, blue: 0.29, alpha: 1))
            let power = NSBezierPath()
            power.lineWidth = 4.5 * unit
            power.lineCapStyle = .round
            power.move(to: p(80, 68)); power.line(to: p(80, 78))
            let arc = NSBezierPath()                                     // its own path: no line to the arc's start
            arc.appendArc(withCenter: p(80, 81.5), radius: 11 * unit, startAngle: 223, endAngle: -47, clockwise: true)
            power.append(arc)
            NSColor.white.setStroke()
            power.stroke()
        }
        if dot { mark(86, 12, 12, ring: 2.5, NSColor(red: 0.90, green: 0.33, blue: 0.29, alpha: 1)) }
        return true
    }
    image.isTemplate = badge == nil && !dot
    return image
}

func writeIcon(to path: String) -> Int32 {
    let side = 1024
    guard let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
                                        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                        bytesPerRow: 0, bitsPerPixel: 0) else { return 1 }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    appIcon(size: CGFloat(side)).draw(in: NSRect(x: 0, y: 0, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    guard let png = bitmap.representation(using: .png, properties: [:]),
          (try? png.write(to: URL(fileURLWithPath: path))) != nil else { return 1 }
    return 0
}
