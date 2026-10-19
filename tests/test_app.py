"""The desktop app in a sandbox. Built: bin/build-app.sh with the real swiftc (these tests are skipped without
it), the bundle and its DMG, the dashboard server run from inside the bundle (settings and state in
~/Library/Application Support/PR Watch), and the app's update: a release's DMG downloaded through the fake gh (or
from file:// addresses with no gh login), checked (SHA-256, signature) and swapped in for the app in a temporary
Applications folder. Not built: a copy of pr-watch in a hand-made bundle with a script as the app, for the
install, the notifications and an update that needs a gh login first. And the release workflow's file."""
import fcntl
import glob
import hashlib
import json
import os
import plistlib
import pwd
import shlex
import shutil
import signal
import subprocess
import sys
import unittest
from datetime import datetime, timedelta

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import permrules  # noqa: E402
from sandbox import Sandbox, alive  # noqa: E402
from test_server import PRESETS, Client  # noqa: E402

SWIFTC = shutil.which("swiftc", path="/usr/bin")


def rust():
    """What build-app.sh needs to run cargo from the real home (the sandbox's HOME has none): {CARGO, RUSTUP_HOME,
    CARGO_HOME}; None without cargo."""
    home = pwd.getpwuid(os.getuid()).pw_dir
    cargo = os.environ.get("CARGO") or shutil.which("cargo") or os.path.join(home, ".cargo", "bin", "cargo")
    return {"CARGO": cargo, "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", os.path.join(home, ".rustup")),
            "CARGO_HOME": os.environ.get("CARGO_HOME", os.path.join(home, ".cargo"))} if os.path.exists(cargo) else None


RUST = rust()
NAME = "PR Watch.app"
PART = os.path.join("Contents", "Resources", "pr-watch")
UPSTREAM = "github.com/acme/pr-watch"
NOTES = "### A test change\n- **Added** A thing for the test.\n"
RUNTIME = ("bin", "dashboard", "launchd", "skills", "presets", "support.json", "config.example.json", "CHANGELOG.md",
           "install.sh", "uninstall.sh")


def run(*command, **options):
    return subprocess.run(command, capture_output=True, text=True, **options)


def sha256(path):
    with open(path, "rb") as source:
        return hashlib.sha256(source.read()).hexdigest()


def files_in(folder):
    """{path: modification time} of everything in a folder: what an app must not change in itself."""
    return {os.path.join(where, name): os.stat(os.path.join(where, name)).st_mtime
            for where, _, names in os.walk(folder) for name in names}


def tree(folder):
    """files_in(), and each folder's entries and modification time: a file made and removed again shows too."""
    found = files_in(folder)
    found.update({where: (sorted(folders + names), os.stat(where).st_mtime) for where, folders, names in os.walk(folder)})
    return found


class App:
    """What the tests of the app share: a sandbox with the app's settings folder, an Applications folder, and
    the app's own copy of pr-watch run as the app runs it (PR_WATCH_CONFIG empty: the app's default)."""

    def start(self):
        self.box = Sandbox()
        self.support = os.path.join(self.box.home, "Library", "Application Support", "PR Watch")
        self.config = os.path.join(self.support, "config.json")
        self.apps = os.path.join(self.box.home, "Applications")
        self.app = os.path.join(self.apps, NAME)
        self.env = {"PR_WATCH_CONFIG": ""}

    def configure(self, **changes):
        """The sandbox's config as the app's, with the app's default state folder."""
        with open(self.box.config) as source:
            config = json.load(source)
        config.pop("state_dir", None)
        config.update(changes)
        os.makedirs(self.support, exist_ok=True)
        with open(self.config, "w") as out:
            json.dump(config, out, indent=2)

    def py(self, script, *args, env=None):
        return self.box.run(["/usr/bin/python3", os.path.join(self.app, PART, "bin", script), *args],
                            env=dict(self.env, **(env or {})), cwd=self.box.home)

    def errors(self):
        """The app's errors.log (the dashboard's Errors panel): {message: record}."""
        try:
            with open(os.path.join(self.support, "state", "errors.log")) as source:
                return {record["message"]: record for record in map(json.loads, source.read().splitlines())}
        except FileNotFoundError:
            return {}

    def releases(self, *entries):
        """The fake gh's release list of acme/pr-watch."""
        return self.box.releases("acme/pr-watch", entries)


