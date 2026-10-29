"""The chat part (dashboard/ui/chat/) in headless Chrome, on the gallery's page (?only=chat): each state draws what
its kind says; ⌘Return sends and Return adds a line; a long paste becomes a text row that "Keep it in the message"
undoes; an answer past 12 lines folds; Undo and a card's button reach their handlers; the draft stays; a phone has the
box at the bottom. The cuts and the contrast of every state in every theme are the gallery test's (tests/test_components.py).
The server's side: bin/chat/tests/test_chat.py. Skipped without Google Chrome."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from readonly import ReadOnly  # noqa: E402
from sandbox import Sandbox  # noqa: E402

CHAT = {"id": "ab12cd34", "spec": "demo", "state": "started", "hold": "", "view": "", "buttons": {"plan": ["Build it", "Not now"]}}
# a chat drawn on its own, its handlers kept in window.sent, window.posted and window.carded
DRAW = """window.sent = []; window.posted = []; window.carded = [];
  window.show = (messages, more = {}) => { document.querySelectorAll('#t').forEach(el => el.remove());
    const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 't'}), document.body.firstChild);
    chatPart.draw(frame, Object.assign({data: {chat: %s, messages, live: null, noAnswer: false}, poll: 0, title: 'T',
      read: async () => ({ok: false}), send: async (id, body) => (sent.push(body), {ok: true}),
      call: async (path, body) => (posted.push([path, body]), {ok: true}), onCard: (m, label) => carded.push([m.kind, label])}, more)); };
