// The menu-bar icon's panel opens under the icon: at a click on the icon, or for the tour's Menu-bar panel chapter,
// which the window's menu of chapters hands to the app ("panel-tour"); the panel's page then walks it (#tour/panel,
// dashboard/ui/tourplace/).
import AppKit
import WebKit

extension AppDelegate {
    /// Under the icon, its page loaded (for the tour: at #tour/panel) and told it shows.
    func showPanel(tour: Bool = false) {
        guard let button = status.button, let spot = button.window?.convertToScreen(button.convert(button.bounds, to: nil))
        else { return }
        let view = panelWeb ?? buildPanel()
        loadPanel(tour: tour)
        openPanel(under: spot)
        view.evaluateJavaScript("typeof panelShown === 'function' && panelShown(true)")
    }

    /// /panel of the running server; before it answers, "Starting…" and a new try once it is up. The tour: the page
    /// loads at #tour/panel, or the page already there gets that hash (its hash change starts the chapter).
    func loadPanel(tour: Bool = false) {
        guard let view = panelWeb else { return }
        guard let base = dashboard, var parts = URLComponents(url: base, resolvingAgainstBaseURL: false) else {
            panelStarting(); return
        }
        parts.path = "/panel"
        parts.fragment = nil
        guard let url = parts.url else { return }
        parts.fragment = tour ? "tour/panel" : nil
        if view.url != url || panelWaiting { panelWaiting = false; view.load(URLRequest(url: parts.url ?? url)) }
        else if tour { view.evaluateJavaScript("location.hash = 'tour/panel'") }
    }
}
