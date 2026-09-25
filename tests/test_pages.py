"""The pages themselves: the dashboard and the setup page in headless Chrome (tests/browser.py) against a sandbox
server: the check presets (through the fake launchctl), Buy me a coffee and Recent's pages. Without Google Chrome
these are skipped."""
import json
import os
import plistlib
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402


# ---------- the pages in Chrome ----------

def support_file():
    with open(os.path.join(REPO, "support.json")) as source:
        return json.load(source)


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Pages(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        cls.base, cls.token = base, token
        cls.url = f"{base}/?t={token}"

    def page(self, url=None, before=None, ready="document.querySelectorAll('.card').length > 0", box=None):
        page = browser.Browser(box or self.box)
        self.addCleanup(page.close)
        page.open(url or self.url, before=before)
        page.wait(ready)
        return page

    def plist(self):
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"), "rb") as source:
            return plistlib.load(source)

    def test_check_presets_light_the_interval_and_reload_the_watcher(self):
        page = self.page()
        pressed = page.js("[...document.querySelectorAll('#presets [data-interval]')].map(b => b.textContent + '=' + b.getAttribute('aria-pressed'))")
        self.assertEqual(pressed, ["1m=true", "5m=false", "15m=false", "30m=false", "1h=false"])
        before = len(self.box.launchctl())
        page.click('#presets [data-interval="900"]')
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "checking every 15 min")
        page.wait("document.querySelector('[data-interval=\"900\"]').getAttribute('aria-pressed') === 'true'")
        self.assertEqual(page.js("document.querySelectorAll('#presets .on').length"), 1)
        calls = [call for call in self.box.launchctl()[before:] if call[0] in ("bootout", "bootstrap")]
        self.assertEqual([call[0] for call in calls], ["bootout", "bootstrap"], "reloaded the way a Settings save does")
        self.assertTrue(calls[1][-1].endswith(f"/LaunchAgents/test.pr-watch.{self.box.id}.plist"), calls)
        self.assertEqual(self.plist()["StartInterval"], 900)
        with open(self.box.config) as saved:
            self.assertEqual(json.load(saved)["check_interval"], 900)
        self.assertEqual(page.errors(), [])

    def test_recent_shows_five_a_page_newest_first_and_keeps_the_page(self):
        page = self.page()
        total = page.js("state.timeline.length")
        self.assertGreater(total, 5, "the fixture has more than one page")
        self.assertEqual(page.js("document.querySelectorAll('#timeline .item').length"), 5)
        times = page.js("[...document.querySelectorAll('#timeline [data-at]')].map(e => e.dataset.at)")
        self.assertEqual(times, sorted(times, reverse=True), "newest first")
        self.assertEqual(page.js("[...document.querySelectorAll('#pager .nums button')].map(b => b.textContent)"),
                         [str(n) for n in range(1, (total + 4) // 5 + 1)])
        self.assertTrue(page.js("document.querySelector('#pager [data-page=\"prev\"]').disabled"))
        page.click('#pager [data-page="next"]')
        self.assertEqual(page.js("document.querySelector('#pager [aria-current=\"page\"]').textContent"), "2")
        second = page.js("[...document.querySelectorAll('#timeline [data-at]')].map(e => e.dataset.at)")
        self.assertEqual(len(second), min(5, total - 5))
        self.assertLess(second[0], times[-1])
        page.js("load()")                                 # the 10 s refresh
        self.assertEqual(page.js("document.querySelector('#pager [aria-current=\"page\"]').textContent"), "2")
        self.assertEqual(page.js("[...document.querySelectorAll('#timeline [data-at]')].map(e => e.dataset.at)"), second)
        page.click('[data-tab="web"]')                    # a repo tab filters the same list, from page 1
        texts = page.js("[...document.querySelectorAll('#timeline .what')].map(e => e.textContent)")
        self.assertTrue(texts and all(text.startswith("web") for text in texts), texts)
        webs = page.js("state.timeline.filter(i => i.repo === 'web').length")
        self.assertEqual(len(texts), min(5, webs))
        self.assertEqual(page.js("document.getElementById('pager').hidden"), webs <= 5)
        self.assertEqual(page.errors(), [])

    def test_coffee_shows_the_details_and_copies_the_phone(self):
        support = support_file()
        page = self.page()
        self.assertGreater(page.js("document.getElementById('coffeeBtn').getClientRects().length"), 0, "shown")
        self.assertEqual(page.js("document.getElementById('coffeeBtn').textContent"), support["label"])
        page.js("document.getElementById('coffeeBtn').focus()")
        page.key("Enter", 13)                             # from the keyboard, so the focus can come back to it
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("document.getElementById('dlgTitle').textContent"), support["label"])
        self.assertEqual(page.js("document.getElementById('dlgSub').textContent"), support["note"])
        self.assertEqual(page.js("document.getElementById('coffeePhone').textContent"), support["phone"])
        self.assertIn(support["method"], page.js("document.getElementById('dlgBody').textContent"))
        page.call("Browser.grantPermissions", {"permissions": ["clipboardReadWrite", "clipboardSanitizedWrite"],
                                               "origin": self.base}, browser=True)
        page.click("#coffeeCopy")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "Copied " + support["phone"])
        self.assertEqual(page.js("navigator.clipboard.readText()"), support["phone"])
        page.key("Escape", 27)
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("document.activeElement.id"), "coffeeBtn", "the focus goes back")
        # the setup page's last step has the same line and dialog
        setup = self.page(f"{self.base}/setup?t={self.token}", ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = 4; render()")
        self.assertEqual(setup.js("document.getElementById('coffeeLink').textContent"), support["label"])
        setup.click("#coffeeLink")
        self.assertEqual(setup.wait("document.getElementById('coffeePhone') && document.getElementById('coffeePhone').textContent"),
                         support["phone"])
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_coffee_is_hidden_without_support_json(self):
        box = Sandbox()                                   # its own server: one per sandbox answers
        self.addCleanup(box.close)
        path = os.path.join(box.home, "support.json")
        for content in (None, "", "{}", '{"label": "Buy me a coffee"}'):
            with self.subTest(support=content):
                if content is not None:
                    with open(path, "w") as out:
                        out.write(content)
                proc, base, token = box.start_server(env={"PR_WATCH_SUPPORT": path})
                page = self.page(f"{base}/?t={token}", box=box)
                self.assertEqual(page.js("document.getElementById('coffeeBtn').getClientRects().length"), 0, "not shown")
                self.assertIsNone(page.js("state.support"))
                setup = self.page(f"{base}/setup?t={token}", box=box,
                                  ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
                setup.js("step = 4; render()")
                self.assertFalse(setup.js("!!document.getElementById('coffeeLink')"))
                self.assertEqual(page.errors() + setup.errors(), [])
                page.close(); setup.close()
                box.stop(proc)


if __name__ == "__main__":
    unittest.main()