class Source(unittest.TestCase):
    """app/*.swift itself, not built: what it asks the setup page before it leaves it, and that it typechecks."""

    def setUp(self):
        files = sorted(glob.glob(os.path.join(REPO, "app", "*.swift")), key=lambda path: not path.endswith("PRWatch.swift"))
        self.swift = "".join(open(path, encoding="utf-8").read() for path in files)   # PRWatch.swift, then its parts

    def method(self, name):
        """One method of the app: its line, or its lines up to its closing brace."""
        start = self.swift.index(f"func {name}(")
        line = self.swift[start:self.swift.index("\n", start)]
        return line if line.rstrip().endswith("}") else self.swift[start:self.swift.index("\n    }\n", start)]

    def test_a_server_that_does_not_start_is_shown_by_its_last_line(self):
        """From the error audit: the alert showed the output's first line, "Traceback (most recent call last):", and
        the line that says what went wrong was only in the log."""
        start = self.method("startServer")
        for line in ("if !text.isEmpty { line = text }", "break reading",
                     'if found == nil && !rest.isEmpty { line = rest.components(separatedBy: "\\n").last ?? rest }',
                     'self.failure = last.isEmpty ? "It stopped without a message." : last'):
            self.assertIn(line, start)
        self.assertNotIn("while !head.contains(10)", start, "not the first line only")

    def test_open_at_login_that_fails_is_reported(self):
        """From the error audit: a login item macOS refused (or that waits for approval) was dropped without a word."""
        self.assertNotIn("try? SMAppService.mainApp.register()", self.swift)
        self.assertEqual(self.swift.count("registerLogin()"), 3, "its definition, the first start and the toggle")
        register = self.method("registerLogin")
        self.assertIn('catch { loginFailed("on", error); return false }', register)
        self.assertIn("SMAppService.mainApp.status == .requiresApproval", register)
        self.assertIn('hint: "Turn \\(bundleName) \\(way) in System Settings → General → Login Items."',
                      self.method("loginFailed"))
        self.assertIn('report("warning", ', self.method("loginFailed"))
        self.assertIn('[home + "/bin/prwatch.py", "report", "desktop app", severity, message, hint, file.path]',
                      self.method("report"))
        toggle = self.method("toggleLogin")
        self.assertIn('catch { loginFailed(way, error); done = false }', toggle)
        self.assertIn("done = registerLogin()", toggle)
        self.assertIn('alert.messageText = "Open at Login could not be turned \\(way)"', toggle, "on or off")
        self.assertIn("SMAppService.openSystemSettingsLoginItems()", toggle, "pressed: said at once")

    def test_closing_quitting_settings_and_update_ask_a_changed_setup_first(self):
        leave = self.method("leaveSetup")
        for line in ('web.url?.path == "/setup" else { go(true); return }', "window.makeKeyAndOrderFront(nil)",
                     "await prwatchBeforeClose()", "!close { go(false); return }   // Keep editing", "go(true)"):
            self.assertIn(line, leave)
        self.assertIn("window.delegate = self", self.swift)
        self.assertIn("leaveSetup { close in if close { sender.close() } }", self.method("windowShouldClose"))
        quit = self.method("applicationShouldTerminate")
        for line in ("leaveSetup { go in", "guard go else { answer(false); return }", "return .terminateLater"):
            self.assertIn(line, quit)
        self.assertLess(quit.index("leaveSetup"), quit.index("self.askQuit"), "the setup asks first")
        # Settings… and Take the Tour are in both menus, Update to … in the menu-bar menu
        for name, where in (("showSettings", "settings"), ("showUpdate", "update"), ("showTour", "tour")):
            self.assertIn(f'leaveSetup {{ go in if go {{ self.show(hash: "{where}", activate: true) }} }}', self.method(name))
        for item in ('item("Settings…", #selector(showSettings(_:))', '("Settings…", #selector(showSettings(_:))',
                     'item("Take the Tour", #selector(showTour(_:))', '("Take the Tour", #selector(showTour(_:))',
                     "action: #selector(showUpdate(_:))"):
            self.assertIn(item, self.swift)
        relaunch = self.method("relaunch")
        self.assertLess(relaunch.index("relaunching = true"), relaunch.index("NSApp.terminate(nil)"), "an update does not ask")

    def test_quit_stops_everything_and_opening_the_app_starts_it_again(self):
        """Item: "quit is dangerous, it should shut down everything on quit". Quit (⌘Q, both menus, the panel, a
        logout) runs pr-watch-ctl.sh quit before it quits, with its windows and icon gone at once; a running review is
        named first and Cancel keeps everything; a logout asks nothing. An update's relaunch, an uninstall and an app
        that never started go at once. Its start powers the watcher on (reopen), not on an update's relaunch."""
        quit = self.method("applicationShouldTerminate")
        self.assertIn("if relaunching || uninstalled || uninstalling || stopped || window == nil { return .terminateNow }",
                      quit)
        for line in ("guard yes else { answer(false); return }", "self.stopEverything { answer(true) }"):
            self.assertIn(line, quit)
        ask = self.method("askQuit")
        for line in ("if loggingOut || asked { go(true); return }", 'api("/api/summary", timeout: 5)',
                     "let running = (fresh ?? self.summary)?.running ?? []", "if running.isEmpty { go(true); return }",
                     '"A review of \\(names) is running: it stops now."',
                     '" Checks, reviews and updates stop until you open \\(bundleName) again."',
                     'alert.addButton(withTitle: "Quit")', 'alert.addButton(withTitle: "Cancel")',
                     "go(alert.runModal() == .alertFirstButtonReturn)"):
            self.assertIn(line, ask)
        stop = self.method("stopEverything")
        for line in ("quitting = true", "window.orderOut(nil)", "NSStatusBar.system.removeStatusItem(status)",
                     'task.arguments = [home + "/bin/pr-watch-ctl.sh", "quit"]', 'env["PR_WATCH_ANY_CONFIG"] = "1"',
                     "if server?.isRunning == true { server?.terminate() }", "asyncAfter(deadline: .now() + 120) { finish() }"):
            self.assertIn(line, stop)
        self.assertIn("forKeyword: AEKeyword(kAEQuitReason)", quit)
        self.assertIn("self.askQuit(loggingOut: loggingOut, asked: asked)", quit)
        # the panel asked about the running review itself: the app quits without a second question, once
        self.assertLess(quit.index("let asked = quitAsked"), quit.index("quitAsked = false"))
        self.assertIn('if message.body as? String == "quit-asked" { quitAsked = true; NSApp.terminate(nil); return }', self.swift)
        self.assertIn("if quitting { return false }", self.method("applicationShouldHandleReopen"))
        self.assertIn("if first && !self.quitting { self.serverFailed() }", self.method("startServer"))
        self.assertIn("if relaunched == nil { reopenWatcher() }", self.method("applicationDidFinishLaunching"))
        self.assertIn('task.arguments = [home + "/bin/pr-watch-ctl.sh", "reopen"]', self.method("reopenWatcher"))
        self.assertEqual(self.swift.count('"Quit \\(bundleName) (stops watching)"'), 2, "both menus say what it does")
        self.assertNotIn('"Quit \\(bundleName)",', self.swift)
        self.assertIn('if message.body as? String == "quit" { NSApp.terminate(nil); return }', self.swift)

    def test_the_menu_bar_icon_comes_back_after_quit(self):
        """Item: "I restarted and I don't see the menu button". isVisible = false is kept by macOS in the app's
        defaults and restored at the next launch; Quit removes the icon instead, and every launch shows it again (an
        install an older Quit hid heals by itself)."""
        self.assertNotRegex(self.swift, r"status\??\.isVisible\s*=\s*false", "never hidden: removed")
        launch = self.method("applicationDidFinishLaunching")
        self.assertIn("status.isVisible = true", launch)
        self.assertLess(launch.index("status.isVisible = true"), launch.index("status.button?.image = menuBarIcon()"))

    def test_an_update_relaunches_within_seconds_of_the_swap(self):
        """Item: the app restarts by itself within seconds of an update's swap: a stat of its binary every 2 s (no
        network), not only at the 30 s poll; mid-swap (no binary) and once it relaunches, nothing more."""
        launch = self.method("applicationDidFinishLaunching")
        self.assertIn("Timer.scheduledTimer(withTimeInterval: 2, repeats: true)", launch)
        self.assertIn("self?.relaunchIfSwapped()", launch)
        swapped = self.method("relaunchIfSwapped")
        for line in ("if uninstalling || relaunching { return relaunching }",
                     "guard let now = stamp(of: binary), now != binaryStamp else { return false }", "relaunch()"):
            self.assertIn(line, swapped)
        self.assertIn("if relaunchIfSwapped() { return }", self.method("poll"))

    def test_uninstall_from_its_menu_quits_and_moves_the_app_to_the_trash(self):
        """Item: Uninstall PR Watch… in the menu-bar menu opens the dashboard's dialog (#uninstall); while it runs the app
        starts no dashboard again; once done the login item goes, and any quit moves the app to the Trash."""
        self.assertIn('NSMenuItem(title: "Uninstall \\(bundleName)…", action: #selector(showUninstall(_:))', self.swift)
        self.assertIn('self.show(hash: "uninstall", activate: true)', self.method("showUninstall"))
        self.assertIn("if uninstalling || quitting { return }", self.method("poll"))
        handler = self.method("userContentController")
        for line in ('case "uninstall-start": uninstalling = true', 'case "uninstalled-keep": uninstalledHere(keep: true, trash: true)',
                     'case "uninstalled-all": uninstalledHere(keep: false, trash: true)', 'case "uninstall-quit": NSApp.terminate(nil)'):
            self.assertIn(line, handler)
        done = self.method("uninstalledHere")
        for line in ("try? SMAppService.mainApp.unregister()", 'UserDefaults.standard.removeObject(forKey: "loginItemAsked")',
                     "if !keep, let id = Bundle.main.bundleIdentifier { UserDefaults.standard.removePersistentDomain(forName: id) }"):
            self.assertIn(line, done)
        leaving = self.method("applicationWillTerminate")
        self.assertIn("guard trashOnQuit, checkoutHome == nil else { return }", leaving)
        self.assertIn("FileManager.default.trashItem(at: Bundle.main.bundleURL, resultingItemURL: nil)", leaving)
        self.assertIn("if uninstalled { NSApp.terminate(nil); return false }", self.method("windowShouldClose"))
        self.assertIn("if starting || uninstalling || quitting { return }", self.method("startServer"))
        # run elsewhere (a browser, uninstall.sh): SIGUSR1 or SIGUSR2 (prwatch.stop_running); it quits, not trashed
        told = self.method("listenForUninstall")
        for line in ("[(SIGUSR1, true), (SIGUSR2, false)]", "self?.uninstalledHere(keep: keep, trash: false)", "NSApp.terminate(nil)"):
            self.assertIn(line, told)
        self.assertIn("listenForUninstall()", self.method("applicationDidFinishLaunching"))

    def test_its_own_pages_open_in_the_apps_window_and_the_rest_in_the_browser(self):
        """window.open or a new tab of the dashboard's own address loads it in the app's window (the Logs window of
        before is the dashboard's Logs sheet: no second window, its remembered size forgotten); any other address
        goes to the browser. The setup's close question is only the dashboard window's."""
        start = self.swift.index("func webView(_ webView: WKWebView, createWebViewWith")
        opened = self.swift[start:self.swift.index("\n    }\n", start)]
        for line in ('if url.host == "127.0.0.1", url.port == dashboard?.port {', "leaveSetup { go in if go { self.showPage(url) } }",
                     "NSWorkspace.shared.open(url)", "return nil"):
            self.assertIn(line, opened)
        self.assertNotIn("WKWebView(frame:", opened, "no window of its own")
        for gone in ("logsWindow", "logsWeb", "func windowWillClose", "func webViewDidClose", "setFrameAutosaveName(\"Logs\")"):
            self.assertNotIn(gone, self.swift, gone)
        self.assertIn('UserDefaults.standard.removeObject(forKey: "NSWindow Frame Logs")', self.method("applicationDidFinishLaunching"))
        self.assertIn("guard sender === window, web.url?.path == \"/setup\" else { return true }", self.method("windowShouldClose"))

    def test_dashboard_loads_only_for_another_address_or_a_hash(self):
        """⌘1 (View → Dashboard) loads the dashboard only for another host, port or hash: the second-screen page that
        filled the window (2026-10-09) is gone, and its own case with it."""
        show = self.method("show")
        self.assertIn("else if elsewhere || hash != nil { web.load(URLRequest(url: target)) }", show)
        self.assertNotIn("fragment ==", show)
        self.assertIn("show(hash: nil, activate: true)", self.method("showDashboard"))

    def test_a_click_on_the_icon_opens_the_panel_and_a_right_click_the_menu(self):
        """The icon's click: /panel in a panel under the icon (the dashboard's storage, so its theme); a right click or
        Control-click: the plain menu, as before. The panel's links to the app's own pages open the dashboard window;
        before the server answers it says "Starting…" and tries again. The icon greys in Manual and gets a red dot on
        a critical error."""
        launch = self.swift[self.swift.index("func applicationDidFinishLaunching("):self.swift.index("func applicationShouldHandleReopen(")]
        for line in ("status.button?.action = #selector(statusClicked(_:))", "status.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])"):
            self.assertIn(line, launch)
        self.assertNotIn("status.menu = menu\n", launch, "a left click is the panel's")
        clicked = self.method("statusClicked")
        for line in ("event?.type == .rightMouseUp || event?.modifierFlags.contains(.control) == true",
                     "status.menu = menu", "status.button?.performClick(nil)", "status.menu = nil",
                     "if panel?.isVisible == true { closePanel(); return }", "showPanel()"):
            self.assertIn(line, clicked)
        self.assertLess(clicked.index("status.menu = nil"), clicked.index("showPanel("), "the right click never opens the panel")
        shown = self.method("showPanel")
        for line in ("let view = panelWeb ?? buildPanel()", "loadPanel(tour: tour)", "openPanel(under: spot)", "panelShown(true)"):
            self.assertIn(line, shown)
        build = self.method("buildPanel")
        for line in ("config.websiteDataStore = .default()", 'config.userContentController.add(self, name: "panel")',
                     "view.navigationDelegate = self", "view.uiDelegate = self"):
            self.assertIn(line, build)
        self.assertIn('parts.path = "/panel"', self.method("loadPanel"))
        self.assertIn("panelStarting()", self.method("loadPanel"))
        starting = self.method("panelStarting")
        for line in ("Starting…", "self.panelWaiting, self.panel?.isVisible == true else { return }",
                     "if dashboard == nil && !starting { startServer { retry() } }"):
            self.assertIn(line, starting, "tried again while it is open, also when a start is under way")
        self.assertIn("if Date().timeIntervalSince(panelClosed) < 0.3 { return }", clicked, "the click that closed it")
        self.assertIn("dispatchEvent(new HashChangeEvent('hashchange'))", self.method("showPage"), "the same card again")
        start = self.swift.index("func webView(_ webView: WKWebView, decidePolicyFor action")
        policy = self.swift[start:self.swift.index("\n    }\n", start)]
        for line in ('if webView === panelWeb, let url = action.request.url, url.host == "127.0.0.1", url.path != "/panel" {',
                     "closePanel()", "leaveSetup { go in if go { self.showPage(url) } }"):
            self.assertIn(line, policy)
        self.assertIn("if webView === panelWeb { panelStarting(); return }", self.swift)
        self.assertIn('if message.body as? String == "quit" { NSApp.terminate(nil); return }', self.swift)
        self.assertIn("panelShown(false)", self.method("closePanel"))
        menu = self.method("rebuildMenu")
        for line in ("|| summary?.manual == true", "menuBarIcon(badge: badge, dot: summary?.critical == true, grey: grey)"):
            self.assertIn(line, menu)

    def test_the_tours_menu_bar_chapter_opens_the_panel_at_its_address(self):
        """Item: "The menu-bar panel has its own short tour." The window's menu of chapters posts "panel-tour": the
        app opens its panel under the icon at #tour/panel, or sets that hash in the panel's page already there; a
        click on the icon loads /panel with no hash."""
        self.assertIn('case "panel-tour": showPanel(tour: true)', self.swift)
        load = self.method("loadPanel")
        for line in ('parts.fragment = nil', 'guard let url = parts.url else { return }', 'parts.fragment = tour ? "tour/panel" : nil',
                     "if view.url != url || panelWaiting { panelWaiting = false; view.load(URLRequest(url: parts.url ?? url)) }",
                     "else if tour { view.evaluateJavaScript(\"location.hash = 'tour/panel'\") }"):
            self.assertIn(line, load)
        self.assertLess(load.index("guard let url = parts.url"), load.index('parts.fragment = tour'), "the page compared with no hash")
        self.assertIn("func showPanel(tour: Bool = false)", self.swift)

    def test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual(self):
        """The maintainer: "when it is powered off or paused I want an appropriate icon in the menu bar, with an
        indicator in the corner of the main icon". Shut down: a red power badge; the Pause button is gone, and Manual
        only greys the icon (no badge: the plainer of the two), as does the pause while GitHub or Claude can't be
        reached (v1.115.0), which the tooltip names; a critical error keeps its red dot top right, also with a badge. Their colours stay in both menu bars
        (not a template), the glyph follows the menu bar's text colour, never the theme; the tooltip says the state."""
        menu = self.method("rebuildMenu")
        for line in ('let badge: MenuBadge? = off ? .off : nil',
                     "let grey = summary == nil || off || summary?.manual == true || summary?.paused == true",
                     "status.button?.appearsDisabled = grey && icon.isTemplate",
                     '.foregroundColor: NSColor.secondaryLabelColor', "status.button?.title = number",
                     'let state = off ? "shut down" : summary?.paused == true ? "paused: can\'t reach GitHub or Claude" : nil',
                     'summary?.since.map { " since \\($0)" }'):
            self.assertIn(line, menu)
        start = self.swift.index("func menuBarIcon(")
        icon = self.swift[start:self.swift.index("\n}\n", start)]
        for line in ("if badge == .off {", "if dot { mark(86, 12, 12",
                     "image.isTemplate = badge == nil && !dot", "NSGraphicsContext.current?.compositingOperation = .clear",
                     "NSColor.labelColor.withAlphaComponent(grey ? 0.45 : 1)"):
            self.assertIn(line, icon)
        self.assertNotIn("NSApp.appearance", self.swift, "the icon follows the menu bar, never the dashboard's theme")
        self.assertIn("enum MenuBadge { case off }", self.swift, "the pause has no badge: it only greys")
        for gone in ("pauseOrResume", '"Pause"', '"Resume"'):
            self.assertNotIn(gone, self.swift, "the Pause button is gone: no Pause or Resume menu item")
        self.assertIn("let since: String?", self.swift)

    def test_the_icon_reads_the_state_again_at_once_after_a_press(self):
        """The maintainer: "the menu button still shows paused after unpause" (the icon read /api/summary every 30 s).
        A press in the app's window or panel posts "state-changed" and the app reads it at once; any other change (a
        press in a browser tab, the watcher's check) comes on the server's event stream; opening the panel reads it
        too. The 30 s read stays while the stream is down (tests/test_stream.py checks the stream's side)."""
        handler = self.method("userContentController")
        self.assertIn('case "state-changed": poll()', handler, "the window's page (the app handler)")
        self.assertIn('if message.body as? String == "state-changed" { poll(); return }', handler, "the panel's page")
        self.assertIn("poll()", self.method("openPanel"))
        launch = self.method("applicationDidFinishLaunching")
        self.assertIn("Timer.scheduledTimer(withTimeInterval: 30, repeats: true)", launch)
        self.assertIn("Task { @MainActor in self?.relaunchIfSwapped() }", launch)
        heard = self.method("heard")
        for line in ("reading?.cancel()", "DispatchQueue.main.asyncAfter(deadline: .now() + 0.2, execute: read)"):
            self.assertIn(line, heard)

    def test_a_window_whose_page_does_not_start_loads_it_once_more_then_says_why(self):
        """The maintainer, on a window left grey after seven updates: "there should be something informing the user
        (me) of a problem". The page says when it has its first data (startguard.js); none 15 s after a load of "/"
        while the window shows: the page once more from server.py's current address, then the window says what is
        wrong, with Reload and Open Errors, and one record in Errors."""
        self.assertIn("if pageSaid(message.body) { return }", self.method("userContentController"))
        said = self.method("pageSaid")
        for line in ('pageWatch.cause = cause', 'case "page-started": pageWatch.started = true; pageWatch.reloaded = false',
                     'case "page-reload": reloadFromServer()', 'case "open-errors": openErrors()'):
            self.assertIn(line, said)
        commit = self.swift[self.swift.index("didCommit navigation"):]
        commit = commit[:commit.index("\n    }\n")]
        self.assertIn('url.path == "/" { awaitStart(pageWatch.load) }', commit, "only the dashboard page waits")
        self.assertIn("pageWatch.load += 1", commit, "any other load ends the wait of the one before")
        wait = self.method("awaitStart")
        self.assertIn("deadline: .now() + PageWatch.wait", wait)
        self.assertIn("if !self.window.isVisible { self.awaitStart(load); return }", wait, "hidden: not counted")
        self.assertIn("if self.pageWatch.reloaded { self.showPageProblem() } else { self.reloadFromServer() }", wait)
        self.assertIn("static let wait: TimeInterval = 15", self.swift)
        again = self.method("reloadFromServer")
        self.assertLess(again.index("dashboard = nil"), again.index("startServer {"), "server.py's address now")
        problem = self.method("showPageProblem")
        for piece in ('report("error"', "htmlEscaped(cause)", "errors: true)"):
            self.assertIn(piece, problem)
        plain = self.method("showPlain")
        for piece in ('send("page-reload")', 'send("open-errors")', ">Reload</button>", ">Open Errors</button>"):
            self.assertIn(piece, plain)
        errors = self.method("openErrors")                # never the page whose script fails: the records as text
        for piece in ('api("/api/errors"', "htmlEscaped($0)", 'self.showPlain("Errors", body, errors: false)'):
            self.assertIn(piece, errors)

    def test_the_window_gives_its_page_no_first_focus(self):
        """The maintainer: "when app restarts (from an update for example) it always shows a tooltip". The window
        made key stepped into its web view as a Tab does, and WebKit focused the page's first item: Automatic review's
        "?". The web view is the window's first responder from the start (app/DashboardWindow.swift)."""
        build = self.method("buildWindow")
        self.assertIn("window.initialFirstResponder = web", build)
        self.assertLess(build.index("window.contentView = web"), build.index("window.initialFirstResponder = web"))

    def test_the_panel_opens_over_a_full_screen_app_without_leaving_its_space(self):
        """The panel never activates the app (which took you to the dashboard window's Space, the desktop): a
        non-activating panel on every Space, also over a full-screen app, that still takes the keys. It closes on a
        click outside it, Escape the page did not use, another app in front, or a change of Space. Its links to the app's own pages still
        bring the app to the front; one to GitHub closes it."""
        self.assertNotIn("NSPopover", self.swift)
        self.assertNotIn("NSApp.activate", self.method("statusClicked"), "opening the panel leaves the Space as it is")
        self.assertNotIn("NSApp.activate", self.method("openPanel"))
        start = self.swift.index("final class MenuPanel: NSPanel {")
        kind = self.swift[start:self.swift.index("\n}\n", start)]
        for line in ("override var canBecomeKey: Bool { true }", "override func cancelOperation(_ sender: Any?) { dismiss() }"):
            self.assertIn(line, kind)
        build = self.method("buildPanel")
        for line in ("MenuPanel(contentRect: view.frame, styleMask: [.borderless, .nonactivatingPanel],",
                     "panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]",
                     "panel.level = .popUpMenu", "panel.hidesOnDeactivate = false",
                     "panel.dismiss = { [weak self] in self?.closePanel() }", "panel.delegate = self"):
            self.assertIn(line, build)
        self.assertIn("if notification.object as? NSWindow === panel { closePanel() }", self.method("windowDidResignKey"))
        opened = self.method("openPanel")
        self.assertLess(opened.index("stopPanelWatch()"), opened.index("panelWatch = ["), "opened twice: one set of watchers")
        for line in ("panel.makeKeyAndOrderFront(nil)", "NSEvent.addGlobalMonitorForEvents(matching: clicks)",
                     "NSEvent.addLocalMonitorForEvents(matching: clicks)", "number != self.panel?.windowNumber, number != icon",
                     "NSWorkspace.activeSpaceDidChangeNotification"):
            self.assertIn(line, opened)
        closing = self.method("closePanel")
        self.assertLess(closing.index("stopPanelWatch()"), closing.index("panel.isVisible"), "also when it went with the app")
        for line in ("panel.orderOut(nil)", "panelClosed = Date()"):
            self.assertIn(line, closing)
        for line in ("NSEvent.removeMonitor($0)", "removeObserver(watch)"):
            self.assertIn(line, self.method("stopPanelWatch"))
        self.assertIn("NSApp.activate(ignoringOtherApps: true)", self.method("showPage"), "Dashboard and Settings bring the window")
        start = self.swift.index("func webView(_ webView: WKWebView, createWebViewWith")
        created = self.swift[start:self.swift.index("\n    }\n", start)]
        self.assertIn("if webView === panelWeb {", created)
        self.assertLess(created.index("closePanel()"), created.index("NSWorkspace.shared.open(url)"))
        self.assertIn("if webView === panelWeb { closePanel() }", self.swift)
        page = open(os.path.join(REPO, "dashboard", "index.html")).read()
        self.assertIn("  else if (!foldLast.escape(e)) return;                   // a card opened last folds (ui/foldlast/); "
                      "nothing: the app's panel closes\n  e.preventDefault();\n",
                      page, "Escape that closed something in the page (a card opened last too) leaves the panel open")

    @unittest.skipUnless(SWIFTC, "no swiftc (Apple's Command Line Tools)")
    def test_it_typechecks(self):
        with Sandbox(config=False, seed=False) as box:    # swiftc leaves a folder in TMPDIR: the sandbox's
            done = box.run([SWIFTC, "-typecheck", "-swift-version", "5", "-target", f"{os.uname().machine}-apple-macos13.0",
                            *sorted(glob.glob(os.path.join(REPO, "app", "*.swift")))], timeout=600)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)


