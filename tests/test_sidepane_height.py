"""The side pane (ui/sidechat/, ui/ticketside/) never makes the page taller than its list: the pane's height comes from
the room under the header, not from the scroll position. A short list, the pane open: the page is as tall as the window,
before and after a scroll attempt. My PRs' chat, My tickets' side column and its New ticket chat. Skipped without Chrome."""
import os
import sys
import threading
import http.server
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import browser  # noqa: E402
from core import files  # noqa: E402
from sandbox import Sandbox  # noqa: E402
from test_jira import StandIn  # noqa: E402
from test_mytickets import ANSWERS, READY  # noqa: E402

HEIGHT = "document.documentElement.scrollHeight"
SCROLLED = f"window.scrollTo(0, 5000); new Promise(r => setTimeout(() => r({HEIGHT}), 300))"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class SidePaneHeight(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.jira = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
        threading.Thread(target=cls.jira.serve_forever, daemon=True).start()
        cls.addClassCleanup(cls.jira.server_close)
        cls.addClassCleanup(cls.jira.shutdown)
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        assert cls.box.install().returncode == 0
        cls.box.edit_config(lambda config: config.update(jira_site=f"http://127.0.0.1:{cls.jira.server_address[1]}"))
        files.write_text(os.path.join(cls.box.home, ".config", "jira", "credentials"), "JIRA_EMAIL=me@acme.com\nJIRA_TOKEN=tok\n")
        StandIn.answers, StandIn.heard = dict(ANSWERS), []
        _, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/?t={token}"
        Sandbox.settled(base, token)

    def setUp(self):
        self.page = browser.Browser(self.box)
        self.addCleanup(self.page.close)
        self.page.open(self.url + "#my-tickets")
        self.page.wait(READY)

    def assert_fits(self):
        page = self.page
        window = page.js("window.innerHeight")
        self.assertEqual(page.js(HEIGHT), window, "the page is the window's height, pane open")
        self.assertEqual(page.js(SCROLLED), window, "and a scroll attempt does not lengthen it")

    def test_the_ticket_side_column_ends_28px_above_the_window_at_every_scroll(self):
        page = self.page
        page.wait("document.getElementById('ticketSide') && !document.getElementById('ticketSide').hidden")
        page.js("var s = document.createElement('div'); s.style.height = '2500px'; document.querySelector('.grid > .prsbox').appendChild(s); window.dispatchEvent(new Event('resize')); 1")
        height = page.js(HEIGHT)
        for where in ("0", "(document.documentElement.scrollHeight - innerHeight) / 2", "document.documentElement.scrollHeight"):
            gap = page.js(f"window.scrollTo(0, {where}); new Promise(r => setTimeout(() => r(innerHeight - document.getElementById('ticketSide').getBoundingClientRect().bottom), 300))")
            self.assertAlmostEqual(gap, 28, delta=1, msg=f"the column ends 28 px above the window's bottom at scroll {where}")
            self.assertEqual(page.js(HEIGHT), height, "the page does not grow while scrolling")

    def test_my_prs_chat_pane_on_a_short_list(self):
        page = self.page
        page.click('[data-tab="all"]')
        page.js("document.getElementById('prs').innerHTML = ''; sideChat.open('API-7'); 1")
        page.wait("!document.getElementById('sideChat').hidden")
        self.assert_fits()

    def test_the_ticket_side_column(self):
        self.page.wait("document.getElementById('ticketSide') && !document.getElementById('ticketSide').hidden")
        self.assert_fits()

    def test_the_new_ticket_chat(self):
        page = self.page
        page.click(".band.tickets > h2 button")
        page.wait("document.getElementById('ticketSide').classList.contains('asking')")
        self.assert_fits()


if __name__ == "__main__":
    unittest.main()