""" % json.dumps(CHAT)
MESSAGE = "(n, who, kind, text, fields = {}) => ({n, at: '2026-10-20T01:5' + n + ':00Z', who, kind, text, fields})"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class ChatPart(ReadOnly):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        cls.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})

    def page(self, **window):
        page = browser.Browser(self.box, **window)
        self.addCleanup(page.close)
        page.open(f"{self.base}/gallery?t={self.token}&only=chat")
        page.wait("document.querySelectorAll('.gstate').length > 0 && typeof chatPart !== 'undefined'")
        page.js(DRAW + f" window.msg = {MESSAGE}; 0")
        return page

    def state(self, page, name):
        return f"document.querySelector('.gstate[data-state={json.dumps(name)}]')"

    def text(self, page, selector):
        return page.js(f"[...document.querySelectorAll({json.dumps(selector)})].map(e => e.textContent.trim().replace(/\\s+/g, ' '))")

    def test_each_state_draws_what_its_kind_says(self):
        page = self.page()
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate')].map(f => f.dataset.state)"),
                         ["empty", "thread", "working", "working from its log", "working and ticking", "working, no words", "idle after working", "a run", "a long answer", "waits for usage", "not sent", "busy", "no answer", "ended"])
        thread = self.state(page, "thread")
        find = lambda selector: page.js(f"[...{thread}.querySelectorAll({json.dumps(selector)})].map(e => {{ const c = e.cloneNode(true); c.querySelectorAll('.cht-sp').forEach(s => s.remove()); return c.textContent.trim().replace(/\\s+/g, ' '); }})")
        self.assertEqual(find(".cht-time em"), ["Waits for you"], "an ask, the last message, waits for you")
        self.assertEqual(find(".cht-new"), ["New"], "the divider before what came after the last you saw")
        self.assertEqual(find(".cht-chg s"), ["10 tries"])
        self.assertEqual(find(".cht-chg ins"), ["20 tries"])
        self.assertEqual(find(".cht-chg .cht-link"), ["Undo"])
        self.assertEqual(find(".cht-card .cht-acts button"), [], "a card you answered has no buttons")
        self.assertEqual(find(".cht-hov button"), ["Copy", "Quote"] * 2, "on its say and its ask")
        self.assertEqual(find(".cht-src"), ["Read in RetentionJob:88 and ABC-4816"])
        self.assertEqual(page.js(f"{thread}.querySelectorAll('.cht-src a').length"), 1, "only a link that is one is a link")
        self.assertEqual(find(".cht-text strong, .cht-text code"), ["stock_retention_partition", "once"])
        self.assertEqual(find(".cht-text blockquote"), ["50 ms per try, 10 tries"], "a quote of yours")
        self.assertEqual(self.text(page, f".gstate[data-state='waits for usage'] .cht-sys"), ["Waits: week budget · Tue 23:30"])
        self.assertEqual(self.text(page, ".gstate[data-state='not sent'] .cht-sys"), ["Not sent: its session is gone. Start the session and send"])
        self.assertEqual(self.text(page, ".gstate[data-state='busy'] .cht-sys"), ["Claude's servers were busy; not sent. Send again"])
        self.assertEqual(self.text(page, ".gstate[data-state='no answer'] .cht-sys"), ["No answer after 10 minutes."])
        self.assertEqual(page.js("document.querySelectorAll('.gstate[data-state=ended] .cht-in').length"), 0, "an ended chat has no box")
        page.js("show([msg(1, 'session', 'plan', 'The plan', {label: 'Plan ready'})]); 0")
        self.assertEqual(self.text(page, "#t .cht-card .cht-acts button"), ["Build it", "Not now"], "a waiting card has its spec's buttons")
        self.assertEqual(self.text(page, "#t .cht-card .primary"), ["Build it"], "the first one is the main one")
        self.assertEqual(page.errors(), [])

    def test_the_working_line_follows_whether_the_session_is_busy(self):
        page = self.page()
        line = lambda name: page.js(f"(() => {{ const w = {self.state(page, name)}.querySelectorAll('.cht-work'); return [w.length, w.length ? w[0].querySelector('.cht-wl').textContent : null]; }})()")  # noqa: E731
        self.assertEqual(line("working"), [1, "Reading the ticketStop"], "the session's own words win")
        self.assertEqual(line("working from its log"), [1, "Waiting for a helper: reading the Jira setupStop"])
        self.assertRegex(line("working and ticking")[1], r"^Thinking · 2 min \d\d sStop$")
        self.assertEqual(line("working, no words"), [1, "Stop"], "the dots alone")
        self.assertEqual(line("idle after working"), [0, None], "an old working message does not show")

    def test_return_adds_a_line_and_command_return_sends(self):
        page = self.page()
        page.js("show([]); { const box = document.querySelector('#t textarea'); box.focus(); box.value = 'first'; box.dispatchEvent(new Event('input', {bubbles: true})); } 0")
        page.key("Enter", 13)
        self.assertEqual(page.js("[sent.length, document.querySelector('#t textarea').value]"), [0, "first\n"], "Return adds a line")
        page.js("""{ const box = document.querySelector('#t textarea'); box.value = 'first\\nsecond'; box.dispatchEvent(new Event('input', {bubbles: true}));
          box.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', metaKey: true, bubbles: true, cancelable: true})); } 0""")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent[0]"), {"text": "first\nsecond", "texts": [], "files": []})
        page.wait("document.querySelector('#t textarea').value === ''")

    def test_a_long_paste_is_a_text_row_and_keep_it_in_the_message_undoes_it(self):
        page = self.page()
        page.js("""show([]); { const box = document.querySelector('#t textarea'); const data = new DataTransfer(); data.setData('text', 'x'.repeat(600));
          box.dispatchEvent(new ClipboardEvent('paste', {clipboardData: data, bubbles: true, cancelable: true})); } 0""")
        page.wait("!!document.querySelector('#t .cht-row')")
        self.assertEqual(self.text(page, "#t .cht-row .cht-fn, #t .cht-row .cht-fm"), ["Text: pasted text", "600 characters"])
        self.assertEqual(page.js("document.querySelector('#t textarea').value"), "", "it stays out of the message")
        page.js("document.querySelector('#t .cht-send').click(); 0")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("[sent[0].text, sent[0].texts.length, sent[0].texts[0].text.length]"), ["", 1, 600])
        page.js("""show([]); { const box = document.querySelector('#t textarea'); const data = new DataTransfer(); data.setData('text', 'y'.repeat(600));
          box.dispatchEvent(new ClipboardEvent('paste', {clipboardData: data, bubbles: true, cancelable: true})); } 0""")
        page.wait("!!document.querySelector('#t .cht-row')")
        page.js("[...document.querySelectorAll('#t .cht-row button')].find(b => b.textContent === 'Keep it in the message').click(); 0")
        page.wait("document.querySelectorAll('#t .cht-row').length === 0")
        self.assertEqual(page.js("document.querySelector('#t textarea').value.length"), 600)

    def test_attach_text_names_it_and_sends_it_apart_from_the_message(self):
        page = self.page()
        page.js("show([]); 0")
        page.js("document.querySelector('#t .cht-attach').click(); 0")
        self.assertEqual(self.text(page, "#t .cht-menu button"), ["▣Picture or file…a screenshot, a log file", "≡Text…pasted text: a thread, notes, a log"])
        page.js("[...document.querySelectorAll('#t .cht-menu button')][1].click(); 0")
        page.wait("!!document.querySelector('#t .cht-add')")
        page.js("""{ const set = (el, value) => { el.value = value; el.dispatchEvent(new Event('input', {bubbles: true})); };
          set(document.querySelector('#t .cht-add input'), "the team's thread"); set(document.querySelector('#t .cht-add textarea'), 'Ana 10:42\\nok'); } 0""")
        page.js("[...document.querySelectorAll('#t .cht-add button')].find(b => b.textContent === 'Attach').click(); 0")
        page.wait("document.querySelectorAll('#t .cht-row').length === 1 && !document.querySelector('#t .cht-add')")
        self.assertEqual(self.text(page, "#t .cht-row .cht-fn"), ["Text: the team's thread"])
        page.js("document.querySelector('#t .cht-send').click(); 0")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent[0]"), {"text": "", "texts": [{"name": "the team's thread", "text": "Ana 10:42\nok"}], "files": []})

    def test_an_answer_past_twelve_lines_folds(self):
        page = self.page()
        folded = f"{self.state(page, 'a long answer')}"
        self.assertEqual(page.js(f"[!!{folded}.querySelector('.cht-text.folded'), {folded}.querySelector('.cht-text + .cht-more .cht-link').textContent]"),
                         [True, "Show all ›"])
        self.assertLess(page.js(f"{folded}.querySelector('.cht-text').getBoundingClientRect().height"), 13 * 23)
        page.js(f"{folded}.querySelector('.cht-text + .cht-more .cht-link').click(); 0")
        page.wait(f"!{folded}.querySelector('.cht-text.folded')")
        self.assertEqual(page.js(f"{folded}.querySelector('.cht-text + .cht-more .cht-link').textContent"), "Show less")

    def test_undo_and_a_cards_button_reach_their_handlers(self):
        page = self.page()
        page.js("""show([msg(1, 'session', 'changed', 'Changed criterion 2', {old: '10', new: '20', undo: 't1'}),
                         msg(2, 'session', 'plan', 'The plan', {label: 'Plan ready'})]); 0""")
        page.js("document.querySelector('#t .cht-chg .cht-link').click(); 0")
        page.js("[...document.querySelectorAll('#t .cht-card button')].find(b => b.textContent === 'Not now').click(); 0")
        self.assertEqual(page.js("[posted, carded]"), [[["/undo", {"id": "ab12cd34", "n": 1}]], [["plan", "Not now"]]])

    def test_a_message_that_comes_later_shows_and_a_status_names_open_terminal_on_the_mac(self):
        page = self.page()
        page.js("""window.thread = [msg(1, 'session', 'say', 'Hello')];
          show([], {poll: 50, data: undefined, id: 'ab12cd34', onTerm: id => carded.push(['terminal', id]),
            read: async () => ({ok: true, chat: %s, messages: thread, live: null, noAnswer: thread.length > 1})}); 0""" % json.dumps(CHAT))
        page.wait("document.querySelectorAll('#t .cht-m').length === 1")
        page.js("thread.push(msg(2, 'you', 'say', 'Hi?')); 0")
        page.wait("document.querySelectorAll('#t .cht-m').length === 2 && !!document.querySelector('#t .cht-sys button')")
        self.assertEqual(self.text(page, "#t .cht-sys"), ["No answer after 10 minutes. Open terminal"])
        page.js("document.querySelector('#t .cht-sys button').click(); 0")
        self.assertEqual(page.js("carded"), [["terminal", "ab12cd34"]])

    def test_the_draft_stays_for_the_chat(self):
        page = self.page()
        page.js("show([]); { const box = document.querySelector('#t textarea'); box.value = 'half a thought'; box.dispatchEvent(new Event('input', {bubbles: true})); } 0")
        page.js("show([]); 0")
        self.assertEqual(page.js("document.querySelector('#t textarea').value"), "half a thought")

    def test_on_a_phone_the_box_is_at_the_bottom_and_nothing_scrolls_sideways(self):
        page = self.page(width=375)
        thread = f"{self.state(page, 'thread')}"
        sizes = page.js(f"(el => [el.querySelector('.cht-list').getBoundingClientRect().bottom, el.querySelector('.cht-in').getBoundingClientRect().top,"
                        f" el.querySelector('.cht-in').getBoundingClientRect().bottom, el.querySelector('.cht').getBoundingClientRect().bottom,"
                        f" document.documentElement.scrollWidth <= innerWidth])({thread})")
        self.assertLessEqual(sizes[0], sizes[1] + 1, "the thread above the box")
        self.assertLessEqual(sizes[3] - sizes[2], 12, "the box at the chat's bottom")
        self.assertTrue(sizes[4], "no sideways scroll")


if __name__ == "__main__":
    unittest.main()