@unittest.skipUnless(SWIFTC and RUST, "no swiftc (Apple's Command Line Tools), or no cargo: dev/setup.sh rust")
class Built(unittest.TestCase, App):
    """One real build of v1.0.0 (this Mac's CPU), installed in the sandbox's Applications; and the v1.1.0 release
    made from it: its VERSION changed and signed again, in a DMG (also with a new skill and a changed watcher)."""

    @classmethod
    def setUpClass(cls):
        cls.start(cls)
        try:
            cls.dist = os.path.join(cls.box.home, "dist")
            built = cls.box.run([os.path.join(REPO, "bin", "build-app.sh"), "--version", "v1.0.0", "--out", cls.dist,
                                 "--arch", os.uname().machine], env={"SWIFTC": SWIFTC, "PR_WATCH_UPSTREAM": UPSTREAM, **RUST},
                                timeout=900)
            assert built.returncode == 0, built.stdout + built.stderr
            cls.built = built.stdout
            cls.pristine = os.path.join(cls.dist, NAME)
            cls.v11 = cls.release(cls, "v1.1.0")
            cls.broken = cls.release(cls, "v1.1.0", broken=True)
            cls.v105 = cls.release(cls, "v1.0.5")
            cls.grown = cls.release(cls, "v1.1.0", grown=True)
        except BaseException:                             # no tearDownClass after a failed setUpClass
            cls.box.close()
            raise

    @classmethod
    def tearDownClass(cls):
        cls.box.close()

    def setUp(self):
        shutil.rmtree(self.apps, ignore_errors=True)
        shutil.rmtree(self.support, ignore_errors=True)       # no state from the test before, nor its notifications
        if os.path.exists(os.path.join(self.box.fake, "terminal-notifier.log")):
            os.remove(os.path.join(self.box.fake, "terminal-notifier.log"))
        os.makedirs(self.apps)
        run("ditto", self.pristine, self.app, check=True)
        self.configure()

    def test_the_apps_prw_reads_a_library_file_with_no_rust(self):
        """bin/prw in the app is one signed file that runs where no Rust is, and the build wrote it for a release's
        checkouts with its .sha256 (dist/prw-<version>)."""
        library = os.path.join(self.box.home, "go", "pkg", "mod", "example.com", "lib@v1.0.0", "lib.go")
        os.makedirs(os.path.dirname(library))
        with open(library, "w") as out:
            out.write("package lib\n")
        prw = os.path.join(self.app, PART, "bin", "prw")
        done = run(prw, "libfile", library, env={"HOME": self.box.home, "PATH": "/usr/bin:/bin"}, cwd=self.box.home)
        self.assertEqual((done.returncode, done.stdout, done.stderr), (0, "package lib\n", ""))
        self.assertEqual(run("codesign", "--verify", "--strict", prw).returncode, 0)
        shipped = os.path.join(self.dist, "prw-v1.0.0")
        with open(shipped + ".sha256") as source:
            self.assertEqual(source.read().split(), [sha256(shipped), "prw-v1.0.0"])
        self.assertEqual(sha256(shipped), sha256(prw))

    def release(self, version, broken=False, grown=False):
        """A DMG of the built app as `version` (signed again ad hoc; broken: one of its files changed after
        signing; grown: with the skill new-skill and a changed LaunchAgent template), and its .sha256. Returns
        the DMG's path."""
        work = os.path.join(self.box.home, "releases", version + ("-broken" if broken else "") + ("-grown" if grown else ""))
        app = os.path.join(work, "disk", NAME)
        run("ditto", self.pristine, app, check=True)
        with open(os.path.join(app, PART, "VERSION"), "w") as out:
            out.write(version + "\n")
        with open(os.path.join(app, PART, "CHANGELOG.md"), "w") as out:
            out.write(f"# Changelog\n\n## {version} · 2030-01-02\n\n{NOTES}")
        if grown:
            os.makedirs(os.path.join(app, PART, "skills", "new-skill"))
            with open(os.path.join(app, PART, "skills", "new-skill", "SKILL.md"), "w") as out:
                out.write("---\nname: new-skill\ndescription: A skill for the test.\n---\n")
            with open(os.path.join(app, PART, "launchd", "pr-watch.plist.template"), "a") as out:
                out.write(f"<!-- {version} -->\n")
        run("codesign", "--force", "--sign", "-", app, check=True)
        if broken:
            with open(os.path.join(app, PART, "support.json"), "a") as out:
                out.write(" ")
        os.symlink("/Applications", os.path.join(work, "disk", "Applications"))
        dmg = os.path.join(work, f"PR-Watch-{version}.dmg")
        run("hdiutil", "create", "-quiet", "-volname", "PR Watch", "-srcfolder", os.path.join(work, "disk"),
            "-fs", "HFS+", "-format", "UDZO", dmg, check=True)
        with open(dmg + ".sha256", "w") as out:
            out.write(f"{sha256(dmg)}  {os.path.basename(dmg)}\n")
        return dmg

    def listing(self, dmg=None, sha=None):
        """The releases v1.1.0 (its DMG and .sha256) and v1.0.0, as GitHub lists them."""
        dmg = dmg or self.v11
        return self.releases(
            {"tag_name": "v1.1.0", "body": NOTES, "published_at": "2030-01-02T10:00:00Z", "draft": False,
             "prerelease": False, "html_url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
             "assets": [{"name": "PR-Watch-v1.1.0.dmg", "path": dmg},
                        {"name": "PR-Watch-v1.1.0.dmg.sha256", "path": sha or dmg + ".sha256"}]},
            {"tag_name": "v1.2.0", "body": "", "published_at": "2030-01-03T10:00:00Z", "draft": False,
             "prerelease": True, "assets": []},
            {"tag_name": "v1.0.0", "body": "", "published_at": "2030-01-01T10:00:00Z", "draft": False,
             "prerelease": False, "assets": []})

    def version(self):
        with open(os.path.join(self.app, PART, "VERSION")) as source:
            return source.read().strip()

    def server(self):
        """The dashboard server of the installed app, as the app starts it: (process, client)."""
        proc, base, token = self.box.start_server(env=self.env, repo=os.path.join(self.app, PART))
        return proc, Client(base, token)

    def came_back(self, old, client):
        """The server that took over from process `old` on the same address: (its pid, its update info)."""
        old.wait(timeout=30)                               # the old one stops once it started the new one

        def restarted():
            try:
                with open(os.path.join(self.support, "state", ".dashboard.json")) as run:
                    pid = json.load(run)["pid"]
            except (OSError, ValueError, KeyError):
                return None
            return pid if pid != old.pid else None
        pid = self.box.wait_for(restarted)
        self.assertTrue(pid, "the new dashboard started")

        def stop():                                        # started by the old server: the sandbox does not know it
            try:
                os.killpg(pid, signal.SIGTERM)
            except ProcessLookupError:
                return
            self.box.wait_for(lambda: not alive(pid))
        self.addCleanup(stop)

        def answered():
            try:
                code, data = client.call("/api/status")
            except OSError:                                # still starting
                return None
            return data.get("update") if code == 200 else None
        return pid, self.box.wait_for(answered)

    def test_the_bundle_and_its_dmg(self):
        contents = os.path.join(self.pristine, "Contents")
        with open(os.path.join(contents, "Info.plist"), "rb") as source:
            info = plistlib.load(source)
        self.assertEqual({key: info[key] for key in ("CFBundleIdentifier", "CFBundleName", "CFBundleExecutable",
                                                     "CFBundleShortVersionString", "LSUIElement", "CFBundleIconFile")},
                         {"CFBundleIdentifier": "dev.prwatch.app", "CFBundleName": "PR Watch",
                          "CFBundleExecutable": "PR Watch", "CFBundleShortVersionString": "1.0.0",
                          "LSUIElement": False, "CFBundleIconFile": "AppIcon"})
        self.assertNotIn("PRWatchHome", info, "a release runs its own copy")
        self.assertIn("Mach-O", run("file", os.path.join(contents, "MacOS", "PR Watch")).stdout)
        self.assertGreater(os.path.getsize(os.path.join(contents, "Resources", "AppIcon.icns")), 10000)
        inside = os.path.join(self.pristine, PART)
        for path in ("bin/pr-watchd.py", "bin/update.py", "dashboard/server.py", "dashboard/index.html",
                     "launchd/pr-watch.plist.template", "skills/pr-review/SKILL.md", "install.sh", "CHANGELOG.md"):
            self.assertTrue(os.path.isfile(os.path.join(inside, path)), path)
        self.assertTrue(os.access(os.path.join(inside, "install.sh"), os.X_OK))
        for path in ("config.json", "tests", "app", "docs", ".git", "state"):
            self.assertFalse(os.path.exists(os.path.join(inside, path)), f"{path} is not shipped")
        with open(os.path.join(inside, "VERSION")) as version, open(os.path.join(inside, "UPSTREAM")) as upstream:
            self.assertEqual((version.read(), upstream.read()), ("v1.0.0\n", UPSTREAM + "\n"))
        verified = run("codesign", "--verify", "--deep", "--strict", self.pristine)
        self.assertEqual(verified.returncode, 0, verified.stderr)

        icon = os.path.join(self.box.tmp, "icon.png")
        drawn = run(os.path.join(contents, "MacOS", "PR Watch"), "--icon", icon)
        self.assertEqual(drawn.returncode, 0, drawn.stderr)
        self.assertIn("pixelWidth: 1024", run("sips", "-g", "pixelWidth", icon).stdout)

        dmg = os.path.join(self.dist, "PR-Watch-v1.0.0.dmg")
        self.assertEqual(run("hdiutil", "verify", dmg).returncode, 0)
        self.assertLessEqual(os.path.getsize(dmg), 5 * 2 ** 20, "the download stays light: 5 MB at most (1.4 MB "
                             "on 2026-10-03; an Electron app's is about 100 MB)")
        with open(dmg + ".sha256") as saved:
            self.assertEqual(saved.read(), f"{sha256(dmg)}  PR-Watch-v1.0.0.dmg\n")
        self.assertEqual(self.built.strip().splitlines()[-1], sha256(dmg), "the last line is the SHA-256")
        disk = os.path.join(self.box.tmp, "disk")
        os.makedirs(disk)
        run("hdiutil", "attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", disk, dmg, check=True)
        try:
            self.assertEqual(sorted(os.listdir(disk)), ["Applications", NAME])
            self.assertEqual(os.readlink(os.path.join(disk, "Applications")), "/Applications")
        finally:
            run("hdiutil", "detach", "-force", disk)
        os.rmdir(disk)

    def test_the_dashboard_runs_from_inside_the_app(self):
        """The server of the bundle, as the app starts it: the setup page first (no config yet), settings and
        state in Application Support, the menu bar's count from the watcher's last check (less the PRs a live
        "reviewing" lock on its cards holds), nothing written into the app."""
        before = files_in(self.app)
        os.remove(self.config)
        self.env = dict(self.env, PYTHONDONTWRITEBYTECODE="")   # the code itself keeps Python from writing there
        server = os.path.join(self.app, PART, "dashboard")
        proc, base, token = self.box.start_server(env=self.env, repo=os.path.dirname(server))
        client = Client(base, token)
        code, state = client.call("/api/setup/state")
        self.assertEqual((code, state["configPath"], state["stateDir"], state["app"], state["configured"]),
                         (200, self.config, os.path.join(self.support, "state"), True, False))
        self.assertEqual(client.call("/api/summary")[1]["configured"], False)
        self.box.stop(proc)
        self.configure()
        cycle = self.py("pr-watchd.py")
        self.assertEqual(cycle.returncode, 0, cycle.stderr)
        with open(os.path.join(self.support, "state", "health.json")) as saved:
            waiting = {(name, number) for name, entry in json.load(saved)["repos"].items() for number in entry["waiting"]}
        self.assertGreater(len(waiting), 0)
        _, base, token = self.box.start_server(env=self.env, repo=os.path.dirname(server))
        with open(os.path.join(self.support, "state", "dashboard-cards.json")) as saved:   # the check's cards it draws
            locked = {(name, pr["number"]) for name, cards in json.load(saved)["repos"].items() for pr in cards["prs"]
                      if pr.get("liveLock")}
        self.assertIn(("api", 214), waiting & locked, "the fixture's reviewing lock on a PR the check found waiting")
        client = Client(base, token)
        code, summary = client.call("/api/summary")
        self.assertEqual((code, summary), (200, {"configured": True, "off": False, "paused": False, "manual": False,
                                                 "since": None, "checking": False, "critical": False,
                                                 "yourTurn": len(waiting - locked), "needsYou": 0,
                                                 "running": [], "update": None, "interval": 60,
                                                 "presets": PRESETS}))
        self.assertEqual(client.call("/api/status")[1]["update"]["version"], "v1.0.0")
        self.assertEqual(files_in(self.app), before, "nothing is written into the app (no __pycache__)")

    def test_an_update_swaps_the_app(self):
        self.listing()
        before = self.py("update.py", "check")
        info = json.loads(before.stdout)
        self.assertEqual((info["app"], info["version"], info["newVersion"], info["behind"], info["ref"]),
                         (True, "v1.0.0", "v1.1.0", 1, UPSTREAM), before.stderr)
        self.assertEqual([part["title"] for part in info["changes"][0]["parts"]], ["A test change"])
        applied = self.py("update.py", "apply")
        result = json.loads(applied.stdout)
        self.assertEqual((applied.returncode, result["from"], result["to"], result["updated"]),
                         (0, "v1.0.0", "v1.1.0", True), applied.stdout + applied.stderr)
        self.assertEqual(result["steps"][:2], ["downloaded, SHA-256 and signature checked", "PR Watch.app swapped"])
        self.assertEqual(self.version(), "v1.1.0")
        with open(os.path.join(self.support, "state", "update.json")) as saved:   # its files compared before the swap
            self.assertEqual(json.load(saved)["touches"], {"release": "v1.1.0", "groups": ["app"]},
                             "the same code, a new version: it installs also while reviews run")
        self.assertEqual(run("codesign", "--verify", "--deep", "--strict", self.app).returncode, 0)
        self.assertEqual(os.listdir(self.apps), [NAME], "no half-swapped app left")
        self.assertEqual([name for name in os.listdir(os.path.join(self.support, "state")) if name.startswith(".update-")],
                         [], "no download left")
        self.assertNotIn(self.box.home, run("hdiutil", "info").stdout, "the DMG is detached")
        self.assertIn("pr-watch updated v1.0.0 -> v1.1.0 (app)",
                      self.box.read("Library", "Application Support", "PR Watch", "state", "actions.log"))
        after = json.loads(self.py("update.py", "status").stdout)
        self.assertEqual((after["version"], after["behind"], after["current"]["title"]), ("v1.1.0", 0, "v1.1.0"))

    def test_the_watcher_and_the_skills_follow_the_swap(self):
        """The new app's code redoes what install.sh did from the old one: the watcher reloaded (its template
        changed), the new skill installed; an edit made in an installed skill stays."""
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        installed = self.box.run([os.path.join(self.app, PART, "install.sh"), "--skills", "--no-wait"],
                                 env=dict(self.env, **quiet))
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        copies = os.path.join(self.support, "state", "skills")
        with open(os.path.join(self.box.home, ".claude", "skills", "pr-review", "SKILL.md"), "a") as out:
            out.write("\nmy edit\n")
        self.listing(dmg=self.grown)
        applied = self.py("update.py", "apply", env=quiet)
        steps = json.loads(applied.stdout)["steps"]
        self.assertEqual(steps[2:], ["watcher reloaded", "skill new-skill installed"], applied.stdout + applied.stderr)
        link = os.path.join(self.box.home, ".claude", "skills", "new-skill")
        self.assertEqual(os.readlink(link), os.path.join(copies, "new-skill"))
        self.assertTrue(os.path.isfile(os.path.join(link, "SKILL.md")))
        with open(os.path.join(copies, "pr-review", "SKILL.md")) as source:
            self.assertTrue(source.read().endswith("\nmy edit\n"), "the edit stays")
        with open(os.path.join(copies, ".pr-watch")) as source:
            self.assertEqual(source.read(), os.path.join(self.app, PART) + "\n")
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist")) as plist:
            self.assertIn("<!-- v1.1.0 -->", plist.read())

    def test_a_skill_linked_into_the_app_is_copied_out_with_its_edits(self):
        """An older install linked the skills into the app, so an edit landed inside it: the update copies the
        skill out of the app it replaces (its skills.sha256 says what it shipped), with the edit and a file added,
        into the state folder, and links it there. The new app stays as it shipped; nothing to warn about."""
        skill = os.path.join(self.app, PART, "skills", "jira-ticket")
        with open(os.path.join(self.app, PART, "skills.sha256")) as source:
            self.assertIn("  skills/jira-ticket/SKILL.md\n", source.read())
        link = os.path.join(self.box.home, ".claude", "skills", "jira-ticket")
        if os.path.lexists(link):                        # the setup installed a copy: the older layout instead
            os.remove(link)
        os.makedirs(os.path.dirname(link), exist_ok=True)
        os.symlink(skill, link)
        with open(os.path.join(link, "SKILL.md"), "a") as out:
            out.write("\nmy edit\n")
        with open(os.path.join(link, "notes.md"), "w") as out:
            out.write("my notes\n")
        self.listing()
        applied = self.py("update.py", "apply", env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        steps = json.loads(applied.stdout)["steps"]
        self.assertIn("skill jira-ticket: copied out of pr-watch, your edits kept (2 files)", steps,
                      applied.stdout + applied.stderr)
        copy = os.path.join(self.support, "state", "skills", "jira-ticket")
        self.assertEqual(os.readlink(link), copy)
        with open(os.path.join(copy, "SKILL.md")) as source:
            self.assertTrue(source.read().endswith("\nmy edit\n"))
        self.assertTrue(os.path.isfile(os.path.join(copy, "notes.md")))
        self.assertTrue(os.access(os.path.join(copy, "config.sh"), os.X_OK))
        self.assertFalse(os.path.exists(os.path.join(skill, "notes.md")), "the new app is as it shipped")
        self.assertFalse(os.path.exists(os.path.join(self.support, "state", "skill-edits")))
        self.assertEqual([m for m in self.errors() if "skill" in m.lower()], [])
        self.assertEqual(self.box.notifications(), [])
        tickets = self.box.run([os.path.join(link, "config.sh"), "state_dir"], env=self.env)
        self.assertEqual(tickets.stdout.strip(), os.path.join(self.support, "state"), "its helper finds pr-watch")

    def test_a_release_is_an_update_once_its_dmg_is_attached(self):
        """bin/release.sh and the workflow attach the DMG after the release exists: until both files are there it
        is no update. A DMG that does not match (yet) is tried again 30 min later, with no notification."""
        self.configure(auto_update=True)
        listing = self.listing()
        with open(listing) as source:
            entries = json.load(source)
        assets = entries[0]["assets"]

        def attach(*files):
            entries[0]["assets"] = list(files)
            with open(listing, "w") as out:
                json.dump(entries, out)
        state = os.path.join(self.support, "state", "update.json")
        for files in ([], assets[:1]):
            attach(*files)
            info = json.loads(self.py("update.py", "check").stdout)
            self.assertEqual((info["behind"], info["newVersion"]), (0, None), files)
            self.assertEqual(json.loads(self.py("update.py", "auto").stdout)["message"], "up to date")
        wrong = os.path.join(self.box.tmp, "wrong.sha256")
        with open(wrong, "w") as out:
            out.write("0" * 64 + "  PR-Watch-v1.1.0.dmg\n")
        attach(assets[0], dict(assets[1], path=wrong))     # the workflow's DMG, the old .sha256 still there
        self.assertEqual(json.loads(self.py("update.py", "check").stdout)["behind"], 1)
        tried = json.loads(self.py("update.py", "auto").stdout)
        self.assertEqual(tried, {"action": "deferred", "message": "Update not installed yet: the DMG of v1.1.0 does not "
                                                                  "match its SHA-256; nothing was changed; trying again "
                                                                  "in 30 min"})
        self.assertEqual(json.loads(self.py("update.py", "auto").stdout),
                         {"action": "deferred", "message": "v1.1.0 is tried again 30 min after the last try"})
        attach(*assets)
        with open(state) as source:
            saved = json.load(source)
        wait = saved["autoWait"]
        self.assertEqual((wait["release"], wait["why"]), ("v1.1.0", "the DMG of v1.1.0 does not match its SHA-256; "
                                                                    "nothing was changed"))
        stamp = "%Y-%m-%dT%H:%M:%SZ"
        self.assertEqual(datetime.strptime(wait["next"], stamp) - datetime.strptime(wait["at"], stamp),
                         timedelta(minutes=30), "the Update button says it: next try in 30 min")
        self.assertNotIn("autoTried", saved)
        saved["autoRetry"]["at"] = "2020-01-01T00:00:00Z"   # 30 min later
        with open(state, "w") as out:
            json.dump(saved, out)
        record = self.errors()["Update to v1.1.0 not installed: the DMG of v1.1.0 does not match its SHA-256; nothing "
                               "was changed"]
        self.assertEqual((record["severity"], record.get("notice")), ("error", None),
                         "in the Errors panel, not announced: it is tried again by itself")
        self.assertEqual(self.box.notifications(), [])
        self.assertEqual(json.loads(self.py("update.py", "auto").stdout)["action"], "updated")
        self.assertEqual((self.version(), len(self.box.notifications())), ("v1.1.0", 1))

    def test_a_dmg_that_goes_after_the_look_waits_for_the_next_look(self):
        """Item: v1.56.1 was found and announced, then the automatic update skipped it without a word (the workflow
        was replacing its DMG). Now the install's own look sees the DMG gone: no update offered, nothing announced,
        its reason written once; once the DMG is back the next look installs it."""
        self.configure(auto_update=True)
        listing = self.listing()
        with open(listing) as source:
            entries = json.load(source)
        assets = entries[0]["assets"]

        def attach(*files):
            entries[0]["assets"] = list(files)
            with open(listing, "w") as out:
                json.dump(entries, out)
        self.assertEqual(json.loads(self.py("update.py", "check").stdout)["behind"], 1)
        attach()                                           # the workflow takes the DMG off to replace it
        tried = json.loads(self.py("update.py", "auto").stdout)
        self.assertEqual(tried, {"action": "deferred", "message": "v1.1.0: its download is not on the release yet; "
                                                                  "trying again at the next look"})
        self.assertEqual(json.loads(self.py("update.py", "auto").stdout), {"action": "none", "message": "up to date"},
                         "that look is kept: nothing to install until the next look finds it whole")
        status = json.loads(self.py("update.py", "status").stdout)
        self.assertEqual((status["behind"], status["autoWait"], status["autoTried"]), (0, None, None),
                         "no Update button for a release that cannot install")
        actions = self.box.read("Library", "Application Support", "PR Watch", "state", "actions.log").splitlines()
        self.assertEqual([line.split(" ", 1)[1] for line in actions],
                         ["pr-watch auto-update of v1.1.0 not now: its download is not on the release yet"])
        self.assertEqual((self.box.notifications(), self.errors()), ([], {}))
        attach(*assets)
        self.assertEqual(json.loads(self.py("update.py", "check").stdout)["behind"], 1)
        self.assertEqual(json.loads(self.py("update.py", "auto").stdout)["action"], "updated")
        self.assertEqual((self.version(), len(self.box.notifications())), ("v1.1.0", 1))

    def test_a_dmg_that_does_not_match_its_sha256_changes_nothing(self):
        wrong = os.path.join(self.box.tmp, "wrong.sha256")
        with open(wrong, "w") as out:
            out.write("0" * 64 + "  PR-Watch-v1.1.0.dmg\n")
        self.listing(sha=wrong)
        applied = self.py("update.py", "apply")
        self.assertEqual(applied.returncode, 1)
        self.assertIn("the DMG of v1.1.0 does not match its SHA-256; nothing was changed",
                      json.loads(applied.stdout)["message"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))
        record = self.errors()["Update to v1.1.0 not installed: the DMG of v1.1.0 does not match its SHA-256; nothing "
                               "was changed"]
        self.assertEqual((record["source"], record["severity"], record["link"]),
                         ("updates", "error", "https://github.com/acme/pr-watch/releases/tag/v1.1.0"))
        self.assertIn("do not install that DMG by hand", record["fixHint"])

    def test_a_dmg_that_will_not_open_is_the_releases_fault_not_the_disks(self):
        """Its SHA-256 matches, so the download is whole, but hdiutil cannot attach it (failing here as v1.152.2's
        did): the Errors panel says the release's file is broken, never to check the disk space."""
        self.listing()
        applied = self.py("update.py", "apply", env={"FAKE_HDIUTIL_FAIL": "attach: corrupt image"})
        self.assertEqual(applied.returncode, 1)
        why = "the DMG of v1.1.0 will not open (hdiutil: attach failed - corrupt image); nothing was changed"
        self.assertIn(why, json.loads(applied.stdout)["message"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))
        record = self.errors()["Update to v1.1.0 not installed: " + why]
        self.assertEqual((record["severity"], record["detail"]),
                         ("error", "check: hdiutil: attach failed - corrupt image"))
        self.assertIn("do not install that DMG by hand", record["fixHint"])
        self.assertNotIn("disk space", record["fixHint"])

    def test_an_app_whose_signature_is_broken_changes_nothing(self):
        self.listing(dmg=self.broken)
        applied = self.py("update.py", "apply")
        self.assertIn("its signature does not verify", json.loads(applied.stdout)["message"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))
        self.assertNotIn(self.box.home, run("hdiutil", "info").stdout, "the DMG is detached")
        [record] = self.errors().values()
        self.assertEqual((record["source"], record["severity"]), ("updates", "error"))
        self.assertTrue(record["message"].startswith("Update to v1.1.0 not installed: the app in the DMG of v1.1.0: "
                                                     "its signature does not verify"), record["message"])

    def test_a_dmg_whose_app_is_another_release_changes_nothing(self):
        self.listing(dmg=self.v105)                        # listed as v1.1.0, the app in it says v1.0.5
        applied = self.py("update.py", "apply")
        self.assertIn("the app in the DMG of v1.1.0: it is v1.0.5, not v1.1.0; nothing was changed",
                      json.loads(applied.stdout)["message"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))
        self.assertIn("Update to v1.1.0 not installed: the app in the DMG of v1.1.0: it is v1.0.5, not v1.1.0; nothing "
                      "was changed", self.errors())

    def test_an_app_signed_by_another_team_changes_nothing(self):
        """This app has a Developer ID (the fake codesign names its team); the downloaded one has none."""
        teams = os.path.join(self.box.fake, "codesign-teams.json")
        with open(teams, "w") as out:
            json.dump({self.app: "AAAA111111"}, out)
        self.addCleanup(os.remove, teams)
        self.listing()
        applied = self.py("update.py", "apply")
        self.assertIn("it is not signed by this app's team (AAAA111111); nothing was changed",
                      json.loads(applied.stdout)["message"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))

    def test_a_download_that_fails_changes_nothing(self):
        """The DMG is not there (gh, then its address): a warning in the Errors panel (it may work later), and the
        app stays."""
        self.listing(dmg=os.path.join(self.box.tmp, "gone.dmg"))
        applied = self.py("update.py", "apply")
        message = json.loads(applied.stdout)["message"]
        self.assertRegex(message, r"^not updated: .*No such file or directory: '.*/gone\.dmg'")
        [record] = self.errors().values()
        self.assertEqual((record["source"], record["severity"]), ("updates", "warning"))
        self.assertEqual(record["message"], "Update to v1.1.0 not installed: " + message[len("not updated: "):])
        self.assertIn("Check the network", record["fixHint"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))

    def test_an_app_that_cannot_be_swapped_stays_as_it_was(self):
        """This app cannot be moved (here: locked): the new one passes its checks but is not swapped in, and the
        Errors panel says what to check."""
        run("chflags", "uchg", self.app, check=True)
        self.addCleanup(run, "chflags", "nouchg", self.app)
        self.listing()
        applied = self.py("update.py", "apply")
        self.assertEqual(applied.returncode, 1, applied.stdout + applied.stderr)
        self.assertIn("Operation not permitted", json.loads(applied.stdout)["message"])
        [record] = self.errors().values()
        self.assertEqual((record["source"], record["severity"]), ("updates", "error"))
        self.assertIn(f"Check that you can change {self.app}", record["fixHint"])
        self.assertEqual((self.version(), os.listdir(self.apps)), ("v1.0.0", [NAME]))
        self.assertNotIn(self.box.home, run("hdiutil", "info").stdout, "the DMG is detached")

    def test_an_app_is_never_swapped_under_a_running_check(self):
        """A watcher check holds .pr-watchd.lock (bin/core/runlocks.py): the downloaded app waits for its end. One that
        runs on past the wait (here 1 s) leaves this app as it was, with no error record: the update is tried again."""
        self.listing()
        state = os.path.join(self.support, "state")
        os.makedirs(state, exist_ok=True)
        with open(os.path.join(state, ".pr-watchd.lock"), "w") as check:
            fcntl.flock(check, fcntl.LOCK_EX)              # a check runs
            applied = self.py("update.py", "apply", env={"PR_WATCH_SWAP_WAIT": "1"})
        result = json.loads(applied.stdout)
        self.assertEqual((result["ok"], result.get("retry")), (False, True), applied.stdout + applied.stderr)
        self.assertIn("a PR check still ran after", result["message"])
        self.assertEqual((self.version(), os.listdir(self.apps), self.errors()), ("v1.0.0", [NAME], {}))
        self.assertEqual([name for name in os.listdir(state) if name.startswith(".update-")], [], "no download left")
        self.assertNotIn(self.box.home, run("hdiutil", "info").stdout, "the DMG is detached")

    def test_update_in_the_dashboard_swaps_the_app_and_restarts_on_it(self):
        """The menu bar offers the release a look found; Update (POST /api/update) swaps the app, and the server
        of the new app takes over the same address."""
        self.configure(update_check_interval=0)            # no look when the server starts: the one below
        self.listing()
        self.py("update.py", "check")
        proc, client = self.server()
        self.assertEqual(client.call("/api/summary")[1]["update"], "v1.1.0")
        code, answer = client.call("/api/update", {})
        self.assertEqual((code, answer["from"], answer["to"], answer["restarting"]), (200, "v1.0.0", "v1.1.0", True),
                         answer)
        self.assertEqual(self.version(), "v1.1.0")
        _, update = self.came_back(proc, client)
        self.assertEqual((update["version"], update["behind"]), ("v1.1.0", 0))

    def test_an_update_from_outside_restarts_the_running_dashboard(self):
        """The watcher's automatic update swaps the app while its dashboard runs: the menu bar's next /api/summary
        (at an event, or every 30 s while the stream is down) makes the old server hand over to the new app's."""
        self.configure(update_check_interval=0)
        self.listing()
        proc, client = self.server()
        applied = self.py("update.py", "apply")
        self.assertEqual(applied.returncode, 0, applied.stdout + applied.stderr)
        self.assertEqual(client.call("/api/summary")[0], 200)
        _, update = self.came_back(proc, client)
        self.assertEqual(update["version"], "v1.1.0")

    def test_the_automatic_update_says_what_changed(self):
        """Its one notification names the first change of the new release, from the new app's CHANGELOG.md."""
        self.configure(auto_update=True)
        self.listing()
        self.py("update.py", "check")
        done = self.py("update.py", "auto")
        text = "PR watch updated to v1.1.0: A thing for the test."
        self.assertEqual(json.loads(done.stdout), {"action": "updated", "message": text}, done.stderr)
        self.assertEqual([note[note.index("-message") + 1] for note in self.box.notifications()], [text])

    def test_without_a_gh_login_github_com_still_answers(self):
        """No gh login: the releases and the files come from their addresses (here file://)."""
        listing = self.listing()
        with open(listing) as source:
            entries = json.load(source)
        for entry in entries:
            for asset in entry["assets"]:
                asset["browser_download_url"] = "file://" + asset.pop("path")
        with open(listing, "w") as out:
            json.dump(entries, out)
        self.box.hosts(lambda hosts: hosts["github.com"].update(state="logged-out"))
        applied = self.py("update.py", "apply", env={"PR_WATCH_RELEASES_API": "file://" + listing})
        self.assertEqual(json.loads(applied.stdout)["to"], "v1.1.0", applied.stdout + applied.stderr)
        self.assertEqual(self.version(), "v1.1.0")


class Unbuilt(unittest.TestCase, App):
    """pr-watch in a bundle with a script as the app: it records how it is called, and exits with the code in
    <home>/app-exit (0 when the file is missing)."""

    def setUp(self):
        self.start()
        self.addCleanup(self.box.close)
        inside = os.path.join(self.app, PART)
        for name in RUNTIME:
            source = os.path.join(REPO, name)
            if os.path.isdir(source):
                shutil.copytree(source, os.path.join(inside, name), ignore=shutil.ignore_patterns("__pycache__"))
            else:
                os.makedirs(inside, exist_ok=True)
                shutil.copy2(source, os.path.join(inside, name))
        with open(os.path.join(inside, "VERSION"), "w") as out:
            out.write("v1.0.0\n")
        with open(os.path.join(inside, "UPSTREAM"), "w") as out:
            out.write("github.example.com/acme/pr-watch\n")      # an Enterprise host: no answer without a login
        binary = os.path.join(self.app, "Contents", "MacOS", "PR Watch")
        os.makedirs(os.path.dirname(binary))
        with open(binary, "w") as out:
            out.write(f'#!/bin/sh\n/usr/bin/python3 -c \'import json, sys; print(json.dumps(sys.argv[1:]))\' "$@" '
                      f'>> {self.box.home}/app.log\nexit $(cat {self.box.home}/app-exit 2>/dev/null || echo 0)\n')
        os.chmod(binary, 0o755)
        self.configure()

    def test_nothing_it_runs_writes_into_the_app(self):
        """Item: macOS said "PR Watch was prevented from modifying apps on your Mac" (and the same for tmux): Python
        saved __pycache__ next to the scripts inside the app when the watcher or a background review ran them.
        Every script sets it itself, whatever the environment and the python3 (Apple's keeps its cache in
        ~/Library/Caches, a Homebrew one next to the code: the probe runs as the latter, with nothing set)."""
        inside = os.path.join(self.app, PART)
        env = dict(self.env, PYTHONDONTWRITEBYTECODE="", PR_WATCH_CONFIG=self.config)
        probe = ("import os, runpy, sys; sys.pycache_prefix = None; sys.dont_write_bytecode = False; "
                 "name, sys.argv = sys.argv[1], sys.argv[2:]; sys.path[0] = os.path.dirname(sys.argv[0]); "
                 "runpy.run_path(sys.argv[0], run_name=name)")               # as `python3 <script>` starts it

        def run(name, script, *args, **more):
            done = self.box.run(["/usr/bin/python3", "-c", probe, name, script, *args], env=dict(env, **more),
                                cwd=self.box.home)
            self.assertEqual(done.returncode, 0, script + "\n" + done.stdout + done.stderr)
            return done
        scripts = sorted(os.path.join(where, name) for part in ("bin", "dashboard", "skills")
                         for where, _, names in os.walk(os.path.join(inside, part)) for name in names
                         if name.endswith(".py") and "__init__.py" not in names)   # core's and a feature's
                                                                    # modules are imported (prwatch.py's probe), never run
        self.assertIn(os.path.join(inside, "bin", "pr-watchd.py"), scripts)
        for script in scripts:                                # its imports, not its main: nothing else happens
            if os.path.basename(script) != "review-status.py":
                run("probe", script)
        run("__main__", os.path.join(inside, "bin", "review-status.py"), "api", "215", "1",
            os.path.join(self.box.home, "none"), DRY_RUN="1")    # no main of its own: one dry run
        health = self.box.run(["/usr/bin/python3", "-c", probe, "__main__", os.path.join(inside, "bin", "prwatch.py"),
                               "health"], env=env, cwd=self.box.home)   # imports setup, background and update
        self.assertIn("gh", health.stdout + health.stderr)
        self.assertEqual([where for where, folders, _ in os.walk(self.app) if "__pycache__" in folders], [])

    def test_a_read_only_app_is_never_written(self):
        """Item (again, 2026-10-01, no update running, a My PRs private review open): every entry point runs from
        an app whose files are read-only, from inside it as the app starts its dashboard: the watcher's check with
        a background and a private review, the dashboard's pages and controls, health, the update check and its
        quick look, the support bundle. None of them changes the app, and none meets a refused write. The cause it
        was: pr-watch's sessions ran on the default tmux server, started from inside the app, so the maintainer's
        own tmux sessions on it were PR Watch's in macOS's eyes; its tmux calls now go to its own server."""
        inside = os.path.join(self.app, PART)
        state = os.path.join(self.support, "state")
        shutil.copytree(self.box.state, state, dirs_exist_ok=True)   # the seeded state: api #215 is new since then
        self.box.background_on()
        self.configure()
        for where, _, names in os.walk(self.app):
            for name in names + [""]:
                os.chmod(os.path.join(where, name), os.stat(os.path.join(where, name)).st_mode & ~0o222)
        self.addCleanup(lambda: run("chmod", "-R", "u+w", self.app))  # the sandbox can go
        env = dict(self.env, PYTHONDONTWRITEBYTECODE="", PR_WATCH_NOW="2026-09-25T10:00:00Z", PR_WATCH_BEAT="3600")
        before, said = tree(self.app), []

        def py(script, *args):
            done = self.box.run(["/usr/bin/python3", os.path.join(inside, "bin", script), *args], env=env, cwd=inside)
            said.append(f"{script} {' '.join(args)}: {done.returncode}\n{done.stdout}{done.stderr}")
            return done

        def ended(name):
            try:
                with open(os.path.join(state, "background", "sessions.json")) as source:
                    return json.load(source).get(name, {}).get("passEndedAt")
            except (OSError, ValueError):
                return None
        self.assertEqual(py("pr-watchd.py").returncode, 0, said[-1])
        self.assertTrue(self.box.wait_for(lambda: ended("pr-watch-api-215"), timeout=20, step=0.1), said[-1])
        proc, base, token = self.box.start_server(env=env, repo=inside)   # its cwd: inside the app, as the app starts it
        client = Client(base, token)
        for page in ("/", "/panel", "/setup", "/api/status", "/api/summary", "/api/config",
                     "/api/refs", "/api/errors", "/api/presets", "/api/health", "/api/logs?name=events",
                     "/api/logs?name=errors",
                     "/api/activity", "/api/phone", "/api/setup/state"):
            said.append(f"{page}: {client.call(page)[0]}")
        for body in ({"action": "review-mine", "repo": "api", "pr": 199}, {"action": "support-bundle"},
                     {"action": "run"}):
            said.append(f"{body}: {client.call('/api/action', body)}")
        said.append(f"update check: {client.call('/api/update/check', {})}")
        self.assertEqual(py("pr-watchd.py").returncode, 0, said[-1])   # the private review starts at this check
        self.assertTrue(self.box.wait_for(lambda: ended("pr-watch-api-199"), timeout=20, step=0.1), "\n".join(said))
        self.box.stop(proc)
        for args in (("prwatch.py", "health"), ("update.py", "check"), ("update.py", "quick-check"),
                     ("update.py", "status"), ("setup.py", "check", "--json")):
            py(*args)
        self.assertEqual(tree(self.app), before, "nothing is written into the app")
        calls = [entry for entry in self.box.lines("tmux.log") if entry["args"] != ["-V"]]   # -V starts no server
        self.assertEqual({entry["server"] for entry in calls if entry["args"][0] != "has-session"}, {"pr-watch"})
        self.assertEqual({os.path.realpath(entry["cwd"]) for entry in calls}, {os.path.realpath(self.box.home)})
        logs = said + [json.dumps(entry) for entry in self.box.lines("claude.log")]
        for name in ("errors.log", "actions.log", "dashboard.log", "pr-watchd.out"):
            if os.path.exists(os.path.join(state, name)):
                with open(os.path.join(state, name)) as source:
                    logs.append(source.read())
        refused = [line for line in "\n".join(logs).splitlines() if any(
            word in line for word in ("Permission denied", "Read-only file system", "PermissionError", "not permitted"))]
        self.assertEqual(refused, [])

    def test_the_app_installs_the_watcher_from_inside_itself(self):
        installed = self.box.run([os.path.join(self.app, PART, "install.sh"), "--no-wait"],
                                 env=dict(self.env, FAKE_LAUNCHCTL_NO_RUN="1"))
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        self.assertIn("Done. The dashboard is in the app.", installed.stdout)
        self.assertNotIn("Desktop app", installed.stdout)
        self.assertFalse(os.path.exists(os.path.join(self.box.home, "Desktop")), "no Desktop app for the app")
        plist = os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist")
        with open(plist, "rb") as source:
            job = plistlib.load(source)
        self.assertEqual(job["ProgramArguments"][0:2] + job["ProgramArguments"][3:],   # a guard: its scripts gone, it says so once
                         ["/bin/sh", "-c", os.path.join(self.support, "state"), os.path.join(self.app, PART, "bin", "pr-watchd.py")])
        self.assertEqual(job["EnvironmentVariables"]["PR_WATCH_CONFIG"], self.config)
        self.assertEqual(job["StandardOutPath"], os.path.join(self.support, "state", "pr-watchd.out"))
        # the session hook of an app install: its paths have spaces, and the command still runs
        hooked = self.py("setup.py", "hook")
        self.assertEqual(hooked.returncode, 0, hooked.stdout + hooked.stderr)
        with open(os.path.join(self.box.home, ".claude", "settings.json")) as source:
            command = json.load(source)["hooks"]["SessionStart"][0]["hooks"][0]["command"]
        self.assertIn("'" + os.path.join(self.app, PART, "bin", "session-start.sh") + "'", command)
        self.configure(session_list=True)
        clone = os.path.join(self.box.home, "code", "api")         # the hook speaks only in a clone of a watched repo
        self.box.git(self.box.home, "init", "-q", clone)
        self.box.git(clone, "remote", "add", "origin", "git@github.com:acme/api.git")
        quiet = self.box.run(["/bin/bash", "-c", command], env={"PR_WATCH_CONFIG": ""}, stdin="{}", cwd=self.box.home)
        self.assertEqual((quiet.returncode, quiet.stdout), (0, ""), "no cwd given, and this folder is no clone: nothing")
        started = self.box.run(["/bin/bash", "-c", command], env={"PR_WATCH_CONFIG": ""},
                               stdin=json.dumps({"session_id": "s1", "cwd": clone}))
        self.assertIn(f"runs as LaunchAgent test.pr-watch.{self.box.id} over the repos in {self.config}.", started.stdout)
        self.assertIn(os.path.join(self.app, PART, "bin").replace(" ", "\\ ") + "/watch-prs.py claim", started.stdout)

    def test_a_background_review_runs_from_inside_the_app(self):
        """The app's paths have spaces (the scripts in the bundle, the state in Application Support): the session
        runs in its clone there, and the commands its prompt gives (start-pass, claim, mark, release) run as given."""
        state = os.path.join(self.support, "state")
        self.box.background_on()                          # before the copy: your own api #199 counts as seen there too
        shutil.copytree(self.box.state, state, dirs_exist_ok=True)   # the seeded state: api #215 is new since then
        self.configure()
        cycle = self.py("pr-watchd.py", env={"PR_WATCH_NOW": "2026-09-25T10:00:00Z", "PR_WATCH_BEAT": "3600"})
        self.assertEqual(cycle.returncode, 0, cycle.stderr)
        sessions = os.path.join(state, "background", "sessions.json")

        def pass_over():
            with open(sessions) as source:
                return json.load(source)["pr-watch-api-215"].get("passEndedAt")
        self.assertTrue(self.box.wait_for(pass_over, timeout=20, step=0.1), self.box.lines("claude.log"))
        [start] = [args for args in self.box.tmux() if args[0] == "new-session" and "pr-watch-api-215" in args]
        self.assertEqual(start[start.index("-c") + 1], os.path.join(state, "checkouts", "api"))
        [run] = [entry for entry in self.box.lines("claude.log") if "args" in entry]
        session = run["args"][run["args"].index("--session-id") + 1]   # its scripts through its own link (jobfiles)
        watch = os.path.join(state, "jobs", session, os.path.basename(self.app), PART, "bin", "watch-prs.py")
        self.assertEqual(os.path.realpath(watch), os.path.realpath(os.path.join(self.app, PART, "bin", "watch-prs.py")))
        self.assertEqual((run["cwd"], run["env"]["PR_WATCH_CONFIG"]), (os.path.join(state, "checkouts", "api"), self.config))
        self.assertIn(f"Start the pass in one call: {shlex.quote(watch)} start-pass api 215 ", run["args"][0])
        self.assertIn(f"Bash({shlex.quote(watch)} *)", permrules.launched(run["args"])["allow"])

        def steps():                                      # the release is logged once its command has returned
            return [(entry["step"], entry["rc"]) for entry in self.box.lines("claude.log") if "step" in entry]
        self.box.wait_for(lambda: len(steps()) >= 6, step=0.1)
        self.assertEqual(steps(), [("head", 0), ("claim", 0), ("lock", 0), ("dismiss", 0), ("mark", 0), ("release", 0)])
        with open(os.path.join(state, "actions.log")) as log:
            self.assertIn("api PR 215: background review started (tmux pr-watch-api-215)", log.read())

    def test_notifications_come_from_the_app(self):
        env = {"PR_WATCH_NO_SYSTEM_NOTIFIER": ""}
        sent = self.py("prwatch.py", "notify", "api #209: reply from james", "https://github.com/acme/api/pull/209",
                       "api#209", "review: auto", env=env)
        self.assertEqual(sent.returncode, 0, sent.stderr)
        with open(os.path.join(self.box.home, "app.log")) as log:
            self.assertEqual(json.loads(log.read()), ["--notify", "--title", "Test PR watch", "--message",
                                                      "api #209: reply from james", "--subtitle", "review: auto",
                                                      "--url", "https://github.com/acme/api/pull/209",
                                                      "--group", "api#209"])
        self.assertEqual(self.box.notifications(), [])
        with open(os.path.join(self.box.home, "app-exit"), "w") as out:
            out.write("2")                                 # macOS has not asked yet: the old way
        tested = self.py("prwatch.py", "notify-test", env=env)
        self.assertEqual(tested.stdout.strip(), "test notification sent (terminal-notifier)")
        self.assertEqual(len(self.box.notifications()), 1)
        with open(os.path.join(self.box.home, "app-exit"), "w") as out:
            out.write("3")                                 # turned off for PR Watch: no other sender shows it
        tested = self.py("prwatch.py", "notify-test", env=env)
        self.assertEqual(tested.stdout.strip(), "no test notification: notifications for PR Watch are off: turn them "
                                                "on in System Settings → Notifications → PR Watch")
        self.assertEqual(len(self.box.notifications()), 1)

    def test_an_enterprise_update_without_a_gh_login_says_where_to_log_in(self):
        why = "gh is not logged in to github.example.com, where the app's updates are: press Log in next to it on " \
              "the setup page"
        self.assertEqual(json.loads(self.py("update.py", "check").stdout)["error"], why)
        status = json.loads(self.py("update.py", "status").stdout)
        self.assertEqual((status["error"], status["version"], status["app"]), (why, "v1.0.0", True))
        checks = json.loads(self.py("setup.py", "check", "--json").stdout)
        login = [entry for entry in checks if entry["key"] == "login:github.example.com"]
        self.assertEqual([(entry["state"], entry["action"]) for entry in login], [("missing", "login:github.example.com")])
        # nothing sends you to the app's copy of install.sh; the app's notifications open the PR by themselves
        self.assertNotIn("notifier", {entry["key"] for entry in checks})
        extras = {(entry["fix"], entry["action"]) for entry in checks
                  if entry["key"] == "jira" or entry["key"].startswith("skill:")}
        self.assertEqual(extras, {("the Extras step of the setup", "setup")})
        _, base, token = self.box.start_server(env=self.env, repo=os.path.join(self.app, PART))
        code, answer = Client(base, token).call("/api/update", {})
        self.assertEqual((code, answer["message"]), (409, f"could not fetch the update: {why}"))


    def test_the_quick_look_finds_a_new_release_on_an_enterprise_host(self):
        """The watcher's quick look every 5 min: one request for the release list with the last answer's ETag. The
        first one (no ETag yet) and a changed list run the full look; an unchanged one is a 304 and nothing more."""
        self.box.hosts(lambda hosts: hosts.update({"github.example.com": {"login": "someone", "state": "ok"}}))

        def release(tag):
            return {"tag_name": tag, "published_at": "2026-09-30T08:00:00Z", "body": NOTES,
                    "assets": [{"name": "PR-Watch.dmg", "path": "/nowhere"},
                               {"name": "PR-Watch.dmg.sha256", "path": "/nowhere"}]}

        def quick():
            looked = self.py("update.py", "quick-check")
            self.assertEqual(looked.returncode, 0, looked.stderr)
            return json.loads(looked.stdout)

        self.releases(release("v1.0.0"))
        self.assertEqual((quick()["version"], quick()), ("v1.0.0", None), "the first one looks; the next is a 304")
        self.releases(release("v1.1.0"), release("v1.0.0"))
        found = quick()
        self.assertEqual((found["newVersion"], found["behind"]), ("v1.1.0", 1))
        asked = [call for call in self.box.calls() if "releases" in " ".join(call["args"])]
        self.assertEqual({call["host"] for call in asked}, {"github.example.com"})
        self.assertEqual([(call["args"][1], any(arg.startswith("If-None-Match: W/") for arg in call["args"]))
                          for call in asked],
                         [("-i", False), ("repos/acme/pr-watch/releases?per_page=30", False), ("-i", True),
                          ("-i", True), ("repos/acme/pr-watch/releases?per_page=30", True)],
                         "a full look (the plain list, asked with its own last ETag) only after a changed answer")

    def test_without_a_gh_login_the_quick_look_reads_github_com_s_address(self):
        """github.com answers without a login: the quick look reads the address (here a file://, whose hash is its
        ETag) when gh cannot."""
        with open(os.path.join(self.app, PART, "UPSTREAM"), "w") as out:
            out.write(UPSTREAM + "\n")
        self.box.hosts(lambda hosts: hosts["github.com"].update(state="logged-out"))

        def release(tag):
            return {"tag_name": tag, "published_at": "2026-09-30T08:00:00Z", "body": NOTES,
                    "assets": [{"name": "PR-Watch.dmg"}, {"name": "PR-Watch.dmg.sha256"}]}

        def quick():
            looked = self.py("update.py", "quick-check", env={"PR_WATCH_RELEASES_API": "file://" + listing})
            self.assertEqual(looked.returncode, 0, looked.stderr)
            return json.loads(looked.stdout)

        listing = self.releases(release("v1.0.0"))
        self.assertEqual((quick()["version"], quick()), ("v1.0.0", None), "the first one looks; then unchanged")
        self.releases(release("v1.1.0"), release("v1.0.0"))
        self.assertEqual(quick()["newVersion"], "v1.1.0")

    def test_uninstall_in_the_app_leaves_the_desktop_app_of_a_checkout(self):
        desktop = os.path.join(self.box.home, "Desktop", "Test PR watch.app")
        os.makedirs(desktop)
        removed = self.box.run([os.path.join(self.app, PART, "uninstall.sh")], env=self.env)
        self.assertEqual(removed.returncode, 0, removed.stdout + removed.stderr)
        self.assertIn("Removed the LaunchAgent, the skill links and the session hook.", removed.stdout)
        self.assertIn("To remove the app itself (and its Open at Login), drag it from Applications to the Trash.", removed.stdout)
        self.assertTrue(os.path.isdir(desktop))

    def test_a_running_checkout_is_imported_and_its_watcher_moves_to_the_app(self):
        """The app's first setup next to a checkout that runs: Import takes its config.json and keeps its state
        folder (review marks, logs, your own team presets); the app's dashboard stays its own in that shared folder,
        and draws the cards the checkout's check read there, as the checkout's dashboard does; the setup's Install
        moves the watcher to the app, and the checkout's dashboard then says where it runs."""
        os.remove(self.config)
        self.box.edit_config(lambda c: c.pop("state_dir", None))   # the checkout's default: ~/.pr-watch
        shared = os.path.join(self.box.home, ".pr-watch")
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        installed = self.box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        _, base, token = self.box.start_server(env=dict(self.env, **quiet), repo=os.path.join(self.app, PART))
        app = Client(base, token)
        state = app.call("/api/setup/state")[1]
        self.assertEqual((state["configured"], state["importFrom"]["where"], state["importFrom"]["config"]),
                         (False, REPO, self.box.config))
        os.makedirs(shared, exist_ok=True)                 # the checkout's own team presets, in its state folder
        with open(os.path.join(shared, "presets.json"), "w") as out:
            json.dump({"presets": [{"title": "My team", "host": "github.com", "repos": [
                {"repo": "acme/web", "name": "web", "blocker": True, "auto_review": True}]}]}, out)

        def mine():
            answer = app.call("/api/presets")[1]
            return [preset["title"] for preset in answer["presets"] if not preset["builtIn"]], answer["local"]["path"]
        self.assertEqual(mine()[0], [])
        code, answer = app.call("/api/setup/import", {})
        self.assertEqual((code, answer["message"]), (200, f"imported the settings of {REPO}"), answer)
        self.assertEqual(mine(), (["My team"], os.path.join(shared, "presets.json")))
        self.assertEqual([item["text"] for item in app.call("/api/activity?kind=config")[1]["items"]],
                         [f"Settings imported from {REPO}"], "in the Activity panel")
        with open(self.config) as source:
            imported = source.read()
        self.assertEqual(json.loads(imported)["state_dir"], shared)
        code, answer = app.call("/api/setup/import", {})    # set up now: a second import replaces nothing
        self.assertEqual((code, answer["message"]),
                         (400, "nothing to import: this copy has its settings, or no other copy runs"))
        with open(self.config) as source:
            self.assertEqual(source.read(), imported)
        state = app.call("/api/setup/state")[1]
        self.assertEqual((state["configured"], state["importFrom"], state["stateDir"], state["watcherElsewhere"]["where"]),
                         (True, None, shared, REPO))
        [watcher] = [entry for entry in state["checks"] if entry["key"] == "watcher"]
        self.assertEqual((watcher["text"], watcher["action"]),
                         (f"watcher runs {REPO}, not this copy (test.pr-watch.{self.box.id})", "install"))

        def health(api):                                   # the Errors panel's Health line of the watcher
            [line] = [line for line in api.call("/api/health")[1]["checks"] if line["id"] == "watcher"]
            return line["level"], line["text"]
        self.assertEqual(health(app), ("amber", f"runs {REPO}, with its settings, not this copy"))
        _, base, other = self.box.start_server(env=quiet)  # the checkout's dashboard: its own, not the app's
        self.assertNotEqual(other, token)
        drawn = [api.call("/api/status")[1]["fetchedAt"] for api in (app, Client(base, other))]
        self.assertTrue(drawn[0] and drawn[0] == drawn[1], f"one read, the checkout's check's, drawn by both: {drawn}")
        left = f"watcher runs {REPO}: left there; Run it from here moves it"   # only Install moves it
        code, answer = app.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, f"checking every 5 min saved here; {left}"))
        self.assertEqual(json.loads(self.py("update.py", "reapply-app", self.app).stdout)["steps"],
                         [left, "skills unchanged"])
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"), "rb") as source:
            self.assertEqual(plistlib.load(source)["ProgramArguments"][-1], os.path.join(REPO, "bin", "pr-watchd.py"))
        moved = self.box.run([os.path.join(self.app, PART, "install.sh"), "--no-wait"], env=dict(self.env, **quiet))
        self.assertEqual(moved.returncode, 0, moved.stdout + moved.stderr)
        self.assertIn(f"the watcher runs {REPO} now: this install moves it here", moved.stdout)
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"), "rb") as source:
            job = plistlib.load(source)
        self.assertEqual((job["ProgramArguments"][-1], job["EnvironmentVariables"]["PR_WATCH_CONFIG"]),
                         (os.path.join(self.app, PART, "bin", "pr-watchd.py"), self.config))
        self.assertIsNone(app.call("/api/setup/state")[1]["watcherElsewhere"])
        self.assertEqual(Client(base, other).call("/api/status")[1]["watcher"]["elsewhere"]["where"], self.app)
        self.assertEqual(health(Client(base, other)), ("amber", f"runs {self.app}, with its settings, not this copy"))
        self.assertFalse(health(app)[1].startswith("runs "), "the app's own now")


    def test_an_import_that_fails_changes_nothing_and_says_what_to_do(self):
        """The checkout's config.json does not parse: nothing is imported, and the Errors panel says what to do. A
        copy that stopped since the page offered it is a warning there."""
        os.remove(self.config)
        quiet = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
        installed = self.box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        with open(self.box.config, "w") as out:
            out.write("{ not json")
        _, base, token = self.box.start_server(env=dict(self.env, **quiet), repo=os.path.join(self.app, PART))
        app = Client(base, token)
        code, answer = app.call("/api/setup/import", {})
        self.assertEqual(code, 400, answer)
        self.assertTrue(answer["message"].startswith(f"not imported: {self.box.config} could not be read ("), answer)
        self.assertFalse(os.path.exists(self.config))
        [record] = [record for record in self.errors().values() if record["source"] == "setup"]
        self.assertEqual(record["severity"], "error")
        self.assertTrue(record["message"].startswith(f"Import failed: {self.box.config} could not be read: "))
        self.assertIn(f"Save ⚙ Settings once in the dashboard of {REPO}", record["fixHint"])
        os.remove(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"))
        code, answer = app.call("/api/setup/import", {})
        self.assertEqual((code, answer["message"]),
                         (400, "nothing to import: this copy has its settings, or no other copy runs"))
        stopped = self.errors()["Import found no other copy of PR watch that runs"]
        self.assertEqual((stopped["source"], stopped["severity"]), ("setup", "warning"))
        self.assertIn("Press Check again", stopped["fixHint"])


class Workflow(unittest.TestCase):
    def test_each_release_tag_builds_and_attaches_the_dmg(self):
        """.github/workflows/release-dmg.yml, read as YAML (Ruby's parser, which macOS has; else its text)."""
        path = os.path.join(REPO, ".github", "workflows", "release-dmg.yml")
        with open(path) as source:
            text = source.read()
        ruby = shutil.which("ruby", path="/usr/bin")
        if ruby:
            read = run(ruby, "-ryaml", "-rjson", "-e", "puts JSON.generate(YAML.load_file(ARGV[0]))", path)
            self.assertEqual(read.returncode, 0, read.stderr)
            flow = json.loads(read.stdout)
            self.assertEqual(flow["true"], {"push": {"tags": ["v*"]}}, "YAML 1.1 reads the key on as true")
            job = flow["jobs"]["dmg"]
            self.assertEqual(job["runs-on"], "${{ vars.MACOS_RUNNER || 'macos-latest' }}")
            runs = "\n".join(step.get("run", "") for step in job["steps"])
            signing = next(step for step in job["steps"] if step.get("name") == "Signing key")
            self.assertEqual(signing["if"], "env.SIGNED == 'true'", "signed only when the secrets are there")
        else:
            runs = text
        for command in ("tests/run.sh", 'bin/build-app.sh --version "$TAG" --out dist', 'rustup" target add',
                        '"dist/prw-$TAG" "dist/prw-$TAG.sha256"',
                        'gh release delete-asset "$TAG" "$name" --yes',
                        'gh release upload "$TAG" "dist/PR-Watch-$TAG.dmg" "dist/PR-Watch-$TAG.dmg.sha256"'):
            self.assertIn(command, runs)
        for secret in ("MACOS_CERTIFICATE", "MACOS_SIGN_IDENTITY", "NOTARY_APPLE_ID", "NOTARY_PASSWORD", "NOTARY_TEAM_ID"):
            self.assertIn(f"secrets.{secret}", text)


if __name__ == "__main__":
    unittest.main()
