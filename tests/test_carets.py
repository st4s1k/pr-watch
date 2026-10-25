"""One caret for every fold, and a PR's row is its own button (mockups/carets, column A; the maintainer 2026-10-12:
"carret lgtm"), in headless Chrome: every fold the same caret, 14 px in an 18 px column before its words; no summary
shows the browser's marker; a long band's line, its opened card and My PRs' row open or fold on a click anywhere,
their title too; GitHub is the PR's "#N ↗"; Escape folds the card opened last; the session picker draws the
dropdowns' ⌄. Skipped without Google Chrome."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import browser  # noqa: E402
import test_components  # noqa: E402  (its long bands' fixture, LONG)
from readonly import ReadOnly  # noqa: E402
from sandbox import Sandbox  # noqa: E402

LONG = test_components.Components.LONG                  # setLong(): six PRs in Author's turn, one line each
QUIET = test_components.Components.QUIET                # no read redraws the rows meanwhile
MINE = """window.setMine = () => { const one = state.myPrs[0];
  const pr = (number, problems) => Object.assign({}, one, {number, ci: null, behindMain: null, current: true, queued: null,
    background: null, startsByItself: false, conflict: null, rebase: null, follows: null, review: {head: one.head,
    reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: problems.map((p, i) => ({id: 'f' + i, file: 'a.py', line: 1, problem: p}))}});
  state.myPrs = [pr(1, ['P.']), pr(2, []), pr(3, [])];
  tab = MINE_TAB; renderPrs(); return 0; }; window.mineId = n => 'mine-' + state.myPrs[0].repo + '-' + n; setMine()"""
# a caret: [its box's width and height, its chevron's width and height, the chevron's shape (the mask), turned]
CARET = ("(c => (b => [Math.round(c.getBoundingClientRect().width), Math.round(c.getBoundingClientRect().height), b.width, b.height,"
         " b.webkitMaskImage || b.maskImage, b.transform !== 'none'])(getComputedStyle(c, '::before')))")
SHAPE = "M6 3.5 10.5 8 6 12.5"


def is_card(id_):
    return f"document.getElementById('{id_}').classList.contains('card')"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Carets(ReadOnly):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        cls.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    def page(self, path, ready):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(f"{self.base}{path}{'&' if '?' in path else '?'}t={self.token}")
        page.wait(ready)
        return page

    def dashboard(self):
        page = self.page("/", "document.querySelectorAll('#repoList .repo-line').length > 1 && !!state")
        page.js(QUIET + LONG)
        return page

    def test_a_line_s_title_opens_its_card_and_its_number_opens_github(self):
        page = self.dashboard()
        self.assertTrue(page.js(f"setLong(), document.querySelector('#pr-web-200 .otitle').click(), {is_card('pr-web-200')}"),
                        "a click on a line's title opens its card")
        url = page.js("state.repos.find(r => r.name === 'web').prs.find(p => p.number === 201).url")
        link = page.js("setLong(), (a => [a.textContent, a.getAttribute('href'), a.target])(document.querySelector('#pr-web-201 .onum a'))")
        self.assertEqual(link, ["#201 ↗", url, "_blank"], "the line's one link: its number, then ↗, to GitHub")
        self.assertFalse(page.js("(a => (a.addEventListener('click', e => e.preventDefault()), a.click()))(document.querySelector('#pr-web-201 a.pnum')),"
                                 f" {is_card('pr-web-201')}"), "a click on \"#201 ↗\" opens GitHub, not the card")
        page.js("setLong(), (a => (a.addEventListener('click', e => e.preventDefault()), a.focus()))(document.querySelector('#pr-web-201 a.pnum')); 0")
        page.key("Enter", 13)
        self.assertFalse(page.js(f"{is_card('pr-web-201')}"), "Enter on the link is the link's, not the row's")
        for part in (".title", ".pstate .why", ".ptime", ".byline .repo"):
            with self.subTest(part=part):
                page.js("setLong(), document.getElementById('pr-web-200').classList.contains('card')"
                        " || document.getElementById('pr-web-200').click(); 0")
                self.assertTrue(page.js(f"setLong(), {is_card('pr-web-200')}"))
                self.assertFalse(page.js(f"document.querySelector('#pr-web-200 {part}').click(), {is_card('pr-web-200')}"),
                                 "a click anywhere on the opened card's row folds it")
        opened = page.js("setLong(), document.getElementById('pr-web-200').click(), (r => [r.getAttribute('role'),"
                         " (b => [b.tagName, b.getAttribute('aria-expanded'), b.getAttribute('aria-label'), document.activeElement === b])(r.querySelector(':scope > .caret')),"
                         " r.querySelector('.title').tagName])(document.querySelector('#pr-web-200 .prow'))")
        self.assertEqual(opened, [None, ["BUTTON", "true", "Fold web #200", True], "SPAN"],
                         "the row's button lies behind its words, the keys on it; no link inside a button; the title plain words")
        page.key("Enter", 13)
        self.assertFalse(page.js(f"setLong(), {is_card('pr-web-200')}"), "Enter on the row's button folds it")
        self.assertEqual(page.errors(), [])

    def test_escape_folds_the_card_opened_last(self):
        page = self.dashboard()
        page.js("setLong(), document.getElementById('pr-web-200').click(), document.getElementById('pr-web-201').click(); 0")
        page.key("Escape", 27)
        self.assertEqual(page.js(f"setLong(), [{is_card('pr-web-200')}, {is_card('pr-web-201')}]"), [True, False], "the last opened folds")
        page.key("Escape", 27)
        self.assertFalse(page.js(f"setLong(), {is_card('pr-web-200')}"), "then the one before it")
        page.js("setLong(), document.getElementById('pr-web-202').click(),"
                " (f => (f.id = 'probeField', document.body.append(f), f.focus()))(document.createElement('input')); 0")
        page.key("Escape", 27)
        self.assertTrue(page.js(f"setLong(), {is_card('pr-web-202')}"), "not while the focus is in a field")
        page.js("$('probeField').remove(); 0")
        page.key("Escape", 27)
        self.assertFalse(page.js(f"setLong(), {is_card('pr-web-202')}"))

        page.js(MINE)
        opened = "[1, 2, 3].map(n => document.getElementById(mineId(n)).classList.contains('open'))"
        self.assertEqual(page.js(opened), [True, False, False], "the one with a finding open by itself")
        page.js("document.querySelector('#' + mineId(2) + ' .title').click(), document.querySelector('#' + mineId(3) + ' .title').click(); 0")
        self.assertEqual(page.js(opened), [True, True, True], "a click on a row's title opens it")
        page.key("Escape", 27)
        self.assertEqual(page.js(opened), [True, True, False], "My PRs: the last opened folds")
        page.key("Escape", 27)
        page.key("Escape", 27)
        self.assertEqual(page.js(opened), [True, False, False], "then the one before; one you did not open stays")
        self.assertEqual(page.errors(), [])

    def test_every_fold_has_the_one_caret_before_its_words(self):
        page = self.dashboard()
        page.js("setLong(), document.getElementById('pr-web-202').click(); 0")
        places = {"a band's heading": "#prs > .band.author > h2 > .bandfold > .fcaret",
                  "a line": "#pr-web-200 > .fcaret", "an opened card's row": "#pr-web-202 .pwhat > .fcaret"}
        turned = {"a band's heading": True, "a line": False, "an opened card's row": True}
        for name, at in places.items():
            with self.subTest(place=name):
                box, high, wide, tall, shape, down = page.js(f"setLong(), {CARET}(document.querySelector('{at}'))")
                self.assertEqual([box, high, wide, tall, down], [18, 18, "14px", "14px", turned[name]])
                self.assertIn(SHAPE.replace(" ", "%20"), shape.replace(" ", "%20"))
                self.assertTrue(page.js(f"(c => c.getBoundingClientRect().right <= c.nextElementSibling.getBoundingClientRect().left)"
                                        f"(document.querySelector('{at}'))"), "before its words")
        muted = page.js(test_components.Components.WASH)[2]
        self.assertEqual(page.js("[...document.querySelectorAll('#prs > .band > h2 .fcaret, #prs .onerow > .fcaret')]"
                                 ".map(c => getComputedStyle(c).color).filter((c, i, all) => all.indexOf(c) === i)"), [muted],
                         "grey before a band's name and a line's title")
        page.js(MINE)
        mine = page.js(f"[1, 2].map(n => {CARET}(document.querySelector('#' + mineId(n) + ' .pwhat > .fcaret')))")
        self.assertEqual([m[:4] + [m[5]] for m in mine], [[18, 18, "14px", "14px", True], [18, 18, "14px", "14px", False]],
                         "My PRs: the same caret, down on the opened card")
        self.assertEqual(page.js("document.querySelectorAll('.minecard .pwhat > svg, .minecard .pwhat svg').length"), 0, "no svg of its own")
        summaries = page.js("[...document.querySelectorAll('summary')].map(s => (b => [getComputedStyle(s).listStyleType,"
                            " b.width, b.height, b.webkitMaskImage || b.maskImage, b.backgroundColor === getComputedStyle(s).color])"
                            "(getComputedStyle(s, '::before')))")
        self.assertTrue(summaries, "the opened card has folds")
        for marker, wide, tall, shape, coloured in summaries:
            self.assertEqual([marker, wide, tall, coloured], ["none", "14px", "14px", True], "no browser marker: the caret, in its words' colour")
            self.assertIn(SHAPE.replace(" ", "%20"), shape.replace(" ", "%20"))
        blue = page.js("(p => { document.body.append(p); p.style.color = 'var(--blue)'; const c = getComputedStyle(p).color; p.remove(); return c; })"
                       "(document.createElement('i'))")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard details > summary')].map(s => getComputedStyle(s, '::before').backgroundColor)"
                                 ".filter((c, i, all) => all.indexOf(c) === i)"), [blue], "blue in a card")
        page.js("document.querySelector('.minecard details').open = true; 0")
        page.wait("(s => getComputedStyle(s.querySelector('.fcaret') || s, '::before').transform !== 'none')"   # turned down open:
                  "(document.querySelector('.minecard details > summary'))")   # the review fold's caret is before its words
        self.assertEqual(page.errors(), [])

    def test_a_my_prs_row_keeps_its_chevron_and_title_where_they_are_when_it_opens(self):
        page = self.dashboard()
        page.js(MINE)
        at = "(c => { const r = c.getBoundingClientRect(), t = c.nextElementSibling.getBoundingClientRect(); return [r.x, t.x]; })" \
             "(document.querySelector('#' + mineId(1) + ' .pwhat > .fcaret'))"
        page.js("document.querySelector('#' + mineId(1) + ' .title').click(); 0")
        self.assertFalse(page.js("document.getElementById(mineId(1)).classList.contains('open')"))
        closed = page.js(at)
        page.js("document.querySelector('#' + mineId(1) + ' .title').click(); 0")
        self.assertTrue(page.js("document.getElementById(mineId(1)).classList.contains('open')"))
        for was, now in zip(closed, page.js(at)):
            self.assertAlmostEqual(was, now, delta=0.5, msg="the chevron and its words stay put when the row opens")
        title_x, body_x, fold_x = page.js(
            "(m => [m.querySelector('.title'), m.querySelector(':scope > :not(.top, .minerail)'),"
            " m.querySelector('details > summary')].map(e => e.getBoundingClientRect().x))"
            "(document.getElementById(mineId(1)))"
        )
        self.assertAlmostEqual(body_x, title_x, delta=1, msg="the opened card's body starts at the title column")
        self.assertAlmostEqual(fold_x, title_x, delta=1, msg="an inner fold's chevron starts at the title column")

    def test_my_tickets_row_card_and_subtask_chevrons_stay_put_when_they_open(self):
        """The row's caret, the card's headings and a subtask line's caret keep x and y when the row, the card's fold
        and the subtask's detail open (the maintainer, 2026-10-22: "I hate this connection between title and content")."""
        page = self.page("/gallery?only=mytickets", "typeof myTickets !== 'undefined' && typeof ticketCard !== 'undefined'")
        line = ("(key, title, more) => Object.assign({key, title, url: '#', status: 'To Do', tone: 'todo', points: '1 pt',"
                " priority: '= Medium', ptone: 'medium', hover: '', now: null, button: null, menu: []}, more)")
        page.js("const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'rows'}),"
                " document.body.firstChild);"
                f" const line = {line};"
                " myTickets.draw(frame, {answer: {login: true, note: '', stale: false, refused: false, count: 1, points: true,"
                " flow: {}, groups: [{id: 'open', title: '', note: '', fold: false, rows: ["
                " line('API-12', 'Refunds: Pay back a lost parcel', {card: ticketCard.samples.asks, subtasks: ["
                " line('API-13', 'Refunds: Find the lost parcels'), line('API-14', 'Refunds: send the money back')]})]}]}}); 0")
        page.wait("!!document.querySelector('#rows .tkrow')")
        caret = "'#rows .tkrow[data-key=\"API-12\"] .fcaret'"
        title = "(document.querySelector('#rows .tkrow[data-key=\"API-12\"] .otitle').getBoundingClientRect())"
        place = f"(c => [c.x, c.y])(document.querySelector({caret}).getBoundingClientRect())"
        shut_caret, shut_title = page.js(place), page.js(f"(t => [t.x, t.y])({title})")
        page.js("document.querySelector('#rows .tkrow[data-key=\"API-12\"] .otitle').click(); 0")
        page.wait("!!document.querySelector('#rows .tkcard .s2')")
        for was, now in zip(shut_caret + shut_title, page.js(place) + page.js(f"(t => [t.x, t.y])({title})")):
            self.assertAlmostEqual(was, now, delta=0.5, msg="the row's caret and title stay put when its card opens")
        sub = "(c => [c.x, c.y])(document.querySelector('#rows .s2[data-key=\"API-13\"] .fcaret').getBoundingClientRect())"
        heading = "(c => [c.x, c.y])(document.querySelector('#rows .tkcard .tksubs > b').getBoundingClientRect())"
        before = page.js(sub) + page.js(heading)
        page.js("document.querySelector('#rows .s2[data-key=\"API-13\"] .s2t').click(); 0")
        page.wait("!!document.querySelector('#rows .s2one')")
        page.js("document.querySelector('#rows .s2[data-key=\"API-14\"] .s2t').click(); 0")
        page.wait("document.querySelectorAll('#rows .s2one').length === 2")
        after = page.js(sub) + page.js(heading)
        for was, now in zip(before, after):
            self.assertAlmostEqual(was, now, delta=0.5, msg="a subtask line's caret and the part's heading stay put when a line opens")
        self.assertEqual(page.errors(), [])

    def test_an_open_band_has_no_line_under_its_chevron_but_a_fold_in_a_card_keeps_its_line(self):
        page = self.dashboard()
        page.js("setLong(), document.getElementById('pr-web-202').click(); 0")
        band = "document.querySelector('#prs > .band.author')"
        self.assertEqual(page.js(f"getComputedStyle({band}, '::before').content"), "none", "an open band draws no line")
        self.assertEqual(page.js(f"getComputedStyle({band}.querySelector('.row, .onerow, .card')).display !== 'none'"), True)
        page.js(MINE)
        page.js("document.querySelector('.minecard details').open = true; 0")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('.minecard details[open]'), '::after').content"), '""',
                         "a fold inside a card keeps its line")
        self.assertEqual(page.errors(), [])

    def test_the_session_picker_draws_the_dropdowns_chevron(self):
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        self.assertTrue(page.js("document.querySelectorAll('.gstate button.tpick').length > 0"), "the gallery shows the picker")
        drawn = ("(b => (a => JSON.stringify([a.content, a.width, a.height, a.borderRightWidth, a.borderBottomWidth, a.borderTopWidth,"
                 " a.transform]))(getComputedStyle(b, '::after')))")
        page.js("document.body.insertAdjacentHTML('beforeend', '<button class=\"ddbox\" id=\"probeBox\">Opus</button>'); 0")
        self.assertEqual(set(page.js(f"[...document.querySelectorAll('.gstate button.tpick')].map({drawn})")), {page.js(f"{drawn}(document.getElementById('probeBox'))")},
                         "the dropdowns' drawn ⌄ after its value")
        self.assertNotEqual(page.js(f"{drawn}(document.getElementById('probeBox'))"), page.js(f"{drawn}(document.body)"), "a ⌄ is drawn at all")
        self.assertNotIn("▾", page.js("document.getElementById('gallery').textContent"), "no filled ▾")
        self.assertEqual(page.errors(), [])


if __name__ == "__main__":
    unittest.main()
