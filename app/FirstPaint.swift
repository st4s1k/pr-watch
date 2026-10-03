// No white flash: the dashboard window is painted in the page's own background (the theme's, kept from the last
// start) and its web view draws no white of its own; the window comes up once the page has painted (1 s at most).
import AppKit
import WebKit

extension AppDelegate {
    static let backgroundKey = "pageBackground"           // the page's background, as CSS: "rgb(15, 17, 21)"

    func paintBackground(of view: WKWebView, in window: NSWindow) {
        view.setValue(false, forKey: "drawsBackground")
        let colour = cssColour(UserDefaults.standard.string(forKey: Self.backgroundKey)) ?? .windowBackgroundColor
        window.backgroundColor = colour
        view.underPageBackgroundColor = colour
    }

    /// A page painted (native.js, also at a change of theme): its window takes its background; the dashboard's is
    /// kept for the next start, and what waited for its first paint runs.
    func painted(_ css: String, by view: WKWebView?) {
        guard let colour = cssColour(css) else { return }
        view?.window?.backgroundColor = colour
        view?.underPageBackgroundColor = colour
        guard let view = view, view === web else { return }
        UserDefaults.standard.set(css, forKey: Self.backgroundKey)
        pagePainted = true
        flushPainted()
    }

    func whenPainted(_ run: @escaping @MainActor () -> Void) {
        if pagePainted { run(); return }
        afterPaint.append(run)
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) { [weak self] in self?.flushPainted() }   // a page that never paints
    }

    func flushPainted() {
        let waiting = afterPaint
        afterPaint = []
        waiting.forEach { $0() }
    }
}

/// A CSS colour as getComputedStyle gives it ("rgb(15, 17, 21)", "rgba(15, 17, 21, 0.9)"); nil for anything else or
/// a transparent one.
func cssColour(_ css: String?) -> NSColor? {
    guard let css = css, css.hasPrefix("rgb") else { return nil }
    let numbers = css.split(whereSeparator: { !"0123456789.".contains($0) }).compactMap { Double($0) }
    guard numbers.count == 3 || numbers.count == 4, numbers.count == 3 || numbers[3] > 0 else { return nil }
    return NSColor(srgbRed: numbers[0] / 255, green: numbers[1] / 255, blue: numbers[2] / 255,
                   alpha: numbers.count == 4 ? numbers[3] : 1)
}
