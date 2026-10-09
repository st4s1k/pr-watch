"""The pulse page in headless Chrome (the dashboard at #pulse, dashboard/ui/pulse/): it shows instead of the dashboard,
with no button; "‹ Dashboard" at its top left brings the dashboard back; a new line of pulse.log shows without a
reload; a click on a line opens its card in the dashboard's own window; a word of the top line lists its moves; on the
phone the parts stack in one column; the header links to it; only the dashboard on the Mac keeps a visit, never the
pulse page or the window it opens. Its words come from bin/pulse/tests/test_pageview.py's checks. Skipped without
Google Chrome."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

READY = "!!document.querySelector('#pulsePage .ps-live')"   # its first read with the words is drawn
ROWS = "[...document.querySelectorAll('#pulsePage [data-part=today] .ps-ev')].map(row => row.textContent)"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class PulsePage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        cls.url = f"{base}/?t={token}"
        Sandbox.settled(base, token)

    def setUp(self):                                      # each test starts with no log and no visit
        for name in ("pulse.log", os.path.join("pulse", "visit.json")):
            path = os.path.join(self.box.state, name)
            if os.path.exists(path):
                os.remove(path)

    def page(self, address, width=1240, ready=READY, before=None):
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(address, before=before)
        page.wait(ready)
        return page

    def logged(self, page, *moves):
        """Lines at the end of pulse.log, as the watcher's check writes them, stamped with the server's now."""
        now = page.js("state.now")
        with open(os.path.join(self.box.state, "pulse.log"), "a", encoding="utf-8") as log:
            for move in moves:
                log.write(json.dumps(dict({"at": now, "who": None, "mine": False}, **move), sort_keys=True) + "\n")

    def visit(self):
        path = os.path.join(self.box.state, "pulse", "visit.json")
        return os.path.exists(path)

    def test_it_shows_instead_of_the_dashboard_with_its_parts_and_no_button(self):
        page = self.page(self.url + "#pulse")
        self.assertEqual(page.js("getComputedStyle(document.getElementById('page')).display"), "none")
        self.assertEqual(page.js("document.querySelector('#pulsePage .ps-top h2').textContent"), "Pulse")
        self.assertEqual(page.js("[...document.querySelectorAll('#pulsePage [data-part=repos] .ps-repo .nm')].map(e => e.textContent)"),
                         ["api", "web"])
        self.assertTrue(page.js("document.querySelector('#pulsePage .ps-since b').textContent.startsWith('Since ')"))
        self.assertTrue(page.js("document.querySelector('#pulsePage .ps-live').textContent.startsWith('live · ')"))
        self.assertEqual(page.js("document.querySelectorAll('#pulsePage button').length"), 0)

    def test_dashboard_at_its_top_left_brings_the_dashboard_back(self):
        """On 2026-10-09 the Mac app opened Pulse in its own window and the page had no way back. "‹ Dashboard" now
        starts its top line, before the title, blue as the header's links; a click leaves #pulse, the dashboard shows
        again on the tab you had (not All, as a hashchange to no hash would), and that is a visit."""
        page = self.page(self.url + "#pulse", before="localStorage.setItem('prwatch.tab', 'api')")
        top = page.js("[...document.querySelector('#pulsePage .ps-top').children].map(e => [e.tagName, e.textContent])")
        self.assertEqual(top[:2], [["A", "‹ Dashboard"], ["H2", "Pulse"]])
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#pulsePage .ps-back')).color"),
                         page.js("getComputedStyle(document.getElementById('pulseLink')).color"))
        page.click("#pulsePage .ps-back")
        page.wait("location.hash === '' && getComputedStyle(document.getElementById('page')).display !== 'none'")
        self.assertFalse(page.js("location.href.includes('#')"))
        self.assertEqual(page.js("tab"), "api")
        self.assertTrue(page.js("document.getElementById('pulsePage').hidden"))
        self.assertFalse(page.js("document.body.classList.contains('pulse-on')"))
        self.box.wait_for(self.visit)

    def test_a_new_log_line_shows_without_a_reload(self):
        page = self.page(self.url + "#pulse")
        page.js("window.notReloaded = true")
        self.logged(page, {"repo": "api", "pr": 209, "kind": "approved", "who": "octo-reviewer"})
        page.wait(ROWS + ".some(text => text.includes('api #209 approved') && text.includes('by you'))",
                  timeout=15)                              # the stream's event, not the page's read each minute
        page.wait("[...document.querySelectorAll('#pulsePage [data-word]')].some(a => a.textContent === '1 approved')")
        self.assertTrue(page.js("window.notReloaded === true"))

    def test_a_click_on_a_line_opens_its_card_in_the_dashboards_window(self):
        page = self.page(self.url + "#pulse")
        self.logged(page, {"repo": "api", "pr": 209, "kind": "pushed", "who": "james"})
        page.wait(ROWS + ".length > 0")
        page.js("window.opened = []; window.open = (...args) => { opened.push(args); return null; }; 0")
        page.click("#pulsePage [data-part=today] [data-link='api#209']")
        page.click("#pulsePage [data-part=repos] [data-link='web']")
        opened = page.js("opened")
        self.assertTrue(opened[0][0].endswith("#api/209"), opened)
        self.assertTrue(opened[1][0].endswith("#web"), opened)
        self.assertEqual({args[1] for args in opened}, {"pr-watch-dashboard"})   # one window, the same each time
        self.assertEqual(page.js("location.hash"), "#pulse")                    # the pulse page stays

    def test_a_word_of_the_top_line_lists_its_moves(self):
        page = self.page(self.url + "#pulse")
        self.logged(page, {"repo": "api", "pr": 209, "kind": "merged", "who": "sam-merger"},   # no card's author: the login
                    {"repo": "web", "pr": 80, "kind": "pushed", "who": "james"})
        page.wait("!!document.querySelector('#pulsePage [data-word=merged]')")
        self.assertFalse(page.js("!!document.querySelector('#pulsePage .ps-list')"))
        page.click("#pulsePage [data-word=merged]")
        self.assertEqual(page.js("[...document.querySelectorAll('#pulsePage .ps-list .ps-et')].map(e => e.textContent)"),
                         ["api #209 merged by sam-merger"])
        page.click("#pulsePage [data-word=merged]")                                # again: it folds
        self.assertFalse(page.js("!!document.querySelector('#pulsePage .ps-list')"))

    def test_on_the_phone_the_parts_stack_in_one_column(self):
        page = self.page(self.url + "#pulse", width=390)
        today, repos, waiting = page.js("['today', 'repos', 'waiting'].map(part => (r => [r.left, r.top, r.bottom])("
                                        "document.querySelector(`#pulsePage [data-part=${part}]`).getBoundingClientRect()))")
        self.assertEqual(today[0], repos[0])
        self.assertEqual(repos[0], waiting[0])
        self.assertGreaterEqual(repos[1], today[2])
        self.assertGreaterEqual(waiting[1], repos[2])
        self.assertFalse(page.js("document.documentElement.scrollWidth > document.documentElement.clientWidth"))

    def test_the_dashboards_header_links_to_it_in_a_new_window(self):
        page = self.page(self.url, ready="!!document.getElementById('pulseLink')")
        link = page.js("(a => [a.getAttribute('href'), a.target, a.closest('header') !== null])(document.getElementById('pulseLink'))")
        self.assertTrue(link[0].endswith("#pulse"), link)
        self.assertIn("t=", link[0])
        self.assertEqual(link[1:], ["_blank", True])

    def test_only_the_dashboard_on_the_mac_keeps_a_visit(self):
        self.page(self.url + "#pulse")
        self.page(self.url + "#api/209", ready="typeof state !== 'undefined' && !!state",
                  before="window.name = 'pr-watch-dashboard'")   # the window the pulse page opens for its cards
        self.assertFalse(self.visit())
        page = self.page(self.url, ready="typeof state !== 'undefined' && !!state")
        self.box.wait_for(self.visit)
        page.js("location.hash = '#pulse'")                # the same page goes to the pulse and back: back is a visit
        page.wait(READY)
        os.remove(os.path.join(self.box.state, "pulse", "visit.json"))
        page.js("location.hash = ''")
        self.box.wait_for(self.visit)
        self.assertEqual(page.js("document.body.classList.contains('pulse-on')"), False)


if __name__ == "__main__":
    unittest.main()
