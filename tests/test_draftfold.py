"""A question on My tickets that names a draft shows the draft's text in a fold under it, with Copy (ui/draftfold/, in a
ticket's card: ui/ticketcard/), in headless Chrome on the gallery's page: closed at first; open, the text as written
and Copy, "Copied" for 2 s; a gone file says so; the question names it by its file name. And the answer a send did not
deliver stays in the card's box after a reload (the server's q.unsent). The server's side: bin/tickets/tests/
test_drafts.py. Skipped without Google Chrome."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

TEXT = "Hi,\n\nWe added the **chart values** under `helm/`.\n\n- replicas: 2"
CARD = "document.querySelector('#asked .tkcard')"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class DraftFold(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/gallery?t={token}&only=mytickets"
        Sandbox.settled(base, token)

    def card(self, question, width=1240):
        """The gallery's page with one ticket card whose question is `question`; the server's draft read stubbed:
        jira-comment-API-9.md has TEXT, any other is gone."""
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof ticketCard !== 'undefined' && typeof draftFold !== 'undefined'")
        page.js("window.asked = []; window.copied = null;"
                f" api.get = (path, params) => (asked.push([path, params]), Promise.resolve(params.name"
                f" === 'jira-comment-API-9.md' ? {{ok: true, name: params.name, text: {TEXT!r}}}"
                " : {ok: false, message: 'Draft not found: ' + params.name}));"
                " Object.defineProperty(navigator, 'clipboard', {value: {writeText: t => (copied = t, Promise.resolve())}});"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'asked'}),"
                " document.body.firstChild);"
                " ticketCard.draw(frame, {c: Object.assign({}, ticketCard.samples.asks, {questions: [Object.assign("
                f" {{key: 'API-9', answer: null}}, {question})]}}), r: {{key: 'API-9'}}}}); 0")
        page.wait(f"!!{CARD}")
        return page

    def test_a_question_naming_a_draft_shows_its_text_in_a_fold_with_copy(self):
        page = self.card("{text: 'I wrote jira-comment-API-9.md for the other team: post it?',"
                         " drafts: [{key: 'API-9', name: 'jira-comment-API-9.md'}]}")
        fold = f"{CARD}.querySelector('.dfold')"
        page.wait(f"!!{fold} && !!{fold}.querySelector('.dftext')")
        self.assertEqual(page.js(f"[{fold}.open, {fold}.querySelector('summary').textContent,"
                                 f" asked.filter(a => a[0] === '/api/tickets/draft'), {CARD}.querySelector('.tq').textContent]"),
                         [False, "Draft · jira-comment-API-9.md",
                          [["/api/tickets/draft", {"key": "API-9", "name": "jira-comment-API-9.md"}]],
                          "I wrote jira-comment-API-9.md for the other team: post it?"],
                         "closed at first, read when the card draws, under the question that names it by its name")
        page.js(f"{fold}.querySelector('summary').click(); 0")
        self.assertEqual(page.js(f"[{fold}.open, {fold}.querySelector('.dftext').textContent,"
                                 f" getComputedStyle({fold}.querySelector('.dftext')).whiteSpace]"),
                         [True, TEXT, "pre-wrap"], "the text as written, wrapped")
        page.js(f"{fold}.querySelector('.dffoot button').click(); 0")
        page.wait(f"{fold}.querySelector('.dffoot button').textContent === 'Copied'")
        self.assertEqual(page.js("copied"), TEXT, "the whole text")
        page.wait(f"{fold}.querySelector('.dffoot button').textContent === 'Copy'", timeout=5)
        self.assertEqual(page.errors(), [])

    def test_a_gone_draft_says_so(self):
        page = self.card("{text: 'Post jira-comment-API-2.md?', drafts: [{key: 'API-9', name: 'jira-comment-API-2.md'}]}")
        page.wait(f"!!{CARD}.querySelector('.dfgone')")
        self.assertEqual(page.js(f"{CARD}.querySelector('.dfgone').textContent"),
                         "Draft not found: jira-comment-API-2.md")

    def test_on_a_phone_the_fold_is_full_width(self):
        page = self.card("{text: 'Post it?', drafts: [{key: 'API-9', name: 'jira-comment-API-9.md'}]}", width=390)
        page.js(f"{CARD}.querySelector('.dfold summary').click(); 0")
        page.wait(f"!!{CARD}.querySelector('.dftext')")
        widths = page.js(f"[{CARD}.querySelector('.dfbody').getBoundingClientRect().width,"
                         f" {CARD}.querySelector('.tqone').getBoundingClientRect().width,"
                         " document.documentElement.scrollWidth <= innerWidth]")
        self.assertAlmostEqual(widths[0], widths[1], delta=1)
        self.assertTrue(widths[2], "no page scroll")

    def test_an_answer_that_did_not_arrive_is_back_in_the_box_after_a_reload(self):
        page = self.card("{text: 'Which helm charts?', unsent: 'Ours only'}")
        page.wait(f"!!{CARD}.querySelector('.abox textarea')")
        self.assertEqual(page.js(f"{CARD}.querySelector('.abox textarea').value"), "Ours only")


if __name__ == "__main__":
    unittest.main()
