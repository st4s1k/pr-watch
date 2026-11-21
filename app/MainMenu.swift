// The menu bar's menus, as a Mac app has them: PR Watch (About, Check for Updates…, Settings…, Quit), Edit (with
// Find…), View (Dashboard, Logs, Errors, Open the new window), PR (Check Now and the check interval, Manual first)
// and Window. A command that the page does (Find, Logs, Check for Updates) goes through the page's one table, prwatchMenu (native.js).
import AppKit
import WebKit

/// One preset of the check interval, as the server names it (/api/summary): 0 "manual", 60 "1 min", 3600 "1 h".
struct IntervalPreset: Decodable {
    let seconds: Int
    let text: String
}

extension AppDelegate {
    func buildMainMenu() {
        let main = NSMenu()
        @discardableResult
        func submenu(_ title: String, _ items: [NSMenuItem]) -> NSMenu {
            let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
            let menu = NSMenu(title: title)
            items.forEach(menu.addItem)
            holder.submenu = menu
            main.addItem(holder)
            return menu
        }
        func item(_ title: String, _ action: Selector?, _ key: String, _ modifiers: NSEvent.ModifierFlags = .command,
                  target: AnyObject? = nil, page: String? = nil) -> NSMenuItem {
            let entry = NSMenuItem(title: title, action: action, keyEquivalent: key)
            entry.keyEquivalentModifierMask = modifiers
            entry.target = target
            entry.representedObject = page
            return entry
        }
        submenu(bundleName, [
            item("About \(bundleName)", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""),
            item("Check for Updates…", #selector(pageCommand(_:)), "", target: self, page: "updates"),
            .separator(),
            item("Settings…", #selector(showSettings(_:)), ",", target: self),
            item("Take the Tour", #selector(showTour(_:)), "", target: self),
            .separator(),
            item("Hide \(bundleName)", #selector(NSApplication.hide(_:)), "h"),
            item("Hide Others", #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option]),
            item("Show All", #selector(NSApplication.unhideAllApplications(_:)), ""),
            .separator(),
            item("Quit \(bundleName) (stops watching)", #selector(NSApplication.terminate(_:)), "q"),
        ])
        submenu("Edit", [
            item("Undo", Selector(("undo:")), "z"),
            item("Redo", Selector(("redo:")), "z", [.command, .shift]),
            .separator(),
            item("Cut", #selector(NSText.cut(_:)), "x"),
            item("Copy", #selector(NSText.copy(_:)), "c"),
            item("Paste", #selector(NSText.paste(_:)), "v"),
            item("Select All", #selector(NSText.selectAll(_:)), "a"),
            .separator(),
            item("Find…", #selector(pageCommand(_:)), "f", target: self, page: "find"),
        ])
        submenu("View", [
            item("Dashboard", #selector(showDashboard(_:)), "1", target: self),
            item("Logs", #selector(pageCommand(_:)), "l", target: self, page: "logs"),
            item("Errors", #selector(showErrors(_:)), "", target: self),
            item("Open the new window", #selector(openNewWindow(_:)), "", target: self),
        ])
        let pr = submenu("PR", [item("Check Now", #selector(checkNow(_:)), "r", target: self), .separator()])
        pr.autoenablesItems = false                       // Check Now and the intervals follow the watcher's state
        NSApp.windowsMenu = submenu("Window", [
            item("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m"),
            item("Zoom", #selector(NSWindow.performZoom(_:)), ""),
            item("Close", #selector(NSWindow.performClose(_:)), "w"),
            .separator(),
            item("Bring All to Front", #selector(NSApplication.arrangeInFront(_:)), ""),
        ])
        NSApp.mainMenu = main
        refreshMainMenu()
    }

    /// The PR menu from the last /api/summary: Check Now (Checking… while a check runs), then Manual and each
    /// interval, the one in use ticked. Shut down or not set up: greyed.
    func refreshMainMenu() {
        guard let pr = NSApp.mainMenu?.item(withTitle: "PR")?.submenu else { return }
        let ready = summary?.configured == true && summary?.off != true
        pr.items[0].title = summary?.checking == true ? "Checking…" : "Check Now"
        pr.items[0].isEnabled = ready
        while pr.items.count > 2 { pr.removeItem(at: 2) }
        for preset in summary?.presets ?? [] {
            let entry = NSMenuItem(title: preset.seconds == 0 ? "Manual" : "\(preset.text) between checks",
                                   action: #selector(pickInterval(_:)), keyEquivalent: "")
            entry.target = self
            entry.tag = preset.seconds
            entry.state = summary?.interval == preset.seconds ? .on : .off
            entry.isEnabled = ready
            pr.addItem(entry)
        }
    }

    @objc func pickInterval(_ sender: NSMenuItem) {
        api("/api/action", post: ["action": "interval", "seconds": sender.tag]) { _ in self.poll() }
    }

    @objc func showErrors(_ sender: Any?) { leaveSetup { go in if go { self.show(hash: "errors", activate: true) } } }

    /// Find…, Logs (the dashboard's Logs sheet) and Check for Updates… in the dashboard's page, once it has painted. A
    /// page with nothing to do for it: a beep, as macOS does.
    @objc func pageCommand(_ sender: NSMenuItem) {
        guard let name = sender.representedObject as? String else { return }
        show(hash: nil, activate: true)                   // the window to the front; its page stays as it is
        whenPainted { self.run(name, in: self.web) }
    }

    func run(_ command: String, in view: WKWebView) {
        view.evaluateJavaScript("typeof prwatchMenu === 'function' && prwatchMenu('\(command)')") { done, _ in
            if done as? Bool != true { NSSound.beep() }
        }
    }
}
