// The UI kit's window (`prw ui-kit`): a second window beside the dashboard's, with its own web view. It has no
// "app" message handler, so its page can never act on the dashboard's window.
import AppKit
import WebKit

extension AppDelegate {
    /// Shows the UI kit: the window is built once, and a second ask brings it to the front.
    func showUiKit() {
        guard let url = address("/ui-kit") else { return }
        let kit = uiKit ?? buildUiKit()
        if let view = kit.contentView as? WKWebView, view.url == nil || view.url?.port != url.port {
            view.load(URLRequest(url: url))
        }
        kit.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    private func buildUiKit() -> NSWindow {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()             // the theme the page keeps
        let view = WKWebView(frame: .zero, configuration: config)
        view.navigationDelegate = self
        view.uiDelegate = self
        let kit = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 860),
                           styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        kit.title = "UI kit"
        kit.contentView = view
        kit.isReleasedWhenClosed = false                 // no delegate: windowShouldClose is the dashboard's
        kit.center()
        kit.setFrameAutosaveName("UI kit")
        paintBackground(of: view, in: kit)
        uiKit = kit
        return kit
    }
}
