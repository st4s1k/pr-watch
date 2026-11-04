"""The desktop app in a sandbox. Built: bin/build-app.sh with the real swiftc (these tests are skipped without
it), the bundle and its DMG, the dashboard server run from inside the bundle (settings and state in
~/.pr-watch), and the app's update: a release's DMG downloaded through the fake gh (or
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
        self.support = os.path.join(self.box.home, ".pr-watch")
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
            with open(os.path.join(self.support, "errors.log")) as source:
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
        self.assertIn('task.arguments = ["report", "\\(message). \\(hint)", "--detail", detail]', self.method("report"))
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
        logout) runs prw quit before it quits, with its windows and icon gone at once; a running review is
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
                     'task.executableURL = URL(fileURLWithPath: prw)', 'task.arguments = ["quit"]', 'env["PR_WATCH_ANY_CONFIG"] = "1"',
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
        self.assertIn('task.arguments = ["reopen"]', self.method("reopenWatcher"))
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
        # another page of the same server (/settings) is another address too: ⌘1 opens the dashboard from it
        self.assertIn("|| page(here) != page(base)", show)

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
    """One real build of v1.0.0 (this Mac's CPU), installed in the sandbox's Applications: its bundle, its DMG and the
    prw it carries. The app's update is prw's, tested in Rust."""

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
        for path in ("bin/prw", "bin/pr-watch-session", "dashboard/index.html", "skills-prw/pr-review/SKILL.md", "CHANGELOG.md"):
            self.assertTrue(os.path.isfile(os.path.join(inside, path)), path)
        for path in ("bin/prw", "bin/pr-watch-session"):
            self.assertTrue(os.access(os.path.join(inside, path), os.X_OK), path)
        for path in ("config.json", "tests", "app", "docs", ".git", "state", "launchd", "install.sh", "uninstall.sh", "skills"):
            self.assertFalse(os.path.exists(os.path.join(inside, path)), f"{path} is not shipped")
        scripts = [os.path.join(where, name) for where, _, names in os.walk(inside) for name in names if name.endswith((".py", ".sh"))]
        self.assertEqual(scripts, [], "no Python and no shell script in the app: prw is its program")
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
        self.assertLessEqual(os.path.getsize(dmg), 12 * 2 ** 20, "the download stays light: 12 MB at most (1.4 MB on "
                             "2026-10-03, 8.6 MB on 2026-11-01 with prw and the host for both CPUs; an Electron app's is about 100 MB)")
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
