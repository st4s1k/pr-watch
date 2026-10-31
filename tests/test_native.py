"""Feels like a Mac app, not a web page in a window (dashboard/native.js, native.css; app/MainMenu.swift,
FirstPaint.swift). The maintainer: "people often hate on electron apps, this is very much like it, I want to avoid
that hate". A hidden page runs nothing, the app's windows have no web context menu, plain controls have the arrow and
only content selects, the menu bar reaches the page through one table, the window paints in the theme, every control
has a name VoiceOver reads, the budgets hold, and a page opened before the server's first read shows the last cards."""
import json
import os
import re
import subprocess
import sys
import unittest
import urllib.request

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import browser  # noqa: E402
import pages  # noqa: E402
from readonly import ReadOnly  # noqa: E402
from sandbox import Sandbox  # noqa: E402
from test_server import PRESETS  # noqa: E402

APP = "window.webkit = {messageHandlers: {app: {postMessage: m => (window.told = window.told || []).push(m)}}};"
HIDDEN = ("window.hide = false; Object.defineProperty(document, 'hidden', {get: () => window.hide, configurable: true});"
          " window.intervals = new Set(); const setI = setInterval, clearI = clearInterval;"
          " window.setInterval = (f, ms) => { const id = setI(f, ms); intervals.add(id); return id; };"
          " window.clearInterval = id => { intervals.delete(id); clearI(id); };"
          " window.sources = []; const ES = EventSource;"
          " window.EventSource = function (url) { const s = new ES(url); sources.push(s); return s; };")
# a control's name as VoiceOver reads it: its label, its text, its title (enough for what the pages use)
NAMELESS = """[...document.querySelectorAll('button, a[href], input, select, textarea, [role=button], [tabindex="0"]')]
  .filter(el => el.getClientRects().length && !el.closest('[hidden], [inert], .xterm') && el.type !== 'hidden')
  .filter(el => !((el.getAttribute('aria-label') || '').trim()
    || (el.getAttribute('aria-labelledby') || '').split(' ').some(id => id && (document.getElementById(id) || {}).textContent)
    || (el.labels && [...el.labels].some(l => l.textContent.trim())) || el.closest('label')
    || /[A-Za-z0-9]/.test(el.textContent) || (el.title || '').trim() || (el.placeholder || '').trim()))
  .map(el => el.outerHTML.slice(0, 120))"""


