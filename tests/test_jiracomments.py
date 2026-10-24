"""The "Jira comments" part of a story's opened card on My tickets (ui/jiracomments/, in a ticket's card:
ui/ticketcard/), in headless Chrome on the gallery's page: after Flow, closed at first, its title "Jira comments ·
N"; open, a row per comment (time, key, edit time, first line) newest first, each with ↗ to the comment in a new tab;
none says so; a failed read says why; past 12 rows it scrolls and still shows every row; on a phone the time and key
are one line and the text is under it. The server's side: bin/tickets/tests/test_jiracomments.py. Skipped without
Google Chrome."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

CARD = "document.querySelector('#asked .tkcard')"
PART = f"{CARD}.querySelector('.jcpart')"
SITE = "https://acme.atlassian.net"


def one(key, id, at, line, edited=""):
    return {"key": key, "id": id, "at": at, "edited": edited, "line": line, "text": line + "\nand more",
            "url": f"{SITE}/browse/{key}?focusedCommentId={id}"}


ROWS = [one("ABC-2", "20", "16 Oct 17:20", "@ana the chart part is in", "edited 17:31"),
        one("ABC-1", "10", "16 Oct 09:00", "Plan posted for the story")]


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class JiraComments(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/gallery?t={token}&only=mytickets"
        Sandbox.settled(base, token)

    def card(self, answer, width=1240):
        """The gallery's page with one ticket card whose Jira comments read is stubbed to `answer`."""
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof ticketCard !== 'undefined' && typeof jiraComments !== 'undefined'")
        page.js("window.asked = [];"
                f" api.get = (path, params) => (asked.push([path, params]), Promise.resolve({json.dumps(answer)}));"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'asked', className: 'band tickets'}),"
                " document.body.firstChild);"
                " ticketCard.draw(frame, {c: ticketCard.samples.building, r: {key: 'ABC-1'}, stamp: 'a'}); 0")
        page.wait(f"!!{PART}")
        return page

    def test_the_part_is_closed_with_its_count_after_flow(self):
        page = self.card({"ok": True, "rows": ROWS})
        page.wait(f"{PART}.querySelector('summary').textContent === 'Jira comments · 2'")
        self.assertEqual(page.js(f"[{PART}.open, asked, [...{CARD}.children].slice(-3).map(el => el.className),"
                                 f" {PART}.previousElementSibling.textContent.startsWith('Flow')]"),
                         [False, [["/api/tickets/comments", {"key": "ABC-1"}]], ["tpart", "tpart jcpart", "tbtns"], True],
                         "closed, read for the card's key, between Flow and the buttons")
        self.assertEqual(page.errors(), [])

    def test_rows_newest_first_with_an_edit_time_and_a_link_in_a_new_tab(self):
        page = self.card({"ok": True, "rows": ROWS})
        page.wait(f"!!{PART}.querySelector('.jcrow')")
        page.js(f"{PART}.querySelector('summary').click(); 0")
        self.assertEqual(page.js(f"[...{PART}.querySelectorAll('.jcrow')].map(row => [row.querySelector('.jcmeta').textContent,"
                                 " row.querySelector('.jcline').textContent, row.querySelector('.jcline').title,"
                                 " row.querySelector('.jcgo').getAttribute('href'), row.querySelector('.jcgo').target,"
                                 " row.querySelector('.jcgo').textContent])"),
                         [["16 Oct 17:20 · ABC-2 · edited 17:31", "@ana the chart part is in",
                           "@ana the chart part is in\nand more", f"{SITE}/browse/ABC-2?focusedCommentId=20", "_blank", "↗"],
                          ["16 Oct 09:00 · ABC-1", "Plan posted for the story", "Plan posted for the story\nand more",
                           f"{SITE}/browse/ABC-1?focusedCommentId=10", "_blank", "↗"]])

    def test_none_says_so(self):
        page = self.card({"ok": True, "rows": []})
        page.wait(f"{PART}.querySelector('summary').textContent === 'Jira comments · 0'")
        self.assertEqual(page.js(f"{PART}.querySelector('.jcbody').textContent"), "No comments posted yet.")

    def test_a_failed_read_says_why(self):
        page = self.card({"ok": False, "message": "Can't read Jira comments: HTTP 500"})
        page.wait(f"!!{PART}.querySelector('.jcfail')")
        self.assertEqual(page.js(f"[{PART}.querySelector('.jcfail').textContent, {PART}.querySelector('summary').textContent]"),
                         ["Can't read Jira comments: HTTP 500", "Jira comments"])

    def test_the_first_comment_of_an_opened_fold_is_not_faded_at_scroll_top(self):
        page = browser.Browser(self.box, width=1240)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof jiraComments !== 'undefined' && typeof jiraComment !== 'undefined'")
        page.js("const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'fold', className: 'band tickets'}),"
                " document.body.firstChild);"
                f" jiraComments.draw(frame, {{k: 'ABC-1', got: {{ok: true, rows: {json.dumps(ROWS)}.map(r => ({{...r, c: 0}}))}}}}); 0")
        page.wait("!!document.querySelector('#fold .thread')")
        mask = page.js("(t => getComputedStyle(t).maskImage || getComputedStyle(t).webkitMaskImage || 'none')(document.querySelector('#fold .thread'))")
        self.assertIn(mask, ("none", ""), "no fade while nothing has scrolled under it")

    def test_past_12_rows_it_scrolls_and_shows_every_row(self):
        page = self.card({"ok": True, "rows": [one("ABC-1", str(n), f"16 Oct 10:{n:02d}", f"comment {n}") for n in range(15)]})
        page.wait(f"{PART}.querySelectorAll('.jcrow').length === 15")
        page.js(f"{PART}.querySelector('summary').click(); 0")
        got = page.js(f"(rows => [rows.scrollHeight > rows.clientHeight + 4, getComputedStyle(rows).overflowY,"
                      f" Math.round(rows.clientHeight / rows.querySelector('.jcrow').getBoundingClientRect().height),"
                      f" rows.querySelectorAll('.jcrow').length])({PART}.querySelector('.jcrows'))")
        self.assertEqual(got, [True, "auto", 12, 15], "scrolls past 12 rows, every row there")

    def test_on_a_phone_time_and_key_on_one_line_the_text_under(self):
        page = self.card({"ok": True, "rows": [one("ABC-2", "20", "16 Oct 17:20", "@ana the chart part is in " * 4)]}, width=390)
        page.wait(f"!!{PART}.querySelector('.jcrow')")
        page.js(f"{PART}.querySelector('summary').click(); 0")
        got = page.js("(row => { const box = name => row.querySelector(name).getBoundingClientRect();"
                      " return [box('.jcmeta').height, box('.jcmeta').bottom, box('.jcline').top,"
                      f" document.documentElement.scrollWidth <= innerWidth]; }})({PART}.querySelector('.jcrow'))")
        height, bottom, top, fits = got
        self.assertLess(height, 24, "time and key on one line")
        self.assertGreaterEqual(top, bottom - 1, "the first line under it")
        self.assertTrue(fits, "no page scroll")


if __name__ == "__main__":
    unittest.main()
