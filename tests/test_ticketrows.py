"""What a click on a My tickets row does (ui/mytickets/), in headless Chrome on the gallery's page: the key, "API-12 ↗",
is the row's one link to Jira; a click elsewhere on a story's row shows or folds its subtasks and opens nothing, Enter
or Space too; a subtask's title is no link and its click does nothing; a row PR Watch's session holds still opens its
card; at 390 px the key shows whole. Skipped without Google Chrome."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

JIRA = "https://jira.example.com/browse/"
ROW = "document.querySelector('#rows .tkrow[data-key=\"{}\"]')"
SHOWN = "[...document.querySelectorAll('#rows .tkrow')].map(r => r.dataset.key)"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class TicketRows(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/gallery?t={token}&only=mytickets"
        Sandbox.settled(base, token)

    def rows(self, width=1240):
        """The gallery's page with a story API-12 (its subtasks API-13 and API-14 showing) and API-20, a row PR Watch's
        session holds; every link's click and window.open kept in `opened`, nothing opened."""
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof myTickets !== 'undefined' && typeof ticketCard !== 'undefined'")
        line = ("(key, title, more) => Object.assign({key, title, url: " + json.dumps(JIRA) + " + key, status: 'To Do',"
                " tone: 'todo', points: '1 pt', priority: '= Medium', ptone: 'medium', hover: 'API-1: Refunds · Story',"
                " now: null, button: null, menu: []}, more)")
        page.js("window.opened = []; window.open = url => (opened.push(url), null);"
                " document.addEventListener('click', e => { const a = e.target.closest('a');"
                " if (a) { opened.push(a.href); e.preventDefault(); } }, true);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'rows'}),"
                " document.body.firstChild);"
                f" const line = {line};"
                " myTickets.draw(frame, {answer: {login: true, note: '', stale: false, refused: false, count: 4,"
                " points: true, flow: {}, groups: [{id: 'open', title: '', note: '', fold: false, rows: ["
                " line('API-12', 'Refunds: Pay back a lost parcel', {open: true, subtasks: ["
                " line('API-13', 'Refunds: Find the lost parcels'), line('API-14', 'Refunds: send the money back')]}),"
                " line('API-20', 'Export: name the file by date', {card: ticketCard.samples.asks})]}]}}); 0")
        page.wait(f"!!{ROW.format('API-20')}")
        return page

    def test_a_click_on_a_storys_title_folds_and_shows_its_subtasks_and_opens_nothing(self):
        page = self.rows()
        self.assertEqual(page.js(SHOWN), ["API-12", "API-13", "API-14", "API-20"])
        title = f"{ROW.format('API-12')}.querySelector('.otitle')"
        self.assertEqual(page.js(f"[{title}.tagName, {title}.title]"), ["SPAN", "API-1: Refunds · Story"],
                         "the title is no link; its hover stays")
        page.js(f"{title}.click(); 0")
        self.assertEqual(page.js(SHOWN), ["API-12", "API-20"], "folded")
        self.assertEqual(page.js(f"{ROW.format('API-12')}.querySelector('.tcar').getAttribute('aria-expanded')"), "false",
                         "the caret follows")
        page.js(f"{ROW.format('API-12')}.querySelector('.tst').click(); 0")
        self.assertEqual(page.js(SHOWN), ["API-12", "API-13", "API-14", "API-20"], "anywhere on the row shows them again")
        enter = "(r => { r.focus(); r.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true})); })"
        self.assertEqual(page.js(f"{ROW.format('API-12')}.tabIndex"), 0)
        page.js(f"{enter}({ROW.format('API-12')}); 0")
        self.assertEqual(page.js(SHOWN), ["API-12", "API-20"], "Enter on the story's row folds it")
        self.assertEqual(page.js("opened"), [], "nothing opened")
        self.assertEqual(page.errors(), [])

    def test_a_click_on_the_key_opens_the_tickets_jira_url_and_nothing_else(self):
        page = self.rows()
        key = f"{ROW.format('API-12')}.querySelector('.tkey')"
        self.assertEqual(page.js(f"[{key}.tagName, {key}.textContent, {key}.target, {key}.rel,"
                                 f" {ROW.format('API-12')}.querySelectorAll('a').length]"),
                         ["A", "API-12 ↗", "_blank", "noopener", 1], "the key is the row's one link")
        page.js(f"{key}.click(); 0")
        self.assertEqual(page.js("opened"), [JIRA + "API-12"])
        self.assertEqual(page.js(SHOWN), ["API-12", "API-13", "API-14", "API-20"], "the key folds nothing")
        self.assertEqual(page.errors(), [])

    def test_a_click_on_a_subtasks_title_opens_nothing(self):
        page = self.rows()
        row = ROW.format("API-13")
        self.assertEqual(page.js(f"[{row}.querySelector('.otitle').tagName, {row}.tabIndex]"), ["SPAN", -1])
        page.js(f"{row}.querySelector('.otitle').click(); 0")
        self.assertEqual([page.js("opened"), page.js(SHOWN)], [[], ["API-12", "API-13", "API-14", "API-20"]])
        page.js(f"{row}.querySelector('.tkey').click(); 0")
        self.assertEqual(page.js("opened"), [JIRA + "API-13"], "its key still opens Jira")
        self.assertEqual(page.errors(), [])

    def test_a_card_row_still_opens_its_card(self):
        page = self.rows()
        page.js(f"{ROW.format('API-20')}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard')")
        self.assertEqual(page.js("[document.querySelector('#rows .tkcard').previousElementSibling.dataset.key, opened]"),
                         ["API-20", []])
        page.js(f"{ROW.format('API-20')}.querySelector('.tkey').click(); 0")
        self.assertEqual(page.js("[document.querySelectorAll('#rows .tkcard').length, opened]"),
                         [1, [JIRA + "API-20"]], "the key opens Jira and leaves the card as it is")
        self.assertEqual(page.errors(), [])

    def test_at_390_px_the_key_link_shows_whole(self):
        page = self.rows(width=390)
        self.assertEqual(page.js(f"(k => [getComputedStyle(k).display !== 'none', k.scrollWidth <= k.clientWidth,"
                                 f" k.textContent])({ROW.format('API-12')}.querySelector('.tkey'))"),
                         [True, True, "API-12 ↗"])
        self.assertEqual(page.js("document.documentElement.scrollWidth - document.documentElement.clientWidth"), 0)


if __name__ == "__main__":
    unittest.main()