class Page(ReadOnly):
    """The dashboard in headless Chrome, as the app's window (a fake window.webkit) or as a browser tab."""

    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        cls.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    def page(self, before="", url=None, ready="document.querySelectorAll('.card').length > 0"):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(url or self.url, before=before or None)
        page.wait(ready)
        return page

    def test_the_app_s_summary_names_the_interval_and_its_presets(self):
        """The PR menu: Manual and every interval of the header's picker, the one in use ticked."""
        summary = json.loads(urllib.request.urlopen(f"{self.base}/api/summary?t={self.token}&app=1",
                                                    timeout=browser.PATIENCE).read())
        self.assertEqual(summary["presets"], PRESETS)
        self.assertIn(summary["interval"], [preset["seconds"] for preset in summary["presets"]])

    def test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again(self):
        """Idle CPU: no stream (so the server reads no GitHub for it) and no timer while the window is hidden."""
        page = self.page(HIDDEN)
        page.wait("sources.some(s => s.readyState === 1) && intervals.size >= 2")
        page.js("window.hide = true; document.dispatchEvent(new Event('visibilitychange'))")
        self.assertEqual(page.js("[sources.every(s => s.readyState === 2), intervals.size]"), [True, 0])
        page.js("window.reads = 0; const f = fetch; window.fetch = (u, o) => (String(u).startsWith('/api/status') && reads++, f(u, o));"
                " window.hide = false; document.dispatchEvent(new Event('visibilitychange'))")
        page.wait("sources.some(s => s.readyState === 1) && intervals.size >= 2 && reads === 1")
        self.assertEqual(page.js("sources.filter(s => s.readyState !== 2).length"), 1, "one stream, not two")

    def test_a_page_loaded_hidden_reads_once_when_it_first_shows(self):
        """The app loads its window's page before the window is on screen; a tab may open in the background."""
        page = self.page(HIDDEN.replace("window.hide = false", "window.hide = true"))
        page.wait("sources.every(s => s.readyState === 2) && intervals.size === 0")
        page.js("window.reads = 0; const f = fetch; window.fetch = (u, o) => (String(u).startsWith('/api/status') && reads++, f(u, o));"
                " window.hide = false; document.dispatchEvent(new Event('visibilitychange'))")
        page.wait("sources.some(s => s.readyState === 1) && intervals.size >= 2 && reads === 1")

    def test_the_sessions_sheet_and_the_tour_run_their_timers_only_while_the_page_shows(self):
        """The Sessions sheet reads every 5 s and the tour follows the cards every 0.4 s: both wait while the window
        is hidden, and what closed meanwhile does not start again when it shows."""
        page = self.page(HIDDEN)
        page.wait("intervals.size >= 2")
        shown = page.js("intervals.size")                 # the page's own: the ages, the safety read, the logs
        hide = "window.hide = %s; document.dispatchEvent(new Event('visibilitychange')); intervals.size"
        page.js("sessionSheet.open()")
        self.assertEqual(page.js("intervals.size"), shown + 1, "the sheet's reads")
        self.assertEqual(page.js(hide % "true"), 0)
        self.assertEqual(page.js(hide % "false"), shown + 1)
        page.js("window.hide = true; document.dispatchEvent(new Event('visibilitychange')); sessionSheet.close()")
        self.assertEqual(page.js(hide % "false"), shown, "closed while hidden: its reads stay stopped")
        page.js("startTour()")
        self.assertEqual(page.js("[tourShown(), intervals.size]"), [True, shown + 1], "the tour follows the cards")
        self.assertEqual(page.js(hide % "true"), 0)
        self.assertEqual(page.js(hide % "false"), shown + 1)
        page.js("endTour()")
        self.assertEqual(page.js("intervals.size"), shown)

    def test_the_logs_sheet_follows_only_while_the_page_shows(self):
        page = self.page(HIDDEN, url=f"{self.base}/?t={self.token}#logs/events",
                         ready="typeof logSheet === 'object' && logSheet.shown() && /3 lines/.test($('eventsFoot').textContent)")
        page.js("window.asked = 0; const get = api.get; api.get = (path, params) => (path === '/api/logs' && asked++, get(path, params)); 0")
        page.wait("asked > 0", timeout=10)                # its new lines, every few seconds
        page.js("window.hide = true; document.dispatchEvent(new Event('visibilitychange')); asked = 0; 0")
        self.assertEqual(page.js("intervals.size"), 0, "no timer while the page is hidden")
        self.assertEqual(page.js("new Promise(done => setTimeout(() => done(asked), 3500))"), 0)

    def test_the_app_has_no_web_context_menu_but_text_and_links_keep_theirs(self):
        menu = "(el => !el.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true})))"
        page = self.page(APP)
        self.assertTrue(page.js(f"{menu}(document.querySelector('.card'))"), "no Reload, no Inspect Element")
        self.assertFalse(page.js(f"{menu}(document.querySelector('.card a[href]'))"), "a link: Copy Link")
        page.js("logSheet.open('events'); 0")
        page.wait("logSheet.shown() && !!$('eventsFilter')")
        self.assertFalse(page.js(f"{menu}($('eventsFilter'))"), "a field: Paste")
        tab = self.page()
        self.assertFalse(tab.js(f"{menu}(document.querySelector('.card'))"), "a browser keeps its own menu")

    def test_plain_controls_have_the_arrow_and_only_content_selects(self):
        page = self.page()
        style = "((sel, prop) => getComputedStyle(document.querySelector(sel))[prop])"
        self.assertEqual([page.js(f"{style}('{sel}', 'cursor')") for sel in ("#runBtn", ".tab", "header h1", ".card")],
                         ["default"] * 4)
        self.assertEqual([page.js(f"{style}('{sel}', 'userSelect')") for sel in ("header h1", "#runBtn", ".card .title")],
                         ["none", "none", "text"])
        page.js("logSheet.open('events'); 0")
        page.wait("logSheet.shown() && !!$('eventsFilter')")
        self.assertEqual(page.js(f"[{style}('#eventsFilter', 'cursor'), {style}('#eventsFilter', 'userSelect')]"), ["text", "text"])

    def test_the_menu_bar_reaches_the_page_through_one_table(self):
        page = self.page(APP)
        page.js("$('checkUpd').onclick = () => window.looked = true")
        self.assertTrue(page.js("prwatchMenu('logs')"))
        self.assertEqual(page.js("[logSheet.shown(), logSheet.tab()]"), [True, "events"], "View > Logs: the Logs sheet")
        self.assertTrue(page.js("prwatchMenu('find') && document.activeElement === $('eventsFilter')"),
                        "Find in the Logs sheet: its Events filter")
        page.js("logSheet.close()")
        self.assertTrue(page.js("prwatchMenu('updates') && window.looked"))
        page.js("window.opened = []; window.openSettings = (...at) => opened.push(at); 0")   # Settings is the server's page now
        self.assertTrue(page.js("prwatchMenu('find')"), "Find on the dashboard: Settings, which has the search")
        self.assertEqual(page.js("opened"), [[]])
        self.assertFalse(page.js("prwatchMenu('reload')"), "nothing to do: the app beeps")

    def test_every_control_has_a_name_voiceover_reads(self):
        page = self.page()
        self.assertEqual(page.js(NAMELESS), [], "the dashboard")
        panel = self.page(url=f"{self.base}/panel?t={self.token}", ready="document.querySelectorAll('.ptile').length > 0")
        self.assertEqual(panel.js(NAMELESS), [], "the menu-bar panel")

    def test_the_first_paint_comes_within_300_ms(self):
        """The window shows its first painted frame 300 ms at most after the click: the best of three loads (a test
        on a busy Mac), from the local server."""
        page = self.page()
        best = 10_000
        for _ in range(3):
            page.open(self.url)
            page.wait("performance.getEntriesByName('first-contentful-paint').length > 0")
            best = min(best, page.js("performance.getEntriesByName('first-contentful-paint')[0].startTime"))
        self.assertLessEqual(best, 300)

    def test_the_server_and_the_page_stay_light(self):
        """Memory: the dashboard server with its page open (measured 2026-10-03: about 18 MB; 2026-10-22: 67 MB, 32 MB
        of it the 760 modules the server imports) and the page's JS."""
        page = self.page()
        resident = int(subprocess.run(["ps", "-o", "rss=", "-p", str(self.proc.pid)], capture_output=True,
                                      text=True).stdout.strip()) // 1024
        self.assertLessEqual(resident, 80, "the server's resident memory, MB")
        heap = page.call("Runtime.getHeapUsage")["usedSize"] / 2 ** 20
        self.assertLessEqual(heap, 20, "the page's JS heap, MB")


