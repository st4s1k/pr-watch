// A dashboard page that never starts says so, in the window. The page tells the app when it has its first data
// ("page-started", dashboard/startguard.js) or what stopped it ({pageFailed: …}). None 15 s after a load, while the
// window shows (not closed, minimised or covered: what the page calls shown), the app loads it once more from the
// server's current address (prw serve again: it reuses a dashboard only when that one runs the code on disk); if that
// does not start either, the window says what is wrong, with Reload and Open Errors (the records as text, in the
// window), and the app leaves one record in Errors.
import AppKit
import WebKit

@MainActor
final class PageWatch {
    static let wait: TimeInterval = 15                    // s a load of the window's page has to bring its first data
    var retried = false                                   // the page did not load once: the server was started again
    var load = 0                                          // each load of the window's page
    var started = false                                   // that load's first data is on the page
    var reloaded = false                                  // loaded once more after one that did not start
    var cause: String?                                    // what the page said stopped it
}

extension AppDelegate {
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        if webView === panelWeb { panelStarting(); return }   // the server is not up (yet): "Starting…", and again
        if webView === uiKit?.contentView { return }      // the UI kit's window: its page is not the dashboard's to restart
        guard !pageWatch.retried else { return }          // once: after that the 30 s poll starts it again
        pageWatch.retried = true
        dashboard = nil                                   // the server stopped: start it and come back
        startServer { self.show(hash: nil, activate: self.window.isKeyWindow) }
    }

    /// The web content process died (memory pressure, a crash): WebKit leaves the window blank and loads nothing.
    /// The dashboard's page starts again from the server (a second failed start is PageWatch's problem page); the
    /// panel and the UI kit's page are not the dashboard's to restart: they reload.
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        let which = webView === web ? "window" : webView === panelWeb ? "panel" : "UI kit"
        log?.write(Data("\(Date()): the \(which)'s web process ended: loading its page again\n".utf8))
        if webView === web { reloadFromServer() } else { webView.reload() }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { pageWatch.retried = false }

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        guard webView === web else { return }
        pageWatch.load += 1                               // any other page (the setup, the problem page): no wait
        pageWatch.started = false
        pageWatch.cause = nil
        if let url = webView.url, url.host == "127.0.0.1", url.path == "/" { awaitStart(pageWatch.load) }
    }

    func awaitStart(_ load: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + PageWatch.wait) { [weak self] in
            guard let self = self, self.pageWatch.load == load, !self.pageWatch.started,
                  !self.quitting, !self.uninstalling, !self.uninstalled else { return }
            // hidden or covered, as the page's own count (document.hidden, startguard.js): it counts once the window shows
            if !self.window.occlusionState.contains(.visible) { self.awaitStart(load); return }
            if self.pageWatch.reloaded { self.showPageProblem() } else { self.reloadFromServer() }
        }
    }

    /// The window's page: its first data, what stopped it, and the problem page's two buttons. False: not one of these.
    func pageSaid(_ body: Any) -> Bool {
        if let cause = (body as? [String: Any])?["pageFailed"] as? String { pageWatch.cause = cause; return true }
        switch body as? String {
        case "page-started": pageWatch.started = true; pageWatch.reloaded = false
        case "page-reload": reloadFromServer()
        case "open-errors": openErrors()
        default: return false
        }
        return true
    }

    /// The page again, from the address prw serve gives now (a dashboard on older code is replaced first).
    func reloadFromServer() {
        if starting { DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self.reloadFromServer() }; return }
        pageWatch.reloaded = true
        dashboard = nil
        startServer { if let url = self.dashboard { self.web.load(URLRequest(url: url)) } }
    }

    func showPageProblem() {
        let cause = pageWatch.cause ?? "no data \(Int(PageWatch.wait)) s after it loaded"
        report("error", "The dashboard page did not start, also after loading it again", detail: cause,
               hint: "Press Reload in the window. If it stays, quit \(bundleName) and open it again.")
        showPlain("The page could not start", "<p>\(htmlEscaped(cause))</p>"
                  + "<p>It was loaded again from the dashboard, with the same result.</p>", errors: true)
        window.makeKeyAndOrderFront(nil)
    }

    /// Errors without the page (whose script is what fails): the server's records as text, newest first, in the
    /// window.
    func openErrors() {
        api("/api/errors", timeout: 10) { data in
            let records = (data.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any])?["errors"]
                as? [[String: Any]]
            let texts = (records ?? []).prefix(10).compactMap { $0["text"] as? String }
            let body = records == nil ? "<p>The dashboard did not answer: the rest is in its log.</p>"
                : texts.isEmpty ? "<p>No errors.</p>"
                : texts.map { "<pre style=\"text-align: left; white-space: pre-wrap\">\(htmlEscaped($0))</pre>" }.joined()
            self.showPlain("Errors", body, errors: false)
        }
    }

    /// A plain page in the window, no script of the dashboard's: a title, its text, Reload (and Open Errors).
    func showPlain(_ title: String, _ body: String, errors: Bool) {
        let send = { (word: String) in "window.webkit.messageHandlers.app.postMessage('\(word)')" }
        web.loadHTMLString("<title>\(bundleName)</title><body style=\"font: 13px -apple-system; color: gray;"
            + " max-width: 640px; margin: auto; text-align: center; padding: 80px 24px 0\"><h3>\(title)</h3>\(body)"
            + "<p><button onclick=\"\(send("page-reload"))\">Reload</button>"
            + (errors ? " <button onclick=\"\(send("open-errors"))\">Open Errors</button>" : "") + "</p></body>", baseURL: nil)
    }
}

func htmlEscaped(_ text: String) -> String {
    text.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
        .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
}
