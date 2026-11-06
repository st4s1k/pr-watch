"""What a click on a My tickets row does (ui/mytickets/), in headless Chrome on the gallery's page: the key, "API-12 ↗",
is the row's one link to Jira; a click anywhere else on a row (Enter or Space too) opens its one card and a second
folds it; a story's subtasks are a part of its card, never rows under it, and a subtask's line never opens: a click on
it picks it for the side column; the row's second line is the owner line ("You:" amber, "Nothing for you now:", "No
session on it"), with no status line: the status is in the side column; the opened row and its card are one surface, their parts under
headings at one left edge; at 390 px the key shows whole. Skipped without Google Chrome."""
import json
import os
import sys
import time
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
        """The gallery's page with a story API-12 (its subtasks API-13 and API-14), API-20, a row PR Watch's session
        holds, and API-21 and API-22 with an owner line; every link's click and window.open kept in `opened`, nothing
        opened. The gallery's own My tickets
        samples are unmounted first: each draw of one gives the side column its rows, and a late one would unpick the
        key a test clicked."""
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof myTickets !== 'undefined' && typeof ticketCard !== 'undefined'")
        line = ("(key, title, more) => Object.assign({key, title, url: " + json.dumps(JIRA) + " + key, status: 'To Do',"
                " tone: 'todo', points: '1 pt', priority: '= Medium', ptone: 'medium', hover: 'API-1: Payouts · Story',"
                " now: null, button: null, menu: []}, more)")
        page.js("document.querySelectorAll('.tickets-frame').forEach(frame => htmPreact.render(null, frame));"
                " window.opened = []; window.open = url => (opened.push(url), null);"
                " document.addEventListener('click', e => { const a = e.target.closest('a');"
                " if (a) { opened.push(a.href); e.preventDefault(); } }, true);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'rows'}),"
                " document.body.firstChild);"
                f" const line = {line};"
                " myTickets.draw(frame, {answer: {login: true, note: '', stale: false, refused: false, count: 4,"
                " points: true, flow: {}, groups: [{id: 'open', title: '', note: '', fold: false, rows: ["
                " line('API-12', 'Payouts: pay back a voided bet', {subtasks: ["
                " line('API-13', 'Payouts: find the voided bets', {status: 'Closed', tone: 'done'}),"
                " line('API-14', 'Payouts: send the money back', {now: {kind: 'pr', text: 'PR #194 · on My PRs',"
                " href: '#my-prs/api/194'}})]}),"
                " line('API-20', 'Export: name the file by date', {card: ticketCard.samples.asks}),"
                " line('API-21', 'Export: keep the file a week', {now: {kind: 'asks', tone: 'you', label: 'You:',"
                " text: 'answer its question before the build.'}}),"
                " line('API-22', 'Export: a file per bank', {now: {kind: 'waits', tone: '', label: 'Nothing for you now:',"
                " text: 'it waits for API-21.'}})]}]}}); 0")
        page.wait(f"!!{ROW.format('API-22')}")
        return page

    def test_a_click_on_a_storys_title_opens_its_card_with_its_subtasks_and_draws_no_subtask_rows(self):
        page = self.rows()
        self.assertEqual(page.js(SHOWN), ["API-12", "API-20", "API-21", "API-22"], "no subtask rows in the list")
        title = f"{ROW.format('API-12')}.querySelector('.otitle')"
        self.assertEqual(page.js(f"[{title}.tagName, {title}.title]"), ["SPAN", "API-1: Payouts · Story"],
                         "the title is no link; its hover stays")
        page.js(f"{title}.click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard')")
        self.assertEqual(page.js("[document.querySelectorAll('#rows .tkcard').length,"
                                 " document.querySelectorAll('#rows .tkcard .tksubs .s2').length,"
                                 " document.querySelector('#rows .tkcard .tksubs > b').textContent]"),
                         [1, 2, "Subtasks · 2 · 1 closed"], "one card, the story's, with its subtasks inside")
        self.assertEqual(page.js(SHOWN), ["API-12", "API-20", "API-21", "API-22"], "still no subtask rows")
        row = ROW.format("API-12")
        self.assertEqual(page.js(f"[{row}.classList.contains('open'), {row}.getAttribute('aria-expanded'), {row}.tabIndex]"),
                         [True, "true", 0])
        enter = "(r => { r.focus(); r.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true})); })"
        page.js(f"{enter}({row}); 0")
        self.assertEqual(page.js("document.querySelectorAll('#rows .tkcard').length"), 0, "Enter folds it")
        page.js(f"{row}.querySelector('.tkl2').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard')")
        self.assertEqual(page.js("opened"), [], "nothing opened")
        self.assertEqual(page.errors(), [])

    def test_a_subtask_line_is_picked_for_the_side_column_and_never_opens(self):
        page = self.rows()
        page.js(f"{ROW.format('API-12')}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tksubs .s2')")
        line = "document.querySelector('#rows .s2[data-key=\"API-14\"]')"
        self.assertEqual(page.js(f"[document.querySelectorAll('#rows .s2one, #rows .s2d').length, {line}.classList.contains('chosen')]"),
                         [0, False], "no detail to open; not picked at first")
        page.js(f"{line}.querySelector('.s2t').click(); 0")
        page.wait(f"{line}.classList.contains('chosen')")
        self.assertEqual(page.js(f"[document.querySelectorAll('#rows .s2one, #rows .s2d').length, {line}.getAttribute('aria-current'),"
                                 " document.querySelector('.tssurface .tshead .tkey').textContent]"),
                         [0, "true", "API-14 \u2197"], "picked, nothing opened, its key at the head of the side column")
        page.js(f"{line}.querySelector('.tkey').click(); 0")
        self.assertEqual(page.js("opened"), [JIRA + "API-14"], "the key opens Jira")
        self.assertEqual(page.errors(), [])

    def test_the_status_is_in_the_side_column_and_the_row_has_no_status_line(self):
        page = self.rows()
        row = ROW.format("API-12")
        self.assertEqual(page.js(f"{row}.querySelector('.tkstat')"), None, "no status line under the title")
        page.js(f"{row}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('.tssurface .tsattrs')")
        self.assertEqual(page.js("[...document.querySelectorAll('.tssurface .tsattrs > div')].map(d => d.textContent)")[:2],
                         ["StatusTo Do", "Priority= Medium"], "the status and priority are the side column's")
        self.assertEqual(page.errors(), [])

    def test_the_owner_line_says_you_amber_or_nothing_for_you_now(self):
        page = self.rows()
        own = lambda key: page.js(f"(o => [o.className, (o.querySelector('b') || {{}}).textContent || '', o.textContent,"
                                  f" (b => b ? getComputedStyle(b).color : '')(o.querySelector('b'))])"
                                  f"({ROW.format(key)}.querySelector('.tkown'))")
        amber = page.js("(e => { document.body.append(e); e.style.color = 'color-mix(in srgb, var(--amber) 70%, var(--text))';"
                        " const c = getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
        you = own("API-21")
        self.assertEqual((you[0], you[1], you[2], you[3]), ("tkown pstate m-you", "You:",
                         "You: answer its question before the build.", amber), "amber, its label in amber")
        nothing = own("API-22")
        self.assertEqual((nothing[0], nothing[1], nothing[2]), ("tkown pstate m-idle dim", "Nothing for you now:",
                         "Nothing for you now: it waits for API-21."))
        self.assertEqual(own("API-12")[1:3], ["", "No session on it"], "a row with no session of PR Watch's")
        self.assertEqual(page.errors(), [])

    def test_the_open_card_has_headings_above_their_parts_at_one_left_edge(self):
        page = self.rows()
        page.js(f"{ROW.format('API-20')}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard')")
        got = page.js("[...document.querySelectorAll('#rows .tkcard .tpart:not(.jcpart):not(.spoilpart)')].map(p => (b => (c => [b.textContent,"
                      " Math.round(b.getBoundingClientRect().left) === Math.round(c.getBoundingClientRect().left),"
                      " b.getBoundingClientRect().bottom <= c.getBoundingClientRect().top + 0.5])(b.nextElementSibling))"
                      "(p.querySelector(':scope > b')))")
        self.assertEqual([one[0] for one in got], ["Question", "Steps", "Repo", "Acceptance", "Flow"])
        self.assertEqual([one[1:] for one in got], [[True, True]] * 5, "each heading over its content, at its left edge")
        self.assertEqual(page.errors(), [])

    def test_the_row_and_card_share_one_surface(self):
        page = self.rows()
        page.js(f"{ROW.format('API-20')}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard')")
        got = page.js("(row => (card => { const r = getComputedStyle(row), c = getComputedStyle(card); return [r.backgroundColor === c.backgroundColor,"
                      " r.backgroundColor !== 'rgba(0, 0, 0, 0)', r.borderTopLeftRadius, r.borderTopRightRadius, r.borderBottomLeftRadius,"
                      " c.borderTopLeftRadius, c.borderBottomLeftRadius, c.borderBottomRightRadius,"
                      " row.getBoundingClientRect().left === card.getBoundingClientRect().left,"
                      " row.getBoundingClientRect().right === card.getBoundingClientRect().right,"
                      " [...card.children].filter(e => { const s = getComputedStyle(e); return s.backgroundColor !== 'rgba(0, 0, 0, 0)' ||"
                      " parseFloat(s.borderTopWidth) > 0 || parseFloat(s.borderBottomWidth) > 0; }).length]; })"
                      f"(row.nextElementSibling))({ROW.format('API-20')})")
        self.assertEqual(got, [True, True, "8px", "8px", "0px", "0px", "8px", "8px", True, True, 0],
                         "one background, the same 8 px outer radius, flat where they meet, no inner box")
        self.assertEqual(page.errors(), [])

    def test_a_click_on_the_key_opens_the_tickets_jira_url_and_nothing_else(self):
        page = self.rows()
        key = f"{ROW.format('API-12')}.querySelector('.tkey')"
        self.assertEqual(page.js(f"[{key}.tagName, {key}.textContent, {key}.target, {key}.rel,"
                                 f" {ROW.format('API-12')}.querySelectorAll('a').length]"),
                         ["A", "API-12 ↗", "_blank", "noopener", 1], "the key is the row's one link")
        page.js(f"{key}.click(); 0")
        self.assertEqual(page.js("opened"), [JIRA + "API-12"])
        self.assertEqual(page.js("document.querySelectorAll('#rows .tkcard').length"), 0, "the key opens no card")
        self.assertEqual(page.errors(), [])

    def test_a_subtask_with_a_jira_move_asked_shows_move_and_not_now_in_its_line(self):
        """Review (2026-10-22): with no subtask rows, a move asked of a subtask had nowhere to be answered."""
        page = self.rows()
        page.js("window.done = []; (() => { const line = (key, more) => Object.assign({key, title: key, url: '#', status: 'To Do',"
                " tone: 'todo', points: '', priority: '', ptone: '', hover: '', now: null, button: null, menu: []}, more);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'asked'}),"
                " document.body.firstChild);"
                " myTickets.draw(frame, {opened: ['API-30'], onAct: async (key, act, more) => (done.push([key, act, more]), {ok: true}),"
                " answer: {login: true, note: '', stale: false, refused: false, count: 1, points: false, flow: {},"
                " groups: [{id: 'open', title: '', note: '', fold: false, rows: [line('API-30', {subtasks: ["
                " line('API-31', {jira: {text: 'its PR opened. Move it to Pending?', ask: {point: 'pr'}, failed: false}})]})]}]}}); })(); 0")
        page.wait("!!document.querySelector('#asked .s2 .s2ask')")
        self.assertEqual(page.js("[...document.querySelectorAll('#asked .s2 .s2ask button')].map(b => b.textContent)"), ["Move", "Not now"])
        self.assertEqual(page.js("document.querySelector('#asked .s2 .says').textContent"),
                         "You: its PR opened. Move it to Pending?")
        self.assertEqual(page.js("(l => (a => [a.right === l.querySelector('.s2nx').getBoundingClientRect().right,"
                                 " a.top >= l.querySelector('.s2st').getBoundingClientRect().bottom - 1])"
                                 "(l.querySelector('.s2ask').getBoundingClientRect()))(document.querySelector('#asked .s2'))"), [True, True],
                         "the pair sits in the words row, at the line's right edge, by the question it answers: it takes no width of the first row")
        page.js("document.querySelector('#asked .s2ask button.primary').click(); 0")
        page.wait("done.length === 1")
        self.assertEqual(page.js("done"), [["API-31", "jiramove", {"point": "pr", "yes": True}]])

    def test_a_subtask_with_its_own_button_draws_it_in_its_line_and_the_press_sends_the_subtask_key(self):
        """API-4849 (2026-11-06): Rust runs one session per subtask, so Resume, Start and Build it belong to the
        subtask's line (the story's row has none). A subtask with no button draws none."""
        page = self.rows()
        page.js("window.done = []; (() => { const line = (key, more) => Object.assign({key, title: key, url: '#', status: 'To Do',"
                " tone: 'todo', points: '', priority: '', ptone: '', hover: '', now: null, button: null, menu: []}, more);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'own'}),"
                " document.body.firstChild);"
                " myTickets.draw(frame, {opened: ['API-50'], onAct: async (key, act, more) => (done.push([key, act, more]), {ok: true}),"
                " answer: {login: true, note: '', stale: false, refused: false, count: 1, points: false, flow: {},"
                " groups: [{id: 'open', title: '', note: '', fold: false, rows: [line('API-50', {subtasks: ["
                " line('API-51', {button: {act: 'start', label: 'Resume'}}),"
                " line('API-52', {button: {act: 'build', label: 'Build it', primary: true}}),"
                " line('API-53')]})]}]}}); })(); 0")
        page.wait("!!document.querySelector('#own .s2 .s2act')")
        self.assertEqual(page.js("[...document.querySelectorAll('#own .s2')].map(l => [l.dataset.key,"
                                 " [...l.querySelectorAll('.s2act button')].map(b => b.textContent)])"),
                         [["API-51", ["Resume"]], ["API-52", ["Build it"]], ["API-53", []]])
        page.js("document.querySelector('#own .s2[data-key=\"API-51\"] .s2act button').click(); 0")
        page.wait("done.length === 1")
        self.assertEqual(page.js("[done, ticketSide.chosenKey() === 'API-51']"), [[["API-51", "start", None]], False],
                         "the press names the subtask and does not pick its line")

    def lines_in_a_card(self, width):
        """The page with a story API-60 opened, its four subtask lines, in a My tickets card `width` css px wide (the
        card's width, not the window's, decides the layout): one with Resume and a long title, one with Build it, one with
        none, one with a Jira move asked. Each line's boxes: its key, status, buttons, title and the card's right edge."""
        page = self.rows()
        page.js("(() => { const line = (key, more) => Object.assign({key, title: key, url: '#', status: 'To Do',"
                " tone: 'todo', points: '', priority: '', ptone: '', hover: '', now: null, button: null, menu: []}, more);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'col'}),"
                " document.body.firstChild); frame.style.width = '" + str(width) + "px';"
                " myTickets.draw(frame, {opened: ['API-60'], onAct: async () => ({ok: true}),"
                " answer: {login: true, note: '', stale: false, refused: false, count: 1, points: false, flow: {}, groups: [{id: 'open', title: '', note: '', fold: false, rows: [line('API-60', {subtasks: ["
                " line('API-61', {title: '[BE] Obtain Compliance confirmation that market_result is not 7-year evidence', status: 'Pending',"
                " button: {act: 'start', label: 'Resume'}, card: {owner: 'You:', say: 'its session ended. Resume goes on from its plan.'}}),"
                " line('API-62', {status: 'In Progress', tone: 'prog', button: {act: 'build', label: 'Build it', primary: true}}),"
                " line('API-63'),"
                " line('API-64', {jira: {text: 'its PR opened. Move it to Pending?', ask: {point: 'pr'}, failed: false}})]})]}]}}); })(); 0")
        page.wait("!!document.querySelector('#col .s2 .s2act')")
        return page.js("[...document.querySelectorAll('#col .s2')].map(l => { const a = l.querySelector('.s2act'),"
                       " st = l.querySelector('.s2st').getBoundingClientRect(), L = l.getBoundingClientRect(),"
                       " pad = parseFloat(getComputedStyle(l).paddingRight), A = a && a.getBoundingClientRect(),"
                       " k = l.querySelector('.tkey').getBoundingClientRect(), t = l.querySelector('.s2t'), ask = l.querySelector('.s2ask'),"
                       " first = Math.round(Math.max(k.bottom, st.bottom, t.getBoundingClientRect().bottom));"
                       " return {key: l.dataset.key, right: A && Math.round(A.right), edge: Math.round(L.right - pad),"
                       " status: Math.round(st.left), afterStatus: A ? A.left >= st.right : true,"
                       " statusRow: Math.abs(st.top - k.top) < 8, buttonRow: A ? A.bottom <= l.querySelector('.s2nx').getBoundingClientRect().top + 1 : true,"
                       " cut: t.scrollWidth > t.clientWidth, title: Math.round(t.getBoundingClientRect().width), tip: t.title,"
                       " keyX: Math.round(k.left), storyX: Math.round(document.querySelector('#col .tkrow .tkey').getBoundingClientRect().left),"
                       " statusW: Math.round(st.width), "
                       " height: Math.round(L.height), statusGap: Math.round(st.left - t.getBoundingClientRect().right),"
                       " askGap: ask && Math.round(ask.getBoundingClientRect().top - first), wordsGap: Math.round(l.querySelector('.says').getBoundingClientRect().top - first)}; })")

    def test_a_subtasks_buttons_are_one_column_at_the_far_right_after_its_status(self):
        """The maintainer, 2026-11-06: "buttons are chaotically placed, unpredictable, should be aligned right", then
        "all the way to the right, after the status (key | title | status | buttons)". The buttons followed the words, so
        each line had them at its own x. Now one column at the card's right edge, after the status; the statuses are one
        column too, with or without a button."""
        got = self.lines_in_a_card(1200)
        self.assertEqual(len({g["right"] for g in got if g["right"] is not None}), 1, f"one right edge: {got}")
        self.assertTrue(all(g["right"] == g["edge"] for g in got if g["right"] is not None), f"at the line's right edge: {got}")
        self.assertEqual(len({g["status"] for g in got}), 1, f"every status starts at the same x: {got}")
        self.assertTrue(all(g["afterStatus"] for g in got), f"the buttons come after the status: {got}")
        self.assertTrue(all(g["statusRow"] and g["buttonRow"] for g in got), f"status and buttons on the line's first row, above its words: {got}")

    def test_a_subtask_line_stays_on_one_row_in_the_real_card_width_and_cuts_its_title(self):
        """The maintainer's app, 2026-11-06 12:42: the left column's card is about 550 css px, and the line stacked (title,
        status under it, Resume alone at the bottom). At that width the line is one row: key | title | status | buttons,
        the long title cut with an ellipsis. Only a card under 420 px stacks the status under the title."""
        got = self.lines_in_a_card(550)
        self.assertTrue(all(g["statusRow"] and g["buttonRow"] for g in got), f"status and buttons on the first row: {got}")
        self.assertEqual(len({g["right"] for g in got if g["right"] is not None}), 1, f"one right edge: {got}")
        self.assertEqual(len({g["status"] for g in got}), 1, f"one status column: {got}")
        self.assertTrue(got[0]["cut"] and got[0]["title"] >= 120, f"the long title is cut, and still readable: {got}")
        narrow = self.lines_in_a_card(380)
        self.assertFalse(any(g["statusRow"] for g in narrow), f"under 420 px the status goes under the title: {narrow}")

    def test_the_columns_fit_their_content_so_the_title_gets_the_room(self):
        """The maintainer, 2026-11-06 12:54, after a ux-check of the line: the status column is sized to its text (about
        75 px for "In Progress", not 110) and the button column takes no width on a line with none, so the title gets the
        rest: at the real card width (550 css px) the long title shows well over the 28 characters it showed. The statuses
        still start at one x and the buttons share one right edge; a cut title has its whole text on hover."""
        got = self.lines_in_a_card(550)          # one of its lines has a Jira move asked: its Move and Not now take no width from the title
        self.assertLessEqual(got[1]["statusW"], 90, f"the status column fits its text: {got}")
        self.assertGreaterEqual(got[0]["title"], 210, f"the cut title shows over 35 characters: {got}")
        self.assertEqual(len({g["status"] for g in got}), 1, f"every status starts at the same x: {got}")
        self.assertEqual(len({g["right"] for g in got if g["right"] is not None}), 1, f"one right edge: {got}")
        self.assertTrue(got[0]["cut"] and got[0]["tip"].startswith("[BE] Obtain Compliance confirmation that"), f"hover has the whole title: {got}")

    def test_the_question_row_with_move_and_not_now_has_room_above_it(self):
        """The maintainer, 2026-11-06 13:20, on the ux-check picture: the second row with the question and Move / Not now sits
        tight under the first row. The buttons start 7 px or more under the first row's text (3 to 4 px before), as far as the words of
        a line with no buttons start, so they never touch it."""
        got = {g["key"]: g for g in self.lines_in_a_card(550)}
        self.assertGreaterEqual(got["API-64"]["askGap"], 7, f"Move and Not now start 7 px or more under the first row: {got}")
        self.assertGreaterEqual(got["API-64"]["askGap"], got["API-63"]["wordsGap"], f"as much room as the words of a line with no buttons have: {got}")

    def test_the_lines_are_one_height_and_a_cut_title_keeps_off_the_status(self):
        """The ux-check on the 13:20 picture: a line with a button was 2 px taller than one without (the button is 26 px, the
        row 24), so the lines were 56 and 58 px apart; and a cut title's "..." was 6 px from the status dot. Every line
        without a Jira question is one height, and the title ends 10 px or more before the status."""
        got = self.lines_in_a_card(550)
        self.assertEqual(len({g["height"] for g in got if g["key"] != "API-64"}), 1, f"one line height: {got}")
        self.assertTrue(all(g["statusGap"] >= 10 for g in got), f"the title ends 10 px or more before the status: {got}")

    def test_a_subtask_line_is_indented_under_its_story_so_the_nesting_reads(self):
        """The maintainer, 2026-11-06 12:54: a subtask's key started at the story's key's x. It steps in 12 to 16 px."""
        got = self.lines_in_a_card(550)
        for g in got:
            self.assertTrue(12 <= g["keyX"] - g["storyX"] <= 16, f"{g['key']} steps in under the story: {got}")
            self.assertGreater(g["keyX"], g["storyX"], f"{g['key']} starts right of the story's key: {got}")

    def test_the_subtasks_head_is_one_line_with_its_counts(self):
        """The maintainer, 2026-11-06 12:54: "Subtasks · 4" and "1 closed" were two lines; now "Subtasks · 4 · 1 closed"."""
        page = self.rows()
        page.js(f"{ROW.format('API-12')}.querySelector('.otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard .tksubs .s2')")
        got = page.js("(b => [b.textContent, Math.round(b.getBoundingClientRect().height), document.querySelectorAll('#rows .tksubs .s2head').length,"
                      " getComputedStyle(b).lineHeight])(document.querySelector('#rows .tkcard .tksubs > b'))")
        self.assertEqual(got[0], "Subtasks · 2 · 1 closed")
        self.assertEqual(got[2], 0, "no second line for the counts")
        self.assertLess(got[1], 24, f"one line high: {got}")

    def test_the_label_of_a_small_button_is_centred_in_it(self):
        """The maintainer, 2026-11-06: "the text inside the button is not centered". The label's ink (not its font box,
        which holds the descender's room) sits within half a pixel of the button's centre, both ways, for the three
        labels of a subtask line. One style (ui/button/button.css, button.small), no per button fix."""
        page = self.rows()
        page.js("(() => { const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'ctr'}),"
                " document.body.firstChild); frame.innerHTML = ['Resume', 'Start', 'Build it'].map((t, i) =>"
                " `<button class=\"small${i == 2 ? ' primary' : ''}\">${t}</button>`).join(''); })(); 0")
        got = page.js("[...document.querySelectorAll('#ctr button')].map(b => { const cs = getComputedStyle(b), B = b.getBoundingClientRect(),"
                      " r = document.createRange(); r.selectNodeContents(b); const t = r.getBoundingClientRect(),"
                      " c = document.createElement('canvas'), x = c.getContext('2d'); c.width = 240; c.height = 60;"
                      " x.font = cs.fontWeight + ' ' + cs.fontSize + ' ' + cs.fontFamily; const m = x.measureText(b.textContent);"
                      " const base = t.top + (t.height + m.fontBoundingBoxAscent - m.fontBoundingBoxDescent) / 2;"
                      " const top = base - m.actualBoundingBoxAscent, bot = base + m.actualBoundingBoxDescent,"
                      " left = t.left - m.actualBoundingBoxLeft, right = t.left + m.actualBoundingBoxRight;"
                      " return [b.textContent, +(((top + bot) / 2) - (B.top + B.height / 2)).toFixed(2),"
                      " +(((left + right) / 2) - (B.left + B.width / 2)).toFixed(2)]; })")
        for label, dy, dx in got:
            self.assertLessEqual(abs(dy), 0.5, f"{label}: the ink is {dy}px off the button's vertical centre: {got}")
            self.assertLessEqual(abs(dx), 0.5, f"{label}: the ink is {dx}px off the button's horizontal centre: {got}")

    def test_start_on_a_card_asks_how_far_first_as_the_row_does(self):
        page = self.rows()
        page.js("window.pressed = []; window.acted = []; (() => { const frame = document.body.insertBefore("
                "Object.assign(document.createElement('div'), {id: 'card'}), document.body.firstChild);"
                " ticketCard.draw(frame, {c: null, r: {key: 'API-40', url: '#', button: {label: 'Start', act: 'start', primary: false}},"
                " onPress: () => pressed.push(1), onAct: act => acted.push(act), readComments: async () => ({ok: true, rows: []})}); })(); 0")
        page.wait("!!document.querySelector('#card .tbtns .tslot button')")
        page.js("document.querySelector('#card .tbtns .tslot button').click(); 0")
        self.assertEqual(page.js("[pressed.length, acted]"), [1, []], "the row's own press, not a bare start")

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

    def test_a_press_on_a_menu_entry_still_clicks_it_where_the_view_focuses_the_row(self):
        """The Mac app's WebKit view focuses the pressed button's nearest focusable parent (the row), not the button:
        the menu must not shut on that focus change, or the click never lands."""
        page = self.rows()
        page.js("const row = document.createElement('div'); row.className = 'tkrow'; row.tabIndex = 0; row.id = 'webkitrow'; row.style.paddingLeft = '400px';"   # room: the menu opens leftwards
                " document.getElementById('rows').prepend(row); window.picked = [];"
                " ticketMenu.draw(row, {k: 'API-99', items: [{label: 'Stages', act: 'steps'}],"
                " onPick: act => picked.push(act)});"
                " row.addEventListener('mousedown', e => { if (e.target.closest('.cbmenu button')) { e.preventDefault(); row.focus(); } }, true); 0")
        for selector in ("#webkitrow .cbmorebtn", "#webkitrow .cbmenu button"):
            page.wait(f"!!document.querySelector('{selector}')")
            x, y = page.js(f"(r => [r.left + r.width / 2, r.top + r.height / 2])"
                           f"(document.querySelector('{selector}').getBoundingClientRect())")
            for kind in ("mousePressed", "mouseReleased"):
                page.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1})
                if kind == "mousePressed" and "cbmenu" in selector:
                    time.sleep(0.3)                    # the redraw a shut menu would get before the release
                    self.assertTrue(page.js("!!document.querySelector('#webkitrow .cbmenu')"), "open after the press")
        self.assertEqual(page.js("picked"), ["steps"], "the entry's click landed")

    def test_at_390_px_the_key_link_shows_whole(self):
        page = self.rows(width=390)
        self.assertEqual(page.js(f"(k => [getComputedStyle(k).display !== 'none', k.scrollWidth <= k.clientWidth,"
                                 f" k.textContent])({ROW.format('API-12')}.querySelector('.tkey'))"),
                         [True, True, "API-12 ↗"])
        self.assertEqual(page.js("document.documentElement.scrollWidth - document.documentElement.clientWidth"), 0)


if __name__ == "__main__":
    unittest.main()