class Painted(unittest.TestCase):
    """The app's window as Page draws it, in a sandbox of its own: a change of theme is kept by pr-watch
    (state/ui.json), and a Page test after it would read it."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        installed = self.box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        _, _, _, self.url = self.box.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    page = Page.page

    def test_the_app_window_paints_in_the_page_s_background(self):
        """No white flash: the app keeps the page's background for the next start, also after a change of theme."""
        page = self.page(APP)
        page.wait("(window.told || []).some(m => m.painted)")
        background = page.js("getComputedStyle(document.body).backgroundColor")
        self.assertEqual(page.js("told.filter(m => m.painted).pop().painted"), background)
        page.js("setTheme('ocean')")
        page.wait(f"told.filter(m => m.painted).pop().painted !== {json.dumps(background)}")


class Served(unittest.TestCase):
    """The pages as served (dashboard/pages.py: the dashboard with every component's CSS), read with no browser."""

    def test_the_hand_is_for_links_only(self):
        """A plain control has the arrow, as in a Mac app: no rule of a page or a component sets the hand (a picker
        row of the channel box did)."""
        for name in ("index.html",):
            with self.subTest(page=name):
                served = pages.page(name, {}, "PR Watch")
                self.assertEqual([line.strip() for line in served.splitlines() if re.search(r"cursor\s*:\s*pointer", line)],
                                 [])

    def test_no_page_calls_setinterval_but_through_whileshown(self):
        """A hidden page runs nothing: no page, part or plugin part calls setInterval but native.js' whileShown (the
        second-screen page's repaint every 15 s ran on while the window was hidden, until the page went in v1.154.0)."""
        dashboard, found = os.path.join(REPO, "dashboard"), []
        for folder, subfolders, files in os.walk(dashboard):
            subfolders[:] = [name for name in subfolders if name != "vendor"]   # xterm.js keeps its own
            for name in files:
                path = os.path.join(folder, name)
                if name.endswith((".js", ".html")) and path != os.path.join(dashboard, "native.js"):
                    with open(path, encoding="utf-8") as source:
                        found += [f"{os.path.relpath(path, REPO)}:{number}: {line.strip()}"
                                  for number, line in enumerate(source, 1) if re.search(r"\bsetInterval\(", line)]
        self.assertEqual(found, [])


