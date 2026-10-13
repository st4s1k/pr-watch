// The dashboard's window and its web view. The web view is the window's first responder from the start: else
// AppKit may step into it as a Tab does when the window is made key, and WebKit then puts the focus on the page's
// first item (after an update's relaunch: Automatic review's "?", its words shown by themselves).
import AppKit
import WebKit

extension AppDelegate {
    func buildWindow() {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()             // the theme the page keeps
        config.preferences.javaScriptCanOpenWindowsAutomatically = true   // the login page, opened after a wait
        config.userContentController.add(self, name: "app")   // the grey page's Open the log, its server gone
        web = WKWebView(frame: .zero, configuration: config)
        web.navigationDelegate = self
        web.uiDelegate = self
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 860),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = bundleName
        window.contentView = web
        window.minSize = NSSize(width: 480, height: 400)
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()
        window.setFrameAutosaveName("Dashboard")
        window.initialFirstResponder = web               // the page gets no first focus of its own: see above
        paintBackground(of: web, in: window)
        titleWatch = web.observe(\.title) { [weak self] view, _ in
            Task { @MainActor in
                if let title = view.title, !title.isEmpty { self?.window.title = title }
            }
        }
    }
}