class Kept(unittest.TestCase):
    """Never an empty page on open: a server answers at once with the cards the last check wrote (bin/cardread.py),
    also from a file a dashboard of before wrote; with none yet, or only for some repos, the others wait for the next
    check."""

    def test_a_new_server_draws_the_cards_the_last_check_wrote_at_once(self):
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        box.read_cards()                                  # the last check
        saved = json.loads(box.state_file("dashboard-cards.json"))
        box.hosts(lambda hosts: [host.update(slow=30) for host in hosts.values() if isinstance(host, dict)])
        calls = len(box.calls())
        first, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"}, cards=False)
        status = json.loads(urllib.request.urlopen(f"{base}/api/status?t={token}", timeout=browser.PATIENCE).read())
        self.assertFalse(status["loading"])
        self.assertEqual([repo["name"] for repo in status["repos"]], list(saved["repos"]))
        self.assertEqual(status["fetchedAt"], saved["fetchedAt"], "data from: the check's time")
        self.assertTrue(any(repo["prs"] for repo in status["repos"]))
        self.assertEqual(box.calls()[calls:], [], "a slow GitHub is never waited for: not read at all")
        box.stop(first)                                   # one dashboard per install
        cards, older = os.path.join(box.state, "dashboard-cards.json"), saved["repos"]   # older: {name: cards}
        for kept, loading in ((older, False), ({"api": older["api"]}, False), (dict(older, web="not a repo"), False),
                              ({}, True)):                # a repo added since, a damaged file, none at all
            with self.subTest(kept=sorted(kept)):
                with open(cards, "w") as out:
                    json.dump(kept, out)
                third, other, key = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"}, cards=False)
                answer = json.loads(urllib.request.urlopen(f"{other}/api/status?t={key}", timeout=browser.PATIENCE).read())
                box.stop(third)
                self.assertEqual(answer["loading"], loading, "no cards yet: they come with the first check")
                self.assertEqual([repo["name"] for repo in answer["repos"] if repo.get("waiting")],
                                 [name for name in ("api", "web") if not isinstance(kept.get(name), dict)])


class App(unittest.TestCase):
    """The app's own side, from its source (test_app typechecks it): the menus a Mac app has, and the window that
    comes up painted."""

    def setUp(self):
        self.swift = "".join(open(os.path.join(REPO, "app", name), encoding="utf-8").read()
                             for name in sorted(os.listdir(os.path.join(REPO, "app"))) if name.endswith(".swift"))

    def test_the_menu_bar_has_the_menus_and_keys_of_a_mac_app(self):
        for title, key in (("Check for Updates…", '""'), ("Settings…", '","'), ("Quit \\(bundleName) (stops watching)", '"q"'),
                           ("Find…", '"f"'), ("Dashboard", '"1"'), ("Logs", '"l"'), ("Errors", '""'),
                           ("Check Now", '"r"'), ("Close", '"w"'), ("About \\(bundleName)", '""')):
            with self.subTest(title=title):
                self.assertRegex(self.swift, re.escape(f'item("{title}", ') + r"[^\n]*" + re.escape(key))
        self.assertIn('submenu("PR", ', self.swift)
        self.assertIn('preset.seconds == 0 ? "Manual" : "\\(preset.text) between checks"', self.swift)
        self.assertNotIn("web.reload()", self.swift, "no Reload: the page reconnects by itself")

    def test_the_window_comes_up_painted_in_the_theme(self):
        self.assertIn('view.setValue(false, forKey: "drawsBackground")', self.swift)
        self.assertIn("paintBackground(of: web, in: window)", self.swift)
        self.assertRegex(self.swift, r"whenPainted \{\s+// no empty window")


if __name__ == "__main__":
    unittest.main()
