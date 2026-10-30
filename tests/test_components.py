"""The dashboard's components (dashboard/ui/) in headless Chrome: the gallery (GET /gallery) shows each one in every
state and every theme with no error, no cut text and readable colours; the Repos list re-renders only when its slice
changes and puts back a switch the server refused; the render budgets. Skipped without Google Chrome."""
import json
import os
import re
import sys
import unittest
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from readonly import ReadOnly  # noqa: E402
from sandbox import Sandbox  # noqa: E402

with open(os.path.join(REPO, "dashboard", "theme.js"), encoding="utf-8") as source:   # every family and mode, Autos too
    THEMES = re.findall(r'\{id: "([a-z]+)", name:', re.search(r"const THEMES = \[(.*?)\n\];", source.read(), re.S).group(1))
TRIES = 10                                               # a budget takes the best of this many: a busy Mac pauses

# Per state: the problems found in it, as text. A cut text: a box whose content is wider than it. A colour below 4.5
# against the background under it (3 for bold text from 18.66 px, as WCAG's large text): the first solid one, with
# every see-through one above it laid over it (a tint of 18 %). A color-mix() reads as "color(srgb 0.9 0.9 0.9 / a)",
# its channels 0 to 1. A moved box (a transform: a rule held mid-drag, 14 px to the right) is drawn where it moved, not
# cut: the boxes are measured without their moves. A drawn line (empty, aria-hidden, out of the flow) may reach past
# its box on purpose: the line between two switches of My PRs' flow reaches the next one. It holds no text and pushes
# none, so the boxes are measured without it too. A text cut with "…" on purpose (a closed item's one line, its full
# text a click away) is not a cut.
CUT = "(el => getComputedStyle(el).display !== 'inline' && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1)"
NAMED = "(el => el.className + ' ' + el.textContent.trim().slice(0, 40))"   # a box, as a problem names it
DRAWN = "(el => el.matches('[aria-hidden=\"true\"]:empty') && getComputedStyle(el).position === 'absolute')"


def without_moves(scope):
    """The CSS that measures the boxes under scope without their moves."""
    return f"{scope} * {{ transform: none !important; }}"


def problems(scope):
    """The page check of every box under scope (a selector): a cut text, a contrast under 4.5 (3 for large text)."""
    return """(() => { const unmoved = document.head.appendChild(document.createElement('style'));
  unmoved.textContent = '""" + without_moves(scope) + " " + scope + """ [data-unmeasured] { display: none !important; }';
  const drawn = [...document.querySelectorAll('""" + scope + """ *')].filter(""" + DRAWN + """);
  drawn.forEach(el => { el.dataset.unmeasured = ''; });
  try { return [...document.querySelectorAll('""" + scope + """')].flatMap(figure => {
  const where = figure.closest('section') ? figure.closest('section').dataset.part + ' · ' + figure.dataset.state : figure.id, found = [];
  const rgb = text => { const p = (text.match(/[\\d.]+/g) || []).map(Number);
    return text.startsWith('color(srgb') ? p.slice(0, 3).map(v => v * 255).concat(p.slice(3)) : p; };
  const lum = ([r, g, b]) => [r, g, b].map(v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const laid = (base, tints) => tints.reduceRight((low, top) => low.map((v, i) => top[i] * top[3] + v * (1 - top[3])), base);
  const under = el => { const tints = [];
    for (; el; el = el.parentElement) { const style = getComputedStyle(el), c = rgb(style.backgroundColor);
      if (c.length === 3 || c[3] >= 1) return laid(c.slice(0, 3), tints);
      const stop = style.backgroundImage.match(/rgba?\\([^)]*\\)/);   // a gradient (a theme's --primary-bg): its first colour
      if (c[3] > 0) tints.push(c);
      if (stop) return laid(rgb(stop[0]).slice(0, 3), tints); }
    return laid([255, 255, 255], tints); };
  for (const el of figure.querySelectorAll('div *, div')) {
    const style = getComputedStyle(el);
    if (""" + CUT + """(el) && style.textOverflow !== 'ellipsis')
      found.push(where + ': cut: ' + """ + NAMED + """(el));
    const text = [...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
    if (!text || style.visibility === 'hidden' || el.disabled) continue;   // a control that is off: WCAG asks no contrast of it
    const [a, b] = [lum(rgb(style.color)), lum(under(el))].sort((x, y) => y - x), ratio = (a + 0.05) / (b + 0.05);
    const large = parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700;
    if (ratio < (large ? 3 : 4.5)) found.push(where + ': contrast ' + ratio.toFixed(2) + ': ' + el.textContent.trim().slice(0, 40));
  }
  return found;
}); } finally { unmoved.remove(); drawn.forEach(el => { delete el.dataset.unmeasured; }); } })()"""


PROBLEMS = problems(".gstate")

# The merged lists' tests: posts kept in `posted` (each answered ok), load() a no-op, merged(n, more) a merged PR of api
# at day(10), today 10:00 (day(-14): yesterday 10:00)
MERGED_PAGE = """window.posted = []; window.realPost = api.post; window.realLoad = load; load = () => 0;
    api.post = async (path, body) => (posted.push([path, body]), {ok: true, message: 'done'});
    const day = h => new Date(new Date().setHours(h, 0, 0, 0)).toISOString();
    window.merged = (n, more) => Object.assign({repo: 'api', number: n, title: 'PR ' + n, url: 'https://github.com/acme/api/pull/' + n,
      author: 'lena', authorName: 'Lena Kim', mine: false, mergedAt: day(10), mergedBy: 'sam', byYou: false,
      branch: 'feature/f' + n, fork: false, branchThere: true, newCommits: [], moreCommits: false,
      branchState: 'there', usedBy: [], refused: null}, more);
"""



@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Components(ReadOnly):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        cls.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    # opens the row of the Open part (ui/mineopen/) that holds what q finds, and the settled fold around it
    OPEN_ROW = ("(q => { const e = document.querySelector(q), f = e && e.closest('.mofold'), i = e && e.closest('.moitem');"
                " if (f) f.open = true; if (i && i.querySelector(':scope > .mobody').hidden) i.querySelector(':scope > .morow > .moopen').click();"
                " return 0; })")
    # a teammate's comments, opened from their rows of the Open part (ui/mineopen/), in the order of their threads
    TEAM = "(p => [...document.querySelectorAll('.minecard .finding[id^=team-]')].sort((a, b) => p.indexOf(a.id) - p.indexOf(b.id)))(state.myPrs[0].fromReviewers.threads.map(t => 'team-' + state.myPrs[0].repo + '-' + state.myPrs[0].number + '-' + t.id))"

    def page(self, path, ready, **window):               # window: the Browser's width and height
        page = browser.Browser(self.box, **window)
        self.addCleanup(page.close)
        page.open(f"{self.base}{path}{'&' if '?' in path else '?'}t={self.token}")
        page.wait(ready)
        return page

    def dashboard(self, **window):
        return self.page("/", "document.querySelectorAll('#repoList .repo-line').length > 1 && !!state", **window)

    def test_the_gallery_shows_every_state_of_every_component_in_every_theme(self):
        """The spec: a test renders the gallery in every theme and fails on a console error, a cut text or a
        contrast below the limit. A component is not done without its states there. Only the gallery's own sections."""
        page = self.page("/gallery", "document.querySelectorAll('.gstate').length > 0")
        shown = page.js("Object.fromEntries([...document.querySelectorAll('#gallery > section')]"
                        ".map(s => [s.dataset.part, [...s.querySelectorAll('.gstate')].map(f => f.dataset.state)]))")
        self.assertEqual(shown, page.js("Object.fromEntries(Object.entries(parts).map(([n, p]) => [n, Object.keys(p.states)]))"))
        self.assertIn("repos", shown)
        named = set()
        for folder, _, files in os.walk(os.path.join(REPO, "dashboard", "ui")):
            for file in (f for f in files if f.endswith(".js")):
                with open(os.path.join(folder, file), encoding="utf-8") as source:
                    named.update(re.findall(r'\bpart\("([\w-]+)"', source.read()))
        self.assertEqual(set(shown), named, "each part(\"…\") in ui/ is in the gallery: a local part() once hid the picker's menu")
        for theme in THEMES:
            with self.subTest(theme=theme):
                page.open(f"{self.base}/gallery?t={self.token}&theme={theme}")
                page.wait(f"document.documentElement.dataset.theme === themeShown({theme!r}) && document.querySelectorAll('.gstate').length > 0")
                self.assertEqual(page.js("window.__errors"), [])
                self.assertEqual(page.js(PROBLEMS), [])
        page.js("const c = document.querySelector('.gstate .repo-line .count'); c.style.color = getComputedStyle(c).backgroundColor"
                " === 'rgba(0, 0, 0, 0)' ? getComputedStyle(c.closest('.panel')).backgroundColor : 'red'; 0")
        self.assertTrue(any("contrast 1.00" in problem for problem in page.js(PROBLEMS)), "the check sees a bad colour")
        page.js("document.querySelector('#gallery > [data-part=rules] .gstate .rr-src').style.width = '40px'; 0")
        self.assertTrue(any(problem.startswith("rules · the mockup's rules: cut: rr-src") for problem in page.js(PROBLEMS)),
                        "the check sees a cut, its moves off: a note that never wraps, in 40 px")

    def test_update_shows_only_when_it_can_help(self):
        page = self.page("/gallery?only=updatejobs", "document.querySelectorAll('.gstate').length > 0")
        shows = lambda update: page.js(f"updateJobs.buttonShows({json.dumps(update)})")
        behind = {"behind": 1}
        self.assertTrue(shows(behind), "auto-update off: as today")
        self.assertFalse(shows({"behind": 0}), "nothing new")
        self.assertFalse(shows({**behind, "installing": {"version": "v1.2.0"}}), "an update installs now")
        self.assertFalse(shows({**behind, "autoUpdate": True}), "it installs by itself")
        self.assertTrue(shows({**behind, "autoUpdate": True, "autoWait": {"jobs": ["api #1"]}}), "waits on a job")
        self.assertTrue(shows({**behind, "autoUpdate": True, "dirty": ["bin/x.py"]}), "local changes block it")
        self.assertTrue(shows({**behind, "autoUpdate": True, "ahead": 2}), "a diverged copy blocks it")
        self.assertTrue(shows({**behind, "autoUpdate": True, "autoResult": {"ok": False}}), "its last try failed")
        self.assertFalse(shows({**behind, "autoUpdate": True, "autoResult": {"ok": True}}), "its last try worked")
        self.assertFalse(shows({**behind, "autoUpdate": True, "installing": {"version": "v1.2.0"}, "ahead": 2}), "installing wins")

    def test_the_gallery_shows_one_component_and_only_on_the_mac(self):
        page = self.page("/gallery?only=repos", "document.querySelectorAll('.gstate').length > 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#gallery section')].map(s => s.dataset.part)"), ["repos"])
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"none\"] .repo-line')].map(e => e.textContent)"),
                         ["No repos"])
        with self.assertRaises(urllib.error.HTTPError) as refused:
            urllib.request.urlopen(f"{self.base}/gallery?t=wrong", timeout=30)
        self.assertEqual(refused.exception.code, 403, "the token, as every page")

    def test_the_gallery_draws_rules_as_wide_as_settings_does(self):
        """In the panel's 340 px every rule line was cut, while Settings draws Rules 694 px wide in a full sheet. The
        gallery draws it as wide as Settings, so the cut check sees what the page shows."""
        width = "Math.round(document.querySelector('.rulesf').getBoundingClientRect().width)"
        settings = self.settings_rules().js(width)
        self.assertGreater(settings, 340)
        gallery = self.page("/gallery?only=rules", "document.querySelectorAll('.gstate').length > 0")
        self.assertEqual(gallery.js(width), settings)

    def settings_rules(self, **window):
        """The dashboard with Settings › Repos & rules open, its fonts loaded."""
        page = self.dashboard(**window)
        page.js("openSettings(); 0")
        page.wait("!!document.querySelector('.rulesf')")
        page.click('#cfgNav [data-sec="repos"]')
        page.js("document.fonts.ready.then(() => 0)")
        return page

    # the Everyone rules shown in Settings: its own, and the gallery's drawn above it
    EVERYONE = ("[...document.querySelectorAll('.rulesf [data-fixed=everyone] .rr-src')]"
                ".filter(note => note.getBoundingClientRect().width > 0).length")
    # where a built-in row's note sits: [under its sentence, its text (not its box) ending at the row's right edge]
    NOTE_PLACED = ("(row => { const text = document.createRange(); text.selectNodeContents(row.querySelector('.rr-src'));"
                   " const note = text.getBoundingClientRect(), box = row.getBoundingClientRect();"
                   " const end = box.right - parseFloat(getComputedStyle(row).paddingRight);"
                   " return [note.top >= row.querySelector('.rr-s').getBoundingClientRect().bottom - 1,"
                   " Math.abs(note.right - end) <= 1]; })")

    @staticmethod
    def draw_gallery_rules(page, state):
        """One of the gallery's rules states, drawn in Settings just above its own rules, as wide."""
        page.js("(() => { const mock = document.getElementById('mockRules') || document.createElement('div');"
                " mock.id = 'mockRules'; document.getElementById('rulesField').before(mock);"
                f" parts.rules.draw(mock, {json.dumps(state)}); }})(); 0")

    def test_rules_in_settings_in_a_760_px_window_show_no_cut_box(self):
        """Found on 2026-10-09: in a 760 px window Settings draws Rules 502 px wide, and the Everyone line ran past its
        box. Settings' own rules, and each of the gallery's rules states drawn in the same place, show no box whose
        content is wider than it."""
        page = self.settings_rules(width=760)
        width = page.js("document.getElementById('rulesField').getBoundingClientRect().width")
        self.assertTrue(400 < width < 600, f"{width}: drawn, and narrower than in a full sheet (694 px)")
        cut = f"[...document.querySelectorAll('.rulesf, .rulesf *')].filter({CUT}).map({NAMED})"
        self.assertEqual(page.js(self.EVERYONE), 1)
        self.assertEqual(page.js(cut), [], "Settings' own rules")
        page.js("document.head.appendChild(document.createElement('style')).textContent ="   # as PROBLEMS: a rule held
                f" '{without_moves('.rulesf')}'; 0")                                     # mid-drag moves on purpose
        for state in page.js("Object.values(parts.rules.states)"):
            self.draw_gallery_rules(page, state)
            self.assertEqual(page.js(self.EVERYONE), 2, state)
            self.assertEqual(page.js(cut), [], state)
        self.assertEqual(page.errors(), [])

    def test_on_a_phone_every_part_of_each_rule_row_ends_inside_the_row(self):
        """Found on 2026-10-09 in a 320 px shot of Settings › Repos & rules: the Everyone rule's note "Automatic review
        switch · Settings › Reviews" ran off the row's right edge. It goes under the sentence now."""
        page = self.settings_rules(width=320)
        outside = ("[...document.querySelectorAll('.rulesf .rr-row')].flatMap(row => [...row.querySelectorAll('*')]"
                   ".filter(part => part.getBoundingClientRect().width > 0"
                   " && part.getBoundingClientRect().right > row.getBoundingClientRect().right + 1)"
                   f".map({NAMED}))")
        self.assertEqual(page.js(self.EVERYONE), 1, "Rules is drawn")
        self.assertEqual(page.js(outside), [], "Settings' own rules")
        self.draw_gallery_rules(page, {"shown": "switches"})
        self.assertEqual(page.js(self.EVERYONE), 2)
        self.assertEqual(page.js(outside), [], "the gallery's built-in rules: each repo's and Everyone's")

    def test_the_everyone_rule_puts_its_note_under_its_sentence_when_the_row_has_no_room_for_both(self):
        """Its note "Automatic review switch · Settings › Reviews" never wraps, so in a field under about 430 px it ran
        past the row. The row wraps by its own room: the note stays beside the sentence while both fit, and goes under
        it when they do not, at the right edge both times."""
        page = self.page("/gallery?only=rules", "document.querySelectorAll('.gstate').length > 0")
        page.js("document.fonts.ready.then(() => 0)")
        notes = f"[...document.querySelectorAll('.gstate [data-fixed=everyone] .rr-row')].map({self.NOTE_PLACED})"
        self.assertEqual(page.js(notes), [[False, True]] * 3, "beside the sentence in a full sheet's 694 px, at the right")
        page.js("document.querySelectorAll('.gstate').forEach(figure => figure.style.width = '400px'); 0")
        self.assertEqual([problem for problem in page.js(PROBLEMS) if ": cut: " in problem], [], "nothing cut at 400 px")
        self.assertEqual(page.js(notes), [[True, True]] * 3, "under the sentence, still at the right")

    def test_in_a_760_px_window_the_everyone_rule_keeps_to_one_line_with_its_note_under_it(self):
        """Found on 2026-10-09: in a 760 px window Settings draws Rules 502 px wide, and the Everyone rule squeezed into
        3 lines beside its note "Automatic review switch · Settings › Reviews". Below about 600 px of room the note goes
        under the rule, at the right, and the rule takes one line. In a full sheet it stays beside (the test above)."""
        page = self.settings_rules(width=760)
        row = "document.querySelector('.rulesf [data-fixed=everyone] .rr-row')"
        one_line = ("(row => { const top = el => el.getBoundingClientRect().top;"
                    " const words = row.querySelectorAll('.rr-verb, .rr-opt');"   # the first word and the last setting
                    f" return Math.abs(top(words[0]) - top(words[words.length - 1])) <= 1; }})({row})")
        self.assertEqual(page.js(self.EVERYONE), 1, "Rules is drawn")
        self.assertTrue(page.js(one_line), "the rule on one line")
        self.assertEqual(page.js(f"{self.NOTE_PLACED}({row})"), [True, True], "its note under it, at the right")
        self.assertEqual(page.errors(), [])

    def session_facts(self, *states):
        """The Sessions gallery's states, each as its rows' lines of facts, in order."""
        page = self.page("/gallery?only=sessions", "document.querySelectorAll('.gstate .sfacts').length > 0")
        return [page.js(f"[...document.querySelectorAll('.gstate[data-state=\"{state}\"] .sfacts')].map(e => e.textContent)")
                for state in states]

    def test_a_sessions_row_that_owes_your_session_an_answer_names_no_time(self):
        """It stays past its time until it answers: its row said a time already past."""
        [facts] = self.session_facts("live and ended")
        self.assertTrue(facts[1].startswith("idle, open for questions until 18:27 · "), facts)
        self.assertTrue(facts[2].startswith("idle, open until it answers your session · "), facts)

    def test_a_sessions_row_says_its_state_and_a_gone_window_says_why_once(self):
        """Since v1.83.0 a live row with no rogue reason and no end reason lost its state ("running", "idle, open …"):
        the check meant to keep a gone window's reason from showing twice matched two empty reasons too."""
        live, rogue = self.session_facts("live and ended", "a rogue one")
        self.assertEqual(live[0], "running · started 14:41 · Opus · 23 actions · 1.2 M units")
        self.assertEqual(rogue[0], "rogue: no record holds it · tmux review-api-12 · running · since 14:41 · Opus")
        self.assertEqual(rogue[1], "rogue: its window is gone · tmux review-api-212 · since 14:41 · Opus · 23 actions"
                                   " · 1.2 M units", "its reason once, not again as its end")

    def test_the_theme_menu_and_settings_mode_have_their_accepted_look(self):
        """Item: the theme menu and Settings' Mode match their accepted look (specs/themepick-accepted.png and
        specs/themesettings-accepted.png; the maintainer, on the menu next to its mockup: "there's clearly a
        difference"). In the gallery, in Spring Night as the pictures: the menu's swatch is 30×22 and a tile's 56×34;
        each Mode group is one joined box, its modes filling it edge to edge (no padding inside), a full-height divider
        before each but the first, the one in force in the theme's blue; the mockups' sizes."""
        look = ("(() => { const css = e => getComputedStyle(e), box = e => e.getBoundingClientRect(), near = (a, b) => Math.abs(a - b) < 0.5;"
                " const uniq = list => [...new Set(list.map(v => JSON.stringify(v)))].map(v => JSON.parse(v));"
                " const blue = document.body.appendChild(Object.assign(document.createElement('i'), {style: 'background: var(--blue-bg); color: var(--blue)'}));"
                " const groups = [...document.querySelectorAll('.gstate .tseg')], items = groups.flatMap(g => [...g.children]);"
                " const lit = [...document.querySelectorAll('.gstate .tseg > .on')];"
                " return {swatches: uniq([...document.querySelectorAll('.gstate .tsw')].map(s => Math.round(box(s).width) + 'x' + Math.round(box(s).height))),"
                " groups: uniq(groups.map(g => { const r = box(g), top = r.top + g.clientTop, kids = [...g.children];"
                "   return [kids.every(k => near(box(k).top, top) && near(box(k).height, r.height - 2 * g.clientTop))"
                "     && near(kids.reduce((w, k) => w + box(k).width, 0), r.width - 2 * g.clientLeft),"
                "     kids.map(k => css(k).borderLeftStyle + ' ' + css(k).borderLeftWidth).join(', '), css(g).padding, css(g).borderRadius]; })),"
                " lit: lit.length > 0 && lit.every(k => css(k).backgroundColor === css(blue).backgroundColor && css(k).color === css(blue).color),"
                " modes: uniq(items.map(k => [css(k).fontSize, css(k).padding, css(k).borderRadius])),"
                " text: uniq([...document.querySelectorAll('.gstate .tm-tx')].map(t => [css(t.querySelector('b')).fontSize, css(t.querySelector('.hint')).fontSize]))}; })()")
        shown = {}
        for part in ("thememenu", "themetiles"):
            page = self.page(f"/gallery?only={part}&theme=springnight", "document.querySelectorAll('.gstate').length > 0")
            shown[part] = page.js(look)
        self.assertEqual(shown["thememenu"]["swatches"], ["30x22"], "the menu's swatch: wide, its halves side by side")
        self.assertEqual(shown["themetiles"]["swatches"], ["56x34"], "a tile's swatch")
        for part, dividers in (("thememenu", ["none 0px, solid 1px, solid 1px", "none 0px"]),
                               ("themetiles", ["none 0px, solid 1px, solid 1px"])):
            with self.subTest(part=part):
                self.assertEqual(sorted(shown[part]["groups"]), sorted([True, d, "0px", "7px"] for d in dividers),
                                 "one joined box: its modes fill it, a full-height divider before each but the first")
                self.assertTrue(shown[part]["lit"], "the mode in force: the theme's blue on its blue background")
        self.assertEqual(shown["thememenu"]["modes"], [["12px", "3px 9px", "10px"]], "rounded inside the group, as the mockup")
        self.assertEqual(shown["themetiles"]["modes"], [["12.5px", "4px 12px", "10px"]], "Settings' Mode, a little larger")
        self.assertEqual(shown["thememenu"]["text"], [["13px", "11.5px"]], "a family's name and its hint")

    def test_the_model_rows_follow_their_own_width_not_the_window(self):
        """Settings' "Model per review" in a narrow box of a wide window (the gallery's frame, a sheet in a window of
        620 to 800 px): one column, no captions, as on a phone; with room, the label left and the lists in a row under
        their captions."""
        page = self.page("/gallery?only=reviewmodels", "document.querySelectorAll('.gstate').length > 0")
        layout = ("(f => [getComputedStyle(f.querySelector('.mrow')).gridTemplateColumns.split(' ').length,"
                  " getComputedStyle(f.querySelector('.mhead')).display])(document.querySelector('.gstate .field.models'))")
        self.assertGreater(page.js("innerWidth"), 620)
        self.assertEqual(page.js(layout), [1, "none"], "the gallery's 340 px: one column")
        page.js("document.querySelectorAll('.gstate').forEach(f => f.style.width = '720px'); 0")
        self.assertEqual(page.js(layout), [2, "flex"], "with room: two columns, the captions")

    def test_add_a_decision_closes_with_cancel_and_with_esc_and_keeps_nothing(self):
        """My tickets' "Add a decision" (the gallery's opened one): Cancel and Esc in any field close it, back to the
        button, and nothing is posted; the first line says what it is for."""
        page = self.page("/gallery?only=questions", "document.querySelectorAll('.gstate').length > 0")
        state = '[data-state="Add a decision, opened"]'
        opened, again = f"{state} .qadding", f"{state} .qadd .qagain"
        count = lambda: page.js(f"document.querySelectorAll('{opened}').length")
        self.assertIn("A decision made outside Jira", page.js(f"document.querySelector('{opened} .qlbl').textContent"))
        page.click(f"{opened} .abfoot .qcancel")
        self.assertEqual(count(), 0, "Cancel closes the form")
        self.assertEqual(page.js(f"document.querySelector('{again}').textContent"), "Add a decision")
        for field in (".qkeyfield input", "textarea"):
            page.click(again)
            page.js(f"document.querySelector('{opened} {field}').focus(); 0")
            page.key("Escape", 27)
            self.assertEqual(count(), 0, f"Esc in {field} closes it")
        self.assertEqual(page.errors(), [])

    def test_the_repos_slice(self):
        """The rows the list shows: one repo's tab or all, the ones with an error first, "as of" only when stale."""
        page = self.page("/gallery?only=repos", "document.querySelectorAll('.gstate').length > 0")
        rows = page.js("repoList.slice([{name: 'a', url: 'u', prs: [{}, {}], asOf: '2026-10-03T12:00:00Z'},"
                       " {name: 'b', error: 'HTTP 502', stale: true, asOf: '2026-10-03T12:00:00Z', autoReview: false}],"
                       " null, iso => 'at ' + iso.slice(11, 16))")
        unread = {"tone": "grey", "head": "main not read yet", "line": "the next check reads it", "url": ""}
        self.assertEqual(rows, [{"name": "b", "url": "", "error": "HTTP 502", "open": 0, "asOf": "at 12:00", "autoReview": False, "allOn": True,
                                 "ci": unread},
                                {"name": "a", "url": "u", "error": "", "open": 2, "asOf": "", "autoReview": True, "allOn": True,
                                 "ci": unread}],
                         "no Auto-rebase per repo: the switch next to My PRs is for every repo; main not read yet: a grey ring")
        self.assertEqual(page.js("repoList.slice([{name: 'a', host: 'github.example.com', repo: 'acme/a', mainCi: {state: 'green',"
                                 " commit: 'abc'}}], null, String)[0].ci.url"),
                         "https://github.example.com/acme/a/commit/abc/checks", "the dot's link: the row's own repo and host")
        self.assertEqual(page.js("repoList.slice([{name: 'a'}, {name: 'b'}], 'b', String).map(r => r.name)"), ["b"])
        self.assertEqual(page.js("repoList.slice([{name: 'a'}], null, String, false).map(r => r.allOn)"), [False],
                         "Automatic review off for all repos: each row knows, to grey its switch")

    def test_main_s_ci_is_a_dot_before_each_repo_with_its_words_and_a_click_opens_its_check_or_checks(self):
        """specs/main-ci-dot-accepted.png: dim green when main's checks passed, red with a halo when one failed, blue
        while they run, a grey ring when not read yet or main has no checks (ui/cidot/). The hover says what the
        colour means; a click on a red dot opens the failing check's page, on a green or blue one the checks page of
        the commit main was read on (its full sha, the repo's own host), on a grey one nothing."""
        page = self.page("/gallery?only=repos", "document.querySelectorAll('.gstate .cidot').length > 0")
        page.js("window.opened = []; window.open = (...asked) => { opened.push(asked); }; 0")
        self.assertTrue(page.js("matchMedia('(hover: hover)').matches"), "a mouse: a click opens a dot's page")
        when = "iso => 'at ' + iso.slice(11, 16)"
        repo = "{host: 'github.example.com', repo: 'acme/api'}"
        sha = "0123456789abcdef0123456789abcdef01234567"
        checks = f"https://github.example.com/acme/api/commit/{sha}/checks"
        page_url = "https://github.com/acme/api/actions/runs/7"
        red = (f"{{state: 'red', commit: '{sha}', redSince: '2026-10-12T14:02:00Z', failing: [{{name: 'build (ubuntu-latest)',"
               f" url: '{page_url}', at: '2026-10-12T14:02:00Z'}}, {{name: 'lint', url: 'x'}}], readAt: '2026-10-12T14:30:00Z'}}")
        words = {
            "green": (f"{{state: 'green', commit: '{sha}'}}",
                      {"tone": "green", "head": "main green", "line": "its checks passed · click the dot for its checks", "url": checks}),
            "red": (red, {"tone": "red", "head": "main red since at 14:02",
                          "line": "build (ubuntu-latest) failed · click the dot for its page",
                          "url": page_url}),
            "running": (f"{{state: 'running', running: 2, commit: '{sha}'}}",
                        {"tone": "run", "head": "main running", "line": "its checks still run · click the dot for its checks",
                         "url": checks}),
            "green, read before the full sha was kept": ("{state: 'green', sha: '0123456'}",
                                                         {"tone": "green", "head": "main green", "line": "its checks passed", "url": ""}),
            "no checks": (f"{{state: 'none', commit: '{sha}'}}",
                          {"tone": "grey", "head": "no checks on main", "line": "its newest commit has none", "url": ""}),
            "never read": ("null", {"tone": "grey", "head": "main not read yet", "line": "the next check reads it", "url": ""}),
            "a state it does not know": (f"{{state: 'queued', commit: '{sha}'}}", {"tone": "grey", "head": "main not read yet",
                                                                                  "line": "the next check reads it", "url": ""}),
            "a read that failed": (f"{{state: 'green', commit: '{sha}', error: 'HTTP 502', readAt: '2026-10-12T14:30:00Z'}}",
                                   {"tone": "green", "head": "main green",
                                    "line": "its checks passed · click the dot for its checks · as of at 14:30", "url": checks}),
            "never read, its read failed": ("{state: 'unknown', error: 'HTTP 502', readAt: null}",
                                            {"tone": "grey", "head": "main not read yet",
                                             "line": "the next check reads it · its read failed", "url": ""}),
            "red with no check named": ("{state: 'red', failing: []}", {"tone": "red", "head": "main red", "line": "a check failed", "url": ""}),
        }
        for name, (ci, said) in words.items():
            with self.subTest(name):
                self.assertEqual(page.js(f"ciDot.of({ci}, {when}, {repo})"), said)
        self.assertEqual(page.js(f"ciDot.of({{state: 'running', commit: '{sha}'}}, {when}, {{host: 'github.com', repo: 'acme/web'}}).url"),
                         f"https://github.com/acme/web/commit/{sha}/checks", "each repo's own host and name")
        state = ".gstate[data-state=\"main's CI\"]"
        self.assertEqual(page.js(f"[...document.querySelectorAll({json.dumps(state + ' .repo-line')})].map(r =>"
                                 " [r.firstElementChild.className, r.querySelector('.name').textContent])"),
                         [["cidot green", "orders"], ["cidot red", "trading"], ["cidot run", "billing"], ["cidot grey", "platform"],
                          ["cidot grey", "payments"]], "the dot first in each row, before the name")
        tip = f"(t => t && [t.className, t.querySelector('b').textContent, t.querySelector('span').textContent])(document.querySelector({json.dumps(state + ' .citip')}))"
        self.assertIsNone(page.js(tip), "no words until the hover")
        page.hover(state + " .cidot.red")
        self.assertEqual(page.js(tip), ["citip red", "main red since 14:02", "build (ubuntu-latest) failed · click the dot for its page"])
        page.hover(state + " .cidot.green")
        self.assertEqual(page.js(tip), ["citip green", "main green", "its checks passed · click the dot for its checks"],
                         "only the dot under the mouse says its words")
        page.click(state + " .cidot.grey")
        self.assertEqual(page.js("opened"), [], "a grey dot opens nothing")
        page.click(state + " .cidot.red")
        page.click(state + " .cidot.green")
        page.click(state + " .cidot.run")
        main_checks = ["https://github.com/acme/api/commit/" + "c" * 40 + "/checks", "_blank", "noopener"]
        self.assertEqual(page.js("opened"), [["https://github.com/acme/api/actions/runs/1", "_blank", "noopener"], main_checks,
                                             main_checks], "red: the failing check; green and blue: main's commit's checks")
        self.assertEqual(page.errors(), [])

    def test_on_a_phone_a_tap_shows_the_dot_s_words_and_a_second_tap_opens_its_page(self):
        """A phone has no hover (ui/cidot/): a tap shows a dot's words, a second tap on a red dot opens the failing
        check's page, on a green or blue one main's commit's checks, on a grey one nothing; a tap on another dot shows
        only its own words, a tap elsewhere hides them. Real taps: a phone sends mouseenter and focus before the
        click, which must not count as the first tap."""
        page = browser.Browser(self.box, width=390, height=900)
        self.addCleanup(page.close)
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.call("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 1})
        page.open(f"{self.base}/gallery?only=cidot&t={self.token}")
        page.wait("document.querySelectorAll('.gstate .cidot').length > 0")
        self.assertTrue(page.js("matchMedia('(hover: none)').matches"))
        page.js("window.opened = []; window.open = (...asked) => { opened.push(asked); }; 0")
        state = '.gstate[data-state="each colour"]'

        words = (f"[...document.querySelectorAll({json.dumps(state + ' .citip')})].map(t =>"
                 " t.querySelector('b').textContent + ': ' + t.querySelector('span').textContent)")
        page.tap(state + " .cidot.red")
        page.wait(f"{words}.length === 1")
        self.assertEqual(page.js(words), ["main red since 14:02: build (ubuntu-latest) failed · tap the dot again for its page"])
        self.assertEqual(page.js("opened"), [], "the first tap only shows the words")
        page.tap(state + " .cidot.red")
        page.wait("opened.length === 1")
        self.assertEqual(page.js("opened"), [["https://github.com/acme/api/actions/runs/1", "_blank", "noopener"]])
        page.tap(state + " .cidot.green")
        page.wait(f"{words}.join() === 'main green: its checks passed · tap the dot again for its checks'")
        self.assertEqual(len(page.js("opened")), 1, "the first tap only shows the words")
        page.tap(state + " .cidot.green")
        page.wait("opened.length === 2")
        self.assertEqual(page.js("opened")[1], ["https://github.com/acme/api/commit/" + "c" * 40 + "/checks", "_blank", "noopener"])
        page.tap(state + " .cidot.grey")
        page.wait(f"{words}.join() === 'no checks on main: its newest commit has none'")
        page.tap(state + " .cidot.grey")
        page.wait(f"{words}.length === 0")
        self.assertEqual(len(page.js("opened")), 2, "a grey dot's second tap hides its words and opens nothing")
        self.assertEqual(page.errors(), [])

    def test_a_teammate_s_row_has_stages_on_its_title_line_and_no_chevron_when_the_card_is_empty(self):
        """A teammate's PR row (ui/prrow/): Stages at the right end of its second line, right under "…"; "…" stays at
        the right end of the title line; a card with nothing else in it draws its row with no chevron, no button and
        nothing to open; a card that holds something keeps both."""
        page = self.page("/gallery?only=repos", "typeof prRow === 'object'")
        row = page.js("(pr => prRow.row(pr, {kind: 'idle', words: 'Quiet', stages: '<button class=\"stages\">Stages</button>',"
                      " menu: '<span class=\"cbmore\"></span>'}))({repo: 'api', number: 7, title: 'T', url: 'u'})")
        title, menu, stages = row.index('class="title"'), row.index('class="cbmore"'), row.index('class="stages"')
        self.assertLess(title, menu)
        self.assertLess(menu, stages)
        gl1 = row[row.index('class="gl1"'):row.index('class="byline"')]
        byline = row[row.index('class="byline"'):]
        self.assertIn('class="cbmore"', gl1)
        self.assertIn('<span class="gmeta">', byline)
        self.assertIn('class="stages"', byline)
        line = page.js("(pr => (box => [prRow.bare(box), prRow.line(pr, box)])(%s))({repo: 'api', number: 7, title: 'T', url: 'u'})"
                       % json.dumps('<div class="row" id="pr-api-7">' + row + '</div>'))
        self.assertEqual(line[0], True)
        self.assertNotIn('class="caret"', line[1])
        self.assertNotIn("data-oneline", line[1])
        self.assertIn("fcaret none", line[1])
        full = '<div class="row" id="pr-api-7">' + row + '<div class="cardbar">x</div></div>'
        kept = page.js("(pr => [prRow.bare(%s), prRow.line(pr, %s)])({repo: 'api', number: 7, title: 'T', url: 'u'})"
                       % (json.dumps(full), json.dumps(full)))
        self.assertEqual(kept[0], False)
        self.assertIn('class="caret"', kept[1])
        self.assertIn("data-oneline", kept[1])
        _run = lambda code: page.js(f"JSON.parse(JSON.stringify((() => {{\n{code}\n}})()))")
        box = _run(
            "const pr = {repo: 'o/r', number: 4, title: 'Fix login redirect loop when session expires', url: 'https://x/4',"
            " author: 'al', authorName: 'A Very Long Author Display Name'};"
            "const stages = stateMap.reviewLink(pr);"
            "const menu = cardBar.menu('o/r#4', [{act: 'x', label: 'X'}], 'PR #4');"
            "document.body.innerHTML = `<div style='width:620px'>`"
            " + prRow.row(pr, {kind: 'turn', words: 'your comment is open — waiting for author to reply', time: '2h ago', stages, menu})"
            " + prRow.row({...pr, number: 5, title: 'Short'}, {kind: 'wait', words: 'in review', time: '1h ago', stages})"
            " + `</div>`;"
            "const [r1, r2] = [...document.querySelectorAll('.grow')].map(r => ({"
            "  gl1: r.querySelector('.gl1').getBoundingClientRect(),"
            "  by: r.querySelector('.byline').getBoundingClientRect(),"
            "  meta: r.querySelector('.gmeta')?.getBoundingClientRect(),"
            "  st: r.querySelector('.stages').getBoundingClientRect(),"
            "  more: r.querySelector('.cbmore')?.getBoundingClientRect()"
            "}));"
            "return {r1, r2, metaStyle: r1.meta ? getComputedStyle(document.querySelector('.gmeta')).textOverflow : ''};"
        )
        self.assertGreaterEqual(box["r1"]["st"]["top"], box["r1"]["by"]["top"] - 2)
        self.assertGreaterEqual(box["r1"]["st"]["top"], box["r1"]["gl1"]["bottom"] - 2)
        self.assertAlmostEqual(box["r1"]["st"]["right"], box["r1"]["more"]["right"], delta=1.5)
        self.assertAlmostEqual(box["r1"]["st"]["right"], box["r2"]["st"]["right"], delta=1.5)
        self.assertLessEqual(box["r1"]["meta"]["right"], box["r1"]["st"]["left"] + 1)
        self.assertEqual(box["metaStyle"], "ellipsis")
        self.assertEqual(page.errors(), [])

    def test_a_row_s_mark_and_reviewing_now_s_bar(self):
        """Look A (mockups/redesign-rows): a row's mark by whose move it is (ui/prrow/), from a table: amber for you,
        blue while reviewing, the red diamond only while the author has something to fix; Reviewing now's large step
        and its bar (ui/reviewrail/): the lock's detail large, or the current stage's words before the review."""
        page = self.page("/gallery?only=repos", "typeof prRow === 'object' && typeof reviewRail === 'object'")
        marks = page.js("[['me', false], ['ready', false], ['reviewing', false], ['author', true], ['author', false],"
                        " ['done', false], ['skipped', false], ['new-kind', true]].map(([turn, fix]) => prRow.mark(turn, fix))")
        self.assertEqual(marks, ["you", "you", "run", "fix", "idle", "idle", "idle", "idle"])
        self.assertEqual(page.js("prRow.why('Ready', 'Ready in full')"),
                         '<div class="why" title="Ready in full"><i class="mk" aria-hidden="true"></i>Ready</div>')
        alone = page.js("(d => { d.innerHTML = reviewRail.html(null, {step: 2, of: 6, name: 'Code', detail: 'review · reading the code'});"
                        " return [d.querySelector('.bigstep').textContent, !d.querySelector('.rail'), !d.querySelector('.waiting')]; })"
                        "(document.createElement('div'))")
        self.assertEqual(alone, ["Reading the code", True, True], "no stages: the detail's last part alone, large")
        self.assertEqual(page.js("reviewRail.html(null, {})"), "", "no lock, no stages: nothing")
        stages = [{"name": n, "state": st, "words": w} for n, st, w in
                  (("Next check", "done", "seen"), ("Queue", "done", "taken"), ("Get code", "now", "fetching abc1234"),
                   ("Review", "wait", "6 steps"), ("Result", "wait", ""))]
        stages[2]["parts"] = ["now"]
        drawn = page.js(f"(d => {{ d.innerHTML = reviewRail.html({json.dumps(stages)}, {{waiting: 'a worker'}});"
                        " return [d.querySelector('.bigstep').textContent, [...d.querySelectorAll('.rail > li')].map(l => l.className),"
                        " d.querySelectorAll('.rail .bar i').length, d.querySelector('.waiting').textContent]; })(document.createElement('div'))")
        self.assertEqual(drawn, ["Fetching abc1234", ["stg done", "stg done", "stg now", "stg wait", "stg wait"], 0,
                                 "Waiting for: a worker"], "before the review: the current stage's words, large; one whole part each")

    def test_a_running_review_s_large_step_has_a_light_sweeping_across_its_words(self):
        """Item: a band of pale blue light sweeps across the large step's words, left to right, every 2.6 s without
        stopping (mockups/bigstep-motion, A), on Reviewing now's card and under a My PRs row whose review runs. A slow,
        paused or stuck review's line stays still in the title colour, as its bar. The light is a window over a second
        copy of the words that moves by transform ("A Reduce animations switch, and the two costly animations drawn
        cheaply"). The test browser asks for reduced motion, which stops every animation: the page is set to full
        motion here, and the rule is read from the style sheets."""
        page = self.page("/gallery?only=repos", "typeof reviewRail === 'object'")
        page.js("document.documentElement.dataset.motion = 'full'; 0")
        drawn = page.js("""(() => {
          const flat = list => [...list].flatMap(r => r.cssRules ? [r, ...flat(r.cssRules)] : [r]);
          const rules = [...document.styleSheets].flatMap(s => { try { return flat(s.cssRules); } catch (e) { return []; } });
          const frames = name => rules.find(r => r.type === CSSRule.KEYFRAMES_RULE && r.name === name);
          const line = reviewRail.html(null, {detail: "review · checking the description's claims against the code"});
          const boxes = [['lockbox', 'ok'], ['lockbox', 'slow'], ['lockbox', 'paused'], ['lockbox', 'stuck'],
                         ['minerail', ''], ['minerail', 'slow'], ['minerail', 'paused']].map(([kind, level]) => {
            const box = document.body.appendChild(document.createElement('div'));
            box.className = (kind + ' ' + level).trim(); box.innerHTML = line;
            const big = box.querySelector('.bigstep'), sweep = box.querySelector('.sweep'), style = getComputedStyle(sweep);
            return [box.className, big.textContent, style.display === 'block' && style.animationName,
                    getComputedStyle(sweep, '::before').animationName,
                    getComputedStyle(big).backgroundImage]; });
          const sweep = getComputedStyle(document.querySelector('.lockbox.ok .sweep'));
          const words = getComputedStyle(document.querySelector('.lockbox.ok .sweep'), '::before');
          return [boxes, [sweep.animationDuration, sweep.animationTimingFunction, sweep.animationIterationCount,
                          sweep.maskImage || sweep.webkitMaskImage],
                  [words.animationDuration, words.animationTimingFunction, words.animationIterationCount],
                  ['stepsweep', 'stepsweep-words'].map(n => [...frames(n).cssRules].map(f => [f.keyText, f.style.transform]))];
        })()""")
        words = "Checking the description's claims against the code"
        self.assertEqual([box[:4] for box in drawn[0]],
                         [["lockbox ok", words, "stepsweep", "stepsweep-words"], ["lockbox slow", words, False, "none"],
                          ["lockbox paused", words, False, "none"], ["lockbox stuck", words, False, "none"],
                          ["minerail", words, "stepsweep", "stepsweep-words"], ["minerail slow", words, False, "none"],
                          ["minerail paused", words, False, "none"]],
                         "running: the light moves; slow, paused or stuck: still, the words unchanged and drawn once")
        self.assertEqual({box[4] for box in drawn[0]}, {"none"}, "the words are plain text: no gradient painted on them")
        self.assertEqual(drawn[1][:3], ["2.6s", "linear", "infinite"])
        self.assertIn("linear-gradient(100deg", drawn[1][3])
        self.assertEqual(drawn[2], ["2.6s", "linear", "infinite"], "the words move back at the window's own pace, else they drift")
        self.assertEqual(drawn[3], [[["0%", "translateX(-75%)"], ["100%", "translateX(300%)"]],
                                    [["0%", "translateX(75%)"], ["100%", "translateX(-300%)"]]],
                         "the window comes in at the left edge and goes out past the right, at one speed; the words move back")
        self.assertEqual(page.errors(), [])

    def test_the_light_sweep_copy_shares_the_words_grid_cell(self):
        """Bug: in the app's own view (WebKit) the light's copy sat about 4 px above and left of the words, because it was
        placed by its own rules (absolute, inherited padding). Now the words and the light window share .bigstep's one
        grid cell, the window not absolutely placed, so every engine lays the copy out as the words. The copy's box is
        compared with the words' with the animation cancelled, on both surfaces."""
        page = self.page("/gallery?only=repos", "typeof reviewRail === 'object'")
        page.js("document.documentElement.dataset.motion = 'full'; 0")
        seen = page.js("""(() => {
          const line = reviewRail.html(null, {detail: 'review \u00b7 checking the description'});
          return ['lockbox ok', 'minerail'].map(cls => {
            const box = document.body.appendChild(document.createElement('div'));
            box.className = cls; box.style.width = '300px'; box.innerHTML = line;
            const big = box.querySelector('.bigstep'), sweep = box.querySelector('.sweep'), words = big.firstElementChild;
            const grid = getComputedStyle(big), win = getComputedStyle(sweep);
            sweep.getAnimations().forEach(a => a.cancel());
            const w = words.getBoundingClientRect(), s = sweep.getBoundingClientRect();
            return [cls, grid.display, win.position, win.gridRowStart + '/' + win.gridColumnStart,
                    getComputedStyle(words).gridRowStart + '/' + getComputedStyle(words).gridColumnStart,
                    win.paddingTop, Math.abs(s.left - w.left) < .5, Math.abs(s.top - w.top) < .5, words.tagName];
          });
        })()""")
        for cls, display, position, window_cell, words_cell, padding, same_left, same_top, tag in seen:
            with self.subTest(cls):
                self.assertEqual(display, "grid")
                self.assertNotEqual(position, "absolute", "the window is laid out in the grid, not placed on its own")
                self.assertEqual((window_cell, words_cell, padding), ("1/1", "1/1", "0px"), "one cell, no inherited padding")
                self.assertEqual((same_left, same_top, tag), (True, True, "SPAN"), "the copy's box is the words' box")
        self.assertEqual(page.errors(), [])

    def test_a_redrawn_step_line_carries_on_its_sweep(self):
        """Review: a running review's card is drawn again at each step and tool call, and its new step line started the
        sweep from the left edge, mid-pass. Each sweep is set on the page's clock as it starts (ui/reviewrail/
        stepsweep.js), the window and the words in it together: two lines drawn apart sweep in step. The test
        browser's reduced motion is lifted here."""
        page = self.page("/gallery?only=repos", "typeof reviewRail === 'object'")
        page.js("document.documentElement.dataset.motion = 'full';"
                " window.lines = []; window.line = () => { const box = document.body.appendChild(document.createElement('div'));"
                " box.className = 'lockbox ok'; box.innerHTML = reviewRail.html(null, {detail: 'review \u00b7 reading the code'});"
                " lines.push(box.querySelector('.sweep')); };"
                " line(); setTimeout(line, 400); 0")
        page.wait("lines.length === 2 && lines.every(l => l.getAnimations({subtree: true}).length === 2)")
        page.wait("lines.every(l => l.getAnimations({subtree: true}).every(a => a.startTime === 0))")   # without it: each from when it was drawn
        self.assertEqual(page.errors(), [])

    def test_the_cover_says_why_only_when_something_is_wrong(self):
        """Item: back after a minute away, the grey cover ("Reading GitHub…") sat over both columns for the ~15 s of the
        read the return started, every time. Now (ui/cover/, plain functions of the state and the clock) the cards are
        what the last check read: never covered for their age or for a check that runs (the chip says it); the cover
        only when the check could read no repo, the server is down or an update installs."""
        page = self.page("/gallery?only=repos", "typeof cover === 'object'")
        page.js("window.at = Date.parse('2026-10-06T12:00:00Z'); window.iso = s => new Date(at - s * 1000).toISOString();"
                " window.facts = (state, shown) => cover.facts(state, Object.assign({now: at,"
                " when: () => '11:57', ago: () => '3 min ago'}, shown)); 0")
        good = "[{name: 'a', fetchedAt: iso(180)}, {name: 'b', fetchedAt: iso(180)}]"
        for name, state in (("fresh cards", "{fetchedAt: iso(20), repos: [{name: 'a'}]}"),
                            ("cards 3 days old", f"{{fetchedAt: iso(259200), repos: {good}}}"),
                            ("a check that runs", f"{{fetchedAt: iso(180), repos: {good}, watcher: {{checking: true}}}}"),
                            ("no cards yet", "{loading: true, repos: [{name: 'a', error: 'HTTP 500'}]}"),
                            ("one repo of two failed", "{repos: [{name: 'a'}, {name: 'b', error: 'HTTP 500'}]}"),
                            ("an update that waits for reviews", "{fetchedAt: iso(20), repos: [{name: 'a'}], update:"
                             " {behind: 1, app: true, autoWait: {release: 'v9.9.9', jobs: ['api #212']},"
                             " installing: null}}")):
            with self.subTest(name):
                self.assertIsNone(page.js(f"facts({state}, {{}})"))
        self.assertFalse(page.js("cover.readFailed({repos: [{name: 'a'}, {name: 'b', error: 'HTTP 500'}]})"))
        failed = ("{fetchedAt: iso(20), repos: [{error: 'dial tcp: i/o timeout'}], watcher: {interval: 60},"
                  " github: {kind: 'offline', hosts: ['github.example.com'], asOf: iso(180)}}")
        self.assertTrue(page.js(f"cover.readFailed({failed})"))
        self.assertEqual(page.js(f"facts({failed}, {{}})"),
                         {"line": "Can't reach github.example.com · VPN or network?",
                          "sub": "checked again at the next check · last read 11:57 (3 min ago)", "retry": True},
                         "the check could read no repo: at once, Retry is Check now")
        self.assertEqual(page.js(f"facts(Object.assign({failed}, {{watcher: {{interval: 0}}}}), {{}})")["sub"],
                         "press Check now · last read 11:57 (3 min ago)", "Manual")
        self.assertEqual(page.js(f"facts(Object.assign({failed}, {{watcher: {{checking: true}}}}), {{}})"),
                         {"line": "Can't reach github.example.com · VPN or network?",
                          "sub": "checking again now · last read 11:57 (3 min ago)", "spin": True})
        host = "github: {kind: 'offline', hosts: ['github.example.com'], asOf: iso(180), triedAt: %s}"
        press = lambda tried, pressed, extra="": page.js(  # Retry pressed `pressed` s ago; the paused start tried `tried` s ago
            "facts(Object.assign(%s, {%s}), {pressedAt: at - %d * 1000, when: () => '11:59'})" % (
                failed, host % ("iso(%d)" % tried if tried is not None else "null"), pressed))
        self.assertEqual(press(None, 3), {"line": "Can't reach github.example.com · VPN or network?",
                                          "sub": "Checking…", "spin": True}, "pressed, no answer yet: Checking…, no Retry")
        self.assertEqual(press(60, 3)["sub"], "Checking…", "an older try is not the answer")
        self.assertEqual(press(2, 3), {"line": "Can't reach github.example.com · VPN or network?",
                                       "sub": "still can't reach it · 11:59", "retry": True}, "red after the press")
        self.assertEqual(press(None, 31)["sub"], "still can't reach it · 11:59", "no answer in 30 s: the press's time")
        self.assertIsNone(page.js("facts({fetchedAt: iso(20), repos: [{name: 'a'}]}, {pressedAt: at - 3000})"), "green: no cover")
        self.assertEqual(page.js("facts({repos: [{error: 'boom'}]}, {})"),
                         {"line": "The check could not read GitHub", "sub": "checked again at the next check · no cards read yet",
                          "retry": True})
        self.assertEqual(page.js("facts({fetchedAt: iso(20)}, {down: true, downSince: at - 5000, lastOk: at - 5000})"),
                         {"line": "The dashboard is restarting…", "sub": "page not updated since 11:57", "spin": True})
        self.assertEqual(page.js("facts({fetchedAt: iso(20)}, {down: true, downSince: at - 31000, lastOk: at - 31000, inApp: true})"),
                         {"line": "The dashboard stopped", "sub": "Open the app again: this page reconnects by itself.", "log": True})
        self.assertEqual(page.js("facts({fetchedAt: iso(20), update: {installing: {version: 'v9.9.9', app: true}}}, {})"),
                         {"line": "Updating to v9.9.9", "sub": "the app restarts by itself to finish", "spin": True})

    def test_a_settings_row_says_what_save_says_and_only_on_itself(self):
        """Item: one mistake in a rule or a group turned the whole Rules block red, and the red stayed until a Save.
        Now each row of Settings' lists is checked as you type by the rule Save applies (ui/rowcheck/, plain
        functions of the table bin/settings/rows.py sends): each row gets Save's words, Save names the row it is about
        ("rules.1" or "groups.ops", never "rules"), and the page points at the control at fault."""
        page = self.page("/gallery?only=repos", "typeof rowCheck === 'object'")
        page.js("window.both = async (change, mine) => { const got = await api.get('/api/config'), rules = got.rowRules;"
                " const saved = await api.post('/api/config', {config: Object.assign({}, got.config, change), check: true});"
                " return [mine(rules), saved.errors]; }; 0")
        web = {"web": ["mia"]}
        for name, change, mine, field, said, at in (
                ("a group's name", {"groups": {"@web": ["mia"]}}, "r => rowCheck.group('@web', ['mia'], r)", "groups.@web",
                 'group name "@web": 1 to 60 characters, no comma, not starting with @', "name"),
                ("a group's login", {"groups": dict(web, ops=["b@d"])}, "r => rowCheck.group('ops', ['b@d'], r)", "groups.ops",
                 "group ops: not a GitHub login: b@d", "add"),
                ("a group with no login", {"groups": {"ops": []}}, "r => rowCheck.group('ops', [], r)", "groups.ops",
                 "group ops: add at least one login", "add"),
                ("a rule's login", {"rules": [{"author": "lena", "review_level": "none"}, {"author": "b@d", "review_level": "none"}]},
                 "r => rowCheck.rule({author: 'b@d', review_level: 'none'}, 1, {}, r)", "rules.1", "rule 1: not a GitHub login: b@d", "who"),   # on top
                ("a rule's group", {"rules": [{"group": "nobody", "review_level": "none"}]},
                 "r => rowCheck.rule({group: 'nobody', review_level: 'none'}, 1, {}, r)", "rules.0", "rule 1: no group named nobody", "who"),
                ("a login and a group", {"groups": web, "rules": [{"author": "lena", "group": "web", "review_level": "none"}]},
                 "r => rowCheck.rule({author: 'lena', group: 'web', review_level: 'none'}, 1, {web: ['mia']}, r)", "rules.0",
                 "rule 1: a login or a group, not both", "who"),
                ("a rule that sets nothing", {"rules": [{"author": "lena"}]}, "r => rowCheck.rule({author: 'lena'}, 1, {}, r)",
                 "rules.0", "rule 1: set what it changes (review level, approval or conflicts)", "review_level"),
                ("a rule on nobody", {"rules": [{"auto_approve": True}]}, "r => rowCheck.rule({auto_approve: true}, 1, {}, r)",
                 "rules.0", "rule 1: pick a repo, a login or a group (for everyone, use the settings above)", "repo")):
            with self.subTest(name):
                mine, saved = page.js(f"both({json.dumps(change)}, {mine})")
                self.assertEqual(saved, {field: said}, "Save names the row, and only it")
                self.assertEqual(mine, {"text": said, "at": at}, "the page says what Save says, at its control")
        self.assertIsNone(page.js("api.get('/api/config').then(({rowRules: r}) => rowCheck.rule({author: 'lena', review_level: 'none'}, 1, {}, r))"))
        self.assertIsNone(page.js("api.get('/api/config').then(({rowRules: r}) => rowCheck.group('web team', ['mia', 'ci[bot]'], r))"))
        repos = page.js("api.get('/api/config').then(d => d.config.repos)")
        twice = [repos[0], dict(repos[-1], name=repos[0].get("name") or repos[0]["repo"].split("/")[-1])]
        for name, given, wanted in (("a name taken above", repos + twice[1:], [None] * len(repos) + [{"text": "short name must be unique, letters/digits/dashes", "at": "name"}]),
                                    ("not owner/name", [dict(repos[0], repo="api")], [{"text": "owner/name", "at": ""}]),
                                    ("its host", [dict(repos[0], host="git hub")], [{"text": "host must be a host name", "at": "host"}])):
            with self.subTest(name):
                mine, saved = page.js(f"both({json.dumps({'repos': given})}, r => rowCheck.repos({json.dumps(given)}, r))")
                self.assertEqual(mine, wanted)
                self.assertEqual(saved, {f"repos.{i}": problem["text"] for i, problem in enumerate(wanted) if problem},
                                 "Save says the same, on the same row")

    def test_a_rules_repo_follows_a_rename_and_says_when_it_is_no_longer_watched(self):
        """Item: "changing the alias of a repo doesn't change it instantly in the list for rules". A rule's repo
        dropdown (ui/rulerepo/) keeps the repo it means while the repos are edited: a rename shows at once and is what
        Save writes; an owner/name written by hand stays as written; a repo no longer watched stays, in red, and comes
        back as it was with Undo, never through a name being typed; a form drawn again unsaved keeps each rule's repo."""
        page = self.page("/gallery?only=repos", "typeof ruleRepo === 'object'")
        page.js("window.pick = (given, ...lists) => { const word = document.createElement('button'); word.dataset.dd = '';"
                " [word.dataset.given, word.dataset.meant] = [].concat(given, '');"
                " lists.forEach(list => ruleRepo.follow([word], ruleRepo.watched(list, 'github.com')));"
                " return [word.value, dropdown.chosen(word).label, word.classList.contains('unwatched')]; }; 0")
        shop, api = "{repo: 'acme/shop', name: 'shop'}", "{repo: 'acme/api'}"
        renamed, gone = "{repo: 'acme/shop', name: 'shop2'}", "(no longer watched)"
        for name, given, lists, wanted in (
                ("a rename", "shop", [f"[{shop}, {api}]", f"[{renamed}, {api}]"], ["shop2", "shop2", False]),
                ("owner/name by hand", "acme/shop", [f"[{shop}]", f"[{renamed}]"], ["acme/shop", "shop2", False]),
                ("host/owner/name by hand", "github.com/acme/shop", [f"[{shop}]", f"[{renamed}]"], ["github.com/acme/shop", "shop2", False]),
                ("any case", "SHOP", [f"[{shop}]"], ["SHOP", "shop", False]),
                ("a name left empty", "api", [f"[{api}]"], ["api", "api", False]),
                ("any repo", "", [f"[{shop}]", f"[{renamed}]"], ["", "Any repo", False]),
                ("stopped", "shop", [f"[{shop}, {api}]", f"[{api}]"], ["shop", f"shop {gone}", True]),
                ("stopped, then Undo", "shop", [f"[{shop}, {api}]", f"[{api}]", f"[{shop}, {api}]"], ["shop", "shop", False]),
                ("renamed, then stopped", "shop", [f"[{shop}]", f"[{renamed}]", "[]"], ["shop2", f"shop2 {gone}", True]),
                ("never watched", "old", [f"[{api}]"], ["old", f"old {gone}", True]),
                ("stopped, another repo typed through its name", "shop",
                 [f"[{shop}, {api}]", f"[{api}]", "[{repo: 'acme/api', name: 'shop'}]", "[{repo: 'acme/api', name: 'shop2'}]"],
                 ["shop", f"shop {gone}", True]),
                ("never watched, another repo typed to its name", "old", [f"[{api}]", "[{repo: 'acme/api', name: 'old'}]"],
                 ["old", f"old {gone}", True]),
                ("never watched, then added", "old", [f"[{api}]", f"[{api}, {{repo: 'acme/old'}}]"], ["old", "old", False]),
                ("drawn again unsaved, stopped", ["shop2", "acme/shop"], [f"[{api}]"], ["shop2", f"shop2 {gone}", True]),
                ("drawn again unsaved, then Undo", ["shop2", "acme/shop"], [f"[{api}]", f"[{renamed}, {api}]"], ["shop2", "shop2", False]),
                ("drawn again unsaved, two of one name", ["web", "acme/web"],
                 ["[{repo: 'acme/api', name: 'web'}, {repo: 'acme/web'}]", f"[{api}, {{repo: 'acme/web'}}]"], ["web", "web", False])):
            with self.subTest(name):
                self.assertEqual(page.js(f"pick({json.dumps(given)}, {', '.join(lists)})"), wanted)
        self.assertEqual(page.js(f"ruleRepo.options('shop', {{repo: 'acme/shop', value: 'shop'}}, ruleRepo.watched([{renamed}, {api}], 'github.com'))"
                                 ".map(o => [o.value, o.label])"), [["", "Any repo"], ["shop2", "shop2"], ["api", "api"]],
                         "the renamed repo once, under its new name")

    def test_a_cards_auto_fix_shows_on_every_card_while_enable_auto_fix_is_on(self):
        """Item: "Auto-fix on each My PRs card is a toggle that stays on for that PR"; then (2026-10-20) "your own PRs
        always show their switches". With Enable Auto-fix on (the server sends autoFix), each card has its own switch,
        on or off, with findings or none; never with Enable Auto-fix off, nor on the phone (local false)."""
        page = self.dashboard()

        def slot(on, local):
            pr = {"repo": "api", "number": 199, "autoFix": None if on is None else {"on": on}}
            return page.js(f"autofixUi.slot({json.dumps(pr)}, {json.dumps(local)})")

        shown = '<span class="fixslot" data-autofix-card="api#199"></span>'
        self.assertEqual(slot(False, True), shown, "off, nothing open: there, to turn on")
        self.assertEqual(slot(True, True), shown, "on: there, to turn off")
        self.assertEqual(slot(None, True), "", "Enable Auto-fix off")
        self.assertEqual(slot(True, False), "", "the phone")
        marked = json.dumps([{"id": mark, "mark": mark} for mark in ("done", "not relevant", "fixed locally")])
        self.assertEqual(page.js(f"[anyOpen(null), anyOpen({{}}), anyOpen({{findings: {marked}}}),"
                                 f" anyOpen({{findings: [{{id: 'f1', mark: 'done'}}, {{id: 'f2', mark: ''}}]}})]"),
                         [False, False, False, True], "open: a finding not marked yet")

    def test_a_cards_controls_are_in_one_bar_and_each_findings_two_on_one_row(self):
        """Item: "A PR card's controls in one bar on top; each finding's two on one row under it". The maintainer:
        "buttons are all over the place"; then, on the card-structure mockup (2026-10-08), the buttons on the opened
        row's last line. A My PRs card's buttons are in one bar under its findings and status lines: none on its
        title line, in a status line or at its foot. ⋯ holds the rare ones (Copy all, Send all, Reopen terminal, Export); its menu floats
        over the card (its height stays), opens upward near the window's bottom, stays open across a redraw, closes on
        Escape and on a click outside, and the arrows move in it. Each finding opened: its text first, then one row:
        where and Send to my session on the left, its mark and Copy as prompt on the right; its fix last, in its fold
        (part 3 of "My PRs' opened card says whose move it is")."""
        page = self.dashboard(height=1200)   # the card in four parts is about 600 px tall: at 900 its ⋯ sits at the
        # window's bottom, where the menu opens upward (checked later in this test)
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("""window.setMine = () => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, autoFix: {on: false},
              wait: {ticket: 'api#' + one.number, mark: null},   // its story known: Waits for someone… in ⋯
              ready: {ready: false, approval: false, headsUp: [], missing: [{point: 1, kind: 'findings', say: '1 finding · the review', owner: 'the review'}],
                line: {state: 'not', left: 1, checks: false, items: [{point: 1, kind: 'findings', say: '1 finding · the review', owner: 'the review'}]}},   // the Not ready fold lists f1
              past: {session: 's-1', head: 'abc1234', at: '2026-10-07T10:00:00Z', ended: 'session ended: nothing to answer'},
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: [{id: 'f1', file: 'a.py',
                line: 1, problem: 'The retry never stops.', fix: 'for attempt in range(3):'}]}})];
            tab = MINE_TAB; renderPrs(); return 0; }; setMine()""")
        card = "document.querySelector('.minecard')"
        self.assertEqual(page.js(f"(c => [c.classList.contains('open'), [...c.children].map(e => e.className.split(' ')[0])"
                                 f".filter(n => ['rfold', 'mreview', 'cardbar'].includes(n))])({card})"),
                         [True, ["rfold", "mreview", "cardbar"]],
                         "the bar last, under the Not ready fold and the review (mockups/cardparts)")
        self.assertEqual(page.js(f"[...{card}.querySelector('.mreview .rvline').children].map(e => e.className.split(' ')[0])"),
                         ["mfacts", "meta", "meta", "pushhint"],
                         "no steps here: the review's facts, its session, what starts the next review, one line last in Review")
        self.assertEqual(page.js(f"(c => ['.top button:not(.caret)', '.rvline button', '.mrrow button:not(.mrtoggle)']"
                                 f".map(sel => c.querySelectorAll(sel).length))({card})"), [0, 0, 0],
                         "no button on the title line, in the review's line or by a part's name")
        bar = f"{card}.querySelector('.cardbar')"
        self.assertEqual(page.js(f"(b => [!!b.querySelector('.cbleft [data-autofix-pr]'),"
                                 f" [...b.querySelectorAll('.acts > .linkbtn')].map(e => e.textContent),"
                                 f" b.querySelector('.acts').lastElementChild.className.split(' ')[0],"
                                 f" [...b.querySelectorAll('.cbmenu button')].map(e => [e.textContent, e.getAttribute('role')]),"
                                 f" b.querySelector('.cbmenu').hidden, b.querySelector('[data-cardmenu]').title])({bar})"),
                         [True, ["Review now"], "cbmore",
                          [["Copy all as prompt", "menuitem"], ["Send all to my session", "menuitem"], ["Reopen terminal", "menuitem"],
                           ["Export", "menuitem"], ["Waits for someone…", "menuitem"]], True,
                          "More: Copy all as prompt, Send all to my session, Reopen terminal, Export, Waits for someone…"],
                         "Auto-fix left; Review now, then ⋯ right, its menu folded; Copy all and Send all are in it")
        more, menu = f"{bar}.querySelector('[data-cardmenu]')", f"{bar}.querySelector('.cbmenu')"
        tall = page.js(f"{card}.getBoundingClientRect().height")
        page.click(".minecard [data-cardmenu]")
        self.assertEqual(page.js(f"[{menu}.hidden, {more}.getAttribute('aria-expanded'), {card}.getBoundingClientRect().height,"
                                 f" {menu}.getBoundingClientRect().top >= {more}.getBoundingClientRect().bottom,"
                                 f" {card}.classList.contains('cbopen'), document.activeElement.textContent]"),
                         [False, "true", tall, True, True, "Copy all as prompt"],
                         "open under ⋯, over the card and the next ones: the card keeps its height; the focus on its "
                         "first item (the Mac app's view does not focus a clicked button)")
        page.js("renderPrs(); 0")
        self.assertFalse(page.js(f"{menu}.hidden"), "a status read draws the cards again: the menu stays open")
        page.js(f"{card}.querySelector('.mstrip').click(); 0")
        self.assertEqual(page.js(f"[{menu}.hidden, {more}.getAttribute('aria-expanded'), {card}.classList.contains('cbopen')]"),
                         [True, "false", False], "a click outside closes it")
        page.click(".minecard [data-cardmenu]")
        page.click(".minecard .cbmenu [data-export]")
        self.assertEqual(page.js(f"[{menu}.hidden, document.activeElement === {more}]"), [True, True],
                         "an item closes the menu and gives the focus back to ⋯, never to the page")
        key = lambda target, name: page.js(f"{target}.dispatchEvent(new KeyboardEvent('keydown', {{key: '{name}', bubbles: true}})); 0")  # noqa: E731
        focused = "document.activeElement.textContent"
        page.js(f"{more}.focus(); 0")
        key(more, "ArrowDown")
        self.assertEqual(page.js(f"[{menu}.hidden, {focused}]"), [False, "Copy all as prompt"], "↓ on ⋯ opens it on its first item")
        for name, why in (("Send all to my session", "the arrows move in it"), ("Reopen terminal", ""), ("Export", ""), ("Waits for someone…", ""),
                          ("Copy all as prompt", "and go round")):
            key("document.activeElement", "ArrowDown")
            self.assertEqual(page.js(focused), name, why)
        key("document.activeElement", "Escape")
        self.assertEqual(page.js(f"[{menu}.hidden, document.activeElement === {more}, document.getElementById('dialog').classList.contains('open')]"),
                         [True, True, False], "Escape closes it and gives the focus back to ⋯; nothing else closes or opens")
        page.js(f"(c => c.style.marginTop = Math.max(0, innerHeight - c.querySelector('.cardbar').getBoundingClientRect().bottom - 12) + 'px')({card}); 0")
        page.click(".minecard [data-cardmenu]")
        self.assertEqual(page.js(f"[{menu}.classList.contains('up'), {menu}.getBoundingClientRect().bottom <= {more}.getBoundingClientRect().top]"),
                         [True, True], "near the window's bottom it opens upward")
        key("document.activeElement", "Escape")
        page.js("setMine(); 0")
        page.js(f"{self.OPEN_ROW}('.minecard .fside')")   # the finding's row of the Open part, opened
        row = f"{card}.querySelector('#fside-' + state.myPrs[0].repo + '-' + state.myPrs[0].number + '-f1')"
        tags = "(e => [...e.children].map(c => c.tagName.toLowerCase() + (c.dataset.copyId ? ':copy' : c.dataset.mark ? ':mark' : c.dataset.threadSend ? ':send' : '')))"
        self.assertEqual(page.js(f"(r => [{tags}(r), {tags}(r.querySelector('.fend')),"
                                 f" !!(r.closest('.finding').querySelector('.ftext').compareDocumentPosition(r) & Node.DOCUMENT_POSITION_FOLLOWING),"
                                 f" !!(r.compareDocumentPosition(r.closest('.finding').querySelector('.ffold')) & Node.DOCUMENT_POSITION_FOLLOWING)])({row})"),
                         [["a", "button:send", "span"], ["button:mark", "button:copy"], True, True], "its text first, then the row, its fix last")
        self.assertEqual(page.js(f"(r => {{ const [where, told] = [...r.children].map(e => e.getBoundingClientRect()), box = r.getBoundingClientRect(),"
                                 f" [mark, copy] = [...r.querySelector('.fend').children].map(e => e.getBoundingClientRect());"
                                 f" return [Math.abs(mark.top + mark.height / 2 - (copy.top + copy.height / 2)) < 4, where.left - box.left < 4, told.left > where.right,"
                                 f" box.right - copy.right < 4, mark.left > told.right, r.closest('.finding').querySelector('.ftext').getBoundingClientRect().bottom <= box.top]; }})({row})"),
                         [True, True, True, True, True, True], "where, then Send to my session, on the left; the mark and Copy as prompt on one row at the right, under the text")
        theirs = ("(() => { const d = document.createElement('div'); d.innerHTML = cardOf(Object.assign(tourPr(), {turn: 'ready', past:"
                  " {session: 's-2', head: 'abc1234', at: '2026-10-07T10:00:00Z'}})); const c = d.firstElementChild;"
                  " return [c.querySelectorAll('.top button').length, c.querySelectorAll('.bgline button').length,"
                  " [...c.querySelectorAll('.cardbar .acts > .linkbtn')].map(e => e.textContent)[0],"
                  " [...c.querySelectorAll('.cbmenu button')].map(e => e.textContent)]; })()")
        self.assertEqual(page.js(theirs), [0, 0, "Approve", ["Reopen terminal", "Export"]],
                         "others' PRs' cards follow the same rule with their own actions")
        # a review whose findings stand dropped your approval at its head: the line says so, Approve again in the bar
        dropped = ("(() => { const p = Object.assign(tourPr(), {turn: 'author', head: 'abc1234', approvalDropped: 'abc1234'}),"
                   " d = document.createElement('div'); d.innerHTML = cardOf(p); const c = d.firstElementChild,"
                   " b = c.querySelector('.cardbar .acts > [data-approve]');"
                   " return [[...c.querySelectorAll('.bgline .result.amber')].map(e => e.textContent),"
                   " b && [b.textContent, b.dataset.approve === p.repo + '#' + p.number, b.dataset.head]]; })()")
        self.assertEqual(page.js(dropped), [["Your approval of abc1234 was dropped by this review: its findings stand"],
                                            ["Approve again", True, "abc1234"]])
        self.assertEqual(page.js(dropped.replace("approvalDropped: 'abc1234'", "approvalDropped: null")), [[], None],
                         "nothing dropped: neither")
        self.assertEqual(page.js("approveButton.again(Object.assign(tourPr(), {turn: 'reviewing', approvalDropped: 'abc1234'}), locks)"), "",
                         "a review runs on it: its press would be refused")
        self.assertEqual(page.errors(), [])

    def test_what_needs_your_call_shows_plainly_and_push_by_itself_says_what_it_did(self):
        """Item: "Auto-fix pushes once everything is settled; what waits for your call shows plainly." A card with a
        call (pr.calls: a finding gone to you, a push only you can clear) ends its first line with an amber "needs
        your call" (· 2 for more), opens and comes first in My PRs, newest first; the header's "Needs you · N" counts
        them and goes to the first card; with nothing waiting, no link. Under the findings the push line says why the
        push waits (amber when it needs you); beside the PR's Auto-fix on, its Auto-push switch."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("""(() => { const one = state.myPrs[0], at = h => new Date(Date.now() - h * 3600e3).toISOString();
            const review = {head: one.head, reviewedAt: at(9), summary: 'One gap left.', fixed: [], findings: [{id: 'f1',
              file: 'src/a.py', line: 3, problem: 'The retry never stops.', fix: '', mark: '', since: 'earlier', link: one.url}]};
            const call = {key: 'call:f1', id: 'f1', text: 'f1: a position repeated'}, why = 'not pushed: changes in src/db.py';
            const pr = (number, hours, extra) => Object.assign({}, one, {number, current: true, queued: null, background: null,
              behindMain: null, startsByItself: false, review, activeAt: at(hours), calls: [], fixPush: null}, extra);
            window.setCalls = (waiting = true) => {
              state.myPrs = [pr(21, 1, {}), pr(22, 5, {calls: waiting ? [call] : []}), pr(23, 3, {calls: waiting
                ? [call, {key: 'push:ab', id: '', text: why}] : [], autoFix: {on: true},
                fixPush: {on: true, ready: false, line: {text: why, needs: true}}})];
              tab = MINE_TAB; renderPrs(); renderHeader(); return 0; };
            return 0; })()""")
        order = "[...document.querySelectorAll('.minecard')].map(c => c.id.replace('mine-api-', ''))"
        self.assertEqual(page.js(f"setCalls(), {order}"), ["23", "22", "21"], "what needs your call first, newest first")
        tag = "(document.querySelector('#mine-api-%s > .top .needscall') || {}).textContent || ''"
        self.assertEqual(page.js(f"setCalls(), [{tag % 23}, {tag % 22}, {tag % 21}]"),
                         ["needs your call · 2", "needs your call", ""], "at the end of the first line")
        self.assertEqual(page.js("setCalls(), ['22', '23'].map(n => document.getElementById('mine-api-' + n).classList.contains('open'))"),
                         [True, True])
        link = "document.querySelector('#needsYou .needsyou')"
        self.assertEqual(page.js(f"setCalls(), [{link}.textContent, {link}.getAttribute('href')]"),
                         ["Needs you · 3", "#my-prs/api/23"], "the header counts every call and goes to the first card")
        self.assertEqual(page.js("setCalls(), [document.querySelector('#mine-api-23 .pushline.needs').textContent,"
                                 " !!document.querySelector('#mine-api-23 [data-autopush-pr]')"
                                 " && document.querySelector('#mine-api-23 [data-autopush-pr]').checked]"),
                         ["not pushed: changes in src/db.py", True], "why it waits, and the switch beside Auto-fix")
        self.assertEqual(page.js(f"setCalls(false), [{link}, {tag % 22}]"), [None, ""], "nothing waits: no link, no tag")
        self.assertEqual(page.errors(), [])

    def test_push_follows_fix_in_the_flow_and_off_hides_every_card_s_auto_push(self):
        """Item: "Push by itself is Auto-push, with Enable Auto-push next to the My PRs title", then "My PRs' switches
        as one flow". Push (Enable Auto-push) is the flow's step after Fix, greyed and locked while Fix is off; off,
        no card shows its Auto-push (its own state kept for on again); the card's switch is named Auto-push; no "Push
        by itself" in the page, the help or the tour."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("""(() => { const one = state.myPrs[0];
            const review = {head: one.head, reviewedAt: new Date().toISOString(), summary: 'One gap left.', fixed: [],
              findings: [{id: 'f1', file: 'src/a.py', line: 3, problem: 'The retry never stops.', fix: '', mark: '',
              since: 'earlier', link: one.url}]};
            window.setPush = (fix, push, own = false) => {
              state.autoFix = {on: fix}; state.autoPush = {on: push};
              state.myPrs = [Object.assign({}, one, {number: 23, current: true, queued: null, background: null,
                behindMain: null, review, calls: [], autoFix: fix ? {on: true} : null,
                fixPush: fix ? {on: own, ready: false, line: null} : null})];
              tab = MINE_TAB; renderPrs(); return 0; };
            return 0; })()""")
        title = "document.querySelector('[data-switch=auto-push]')"
        card = "document.querySelector('#mine-api-23 [data-autopush-pr]')"
        self.assertEqual(page.js(f"setPush(true, true), [{title}.checked, {title}.disabled,"
                                 f" {title}.closest('.flowstep').previousElementSibling"
                                 f" === document.querySelector('[data-switch=auto-fix]').closest('.flowstep'),"
                                 f" {title}.closest('.switch').querySelector('b').textContent,"
                                 f" {title}.closest('.switch').querySelector('.swhelp').dataset.help]"),
                         [True, False, True, "Push", "auto_push"], "after Fix in the flow, its name says what it does")
        self.assertEqual(page.js(f"setPush(true, true), [!!{card}, {card}.checked, {card}.closest('.switch').textContent,"
                                 f" {card}.closest('.switch').querySelector('.swhelp').dataset.help]"),
                         [True, False, "Auto-push?", "pr_auto_push"], "the card's, as you left it")
        self.assertEqual(page.js(f"setPush(true, false), [!!{title}, {title}.checked, !!{card}]"), [True, False, False],
                         "Enable Auto-push off: no card shows its Auto-push")
        self.assertEqual(page.js(f"setPush(true, true, true), [!!{card}, {card}.checked]"), [True, True],
                         "on again: each card's as you left it")
        self.assertEqual(page.js(f"setPush(false, true), [!!{title}, {title}.checked, {title}.disabled,"
                                 f" {title}.closest('.flowstep').classList.contains('locked'), !!{card}]"), [True, True, True, True, False],
                         "Fix off: Push shows greyed, as you left it, and cannot be turned; no card's")
        self.assertEqual(page.js("setPush(true, true), [document.documentElement.outerHTML, JSON.stringify(TOUR)]"
                                 ".filter(text => /push by itself/i.test(text)).length"), 0, "the page and the tour")
        self.assertEqual(page.errors(), [])

    def test_every_band_lists_its_cards_newest_first_with_the_repos_mixed(self):
        """The maintainer: "sort pr cards by recency, newest on top, not by tab order". Each band lists its cards by
        their PR's last activity (activeAt), newest on top, the repos mixed, on All and on a repo's tab; an unknown
        time goes last; a push moves a card to the top of its band; the card's age is that time. My PRs keeps its
        groups (what needs you first), newest first inside each."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        # set again before each look (a status read replaces them); hours ago, null: not known
        page.js("""(() => { const at = h => h === null ? null : new Date(Date.now() - h * 3600e3).toISOString().replace(/\\.\\d+Z$/, 'Z');
            const seed = Object.fromEntries(state.repos.map(r => [r.name, r.prs[0]])), one = state.myPrs[0];
            window.setBands = (moved = {}) => {
              const pr = (name, number, turn, hours) => Object.assign({}, seed[name], {number, turn, title: 'PR ' + number,
                activeAt: at(number in moved ? moved[number] : hours), background: null, queued: null, lock: null, claim: null, past: null});
              const repo = name => state.repos.find(r => r.name === name);
              repo('api').prs = [pr('api', 1, 'me', 5), pr('api', 2, 'me', 1), pr('api', 3, 'author', 30), pr('api', 4, 'done', 2)];
              repo('web').prs = [pr('web', 5, 'me', 3), pr('web', 6, 'author', 0.5), pr('web', 7, 'done', 20), pr('web', 8, 'me', null)];
              bandFold.set('done', false); renderPrs(); return 0; };   // Quiet opened: it starts folded
            window.setMine = () => {
              const review = problems => ({head: one.head, reviewedAt: at(9), summary: 'One gap left.', fixed: [], findings: problems.map((p, i) =>
                ({id: 'f' + i, file: 'src/a.py', line: 3, problem: p, fix: '', mark: '', since: 'earlier', link: one.url}))});
              const pr = (number, hours, extra) => Object.assign({}, one, {number, ready: null, current: true, queued: null, background: null,
                behindMain: null, startsByItself: false, review: review([]), activeAt: at(hours)}, extra);
              state.myPrs = [pr(11, 4, {}), pr(12, 1, {}), pr(13, 2, {review: null, current: false}),
                pr(14, 6, {review: review(['The retry never stops.'])}), pr(15, 1.5, {review: review(['The limit is off by one.'])})];
              renderPrs(); return 0; };
            return 0; })()""")
        bands = ("Object.fromEntries([...document.querySelectorAll('#prs .band')].map(b => [b.dataset.band,"
                 " [...b.querySelectorAll('.card, .row, .onerow')].map(c => c.id.replace('pr-', ''))]))")
        self.assertEqual(page.js(f"tab = 'all', setBands(), {bands}"),
                         {"me": ["api-2", "web-5", "api-1", "web-8"], "author": ["web-6", "api-3"],
                          "done": ["api-4", "web-7"]}, "newest first in every band, the repos mixed, unknown last")
        self.assertEqual(page.js("setBands(), [document.querySelector('#pr-api-2 .gmeta .age').textContent,"
                                 " document.querySelector('#pr-api-2 .gmeta .age').dataset.age"
                                 " === state.repos.find(r => r.name === 'api').prs[1].activeAt,"
                                 " document.querySelector('#pr-api-3 .gmeta .age').classList.contains('old'),"
                                 " !document.querySelector('#pr-web-8 .gmeta .age')]"),
                         ["1 h", True, True, True], "the row's time is its last activity, on its second line; none when not known")
        self.assertEqual(page.js(f"setBands({{1: 0}}), {bands}")["me"], ["api-1", "api-2", "web-5", "web-8"],
                         "a push moves a card to the top of its band")
        self.assertEqual(page.js(f"tab = 'web', setBands(), {bands}"),
                         {"me": ["web-5", "web-8"], "author": ["web-6"], "done": ["web-7"]}, "a repo's tab")
        self.assertEqual(page.js("tab = MINE_TAB, setMine(), [...document.querySelectorAll('.minecard')].map(c => c.id.replace('mine-api-', ''))"),
                         ["15", "14", "13", "12", "11"], "what needs you first, then not reviewed, then clean: newest first in each")
        self.assertEqual(page.errors(), [])

    def test_queued_is_its_own_band_after_reviewing_now_in_queue_order(self):
        """The maintainer, 2026-10-22: Queued is its own band, apart from Your turn; it keeps the queue's order."""
        page = self.dashboard()
        page.js("""(() => { const seed = state.repos.find(r => r.name === 'api').prs[0];
            window.setQueue = (queuedToo = true) => {
              const pr = (number, turn, extra) => Object.assign({}, seed, {number, turn, title: 'PR ' + number, background: null,
                queued: null, lock: null, claim: null, past: null, activeAt: new Date(Date.now() - number * 3600e3).toISOString()}, extra);
              const queued = (number, place) => pr(number, 'queued', {queued: {why: 'auto', place, at: new Date().toISOString()}});
              state.repos.find(r => r.name === 'api').prs = [pr(1, 'me'), pr(2, 'reviewing', {liveLock: true, lock: {step: 2, of: 6, name: 'Reading'}}),
                pr(5, 'author')].concat(queuedToo ? [queued(3, 2), queued(4, 1), queued(6, 3)] : []);
              state.repos.filter(r => r.name !== 'api').forEach(r => { r.prs = []; });
              tab = 'all'; renderPrs(); return 0; };
            return 0; })()""")
        bands = ("[...document.querySelectorAll('#prs .band')].map(b => [b.dataset.band,"
                 " [...b.querySelectorAll('.card, .row')].map(c => c.id.replace('pr-api-', ''))])")
        self.assertEqual(page.js(f"setQueue(), {bands}"),
                         [["me", ["1"]], ["reviewing", ["2"]], ["queued", ["4", "3", "6"]], ["author", ["5"]]],
                         "after Reviewing now, in queue order (not newest first); Your turn keeps only what you move on")
        self.assertEqual(page.js("document.querySelector('.band.queued h2').textContent"), "Queued3Fold", "its name and its count")
        self.assertEqual(page.js("setQueue(false), [...document.querySelectorAll('#prs .band')].map(b => b.dataset.band)"),
                         ["me", "reviewing", "author"], "no queued PR, no band")
        self.assertEqual(page.errors(), [])

    LONG = """(() => { const seed = state.repos.flatMap(r => r.prs).find(p => p.number === 77);
        const at = h => new Date(Date.now() - h * 3600e3).toISOString();
        window.setLong = (author = 6, me = 6, reviewing = 0) => {     // set again before each look: a status read replaces them
          const pr = (number, turn, hours) => Object.assign({}, seed, {repo: 'web', number, turn, title: 'PR ' + number,
            activeAt: at(hours), reason: 'Waiting on the author', changesRequested: false, mergeable: 'MERGEABLE',
            ci: {state: 'green'}, background: null, queued: null, lock: null, claim: null, past: null});
          state.repos.forEach(r => { r.prs = []; });
          state.repos.find(r => r.name === 'web').prs = Array.from({length: me}, (_, i) => pr(100 + i, 'me', i))
            .concat(Array.from({length: author}, (_, i) => pr(200 + i, 'author', i)))
            .concat(Array.from({length: reviewing}, (_, i) => Object.assign(pr(300 + i, 'reviewing', i),   // a lock read from GitHub
              {liveLock: true, lock: {step: 2, of: 6, name: 'Code'}})));
          renderPrs(); return 0; };
        return 0; })()"""
    KINDS = ("['me', 'author'].map(b => [...document.querySelectorAll(`#prs > .band.${b} > :not(h2)`)]"
             ".map(r => r.classList.contains('onerow') ? 'line' : r.classList.contains('card') ? 'card' : r.className))")

    def test_a_long_band_shows_one_line_per_pr_and_your_turn_never_does(self):
        """Item: "Long bands fold to one-line rows by themselves" (mockups/layouts-picked, panel 3). Reviewing now,
        Author's turn and Quiet show one line per PR (title, repo #, state, time) at any length (the 10-25 rule: the
        bands where you wait show a line per PR); Your turn and Ready keep their two-line rows, however many. The line
        says the card's own words with its mark; its button lies behind its words, its caret first, its one link the
        PR's "#200". A click (or Enter on its
        button) on a line opens its card in place, the keyboard on that row's button, and it stays open through a
        redraw; a click anywhere on that card's row, its title too, off its links, makes it a line again
        (mockups/carets, column A)."""
        page = self.dashboard()
        page.js(self.LONG)
        self.assertEqual(page.js(f"setLong(), {self.KINDS}"), [["card"] * 6, ["line"] * 6],
                         "six in Author's turn: one line each; six in Your turn: two lines each")
        self.assertEqual(page.js(f"setLong(4, 4), {self.KINDS}"), [["card"] * 4, ["line"] * 4], "four: one line each too")
        line = page.js("setLong(), (r => [r.querySelector('.title').textContent, r.querySelector('a.pnum').textContent,"
                       " r.querySelector('.gst').textContent, [...r.querySelector('.grow').classList].find(c => c.startsWith('m-')),"
                       " !!r.querySelector('.byline .age[data-age]'), r.getAttribute('role'),"
                       " (b => [b.tagName, b.getAttribute('aria-expanded'), b.getAttribute('aria-label')])(r.querySelector(':scope > .caret')),"
                       " [...r.querySelectorAll('a')].map(a => a.className + ' ' + a.getAttribute('href')), [...r.children].map(c => c.className)])"
                       "(document.getElementById('pr-web-200'))")
        url = page.js("state.repos.find(r => r.name === 'web').prs.find(p => p.number === 200).url")
        self.assertEqual(line, ["PR 200", "#200", "Waiting on the author", "m-idle", True, None, ["BUTTON", "false", "Open web #200"],
                                [f"pnum {url}"], ["caret", "grow m-idle"]])
        opened = page.js("setLong(), document.getElementById('pr-web-202').click(), (c => [c.classList.contains('card'),"
                         " !!c.querySelector('.grow .byline'), document.activeElement === c.querySelector('.grow > .caret'),"
                         " c.querySelector('.grow > .caret').getAttribute('aria-expanded'), c.querySelector('.grow > .fcaret.on') !== null,"
                         " c.querySelector('.title').tagName, document.querySelectorAll('#prs > .band.author > .onerow').length])"
                         "(document.getElementById('pr-web-202'))")
        self.assertEqual(opened, [True, True, True, "true", True, "SPAN", 5],
                         "a click opens its card in place, the keyboard on its row's button; its caret turned down, its title plain words")
        self.assertTrue(page.js("setLong(), document.getElementById('pr-web-202').classList.contains('card')"), "open through a redraw")
        self.assertEqual(page.js("setLong(), document.querySelector('#pr-web-202 .byline').click(),"
                                 " (r => [r.classList.contains('onerow'), document.activeElement === r.querySelector(':scope > .caret')])"
                                 "(document.getElementById('pr-web-202'))"),
                         [True, True], "a click on its row: a line again, the keyboard on its button")
        self.assertTrue(page.js("setLong(), document.querySelector('#pr-web-202 .title').click(),"
                                " (a => (a.addEventListener('click', e => e.preventDefault()), a.click()))(document.querySelector('#pr-web-202 a.pnum')),"
                                " document.getElementById('pr-web-202').classList.contains('card')"),
                        "a click on the open card's \"#202 ↗\" (its link to GitHub) keeps it open")
        self.assertTrue(page.js("setLong(), document.querySelector('#pr-web-202 .title').click(),"
                                " document.getElementById('pr-web-202').classList.contains('onerow')"),
                        "a click on the open card's title folds it: a line again")
        page.js("setLong(), document.querySelector('#pr-web-203 > .caret').focus(); 0")
        page.key("Enter", 13)
        self.assertTrue(page.js("setLong(), document.getElementById('pr-web-203').classList.contains('card')"), "Enter on its button opens it too")
        page.js("setLong(2, 2)")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": True})
        self.addCleanup(lambda: page.call("Emulation.clearDeviceMetricsOverride", {}))
        page.wait("innerWidth === 390 && document.querySelectorAll('#prs > .band.author > .onerow').length > 0")   # drawn again at the change
        self.assertEqual(page.js(f"setLong(2, 2), {self.KINDS}"), [["card"] * 2, ["line"] * 2],
                         "a phone's width: one line each, also two; Your turn keeps two lines")
        self.assertTrue(page.js("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), "nothing runs off")
        self.assertEqual(page.errors(), [])

    def test_an_opened_row_in_a_narrow_card_puts_its_state_under_the_title(self):
        """Bug: an opened PR row in a narrow card (two panes, about 390 px) put its state under the title, as on a
        phone: the title keeps the card's width and never breaks letter by letter. The window stays wide: the card's
        width decides, not the window's."""
        page = self.dashboard()
        page.js(self.LONG)
        page.js("setLong(), document.getElementById('pr-web-202').click(); 0")
        look = ("(w => { const band = document.querySelector('#prs > .band.author'); band.style.width = w + 'px';"
                " const row = document.querySelector('#pr-web-202 .prow'), title = row.querySelector('.title');"
                " title.textContent = 'A title of sixty characters or so, long enough to break in a narrow card';"
                " const t = title.getBoundingClientRect(), s = row.querySelector('.pstate').getBoundingClientRect();"
                " return [Math.round(t.width) >= 180, s.top >= t.bottom, getComputedStyle(row).gridTemplateColumns.split(' ').length]; })")
        self.assertEqual(page.js(f"{look}(390)"), [True, True, 2], "a card 390 px wide: the state under the title")
        self.assertEqual(page.js(f"{look}(900)"), [True, False, 3], "a card 900 px wide: the three columns as before")

    def test_my_prs_rows_in_a_narrow_card_put_their_state_under_the_title(self):
        """Bug: v1.257.2 made only the other bands a container, so My PRs' rows (the same .prow) never got the narrow
        layout: at about 415 px no title showed, only the number over the state. The card's width decides there too."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js(self.QUIET + """(() => { const one = state.myPrs[0];
            state.myPrs = [1, 2, 3, 4].map(number => Object.assign({}, one, {number, ci: null, behindMain: null, current: true, queued: null,
              background: null, startsByItself: false, conflict: null, rebase: null, follows: null,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}));
            tab = MINE_TAB; renderPrs(); })()""")
        look = ("(w => { document.querySelector('.band.mine').style.width = w + 'px';"
                " return [...document.querySelectorAll('.band.mine .prow')].map(row => { const t = row.querySelector('.title').getBoundingClientRect(),"
                " s = row.querySelector('.pstate').getBoundingClientRect(); return [Math.round(t.width) >= 250, s.top >= t.bottom - 0.5]; }); })")
        self.assertEqual(page.js(f"{look}(415)"), [[True, True]] * 4, "a card 415 px wide: each title keeps its room, the state under it")
        self.assertEqual(page.js(f"{look}(900)")[0][1], False, "a card 900 px wide: the state beside the title as before")
        self.assertEqual(page.errors(), [])

    def test_a_narrow_row_starts_its_state_where_its_title_starts(self):
        """Bug: in the narrow layout a row's state block spanned the whole row, its mark under the chevron. With a
        chevron it starts at the title's left edge."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js(self.QUIET + """(() => { const one = state.myPrs[0];
            state.myPrs = [1, 2].map(number => Object.assign({}, one, {number, ci: null, behindMain: null, current: true, queued: null,
              background: null, startsByItself: false, conflict: null, rebase: null, follows: null,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}));
            tab = MINE_TAB; renderPrs(); })()""")
        page.js("document.querySelector('.band.mine').style.width = '415px'; 0")
        rows = page.js("[...document.querySelectorAll('.band.mine .prow')].map(r => [!!r.querySelector('.fcaret'), !!r.querySelector('.pstate .mk'),"
                       " Math.abs((r.querySelector('.pstate .mk') || r).getBoundingClientRect().left - r.querySelector('.title').getBoundingClientRect().left) <= 1])")
        self.assertEqual(rows, [[True, True, True]] * 2, "a card 415 px wide: the mark under the title's first letter")

    REVIEW = """(() => { window.setReview =(patch = {}) => {          // the long band, its 202 reviewed and approved at eae8a23
          setLong();
          const pr = state.repos.find(r => r.name === 'web').prs.find(p => p.number === 202), at = m => new Date(Date.now() - m * 60e3).toISOString();
          const steps = [['Orient', 10], ['Code', 8], ['Tests', 5], ['Result', 3]].map(([name, actions]) => ({name, state: 'done', actions}))
            .concat(['Findings', 'Posting'].map(name => ({name, state: 'skipped', actions: 0})));
          Object.assign(pr, {title: 'PR 202: a title so long that the closed row cuts it, with every word of it kept on the opened card, wrapping over lines',
            reviewDecision: 'APPROVED', reason: 'Author must update the branch', level: 'full', myOpenThreads: 0, readyAt: null,
            past: {head: 'eae8a23ab', at: at(60), reviewed: {steps, title: '4 steps done, 2 skipped', startedAt: at(63), endedAt: at(60), head: 'eae8a23ab'}}}, patch);
          state.background = Object.assign(state.background || {}, {active: true});      // Review now is offered
          renderPrs(); return pr; };
        return 0; })()"""
    OPEN_202 = "(document.getElementById('pr-web-202').click(), document.getElementById('pr-web-202'))"

    def review_page(self, **window):
        page = self.dashboard(**window)
        page.js(self.LONG + ";" + self.REVIEW)
        return page

    def test_an_opened_review_card_is_one_surface_with_the_lines_caret_and_title_x(self):
        """Item: "An opened card in the review bands is calmer: one surface, one review line, one row of links."
        (mockups/review-band/b.png). Opened from its line at 1100 px, a card of an Author's turn PR is one rounded
        surface (the band's well, 10 px corners), no hairline above or below it; its caret and title start where
        the line's did, the caret at the same height; the title shows in full, wrapping; the body starts under the
        title text after a faint 1 px divider."""
        page = self.review_page(width=1100, height=900)
        box = "(e => { const b = e.getBoundingClientRect(); return [b.left, b.top + b.height / 2]; })"
        closed = page.js(f"setReview(), (r => [{box}(r.querySelector('.fcaret')), {box}(r.querySelector('.otitle'))])(document.getElementById('pr-web-202'))")
        opened = page.js(f"setReview(), (c => [{box}(c.querySelector('.fcaret')), {box}(c.querySelector('.title')), c.classList.contains('card'),"
                         f" getComputedStyle(c).borderRadius, getComputedStyle(c).backgroundColor, (p => (document.body.append(p), getComputedStyle(p).backgroundColor))"
                         f"(Object.assign(document.createElement('i'), {{style: 'background: var(--well)'}})),"
                         " getComputedStyle(c, '::before').content, getComputedStyle(c.nextElementSibling, '::before').content,"
                         " (t => [t.scrollWidth <= t.clientWidth, t.getBoundingClientRect().height > 25])(c.querySelector('.title')),"
                         " (b => [b.getBoundingClientRect().left, getComputedStyle(b).borderTopWidth])(c.querySelector('.revbody')),"
                         " c.querySelector('.title').getBoundingClientRect().left])"
                         f"({self.OPEN_202})")
        (caret, title, is_card, radius, background, well, before, next_before, fits, (body_left, rule), title_left) = opened
        self.assertTrue(is_card)
        self.assertAlmostEqual(caret[0], closed[0][0], delta=0.5, msg="the caret's x")
        self.assertAlmostEqual(caret[1], closed[0][1], delta=0.5, msg="the caret's height: the same open and closed")
        self.assertAlmostEqual(title[0], closed[1][0], delta=0.5, msg="the title's x")
        self.assertEqual(radius, "10px")
        self.assertEqual(background, well, "the band's well")
        self.assertEqual([before, next_before], ["none", "none"], "no hairline above or below")
        self.assertEqual(fits, [True, True], "the title in full, over more than one line")
        self.assertAlmostEqual(body_left, title_left, delta=0.5, msg="the body under the title text")
        self.assertEqual(rule, "1px")
        two = page.js("(c => [getComputedStyle(c, '::before').content, Math.round(c.getBoundingClientRect().top - c.previousElementSibling.getBoundingClientRect().bottom)])"
                      "((document.getElementById('pr-web-203').click(), document.getElementById('pr-web-203')))")
        self.assertEqual(two[0], "none", "a second opened card has no hairline above it either")
        self.assertGreaterEqual(two[1], 3, "a gap between two surfaces")
        self.assertEqual(page.errors(), [])

    def test_on_a_phone_the_opened_cards_owner_line_starts_under_the_title_text(self):
        """Item: "An opened card in the review bands is calmer": at 520 px the owner line, with its mark, moves
        under the title text, and reads "Author must update the branch"."""
        page = self.review_page()
        page.call("Emulation.setDeviceMetricsOverride", {"width": 520, "height": 900, "deviceScaleFactor": 1, "mobile": False})
        self.addCleanup(lambda: page.call("Emulation.clearDeviceMetricsOverride", {}))
        page.wait("innerWidth === 520")
        found = page.js(f"setReview(), (c => [c.querySelector('.pstate .why').getBoundingClientRect().left,"
                        f" c.querySelector('.title').getBoundingClientRect().left, c.querySelector('.pstate .why').textContent.trim()])({self.OPEN_202})")
        self.assertAlmostEqual(found[0], found[1], delta=0.5)
        self.assertEqual(found[2], "Author must update the branch")

    def test_an_opened_review_card_has_one_review_line_and_one_row_of_links(self):
        """Item: "An opened card in the review bands is calmer": one review line, "Approved · eae8a23 · … · 3 min,
        4 steps, 26 actions", never "review of …" or "Reviewed in …"; one row of links in normal weight: Review now,
        What it did ›, ⋯. A review that still runs keeps its six step lines and has no review line."""
        page = self.review_page(width=1100, height=900)
        found = page.js(f"setReview(), (c => [[...c.querySelectorAll('.revline')].map(l => l.textContent), c.textContent,"
                        " ['.revnow', '[data-csdid]', '.cbmorebtn'].map(q => (e => [Math.round(e.getBoundingClientRect().top), getComputedStyle(e).fontWeight])(c.querySelector(q)))])"
                        f"({self.OPEN_202})")
        lines, text, links = found
        self.assertEqual(len(lines), 1)
        self.assertIn("Approved · eae8a23 · ", lines[0])
        self.assertTrue(lines[0].endswith("3 min, 4 steps, 26 actions"), lines[0])
        self.assertNotIn("review of", text)
        self.assertNotIn("Reviewed in", text)
        self.assertLessEqual(max(top for top, _ in links) - min(top for top, _ in links), 2, "one row")
        self.assertEqual({weight for _, weight in links}, {"400"})
        self.assertIn("What it did ›", text)
        running = page.js("setReview({turn: 'reviewing', past: null, liveLock: true, lock: {step: 2, of: 6, name: 'Code', steps: ["
                          "{name: 'Orient', state: 'done', actions: 3}, {name: 'Code', state: 'working', actions: 1}, {name: 'Tests', state: 'waiting'},"
                          " {name: 'Result', state: 'waiting'}, {name: 'Findings', state: 'waiting'}, {name: 'Posting', state: 'waiting'}]}}),"
                          " (c => [c.querySelectorAll('.csteps .cstep').length, c.querySelectorAll('.revline').length])(document.getElementById('pr-web-202'))")
        self.assertEqual(running, [6, 0])

    def test_a_comments_only_card_says_comments_only_once(self):
        """Item: "An opened card in the review bands is calmer": "comments only" once, in the review line, its why on
        hover; Review now's text is "Review now" with its hover keeping "Comments only"; no review yet: the line is
        "Not reviewed yet · comments only"."""
        page = self.review_page(width=1100, height=900)
        patch = "{level: 'comments', levelWhy: 'a rule'}"
        found = page.js(f"setReview({patch}), (c => [c.textContent.match(/comments only/gi).length, c.querySelector('.revline').textContent.match(/comments only/gi).length,"
                        f" c.querySelector('.revnow').textContent, c.querySelector('.revnow').title])({self.OPEN_202})")
        self.assertEqual(found[:3], [1, 1, "Review now"])
        self.assertIn("Comments only", found[3])
        bare = page.js(f"setReview({{level: 'comments', levelWhy: 'a rule', past: null, reviewDecision: null}}),"
                       " document.querySelector('#pr-web-202 .revline').textContent")
        self.assertEqual(bare, "Not reviewed yet · comments only")

    def test_every_text_on_an_opened_review_card_passes_contrast_in_every_theme(self):
        """Item: "An opened card in the review bands is calmer": every text on the card, muted grey and the result
        word too, has a contrast of 4.5:1 against its surface in every theme."""
        page = self.review_page(width=1100, height=900)
        for theme in THEMES:
            with self.subTest(theme=theme):
                page.open(f"{self.base}/?t={self.token}&theme={theme}")
                page.wait("document.querySelectorAll('#repoList .repo-line').length > 1 && !!state")
                page.js(self.LONG + ";" + self.REVIEW)
                page.js(f"setReview(), {self.OPEN_202}")
                self.assertEqual(page.js("document.querySelectorAll('.card.revcard.opened').length"), 1)
                self.assertEqual(page.js(problems(".card.revcard.opened")), [])

    def test_a_prs_number_sits_in_its_own_column_after_the_title_on_every_row_and_card(self):
        """Item: "A PR's number, "#97 ↗", sits in its own column right after the title, on every PR row and card; a
        ticket's key link has the same blue ↗" (the maintainer, 2026-10-17: "the column should be after the title",
        "I want a separate column after the title here too", "and in this view"). In a band of PRs from repos of
        different name lengths every one-line row's link starts at one x, after its title's right edge, before the
        repo; a two-line row's and an opened card's link sits on the title's line after the title, its line under
        the title without "#"; a click on the title or the repo opens the card, one on the link does not; at 390 px
        the title is first, the number after it, no repo; a ticket key's ↗ has the PR link's colour."""
        page = self.dashboard()
        page.js(self.LONG)
        names = "['web', 'ledger', 'auth', 'orders-api', 'web', 'ledger']"
        set_mixed = f"setLong(), state.repos.find(r => r.name === 'web').prs.filter(p => p.turn === 'author').forEach((p, i) => p.repo = {names}[i]), renderPrs()"
        rows = page.js(f"{set_mixed}, [...document.querySelectorAll('#prs > .band.author > .onerow')].map(r => (n => (t => (o => ["
                       " Math.round(n.getBoundingClientRect().left), t.getBoundingClientRect().right <= n.getBoundingClientRect().left,"
                       " n.getBoundingClientRect().right <= o.getBoundingClientRect().left, o.textContent, o.scrollWidth <= o.clientWidth])"
                       "(r.querySelector('.orepo')))(r.querySelector('.otitle')))(r.querySelector('.onum')))")
        self.assertEqual(len(rows), 6)
        self.assertEqual({row[0] for row in rows}, {rows[0][0]}, "every row's link starts at one x")
        self.assertTrue(all(row[1] and row[2] for row in rows), "the title, then the number, then the repo")
        self.assertEqual([row[3] for row in rows], ["web", "ledger", "auth", "orders-api", "web", "ledger"])
        self.assertTrue(all(row[4] for row in rows), "each repo's name whole")
        # a two-line row (Your turn's) and an opened card: the link on the title's line, after it; no "#" under it
        two = ("(c => (t => (n => (b => [n.closest('.pwhat') === t.closest('.pwhat'), t.getBoundingClientRect().right <= n.getBoundingClientRect().left,"
               " Math.abs(n.getBoundingClientRect().top - t.getBoundingClientRect().top) < 8, n.getBoundingClientRect().bottom <= b.getBoundingClientRect().top + 2,"
               " b.textContent.includes('#'), n.textContent])(c.querySelector('.byline')))(c.querySelector('.onum')))(c.querySelector('.title')))")
        self.assertEqual(page.js(f"{set_mixed}, {two}(document.querySelector('#prs > .band.me > .card'))"),
                         [True, True, True, True, False, "#100 ↗"], "a two-line row: the number after the title, the line under it without it")
        first = page.js(f"{set_mixed}, document.querySelector('#prs > .band.author > .onerow').id")
        self.assertTrue(page.js(f"{set_mixed}, document.querySelector('#{first} .otitle').click(), document.getElementById('{first}').classList.contains('card')"),
                        "a click on the title opens the card")
        self.assertEqual(page.js(f"{set_mixed}, {two}(document.getElementById('{first}'))")[:5], [True, True, True, True, False],
                         "an opened card: the number after the title, the line under it without it")
        second = page.js(f"{set_mixed}, document.querySelectorAll('#prs > .band.author > .onerow')[1].id")
        self.assertTrue(page.js(f"{set_mixed}, document.querySelector('#{second} .orepo').click(), document.getElementById('{second}').classList.contains('card')"),
                        "a click on the repo opens the card")
        third = page.js(f"{set_mixed}, document.querySelectorAll('#prs > .band.author > .onerow')[2].id")
        self.assertTrue(page.js(f"{set_mixed}, (a => (a.addEventListener('click', e => e.preventDefault()), a.click()))"
                                f"(document.querySelector('#{third} a.pnum')), document.getElementById('{third}').classList.contains('onerow')"),
                        "a click on the link opens GitHub, not the card")
        pout = page.js("(p => [getComputedStyle(p).color, getComputedStyle(p).fontSize])(document.querySelector('a.pnum .pout'))")
        gallery = self.page("/gallery", "!!document.querySelector('#gallery [data-part=mytickets] .tkey .tgo')")
        self.assertEqual(gallery.js("(t => [getComputedStyle(t).color, getComputedStyle(t).fontSize])(document.querySelector('#gallery [data-part=mytickets] .tkey .tgo'))"),
                         pout, "a ticket key's ↗: the PR link's blue, its size")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": True})
        self.addCleanup(lambda: page.call("Emulation.clearDeviceMetricsOverride", {}))
        page.wait("innerWidth === 390 && document.querySelectorAll('#prs > .band.author > .onerow').length > 0")
        narrow = page.js(f"{set_mixed}, (r => [...r.children].filter(c => getComputedStyle(c).display !== 'none' && !c.matches('.caret, .fcaret')).slice(0, 2).map(c => c.className)"
                         ".concat(getComputedStyle(r.querySelector('.orepo')).display))"
                         "(document.querySelector('#prs > .band.author > .onerow'))")
        self.assertEqual(narrow, ["otitle", "onum", "none"], "a phone: the title first, the number after it, no repo")
        self.assertEqual(page.errors(), [])

    # the boxes that cut the mark q finds within its glow (a 3 px ring and a 10 px blur: 13 px): each box from the
    # mark up to its row r, on a side whose overflow is not visible; null: no such mark
    CLIPS = """((q, r) => { const mark = document.querySelector(q);
        if (!mark) return null;
        const row = mark.closest(r), at = mark.getBoundingClientRect(), near = (a, b) => a - b < 13, cut = [];
        for (let el = mark.parentElement; el; el = el === row ? null : el.parentElement) {
          const s = getComputedStyle(el), box = el.getBoundingClientRect();
          if (s.overflowX !== 'visible' && (near(at.left, box.left) || near(box.right, at.right))) cut.push(el.className);
          if (s.overflowY !== 'visible' && (near(at.top, box.top) || near(box.bottom, at.bottom))) cut.push(el.className);
        }
        return cut; })"""
    # the words after the mark q finds, made too long for their column: [their text-overflow, cut, inside the column]
    LONG_WORDS = """(q => { const words = document.querySelector(q).parentElement.querySelector(':scope > :not(.mk)');
        words.textContent = 'Reviewing · step 2 of 6 · reads every changed file at the PR head, then every comment. '.repeat(4);
        return [getComputedStyle(words).textOverflow, words.scrollWidth > words.clientWidth,
          words.getBoundingClientRect().right <= words.closest('.pstate').getBoundingClientRect().right + 0.5]; })"""

    def test_a_running_rows_mark_shows_its_round_glow_and_long_words_still_end_in_dots(self):
        """Bug: a running row's blue dot showed a dark square cut out of its glow, as its line's overflow cut it. On a
        My tickets row and a one-line row of My PRs no box around the dot cuts it within its glow; a long state still
        ends in "…" inside its column, and the line keeps its height."""
        ticket = "#gallery > [data-part=mytickets] .gstate .tkrow .pstate.m-run .mk"
        page = self.page("/gallery", f"!!document.querySelector({ticket!r})")
        self.assertEqual(page.js(f"{self.CLIPS}({ticket!r}, '.tkrow')"), [], "a running ticket row: its glow round")
        self.assertEqual(page.js(f"{self.LONG_WORDS}({ticket!r})"), ["ellipsis", True, True], "its long words end in …")
        self.assertEqual(page.errors(), [])
        page = self.dashboard()
        page.js(self.LONG)
        line = "#prs > .band.reviewing > .onerow .pstate.m-run .mk"
        self.assertEqual(page.js(f"setLong(6, 0, 6), {self.CLIPS}({line!r}, '.onerow')"), [],
                         "a running one-line PR: its glow round")
        self.assertEqual(page.js("setLong(6, 0, 6), (h => Math.round(h('.reviewing') - h('.author')))"
                                 "(b => document.querySelector(`#prs > .band${b} > .onerow`).getBoundingClientRect().height)"), 0,
                         "a running line as high as a quiet one")
        self.assertEqual(page.js(f"setLong(6, 0, 6), {self.LONG_WORDS}({line!r})"), ["ellipsis", True, True],
                         "its long words end in …")
        self.assertEqual(page.errors(), [])

    # the wash under a row (the theme's text at 5 %), the text's colour and the muted one, from a probe on the page
    WASH = ("(p => { document.body.append(p); p.style.cssText = 'background: color-mix(in srgb, var(--text) 5%, transparent);"
            " color: var(--text); border-color: var(--muted)'; const s = getComputedStyle(p), seen = [s.backgroundColor, s.color,"
            " s.borderTopColor]; p.remove(); return seen; })(document.createElement('i'))")
    CLEAR = "rgba(0, 0, 0, 0)"
    QUIET = "listening.stop(); clearTimeout(rereading); readSoon = () => {}; "   # no read redraws the rows under the mouse

    def test_a_one_line_row_lights_up_a_little_under_the_mouse(self):
        """Item: "A folded row lights up a little under the mouse" (mockups/rowhover, look B; the maintainer 2026-10-09:
        "yes, one-line rows too"). Under the mouse a long band's line gets a faint wash, the text at 5 %, 6 px in from
        the surface's sides with 8 px corners, behind its words; the faint lines over and under it fade. It goes when
        the mouse leaves. The arrow, as on every plain control."""
        page = self.dashboard()
        page.js(self.QUIET + self.LONG)
        page.js("setLong()")
        wash = page.js(self.WASH)[0]
        row = ("(r => [getComputedStyle(r, '::after').backgroundColor, getComputedStyle(r, '::before').opacity,"
               " getComputedStyle(r.nextElementSibling, '::before').opacity, getComputedStyle(r.previousElementSibling, '::before').opacity])"
               "(document.getElementById('pr-web-202'))")
        self.assertEqual(page.js(row), [self.CLEAR, "1", "1", "1"], "no wash and every line before the mouse comes")
        page.hover("#pr-web-202")
        page.wait(f"{row}[0] === {json.dumps(wash)}")
        self.assertEqual(page.js(row), [wash, "0", "0", "1"], "the wash; the lines over and under it fade, the one above the row before stays")
        self.assertEqual(page.js("(r => (a => [a.top, a.left, a.right, a.bottom, a.borderTopLeftRadius, a.zIndex, getComputedStyle(r).zIndex,"
                                 " getComputedStyle(r).cursor])(getComputedStyle(r, '::after')))(document.getElementById('pr-web-202'))"),
                         ["1px", "6px", "6px", "1px", "8px", "-1", "0", "default"], "6 px in, round, behind the row's words; the arrow")
        page.hover("#prs > .band.author > h2")
        page.wait(f"{row}[0] === {json.dumps(self.CLEAR)}")
        self.assertEqual(page.js(row), [self.CLEAR, "1", "1", "1"], "the mouse gone: as before")
        self.assertEqual(page.errors(), [])

    def test_a_folded_row_of_mine_lights_up_a_little_under_the_mouse_an_opened_one_does_not(self):
        """Item: "A folded row lights up a little under the mouse" (mockups/rowhover, look B; the maintainer 2026-10-09:
        "go with your pick"). Under the mouse a folded My PRs row gets a faint wash, the text at 5 %, 6 px in from the
        surface's sides with 6 px corners (--radius-m); its caret turns from grey to the text's colour; the faint lines over and under it
        fade. A row whose review runs keeps the line under its bar, and its bar under the mouse lights nothing. An
        opened card does not change, and a lit one (a link's) keeps its own look."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js(self.QUIET + """window.setMine = () => { const one = state.myPrs[0];
            const pr = (number, problems, background = null) => Object.assign({}, one, {number, ready: null, ci: null, behindMain: null, current: true,
              queued: null, background, startsByItself: false, conflict: null, rebase: null, follows: null, review: {head: one.head,
              reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: problems.map((p, i) => ({id: 'f' + i, file: 'a.py', line: 1, problem: p}))}});
            state.myPrs = [pr(1, ['P.']), pr(2, []), pr(3, []), pr(4, []),
              pr(5, [], {phase: 'reviewing', startedAt: '2026-10-06T10:00:00Z', name: 'review-api-5', attach: 'tmux attach'})];
            tab = MINE_TAB; renderPrs(); return 0; }; setMine()""")
        self.assertEqual(page.js("[...document.querySelectorAll('.band.mine > .minecard')].map(c => [c.classList.contains('open'), !!c.querySelector(':scope > .minerail')])"),
                         [[True, False], [False, True], [False, False], [False, False], [False, False]],
                         "the one with a finding opened, the running one folded with its bar, the clean ones folded")
        wash, text, muted = page.js(self.WASH)
        opened, running, _, folded, last = page.js("[...document.querySelectorAll('.band.mine > .minecard')].map(c => c.id)")
        row = ("(c => (t => [getComputedStyle(t.querySelector('.caret')).backgroundColor, getComputedStyle(t.querySelector('.fcaret')).color,"
               " getComputedStyle(c, '::before').opacity, c.nextElementSibling ? getComputedStyle(c.nextElementSibling, '::before').opacity : null,"
               " getComputedStyle(t.querySelector('.caret')).left])(c.querySelector(':scope > .top')))(document.getElementById('{}'))")
        look = lambda card, fill, colour: f"(r => r[0] === {json.dumps(fill)} && r[1] === {json.dumps(colour)})({row.format(card)})"
        self.assertEqual(page.js(row.format(folded)), [self.CLEAR, muted, "1", "1", "6px"], "no wash, a grey caret, every line before the mouse comes")
        page.hover(f"#{folded} > .top")
        page.wait(look(folded, wash, text))
        self.assertEqual(page.js(row.format(folded)), [wash, text, "0", "0", "6px"],
                         "the wash, the caret in the text's colour, the lines over and under it gone")
        self.assertEqual(page.js(f"(s => [s.top, s.right, s.bottom, s.borderTopLeftRadius])(getComputedStyle(document.querySelector('#{folded} .caret')))"),
                         ["1px", "6px", "1px", "6px"], "6 px in from the surface's sides, round")
        page.hover(f"#{running} > .top")
        page.wait(look(running, wash, text))
        self.assertEqual(page.js(row.format(running))[2:4], ["0", "1"], "the line over the row fades; the one under its bar stays")
        page.hover(f"#{running} > .minerail")
        page.wait(look(running, self.CLEAR, muted))
        self.assertEqual(page.js(row.format(running))[2:4], ["1", "1"], "the bar under the mouse: nothing lights up, no line fades")
        page.hover(f"#{folded} > .top")
        page.wait(look(folded, wash, text))
        page.hover(f"#{opened} > .top")
        page.wait(look(folded, self.CLEAR, muted))        # by then a transition the move started is through
        self.assertEqual(page.js(row.format(opened))[:2] + page.js(row.format(opened))[4:], [self.CLEAR, muted, "0px"],
                         "an opened card does not change")
        page.hover(f"#{folded} > .top")
        page.wait(look(folded, wash, text))
        page.js(f"document.getElementById('{last}').classList.add('lit')")
        page.hover(f"#{last} > .top")
        page.wait(look(folded, self.CLEAR, muted))
        self.assertEqual(page.js(f"document.querySelector('#{last} > .top').matches(':hover')"), True)
        self.assertEqual(page.js(row.format(last))[:3] + page.js(row.format(last))[4:], [self.CLEAR, muted, "1", "0px"],
                         "a lit one keeps its own look: no wash over its blue one, a grey ›, its line, no inset")
        self.assertEqual(page.errors(), [])

    def test_each_band_folds_at_its_heading_and_stays_so_after_a_reload(self):
        """Item: each band folds at its heading: a blue caret and Fold on the right; folded, its count, "· nothing needs
        you" where that is true (not on Your turn with PRs) and Show <n>, nothing under it. It stays as you left it
        across reloads; Quiet starts folded, as before. A link to a card in a folded band opens the band and lights the
        card, once: the band stays open through redraws, but a reload folds it again, as you left it. Next's round
        does not undo a Fold either."""
        page = self.dashboard()
        head = ("(h => [h.querySelector('.btitle').textContent, h.querySelector('.n').textContent, (h.querySelector('.bsaid') || {}).textContent || '',"
                " h.querySelector('.bfw').textContent, h.getAttribute('aria-expanded')])(document.querySelector('#prs > .band.%s > h2 > .bandfold'))")
        # the new page drawn: `state` is declared only once its script runs, so it is read only when it exists
        reloaded = ("!window.before && typeof state !== 'undefined' && !!state"
                    " && document.querySelectorAll('#prs > .band').length > 2")
        self.assertEqual(page.js(head % "quiet"), ["Quiet", "2", "· nothing needs you", "Show 2", "false"], "Quiet starts folded")
        self.assertEqual(page.js("document.querySelectorAll('#prs > .band.quiet > :not(h2)').length"), 0, "nothing under a folded heading")
        self.assertEqual(page.js(head % "me"), ["Your turn", "2", "", "Fold", "true"])
        self.assertEqual(page.js("(b => [getComputedStyle(b.querySelector('h2 > .bandfold > .fcaret')).color,"
                                 " getComputedStyle(b.querySelector('.fcaret'), '::before').transform !== 'none'])(document.querySelector('#prs > .band.me'))"),
                         [page.js(self.WASH)[2], True], "the caret grey; turned down while open (mockups/carets, column A)")
        self.assertTrue(page.js("document.querySelector('#prs [data-roundnext]').click(), document.querySelector('#prs > .band.me > h2 > .bandfold').click(),"
                                " renderPrs(), document.querySelector('#prs > .band.me').classList.contains('shut')"),
                        "folded while Next's round is on one of its cards, it stays folded")
        page.js("bandFold.set('me', false); renderPrs(); 0")
        self.assertTrue(page.js("document.querySelector('#prs > .band.author > h2 > .bandfold').click(),"
                                " document.activeElement === document.querySelector('#prs > .band.author .bandfold')"), "the keyboard stays on it")
        self.assertEqual(page.js(head % "author"), ["Author's turn", "3", "· nothing needs you", "Show 3", "false"])
        page.click("#prs > .band.quiet > h2 > .bandfold")
        page.click("#prs > .band.me > h2 > .bandfold")
        self.assertEqual(page.js(head % "me")[2:], ["", "Show 2", "false"], "Your turn's PRs need you: no such words")
        page.js("window.before = true; location.reload()")
        page.wait(reloaded)
        self.assertEqual(page.js("['me', 'author', 'quiet'].map(b => document.querySelector(`#prs > .band.${b}`).classList.contains('shut'))"),
                         [True, True, False], "as you left them, after a reload")
        self.assertEqual(page.js("document.querySelectorAll('#prs > .band.quiet > .row').length"), 2, "Quiet open: its two PRs")
        go = "(hash => { history.replaceState(null, '', hash); dispatchEvent(new HashChangeEvent('hashchange')); return 0; })"
        page.js(f"{go}('#web/77')")
        self.assertTrue(page.wait("!!document.querySelector('#prs > .band.author:not(.shut) #pr-web-77.lit')"),
                        "a link opens its band and lights its card")
        page.js("render(); 0")
        self.assertFalse(page.js("document.querySelector('#prs > .band.author').classList.contains('shut')"), "and the band stays open")
        page.js("history.replaceState(null, '', location.pathname + location.search); window.before = true; location.reload()")
        page.wait(reloaded)
        self.assertTrue(page.js("document.querySelector('#prs > .band.author').classList.contains('shut')"),
                        "a band a link opened is not kept: after a reload it is folded, as you left it")
        self.assertEqual(page.errors(), [])

    def round_page(self, **window):
        """The dashboard with its reads off and its posts kept (api.post), for Next's round (ui/nextround/):
        setBands([...]) puts the PRs there (pr(repo, number, turn, hours ago or null)), lit() says the card with Next."""
        page = self.dashboard(**window)
        page.js("""(() => { window.posted = []; window.realPost = api.post; window.realLoad = load; load = () => 0;
            api.post = async (path, body) => (posted.push([path, body]), {ok: true, message: 'done'});
            state.background = Object.assign({}, state.background, {active: true});
            const at = h => h === null ? null : new Date(Date.now() - h * 3600e3).toISOString().replace(/\\.\\d+Z$/, 'Z');
            const seed = Object.fromEntries(state.repos.map(r => [r.name, r.prs[0]]));
            window.pr = (repo, number, turn, hours) => Object.assign({}, seed[repo], {repo, number, turn, title: 'PR ' + number,
              url: `https://github.com/acme/${repo}/pull/${number}`, activeAt: at(hours), head: 'abc' + number,
              background: null, queued: null, lock: null, claim: null, past: null, review: null});
            window.setBands = list => { state.repos.forEach(r => { r.prs = list.filter(p => p.repo === r.name); }); renderPrs(); return 0; };
            window.lit = () => [...document.querySelectorAll('#prs [data-roundnext]')].map(b => [b.dataset.roundnext,
              b.closest('.cardbar').querySelector('.roundhint').textContent, b.closest('.card').classList.contains('onround')]);
            window.press = (name, key) => { document.querySelector(`#prs [data-${name}="${key}"]`).click(); return 0; };
            return 0; })()""")
        self.addCleanup(lambda: page.js("api.post = realPost; load = realLoad; 0"))
        return page

    def two_mine_cards(self, page):
        """The dashboard on My PRs with two PRs of yours (setTwo(title2) draws them), the first with a failing required
        check whose investigation is a 200-line log: the box that must keep its scroll through a redraw."""
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("""(() => { window.realLoad = load; load = () => 0;
            const run = 'https://github.com/acme/api/actions/runs/7/job/8', one = state.myPrs[0];
            const found = {verdict: 'The brand tests never ran', at: '2026-10-06T19:50:00Z',
              details: Array.from({length: 200}, (_, i) => 'line ' + i + ' of the log').join('\\n')};
            const ci = {state: 'red', running: 0, redAt: '2026-10-06T19:42:00Z',
              failing: [{name: 'test', required: true, url: run, at: '2026-10-06T19:42:00Z', found}]};
            const base = Object.assign({}, one, {ci, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, thread: null, ready: null, calls: [],
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}});
            window.card1 = () => document.getElementById('mine-' + base.repo + '-' + base.number); window.base = base;
            window.setTwo = title2 => { state.myPrs = [base, Object.assign({}, base, {number: 999, title: title2, ci: null})];
              tab = MINE_TAB; renderPrs(); return 0; };
            return 0; })()""")
        self.addCleanup(lambda: page.js("load = realLoad; 0"))

    def test_a_redraw_keeps_an_unchanged_card_and_every_scroll_box(self):
        """Bug, 2026-10-22: "I scroll and it changes the scroll instantly to other part of the view". Every redraw
        wrote the whole card list again, so each scroll box in a card went back to its top. Now a redraw updates the
        cards in place: a card whose data did not change is the same node, a box in a card keeps its scroll (inPlace,
        ui/inplace/). Also inPlace.put alone: nodes with the same id are kept and moved."""
        page = self.round_page()
        page.js("tab = 'all', setBands([pr('api', 1, 'ready', 5), pr('web', 2, 'ready', 4), pr('api', 3, 'me', 3)])")
        page.js("window.keep = {card: document.getElementById('pr-api-1'), row: document.querySelector('#pr-api-1 .prow')}; 0")
        self.assertTrue(page.js("!!keep.card && !!keep.row"))
        newest = "pr('web', 9, 'ready', 0)"
        self.assertEqual(page.js(f"setBands([{newest}, pr('api', 1, 'ready', 5), pr('web', 2, 'ready', 4), pr('api', 3, 'me', 3)]),"
                                 " [document.getElementById('pr-api-1') === keep.card, document.querySelector('#pr-api-1 .prow') === keep.row,"
                                 " document.querySelectorAll('#prs .card').length]"), [True, True, 4], "a card added above")
        changed = "Object.assign(pr('web', 2, 'ready', 4), {reason: 'a new reason'})"
        self.assertEqual(page.js(f"setBands([{newest}, pr('api', 1, 'ready', 5), {changed}, pr('api', 3, 'me', 3)]),"
                                 " document.getElementById('pr-api-1') === keep.card"), True, "another card's reason changed")
        self.assertEqual(page.js(f"setBands([{newest}, pr('api', 1, 'ready', 5), pr('web', 2, 'me', 4), pr('api', 3, 'me', 3)]),"
                                 " [document.getElementById('pr-api-1') === keep.card, !!document.getElementById('pr-web-2')]"),
                         [True, True], "another card moved band")
        page.js("tab = MINE_TAB; 0")
        self.two_mine_cards(page)
        page.js(f"setTwo('Second'), {self.OPEN_ROW}('.minecard .cifound'), window.box = card1().querySelector('.cifound pre'),"
                " window.mcard = card1(), window.mmove = card1().querySelector('.mmove[data-move]'),"
                " box.closest('details').open = true, 0")
        page.wait("card1().querySelector('.mmove[data-move]').textContent.trim().length > 0")
        page.js("window.said = mmove.textContent, box.scrollTop = 120, 0")
        self.assertEqual(page.js("box.scrollTop"), 120)
        self.assertEqual(page.js("setTwo('Second changed'), [card1().querySelector('.cifound pre') === box,"
                                 " box.scrollTop, card1() === mcard, box.closest('details').open,"
                                 " card1().querySelector('.mmove[data-move]') === mmove, mmove.textContent === said,"
                                 " document.getElementById('mine-' + base.repo + '-999').textContent.includes('Second changed')]"
                                 ),
                         [True, 120, True, True, True, True, True], "another PR changed: the log box keeps its place, the move its sentence")
        page.js("window.mbox = document.createElement('div'); document.body.append(mbox);"
                " inPlace.put(mbox, '<p id=\"a\">1</p><p id=\"b\">2</p>'), window.pa = mbox.children[0], window.pb = mbox.children[1], 0")
        self.assertEqual(page.js("inPlace.put(mbox, '<p id=\"b\">2</p><p id=\"a\">1</p>'),"
                                 " [mbox.children[0] === pb, mbox.children[1] === pa, mbox.textContent]"), [True, True, "21"])
        page.js("mbox.remove(), 0")
        self.assertEqual(page.errors(), [])

    def test_a_changed_card_is_patched_and_keeps_its_scroll_box(self):
        """Bug, 2026-10-22: a card that did change (its title) is patched, not written again: its node stays and the
        log box inside keeps its scroll."""
        page = self.dashboard()
        self.two_mine_cards(page)
        page.js(f"setTwo('Second'), {self.OPEN_ROW}('.minecard .cifound'), window.box = card1().querySelector('.cifound pre'),"
                " window.mcard = card1(), box.closest('details').open = true, box.scrollTop = 120, 0")
        self.assertEqual(page.js("state.myPrs[0].title = 'A new title', setTwo('Second'), [card1() === mcard,"
                                 " mcard.textContent.includes('A new title'), card1().querySelector('.cifound pre') === box,"
                                 " box.scrollTop]"), [True, True, True, 120])
        self.assertEqual(page.errors(), [])

    def test_the_panel_redraw_keeps_its_rows_and_its_question_scroll(self):
        """Bug, 2026-10-22: the menu-bar panel drew its body again on every message: its question box went back to the
        top. Its rows are the same nodes after a redraw and the question's body keeps its scroll."""
        page = self.page("/panel", "!!state && document.querySelectorAll('#panelBody .ptile').length > 0")
        page.js("panelPick = 'mine', renderPanel(), 0")
        page.wait("document.querySelectorAll('#panelBody .pr').length > 0")
        page.js("window.firstRow = document.querySelector('#panelBody .pr'), renderPanel(), 0")
        self.assertTrue(page.js("document.querySelector('#panelBody .pr') === firstRow"), "a row kept through a redraw")
        page.js("ask({title: 'Q', body: '<p>x</p>'.repeat(80), buttons: [{label: 'OK', value: 'ok'}]}), 0")
        page.wait("!!document.querySelector('.pask .body')")
        page.js("document.querySelector('.pask .body').scrollTop = 100, 0")
        self.assertEqual(page.js("document.querySelector('.pask .body').scrollTop"), 100)
        self.assertEqual(page.js("renderPanel(), renderPanel(), document.querySelector('.pask .body').scrollTop"), 100)
        self.assertEqual(page.errors(), [])

    def still_page(self):
        """A short window of 40 cards of api, 'author' band (setBands): the page scrolls. Chrome anchors the scroll by
        itself and the app's WebKit does not: off here, so the page's own hold is what the test sees."""
        page = self.round_page(height=520)
        page.js("document.documentElement.style.overflowAnchor = 'none'; tab = 'all';"
                " window.redraw = list => (state.repos.forEach(r => { r.prs = list.filter(p => p.repo === r.name); }), render(), 0);"
                " window.cards = Array.from({length: 40}, (_, i) => pr('api', i + 1, 'author', 20 + i)); redraw(cards); 0")
        page.wait("!!document.getElementById('pr-api-8')")
        return page

    def test_the_page_holds_still_when_a_card_above_changes(self):
        """Bug, 2026-10-22, part 2: "I want my scroll to be mine and nothing else to affect it." A card above what you
        read that is added, grows or moves band shifted the page. The card you read stays where it is on the screen."""
        page = self.still_page()
        top = "Math.round(document.getElementById('pr-api-8').getBoundingClientRect().top)"
        page.js(f"scrollBy(0, document.getElementById('pr-api-8').getBoundingClientRect().top - 120); 0")
        self.assertEqual(page.js(top), 120)
        page.js("window.scrolled = scrollY; 0")
        self.assertGreater(page.js("scrolled"), 0)
        page.js("redraw(cards.concat([pr('api', 99, 'author', 0)])); 0")                    # (a) a newest card above
        self.assertIsNotNone(page.js("document.getElementById('pr-api-99')"))
        self.assertAlmostEqual(page.js(top), 120, delta=1)
        before = page.js("document.getElementById('pr-api-1').getBoundingClientRect().height")
        page.js("redraw(cards.concat([pr('api', 99, 'author', 0)]).map(p => p.number === 1 ?"
                " Object.assign({}, p, {turn: 'reviewing', reason: 'word '.repeat(200)}) : p)); 0")      # (b) a card above grows
        self.assertGreater(page.js("document.getElementById('pr-api-1').getBoundingClientRect().height"), before, "it grew")
        self.assertAlmostEqual(page.js(top), 120, delta=1)
        page.js("redraw(cards.map(p => p.number === 12 ? Object.assign({}, p, {turn: 'me'}) : p)); 0")   # (c) a card below moves to a band above
        self.assertAlmostEqual(page.js(top), 120, delta=1)
        page.js("scrollTo(0, 0); redraw(cards.concat([pr('api', 98, 'author', 0)])); 0")
        self.assertEqual(page.js("scrollY"), 0, "at the top you see the news arrive")
        self.assertEqual(page.errors(), [])

    def test_a_ticking_time_does_not_move_the_page(self):
        """The 1 s clock rewrites times; one above you that grows from nothing to a line pushed the page."""
        page = self.still_page()
        page.js("scrollBy(0, document.getElementById('pr-api-8').getBoundingClientRect().top - 120);"
                " const probe = document.createElement('div'); probe.id = 'probe'; probe.style.width = '1px';"
                " probe.dataset.at = new Date(Date.now() - 3 * 3600e3).toISOString();"
                " document.getElementById('pr-api-3').prepend(probe);"
                " window.base = document.getElementById('pr-api-8').getBoundingClientRect().top; 0")   # the empty probe itself takes a gap
        page.wait("document.getElementById('probe').textContent.length > 0")
        self.assertGreater(page.js("document.getElementById('probe').getBoundingClientRect().height"), 50, "it grew")
        self.assertAlmostEqual(page.js("document.getElementById('pr-api-8').getBoundingClientRect().top"), page.js("base"), delta=1)
        self.assertEqual(page.errors(), [])

    def test_an_update_reload_waits_until_you_are_still_and_puts_the_scroll_back(self):
        """An installed update reloaded the page at once, to its top. Now it waits until you have not scrolled or typed
        for a while, then reloads and puts you back: the scroll, the cards you opened."""
        page = self.dashboard(height=200)
        page.wait("document.querySelectorAll('.card').length > 0")
        page.js("scrollTo(0, 1e6); window.first = [...document.querySelectorAll('.card')].pop(); 0")
        id = page.js("first.id")
        top = page.js("Math.round(first.getBoundingClientRect().top)")
        self.assertGreater(page.js("scrollY"), 0)
        page.js("mineFold['api#1'] = {kind: 'x', open: true}; scrollHold.settings.stillMs = 3000; window.before = true;"
                " const real = window.fetch; window.fetch = async (url, opts) => {"
                " if (!String(url).startsWith('/api/status')) return real(url, opts);"
                " const data = await (await real(url, opts)).json(); data.update = Object.assign(data.update || {}, {local: 'new'});"
                " return new Response(JSON.stringify(data), {status: 200, headers: {'Content-Type': 'application/json'}}); };"
                " firstLocal = 'old'; load(); 0")
        page.js("scrollBy(0, 1); 0")                        # you just scrolled
        self.assertTrue(page.js("window.before"), "not while you scroll")
        page.wait("!window.before && document.querySelectorAll('.card').length > 0 && scrollY > 0")
        self.assertEqual(page.js(f"document.getElementById({id!r}) && Math.round(document.getElementById({id!r}).getBoundingClientRect().top)"),
                         top, "the card you read is where it was")
        self.assertTrue(page.js("mineFold['api#1'].open"))
        self.assertIsNone(page.js("sessionStorage.getItem('prwatch.view')"))
        self.assertEqual(page.errors(), [])

    def test_a_card_from_a_link_is_scrolled_to_once(self):
        """Guard (it passes before the change too): a link's card is scrolled to when first drawn, and a redraw
        after it leaves the scroll alone."""
        page = self.dashboard(height=400)
        page.wait("document.querySelectorAll('.card').length > 2")
        name = page.js("(c => c.id.replace(/^pr-/, '').replace(/-(\\d+)$/, '/$1'))([...document.querySelectorAll('#prs [id^=pr-]')].pop())")
        page.js(f"location.hash = '#{name}'; 0")
        page.wait("!!document.querySelector('.lit')")
        self.assertTrue(page.js("(r => r.bottom > 0 && r.top < innerHeight)(document.querySelector('.lit').getBoundingClientRect())"))
        page.js("scrollTo(0, 0); render(); render(); 0")
        self.assertEqual(page.js("scrollY"), 0)
        self.assertEqual(page.errors(), [])

    def test_next_walks_ready_then_your_turn_oldest_first_and_ends_with_nothing_left(self):
        """Item: "Next: one PR at a time, from a Next button on the lit card." The order: Ready for your approval,
        then Your turn, oldest first (no known time last), counted when the round starts. Before it, the first card
        has "1 of 5 · then Your turn" and Next; Next lights the next card, which says where it is, with Skip and Open
        on GitHub beside its buttons. Next and Skip change nothing on GitHub; Approve and Review now count. After the
        last: All seen while skipped ones wait, with the numbers, and Back to the list."""
        page = self.round_page()
        page.js("tab = 'all', setBands([pr('api', 1, 'ready', 5), pr('web', 2, 'ready', 2), pr('api', 3, 'me', 1),"
                " pr('web', 4, 'me', 10), pr('api', 5, 'me', null), pr('web', 6, 'author', 30)])")
        self.assertEqual(page.js("lit()"), [["api#1", "1 of 5 · then Your turn", False]], "the first of Ready, not lit yet")
        page.js("press('roundnext', 'api#1')")
        self.assertEqual(page.js("lit()"), [["web#2", "2 of 5 · then Your turn", True]], "the next of Ready, lit")
        self.assertEqual(page.js("""(bar => [[...bar.querySelectorAll('.acts > button, .acts > a')].map(b => b.textContent.trim()),
            bar.querySelector('.roundgh').href, document.activeElement.dataset.roundnext])(document.querySelector('#pr-web-2 .cardbar'))"""),
                         [["Approve", "Review now", "Skip", "Open on GitHub"], "https://github.com/acme/web/pull/2", "web#2"],
                         "its buttons, Skip and Open on GitHub; Next has the focus")
        self.assertEqual(page.js("render(), document.activeElement.dataset.roundnext"), "web#2", "kept through a redraw")
        page.js("press('approve', 'web#2')")
        page.wait("posted.length === 1")
        page.js("press('roundnext', 'web#2')")
        self.assertEqual(page.js("lit()"), [["web#4", "3 of 5", True]], "then Your turn, oldest first")
        page.js("press('roundskip', 'web#4')")
        self.assertEqual(page.js("lit()"), [["api#3", "4 of 5", True]], "Skip moves on too")
        page.js("press('revnow', 'api#3')")
        page.wait("posted.length === 2")
        page.js("press('roundnext', 'api#3')")
        self.assertEqual(page.js("lit()"), [["api#5", "5 of 5", True]], "no known time: last")
        page.js("press('roundnext', 'api#5')")
        self.assertEqual(page.js("""[[...document.querySelectorAll('#prs .roundend h3, #prs .roundend p, #prs .roundend button')]
            .map(e => e.textContent), document.querySelectorAll('#prs .card').length, document.activeElement.textContent]"""),
                         [["All seen", "5 of 5: 1 approved, 1 reviewed, 3 skipped. The skipped ones stay in "
                           "Ready for your approval and Your turn.", "Back to the list"], 0, "Back to the list"],
                         "the end frame in place of the bands")
        self.assertEqual([path for path, _ in page.js("posted")], ["/api/approve", "/api/action"],
                         "only Approve and Review now posted: Next and Skip change nothing")
        page.js("document.querySelector('#prs [data-roundback]').click(); 0")
        self.assertEqual(page.js("[lit(), document.querySelectorAll('#prs .card.onround').length]"),
                         [[["api#1", "1 of 5 · then Your turn", False]], 0], "back to the list: no round")
        self.assertEqual(page.errors(), [])

    def test_one_pr_waiting_has_no_round_and_the_end_says_nothing_left_only_when_both_lists_are_empty(self):
        """Bug, 2026-10-15: Your turn held one PR; its card showed "1 of 1" and Next, Next ended the round at once and
        the end said "Nothing left" while that PR still waited. One PR in the two bands: no round hint, no Next, also
        on the card a notification opened; two: as before. The end frame's title is "Nothing left" only when Ready and
        Your turn are both empty when it is drawn; "All seen" while a skipped PR stays."""
        page = self.round_page()
        page.js("tab = 'all', setBands([pr('api', 3, 'me', 1), pr('web', 6, 'author', 30)])")
        self.assertEqual(page.js("[lit(), document.querySelectorAll('#prs .roundhint, #prs .roundnext').length]"), [[], 0],
                         "one PR waiting: no 1 of 1, no Next")
        page.js("cardWanted = {name: 'api', pr: 3, terminal: false}; setBands([pr('api', 3, 'me', 1)])")
        self.assertEqual(page.js("lit()"), [], "the card a notification opened has none either")
        page.js("cardWanted = null; setBands([pr('api', 3, 'me', 1), pr('web', 2, 'ready', 2)])")
        self.assertEqual(page.js("lit()"), [["api#3", "1 of 2 · then Ready for your approval", False],
                                            ["web#2", "1 of 2 · then Your turn", False]],
                         "two PRs: a round, as before, the opened card and the first both with Next")
        title = "[...document.querySelectorAll('#prs .roundend h3, #prs .roundend p')].map(e => e.textContent)"
        page.js("press('roundnext', 'web#2')")
        page.js("press('roundnext', 'api#3')")
        self.assertEqual(page.js(title), ["All seen", "2 of 2: 0 approved, 0 reviewed, 2 skipped. The skipped ones stay in "
                                          "Ready for your approval and Your turn."], "skipped ones still wait")
        page.js("document.querySelector('#prs [data-roundback]').click(); 0")
        page.js("press('roundnext', 'web#2')")
        page.js("press('revnow', 'api#3')")
        page.wait("posted.length === 1")
        page.js("setBands([]); 0")
        self.assertEqual(page.js(title)[0], "Nothing left", "both lists empty when it is drawn")
        self.assertEqual(page.errors(), [])

    def test_next_passes_over_a_pr_that_leaves_and_takes_one_that_arrives(self):
        """A PR merged mid-round is passed over; one that arrives joins the end; yours leaving its band after your
        Review now counts, and the light moves on by itself. A card a notification opened has Next too, its round
        starting from it. Another tab ends a round."""
        page = self.round_page()
        page.js("tab = 'all', setBands([pr('api', 1, 'ready', 5), pr('web', 4, 'me', 10), pr('api', 3, 'me', 1)])")
        page.js("press('roundnext', 'api#1')")
        self.assertEqual(page.js("lit()"), [["web#4", "2 of 3", True]])
        page.js("setBands([pr('web', 4, 'me', 10), pr('api', 7, 'me', 0.1)])")   # api#3 merged, api#7 new
        self.assertEqual(page.js("lit()"), [["web#4", "2 of 3", True]], "api#3 passed over, api#7 at the end")
        page.js("press('revnow', 'web#4')")
        page.wait("posted.length === 1")
        page.js("setBands([pr('web', 4, 'reviewing', 10), pr('api', 7, 'me', 0.1)])")
        self.assertEqual(page.js("lit()"), [["api#7", "3 of 3", True]], "yours left after Review now: the light moved on")
        page.js("press('roundnext', 'api#7')")
        self.assertEqual(page.js("document.querySelector('#prs .roundend p').textContent"),
                         "3 of 3: 0 approved, 1 reviewed, 2 skipped. The skipped one stays in Your turn.",
                         "where the skipped ones are now: api#1 has left the bands")

        page.js("cardWanted = {name: 'web', pr: 4, terminal: false}; tab = 'web';"
                " setBands([pr('web', 2, 'ready', 2), pr('web', 4, 'me', 10)])")
        self.assertEqual(page.js("lit()"), [["web#4", "1 of 2 · then Ready for your approval", False],
                                            ["web#2", "1 of 2 · then Your turn", False]],
                         "a notification's card has Next, and so has the first; the end frame gave way")
        page.js("press('roundnext', 'web#4')")
        self.assertEqual(page.js("lit()"), [["web#2", "2 of 2", True]], "the round started from the notification's card")
        page.js("chooseTab('all')")
        self.assertEqual(page.js("[lit(), document.querySelectorAll('#prs .card.onround').length]"),
                         [[["web#2", "1 of 2 · then Your turn", False]], 0], "another tab: the round ended")
        self.assertEqual([path for path, _ in page.js("posted")], ["/api/action"])
        self.assertEqual(page.errors(), [])

    def test_next_counts_only_an_approval_the_server_took_and_moves_on_when_its_card_leaves(self):
        """An Approve the server refuses (a new push) is not counted: the PR is skipped. One it takes moves the PR out
        of Ready: the light goes to the next card by itself, and the end frame counts it approved."""
        page = self.round_page()
        page.js("tab = 'all', setBands([pr('api', 1, 'ready', 5), pr('web', 2, 'ready', 2), pr('api', 9, 'ready', 1.5),"
                " pr('api', 3, 'me', 1)])")
        page.js("press('roundnext', 'api#1')")
        page.js("api.post = async (path, body) => (posted.push([path, body]), {ok: false, message: 'web #2: a new push'}); 0")
        page.js("press('approve', 'web#2')")
        page.wait("posted.length === 1 && !locks.has('approve:web#2')")
        page.js("press('roundnext', 'web#2')")
        self.assertEqual(page.js("lit()"), [["api#9", "3 of 4 · then Your turn", True]])
        page.js("api.post = async (path, body) => (posted.push([path, body]), {ok: true, message: 'Approved'}); 0")
        page.js("press('approve', 'api#9')")
        page.wait("posted.length === 2 && !locks.has('approve:api#9')")
        page.js("setBands([pr('api', 1, 'ready', 5), pr('web', 2, 'ready', 2), pr('api', 9, 'done', 1.5), pr('api', 3, 'me', 1)])")
        self.assertEqual(page.js("lit()"), [["api#3", "4 of 4", True]], "approved: it left Ready, the light moved on")
        page.js("press('roundnext', 'api#3')")
        self.assertEqual(page.js("document.querySelector('#prs .roundend p').textContent"),
                         "4 of 4: 1 approved, 0 reviewed, 3 skipped. The skipped ones stay in Ready for your approval and Your turn.")
        self.assertEqual(page.js("nextRound.endText({total: 1, approved: 0, reviewed: 0, skipped: 1, staying: 1, stay: ['Your turn']})"),
                         "1 of 1: 0 approved, 0 reviewed, 1 skipped. The skipped one stays in Your turn.")
        self.assertEqual(page.errors(), [])

    def test_a_pr_built_on_another_open_pr_is_grey_base_moved_when_it_moves_red_only_on_a_conflict(self):
        """Item: "A PR of yours built on another open PR shows grey "Base moved" when that PR moves, red only on a
        conflict". The maintainer: "ok" to grey; rebasing on every push of the base PR is churn. Behind its base PR
        with no conflict: grey Base moved, folded, its line muted with Copy as prompt; a conflict with it: red
        Conflicts; behind main: red Behind main; queued or reviewing behind its base PR: folded; a rebase of it that
        skipped stays red."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        # set again before each look (a status read replaces them)
        page.js("""window.setMine = () => { const one = state.myPrs[0];
            const pr = (number, behindMain, extra) => Object.assign({}, one, {number, behindMain, current: true, queued: null,
              background: null, startsByItself: false, conflict: null, rebase: null, follows: null, activeAt: '2026-10-06T10:00:00Z',
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}, extra);
            const moved = {branch: 'feature/x', main: null, forked: null, behind: 1, pr: 72, conflicts: false, url: null};
            state.myPrs = [pr(1, moved), pr(2, Object.assign({}, moved, {conflicts: true})),
              pr(3, {branch: 'main', main: 'a0a0a0a', forked: null, behind: 2, pr: null, conflicts: false, url: null}),
              pr(4, moved, {queued: {why: 'auto', place: 2}})];
            renderPrs(); return 0; }; 0""")
        cards = ("tab = MINE_TAB, setMine(), [...document.querySelectorAll('.minecard')].map(c => [c.id.replace('mine-api-', ''),"
                 " c.querySelector('.state').textContent, c.className.replace('card minecard ', '')])")
        self.assertEqual(page.js(cards), [["2", "Conflicts", "s-red open"], ["3", "Behind main", "s-red open"],
                                          ["1", "Base moved", "s-grey"], ["4", "Queued", "s-grey"]],
                         "red needs you, open; Base moved folded with the quiet ones, and so is one queued behind its base PR")
        self.assertEqual(page.js("setMine(), document.querySelector('.band.mine > .bandnote').firstChild.textContent"),
                         "2 need you · 1 queued · 1 base moved")
        line = ("(n => { const d = document.createElement('div'); d.innerHTML = rebaseUi.line(state.myPrs.find(p => p.number === n));"
                " const l = d.firstElementChild; return [l.className, l.querySelector('span').textContent, !!l.querySelector('[data-rebase]')]; })")
        self.assertEqual(page.js(f"setMine(), {line}(1)"), ["behind moved", "Base moved: 1 commit of feature/x (#72) is not in this branch.", True],
                         "its line names the PR it builds on; Copy as prompt kept")
        self.assertEqual(page.js(f"setMine(), [{line}(2), {line}(3)].map(l => l.slice(0, 2))"),
                         [["behind", "Conflicts with feature/x."], ["behind", "Behind main (a0a0a0a): 2 commits of main are not in this branch."]])
        colours = """(() => { mineFold['api#1'] = {kind: 'basemoved Base moved', open: true}; setMine();
            const c = n => getComputedStyle(document.querySelector('#mine-api-' + n + ' .behind')).color;   // a conflict's: in its Open row
            const muted = (e => { e.style.color = 'var(--muted)'; document.body.append(e); const v = getComputedStyle(e).color; e.remove(); return v; })(document.createElement('i'));
            delete mineFold['api#1']; return [c(1) === muted, c(3) === muted, c(2) === c(3)]; })()"""
        self.assertEqual(page.js(colours), [True, False, True], "opened, the Base moved line is muted; the others red")
        reviewing = ("(b => [1, 3].map(n => mineState(Object.assign({}, state.myPrs.find(p => p.number === n), {background: b})).needs))"
                     "({phase: 'reviewing', startedAt: '2026-10-06T10:00:00Z'})")
        self.assertEqual(page.js(f"setMine(), {reviewing}"), [False, True], "reviewing: behind its base PR stays folded, behind main opens")
        skipped = ("setMine(), (s => [s.word, s.colour, s.needs])(mineState(Object.assign({}, state.myPrs[0],"
                   " {rebase: {state: 'skipped', text: 'not rebased: the check failed', at: '2026-10-06T10:00:00Z'}})))")
        self.assertEqual(page.js(skipped), ["Behind feature/x", "red", True], "a rebase of it that skipped stays red, as every skip")
        self.assertEqual(page.errors(), [])

    def test_your_prs_card_says_when_its_checks_fail(self):
        """Item: "Your PR's card says when its checks fail". The maintainer, on a card green "Nothing found" while its
        required test check was red: "ci failed, nothing here". A required check red: a red line "test failed ·
        required · <time>" opening the run, the card open; with nobody on it, your move: the row amber "Your move · 1
        failing check", "test failed" under it (specs/mycard-owners-accepted.png, #194); with a session on it, the
        card red and the review's word kept; one GitHub does not require: an amber line without "required", the card
        amber and folded; green again: no line, the review's green. The panel's row says "test failed" in red unless
        something more urgent shows there."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("""window.setMine = (ci, more) => { const one = state.myPrs[0];   // set again before each look
            state.myPrs = [Object.assign({}, one, {ci, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, thread: null, ready: null, calls: [],
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        run = "https://github.com/acme/api/actions/runs/7/job/8"
        test = {"name": "test", "required": True, "url": run, "at": "2026-10-06T19:42:00Z"}
        labeler = {"name": "labeler", "required": False, "url": None, "at": "2026-10-06T19:40:00Z"}
        red = {"state": "red", "running": 0, "failing": [test, labeler], "redAt": test["at"]}
        amber = {"state": "amber", "running": 0, "failing": [labeler], "redAt": None}
        card = ("(c => [c.className.replace('card minecard ', ''), c.querySelector('.state').textContent,"
                " [...c.querySelectorAll('.cifail')].map(l => [l.className, l.textContent, (l.querySelector('a') || {}).href || null])])"
                "(document.querySelector('.minecard'))")
        at, at2 = page.js("[when('2026-10-06T19:42:00Z'), when('2026-10-06T19:40:00Z')]")
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), {card}"), ["s-amber open", "Your move · 1 failing check", [
            ["cifail red", f"test failed · required · {at}", run], ["cifail amber", f"labeler failed · {at2}", None]]],
            "a line per failing check, required first; nobody on it: your move, as the opened card's sentence says")
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), document.querySelector('.minecard > .top .mwhen').textContent"),
                         "test failed", "under it, the check that failed")
        on_it = {"thread": {"tell": None, "owners": {"check:test": {"kind": "on it", "who": "API-12", "since": test["at"]}}}}
        self.assertEqual(page.js(f"setMine({json.dumps(red)}, {json.dumps(on_it)}), {card}")[:2], ["s-red open", "Nothing found"],
                         "a session on it: not your move, the review's word stays, in red")
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), document.querySelector('.band.mine > .bandnote').firstChild.textContent"),
                         "1 need you", "never also clean")
        self.assertEqual(page.js(f"setMine({json.dumps(red)}, {{review: null, current: false}}),"
                                 " document.querySelector('.band.mine > .bandnote').firstChild.textContent"),
                         "1 need you", "never also not reviewed")
        self.assertEqual(page.js(f"setMine({json.dumps(amber)}), {card}"), ["s-green", "Nothing found", []], "only a check that is not required fails: the green card's word, not the check's")
        key = "state.myPrs[0].repo + '#' + state.myPrs[0].number"
        self.assertEqual(page.js(f"mineFold[{key}] = {{kind: 'clean labeler failed', open: true}}, setMine({json.dumps(amber)}), {card}"),
                         ["s-green open", "Nothing found", [["cifail amber", f"labeler failed · {at2}", None]]], "the optional fold keeps it")
        page.js(f"delete mineFold[{key}], 0")
        self.assertEqual(page.js(f"setMine({json.dumps({'state': 'green', 'running': 0, 'failing': [], 'redAt': None})}), {card}"),
                         ["s-green", "Nothing found", []], "green again: no line")
        page.js(f"mineFold[{key}] = {{kind: foldKind(mineState(state.myPrs[0])), open: false}}, 0")   # you folded it
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), {card}")[0], "s-amber open", "failing again: it opens, it needs you")
        page.js(f"setMine({json.dumps(red)}, {json.dumps(on_it)}), mineFold[{key}] = {{kind: foldKind(mineState(state.myPrs[0]),"
                " state.myPrs[0]), open: false}, renderPrs(), 0")   # you folded it while a session had the check
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), {card}")[0], "s-amber open",
                         "the session let go: the row's new word opens it again")
        page.js(f"delete mineFold[{key}], 0")
        row = ("(d => (d.innerHTML = panelLists().mine.row({pr: state.myPrs[0], s: mineState(state.myPrs[0])}),"
               " (p => [p.className, p.textContent])(d.querySelector('.pn'))))(document.createElement('div'))")
        self.assertEqual(page.js(f"setMine({json.dumps(red)}), {row}"), ["pn red", "test failed"])
        behind = {"behindMain": {"branch": "main", "main": "a0a0a0a", "forked": None, "behind": 2, "pr": None, "conflicts": False}}
        self.assertEqual(page.js(f"setMine({json.dumps(red)}, {json.dumps(behind)}), {row}"), ["pn red", "behind main"],
                         "behind main says more: its word stays")
        read = dict(test, found={"verdict": "Main's: fix it in its own small PR.", "details": "- x", "at": test["at"]})
        line = page.js(f"setMine({json.dumps(dict(red, failing=[read, labeler]))}),"
                       " document.querySelector('.cifound .fhead').textContent")
        self.assertIn(f"Investigated · {at}", line)
        self.assertNotIn("the choice is yours", line, "a red check of yours is yours to fix (the maintainer, 2026-10-08)")
        self.assertEqual(page.errors(), [])

    def test_a_teammates_open_comment_shows_on_your_card_as_a_finding_and_a_change_request_turns_it_amber(self):
        """Item: "A teammate's open comment on your PR shows on its My PRs card as a finding". Its group "From
        reviewers" under the private review's: its first comment in full, "outdated", its replies (the newest 3, older
        behind "1 earlier reply"), path:line opening the thread in its row (part 3 of "My PRs' opened card says whose
        move it is"); your reply last: "answered, waits for <login>", muted and not counted. The card's
        word counts the open ones with the private review's; a change request outranks it: amber "Changes requested by
        <login>". Copy all as prompt takes the open ones with their URL and path:line."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        said = lambda n, by, mine=False: {"id": n, "by": by, "at": "2026-10-07T14:05:00Z", "text": f"Comment {n}.",
                                          "url": f"https://github.com/acme/api/pull/1#discussion_r{n}", "mine": mine}
        lena = {"id": "T1", "path": "src/db.py", "line": 42, "outdated": True, "url": "https://github.com/acme/api/pull/1#discussion_r1",
                "by": "lena", "answered": False, "mark": None, "comments": [said(n, "lena" if n % 2 else "sam") for n in range(1, 6)]}
        answered = dict(lena, id="T2", outdated=False, line=7, answered=True, comments=[said(6, "sam"), said(7, "me", True)])
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: [{id: 'f1', file: 'a.py', line: 1, problem: 'P.'}]}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        team = {"fromReviewers": {"threads": [lena, answered], "changesRequested": []}}
        card = ("(c => [c.className.replace('card minecard ', ''), c.querySelector('.state').textContent,"
                " c.querySelector('.mpart[data-part=open] .mohead').textContent,"
                f" {self.TEAM}.map(f => [f.classList.contains('marked'),"
                " f.querySelector('.ftext').textContent, f.querySelector('.fline').href, f.querySelectorAll('.thread > .tline').length,"
                " (f.querySelector('.tmore summary') || {}).textContent || null])])(document.querySelector('.minecard'))")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), {card}"), ["s-amber open", "2 findings", "Open · 2 that block", [
            [False, "outdated", lena["url"], 4, "1 earlier reply"],
            [True, "answered, waits for sam", lena["url"], 2, None]]],
            "the private one and lena's; the answered one muted, not counted")
        asks = {"fromReviewers": {"threads": [lena], "changesRequested": ["sam"]}}
        self.assertEqual(page.js(f"setMine({json.dumps(asks)}), (s => [s.word, s.colour, s.needs])(mineState(state.myPrs[0]))"),
                         ["Changes requested by sam", "amber", True], "a change request outranks the count")
        clean = {"fromReviewers": {"threads": [lena], "changesRequested": []}, "review": {
            "head": "x", "reviewedAt": "2026-10-06T10:00:00Z", "fixed": [], "findings": []}}
        self.assertEqual(page.js(f"setMine({json.dumps(clean)}), mineState(state.myPrs[0]).word"), "1 finding",
                         "a clean private review: the comment alone")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), mineState(Object.assign({{}}, state.myPrs[0],"
                                 " {background: {phase: 'reviewing', startedAt: '2026-10-07T10:00:00Z'}})).colour"),
                         "blue", "a review that runs keeps its blue")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), state.myPrs[0].background = {{phase: 'reviewing', startedAt:"
                                 " '2026-10-07T10:00:00Z'}, mineFold[state.myPrs[0].repo + '#' + state.myPrs[0].number] ="
                                 " {kind: foldKind(mineState(state.myPrs[0])), open: true}, renderPrs(),"
                                 " [...document.querySelectorAll('.minecard [data-copy]')].map(b => b.dataset.copyId || 'all')"),
                         ["T1", "T2"], "while a review runs: each comment's Copy, no Copy all of the hidden findings")
        prompt = page.js(f"setMine({json.dumps(team)}), promptOf(((pr) => pr.review.findings.concat(teamUi.prompted(pr)).filter(f => !f.mark))(state.myPrs[0]))")
        self.assertIn("2. src/db.py:42\n   A teammate's comment, from lena on GitHub (https://github.com/acme/api/pull/1#discussion_r1), on an outdated line:", prompt)
        self.assertIn("lena: Comment 5.", prompt)
        self.assertNotIn("Comment 7.", prompt, "an answered thread is not copied with the open ones")
        self.assertEqual(page.errors(), [])

    def test_a_comment_told_to_your_session_shows_who_is_on_it_under_it(self):
        """Item: "A session's ack names the comment it was told, not findings already fixed." The session's ack of a
        teammate's comment shows under it as a finding's owner line, keyed by the comment's label (bin/owners.py):
        "API-12 is on it · 3 min"; its not-mine with its why, as it has no moves; a comment nobody answered has
        none."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        said = lambda n: {"id": n, "by": "lena", "at": "2026-10-07T14:05:00Z", "text": f"Comment {n}.",  # noqa: E731
                          "url": f"https://github.com/acme/api/pull/1#discussion_r{n}", "mine": False}
        base = {"path": "src/db.py", "line": 42, "outdated": False, "url": "https://github.com/acme/api/pull/1#discussion_r1",
                "by": "lena", "answered": False, "mark": None}
        threads = [dict(base, id=f"T{n}", label=f"c{n}", comments=[said(n)]) for n in (1, 2, 3)]
        team = {"fromReviewers": {"threads": threads, "changesRequested": []}}
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []},
              thread: {threads: {}, told: {}, waiting: {}, owners: {c1: {kind: 'on it', who: 'API-12',
                since: new Date(Date.now() - 180000).toISOString().replace(/\\.\\d+Z$/, 'Z'), comment: true},
                c2: {kind: 'not mine', who: 'API-7', at: '2026-10-07T14:10:00Z', why: "#1 is API-12's PR", comment: true}}}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        lines = page.js(f"setMine({json.dumps(team)}), {self.TEAM}.map(f => (f.querySelector('.ownerline') || {{}}).textContent || null)")
        self.assertEqual(len(lines), 3)
        self.assertTrue(lines[0].startswith("API-12 is on it · "), lines[0])
        self.assertTrue(lines[1].startswith("API-7 says not mine, ") and lines[1].endswith(': "#1 is API-12\'s PR"'),
                        lines[1])
        self.assertIsNone(lines[2], "no session answered c3: no owner line")
        self.assertEqual(page.errors(), [])

    def test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_sentence(self):
        """Item: "A teammate's comment goes through the same flow as a finding: fixed, your call, Auto-push, a reply
        to post." Under the comment your session's word as a finding's settle line ("fixed, staged · why" green,
        "your call · why" amber), the reply it drafted with Post, which sends exactly that comment's draft once; once
        posted and nothing else open, the card is green and folds like any settled one, and opened it says "replied";
        the opened row's sentence counts the open comments ("4 open findings wait for you."), never "Nothing open"
        while one is (ui/minesay/)."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        said = lambda n, by: {"id": n, "by": by, "at": "2026-10-07T14:05:00Z", "text": f"Comment {n}.",  # noqa: E731
                              "url": f"https://github.com/acme/api/pull/1#discussion_r{n}", "mine": False}
        base = {"path": "src/db.py", "line": 42, "outdated": False, "url": "https://github.com/acme/api/pull/1#discussion_r1",
                "by": "lena", "answered": False, "mark": None}
        fixed = dict(base, id="T1", label="c1", comments=[said(1, "lena")], said={
            "state": "fixed", "why": "inside the transaction now", "reply": "Moved it.\nSee the diff.", "at": "2026-10-07T15:00:00Z"})
        call = dict(base, id="T2", label="c2", line=7, comments=[said(2, "sam")], said={
            "state": "your call", "why": "it asks for a new table", "reply": "", "at": "2026-10-07T15:00:00Z"})
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null,
              ready: {ready: false, approval: false, missing: [{point: 2, kind: 'comments', say: '1 comment open \\u00b7 you', owner: 'you'}, {point: 7, kind: 'calls', say: '1 needs your call', owner: 'you'}]},
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: [{id: 'f1', file: 'a.py', line: 1, problem: 'P.', mark: 'done'}]}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        team = {"fromReviewers": {"threads": [fixed, call], "changesRequested": []}}
        rows = ("(p => [...document.querySelectorAll('.minecard .finding[id^=team-]')].sort((a, b) => p.indexOf(a.id) - p.indexOf(b.id)))(state.myPrs[0].fromReviewers.threads.map(t => 'team-' + state.myPrs[0].repo + '-' + state.myPrs[0].number + '-' + t.id)).map(f => [(f.querySelector('.fsettle') || {}).className,"
                " (f.querySelector('.fsettle') || {}).textContent, (f.querySelector('.tdtext') || {}).textContent || null,"
                " (f.querySelector('[data-teampost]') || {}).textContent || null])")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), {rows}"), [
            ["fsettle fs-fixed", "fixed, staged · inside the transaction now", "Moved it.\nSee the diff.", None],
            ["fsettle fs-call", "your call · it asks for a new table", None, None]], "the word under each; a fix's draft waits")
        self.assertEqual(page.js("document.querySelector('.minecard .tdraft .tdhead').textContent"),
                         "reply to post once the fix is pushed", "no Post before the fix is on GitHub")
        pushed = dict(fixed, said=dict(fixed["said"], pushed="4a1b2c3d"))
        self.assertEqual(page.js(f"setMine({json.dumps({'fromReviewers': {'threads': [pushed, call], 'changesRequested': []}})}), {rows}")[0],
                         ["fsettle fs-fixed", "fixed, pushed 4a1b2c3 · inside the transaction now", "Moved it.\nSee the diff.", "Post"],
                         "pushed: its reply has Post")
        page.js("window.realPost = api.post; window.posted = []; api.post = async (path, body) => (posted.push([path, body]),"
                " {ok: true, message: 'posted'}); 0")
        self.addCleanup(lambda: page.js("api.post = realPost; 0"))
        page.js(f"{self.OPEN_ROW}('.minecard [data-teampost]')")
        page.click(".minecard [data-teampost]")
        page.wait("posted.length === 1")
        number = page.js("state.myPrs[0].number")
        repo = page.js("state.myPrs[0].repo")
        self.assertEqual(page.js("posted"), [["/api/teamcomments/post", {"repo": repo, "pr": number, "id": "T1"}]])
        self.assertTrue(page.js("document.querySelector('.minecard [data-teampost]').disabled"), "one click, one post")
        posted = dict(pushed, answered=True, said=dict(pushed["said"], posted="2026-10-07T15:20:00Z"))
        replied = f"setMine({json.dumps({'fromReviewers': {'threads': [posted], 'changesRequested': []}, 'ready': {'ready': True, 'approval': False, 'missing': []}})})"
        card = "(c => [c.className.replace('card minecard ', ''), c.querySelector('.state').textContent])(document.querySelector('.minecard'))"
        self.assertEqual(page.js(f"{replied}, {card}"), ["s-green", "Nothing open"], "nothing left open: the card turns green and folds")
        opened = ("mineFold[state.myPrs[0].repo + '#' + state.myPrs[0].number] = {kind: foldKind(mineState(state.myPrs[0])),"
                  " open: true}, renderPrs()")   # you open it
        self.assertEqual(page.js(f"{replied}, {opened}, {rows}"),
                         [["fsettle fs-fixed", "fixed, pushed 4a1b2c3 · replied · inside the transaction now", "Moved it.\nSee the diff.", None]],
                         "posted: no Post again, and the line says it is replied")
        say = lambda more: page.js(f"(pr => mineSay.sentence(pr, mineState(pr)))"  # noqa: E731
                                   f"(Object.assign({{}}, state.myPrs[0], {json.dumps(more)}))")
        four = {"threads": [dict(base, id=f"T{n}", comments=[said(n, "lena")]) for n in range(1, 5)], "changesRequested": []}
        mine = {"current": True, "calls": [], "ci": None, "thread": None, "reviewDecision": None, "draft": False,
                "behindMain": None, "queued": None, "background": None, "conflict": None, "startsByItself": False}
        head = page.js("state.myPrs[0].head")
        self.assertEqual(say(dict(mine, review={"head": head, "findings": [{"id": "f1", "mark": "done"}]}, fromReviewers=four)),
                         "4 open findings wait for you.", "never Nothing open while a comment is open")
        self.assertEqual(say(dict(mine, review={"head": head, "findings": [{"id": "f1"}]}, fromReviewers=four)),
                         "5 open findings wait for you.", "yours and the teammates' counted together")
        answered = {"threads": [dict(t, answered=True) for t in four["threads"]], "changesRequested": []}
        self.assertEqual(say(dict(mine, review={"head": head, "findings": [{"id": "f1", "mark": "done"}]}, fromReviewers=answered)),
                         "Nothing open: it waits for a teammate's approval.", "answered ones are not open")
        self.assertEqual(page.errors(), [])

    def test_a_resolved_thread_says_resolved_a_reply_on_github_takes_the_draft_and_two_commits_say_so(self):
        """Item: "A PR of yours keeps one commit, and your session replies to and resolves review comments by your
        rules". The card reads GitHub: a thread resolved there says "resolved", muted, not counted; a reply of yours
        there takes the draft and its Post away. A PR of yours with more than one commit says "2 commits: fold them
        into one"; one commit, or a count not read yet, says nothing."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        said = lambda n, by, mine=False: {"id": n, "by": by, "at": "2026-10-07T14:05:00Z", "text": f"Comment {n}.",  # noqa: E731
                                          "url": f"https://github.com/acme/api/pull/1#discussion_r{n}", "mine": mine}
        word = {"state": "fixed", "why": "inside the transaction now", "reply": "Moved it.", "at": "2026-10-07T15:00:00Z",
                "pushed": "4a1b2c3d"}
        base = {"path": "src/db.py", "line": 42, "outdated": False, "url": "https://github.com/acme/api/pull/1#discussion_r1",
                "by": "lena", "mark": None, "said": word}
        resolved = dict(base, id="T1", answered=True, resolved=True, comments=[said(1, "lena")])
        replied = dict(base, id="T2", answered=True, replied=True, comments=[said(2, "lena"), said(3, "me", True)])
        waiting = dict(base, id="T3", answered=False, comments=[said(4, "lena")])
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, commits: 1,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        team = {"fromReviewers": {"threads": [resolved, replied, waiting], "changesRequested": []}}
        rows = ("(p => [...document.querySelectorAll('.minecard .finding[id^=team-]')].sort((a, b) => p.indexOf(a.id) - p.indexOf(b.id)))(state.myPrs[0].fromReviewers.threads.map(t => 'team-' + state.myPrs[0].repo + '-' + state.myPrs[0].number + '-' + t.id)).map(f => [f.classList.contains('marked'),"
                " (f.querySelector('.tanswered') || {}).textContent || null, !!f.querySelector('.tdraft'),"
                " !!f.querySelector('[data-teampost]')])")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), {rows}"), [
            [True, "resolved", False, False], [True, "answered, waits for lena", False, False], [False, None, True, True]],
            "resolved and replied: muted, no draft, no Post; the one still waiting keeps its Post")
        self.assertEqual(page.js("mineState(state.myPrs[0]).word"), "1 finding", "only the waiting one counts")
        line = "(document.querySelector('.minecard .onecommit') || {}).textContent || null"
        self.assertEqual(page.js(f"setMine({json.dumps(dict(team, commits=2))}), {line}"), "2 commits: fold them into one")
        self.assertIsNone(page.js(f"setMine({json.dumps(team)}), {line}"), "one commit: no line")
        self.assertIsNone(page.js(f"setMine({json.dumps(dict(team, commits=None))}), {line}"), "not read yet: no line")
        self.assertEqual(page.errors(), [])

    def test_a_comment_in_the_conversation_says_where_it_is_counts_and_your_reply_answers_it(self):
        """Item: "A teammate's comment in your PR's conversation, and a review's own text, show under From reviewers
        like a line comment": "in the conversation" or "in a review" where a line comment has path:line, its link
        opening the comment on GitHub; counted with the others; your reply after it: "answered, waits for lena"."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        pull = "https://github.com/acme/api/pull/1"
        said = lambda n, by, mine=False: {"id": n, "by": by, "at": "2026-10-07T14:05:00Z", "text": f"Comment {n}.",  # noqa: E731
                                          "url": f"{pull}#issuecomment-{n}", "mine": mine}
        base = {"path": None, "line": None, "outdated": False, "by": "lena", "mark": None, "resolved": False,
                "answered": False}
        talk = dict(base, id="IC_7", label="c7", kind="conversation", url=f"{pull}#issuecomment-7",
                    comments=[said(7, "lena")])
        reviewed = dict(base, id="PRR_8", label="c8", kind="review", url=f"{pull}#pullrequestreview-8", by="sam",
                        comments=[said(8, "sam")])
        answered = dict(talk, id="IC_9", label="c9", url=f"{pull}#issuecomment-9", answered=True,
                        comments=[said(9, "lena"), said(10, "me", True)])
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, commits: 1,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        team = {"fromReviewers": {"threads": [talk, reviewed, answered], "changesRequested": []}}
        rows = ("(p => [...document.querySelectorAll('.minecard .finding[id^=team-]')].sort((a, b) => p.indexOf(a.id) - p.indexOf(b.id)))(state.myPrs[0].fromReviewers.threads.map(t => 'team-' + state.myPrs[0].repo + '-' + state.myPrs[0].number + '-' + t.id)).map(f =>"
                " [f.querySelector('.fline').textContent, f.querySelector('.fline').getAttribute('href'),"
                " f.querySelector('.fline').title, (f.querySelector('.tanswered') || {}).textContent || null])")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), {rows}"), [
            ["in the conversation", f"{pull}#issuecomment-7", "This comment on GitHub", None],
            ["in a review", f"{pull}#pullrequestreview-8", "This comment on GitHub", None],
            ["in the conversation", f"{pull}#issuecomment-9", "This comment on GitHub", "answered, waits for lena"]])
        self.assertEqual(page.js("mineState(state.myPrs[0]).word"), "2 findings", "the answered one is not counted")
        self.assertTrue(page.js("teamUi.prompted(state.myPrs[0])[0].problem").startswith(
            f"A teammate's comment in the conversation, from lena on GitHub ({pull}#issuecomment-7):"))
        self.assertEqual(page.errors(), [])

    def test_an_approving_note_your_session_left_as_is_is_settled_with_its_why_and_keeps_post(self):
        """Item: "An approving review's note that your session left unchanged no longer holds Merge": muted, not
        counted, no "answered, waits for", under "settled" as "not changed" with the session's why; its drafted
        reply keeps Post."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        pull = "https://github.com/acme/api/pull/1"
        word = {"state": "not changed", "why": "it asks nothing beyond c14941", "reply": "It was so before.",
                "at": "2026-10-07T15:00:00Z"}
        noted = {"id": "PRR_8", "label": "c8", "kind": "review", "path": None, "line": None, "outdated": False,
                 "url": f"{pull}#pullrequestreview-8", "by": "sam", "mark": None, "resolved": False, "approved": True,
                 "answered": True, "replied": False, "noted": True, "said": word,
                 "comments": [{"id": 8, "by": "sam", "at": "2026-10-07T14:05:00Z", "text": "Small comment.",
                               "url": f"{pull}#pullrequestreview-8", "mine": False}]}
        page.js("""window.setMine = more => { const one = state.myPrs[0];
            state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, commits: 1,
              review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: []}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; 0""")
        team = {"fromReviewers": {"threads": [noted], "changesRequested": []}}
        shown = ("(f => [f.classList.contains('marked'), (f.querySelector('.tanswered') || {}).textContent || null,"
                 " f.querySelector('.fsettle').textContent, !!f.querySelector('[data-teampost]')])"
                 "(document.querySelector('.minecard .finding[id$=PRR_8]'))")
        # nothing in it needs you, so the card stays folded and draws no parts: opened as your click opens it
        opened = ("(pr => { mineFold[pr.repo + '#' + pr.number] = {kind: foldKind(mineState(pr), pr), open: true};"
                  " renderPrs(); return 0; })(state.myPrs[0])")
        self.assertEqual(page.js(f"setMine({json.dumps(team)}), {opened}, {shown}"),
                         [True, None, "not changed · it asks nothing beyond c14941", True])
        self.assertEqual(page.js("teamUi.open(state.myPrs[0]).length"), 0, "not counted")
        self.assertEqual(page.js("mineItems.settled(state.myPrs[0]).map(i => [i.ref, i.word])"), [["c8", "not changed"]])
        self.assertEqual(page.js("mineItems.open(state.myPrs[0]).length"), 0, "no owner line: nothing open")
        self.assertEqual(page.errors(), [])

    def test_a_pr_of_yours_is_a_row_and_each_finding_one_line_with_its_fold(self):
        """Item: "One look across the app", part 3 (mockups/redesign-rows; the opened row: mockups/card-structure; the
        maintainer, 2026-10-08, on a card: "invisible spoilers, a lot of information, no structure"). A PR of yours is
        a row: its title, the repo, number and size under it (yours: no author), a mark by its state's colour with
        the words under the state's, the time; its › is the row itself. A finding opened (part 3 of "My PRs' opened
        card says whose move it is"): what is wrong, its replies, then its row (where, its mark, Copy as prompt), its
        fix last behind a blue › with words ("The fix", "The suggested words"), which stays as you left it; one that
        waits for your call has its fix open; one with no fix has no fold."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        top = ("(s => { const d = document.createElement('div'); d.innerHTML = mineRowUi.top(Object.assign({}, state.myPrs[0],"
               " {number: 90, lines: 470, draft: true, author: 'me'}), s, {open: false, fact: '2nd', time: '5 min'});"
               " const t = d.firstElementChild, mark = t.querySelector('.pstate'); return [t.className,"
               " t.querySelector('.caret').getAttribute('aria-expanded'), t.querySelector('.caret').getAttribute('aria-label'),"
               " mark.className, t.querySelector('.pwhat .byline').textContent, t.querySelector('.mwhen').textContent,"
               " t.querySelector('.ptime').textContent]; })")
        repo = page.js("state.myPrs[0].repo")
        self.assertEqual(page.js(top + "({colour: 'amber', word: '2 findings'})"),
                         ["top", "false", f"Open {repo} #90", "pstate m-you", f"{repo} · 470 lines · draft", "2nd", "5 min"],
                         "yours: no author; what it waits for under the state's words, the time at the right")
        self.assertEqual([page.js(top + f"({{colour: '{c}', word: 'x'}})")[3] for c in ("red", "blue", "grey", "green")],
                         ["pstate m-fix", "pstate m-run", "pstate m-idle", "pstate m-idle"], "the mark by the state's colour")
        self.assertEqual(page.js(top + "({kind: 'reviewing', colour: 'amber', word: 'Paused'})")[3], "pstate m-run",
                         "a paused review is still reviewing: its mark, amber, never the needs-you ring")
        self.assertEqual(page.js("(d => (d.innerHTML = mineRowUi.rail([], {}, 'paused'), d.firstElementChild.className))"
                                 "(document.createElement('div'))"), "minerail paused", "its bar amber and still")
        pr = {"repo": "api", "number": 90, "url": "https://github.com/acme/api/pull/90",
              "thread": {"threads": {"f1": [{"who": "API-12", "at": "2026-10-08T15:00:00Z", "parts": []},
                                            {"who": "review", "at": "2026-10-08T15:02:00Z", "parts": []}]}},
              "settle": {"findings": {"f3": {"kind": "call", "text": "your call", "review": "keep it", "session": "drop it"}}},
              "review": {"head": "9000000", "findings": [
                  {"id": "f2", "where": "description", "problem": "The target is per upload.", "fix": "Per batch.", "severity": "minor"},
                  {"id": "f1", "file": "tests/upload/RetryTest.py", "line": 48, "problem": "The test never checks it.",
                   "fix": "assert calls == 1", "severity": "critical", "link": "https://github.com/acme/api/blob/9000000/tests/upload/RetryTest.py#L48"},
                  {"id": "f3", "file": "src/a.py", "line": 3, "problem": "Two fixes.", "fix": "Pick one.", "severity": "minor"},
                  {"id": "f4", "file": "src/b.py", "problem": "No fix.", "severity": "minor"}]}}
        drawn = page.js(f"(() => {{ const d = document.createElement('div'); d.innerHTML = (p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(pr)});"
                        f" return [findingsUi.left({json.dumps(pr)}), [...d.querySelectorAll('.finding')].map(f =>"
                        " [f.querySelector('.fside > .fline').textContent, f.querySelector('.fline').title,"
                        " [...f.children].map(e => e.className.split(' ')[0]), (f.querySelector('.ffold > summary') || {}).textContent || null,"
                        " !!(f.querySelector('.ffold') || {}).open, !!f.querySelector('.fside > .fend > [data-mark] + [data-copy]')])]; })()")
        self.assertEqual(drawn, [4, [
            ["tests/upload/RetryTest.py:48", "tests/upload/RetryTest.py, line 48, on GitHub at the head reviewed",
             ["ftext", "thread", "fside", "ffold"], "The fix", False, True],
            ["description", "The PR on GitHub", ["ftext", "fside", "ffold"], "The suggested words", False, True],
            ["src/a.py:3", "src/a.py, line 3, on GitHub at the head reviewed", ["ftext", "fside", "ffold"], "The fix", True, True],
            ["src/b.py", "src/b.py", ["ftext", "fside"], None, False, True]]],
            "critical first; what is wrong, its replies, its row (where in full first, its mark and Copy as prompt together), its"
            " fix last behind words; your call: its fix open; no fix: no fold (its severity and where are on its row)")
        redraw = f"(fd.innerHTML = (p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(pr)}), findingsUi.bind(fd), fd.querySelector('.ffold').open)"
        settle = "new Promise(done => setTimeout(() => done(0), 50))"   # its toggle event comes after the click's task
        page.js(f"window.fd = document.createElement('div'); document.body.append(fd); fd.innerHTML = (p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(pr)});"
                f" findingsUi.bind(fd); fd.querySelector('.ffold').open = true; {settle}")
        self.assertTrue(page.js(redraw), "opened, it stays open through a redraw (each status read draws the cards again)")
        page.js(f"fd.querySelector('.ffold').open = false; {settle}")
        self.assertFalse(page.js(redraw), "folded again, it stays folded")
        call = f"(fd.innerHTML = (p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(pr)}), findingsUi.bind(fd), fd.querySelectorAll('.ffold')[2].open)"
        page.js(f"fd.querySelectorAll('.ffold')[2].open = false; {settle}")
        self.assertFalse(page.js(call), "one waiting for your call, folded by you, stays folded")
        page.js("fd.remove(); 0")
        self.assertEqual(page.errors(), [])

    def test_an_opened_row_says_in_one_sentence_what_it_waits_for_and_on_whom(self):
        """Item: "One look across the app", part 4 (mockups/card-structure; the maintainer, 2026-10-08, on #90's card:
        "invisible spoilers, a lot of information, no structure"). The closed row says what it waits for and on whom
        under its state's words ("waits for API-12"); opened, one muted sentence comes first: what it waits for, on
        whom, then its checks ("2 open findings wait for API-12. Checks green."), from what the status already has
        (ui/minesay/)."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        base = {"current": True, "calls": [], "ci": None, "thread": None, "reviewDecision": None, "draft": False,
                "behindMain": None, "queued": None, "background": None, "conflict": None, "startsByItself": False,
                "rebase": None, "fromReviewers": None}
        say = lambda more: page.js(f"(pr => mineSay.sentence(pr, mineState(pr)))"  # noqa: E731
                                   f"(Object.assign({{}}, state.myPrs[0], {json.dumps(base)}, {json.dumps(more)}))")
        head = page.js("state.myPrs[0].head")
        two = {"head": head, "reviewedAt": "2026-10-08T14:59:00Z", "findings": [{"id": "f1", "severity": "critical"}, {"id": "f2"}]}
        clean = dict(two, findings=[])
        tell = lambda state: {"tell": {"state": state, "name": "API-12", "number": 90}}  # noqa: E731
        green = {"state": "green", "failing": [], "running": 0}
        self.assertEqual(say({"review": two, "thread": tell("telling"), "ci": green}),
                         "2 open findings wait for API-12. Checks green.", "card-structure.png's row")
        repo = page.js("state.myPrs[0].repo")
        named = lambda name, **told: {"tell": dict({"state": "telling", "name": name, "number": 90}, **told)}  # noqa: E731
        self.assertEqual(say({"review": two, "thread": named(f"API-12-{repo}")}), "2 open findings wait for API-12.",
                         "its short name, as its items' owner lines say it")
        self.assertEqual(say({"review": two}), "2 open findings wait for you.", "nothing told: you")
        red = {"state": "red", "running": 0, "failing": [{"name": "lint", "required": False}, {"name": "test", "required": True}]}
        self.assertEqual(say({"review": clean, "ci": red, "reviewDecision": "APPROVED"}),
                         "Nothing open from the review. The check test failed.", "a required check named first, before the approval")
        self.assertEqual(say({"review": clean, "ci": dict(red, state="amber", failing=red["failing"][:1])}),
                         "Nothing open: it waits for a teammate's approval. The check lint failed, but it is not required.")
        self.assertEqual(say({"review": clean, "reviewDecision": "APPROVED", "ci": dict(green, state="running")}),
                         "Approved, nothing open. Checks running.")
        self.assertEqual(say({"review": clean, "draft": True}), "Nothing open. It is a draft.")
        self.assertEqual(say({"review": None, "current": False}), "No private review yet.")
        self.assertEqual(say({"review": clean, "current": False}), "Changed since its private review.")
        self.assertEqual(say({"review": clean, "current": False, "changedSince": "API-4816 edited"}),
                         "Changed since its private review: API-4816 edited.", "why: its ticket changed in Jira")
        self.assertEqual(say({"review": clean, "current": False, "changedSince": "architecture changed"}),
                         "Changed since its private review: architecture changed.", "why: a reference repo changed")
        self.assertEqual(say({"review": None, "current": False, "startsByItself": True}),
                         "Waits for its private review, which starts by itself.")
        self.assertRegex(say({"review": None, "current": False, "queued": {"why": "auto", "at": "2026-10-08T14:59:00Z",
                                                                           "place": 2}}), r"^In line for its private review: \S")
        self.assertEqual(page.js("mineSay.sentence(Object.assign({}, state.myPrs[0], {queued: {pushes: 2, quietUntil: 'x'}, ci: null,"
                                 " calls: []}), {kind: 'queued', when: '#90 · waits until you stop pushing · starts 16:07'})"),
                         "Waits until you stop pushing, then its private review starts.", "a sentence, never waits twice")
        ran = {"phase": "reviewing", "startedAt": "2026-10-08T14:59:00Z"}
        self.assertEqual(say({"background": ran}), "The private review runs.")
        self.assertEqual(say({"background": dict(ran, asking=True)}), "The private review runs and may be waiting for your answer.")
        self.assertEqual(say({"review": clean, "behindMain": {"branch": "main", "behind": 2}}), "Behind main.")
        self.assertEqual(say({"review": clean, "behindMain": {"branch": "main", "behind": 2, "conflicts": True}}),
                         "In conflict with main.")
        self.assertEqual(say({"review": clean, "behindMain": {"branch": "feature/x", "pr": 72, "behind": 1}}),
                         "The PR it builds on moved.")
        named = dict(base, review=two, thread={"tell": {"state": "telling", "name": "<b>API-12</b>", "number": 90}})
        page.js(f"state.myPrs = [Object.assign({{}}, state.myPrs[0], {json.dumps(named)})]; tab = MINE_TAB; renderPrs(); 0")
        card = page.js("(c => [[...c.children].map(e => e.className).slice(0, 3), c.querySelector('.mmsay').textContent,"
                       " getComputedStyle(c.querySelector('.mmsay')).fontSize,"
                       " c.querySelector('.mmwho').querySelectorAll('b, i').length])"
                       "(document.querySelector('.minecard.open'))")
        self.assertEqual(card, [["top", "mready", "mmove"], "<b>API-12</b> gets 2 findings next.", "14.5px", 0],
                         "ready or not first under the row, then whose move, 14.5 px (mockups/mycard-rival: .rv-say); a"
                         " session's name is text, never markup")
        self.assertEqual(page.errors(), [])

    def test_a_required_check_that_runs_on_a_pr_of_yours_is_named_with_since_when(self):
        """Item: "A My PRs card says which check still runs and since when." (mockups/ci-running; the maintainer,
        2026-10-08: "the PR I have is not showing the CI status, all looks green and auto merge is on, but not
        merged"). A required check that runs on a PR with nothing open: the row says "Waits for test" with a still blue
        mark and "running since 17:24" under it, then "then Merge merges it" when that is all Merge waits for, else
        "approved" when approved; two: "Waits for 2 checks", both named. Opened: the sentence and the Not ready fold's row
        "test running", GitHub on it (since "A My PRs card opens in four calm parts": no Checks part, no Merge line
        for a wait). One GitHub does not require changes nothing; a failed one, or something that needs you, shows as today."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")               # no more reads: the PRs stay as set here
        head = page.js("state.myPrs[0].head")
        base = {"ready": None, "current": True, "calls": [], "thread": None, "reviewDecision": "APPROVED", "draft": False, "behindMain": None,
                "queued": None, "background": None, "conflict": None, "startsByItself": False, "rebase": None,
                "fromReviewers": None, "merge": None, "review": {"head": head, "reviewedAt": "2026-10-08T14:59:00Z", "findings": []}}
        since = "2026-10-08T15:24:00Z"
        at = page.js(f"when({json.dumps(since)})")
        run = lambda name, required=True: {"name": name, "required": required, "since": since,  # noqa: E731
                                           "url": f"https://github.com/acme/api/actions/runs/{len(name)}"}
        ci = lambda *checks: {"state": "running", "running": len(checks), "passed": 8, "failing": [],  # noqa: E731
                              "runningChecks": list(checks)}
        pr = lambda more: f"Object.assign({{}}, state.myPrs[0], {json.dumps(base)}, {json.dumps(more)})"  # noqa: E731
        say = lambda more: page.js(f"(pr => (s => [s.kind, s.word, s.colour, mineSay.sentence(pr, s), ciRunning.waits(pr, when)])"  # noqa: E731
                                   f"(mineState(pr)))({pr(more)})")
        merges = {"kind": "checks", "text": f"waits for test (running since {at})"}
        self.assertEqual(say({"ci": ci(run("test")), "merge": merges}),
                         ["checks", "Waits for test", "blue", "Approved and nothing open. Merge merges it when test passes.",
                          f"running since {at} · then Merge merges it"], "ci-running.png, 1")
        self.assertEqual(say({"ci": ci(run("test"))})[3:], ["Approved and nothing open. The check test still runs.",
                                                            f"running since {at} · approved"], "Merge off: ci-running.png, 2")
        self.assertEqual(say({"ci": ci(run("test")), "reviewDecision": None, "merge": {"kind": "waits", "text": "waits for an approval"}})[3:],
                         ["Nothing open: it waits for a teammate's approval. The check test still runs.", f"running since {at}"],
                         "Merge waits for more than the check")
        self.assertEqual(say({"ci": ci(run("test"), run("polaris"))})[1:],
                         ["Waits for 2 checks", "blue", "Approved and nothing open. The checks test and polaris still run.",
                          f"test, polaris running since {at} · approved"], "two: both named, ci-running.png, 4")
        self.assertEqual(say({"ci": ci(run("labeler", False))}),
                         ["clean", "Nothing found", "green", "Approved, nothing open. Checks running.", ""],
                         "one GitHub does not require: as today")
        red = dict(ci(run("test")), state="red", failing=[{"name": "lint", "required": True}])
        self.assertEqual(say({"ci": red}), ["clean", "Nothing found", "red", "Nothing open from the review. The check lint failed.",
                                            f"running since {at} · approved"], "a failed one: as today")
        self.assertEqual(say({"ci": ci(run("test")), "review": dict(base["review"], findings=[{"id": "f1"}])})[0], "findings",
                         "something open: its own words, the check only in its sentence")
        failed = dict(ci(run("test")), failing=[{"name": "labeler", "required": False}])
        self.assertEqual(say({"ci": failed})[:3], ["clean", "Nothing found", "green"], "one not required failed: the card keeps its word")
        self.assertEqual(say({"ci": ci(run("test")), "calls": [{"id": "f1"}]})[0], "clean", "a call of yours: as today")

        named = {"kind": "waits", "text": f"waits for test (running since {at})"}   # Merge waits for labeler too
        waiting = {"ready": False, "approval": True, "missing": [{"point": 6, "kind": "running", "say": "test running", "owner": "GitHub"}]}
        page.js(f"state.myPrs = [{pr({'ci': ci(run('test'), run('labeler', False)), 'merge': named, 'ready': waiting})}]; tab = MINE_TAB; renderPrs(); 0")
        row = page.js("(c => [c.classList.contains('open'), c.querySelector('.pstate').className, c.querySelector('.why').textContent,"
                      " c.querySelector('.mwhen').textContent, (m => [m.backgroundColor, m.boxShadow])(getComputedStyle(c.querySelector('.mk'))),"
                      " document.querySelector('.band.mine .bandnote .counts').textContent])(document.querySelector('.minecard'))")
        blue = page.js("(d => { d.style.color = 'var(--blue)'; document.body.append(d); const c = getComputedStyle(d).color;"
                       " d.remove(); return c; })(document.createElement('i'))")
        self.assertEqual(row, [False, "pstate m-chk", "Waits for test", "Not ready · 1 left before merge", [blue, "none"], "1 clean"],
                         "folded, nobody acts: a still blue mark; counted with the clean ones")
        page.js("document.querySelector('.minecard > .top').click(); 0")
        opened = page.js("(c => [c.querySelectorAll('.cirun').length, !!c.querySelector('.mpart[data-part=checks]'), !!c.querySelector('.mpart[data-part=merge]'),"
                         " [...c.querySelectorAll('.rfold .moitem')].map(i => [i.querySelector('.motitle').textContent, i.querySelector('.mostate').textContent])])"
                         "(document.querySelector('.minecard.open'))")
        self.assertEqual(opened, [0, False, False, [["test running", "GitHub"]]],
                         "no Checks part and no line for a wait; the Not ready fold's one row names the check, GitHub on it")
        self.assertEqual(page.errors(), [])

    def test_a_story_that_waits_for_someone_is_amber_on_its_card_and_clear_or_the_form_change_it(self):
        """Item: "A story can wait for someone: your session or the card sets "Waits for Lena: …", every PR of the
        story turns amber, and Merge holds." The card's "wait" (bin/waitmark.py) with a mark: the row amber "Waits for
        Lena", what for and its link's name under it; opened, its sentence first, the Waits part first with Clear (on
        the phone too), Merge's line held in amber; the panel's word. No mark: the card as before, and its ⋯ menu's
        Waits for someone… (the Mac only) opens a small form whose Set waits for who and what, then sets it; what it
        holds is "This PR and the ones on it" by default, or "The whole story" (2026-10-16: "yes on the narrower wait")."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; window.posted = []; api.post = async (path, body) => (posted.push([path, body]),"
                " {ok: true, message: 'done'}); 0")
        repo, number, head = page.js("[state.myPrs[0].repo, state.myPrs[0].number, state.myPrs[0].head]")
        mark = {"who": "Lena", "what": "which markets count as void?", "link": "https://acme.slack.com/archives/C1/p1",
                "linkName": "Slack", "by": "API-12", "at": "2026-10-12T14:02:00Z", "ticket": "API-3937"}
        base = {"current": True, "calls": [], "thread": None, "reviewDecision": "APPROVED", "draft": False, "behindMain": None,
                "queued": None, "background": None, "conflict": None, "startsByItself": False, "rebase": None,
                "fromReviewers": None, "ci": {"state": "green", "passed": 9, "failing": [], "runningChecks": []},
                "review": {"head": head, "reviewedAt": "2026-10-12T13:00:00Z", "findings": []}}
        pr = lambda more: f"Object.assign({{}}, state.myPrs[0], {json.dumps(base)}, {json.dumps(more)})"  # noqa: E731
        held = {"wait": {"ticket": "API-3937", "mark": mark}, "merge": {"kind": "held", "text": "held: waits for Lena"}}
        page.js(f"state.myPrs = [{pr(held)}]; tab = MINE_TAB; renderPrs(); 0")
        row = page.js("(c => [c.classList.contains('s-amber'), c.querySelector('.why').textContent, c.querySelector('.mwhen').textContent,"
                      " c.querySelector('.mwhen a').href])(document.querySelector('.minecard'))")
        self.assertEqual(row, [True, "Waits for Lena", "which markets count as void? · Slack ↗", mark["link"]])
        self.assertEqual(page.js("(pr => (s => [s.kind, s.panel, mineSay.sentence(pr, s)])(mineState(pr)))(state.myPrs[0])"),
                         ["waiting", "waits for Lena", "Waits for Lena: which markets count as void? Checks green."])
        page.js("document.querySelector('.minecard > .top').click(); 0")
        opened = page.js("(c => [c.querySelector('.mmove').textContent, c.querySelector('.mpart').dataset.part,"
                         " c.querySelector('.mpart[data-part=waits] .mpname').textContent, c.querySelector('.wmline b').textContent,"
                         " c.querySelector('.mergeline').className, c.querySelector('.mergeline').textContent])(document.querySelector('.minecard.open'))")
        self.assertEqual(opened, ["Waits for Lena: which markets count as void?", "waits", "Waits", "Lena",
                                  "mergeline ml-held", "held: waits for Lena"], "its sentence first, the Waits part first")
        self.assertEqual(page.js("waitMark.item(state.myPrs[0], false)"), "", "the form: the Mac only")
        page.js("document.querySelector('[data-waitclear]').click(); 0")
        page.wait("posted.length === 1")
        self.assertEqual(page.js("posted[0]"), ["/api/waits/clear", {"ticket": "API-3937", "repo": repo, "pr": number}])

        page.js(f"state.myPrs = [{pr({'wait': {'ticket': 'API-3937', 'mark': None}, 'merge': None})}]; renderPrs(); 0")
        self.assertEqual(page.js("(pr => mineState(pr).kind)(state.myPrs[0])"), "clean", "no mark: the card as before")
        page.js("document.querySelector('.minecard > .top').click(); 0")   # a new state word: folded by the rule again
        self.assertEqual(page.js("[!!document.querySelector('.minecard.open'), !!document.querySelector('.minecard .mpart[data-part=waits]')]"),
                         [True, False], "opened, no Waits part")
        self.assertEqual(page.js("waitMark.item(Object.assign({}, state.myPrs[0], {wait: {ticket: null, mark: null}}), true)"), "",
                         "no form while Jira is asked for the story")
        page.js("document.querySelector('.minecard.open .cbmorebtn').click(); document.querySelector('[data-waitset]').click(); 0")
        page.wait("$('dialog').classList.contains('open') && !!document.getElementById('wmForm')")
        self.assertEqual(page.js("[$('dlgTitle').textContent, document.querySelector('#dlgFoot button.primary').disabled,"
                                 " document.activeElement.name]"), ["Waits for someone", True, "who"], "Set waits for who and what")
        self.assertEqual(page.js("[...document.querySelectorAll('#wmForm .wmscope')].map(l => [l.textContent, l.querySelector('input').checked])"),
                         [["This PR and the ones on it", True], ["The whole story API-3937", False]], "this PR and its stack by default")
        page.js("(f => { f.elements.who.value = 'Lena'; f.elements.what.value = 'which markets count as void?';"
                " f.dispatchEvent(new Event('input')); })(document.getElementById('wmForm')); 0")
        self.assertFalse(page.js("document.querySelector('#dlgFoot button.primary').disabled"))
        page.js("document.querySelector('#dlgFoot button.primary').click(); 0")
        page.wait("posted.length === 2")
        self.assertEqual(page.js("posted[1]"), ["/api/waits/set", {"ticket": "API-3937", "repo": repo, "pr": number,
                                                                    "who": "Lena", "what": "which markets count as void?", "link": "",
                                                                    "story": False}])
        page.wait("!$('dialog').classList.contains('open')")
        page.js("document.querySelector('[data-waitset]').click(); 0")
        page.wait("$('dialog').classList.contains('open') && !!document.getElementById('wmForm')")
        page.js("(f => { f.elements.who.value = 'Lena'; f.elements.what.value = 'is it?'; f.elements.scope[1].click();"
                " f.dispatchEvent(new Event('input')); })(document.getElementById('wmForm')); 0")
        page.js("document.querySelector('#dlgFoot button.primary').click(); 0")
        page.wait("posted.length === 3")
        self.assertTrue(page.js("posted[2][1].story"), "The whole story")
        self.assertEqual(page.errors(), [])

    def test_a_wait_on_you_says_your_go_and_what_you_do_once(self):
        """Item: "A wait on you says what you do and where, once." The maintainer, 2026-10-22, on a card that waited for
        their own name three times: "what does it wait for … what should I do I DON'T UNDERSTAND". A mark on you
        (bin/waits/: "yours"; here its who is your GitHub name): the row and the Merge step say "Your go", the
        checklist's Waits row "Your go · you"; what you do shows once, the opened card's sentence "Yours: …"; the Waits
        part keeps the link, what it holds and Clear; Merge "held: your go". Never your name."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")
        head = page.js("state.myPrs[0].head")
        move = "In session api-ops-77, say push. When that ops PR merges, press Clear."
        mark = {"who": "Sam Lee", "what": move, "link": "https://github.com/acme/api-ops/pull/77", "linkName": "GitHub",
                "by": "API-12", "at": "2026-10-21T12:28:00Z", "ticket": "API-3937", "pr": "api#118", "yours": True}
        more = {"current": True, "calls": [], "thread": None, "reviewDecision": "APPROVED", "draft": False, "behindMain": None,
                "queued": None, "background": None, "conflict": None, "startsByItself": False, "rebase": None,
                "fromReviewers": None, "ci": {"state": "green", "passed": 9, "failing": [], "runningChecks": []},
                "review": {"head": head, "reviewedAt": "2026-10-12T13:00:00Z", "findings": []},
                "ready": {"ready": False, "approval": True, "headsUp": [],
                          "missing": [{"point": 4, "kind": "go", "say": "Your go", "owner": "you", "act": move}]},
                "wait": {"ticket": "API-3937", "mark": mark}, "merge": {"kind": "held", "text": "held: your go"}}
        page.js(f"state.myPrs = [Object.assign({{}}, state.myPrs[0], {json.dumps(more)})]; tab = MINE_TAB; renderPrs(); 0")
        row = page.js("(c => [c.classList.contains('s-amber'), c.querySelector('.why').textContent, c.querySelector('.mwhen').textContent])"
                      "(document.querySelector('.minecard'))")
        self.assertEqual(row, [True, "Your go", "In session api-ops-77, say push. When that ops PR merges, pr… · GitHub ↗"],
                         "folded: your go, and what you do under it")
        self.assertEqual(page.js("mineState(state.myPrs[0]).panel"), "your go")
        page.js("document.querySelector('.minecard > .top').click(); 0")
        opened = page.js("(c => [c.textContent, c.querySelector('.mmove').textContent,"
                         " [...c.querySelectorAll('.mstage')].find(e => e.querySelector('b').textContent === 'Merge').querySelector('.mfact').textContent,"
                         " (n => [n.nextElementSibling.nextElementSibling.textContent, n.nextElementSibling.nextElementSibling.nextElementSibling.textContent])"
                         "([...c.querySelectorAll('.mready .mrname')].find(e => e.textContent === 'Waits')),"
                         " c.querySelector('.mpart[data-part=waits] .wmline').textContent, c.querySelector('.mergeline').textContent])"
                         "(document.querySelector('.minecard.open'))")
        text, sentence, step, checklist, part, merge = opened
        self.assertEqual(text.count(move), 1, "what you do, once")
        self.assertNotIn("Sam", text, "never your own name")
        self.assertEqual(sentence, f"Yours: {move}")
        self.assertEqual(step, "Your go")
        self.assertEqual(checklist, ["Your go", "you"])
        self.assertEqual(part, "GitHub ↗ · api #118 and the PRs on it · set by API-12, " + page.js("when('2026-10-21T12:28:00Z')") + " · Clear")
        self.assertEqual(merge, "held: your go")
        self.assertEqual(page.errors(), [])

    def test_an_opened_card_is_in_named_parts_on_its_own_surface_with_a_caret(self):
        """Item: "My PRs' opened card in named parts: Open, Session, Checks, Merge, Review, on its own surface, a › on
        each row." (specs/mycard-parts.md; mockups/cardparts, C2 + ›). The maintainer, 2026-10-09: "it is unclear where
        what starts, a bit of a jumble", then "your pick". An opened card sits on a darker surface of its own; whose
        move it is and where it stands (since "My PRs' opened card says whose move it is", part 1: the Session part
        went into the sentence), no line in it; then Open (and Settled) over the card under no name, each other part
        with its name on its first line, Merge only when it holds, Review, and the buttons last. No Checks part
        (since "A My PRs card opens in four calm parts": Ready and the Open rows say it). No grey status line: the
        review's facts are on the Review part's last line, no steps fold, no "review done". A › before each title
        points right, down once opened, and turns with a click on the row. At 320 px each name is a heading over its
        part, and nothing runs past the card."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")               # no more reads: the PRs stay as set here
        page.js("""window.setParts = () => { const one = state.myPrs[0], at = '2026-10-09T10:00:00Z', later = '2026-10-09T23:00:00Z';
            const steps = ['Ticket', 'Code', 'Find'].map(name => ({name, what: name, state: 'done', actions: 2}));
            const pr = (number, extra) => Object.assign({}, one, {number, current: true, queued: null, background: null,
              behindMain: null, startsByItself: false, conflict: null, rebase: null, follows: null, calls: [], autoFix: {on: false},
              merge: null, thread: null, past: null, ci: {state: 'green', failing: [], running: 0, runningChecks: [], passed: 9},
              review: {head: one.head, reviewedAt: at, fixed: [], summary: 'A timeout can pay twice.', findings: [{id: 'f1',
                severity: 'critical', file: 'src/pay.py', line: 88, problem: 'The export has no key.', fix: 'Add a key.', mark: ''}]}}, extra);
            state.myPrs = [pr(1, {merge: {kind: 'waits', text: 'waits for 1 open finding'},
                thread: {tell: {name: 'API-12-api', session: 's1', state: 'telling', told: {status: 'delivered', at}}},
                background: {phase: 'done', model: 'Opus', closesAt: later, name: 'review-api-1', attach: 'tmux attach',
                  reviewed: {title: '3 steps done', steps, did: []}}}),
              pr(2, {review: {head: one.head, reviewedAt: at, fixed: [], findings: []}})];
            tab = MINE_TAB; renderPrs(); return 0; }; setParts()""")
        card, closed = "document.getElementById('mine-api-1')", "document.getElementById('mine-api-2')"
        self.assertEqual(page.js(f"[{card}.classList.contains('open'), {closed}.classList.contains('open'), [...{card}.children].map(e => e.className)]"),
                         [True, False, ["top", "mready", "mmove", "mstrip", "mparts", "cardbar"]],
                         "its row, Ready, whose move, where it stands, its parts, the buttons last")
        fill = "(e => getComputedStyle(e).backgroundColor)"
        self.assertEqual(page.js(f"[{fill}({card}) !== {fill}(document.querySelector('.band.mine')), {fill}({card}) !== 'rgba(0, 0, 0, 0)',"
                                 f" {fill}({closed}), getComputedStyle({card}).borderTopLeftRadius]"),
                         [True, True, "rgba(0, 0, 0, 0)", "10px"], "the opened card on its own darker surface; a closed row on the band's")
        self.assertEqual(page.js(f"[...{card}.querySelectorAll('.mparts > .mpart')].map(p => [p.dataset.part, p.classList.contains('wide')])"),
                         [["open", True], ["review", False]], "Open spans the card under no name; no Checks part (Ready and the Open rows say it); Merge only when it holds")
        parts = page.js(f"[...{card}.querySelectorAll('.mparts > .mpart:not(.wide)')].map(p => {{ const n = p.querySelector(':scope > .mpname').getBoundingClientRect(),"
                        " b = p.querySelector(':scope > .mpbody').getBoundingClientRect();"
                        " return [p.dataset.part, p.querySelector(':scope > .mpname').textContent, n.right <= b.left, n.top < b.top + 20 && n.bottom > b.top]; })")
        self.assertEqual(parts, [["review", "Review", True, True]],
                         "each part's name in the left column, on the same line as its part's first line, in the card's order")
        lines = (f"[...{card}.querySelectorAll('*')].filter(e => e.getClientRects().length && !e.closest('button, .switch')"
                 " && ['Top', 'Bottom'].some(side => (s => parseFloat(s['border' + side + 'Width']) > 0 && s['border' + side + 'Style'] !== 'none')"
                 "(getComputedStyle(e)))).map(e => e.className)")
        self.assertEqual(page.js(lines), [], "no line inside the opened card (mockups/mycard-rival): the strip is a surface")
        self.assertEqual(page.js(f"[{card}, {closed}].map(c => getComputedStyle(c, '::before').content)"), ["none", "none"],
                         "no band line beside an opened card")
        steps = page.js(f"(f => [f.querySelector('.csline').textContent, f.querySelector('[data-csdid]').textContent,"
                        f" !!f.closest('.mpart[data-part=review]'), !f.nextElementSibling, {card}.querySelectorAll('.csfold, .csteps').length,"
                        f" {card}.textContent.includes('review done')])({card}.querySelector('.csdone'))")
        self.assertEqual(steps, ["Reviewed · 3 steps · 6 actions · at " + page.js("state.myPrs[0].head.slice(0, 7)") + " · Opus · questions until "
                                 + page.js("when('2026-10-09T23:00:00Z')"), "What it did", True, True, 0, False],
                         "the review's facts on its one line, the Review part's last, What it did at its right; no steps fold,"
                         " no \"review done\" beside \"Reviewed\"")
        self.assertEqual(page.js(f"[{card}.querySelectorAll('.mstatus').length, {card}.textContent.includes('Details on GitHub')]"), [0, False],
                         "no grey status line under the folds")
        caret = "(c => [!!c.querySelector('.pwhat > .fcaret'), getComputedStyle(c.querySelector('.fcaret'), '::before').transform !== 'none'])"
        self.assertEqual(page.js(f"[{caret}({card}), {caret}({closed})]"), [[True, True], [True, False]],
                         "the caret before each title: down on the opened card, right on a closed one")
        self.assertEqual(page.js(f"(c => [c.querySelector('.fcaret').getBoundingClientRect().right <= c.querySelector('.title').getBoundingClientRect().left,"
                                 f" c.querySelector('.byline').getBoundingClientRect().left === c.querySelector('.title').getBoundingClientRect().left])({closed})"),
                         [True, True], "the repo line under the title's text, the caret before it")
        page.js(f"{closed}.querySelector('.pwhat .byline').click(); 0")
        self.assertEqual(page.js(f"[{closed}.classList.contains('open'), {caret}({closed})[1]]"), [True, True], "a click on the row opens it: its caret turns down")
        page.js("delete mineFold['api#2']; setParts(); 0")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 320, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        self.addCleanup(lambda: page.call("Emulation.clearDeviceMetricsOverride", {}))
        page.wait("innerWidth === 320")
        above = page.js(f"setParts(), [...{card}.querySelectorAll('.mpart:not(.wide)')].map(p => p.querySelector(':scope > .mpname').getBoundingClientRect().bottom"
                        " <= p.querySelector(':scope > .mpbody').getBoundingClientRect().top + 1)")
        self.assertEqual(above, [True] * len(parts), "a phone: each part's name a heading above its part")
        outside = (f"(card => {{ const c = card.getBoundingClientRect(); return [...card.querySelectorAll('*')].filter(e => {{"
                   " const r = e.getBoundingClientRect(); return r.width && (r.left < c.left - 0.5 || r.right > c.right + 0.5); })"
                   f".map(e => e.className.baseVal ?? e.className); }})({card})")
        self.assertEqual(page.js(f"setParts(), {outside}"), [], "nothing runs past the card")
        self.assertEqual(page.errors(), [])

    def test_settings_and_the_dialogs_are_flat_surfaces_with_look_a_headings(self):
        """Item: "One look across the app", part 4 (spec point 10: Settings and dialogs take the same surfaces,
        headings and spacing; mockups/redesign-rows). Settings and a dialog are one flat surface with a section's
        corners (14 px, no shadow: "3d is too oldschool"), their titles in Ubuntu Sans in the title colour, a
        Settings section's heading as a section's on the page (15.5 px, 650), its rows split by the faint line, the
        inner edge 18 px."""
        page = self.dashboard()
        colour = lambda token: page.js(f"(d => {{ d.style.color = 'var({token})'; document.body.append(d);"  # noqa: E731
                                       " const c = getComputedStyle(d).color; d.remove(); return c; })(document.createElement('i'))")
        style = lambda sel, *names: page.js(f"(s => [{', '.join(f's.{n}' for n in names)}])"  # noqa: E731
                                            f"(getComputedStyle(document.querySelector({json.dumps(sel)})))")
        page.js("openSettings(); 0")
        page.wait("!!document.querySelector('#settings .cfgsec.on > h3') && !!document.querySelector('#settings .cfgsec.on .field')")
        self.assertEqual(style("#settings .sheet", "borderTopLeftRadius", "boxShadow"), ["14px", "none"], "flat, a section's corners")
        family, color = style("#cfgTitle", "fontFamily", "color")
        self.assertEqual([family.split(",")[0], color], ['"Ubuntu Sans"', colour("--title")], "the title's font and colour")
        self.assertEqual(style("#settings .cfgsec.on > h3", "fontFamily", "fontSize", "fontWeight", "color"),
                         [family, "15.5px", "650", colour("--title")], "a section's heading, as on the page")
        self.assertEqual(style("#settings .cfgsec.on .field", "borderTopColor")[0], colour("--hair"), "rows split by the faint line")
        self.assertEqual(style("#settings .cfgmain", "paddingLeft", "paddingRight"), ["18px", "18px"])
        self.assertEqual(style("#errorsPanel .sheet", "paddingLeft", "borderTopLeftRadius", "boxShadow"), ["18px", "14px", "none"],
                         "the other sheets the same")
        page.js("closeSettings(); ask({title: 'Shut down PR Watch?', buttons: [{label: 'Cancel', value: 'cancel'}]}); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(style("#dialog .box", "borderTopLeftRadius", "boxShadow"), ["14px", "none"], "the dialog flat too")
        self.assertEqual(style("#dlgTitle", "fontFamily", "color"), [family, colour("--title")])
        self.assertEqual(style("#dialog .foot", "borderTopColor", "paddingLeft")[0:2], [colour("--hair"), "18px"])
        self.assertEqual(page.errors(), [])

    def test_the_other_panels_and_the_menus_are_look_a_too(self):
        """Item: "One look across the app", part 5 (spec point 10: Logs, Activity, Sessions, Errors, What's new, the tour
        and the menus take the same surfaces, headings and spacing; mockups/redesign-rows). The Logs sheet's tabs are
        the page's (14 px at 550, the chosen one in the title colour over a 2 px green line); its days are headings in
        the title font, not small grey capitals; every log row is Recent's (a plain 16 px icon, no tinted box, rows
        split by the faint line). Health is a section's heading. Activity and Sessions page with ‹ 1 2 ›, as Recent.
        A release's version is a heading; the menus, the tour's card and the toast are flat (no shadow)."""
        page = self.dashboard()
        colour = lambda token: page.js(f"(d => {{ d.style.color = 'var({token})'; document.body.append(d);"  # noqa: E731
                                       " const c = getComputedStyle(d).color; d.remove(); return c; })(document.createElement('i'))")
        style = lambda sel, *names, pseudo=None: page.js(f"(s => [{', '.join(f's.{n}' for n in names)}])"  # noqa: E731
                                                         f"(getComputedStyle(document.querySelector({json.dumps(sel)}), {json.dumps(pseudo)}))")
        title_font = page.js("getComputedStyle(document.querySelector('.side .sechead h2')).fontFamily")
        self.assertEqual(title_font.split(",")[0], '"Ubuntu Sans"')
        page.js("logSheet.open('events'); 0")
        page.wait("logSheet.shown() && !!document.querySelector('#logs-events .lfoot')")
        self.assertEqual(page.js("[...document.querySelectorAll('.logrows')].map(e => e.id)"),
                         ["timeline", "eventsList", "actList", "errorsList"], "Recent, Activity and each Logs tab: one row look")
        page.js("(probe => { probe.innerHTML = '<section class=\"lday\"><h3>Today</h3>' + logRow.html({icon: ICON.plus,"
                " colour: 'me', what: 'api #1: new PR', when: '14:41'}) + logRow.html({icon: ICON.dot, what: 'api #2: new PR',"
                " when: '14:42'}) + '</section>'; document.getElementById('logs-events').append(probe); })"
                "(Object.assign(document.createElement('div'), {id: 'rowProbe', className: 'llist logrows'})); 0")
        self.assertEqual(style('.ltabs [data-logtab="events"]', "fontSize", "fontWeight", "color", "borderBottomWidth"),
                         ["14px", "550", colour("--title"), "0px"], "the page's tab: the chosen one in the title colour")
        self.assertEqual(style('.ltabs [data-logtab="events"]', "height", "backgroundColor", pseudo="::after"),
                         ["2px", colour("--green")], "its green line")
        self.assertEqual(style('.ltabs [data-logtab="activity"]', "color")[0], colour("--muted"))
        self.assertEqual(style("#logsErrorsLink", "color", "fontWeight", "fontSize"), [colour("--muted"), "400", "13px"],
                         "its link grey, as the links beside the page's tabs")
        self.assertEqual(style("#rowProbe .lday h3", "fontFamily", "fontSize", "fontWeight", "color", "textTransform"),
                         [title_font, "14px", "650", colour("--title"), "none"], "a day is a heading, not grey capitals")
        self.assertEqual(style("#rowProbe .item .icon", "width", "backgroundColor", "borderTopLeftRadius", "color"),
                         ["16px", "rgba(0, 0, 0, 0)", "0px", colour("--amber")], "the icon plain in its colour, as in Recent")
        self.assertEqual(style("#rowProbe .item .what", "fontSize", "fontWeight"), ["13px", "550"])
        self.assertEqual(style("#rowProbe .item + .item", "borderTopColor")[0], colour("--hair"), "rows split by the faint line")
        self.assertEqual(style("#logs-events .lfoot", "borderTopColor")[0], colour("--hair"))
        page.js("document.getElementById('rowProbe').remove(); 0")
        drawn = page.js("(nav => { window.__asked = []; pager.into(nav, {page: 1, pages: 2, attr: 'data-act-page',"
                        " onPage: n => window.__asked.push(n)}); return [...nav.querySelectorAll('button')].map(b => [b.textContent,"
                        " b.getAttribute('aria-label'), b.disabled, b.getAttribute('aria-current'), b.dataset.actPage]); })"
                        "(document.createElement('nav'))")
        self.assertEqual(drawn, [["‹", "Previous page", True, None, "prev"], ["1", "Page 1 of 2", False, "page", "1"],
                                 ["2", "Page 2 of 2", False, None, "2"], ["›", "Next page", False, None, "next"]],
                         "Activity's: ‹ 1 2 ›, each button naming its page")
        self.assertEqual(page.js("(nav => { window.__asked = []; nav.id = 'navProbe'; document.body.append(nav);"
                                 " pager.into(nav, {page: 5, pages: 16, onPage: n => window.__asked.push(n)});"
                                 " ['prev', 'next', '6'].forEach(k => nav.querySelector(`[data-page=\"${k}\"]`).click());"
                                 " pager.into(nav, {page: 1, pages: 1, onPage: () => 0}); return [window.__asked, nav.hidden]; })"
                                 "(document.createElement('nav'))"), [[4, 6, 6], True], "‹ the page before, › the next; one page: none")
        page.js("document.getElementById('navProbe').remove(); 0")
        page.js("logSheet.close(); window.__went = []; (box => { document.body.append(box); parts.sessions.draw(box,"
                " Object.assign({}, parts.sessions.states['many pages'], {onPage: n => window.__went.push(n)})); })"
                "(Object.assign(document.createElement('div'), {id: 'pagerProbe'})); 0")
        sessions = page.js("[...document.querySelectorAll('#pagerProbe .pager [data-ses-page]')].map(b => b.textContent)")
        self.assertEqual(sessions, ["‹", "1", "2", "3", "›"], "Sessions' pages: ‹ 1 2 3 ›, no Previous / Next words")
        self.assertNotIn("Previous", page.js("document.getElementById('pagerProbe').textContent"))
        page.js("document.querySelector('#pagerProbe .pager .pv:last-child').click();"
                " [...document.querySelectorAll('#pagerProbe .pager .nums button')][0].click(); 0")
        self.assertEqual(page.js("window.__went"), [3, 1], "› goes to the next page, a number to its page")
        self.assertEqual(style("#pagerProbe .pager [aria-current]", "backgroundColor", "color", "fontWeight"),
                         [colour("--well"), colour("--title"), "650"], "the page shown on the sunken well, as Recent's")
        page.js("document.getElementById('pagerProbe').remove(); openErrors(); 0")
        page.wait("document.getElementById('errorsPanel').classList.contains('open')")
        self.assertEqual(style("#healthTitle", "fontFamily", "fontSize", "fontWeight", "color", "textTransform"),
                         [title_font, "15.5px", "650", colour("--title"), "none"], "Health: a section's heading")
        self.assertEqual(style("#errorsPanel .health", "borderBottomColor")[0], colour("--hair"))
        page.js("closeErrors(); document.body.append(Object.assign(document.createElement('div'), {className: 'releases',"
                " id: 'entryProbe', innerHTML: '<div class=\"entry\"><div class=\"etitle\">v1.2.0</div></div><div class=\"entry\"></div>'})); 0")
        self.assertEqual(style("#entryProbe .etitle", "fontFamily", "fontSize", "fontWeight", "color"),
                         [title_font, "15.5px", "650", colour("--title")], "a release's version is a heading")
        self.assertEqual(style("#entryProbe .entry + .entry", "borderTopColor")[0], colour("--hair"))
        page.js("document.getElementById('entryProbe').remove(); document.getElementById('everyBtn').click(); 0")
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(style("#everyMenu", "boxShadow", "borderTopLeftRadius"), ["none", "14px"], "a menu is flat: its edge only")
        page.key("Escape", 27)
        page.js("startTour(); 0")
        page.wait("!document.getElementById('tour').hidden")
        self.assertEqual(style("#tourCard", "boxShadow", "borderTopLeftRadius", "paddingLeft"), ["none", "14px", "18px"],
                         "the tour's card: flat, a section's corners and inner edge")
        self.assertEqual(style("#toast", "boxShadow")[0], "none")
        self.assertEqual(page.errors(), [])

    def test_out_of_scope_criteria_sit_under_a_closed_fold_of_their_own(self):
        """Item: "A My PRs card's criteria fold hides the out-of-scope ones under a fold of their own". Two met and
        three out of scope draw two rows and a closed fold "3 out of scope" holding the three; the summary is the same;
        with every row out of scope the fold is still closed; with none out of scope there is no fold."""
        page = self.dashboard()
        met = [{"ac": str(n), "says": f"Met {n}", "verdict": "met"} for n in (1, 2)]
        out = [{"ac": str(n), "says": f"Out {n}", "verdict": "out of scope"} for n in (3, 4, 5)]
        def drawn(rows):
            pr = {"review": {"acs_from": "Acceptance criteria", "acs_numbered": True, "acs": rows}}
            return page.js(f"(() => {{ const d = document.createElement('div'); d.innerHTML = criteriaUi.html({json.dumps(pr)});"
                           " const f = d.querySelector('details.acout');"
                           " return [[...d.querySelectorAll('.acrow')].filter(e => !e.closest('details')).length,"
                           " f ? [f.querySelector('summary').textContent, f.open, f.querySelectorAll('.acrow').length] : null,"
                           f" criteriaUi.words({json.dumps(pr)})]; }})()")
        self.assertEqual(drawn(met + out), [2, ["3 out of scope", False, 3], "AC <b>2</b> of 5 met · 3 out of scope"])
        self.assertEqual(drawn(out)[:2], [0, ["3 out of scope", False, 3]])
        self.assertEqual(drawn(met)[:2], [2, None])

    def test_an_opened_out_of_scope_fold_stays_open_through_a_redraw(self):
        """Each status read draws the cards again: the out-of-scope fold you opened stays open, folded stays folded,
        and another PR's fold stays closed."""
        page = self.dashboard()
        pr = lambda n: {"repo": "api", "number": n, "review": {"acs_from": "Acceptance criteria", "acs_numbered": True,
                        "acs": [{"ac": "1", "says": "Out", "verdict": "out of scope"}]}}
        redraw = (f"(ad.innerHTML = criteriaUi.html({json.dumps(pr(1))}) + criteriaUi.html({json.dumps(pr(2))}), criteriaUi.bind(ad),"
                  " [...ad.querySelectorAll('details.acout')].map(d => d.open))")
        settle = "new Promise(done => setTimeout(() => done(0), 50))"   # its toggle event comes after the change's task
        page.js(f"window.ad = document.createElement('div'); document.body.append(ad); {redraw};"
                f" ad.querySelector('details.acout').open = true; {settle}")
        self.assertEqual(page.js(redraw), [True, False], "opened, it stays open; the other PR's stays closed")
        page.js(f"ad.querySelector('details.acout').open = false; {settle}")
        self.assertEqual(page.js(redraw), [False, False], "folded again, it stays folded")

    def test_a_cards_findings_come_critical_first_with_the_tickets_criteria_folded_under_them(self):
        """Item: "The first private review goes through the ticket criterion by criterion, critical first". The word
        counts the critical ones ("2 findings · 1 critical"), a critical finding comes first with its word, and the
        table is in the Review part's fold, its words on the line ("AC 6 of 7 met · 1 partly"), each row with where the
        code meets it and its test; a review with only a table still shows it."""
        page = self.dashboard()
        self.assertEqual(page.js("[findingsUi.word([{severity: 'critical'}, {severity: 'minor'}]), findingsUi.word([{}])]"),
                         ["2 findings · 1 critical", "1 finding"])
        self.assertEqual(page.js("mineState({number: 7, current: true, review: {reviewedAt: '2026-10-06T10:00:00Z', findings:"
                                 " [{id: 'f1', severity: 'critical'}, {id: 'f2', severity: 'minor'}, {id: 'f3', mark: 'done',"
                                 " severity: 'critical'}]}}).word"), "2 findings · 1 critical", "the card's word: the open ones")
        met = [{"ac": str(n), "verdict": "met"} for n in range(1, 7)]
        self.assertEqual(page.js(f"criteriaUi.summary({json.dumps(met + [{'ac': '7', 'verdict': 'partly'}])})"),
                         "AC 6 of 7 met · 1 partly")
        self.assertEqual(page.js("criteriaUi.summary([{verdict: 'met'}, {verdict: 'missed'}, {verdict: 'out of scope'},"
                                 " {verdict: 'partly'}])"), "AC 1 of 4 met · 1 partly · 1 missed · 1 out of scope")
        pr = {"repo": "api", "number": 199, "url": "https://github.com/acme/api/pull/199", "review": {
            "head": "1990000", "findings": [
                {"id": "f1", "file": "src/b.py", "line": 3, "problem": "Names a field oddly.", "severity": "minor"},
                {"id": "f2", "file": "src/a.py", "line": 9, "problem": "max_age is never compared.", "severity": "critical",
                 "ac": "2"}],
            "acs": [{"ac": "1", "says": "Retries three times", "verdict": "met", "file": "src/a.py", "line": 4,
                     "link": "https://github.com/acme/api/blob/1990000/src/a.py#L4", "test": "test_three_tries"},
                    {"ac": "2", "says": "Drops old messages", "verdict": "partly"}]}}
        drawn = page.js(f"(() => {{ const d = document.createElement('div'); d.innerHTML = (p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(pr)})"
                        f" + findingsUi.review({json.dumps(pr)});"
                        " return [[...d.querySelectorAll('.finding .fproblem')].map(e => e.textContent),"
                        " [...d.querySelectorAll('.finding')].map(e => e.id),"
                        f" criteriaUi.words({json.dumps(pr)}), d.querySelectorAll('.aclist summary').length,"
                        " [...d.querySelectorAll('.aclist .acrow')].map(e => e.textContent)]; })()")
        self.assertEqual(drawn, [["max_age is never compared.", "Names a field oddly."], ["finding-api-199-f2", "finding-api-199-f1"],
                                 "AC <b>1</b> of 2 met · 1 partly", 0,
                                 ["1Retries three timessrc/a.py:4test_three_triesmet", "2Drops old messagesno testpartly"]])
        only = dict(pr, review={"head": "1990000", "findings": [], "acs": pr["review"]["acs"]})
        self.assertIn('class="aclist"', page.js(f"findingsUi.review({json.dumps(only)})"), "nothing found, the table stays")
        self.assertEqual(page.js(f"(p => findingsUi.ordered(p.review.findings || []).map(f => findingsUi.one(p, f)).join(''))({json.dumps(only)})"), "", "nothing found: no Open part")

    def test_a_criterion_named_by_a_word_keeps_its_word_whole_and_the_texts_line_up(self):
        """Bug: "A criterion named by a word on a My PRs card breaks letter by letter: "M / et / ric"". The label
        column was 16px, made for "1" or "•", and the row breaks anywhere. Now one column for every row (subgrid), as
        wide as the widest label: each label on one line, every row's text at the same x; numbers only keep 16px; a
        label past about 9em wraps between its words, never inside one."""
        page = self.page("/gallery?only=criteria", "document.querySelectorAll('.gstate .acrow').length > 0")
        drawn = page.js("""(() => {
          const lines = label => { const text = label.firstChild, range = document.createRange(), out = []; let top = null;
            for (let i = 0; i < text.length; i++) { range.setStart(text, i); range.setEnd(text, i + 1);
              const rect = range.getClientRects()[0]; if (!rect) continue;
              if (Math.round(rect.top) !== top) { out.push(""); top = Math.round(rect.top); } out[out.length - 1] += text.data[i]; }
            return out.map(line => line.trim()); };
          return Object.fromEntries([...document.querySelectorAll(".gstate")].map(figure => [figure.dataset.state, {
            lines: [...figure.querySelectorAll(".acrow .acn")].map(lines),
            column: getComputedStyle(figure.querySelector(".acrows")).gridTemplateColumns.split(" ")[0],
            lefts: [...new Set([...figure.querySelectorAll(".acrow .acsays")].map(says => Math.round(says.getBoundingClientRect().left)))],
            em: parseFloat(getComputedStyle(figure.querySelector(".acn")).fontSize),
            unflush: [...figure.querySelectorAll(".acrow")].filter(row => Math.abs(row.querySelector(".acv").getBoundingClientRect().right
              - row.getBoundingClientRect().right) > 1).map(row => row.querySelector(".acv").textContent)}])); })()""")
        numbers, words, long = drawn["numbers only"], drawn["named by a word"], drawn["a name past 9em"]
        self.assertEqual(numbers["lines"], [["1"], ["2"], ["3"]])
        self.assertEqual(numbers["column"], "16px", "numbers only: the fold looks as before")
        self.assertEqual(len(numbers["lefts"]), 1)
        self.assertEqual(words["lines"], [["1"], ["2"], ["Metric"], ["WARN log"]], "each label on one line, no word broken")
        self.assertEqual(len(words["lefts"]), 1, "every row's text starts at the same x")
        self.assertGreater(float(words["column"][:-2]), 16, "the column is as wide as its widest label")
        self.assertEqual(long["lines"], [["1"], ["Observability", "requirements"]], "past 9em: between its words")
        self.assertLessEqual(float(long["column"][:-2]), 9 * long["em"] + 1)
        self.assertEqual(len(long["lefts"]), 1)
        self.assertEqual([state["unflush"] for state in drawn.values()], [[], [], [], []], "every verdict flush right, as before")
        self.assertEqual(page.errors(), [])

    def test_a_cards_criteria_are_named_as_the_ticket_names_them_and_none_is_said(self):
        """Item: "The card calls the ticket's criteria what the ticket calls them, and says when it has none"
        (specs/acs-kinds-accepted.png): numbered ones keep the ticket's numbers, unnumbered ones show bullets, another
        heading names them on the Review part's line, the rows end with where they came from, and a ticket with none
        says so, with no words on the line. A review from before ("acs_from" unknown): "AC" and its numbers, no source line."""
        page = self.dashboard()
        link = "https://github.com/acme/api/blob/1990000/src/a.py#L4"
        rows = [{"ac": "1", "says": "Retries three times.", "verdict": "met", "file": "src/a.py", "line": 4, "link": link,
                 "test": "shouldRetryThreeTimes"},
                {"ac": "2", "says": "Never pays twice.", "verdict": "partly", "file": "src/a.py", "line": 9, "link": link},
                {"ac": "3", "says": "Archived tiers leave the list.", "verdict": "missed"}]
        source = {"ticket": "ABC-4590", "acs_key": "ABC-4590", "acs_from": "Acceptance criteria"}
        kinds = {"numbered": dict(source, acs_numbered=True, acs=rows),
                 "bullets": dict(source, acs_numbered=False, acs=rows),
                 "named": dict(source, acs_key="ABC-4620", acs_from="Definition of done", acs_numbered=False, acs=rows[:1]),
                 "none": {"ticket": "ABC-4673", "acs_key": "ABC-4673", "acs_from": "", "noCriteria": True},
                 "before": {"ticket": "ABC-4590", "acs": rows[:2]},
                 "bare": dict(source, acs_numbered=True, acs=[{"ac": "1", "says": "Pages by date.", "verdict": "met"},
                                                              {"ac": "2", "says": "The admin page.", "verdict": "out of scope"}])}
        drawn = page.js("(kinds => Object.fromEntries(Object.entries(kinds).map(([kind, review]) => {"
                        " const d = document.createElement('div');"
                        " const pr = {repo: 'api', number: 199, review: Object.assign({head: '1990000',"
                        " findings: [], summary: 'No problem found.'}, review)}; d.innerHTML = findingsUi.review(pr);"
                        " const all = q => [...d.querySelectorAll(q)].map(e => e.textContent);"
                        " return [kind, {summary: (w => w ? [w.replace(/<\\/?b>/g, '')] : [])(criteriaUi.words(pr)), numbers: all('.acrow .acn'),"
                        " verdicts: all('.acrow .acv'), under: all('.acrow .acwhere'), red: all('.ac-partly .acn, .ac-missed .acn'),"
                        " links: [...d.querySelectorAll('.acwhere a')].map(a => a.getAttribute('href')),"
                        " source: all('.aclist .acsrc'), none: all('.acnone'), bold: all('.acsrc b, .acnone b')}];"
                        f" }})))({json.dumps(kinds)})")
        self.assertEqual(drawn["numbered"]["summary"], ["AC 1 of 3 met · 1 partly · 1 missed"])
        self.assertEqual(drawn["numbered"]["numbers"], ["1", "2", "3"], "the ticket's own numbers")
        self.assertEqual(drawn["numbered"]["verdicts"], ["met", "partly", "missed"])
        self.assertEqual(drawn["numbered"]["under"], ["src/a.py:4shouldRetryThreeTimes", "src/a.py:9no test",
                                                      "Not in the change"])
        self.assertEqual(drawn["numbered"]["red"], ["2", "3"])
        self.assertEqual(drawn["numbered"]["links"], [link, link])
        self.assertEqual((drawn["numbered"]["source"], drawn["numbered"]["bold"]),
                         (["From ABC-4590 · Acceptance criteria"], ["Acceptance criteria"]))
        self.assertEqual(drawn["bullets"]["numbers"], ["•", "•", "•"], "no numbers in the ticket: none made up")
        self.assertEqual(drawn["bullets"]["summary"], ["AC 1 of 3 met · 1 partly · 1 missed"])
        self.assertEqual(drawn["named"]["summary"], ["Definition of done: 1 of 1 met"])
        self.assertEqual(drawn["named"]["source"], ["From ABC-4620 · Definition of done"])
        self.assertEqual((drawn["none"]["summary"], drawn["none"]["none"], drawn["none"]["bold"]),
                         ([], ["ABC-4673 has no acceptance criteria · checked against the description"], ["ABC-4673"]))
        self.assertEqual((drawn["before"]["summary"], drawn["before"]["numbers"], drawn["before"]["source"]),
                         (["AC 1 of 2 met · 1 partly"], ["1", "2"], []))
        self.assertEqual(drawn["bare"]["under"], ["no test"], "no place and no test: said; out of scope: nothing")
        for name in ("Acceptance Criteria", "acceptance criteria:", "ACs", "AC", "A.C."):
            self.assertEqual(page.js(f"criteriaUi.summary([{{verdict: 'met'}}], {json.dumps(name)})"), "AC 1 of 1 met", name)
        self.assertEqual(page.js("criteriaUi.summary([{verdict: 'met'}], 'Requirements')"), "Requirements: 1 of 1 met")
        self.assertEqual(page.js("criteriaUi.summary([{verdict: 'met'}], 'ACME rules')"), "ACME rules: 1 of 1 met")
        self.assertEqual(page.errors(), [])

    def test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends(self):
        """Item: "A reviewing card shows the review's steps and what it did, live, as the GitHub status does"
        (ui/cardsteps/): six rows, a spinner on the current one, each count, a skipped one's why; the fold of what the
        review did; a skipped step's bar segment grey. Once the review ended: "A finished review is one line on its
        card", "✓ Reviewed in 6 min · 4 steps done, 2 skipped · 7 actions" with What it did, no step lines, no table."""
        page = self.dashboard()
        step = lambda name, what, state, actions=None, why=None: dict(name=name, what=what, state=state,  # noqa: E731
                                                                      actions=actions, why=why)
        none = "no ticket named in the branch, title or description"
        lock = {"step": 3, "of": 6, "steps": [
            step("Lock", "holds the merge while the review runs", "done", 3),
            step("Ticket", "reads the story and its acceptance criteria", "skipped", why=none),
            step("Code", "reads every changed file at the PR head", "working", 4),
            step("Find", "looks for problems and tries to disprove each one", "waiting"),
            step("Comments", "posts one comment per problem, on its line, with a fix", "waiting"),
            step("Verdict", "posts the verdict and takes the lock off", "waiting")],
            "did": [["Lock", "pr-watch bookkeeping (start of pass)", "to keep the lock and the status current", 3],
                    ["Code", "read `values.yaml` at the PR head", "to see the new affinity defaults", 4]]}
        drawn = page.js(f"(() => {{ const d = document.createElement('div'); d.innerHTML = cardSteps.running('api#158', "
                        f"{json.dumps(lock)}); return [[...d.querySelectorAll('.cstep')].map(e => [e.className,"
                        " e.querySelector('.cswhat').textContent, e.querySelector('.csstate').textContent]),"
                        " !!d.querySelector('.cs-working .csmark svg.spin'), d.querySelectorAll('.csfold, .csdid').length,"
                        " d.querySelector('.csteps .csmore [data-csdid]').textContent]; })()")
        self.assertEqual(drawn[0], [["cstep cs-done", "holds the merge while the review runs", "done · 3 actions"],
                                    ["cstep cs-skipped", none, "skipped"],
                                    ["cstep cs-working", "reads every changed file at the PR head", "working · 4 actions"],
                                    ["cstep cs-waiting", "looks for problems and tries to disprove each one", "waiting"],
                                    ["cstep cs-waiting", "posts one comment per problem, on its line, with a fix", "waiting"],
                                    ["cstep cs-waiting", "posts the verdict and takes the lock off", "waiting"]])
        self.assertEqual(drawn[1:], [True, 0, "What it did"], "no table on the card; What it did opens the panel")
        page.js(f"(() => {{ window.host = document.createElement('div'); host.innerHTML = cardSteps.running('api#158',"
                f" {json.dumps(lock)}); document.body.append(host); cardSteps.bind(host, didPanel.open, didPanel.refresh);"
                " host.querySelector('[data-csdid]').click(); return 0; })()")
        live = page.js("[$('didTitle').textContent, $('didSum').textContent, [...document.querySelectorAll('#didSteps .didstep')]"
                       ".map(e => [e.querySelector('b').textContent, e.className.includes('cs-working'), e.classList.contains('on')]),"
                       " [...document.querySelectorAll('#didRows .didrow')].map(e => [e.textContent, e.classList.contains('bk')])]")
        self.assertEqual(live[0], "What the review is doing")
        self.assertEqual(live[1], "1 step done1 skipped7 actions")
        self.assertEqual([step[0] for step in live[2] if step[1]], ["Code"], "the running step marked")
        self.assertEqual([step[0] for step in live[2] if step[2]], ["Code"], "the panel opens on the running step")
        self.assertEqual(live[3], [["read values.yaml at the PR headto see the new affinity defaults×4", False]])
        page.js("document.querySelector('#didSteps [data-didstep=\"0\"]').click(); 0")
        self.assertEqual(page.js("document.querySelectorAll('#didRows .didrow.bk').length"), 1, "bookkeeping in the faint grey")
        page.js("document.querySelector('#didSteps [data-didstep=\"2\"]').click(); 0")
        grown = json.loads(json.dumps(lock)); grown["did"].append(["Code", "read `new.py`", "", 1])
        page.js(f"host.innerHTML = cardSteps.running('api#158', {json.dumps(grown)}); cardSteps.bind(host, didPanel.open, didPanel.refresh); 0")
        self.assertEqual(page.js("document.querySelectorAll('#didRows .didrow').length"), 2, "a new row shows in the open panel")
        self.assertEqual(page.js("[...document.querySelectorAll('#didSteps .didstep')].findIndex(e => e.classList.contains('on'))"), 2,
                         "the picked step kept")
        page.js("didPanel.close(); host.remove(); 0")
        self.assertEqual(page.js(f"cardSteps.segments(cardSteps.parts({json.dumps(lock)}))"), '<i class="done"></i><i class="skip"></i>'
                         '<i class="now"></i><i class=""></i><i class=""></i><i class=""></i>', "a skipped step grey")
        self.assertEqual(page.js("cardSteps.segments(cardSteps.parts({step: 2, of: 6}))"), '<i class="done"></i><i class="now"></i>'
                         + '<i class=""></i>' * 4, "a lock read from GitHub: its step alone")
        self.assertEqual(page.js("cardSteps.running('api#1', {step: 2, of: 6})"), "", "a pass run elsewhere: its line only")
        done = {"title": "4 steps done, 2 skipped", "did": lock["did"], "startedAt": "2026-10-08T17:04:00Z",
                "endedAt": "2026-10-08T17:10:00Z", "head": "9c5502d", "steps": [
                    dict(one, state="skipped" if one["state"] == "skipped" or one["name"] == "Comments" else "done")
                    for one in lock["steps"]]}
        folded = page.js(f"(() => {{ const d = document.createElement('div'); d.innerHTML = cardSteps.finished('api#158',"
                         f" {json.dumps(done)}); const f = d.firstElementChild; return [d.children.length, f.className,"
                         " f.querySelector('.csline').textContent, f.querySelector('[data-csdid]').textContent,"
                         " d.querySelectorAll('.cstep, table, details').length]; })()")
        self.assertEqual(folded, [1, "csdone", "Reviewed in 6 min · 4 steps done, 2 skipped · 7 actions", "What it did", 0],
                         "one line, What it did at its right; no step lines, no table")
        unknown = dict(done, startedAt=None, endedAt=None, steps=[dict(one, state="done", actions=None) for one in lock["steps"]])
        self.assertEqual(page.js(f"(d => (d.innerHTML = cardSteps.finished('api#1', {json.dumps(unknown)}),"
                                 " d.querySelector('.csline').textContent))(document.createElement('div'))"),
                         "Reviewed · 6 steps", "an older pass: no time and no count known, none said")
        self.assertEqual(page.js("cardSteps.finished('api#1', null)"), "", "no finished pass here: nothing")
        # a lock read from GitHub comes with liveLock (bin/cardread.py): the bar is the stages' (ui/reviewrail/), drawn
        # only while a review runs
        shown = page.js(f"(() => {{ const pr = state.repos.flatMap(r => r.prs || [])[0];"
                        f" Object.assign(pr, {{turn: 'reviewing', liveLock: true, lock: {json.dumps(lock)}}}); renderPrs();"
                        " const card = document.getElementById(`pr-${pr.repo}-${pr.number}`);"
                        " return [card.querySelectorAll('.csteps .cstep').length, card.querySelectorAll('.lockbox .bar i.skip').length]; })()")
        self.assertEqual(shown, [6, 1], "a reviewing card on the page lists them under its line, its bar's Review part too")
        mine = [{"repo": "api", "number": 199, "background": {"phase": "reviewing", "progress": {"step": 2}}},
                {"repo": "api", "number": 7, "background": {"phase": "open"}}]
        followed = page.js(f"(() => {{ const prs = {json.dumps(mine)}, cards = {{'api#199': {{lock: {json.dumps(lock)}}},"
                           " 'api#7': {lock: {step: 1}}}; const first = cardSteps.follow(prs, cards),"
                           " again = cardSteps.follow(prs, cards); return [first, again, prs[0].background.progress.step,"
                           " prs[1].background.progress || null]; })()")
        self.assertEqual(followed, [True, False, 3, None], "your private reviews' cards follow the stream, once a change")

    def test_what_it_did_opens_every_step_left_and_the_picked_steps_rows_right(self):
        """Item: "A finished review is one line on its card; "What it did" opens its steps in a panel, steps left, rows
        right" (ui/didpanel/). The maintainer: "I wanna be able to see all the steps if I need to, no more and N ...
        more", then "D". Every step on the left; it opens on the first step with rows; a click or ↑ ↓ picks one and
        shows all its rows, the app's bookkeeping faint; a step of 200 rows scrolls in its own pane while the steps
        stay; Esc closes it."""
        page = self.dashboard(width=1100, height=700)
        names = [("Lock", "holds the merge while the review runs"), ("Ticket", "reads the story and its acceptance criteria"),
                 ("Code", "reads every changed file at the PR head"), ("Find", "looks for problems and tries to disprove each one"),
                 ("Comments", "posts one comment per problem, on its line, with a fix"),
                 ("Verdict", "posts the verdict and takes the lock off")]
        steps = [dict(name=name, what=what, state="skipped" if name == "Ticket" else "done", why="no ticket" if name == "Ticket" else None,
                      actions=None if name == "Ticket" else 200 if name == "Code" else 1) for name, what in names]
        book = "to keep the lock and the status current"
        did = ([["Code", "pr-watch bookkeeping: status", book, 1, "bookkeeping"]]
               + [["Code", f"read `file{n}.py`", f"to see part {n}", 1, "read"] for n in range(199)]
               + [[name, f"{name.lower()} row", "", 1, "post"] for name in ("Find", "Comments", "Verdict")])
        done = {"title": "5 steps done, 1 skipped", "steps": steps, "did": did, "startedAt": "2026-10-08T17:04:00Z",
                "endedAt": "2026-10-08T17:10:00Z", "head": "9c5502d"}
        page.js("load = async () => {}; 0")               # no more reads: the PR stays as set here
        page.js(f"(() => {{ const pr = state.repos.flatMap(r => r.prs || [])[0]; Object.assign(pr, {{turn: 'me', background: null,"
                f" readyAt: null, myOpenThreads: 1, past: {{session: 's-1', at: '2026-10-08T17:10:00Z', reviewed: {json.dumps(done)}}}}});"
                " renderPrs(); window.shownCard = document.getElementById(`pr-${pr.repo}-${pr.number}`);"
                " window.shownKey = `${pr.repo} #${pr.number}`; return 0; })()")
        self.assertEqual(page.js("[shownCard.querySelectorAll('.csdone').length, shownCard.querySelector('.csline').textContent,"
                                 " shownCard.querySelectorAll('.cstep, .csdid, details.csfold').length]"),
                         [1, "Reviewed in 6 min · 5 steps done, 1 skipped · 204 actions", 0], "the card: one line, no table")
        page.js("(b => { b.focus(); b.click(); })(shownCard.querySelector('[data-csdid]')); 0")
        opened = page.js("[didPanel.shown(), topLayer() === $('didPanel'), document.activeElement.id, $('didTitle').textContent,"
                         " $('didSub').textContent === `${shownKey} review of 9c5502d · ${when('2026-10-08T17:10:00Z')} · 6 min`,"
                         " $('didSum').textContent, $('didSum').querySelector('.didres').className,"
                         " [...document.querySelectorAll('#didSteps .didstep')].map(e => [e.querySelector('b').textContent,"
                         " e.querySelector('.didn').textContent, e.querySelector('.didwhat').textContent, e.classList.contains('on')])]")
        self.assertEqual(opened[:7], [True, True, "didTitle", "What the review did", True,
                                      "5 steps done1 skipped204 actions1 finding", "didres amber"])
        self.assertEqual(opened[7], [["Lock", "1", names[0][1], False], ["Ticket", "", "no ticket", False],
                                     ["Code", "200", names[2][1], True], ["Find", "1", names[3][1], False],
                                     ["Comments", "1", names[4][1], False], ["Verdict", "1", names[5][1], False]],
                         "every step on the left, a skipped one's why; it opens on the first step with rows: Code")
        rows = page.js("(r => { const probe = document.createElement('i');"
                       " probe.style.color = 'var(--faint)'; document.body.append(probe); const faint = getComputedStyle(probe).color; probe.remove();"
                       " const colour = e => getComputedStyle(e).color;"
                       " return [r.querySelector('.didrh').textContent, r.querySelectorAll('.didrow').length, r.querySelectorAll('.didrow.bk').length,"
                       " colour(r.querySelector('.didrow.bk .didw')) === faint, colour(r.querySelector('.didrow:not(.bk) .didw')) !== faint,"
                       " r.querySelector('.didrow:last-child .didw').textContent, r.textContent.includes('more')]; })($('didRows'))")
        self.assertEqual(rows, ["Code · reads every changed file at the PR head · 200 actions", 200, 1, True, True, "read file198.py", False],
                         "all 200 rows of the picked step, the bookkeeping one faint, none cut, no N more")
        scrolled = page.js("(() => { const rows = $('didRows'), steps = $('didSteps'), sheet = $('didPanel').querySelector('.sheet'),"
                           " top = steps.getBoundingClientRect().top, last = steps.lastElementChild.getBoundingClientRect();"
                           " rows.scrollTop = 4000; return [rows.scrollHeight > rows.clientHeight, rows.scrollTop > 0,"
                           " steps.getBoundingClientRect().top === top, last.bottom <= steps.getBoundingClientRect().bottom,"
                           " sheet.getBoundingClientRect().bottom <= innerHeight, $('didSum').getBoundingClientRect().top >= 0]; })()")
        self.assertEqual(scrolled, [True, True, True, True, True, True],
                         "the rows scroll in their own pane; the steps, the title and the summary stay; it fits the window")
        picked = "[...document.querySelectorAll('#didSteps .didstep.on')].map(e => e.querySelector('b').textContent).concat($('didRows').scrollTop)"
        page.key("ArrowDown", 40)
        self.assertEqual(page.js(picked), ["Find", 0], "↓ picks the next step, its rows from the top")
        self.assertEqual(page.js("[...$('didRows').querySelectorAll('.didrow .didw')].map(e => e.textContent)"), ["find row"])
        page.key("ArrowUp", 38)
        page.key("ArrowUp", 38)
        self.assertEqual(page.js(picked), ["Ticket", 0], "↑ picks the step before")
        self.assertEqual(page.js("[$('didRows').querySelectorAll('.didrow').length, $('didRows').querySelector('.didnone').textContent]"),
                         [0, "Skipped: it did nothing here."])
        page.js("document.querySelector('#didSteps [data-didstep=\"5\"]').click(); 0")
        self.assertEqual(page.js(picked), ["Verdict", 0], "a click picks a step")
        page.js("ask({title: 'Sure?', buttons: [{label: 'Cancel', value: 'cancel'}]}); 0")
        page.key("ArrowUp", 38)
        page.key("Escape", 27)
        self.assertEqual(page.js(picked + ".concat($('dialog').classList.contains('open'), didPanel.shown())"), ["Verdict", 0, False, True],
                         "a dialog over the panel takes the keys: ↑ picks nothing, Esc closes the dialog only")
        page.js("render(); 0")                            # a read draws the cards again while the panel is open
        page.key("Escape", 27)
        self.assertEqual(page.js("[didPanel.shown(), topLayer() !== $('didPanel'), document.activeElement.dataset.csdid === shownKey.replace(' #', '#')]"),
                         [False, True, True], "Esc closes it; the focus goes back to What it did, drawn again")
        page.js("shownCard = document.querySelector('[data-csdid]').closest('.card'); shownCard.querySelector('[data-csdid]').click(); 0")
        page.js("$('didPanel').dispatchEvent(new MouseEvent('click', {bubbles: true})); 0")
        self.assertFalse(page.js("didPanel.shown()"), "a click beside it closes it")
        self.assertEqual(page.errors(), [])

    def test_the_panel_puts_the_steps_above_the_rows_on_a_phone(self):
        """Item: "narrow (a phone), the steps sit above the rows"."""
        page = self.dashboard(width=390, height=844)
        steps = [dict(name=name, what="does it", state="done", actions=1, why=None)
                 for name in ("Lock", "Ticket", "Code", "Find", "Comments", "Verdict")]
        done = {"title": "all 6 steps done", "steps": steps, "did": [["Code", "read `a.py`", "to see it", 1, "read"]]}
        page.js(f"didPanel.open({{key: 'api#7', done: {json.dumps(done)}, result: null}}); 0")
        placed = page.js("(s => [s.bottom <= $('didRows').getBoundingClientRect().top + 1,"
                         " document.documentElement.scrollWidth <= innerWidth])($('didSteps').getBoundingClientRect())")
        self.assertEqual(placed, [True, True], "the steps above the rows, nothing wider than the phone")
        self.assertEqual(page.errors(), [])

    STEP_NAMES = ("Lock", "Ticket", "Code", "Find", "Comments", "Verdict")

    def run_record(self, minute, findings):
        """A saved run (bin/reviews/runs.py) ending at 11:<minute>, and what its list entry says of it."""
        at = f"2026-10-21T11:{minute:02d}:00Z"
        outcome = f"{findings} finding{'s' if findings != 1 else ''}" if findings else "nothing new"
        run = {"kind": "full", "head": f"abc{minute:04d}", "startedAt": f"2026-10-21T11:{minute - 6:02d}:00Z", "endedAt": at,
               "outcome": outcome, "tone": "amber" if findings else "green", "findings": findings, "found": [], "criteria": [],
               "title": "all 6 steps done",
               "steps": [dict(name=name, what="does it", state="done", actions=minute if name == "Code" else 1, why=None)
                         for name in self.STEP_NAMES],
               "did": [["Code", f"read `file{minute}.py`", "", minute, "read"]]}
        return at, run, {key: run[key] for key in ("head", "outcome", "tone", "findings", "kind")} | {"at": at}

    def runs_page(self, minutes, running=None, **window):
        """The dashboard with api.get answering /api/runs from `minutes` ([(minute, findings)], any order) and the panel
        opened as the newest run's card opens it (or on `running`, a running pass's info), waited for its dropdown."""
        page = self.dashboard(**window)
        made = [self.run_record(minute, findings) for minute, findings in minutes]
        newest = max(made, key=lambda one: one[0])[1]
        page.js(f"window.RUNS = {json.dumps({at: run for at, run, _ in made})};"
                f" window.LIST = {json.dumps(sorted((entry for _, _, entry in made), key=lambda e: e['at'], reverse=True))};"
                " window.real = api.get; api.get = async (path, params) => path !== '/api/runs' ? real(path, params)"
                " : params.at ? {run: RUNS[params.at]} : {runs: LIST}; 0")
        info = running or {"key": "api#7", "running": False, "result": {"tone": newest["tone"], "words": newest["outcome"]},
                           "done": {key: newest[key] for key in ("steps", "did", "title", "startedAt", "endedAt", "head")}}
        page.js(f"didPanel.open({json.dumps(info)}); 0")
        page.wait("!!$('didRun')")
        return page

    def test_the_runs_dropdown_opens_on_the_newest_run_with_findings(self):
        """Item: "'What the review did' picks any earlier run from a dropdown in its header; it opens on the newest run
        with findings". Findings, nothing new, findings: the third; findings then two clean runs: the first; none with
        findings: the newest. The maintainer: "the latest is usually boring"."""
        for minutes, wanted in (([(10, 2), (20, 0), (30, 1)], 30), ([(10, 2), (20, 0), (30, 0)], 10), ([(10, 0), (20, 0)], 20)):
            with self.subTest(minutes=minutes):
                page = self.runs_page(minutes, width=1100, height=700)
                page.wait(f"$('didRun').value === '2026-10-21T11:{wanted:02d}:00Z' && $('didRows').textContent.includes('file{wanted}.py')")
                self.assertEqual(page.js("[JSON.parse($('didRun').dataset.choices).length, $('didRun').classList.contains('amber')]"),
                                 [len(minutes), dict(minutes)[wanted] > 0], "one entry per run; the box amber with findings")
                self.assertEqual(page.errors(), [])

    def test_picking_a_run_swaps_summary_steps_rows_and_findings(self):
        """Item: "pick a run: the whole window (summary, steps, actions, findings) shows that run; ↑ ↓ still pick a
        step; the card's ✓ line is unchanged". A box in the header: time, head, outcome, amber with findings."""
        page = self.runs_page([(10, 2), (20, 0), (30, 1)], width=1100, height=700)
        page.js("window.card = document.createElement('div'); card.innerHTML = cardSteps.finished('api#7', {title: 'all 6 steps done',"
                " startedAt: '2026-10-21T11:24:00Z', endedAt: '2026-10-21T11:30:00Z', head: 'abc0030', did: [],"
                f" steps: {json.dumps(self.run_record(30, 1)[1]['steps'])}}}); document.body.append(card); 0")
        line = page.js("card.querySelector('.csline').textContent")
        look = ("[$('didSum').textContent, $('didSteps').querySelectorAll('.didstep').length, $('didRows').textContent,"
                " $('didRun').textContent, $('didRun').classList.contains('amber')]")
        page.wait("$('didRows').textContent.includes('file30.py')")
        self.assertEqual(page.js("JSON.parse($('didRun').dataset.choices).map(c => [c.label, c.tone || null])"),
                         [[f"{page.js('when(' + json.dumps(f'2026-10-21T11:{m:02d}:00Z') + ')')} · abc00{m} · {words}", tone]
                          for m, words, tone in ((30, "1 finding", "amber"), (20, "nothing new", None), (10, "2 findings", "amber"))])
        before = page.js(look)
        self.assertIn("1 finding", before[0])
        page.click("#didRun")
        page.click(".dd [role=option]:nth-child(2)")
        page.wait("$('didRows').textContent.includes('file20.py')")
        after = page.js(look)
        self.assertNotEqual(after[0], before[0], "the summary is the picked run's")
        self.assertEqual((after[1], after[4]), (6, False), "its six steps; the box not amber for a clean run")
        self.assertIn("nothing new", after[0])
        self.assertTrue(after[3].endswith("nothing new"))
        self.assertEqual(page.js("[$('didRunPhone').value, document.querySelectorAll('#didSteps .didstep.on b')[0].textContent]"),
                         ["2026-10-21T11:20:00Z", "Code"], "the phone's select follows; it opens on the first step with rows")
        page.key("ArrowDown", 40)
        self.assertEqual(page.js("document.querySelector('#didSteps .didstep.on b').textContent"), "Find", "↓ still picks a step")
        page.js("$('didRunPhone').value = '2026-10-21T11:10:00Z'; $('didRunPhone').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.wait("$('didRows').textContent.includes('file10.py')")
        self.assertEqual(page.js("[$('didRun').value, $('didRun').classList.contains('amber'), $('didSum').textContent.includes('2 findings')]"),
                         ["2026-10-21T11:10:00Z", True, True], "the select moves the box too")
        self.assertEqual(page.js("card.querySelector('.csline').textContent"), line, "the card's ✓ line is the latest run's still")
        self.assertEqual(page.errors(), [])

    def test_a_running_review_lists_now_running_first(self):
        """Item: "a running review: the dropdown's first entry is 'now · running', picked when opened from a running
        card". A refresh while an earlier run is picked does not redraw."""
        steps = [dict(name=name, what="does it", state="done" if i < 2 else "working" if i == 2 else "waiting", actions=1 if i < 3 else None,
                      why=None) for i, name in enumerate(self.STEP_NAMES)]
        live = {"key": "api#7", "running": True, "done": {"steps": steps, "did": [["Code", "read `live.py`", "", 1, "read"]]}, "result": None}
        page = self.runs_page([(10, 0), (20, 2)], running=live, width=1100, height=700)
        self.assertEqual(page.js("[$('didRun').value, JSON.parse($('didRun').dataset.choices).map(c => c.label)[0],"
                                 " $('didTitle').textContent, $('didRows').textContent.includes('live.py')]"),
                         ["now", "now · running", "What the review is doing", True], "opens on the running pass")
        page.js("$('didRunPhone').value = '2026-10-21T11:20:00Z'; $('didRunPhone').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.wait("$('didRows').textContent.includes('file20.py')")
        self.assertEqual(page.js("$('didTitle').textContent"), "What the review did")
        grown = json.loads(json.dumps(live)); grown["done"]["did"].append(["Code", "read `newer.py`", "", 1, "read"])
        page.js(f"didPanel.refresh({json.dumps(grown)}); 0")
        self.assertEqual(page.js("[$('didRows').textContent.includes('newer.py'), $('didRows').textContent.includes('file20.py')]"),
                         [False, True], "an earlier run is picked: the stream does not redraw it")
        page.js("$('didRunPhone').value = 'now'; $('didRunPhone').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.wait("$('didRows').textContent.includes('newer.py')")
        self.assertEqual(page.js("[$('didRun').value, $('didTitle').textContent]"), ["now", "What the review is doing"],
                         "back on now: the newest rows the stream brought")
        self.assertEqual(page.errors(), [])

    def test_a_pass_that_ends_while_watched_stays_shown_and_a_late_answer_never_wins(self):
        """A running pass ends in the open panel: the window keeps it (not the older run with findings) and "now ·
        running" leaves the list. A slow answer for a run picked before "now" does not draw over it."""
        steps = [dict(name=name, what="does it", state="working" if i == 2 else "done" if i < 2 else "waiting", actions=1, why=None)
                 for i, name in enumerate(self.STEP_NAMES)]
        live = {"key": "api#7", "running": True, "done": {"steps": steps, "did": [["Code", "read `live.py`", "", 1, "read"]]}, "result": None}
        page = self.runs_page([(10, 2)], running=live, width=1100, height=700)
        at, run, entry = self.run_record(40, 0)
        page.js(f"window.RUNS[{json.dumps(at)}] = {json.dumps(run)}; LIST.unshift({json.dumps(entry)}); 0")
        ended = {"key": "api#7", "running": False, "result": {"tone": "green", "words": "nothing new"},
                 "done": {key: run[key] for key in ("steps", "did", "title", "startedAt", "endedAt", "head")}}
        page.js(f"didPanel.refresh({json.dumps(ended)}); 0")
        page.wait(f"$('didRun').value === {json.dumps(at)}")
        self.assertEqual(page.js("[JSON.parse($('didRun').dataset.choices).map(c => c.value).includes('now'), $('didTitle').textContent,"
                                 " $('didRows').textContent.includes('file40.py')]"), [False, "What the review did", True])
        page.js(f"didPanel.close(); didPanel.open({json.dumps(live)}); 0")
        page.wait("$('didRun').value === 'now'")
        slow = page
        slow.js("window.gate = null; const was = api.get; api.get = (path, params) => path === '/api/runs' && params.at"
                " ? new Promise(ok => { window.gate = () => ok({run: RUNS[params.at]}); }) : was(path, params); 0")
        slow.js("$('didRunPhone').value = '2026-10-21T11:10:00Z'; $('didRunPhone').dispatchEvent(new Event('change', {bubbles: true})); 0")
        slow.js("$('didRunPhone').value = 'now'; $('didRunPhone').dispatchEvent(new Event('change', {bubbles: true})); 0")
        slow.js("gate(); 0")
        self.assertEqual(slow.js("new Promise(ok => setTimeout(() => ok([$('didRun').value, $('didTitle').textContent]), 300))"),
                         ["now", "What the review is doing"], "the late answer for the earlier pick is dropped")
        self.assertEqual(page.errors(), [])

    def test_at_390px_the_runs_pick_is_a_native_select(self):
        """Item: "on a phone a native select": at 390 px #didRunPhone is shown, #didRun hidden, no sideways scroll."""
        page = self.runs_page([(10, 2), (20, 0)], width=390, height=844)
        self.assertEqual(page.js("[getComputedStyle($('didRunPhone')).display !== 'none', getComputedStyle($('didRun')).display,"
                                 " document.documentElement.scrollWidth <= innerWidth, $('didRunPhone').options.length,"
                                 " $('didRunPhone').value]"),
                         [True, "none", True, 2, "2026-10-21T11:10:00Z"])
        wide = self.runs_page([(10, 2), (20, 0)], width=1100, height=700)
        self.assertEqual(wide.js("[getComputedStyle($('didRunPhone')).display, getComputedStyle($('didRun')).display !== 'none']"),
                         ["none", True], "on a wide window the dropdown, not the select")
        self.assertEqual(page.errors() + wide.errors(), [])

    def test_the_tours_demo_of_the_panel_has_a_running_pass_and_three_runs_and_reads_nothing(self):
        """Item: the tour's stop "Earlier runs." (#didRun): the demo opens with a fixed pass and three fixed runs, no server read."""
        page = self.dashboard(width=1100, height=700)
        page.js("window.reads = []; window.real = api.get; api.get = (path, params) => (reads.push(path), real(path, params)); didPanel.sample(); 0")
        self.assertEqual(page.js("[didPanel.shown(), JSON.parse($('didRun').dataset.choices).map(c => c.label.split(' · ').pop()),"
                                 " $('didRun').value, reads.filter(path => path === '/api/runs').length]"),
                         [True, ["running", "2 findings", "nothing new", "1 finding"], "now", 0])
        page.js("didPanel.close(); 0")
        self.assertEqual(page.errors(), [])

    def test_a_reviews_five_stages_are_built_from_the_status(self):
        """Item: "Each PR card shows its review's stages on one line: Next check, Queue, Get code, Review, Result"
        (ui/stageline/). The maintainer: "at what stage am I now? a line with points stages would be nice in the PR
        card". Since look A no row draws them: Reviewing now's bar does. Each of the five built from a fixed status: the
        current one with its words, the done ones' words; none once the review is done. The last review's result
        (stageLine.result(), the review line's): amber, green or red."""
        page = self.dashboard()
        now = datetime.now(timezone.utc).replace(second=30, microsecond=0)   # mid-minute: each when() the same
        at = lambda minutes: (now - timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")  # noqa: E731
        helpers = "{page: {when, span}}"   # the page's, as stageProps() gives them
        line = lambda pr, props: page.js(f"stageLine.stages({json.dumps(pr)}, Object.assign({json.dumps(props)}, {helpers}))")  # noqa: E731
        drawn = lambda pr, props: [[s["state"], s["words"], s.get("tone") or ""] for s in line(pr, props)]  # noqa: E731
        seen = "seen " + page.js(f"when({json.dumps(at(9))})")
        props = {}
        pr = {"repo": "api", "number": 69, "head": "05cea1e" + "0" * 33, "autoHandled": True}
        rest = [["wait", "", ""], ["wait", "", ""], ["wait", "6 steps", ""], ["wait", "", ""]]
        self.assertIsNone(line(pr, props), "nothing queued, no review here yet: no line")
        watcher = {"running": True, "interval": 300, "lastEnd": at(2)}
        self.assertIsNone(line(dict(pr, nextCheckQueues=True), {"watcher": watcher, "mine": True}),
                          "a PR of yours the next check queues: no line, My PRs draws only a running review's (ui/minerow/)")
        queued = dict(pr, queued={"why": "auto", "at": at(9), "place": 2})
        self.assertEqual(drawn(queued, dict(props, queueWords="2nd · 2 workers, both busy")),
                         [["done", seen, ""], ["now", "2nd · 2 workers, both busy", ""]] + rest[1:], "2: seen and queued")
        getting = dict(queued, queued=dict(queued["queued"], preparing={"what": "fetch", "at": at(6)}))
        self.assertEqual(drawn(getting, props)[:3], [["done", seen, ""], ["done", "waited 3 min", ""],
                                                     ["now", "fetching 05cea1e", ""]], "3: a worker took it")
        self.assertEqual(drawn(dict(getting, queued=dict(getting["queued"], preparing={"what": "clone", "at": at(6)})),
                               props)[2], ["now", "cloning the repo", ""])
        running = dict(pr, background={"phase": "reviewing", "startedAt": at(6), "queuedAt": at(9), "progress": None})
        self.assertEqual(drawn(running, props)[1:4], [["done", "waited 3 min", ""], ["now", "starting the reviewer", ""],
                                                      ["wait", "6 steps", ""]], "3: no Lock step yet")
        lock = {"step": 3, "of": 6, "name": "Code", "detail": "no ticket · reading the code"}
        reviewing = dict(running, background=dict(running["background"], progress=lock))
        self.assertEqual(drawn(reviewing, props), [["done", seen, ""], ["done", "waited 3 min", ""], ["done", "05cea1e", ""],
                                                   ["now", "reading the code · step 3 of 6", ""], ["wait", "", ""]], "4: its step")
        past = {"at": at(0), "startedAt": at(6), "queuedAt": at(9), "head": "05cea1e"}
        self.assertIsNone(line(dict(pr, past=past, turn="author", myOpenThreads=1), props),
                          "a review done here, nothing queued: no stages (its result is the review line's)")
        self.assertIsNone(line(dict(pr, turn="me"), props), "others': no review here yet, nothing queued")
        result = lambda pr: page.js(f"stageLine.result({json.dumps(pr)})")  # noqa: E731
        reviewed = {"steps": [{"name": "Lock", "state": "done"}], "title": "4 steps done, 2 skipped"}
        ended = {"phase": "open", "startedAt": at(6), "queuedAt": at(9), "endedAt": at(1)}
        found = dict(pr, past=past, turn="author", myOpenThreads=1)
        self.assertEqual(result(found), {"tone": "amber", "words": "1 finding"}, "the last review's result")
        self.assertEqual(result(dict(pr, background=ended)), {"tone": "red", "words": "stopped early"},
                         "its window open with no finished steps: it broke off")
        self.assertEqual(result(dict(pr, background=dict(ended, reviewed=reviewed))), {"tone": "green", "words": "Reviewed"})
        self.assertIsNone(result(dict(pr, background=dict(ended, checks=True))), "a failing check's short pass: no review")
        self.assertEqual(result(dict(found, background=dict(ended, checks=True, phase="reviewing"))),
                         {"tone": "amber", "words": "1 finding"}, "the review's result, while a short pass runs")
        theirs = dict(pr, past=past, turn="ready", readyAt=at(0))
        self.assertEqual(result(theirs), {"tone": "green", "words": "Nothing found"})
        self.assertEqual(result(dict(theirs, turn="author", readyAt=None, myOpenThreads=2)), {"tone": "amber", "words": "2 findings"})
        self.assertIsNone(result(pr), "no review here: no result")
        self.assertEqual(drawn(dict(queued, autoHandled=False), props)[1][0], "now", "Review now's pass: its stages")

    def test_a_pr_row_shows_no_stages_and_its_review_line_ends_with_the_result(self):
        """Item: "A PR row shows no steps; its review's result joins the review line." The maintainer, on v1.132.1's
        Author's turn rows reviewed automatically: "the steps design, is this what we agreed on?", then "A" and "yes"
        to the mockup (mockups/rowsteps, column A): no row draws the stages, Reviewing now's bar keeps them; the review
        line gets the result, "review of f467d3f · yesterday 20:02 · 2 findings", the findings amber, "Nothing found"
        green, a review that stopped before its end red, "stopped early"."""
        page = self.dashboard()
        now = datetime.now(timezone.utc).replace(microsecond=0)
        at = lambda minutes: (now - timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")  # noqa: E731
        past = {"at": at(0), "startedAt": at(10), "queuedAt": at(12), "head": "f467d3f"}
        author = {"turn": "author", "autoHandled": True, "queued": None, "background": None, "lock": None, "liveLock": False,
                  "past": past, "myOpenThreads": 2, "readyAt": None}

        def row(patch):                                 # the first PR alone, as patch says (a card: its band not long): its stages, review line, result
            return page.js(f"(() => {{ const pr = state.repos.flatMap(r => r.prs || [])[0]; Object.assign(pr, {json.dumps(patch)});"
                           " state.repos.forEach(r => { r.prs = (r.prs || []).filter(p => p === pr); }); renderPrs(); const card = document.getElementById(`pr-${pr.repo}-${pr.number}`),"
                           " line = card.querySelector(':scope > .bgline:not(.queued):not(.refused), .revline'), res = line && line.querySelector('.result'),"
                           " tone = name => { const e = document.createElement('span'); e.style.color = `var(--${name})`; card.append(e);"
                           " const colour = getComputedStyle(e).color; e.remove(); return colour; };"
                           " return [card.querySelectorAll('[aria-label=\"Review stages\"]').length, line ? line.textContent : '',"
                           " res ? [res.className, ['amber', 'green', 'red'].find(name => tone(name) === getComputedStyle(res).color) || '',"
                           " Number(getComputedStyle(res).fontWeight), res.parentElement.matches('.meta, .revline')] : null]; })()")
        review = "review of f467d3f · " + page.js(f"when({json.dumps(at(0))})")
        said = f"2 findings · f467d3f · {page.js(f'when({json.dumps(at(0))})')}"
        self.assertEqual(row(author), [0, said, ["result amber", "amber", 600, True]],
                         "an Author's turn card after an automatic review: no stages; the result opens its one review line")
        self.assertEqual(row(dict(author, turn="ready", myOpenThreads=0, readyAt=at(0)))[1:],
                         [review + " · Nothing found", ["result green", "green", 600, True]])
        stopped = {"phase": "open", "startedAt": at(10), "queuedAt": at(12), "passEndedAt": at(1), "closesAt": at(-20)}
        drawn = row(dict(author, background=stopped))
        self.assertTrue(drawn[1].startswith("Stopped early · f467d3f · "),
                        f"its window open with no finished steps: it stopped before its end, not \"done\": {drawn[1]}")
        self.assertEqual(drawn[2][:2], ["result red", "red"])
        self.assertEqual(row(dict(author, autoHandled=False))[1:], [said, ["result amber", "amber", 600, True]],
                         "an opened card of others' PRs says its result whoever started the review")
        gaps = page.js(f"(() => {{ const pr = state.repos.flatMap(r => r.prs || [])[0];"
                       f" Object.assign(pr, {json.dumps(author)}, {{queued: {{why: 'auto', at: {json.dumps(at(1))}, asked: true}}}});"
                       " state.background = Object.assign(state.background || {}, {active: true}); renderPrs();"
                       " const card = document.getElementById(`pr-${pr.repo}-${pr.number}`), lines = [...card.querySelectorAll('.revbody > .bgline, .revbody > .revline')];"
                       " const top = e => e.getBoundingClientRect().top, bottom = e => e.getBoundingClientRect().bottom;"
                       " return [lines.map(e => e.className), Math.round(top(lines[0]) - bottom(card.querySelector('.prow'))),"
                       " Math.round(top(lines[1]) - bottom(lines[0])), getComputedStyle(lines[1]).fontSize]; })()")
        self.assertEqual(gaps[0], ["bgline queued", "revline"], f"Review now's queued line over the review line: {gaps}")
        self.assertLess(gaps[2], gaps[1], f"stacked lines sit closer than the first sits under the row: {gaps}")
        self.assertEqual(gaps[3], "12.5px", "the review line at the mockup's size")
        reviewing = dict(author, turn="reviewing", past=None, background={"phase": "reviewing", "startedAt": at(6), "queuedAt": at(9),
                                                                          "progress": {"step": 3, "of": 6, "detail": "reading the code"}})
        self.assertEqual(page.js(f"(() => {{ const pr = state.repos.flatMap(r => r.prs || [])[0]; Object.assign(pr, {json.dumps(reviewing)});"
                                 " renderPrs(); const card = document.getElementById(`pr-${pr.repo}-${pr.number}`);"
                                 " return [...card.querySelectorAll('.lockbox ol.rail > li > b')].map(b => b.textContent); })()"),
                         ["Next check", "Queue", "Get code", "Review", "Result"], "Reviewing now keeps its five stages")
        self.assertEqual(page.errors(), [])

    def test_the_divider_starts_at_the_columns_top_not_across_the_repos_row(self):
        """The column divider (ui/sidegrip/) starts at the top of the tabs row, never in the repos' row above it,
        also when that row grows to wrap."""
        page = self.dashboard()
        probe = ("(() => { const g = document.querySelector('.grid'), r = e => g.querySelector(e).getBoundingClientRect();"
                 " return [r('.sidegrip').top - r('.tabrow').top, r('.sidegrip').top - r('.reporow').bottom]; })()")
        top, below = page.js(probe)
        self.assertEqual(round(top), 0, "the divider starts at the tabs row's top")
        self.assertGreaterEqual(below, 0, "and does not meet the repos' row")
        page.js("(() => { const row = document.querySelector('.reporow'); for (let i = 0; i < 60; i++) {"
                " const b = document.createElement('button'); b.textContent = 'repository-number-' + i; row.appendChild(b); } })()")
        page.js("new Promise(done => setTimeout(done, 300))")
        top, below = page.js(probe)
        self.assertEqual(round(top), 0, "a wrapped repos row moves the divider down with the tabs")
        self.assertGreaterEqual(below, 0, "and still does not meet it")

    def test_the_page_shell_draws_the_frame_and_its_tabs(self):
        """The page shell (ui/shell/): the frame is drawn before the page's script looks anything up, in the page's
        order, with the page's title; Check now and the interval sit in the header, after the status (the header on
        one row, since "One look across the app, part 2"); the tabs are its live part: an unchanged slice draws
        nothing, a click chooses a tab and keeps its button (and the focus), only the classes move."""
        page = self.dashboard()
        self.assertEqual(page.js("[...$('page').children].map(e => e.id || e.className)"),
                         ["", "pauseNote", "banner", "panelTool", "panelStatus", "poffline",
                          "panelBody", "panelErrView", "grid", "panelFoot"])
        self.assertEqual(page.js("[...$('page').firstElementChild.children].map(e => e.id || e.className)"),
                         ["titlebox", "chip", "controls", "hright"], "the header: title, status, Check now, the rest")
        self.assertEqual(page.js("[...document.querySelector('.grid').children].map(e => e.id || e.className)"),
                         ["reporow", "tabrow", "links", "cover", "sidegrip", "prsbox", "side"], "the repos, then the tab bar and the links over the two columns")
        self.assertEqual(page.js("[$('page').firstElementChild.tagName, $('title').textContent === document.title]"), ["HEADER", True])
        name = page.js("state.repos[0].name")
        selector = f'[data-tab="{name}"]'
        self.assertEqual(page.js(f"window.tabDraws = 0; store.subscribe('tabs', () => tabDraws++); tabDraws = 0; render();"
                                 f" const same = tabDraws, button = document.querySelector({selector!r}); button.focus(); button.click();"
                                 f" [same, tab, button.isConnected, document.activeElement === button, button.className,"
                                 f" document.querySelector('[data-tab=\"all\"]').className, location.hash]"),
                         [0, name, True, True, "tab on", "tab", "#" + name])

    def test_the_repos_sit_on_their_own_row_over_my_prs_and_my_tickets(self):
        """The repos (All, each repo) never share a line with My PRs · My tickets: the repos on row 1, the two tabs on
        row 2 over the cards, the links starting at the side column's left edge (DECISIONS: The tab row is split over
        the side column, picture C)."""
        page = self.dashboard()
        rows = page.js("(() => { const r = q => document.querySelector(q).getBoundingClientRect(),"
                       " mine = document.querySelector('[data-tab=\":mine\"]'), tickets = document.querySelector('[data-tab=\":tickets\"]');"
                       " return {mine: !!mine, tickets: !!tickets, allBottom: r('[data-tab=\"all\"]').bottom, reposBottom: r('.reporow').bottom,"
                       " mineTop: mine && r('[data-tab=\":mine\"]').top, ticketsTop: tickets && r('[data-tab=\":tickets\"]').top,"
                       " linksLeft: r('.links').left, sideLeft: r('.side').left}; })()")
        self.assertTrue(rows["mine"] and rows["tickets"])
        self.assertLessEqual(rows["reposBottom"], rows["mineTop"], "My PRs is below the repos' row")
        self.assertLessEqual(rows["reposBottom"], rows["ticketsTop"], "My tickets is below the repos' row")
        self.assertEqual(rows["mineTop"], rows["ticketsTop"], "My PRs and My tickets share a row")
        self.assertLessEqual(abs(rows["linksLeft"] - rows["sideLeft"]), 1, "the links start at the side column's left edge")

    def test_the_tabs_slice(self):
        """All first, then the repos with an error before the others, then My PRs and My tickets (none in the panel);
        each with its count of your turn, an error's mark, My PRs its findings."""
        page = self.page("/gallery?only=shell", "document.querySelectorAll('.gstate').length > 0")
        tabs = page.js("pageShell.slice({repos: [{name: 'a', prs: [{turn: 'me'}, {turn: 'them'}]}, {name: 'b', error: 'HTTP 502'}],"
                       " all: [{turn: 'me'}], chosen: 'a', mineTab: ':mine', ticketsTab: ':tickets', findings: 2})"
                       ".map(t => [t.key, t.label, t.on, t.err, t.mine, t.findings])")
        self.assertEqual(tabs, [["all", "All ", False, True, 1, 0], ["b", "b ", False, True, 0, 0], ["a", "a ", True, False, 1, 0],
                                [":mine", "My PRs ", False, False, 0, 2], [":tickets", "My tickets", False, False, 0, 0]])
        self.assertEqual(page.js("pageShell.slice({repos: [], all: [], chosen: 'all', mineTab: '', ticketsTab: '', findings: 0})"
                                 ".map(t => t.key)"), ["all"], "the panel: no My PRs, no My tickets")
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"an error\"] .tab')].map(t => t.textContent)"),
                         ["All !2", "web !", "api ", "My PRs", "My tickets"])

    def best(self, page, code):
        """The fastest of TRIES runs of code, in ms, each its own call: a busy moment of the Mac misses only some."""
        return min(page.js(f"(() => {{ const t = performance.now(); {code}; return performance.now() - t; }})()")
                   for _ in range(TRIES))

    def move_the_mouse(self, page):
        """Real moves of the mouse in the window's corner, so a hover counts from then on (ui/realinput/). Three
        points: the first the page sees is only where the mouse rests, and Chrome may skip one where it already is."""
        for at in (1, 2, 3):
            page.move(at, at)

    def test_a_switch_s_question_circle_shows_what_it_does_and_never_flips_it(self):
        """Item: a "?" after each switch's name (ui/switchhelp/). Hover, keyboard focus or a tap shows its words (on,
        off, its default) in one tooltip inside the window; leaving, Escape or a tap elsewhere hides it; a click on
        it never flips the switch it sits in. The panel's rows the same. Its words in every theme: the gallery test."""
        tip = "[!$('swtip').hidden, $('swtip').textContent]"
        inside = ("(r => r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight)"
                  "($('swtip').getBoundingClientRect())")
        over = "{0}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0"
        count = "(() => { window.posts = 0; const realPost = post; post = (...a) => (posts++, realPost(...a)); })(); 0"
        page = self.dashboard()
        self.move_the_mouse(page)
        words = page.js("switchHelp.text('notifications')")
        self.assertEqual([line[:5] for line in words.split("\n")[:2]] + words.split("\n")[2:], ["On: A", "Off: ", "On by default."])
        auto = "document.querySelector('#autoSw .swhelp')"   # Automatic review, on the Repos heading
        page.js(over.format(auto))
        self.assertEqual(page.js(tip), [True, page.js("switchHelp.text('auto_review')")], "hover shows its words")
        self.assertTrue(page.js(inside), "inside the window")
        page.js(f"{auto}.dispatchEvent(new MouseEvent('mouseout', {{bubbles: true, relatedTarget: document.body}})); 0")
        self.assertFalse(page.js(tip)[0], "leaving hides it")

        before = page.js("$('autoReview').checked")
        page.js(count)
        page.js(f"{auto}.click(); 0")
        self.assertEqual(page.js(f"[$('autoReview').checked, posts, {tip}[0]]"), [before, 0, True], "a tap shows it, the switch stays")
        repo = "document.querySelector('#repoList .swhelp')"
        page.js(f"{over.format(repo)}; {repo}.click(); 0")
        self.assertEqual(page.js(tip), [True, page.js("switchHelp.text('repo_auto_review')")], "a tap on another ? shows its own")
        page.js("document.body.click(); 0")
        self.assertFalse(page.js(tip)[0], "a tap elsewhere hides it")

        page.js(f"{auto}.focus(); 0")
        page.key("Tab", 9)
        page.key("Tab", 9, shift=True)
        self.assertEqual(page.js(tip), [True, page.js("switchHelp.text('auto_review')")], "keyboard focus shows it")
        page.key("Escape", 27)
        self.assertFalse(page.js(tip)[0], "Escape hides it")

        last = "[...document.querySelectorAll('#repoList .swhelp')].pop()"   # the side column's right edge
        page.js(over.format(last))
        self.assertEqual(page.js(tip), [True, page.js("switchHelp.text('repo_auto_review')")])
        self.assertTrue(page.js(inside), "kept inside the window at its right edge")
        self.assertEqual(page.js("[...document.querySelectorAll('.switch')].filter(s => !s.closest('#settings')"
                                 " && !s.querySelector('.swhelp')).map(s => s.querySelector('input').id)"), ["pmHoursOn"],
                         "every switch has its ?; Working hours' sits after its name, before it")
        self.assertTrue(page.js("!!document.querySelector('#everyMenu .pm-hours .swhelp')"))

        panel = self.page("/panel", "!!state && document.body.classList.contains('panel')")
        self.move_the_mouse(panel)
        last = "document.querySelector('#panelMineReviewSw .swhelp')"   # Private review: the last switch row
        panel.js(over.format(last))
        self.assertEqual(panel.js(tip), [True, panel.js("switchHelp.text('mine_review')")])
        self.assertTrue(panel.js(inside), "the panel's last switch row: its words inside the panel")
        self.assertTrue(panel.js(f"(c => (r => document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) === c)"
                                 f"(c.getBoundingClientRect()))({last})"), "the ? lies over the row's switch: a click lands on it")
        panel.js(count)
        panel.js(f"{last}.click(); 0")
        self.assertEqual(panel.js("[document.querySelector('#panelMineReviewSw input').checked, posts]"), [True, 0],
                         "a click on the row's ? does not flip the row")
        self.assertEqual(page.errors() + panel.errors(), [])

    def test_a_question_circle_shows_nothing_by_itself_after_the_page_loads(self):
        """Bug: after the app restarted, Automatic review's "?" words showed with nobody pointing at it. A page loaded
        under a resting mouse, or focused by its window or a script, shows none: a hover counts once the mouse really
        moved, a focus only after a key (ui/realinput/). A move onto it, and Tab, show it as before."""
        tip = "(t => [!!t && !t.hidden, t ? t.textContent : ''])(document.getElementById('swtip'))"
        auto = "document.querySelector('#autoSw .swhelp')"   # Automatic review, on the Repos heading
        page = self.dashboard()
        x, y = page.js(f"(r => [r.left + r.width / 2, r.top + r.height / 2])({auto}.getBoundingClientRect())")
        page.move(x, y)
        page.open(f"{self.base}/?t={self.token}")             # loaded again under the mouse resting on the ?
        page.wait("document.querySelectorAll('#repoList .repo-line').length > 1 && !!state")
        words = page.js("switchHelp.text('auto_review')")
        self.assertTrue(page.js(f"document.elementFromPoint({x}, {y}).closest('.swhelp') === {auto}"), "the mouse rests on it")
        self.assertEqual(page.js(tip), [False, ""], "the page loaded under the mouse shows nothing")
        page.move(x, y)                                 # WebKit's move at the same point after a layout
        page.js(f"{auto}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")   # the page drawn again under it
        self.assertEqual(page.js(f"[{tip}[0], realInput.moved()]"), [False, False], "no move, no words")

        page.js(f"{auto}.focus(); 0")
        self.assertFalse(page.js(tip)[0], "a focus by a script, or by the window, shows nothing")
        page.key("Tab", 9)
        page.key("Tab", 9, shift=True)
        self.assertEqual(page.js(tip), [True, words], "Tab onto it shows its words")
        page.js(f"dispatchEvent(new FocusEvent('blur')); {auto}.blur(); {auto}.focus(); 0")   # another app, then back
        self.assertFalse(page.js(tip)[0], "the focus the window puts back shows nothing")

        for step in (2, 3):                                   # the mouse moves, still on the ? (Chrome may skip the
            page.move(x + step, y + step - 1)           # rest point: then the first of these is where it rests)
        self.assertEqual(page.js(tip), [True, words], "the first real move shows the words of the ? under it")
        page.key("Escape", 27)
        self.assertFalse(page.js(tip)[0])
        page.move(2, 2)
        page.move(x, y)
        self.assertEqual(page.js(tip), [True, words], "a move onto it shows them")

        page.key("Escape", 27)
        page.js("document.dispatchEvent(new Event('visibilitychange')); 0")   # hidden, then shown again under the mouse
        page.js(f"{auto}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")
        self.assertFalse(page.js(tip)[0], "shown again, the page waits for a move once more")
        for step in (2, 3):
            page.move(x + step, y + step - 1)
        self.assertEqual(page.js(tip), [True, words])
        page.key("Escape", 27)
        page.js(f"dispatchEvent(new PointerEvent('pointerdown')); {auto}.blur(); {auto}.focus(); 0")
        self.assertFalse(page.js(tip)[0], "after a key, a press of the mouse: a focus shows nothing")
        self.assertEqual(page.errors(), [])

    def test_my_tickets_flow_is_the_same_stepper_with_its_words_after_it(self):
        """Item "Plan, Build and Ready: My tickets' flow runs by itself", part 2 (specs/mytickets-design.png,
        mockups/mytickets2: .tkflow, .flowtail): Plan and Build in two equal columns (Ready went 2026-10-17), the switches level and
        joined, then "then My PRs: Review, Fix, Push, Merge" muted in a column twice as wide, its top by the switches'.
        Its boxes carry no data-switch (mineSwitches never binds them): a turn goes to the tab's onFlip. Stacked under
        268 px, the words come last."""
        page = self.page("/gallery?only=mineflow", "document.querySelectorAll('.gstate .tkflow').length > 0")
        frame = "document.querySelector('.gstate[data-state=\"My tickets: Plan on\"] .mineflow-frame')"
        layout = ("(f => { const r = e => e.getBoundingClientRect(), steps = [...f.querySelectorAll('.flowstep')], tail = f.querySelector('.flowtail');"
                  " return {names: steps.map(s => s.querySelector('b').textContent), on: steps.map(s => s.classList.contains('on')),"
                  " widths: steps.map(s => r(s).width), tail: [tail.textContent, r(tail).width, r(tail).top, r(tail).left],"
                  " tracks: steps.map(s => r(s.querySelector('.track')).top), last: Math.max(...steps.map(s => r(s).bottom)),"
                  " bound: f.querySelectorAll('[data-switch]').length}; })(%s)" % frame)
        page.js(f"(f => {{ f.style.padding = '0'; f.style.width = f.parentElement.style.width = '900px'; }})({frame}); 0")
        flow = page.js(layout)
        self.assertEqual((flow["names"], flow["on"], flow["bound"]), (["Plan", "Build"], [True, False], 0))
        self.assertLess(max(flow["widths"]) - min(flow["widths"]), 1, "two equal columns")
        self.assertLess(abs(flow["tail"][1] - 2 * flow["widths"][0]), 1, "the words' column twice as wide")
        self.assertEqual(flow["tail"][0], "then My PRs: Review, Fix, Push, Merge · stops at Build: off")
        self.assertLess(max(flow["tracks"]) - min(flow["tracks"]), 1, "the switches on one level")
        self.assertLess(abs(flow["tail"][2] - flow["tracks"][0]), 6, "the words level with the switches")
        page.js(f"(f => {{ f.style.width = f.parentElement.style.width = '258px'; }})({frame}); 0")
        flow = page.js(layout)
        self.assertGreaterEqual(flow["tail"][2], flow["last"] - 1, "stacked: the words come last")
        page.js("(box => { document.body.append(box); mineFlow.draw(box, mineFlow.tickets({}, (action, on) =>"
                " window.turned = [action, on])); box.querySelectorAll('input')[1].click(); })(document.createElement('div')); 0")
        self.assertEqual(page.js("window.turned"), ["ticket-build", True], "a turn goes to onFlip")
        self.assertEqual(page.errors(), [])

    def test_my_prs_flow_sits_in_one_row_each_name_under_its_switch_its_words_on_hover(self):
        """Item: "My PRs' flow sits in one row: the switches joined end to end, each name centred under its switch, its
        words on hover" (specs/mineflow-stepper-accepted.png). From 268 px of flow up (item "My PRs' flow stays one
        row down to 300 px": the page's 300 px window, specs/flowrow-accepted.png): four equal columns, each the
        switch on top and its name centred under it, one line, no words under it; the switches level; the line between
        two runs from one switch's edge to the next one's, at their middle, still seen. Under 268 px one step per row,
        its name after its switch, the lines vertical. A name's hover and keyboard focus show its "?" words."""
        page = self.page("/gallery?only=mineflow", "document.querySelectorAll('.gstate .mineflow').length > 0")
        frame = "document.querySelector('.gstate .mineflow-frame')"   # Review, Fix and Push on
        layout = ("(f => { const r = e => e.getBoundingClientRect(), steps = [...f.querySelectorAll('.flowstep')];"
                  " const lines = b => { const range = document.createRange(); range.selectNodeContents(b);"
                  " return range.getClientRects().length; };"
                  " return {width: r(f.querySelector('.mineflow')).width, steps: steps.map(s => {"
                  " const t = r(s.querySelector('.track')), b = s.querySelector('b'), n = r(b);"
                  " return {left: r(s).left, top: r(s).top, width: r(s).width, text: s.textContent.trim(), name: b.textContent,"
                  " lines: lines(b), track: [t.left, t.right, (t.top + t.bottom) / 2],"
                  " name_at: [n.left, (n.left + n.right) / 2, n.top]}; }),"
                  " links: [...f.querySelectorAll('.flowlink')].map(l => (x => [x.left, x.right, (x.top + x.bottom) / 2,"
                  f" x.height > x.width])(r(l)))}}; }})({frame})")

        def measure(width):
            page.js(f"(f => {{ f.style.padding = '0'; f.style.width = f.parentElement.style.width = '{width}px'; }})({frame}); 0")
            return page.js(layout)

        names = ["Review", "Fix", "Push", "Merge"]
        for width in (268, 300, 546, 600, 900):
            with self.subTest(width=width):
                flow = measure(width)
                steps, links = flow["steps"], flow["links"]
                self.assertEqual(round(flow["width"]), width)
                self.assertEqual([[s["name"], s["text"], s["lines"]] for s in steps], [[n, n, 1] for n in names],
                                 "each name on one line, no words under it")
                self.assertLess(max(s["width"] for s in steps) - min(s["width"] for s in steps), 1, "four equal columns")
                middles = [s["track"][2] for s in steps]
                self.assertLess(max(middles) - min(middles), 1, "the switches on one level")
                for s in steps:
                    self.assertLess(abs(s["name_at"][1] - (s["track"][0] + s["track"][1]) / 2), 1,
                                    f"{s['name']} centred under its switch")
                    self.assertGreater(s["name_at"][2], s["track"][2], f"{s['name']} under its switch")
                    self.assertLessEqual(2 * (s["name_at"][1] - s["name_at"][0]), s["width"],
                                         f"{s['name']} inside its column")
                self.assertEqual(len(links), 3)
                for at, (left, right, middle, tall) in enumerate(links):
                    self.assertFalse(tall)
                    self.assertTrue(0 <= left - steps[at]["track"][1] <= 14, f"line {at + 1} starts by its left switch")
                    self.assertTrue(0 <= steps[at + 1]["track"][0] - right <= 14, f"line {at + 1} ends by its right switch")
                    self.assertLess(abs(middle - steps[at]["track"][2]), 1, f"line {at + 1} at the switches' middle")
                    self.assertGreaterEqual(right - left, 12, f"line {at + 1} still seen")

        for width in (267, 258):
            with self.subTest(width=width):
                flow = measure(width)
                steps, links = flow["steps"], flow["links"]
                self.assertEqual([[s["name"], s["text"], s["lines"]] for s in steps], [[n, n, 1] for n in names])
                self.assertLess(max(s["left"] for s in steps) - min(s["left"] for s in steps), 1,
                                "one step per row, under each other")
                tops = [s["top"] for s in steps]
                self.assertTrue(all(a < b for a, b in zip(tops, tops[1:])), tops)
                self.assertTrue(all(s["name_at"][0] > s["track"][1] for s in steps), "each name after its switch")
                self.assertTrue(all(tall for *_, tall in links), "the lines between them vertical")

        tip = "(t => [!!t && !t.hidden, t ? t.textContent : ''])(document.getElementById('swtip'))"
        review, fix = (f"{frame}.querySelectorAll('.flowstep b')[{at}]" for at in (0, 1))
        words = page.js("switchHelp.text('mine_review')")
        self.assertTrue(words)
        self.move_the_mouse(page)
        page.js(f"{review}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")
        self.assertEqual(page.js(tip), [True, words], "hover on Review's name shows its words")
        page.js(f"{review}.dispatchEvent(new MouseEvent('mouseout', {{bubbles: true, relatedTarget: document.body}})); 0")
        self.assertFalse(page.js(tip)[0], "leaving hides them")
        page.js(f"{fix}.focus(); 0")
        page.key("Tab", 9)
        page.key("Tab", 9, shift=True)
        self.assertEqual(page.js(tip), [True, page.js("switchHelp.text('auto_fix')")], "keyboard focus on Fix's name shows its words")
        self.assertEqual(page.errors(), [])

    def test_healths_check_again_says_it_is_checking_then_what_came_of_it(self):
        """Item: "I press check, get no visual feedback". Pressed, Check again reads "Checking…" with a spinner and
        the rows dim; the answer is said next to the heading: nothing changed (moved words are no change), or the
        checks whose colour moved, named in amber and their rows lit for a few seconds; no answer, or one without
        checks: "Check failed" in red, the rows kept. Pressed from the keyboard, the focus stays on the button."""
        page = self.dashboard()
        page.js("window.real = api.get; window.gate = null; api.get = (path, params) => path === '/api/health'"
                " && (params || {}).fresh ? new Promise((ok, no) => { window.gate = {ok, no}; }) : real(path, params); 0")
        page.click("#errorsBtn")
        page.wait("document.querySelectorAll('#healthList .hline b').length > 2")
        page.js("real('/api/health').then(d => { window.base = d.checks; return 0; })")
        ids, first = page.js("[base.map(h => h.id), base[0].name]")
        rows = "[...document.querySelectorAll('#healthList .hline')].map(e => e.dataset.health)"
        press = ("$('healthAgain').click(); [$('healthAgain').disabled, $('healthAgain').textContent,"
                 " !!$('healthAgain').querySelector('svg.spin'), $('healthList').classList.contains('busy'), $('healthSaid').textContent]")
        answered = "!$('healthAgain').disabled && [$('healthSaid').className, $('healthSaid').textContent]"
        at = "'2026-10-07T15:12:00Z'"
        checked = "Checked " + page.js(f"when({at})")

        page.js("$('healthAgain').focus(); 0")               # pressed from the keyboard
        self.assertEqual(page.js(press), [True, "Checking…", True, True, ""])
        page.js(f"gate.ok({{ok: true, checks: base.map(h => Object.assign({{}}, h, {{text: h.text + ' · later'}})), at: {at}}}); 0")
        self.assertEqual(page.wait(answered), ["hsaid", checked + " · nothing changed"])
        self.assertEqual(page.js("[$('healthAgain').textContent, $('healthList').classList.contains('busy'),"
                                 " document.querySelectorAll('#healthList .lit').length, document.activeElement.id]"),
                         ["Check again", False, 0, "healthAgain"], "the focus back on the button")

        self.assertEqual(page.js(press)[:2], [True, "Checking…"])
        page.js("gate.ok({ok: true, checks: base.map((h, i) => i ? h : Object.assign({}, h, {level: h.level === 'amber'"
                f" ? 'green' : 'amber'}})), at: {at}}}); 0")    # the first check's colour moves
        self.assertEqual(page.wait(answered), ["hsaid moved", f"{checked} · 1 changed: {first}"])
        self.assertEqual(page.js("$('healthSaid').querySelector('.hmoved').textContent"), f"1 changed: {first}")
        self.assertEqual(page.js("[...document.querySelectorAll('#healthList .hline.lit')].map(e => e.dataset.health)"), ids[:1])
        page.wait("!document.querySelector('#healthList .lit')")   # lit for a few seconds, then as the others

        for name, answer in (("no answer", "gate.no(new TypeError('Failed to fetch'))"),
                             ("an answer without checks", "gate.ok({ok: false, message: 'HTTP 403'})")):
            with self.subTest(name):
                self.assertEqual(page.js(press)[:2], [True, "Checking…"])
                page.js(answer + "; 0")
                self.assertEqual(page.wait(answered), ["hsaid failed", "Check failed: the dashboard did not answer"])
                self.assertEqual(page.js(rows), ids, "the rows kept")
                self.assertFalse(page.js("$('healthList').classList.contains('busy')"))

        self.assertEqual(page.js("healthUi.changed([{id: 'a', level: 'green', name: 'A'}, {id: 'b', level: 'green', name: 'B'}],"
                                 " [{id: 'a', level: 'green', name: 'A'}, {id: 'c', level: 'red', name: 'C'}]).map(h => h.name)"),
                         ["C", "B"], "a check that came, then one that went")
        self.assertEqual(page.errors(), [])

    MOVE = """window.told = []; window.el = document.createElement('div'); document.body.append(el);
      window.moveAs = (tell, more = {}, local = true, s = {kind: 'findings'}) => mineMove.draw(el, window.drawnWith = {s,
        view: {when: () => '00:22', seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => '3 min', local},
        onTell: (what, one) => told.push([what, one.session]), onTerm: () => told.push(['term']),
        pr: Object.assign({repo: 'api', number: 74, current: true, calls: [], ci: null,
          review: {findings: [{id: 'f1', severity: 'major'}, {id: 'f2', severity: 'major'}]},
          thread: {tell: tell && Object.assign({state: 'telling', number: 74, branch: 'feature/ABC-123', ticket: 'ABC-123',
            name: 'API-12', session: 's1', busy: true, asked: 'fix the retry', told: {at: 'x', what: 'f1', status: 'delivered'},
            claimed: {by: 'session', at: 'x'}, also: [{session: 's2', name: 'API-7', busy: false, since: null, asked: 'amend the limit'}],
            menu: [{session: 's2', name: 'API-7', busy: false, since: null, asked: 'amend the limit'}]}, tell)}}, more)});
      window.said = () => [el.querySelector('.mmsay').textContent, (el.querySelector(':scope > .mmfacts') || {}).textContent || ''];
      window.grouped = () => (mineOwners.groups(drawnWith.pr, drawnWith.view).find(g => g.told) || {facts: []}).facts.join(' · ');
      0"""
    PICK = "el.querySelector('[data-dd][data-tell-do=change]')"

    def test_the_sentence_says_who_is_on_it_and_changes_only_through_its_name(self):
        """Item: "My PRs' opened card says whose move it is", part 1 (specs/mycard-owners-accepted.png). One sentence under
        the row names the session told, its name its menu (ui/dropdown/; the maintainer, 2026-10-10: "y" to the name
        being the dropdown): "API-12 ⌄ is on 2 findings." while it claimed the PR or you gave it on a card, "was told 2
        findings at 00:22" while PR Watch only proposes it; how it got the PR, when it was told and the others on the
        ticket (behind a blue fold with words, never a choice: the maintainer, on two round buttons that changed who got
        the findings with one click: "this is error prone") head its owner group (part 2), else sit under it. The
        menu: "Switch to:", the ticket's other sessions, then Stop telling. Nobody on it: "Your move: 2 findings wait for a session ⌄." Nothing open: the
        state's words, no name."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        page.js("moveAs({}); 0")
        self.assertEqual(page.js("said()"), ["API-12 is on 2 findings.", ""],
                         "who is on it; how it got the PR and when it was told head its owner group (ui/mineopen/)")
        pick = self.PICK
        self.assertEqual(page.js(f"[{pick}.textContent, {pick}.title, {pick}.parentElement.tagName, {pick}.parentElement.className]"),
                         ["API-12", 'Last asked: "fix the retry"', "B", "mmwho blue"], "the name itself is the menu, bold, its hover kept")
        self.assertEqual(page.js("el.querySelectorAll('.mmalso').length"), 0, "the others: in its owner group too")
        self.assertEqual(page.js("el.querySelectorAll('input, [role=radio], [role=radiogroup], [role=menu], .linkbtn').length"), 0,
                         "no choice in the sentence but the name's menu: no Stop telling button")
        page.js("[...el.querySelectorAll('*')].filter(e => !e.closest('[data-dd]')).forEach(e => e.click()); 0")
        self.assertEqual(page.js("told"), [], "a click on the words changes nothing")
        self.assertEqual(page.js(f"dropdown.choices({pick}).map(o => [o.value, o.label, !!o.off])"),
                         [["", "Switch to:", True], ["s2", "API-7", False], ["do:stop", "Stop telling", False]],
                         "Switch to:, the ticket's other sessions, then Stop telling last")
        page.js(f"(s => {{ s.value = 's2'; s.dispatchEvent(new Event('change')); }})({pick}); 0")
        self.assertEqual(page.js(f"[told, {pick}.value, {pick}.textContent]"), [[["switch", "s2"]], "", "API-12"],
                         "a pick, and the name is back")
        page.js(f"(s => {{ s.value = 'do:stop'; s.dispatchEvent(new Event('change')); }})({pick}); 0")
        self.assertEqual(page.js("told[1]"), ["stop", "s1"])
        page.js("moveAs({claimed: null}); 0")
        self.assertEqual(page.js("said()"), ["API-12 was told 2 findings at 00:22.", ""],
                         "PR Watch only proposes it; the time once, in the sentence")
        page.js("moveAs({claimed: {by: 'card', at: 'x'}}); 0")
        self.assertEqual(page.js("said()"), ["API-12 is on 2 findings.", ""])
        page.js("moveAs({state: 'starting'}, {review: {findings: []}}); 0")
        self.assertEqual(page.js("[said(), el.querySelector('.mmalso > summary').textContent, el.querySelector('.mmalso').open,"
                                 " el.querySelector('.mmalso > .mmfacts').textContent]"),
                         [["Auto-fix is starting ABC-123's session.", "told 00:22"], "1 other on this ticket gets nothing", False,
                          "API-7 is on this ticket too: it is told nothing about this PR."],
                         "nothing open, so no owner group: its facts and the others' fold stay under the sentence")
        page.js("moveAs({name: 'API-12-api'}); 0")
        self.assertEqual(page.js(f"[said()[0], {pick}.getAttribute('aria-label')]"),
                         ["API-12 is on 2 findings.", "The session every PR of ABC-123 in this repo tells: API-12-api"],
                         "its short name in the sentence, as its items' owner lines say it")
        page.js("moveAs({state: 'stopped'}); 0")
        self.assertEqual(page.js(f"[said()[0], dropdown.choices({pick}).map(o => o.label).slice(-1)[0], el.querySelectorAll('.linkbtn').length]"),
                         ["Your move: you stopped telling API-12.", "Tell again", 0], "stopped: Tell again in the menu, no button")
        page.js("moveAs({state: 'none', name: null, session: null, also: [], told: null, claimed: null}); 0")
        self.assertEqual(page.js(f"[said(), {pick}.textContent, {pick}.getAttribute('aria-label')]"),
                         [["Your move: 2 findings wait for a session.", ""], "a session", "The session every PR of ABC-123 in this repo tells: nobody yet"],
                         "nobody told: a session ⌄ in the name's place")
        page.js("moveAs({state: 'none', name: null, session: null, also: [], told: null, claimed: null},"
                " {review: {findings: [{id: 'f1'}, {id: 'f2', mark: 'done'}]}}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: 1 finding waits for a session.")
        page.js("moveAs({}, {review: {findings: [{id: 'f1', mark: 'done'}]}}); 0")
        self.assertEqual(page.js("[said()[0], el.querySelectorAll('[data-dd], .mmalso').length]"), ["Waits for you.", 0],
                         "nothing open: the state's words (ui/minesay/), no name, no others")
        page.js("moveAs({}, {}, false); 0")
        self.assertEqual(page.js("[said()[0], el.querySelectorAll('[data-dd]').length]"), ["API-12 is on 2 findings.", 0],
                         "the phone: the name alone, no menu")
        self.assertEqual(page.errors(), [])

    def test_a_message_that_did_not_reach_its_session_says_so_in_plain_words(self):
        """#74's card (2026-10-08) printed Claude Code's refusal word for word, the session id and a folder path in it.
        A message that did not reach its session makes it your move: "API-12-web did not get the findings: API-12 no
        longer runs"; the reason heads the session's owner group, and the name's menu offers Tell again or another session. One held
        by a prompt in its window waits for your approval there."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        page.js("moveAs({name: 'API-12-web', also: [], told: {at: 'x', what: 'f1', status: 'not reached', name: 'API-12',"
                " notice: 'the session is gone'}}); 0")
        self.assertEqual(page.js("[said(), grouped()]"), [["Your move: API-12-web did not get the findings: API-12 no longer runs.", ""],
                                                         "API-12 no longer runs · claimed #74 at 00:22 · the session is gone"],
                         "not reached: never \"is on it\"; the reason heads the session's owner group (part 2)")
        self.assertEqual(page.js("el.querySelector('.mmwho').className"), "mmwho amber")
        self.assertIn("do:again", page.js(f"dropdown.choices({self.PICK}).map(o => o.value)"))
        page.js("moveAs({also: [], told: {at: 'x', what: 'f1', status: 'not delivered'}}); 0")
        self.assertEqual(page.js("[said()[0], grouped()]"), ["Your move: API-12 did not get the findings: not delivered.",
                                                            "not delivered · claimed #74 at 00:22"])
        page.js("moveAs({also: [], told: {at: 'x', what: 'f1', status: 'held'}}); 0")
        self.assertEqual(page.js("[said()[0], grouped()]"), ["Your move: API-12 waits for your approval in its window.",
                                                            "told 00:22 · claimed #74 at 00:22"], "held: not on it yet")
        self.assertIn("do:stop", page.js(f"dropdown.choices({self.PICK}).map(o => o.value)"),
                      "held: it waits for your approval there, Stop telling still stops it")
        self.assertEqual(page.errors(), [])

    def test_the_session_name_is_a_menu_in_every_sentence_and_lists_all_your_sessions(self):
        """The maintainer (2026-10-08), on a card whose ⋯ had only Open terminal and End session, its PR tied to a
        session that was not on it: "there's no tell another session"; then (2026-10-10) "y" to the session's name
        being the dropdown. In every sentence about the session told its name is its menu, also with nobody else on
        the ticket or nobody told ("a session"); it lists your own sessions in a clone of the PR's repo, the ticket's
        first, then Stop telling or Tell again, each with its old button's hover. A session Auto-fix started has Open
        terminal after it, the one action."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        page.js("window.drawn = (state, more) => moveAs(Object.assign({state, told: null, also: [], claimed: null}, more)); 0")
        pick = self.PICK
        for state, more, name, words in (
                ("telling", {}, "API-12", "API-12 gets 2 findings next."),
                ("off", {}, "API-12", "Your move: Auto-fix is off, so nothing goes to API-12 by itself."),
                ("stopped", {}, "API-12", "Your move: you stopped telling API-12."),
                ("no messaging", {}, "API-12", "API-12 gets 2 findings at its next prompt on feature/ABC-123."),
                ("not mine", {"refused": {"name": "API-12", "at": "x", "why": "not mine"}}, "API-12",
                 "Your move: API-12 says this PR is not its own."),
                ("ended", {"ended": {"name": "API-12", "at": "x"}}, "the next session",
                 "Your move: API-12 ended: pick the next session."),
                ("starting", {}, "ABC-123", "Auto-fix is starting ABC-123's session."),
                ("started", {"ids": ["f1"]}, "API-12", "API-12 is fixing 1 finding Open terminal"),
                ("started", {"ids": ["f1"], "because": "no answer in 10 min"}, "PR Watch's own session",
                 "PR Watch's own session fixes this: no answer in 10 min. Open terminal"),
                ("start failed", {"why": "no clone"}, "ABC-123", "Your move: Auto-fix could not start ABC-123's session: no clone."),
                ("started", {"ticket": None}, "API-12", "API-12 is on it. Open terminal")):
            with self.subTest(state=state, name=name):
                page.js(f"drawn({json.dumps(state)}, {json.dumps(more)}); 0")
                self.assertEqual(page.js(f"[el.querySelectorAll('[data-dd][data-tell-do=change]').length, {pick}.textContent, said()[0]]"),
                                 [1, name, words])
        page.js("drawn('started', {ids: ['f1', 'f2']}); el.querySelector('.mmact').click(); 0")
        self.assertEqual(page.js("[[...el.querySelectorAll('.linkbtn:not(.iwopen)')].map(b => b.textContent), told]"),
                         [["Open terminal"], [["term"]]], "the one action, a link after the words (and the fold of what)")
        self.assertEqual(page.js(f"dropdown.choices({pick}).map(o => o.label)"),
                         ["Switch to:", "API-7", "Stop telling"], "Stop telling in the menu")
        page.js("drawn('off', {told: {at: 'x', what: 'f1', status: 'failed', notice: 'the messenger did not start'}}); 0")
        self.assertEqual(page.js(f"[said()[0], dropdown.choices({pick}).map(o => o.label).slice(-1)[0], el.querySelectorAll('.linkbtn').length]"),
                         ["Your move: API-12 did not get the findings: not sent: the messenger did not start.", "Tell again", 0],
                         "its last message did not go: Tell again in the menu, no button")
        page.js("drawn('started', {told: {at: 'x', what: 'f1', status: 'failed', notice: 'claude: no answer in 120 s'}}); 0")
        self.assertEqual(page.js("[said()[0], [...el.querySelectorAll('.linkbtn')].map(b => b.textContent)]"),
                         ["Your move: API-12 did not get the findings: not sent: claude: no answer in 120 s. Open terminal", ["Open terminal"]],
                         "a session PR Watch started that did not get the findings: Open terminal after the sentence")
        page.js("""drawn('telling', {menu: [{session: 's9', name: 'WEB-3', busy: false, since: null, asked: 'tidy the login'},
            {session: 's8', name: 'API-9', busy: true, since: null, asked: ''}]}); 0""")
        self.assertEqual(page.js("el.querySelectorAll('.mmalso').length"), 0, "nobody else on the ticket: no fold")
        self.assertEqual(page.js(f"dropdown.choices({pick}).map(o => [o.value, o.label, o.title || ''])"),
                         [["", "Switch to:", ""], ["s9", "WEB-3", 'Last asked: "tidy the login"'], ["s8", "API-9", ""],
                          ["do:stop", "Stop telling", "pr-watch tells this session nothing more about this PR, and says so to it"]],
                         "a session of another ticket; Stop telling keeps its button's hover")
        page.js(f"(s => {{ s.value = 's9'; s.dispatchEvent(new Event('change')); }})({pick}); 0")
        self.assertEqual(page.js(f"[told, {pick}.value]"), [[["term"], ["switch", "s9"]], ""], "picking it makes it the ticket's session")
        page.js("""drawn('telling', {menu: [{session: 's2', name: 'API-7', busy: false, since: null, asked: ''},
            {session: 's1', name: 'API-12', busy: true, since: null, asked: ''},
            {session: 's9', name: 'WEB-3', busy: false, since: null, asked: ''}]}); 0""")
        self.assertEqual(page.js(f"dropdown.choices({pick}).map(o => o.value).filter(v => v && !v.startsWith('do:'))"),
                         ["s2", "s9"], "the menu's order, never the session told")
        page.js("drawn('ended', {ended: {name: 'API-12', at: 'x'}, menu: [{session: 's9', name: 'WEB-3', busy: false}]}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: API-12 ended: pick the next session.",
                         "one of another ticket counts as one to pick")
        page.js("drawn('ended', {ended: {name: 'API-12', at: 'x'}}); 0")
        self.assertEqual(page.js(f"dropdown.choices({pick}).map(o => [o.value, o.label])"),
                         [["", "Switch to:"], ["s2", "API-7"], ["do:start", "Start a new fix session"]],
                         "an ended session's menu ends with Start a new fix session")
        page.js(f"(s => {{ s.value = 'do:start'; s.dispatchEvent(new Event('change')); }})({pick}); 0")
        self.assertEqual(page.js("told.slice(-1)[0][0]"), "start", "picking it asks PR Watch to start one")
        self.assertEqual(page.errors(), [])

    def test_with_nobody_to_switch_to_the_name_is_plain_text_and_the_cards_more_menu_holds_its_moves(self):
        """The session's name lists your own sessions in a clone of the PR's repo (bin/devsession/devsession.py switchable()). With
        none to switch to it is plain text, no menu, and Stop telling, Tell again and Start a new fix session are in the
        card's ⋯ menu (tellingUi.items()), on the Mac only."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        page.js("""window.acted = []; window.act = (what, control, body) => { acted.push([what, body.do, body.session]); };
          window.moves = local => tellingUi.items(drawnWith.pr, local).map(h => { const d = document.createElement('div'); d.innerHTML = h; return d.textContent; }); 0""")
        menu = "el.querySelectorAll('[data-dd][data-tell-do=change]').length"
        page.js("moveAs({menu: []}); 0")
        self.assertEqual(page.js(f"[{menu}, said()[0], el.querySelector('.mmwho').textContent, moves(true), moves(false)]"),
                         [0, "API-12 is on 2 findings.", "API-12", ["Stop telling"], []],
                         "nobody to switch to: the name is in the sentence as text; its move is in the ⋯ menu, on the Mac only")
        page.js("el.innerHTML = tellingUi.items(drawnWith.pr, true).join(''); tellingUi.bind(el, [drawnWith.pr]); el.querySelector('[data-tell-more]').click(); 0")
        self.assertEqual(page.js("acted"), [["thread-tell", "stop", "s1"]], "the move acts as the menu's did")
        page.js("moveAs({state: 'stopped', menu: []}); 0")
        self.assertEqual(page.js("moves(true)"), ["Tell again"])
        page.js("moveAs({state: 'ended', ended: {name: 'API-12', at: 'x'}, name: null, session: null, menu: []}); 0")
        self.assertEqual(page.js(f"[{menu}, moves(true)]"), [0, ["Start a new fix session"]])
        page.js("moveAs({}); 0")
        self.assertEqual(page.js(f"[{menu}, moves(true), dropdown.choices({self.PICK}).map(o => o.label)]"),
                         [1, [], ["Switch to:", "API-7", "Stop telling"]],
                         "a session to switch to: the name is its menu, with the moves; the ⋯ menu has none of them")
        self.assertEqual(page.errors(), [])

    def test_a_pick_asks_first_naming_what_moves(self):
        """A pick in the session's name menu asks before it sends: what goes to the session picked, instead of whom, and
        that every PR of the ticket goes to it from now on. Cancel sends nothing; Send sends every item an owner holds."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        page.js("""window.acted = []; window.asked = []; window.answer = 'cancel';
          window.act = (what, control, body) => { acted.push([what, body.do, body.session, body.ids]); };
          window.ask = o => (asked.push(o), Promise.resolve(answer));
          window.drawPick = (tell, more) => { const pr = Object.assign({repo: 'api', number: 74, current: true, calls: [], ci: {state: 'red',
              failing: [{name: 'build', required: true}]}, review: {findings: [{id: 'f1', severity: 'major'}, {id: 'f2', severity: 'major'}]},
              thread: {tell: Object.assign({state: 'telling', number: 74, ticket: 'API-4950', name: 'API-4950 · Fixing #120', session: 's1',
                also: [], menu: [{session: 's7', name: 'API-4950-mine'}]}, tell), owners: {f1: {kind: 'sent', who: 'x', at: 'x'},
                f2: {kind: 'on it', who: 'x', since: 'x'}, 'check:build': {kind: 'sent', who: 'x', at: 'x'},
                c14701: {kind: 'sent', who: 'x', at: 'x', comment: true}}}}, more);
            mineMove.draw(el, {pr, s: {kind: 'findings'}, view: {when: () => '00:22', seconds: () => 60, span: () => '1 min', local: true},
              onTell: (what, one) => tellingUi.tell(pr, what, one)});
            (s => { s.value = 's7'; s.dispatchEvent(new Event('change')); })(el.querySelector('[data-dd][data-tell-do=change]')); }; 0""")
        page.js("drawPick({}); 0")
        page.wait("asked.length > 0")
        self.assertEqual(page.js("[asked[0].title, asked[0].sub, asked[0].buttons.map(b => [b.label, b.value, !!b.primary])]"),
                         ["Send #74's 2 findings and “build failed” to API-4950-mine instead of API-4950 · Fixing #120?",
                          "Every PR of API-4950 in api goes to it from now on.",
                          [["Cancel", "cancel", False], ["Send", "send", True]]])
        self.assertEqual(page.js("acted"), [], "Cancel, Escape or a click outside the box send nothing")
        page.js("asked.length = 0; answer = 'send'; drawPick({}); 0")
        page.wait("acted.length > 0")
        self.assertEqual(page.js("acted"), [["thread-tell", "switch", "s7", ["f1", "f2", "check:build"]]],
                         "Send: the findings and checks go with it, a teammate's comment does not (a session is told it by its own words)")
        page.js("acted.length = 0; asked.length = 0; drawPick({state: 'none', name: null, session: null, ticket: null}, {ci: null, thread: {owners: {},"
                " tell: {state: 'none', number: 74, name: null, session: null, also: [], menu: [{session: 's7', name: 'API-4950-mine'}]}}}); 0")
        page.wait("asked.length > 0")
        self.assertEqual(page.js("[asked[0].title, asked[0].sub]"),
                         ["Give #74 to API-4950-mine?", "#74 goes to it from now on."], "no items, nobody told, no ticket")
        self.assertEqual(page.errors(), [])

    def test_the_sentence_says_whose_move_it_is_first(self):
        """Item: "My PRs' opened card says whose move it is", part 1 (specs/mycard-owners-accepted.png: #195 and #194).
        The first that holds speaks: a session stuck (red, "has not answered 4 findings for 49 min", Open terminal for
        a window PR Watch started), the review stuck, a session held at a prompt and a start that failed (each also
        brings a call: they say more), your calls, a required check that fails with nobody on it ("Your move: the
        check build failed. · API-12 is on the other 2"), then the session told; else the state's words. "Your move:"
        is bold; the name takes the move's colour."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        stuck = "Object.fromEntries(['f1', 'f2'].map(id => [id, {kind: 'stuck', who: 'API-12', since: new Date(Date.now() - 49 * 60000).toISOString()}]))"
        page.js(f"moveAs(null, {{thread: {{owners: {stuck}, tell: {{state: 'started', number: 74, ticket: 'ABC-123', name: 'API-12',"
                f" session: 's1', told: {{at: 'x', status: 'delivered'}}, also: []}}}}}}); 0")
        self.assertEqual(page.js("[said(), el.querySelector('.mmwho').className, [...el.querySelectorAll('.linkbtn')].map(b => b.textContent)]"),
                         [["API-12 has not answered 2 findings for 49 min. Open terminal", ""], "mmwho red", ["Open terminal"]],
                         "#195: the session stuck, in red, its window the one action; when it was told heads its group (part 2)")
        page.js("el.querySelector('.mmact').click(); 0")
        self.assertEqual(page.js("told"), [["term"]])
        both = stuck.replace("['f1', 'f2']", "['f1']").replace("kind: 'stuck'", "kind: 'review stuck'")
        page.js(f"moveAs(null, {{thread: {{owners: Object.assign({both}, {{f2: {stuck}.f2}}), tell: {{state: 'telling', number: 74,"
                f" name: 'API-12', session: 's1', also: []}}}}}}); 0")
        self.assertEqual(page.js("said()[0]"), "API-12 has not answered 1 finding for 49 min.",
                         "the session stuck first: its name is where to switch, as the stuck line says")
        page.js(f"moveAs(null, {{thread: {{owners: {stuck}, tell: {{state: 'ended', number: 74, name: null, session: null,"
                f" ended: {{name: 'API-12', at: 'x'}}, also: [], menu: [{{session: 's2', name: 'API-7'}}]}}}}}}); 0")
        self.assertEqual(page.js(f"[said()[0], {self.PICK}.textContent]"), ["API-12 has not answered 2 findings for 49 min.", "API-12"],
                         "its session ended: the name its owner lines say, never \"your session\"")
        page.js("moveAs({also: [], told: {at: 'x', what: 'f1', status: 'held'}}, {calls: [{key: 'approval:s1:x', id: ''}]}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: API-12 waits for your approval in its window.",
                         "held at a prompt: its call says less than this")
        page.js("moveAs({state: 'start failed', why: 'no clone', also: []}, {calls: [{key: 'start:ABC-123:no clone', id: ''}]}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: Auto-fix could not start ABC-123's session: no clone.",
                         "a start that failed says why, over its call")
        page.js("moveAs({}, {calls: [{id: 'f1'}]}); 0")
        self.assertEqual(page.js("[said()[0], el.querySelector('.mmyours').textContent]"),
                         ["Your move: 1 item needs your call. · API-12 is on the other one", "Your move:"], "your calls first")
        page.js("moveAs({}, {ci: {state: 'red', failing: [{name: 'lint', required: false}, {name: 'build', required: true}]},"
                " review: {findings: [{id: 'f1'}, {id: 'f2'}, {id: 'f3', mark: 'done'}]}}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: the check build failed. · API-12 is on the other 2",
                         "#194: a required check with nobody on it is yours; the session on the rest after it")
        page.js("moveAs({}, {ci: {state: 'red', failing: [{name: 'build', required: true}]}, thread: {tell: {state: 'telling',"
                " number: 74, name: 'API-12', session: 's1', claimed: {by: 'session', at: 'x'}, also: []},"
                " owners: {'check:build': {kind: 'on it', who: 'API-12', since: new Date().toISOString()}}}}); 0")
        self.assertEqual(page.js("said()[0]"), "API-12 is on 2 findings for 3 min.", "a check the session has is not your move")
        page.js("moveAs(null, {review: {findings: []}, ci: {state: 'red', failing: [{name: 'build', required: true}]}}); 0")
        self.assertEqual(page.js("said()[0]"), "Your move: the check build failed.", "with nothing else open too")
        page.js("moveAs({}, {thread: {owners: {f1: {kind: 'review stuck', since: new Date(Date.now() - 21 * 60000).toISOString()}},"
                " tell: {state: 'telling', number: 74, name: 'API-12', session: 's1', also: []}}}); 0")
        self.assertEqual(page.js("said()[0]"), "The review has not answered 1 finding for 21 min.")
        page.js("moveAs(null, {review: {findings: []}, reviewDecision: 'APPROVED'}, true, {kind: 'clean'}); 0")
        self.assertEqual(page.js("[said(), el.querySelectorAll('.mmyours, .mmwho').length]"),
                         [["Approved, nothing open.", ""], 0], "nobody's move: the state's words")
        self.assertEqual(page.js("(p => [getComputedStyle(p).fontSize, getComputedStyle(p).lineHeight])(el.querySelector('.mmsay'))"),
                         ["14.5px", "21.025px"], "mockups/mycard-rival, extra.css: .rv-say")
        self.assertEqual(page.errors(), [])

    def test_a_ready_card_says_ready_and_else_each_missing_point(self):
        """Item: "A My PRs card opens with "Ready" or "Not ready" and a checklist of its points, each with its mark and
        owner" (mockups/ready-lines, S3; the maintainer, 2026-10-20: "me too s3"). The opened card's first part
        (ui/mineready/): "Ready" in green or "Not ready" in amber, then a row per point of ready.py and the approval:
        its name, mark (green dot, amber spinner while a required check runs, amber dot to act, grey ring waiting),
        words and owner. The closed row says "ready" or the first point. A review that runs or did not read the head
        leaves the row's own line (its queue)."""
        page = self.page("/gallery?only=mineready", "document.querySelectorAll('.gstate').length > 0")
        page.js("window.el = document.createElement('div'); document.body.append(el); 0")
        line = lambda ready, pr="": page.js(f"(el.innerHTML = mineReady.line(Object.assign({{ready: {json.dumps(ready)}}}, {pr or '{}'}), "  # noqa: E731
                                            "() => '22:23'), "
                                            "[el.querySelector('.mrhead') ? el.querySelector('.mrhead').textContent : '', "
                                            "(e => e ? getComputedStyle(e).color : '')(el.querySelector('.mrhead b')), "
                                            "[...el.querySelectorAll('.mrname')].map(e => e.textContent), "
                                            "[...el.querySelectorAll('.mrmark')].map(e => e.className.replace('mrmark mr-', '')), "
                                            "[...el.querySelectorAll('.mrsay')].map(e => e.textContent), "
                                            "[...el.querySelectorAll('.mrwho')].map(e => e.textContent), "
                                            "el.querySelectorAll('.mr-run svg.spin').length, el.textContent])")
        themed = lambda var: page.js(f"(e => (e.style.color = 'var(--{var})', document.body.append(e), getComputedStyle(e).color))"  # noqa: E731
                                     "(document.createElement('i'))")
        names = ["Review", "Comments", "Criteria", "Waits", "Questions", "Checks", "Your call", "Approval"]
        ready = {"ready": True, "approval": True, "missing": []}
        found = line(ready)
        self.assertEqual(found[:3], ["Ready", themed("green"), names], "ready: the word in the theme's green, every point")
        self.assertEqual(found[3], ["ok"] * 8, "approved: all green")
        self.assertEqual(found[4][:3], ["nothing open", "none open", "all met"])
        self.assertEqual(found[5], [""] * 8, "nothing missing: no owner")
        waiting = line(dict(ready, approval=False))
        self.assertEqual([waiting[3][7], waiting[4][7], waiting[5][7]], ["wait", "waits for a teammate", "teammate"],
                         "no approval: a grey ring, whose step it is")
        self.assertEqual(waiting[3][:7], ["ok"] * 7)
        running = {"point": 6, "kind": "running", "say": "test running", "owner": "GitHub"}
        pr = "{ci: {runningChecks: [{name: 'test', required: true, since: '2026-10-20T20:23:00Z'}]}}"
        found = line({"ready": False, "approval": False, "missing": [running]}, pr)
        self.assertEqual(found[:3], ["Not ready", themed("amber"), names], "not ready: the word in the theme's amber")
        self.assertEqual(found[3], ["ok"] * 5 + ["run", "ok", "wait"], "a required check runs: the spinner, amber")
        self.assertEqual([found[4][5], found[5][5], found[6]], ["test running", "since 22:23", 1], "since when, not GitHub")
        self.assertEqual([found[4][7], found[5][7]], ["waits for a teammate", "teammate"])
        self.assertNotIn("Not ready:", found[7])
        self.assertNotIn("waits for an approval", found[7])
        missing = [{"point": 1, "kind": "findings", "say": "2 findings · Fixing #107", "owner": "Fixing #107"},
                   {"point": 1, "kind": "local", "say": "Fixes not pushed · you", "owner": "you"},
                   {"point": 6, "kind": "conflict", "say": "Conflicts with main · Fixing #107", "owner": "Fixing #107"},
                   {"point": 4, "kind": "wait", "say": "Waits for Anna", "owner": "Anna"}]
        found = line({"ready": False, "approval": True, "missing": missing})
        self.assertEqual(found[3], ["act", "ok", "ok", "wait", "ok", "act", "ok", "ok"], "act: amber dot; wait: ring")
        self.assertEqual([found[4][0], found[5][0]], ["2 findings \u00b7 Fixes not pushed", "Fixing #107 \u00b7 you"],
                         "a point's items joined, each owner once")
        self.assertEqual([found[4][3], found[5][3]], ["Waits for Anna", "Anna"])
        kinds = [{"point": 1, "kind": "reviewing", "say": "Private review runs", "owner": "the review"},
                 {"point": 2, "kind": "readers", "say": "Waits for Anna to read your reply", "owner": "Anna"},
                 {"point": 4, "kind": "base", "say": "Waits for #12 to merge", "owner": "#12"},
                 {"point": 6, "kind": "running", "say": "test, lint running", "owner": "GitHub"}]
        pr = "{ci: {runningChecks: [{name: 'test', required: true, since: 'a'}, {name: 'lint', required: true, since: 'b'}]}}"
        found = line({"ready": False, "approval": True, "missing": kinds}, pr)
        self.assertEqual(found[3], ["run", "wait", "ok", "wait", "ok", "run", "ok", "ok"],
                         "a review that runs and a check that runs: the spinner; a wait on someone: the ring")
        self.assertEqual(found[5][5], "since 22:23", "two checks run: one since, the first's")
        row = lambda ready: page.js(f"mineReady.row({{ready: {json.dumps(ready)}}}, () => '17:24')")  # noqa: E731
        self.assertEqual([row(ready), row(dict(ready, approval=False)), row({"ready": False, "approval": True, "missing": missing})],
                         ["ready", "Waits for a teammate's approval",
                          "2 findings \u00b7 Fixing #107, then Fixes not pushed, then Anna, then Conflicts with main"])
        self.assertEqual(row({"ready": False, "missing": [{"kind": "reviewing", "say": "Private review runs", "owner": "the review"}]}),
                         "", "a review that runs: the row keeps its own line")
        self.assertEqual(page.js("[mineReady.line({}), mineReady.row({}, () => ''), mineReady.yours({})]"), ["", "", True])
        self.assertEqual(page.js("mineReady.yours({ready: {missing: [{owner: 'Fixing #107'}]}})"), False)
        self.assertEqual(page.js("mineReady.yours({ready: {missing: [{owner: 'the review'}, {owner: 'you'}]}})"), True,
                         "a point of yours among the others: still your move")
        self.assertEqual(page.errors(), [])

    def test_the_opened_card_does_not_repeat_what_the_checklist_says(self):
        """Item: "A My PRs card opens with "Ready" or "Not ready" and a checklist of its points" (S3). The checklist
        says what is open, so the opened card's sentence does not say it again ("Not ready:", "still runs", "Nothing
        open: it waits for ..."); a PR with no readiness yet keeps its sentence."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")
        head = page.js("state.myPrs[0].head")
        base = {"current": True, "calls": [], "thread": None, "reviewDecision": None, "draft": False, "behindMain": None,
                "queued": None, "background": None, "conflict": None, "startsByItself": False, "rebase": None,
                "fromReviewers": None, "merge": None, "review": {"head": head, "reviewedAt": "2026-10-08T14:59:00Z", "findings": []},
                "ci": {"state": "running", "running": 1, "passed": 8, "failing": [], "runningChecks": [
                    {"name": "test", "required": True, "since": "2026-10-08T15:24:00Z", "url": "https://github.com/acme/api/actions/runs/1"}]}}
        ready = {"ready": False, "approval": False, "missing": [{"point": 6, "kind": "running", "say": "test running", "owner": "GitHub"}]}
        card = lambda more: page.js(f"(state.myPrs = [Object.assign({{}}, state.myPrs[0], {json.dumps(base)}, {json.dumps(more)})],"  # noqa: E731
                                    " tab = MINE_TAB, (pr => mineFold[`${pr.repo}#${pr.number}`] = {kind: foldKind(mineState(pr), pr), open: true})(state.myPrs[0]),"
                                    " renderPrs(), (c => [c.textContent, !!c.querySelector('.mready .mrgrid'),"
                                    " (e => e ? e.textContent : null)(c.querySelector('.mmsay'))])(document.querySelector('.minecard.open')))")
        found = card({"ready": ready})
        self.assertTrue(found[1], "the checklist")
        for words in ("Not ready:", "still runs", "Nothing open: it waits"):
            self.assertNotIn(words, found[0])
        self.assertIsNone(found[2], "nothing left for the sentence to say")
        found = card({"ready": None})
        self.assertFalse(found[1])
        self.assertIn("The check test still runs.", found[2], "no readiness yet: the old sentence")
        self.assertEqual(page.errors(), [])

    def test_the_fix_sessions_own_words_head_the_card_even_when_it_waits_on_you(self):
        """Item, #109: the fix session set "doing" and "waits" (on: team-repo) and the card showed nothing of it. While
        the session lives the card says "<name> · <doing>" and "waits for <on>: <waits>" with Open terminal."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        line = {"fix": True, "name": "Fixing #109", "text": "x", "title": "x", "doing": "push of 399ed57 refused again",
                "waits": "the guard cleared", "on": "team-repo"}
        page.js(f"moveAs(null, {{live: [{json.dumps(line)}]}}); 0")
        self.assertEqual(page.js("[...el.querySelectorAll('.mmnow p')].map(p => p.textContent.trim())"),
                         ["Fixing #109 \u00b7 push of 399ed57 refused again Open terminal", "waits for team-repo: the guard cleared"])
        self.assertEqual(page.js("el.querySelectorAll('.mmnow button.mmact').length"), 1, "Open terminal")
        page.js(f"moveAs(null, {{live: [{json.dumps(dict(line, waits='', on=''))}]}}); 0")
        self.assertEqual(page.js("el.querySelectorAll('.mmnow p').length"), 1, "no wait, no second line")
        page.js(f"moveAs(null, {{live: [{json.dumps(dict(line, fix=False, name='Review'))}]}}); 0")
        self.assertEqual(page.js("el.querySelectorAll('.mmnow').length"), 0, "a review's line is the Sessions part's")
        page.js(f"moveAs(null, {{live: [{json.dumps(dict(line, doing='', waits=''))}]}}); 0")
        self.assertEqual(page.js("el.querySelectorAll('.mmnow').length"), 0, "it set no line: nothing to say")
        self.assertEqual(page.errors(), [])

    def test_a_failing_check_a_session_is_on_is_not_your_move(self):
        """Item, #107: the row said "Your move · 1 failing check" while its fix session worked on the PR. A missing point
        a session owns is never "Your move": the row says the point, in blue, and the opened sentence does not call it
        yours."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        row = ("(r => r && [r.word, r.colour])(mineMove.row(drawnWith.pr,"
               " Object.assign({word: '2 findings', colour: 'amber', when: '#74'}, drawnWith.s), drawnWith.view))")
        page.js("moveAs(null, {review: {findings: []}, ci: {state: 'red', failing: [{name: 'build', required: true}]}}, true,"
                " {kind: 'clean'}); 0")
        self.assertEqual(page.js(row), ["Your move · 1 failing check", "amber"], "nothing says a session is on it: yours")
        page.js("drawnWith.pr.ready = {ready: false, approval: true, missing: [{point: 6, kind: 'failing',"
                " say: 'build failed · API-12', owner: 'API-12'}]}; 0")
        self.assertEqual(page.js(row), ["build failed · API-12", "blue"], "its fix session owns it: not your move")
        self.assertNotIn("Your move", page.js("(mineMove.draw(el, drawnWith), el.textContent)"))
        page.js("drawnWith.pr.ready.missing[0].owner = 'you'; 0")
        self.assertEqual(page.js(row)[0], "Your move · 1 failing check", "ready's owner is you: still yours")
        self.assertEqual(page.errors(), [])

    def test_the_closed_row_says_whose_move_it_is_as_the_sentence_does(self):
        """Item: "My PRs' closed row says whose move it is, as the opened card's sentence does" (specs/mycard-owners-
        accepted.png). #194's row said "2 findings" in red, "waits for API-7" under it, while its sentence said "Your
        move: the check build failed". The row's word, colour and line now come from the same move: a session stuck
        red, with the count it has not answered; a move of yours amber, "Your move · 1 failing check", who is on the
        rest under it, else why; a session on it, and a state with a word of its own, keep the state's (null)."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.MOVE)
        row = ("(r => r && [r.word, r.colour, r.line])(mineMove.row(drawnWith.pr,"
               " Object.assign({word: '2 findings', colour: 'amber', when: '#74'}, drawnWith.s), drawnWith.view))")
        stuck = "Object.fromEntries(['f1', 'f2'].map(id => [id, {kind: 'stuck', who: 'API-12', since: new Date(Date.now() - 49 * 60000).toISOString()}]))"
        page.js(f"moveAs(null, {{thread: {{owners: {stuck}, tell: {{state: 'started', number: 74, ticket: 'ABC-123', name: 'API-12',"
                f" session: 's1', told: {{at: 'x', status: 'delivered'}}, also: []}}}}}}); 0")
        self.assertEqual(page.js(row), ["2 findings · stuck 49 min", "red", "waits for API-12"],
                         "#195: the session stuck, by the name the sentence gives it")
        page.js("moveAs({}, {thread: {owners: {f1: {kind: 'review stuck', since: new Date(Date.now() - 21 * 60000).toISOString()}},"
                " tell: {state: 'telling', number: 74, name: 'API-12', session: 's1', also: []}}}); 0")
        self.assertEqual(page.js(row), ["1 finding · stuck 21 min", "red", "waits for the review"],
                         "the review stuck: it waits for the review, not for the session")
        page.js("moveAs({}, {ci: {state: 'red', failing: [{name: 'lint', required: false}, {name: 'build', required: true}]},"
                " review: {findings: [{id: 'f1'}, {id: 'f2'}, {id: 'f3', mark: 'done'}]}}); 0")
        self.assertEqual(page.js(row), ["Your move · 1 failing check", "amber", "API-12 on 2 findings"],
                         "#194: the required check is yours, the session on the rest under it")
        page.js("moveAs(null, {review: {findings: []}, ci: {state: 'red', failing: [{name: 'build', required: true}]}}, true, {kind: 'clean'}); 0")
        self.assertEqual(page.js(row), ["Your move · 1 failing check", "amber", "build failed"], "nobody on the rest: the check's name")
        page.js("moveAs({}, {calls: [{id: 'f1'}]}); 0")
        self.assertEqual(page.js(row), ["Your move · 1 item", "amber", "API-12 on 1 finding"], "your call; the session on the other one")
        page.js("moveAs({state: 'not mine', name: '<i>API-12</i>'}); 0")
        self.assertEqual(page.js(row), ["Your move · 2 findings", "amber", "&lt;i&gt;API-12&lt;/i&gt; says the PR is not its own"],
                         "a session that says not mine: yours, its name as text")
        page.js("moveAs({state: 'none', name: null, session: null, told: null}); 0")
        self.assertEqual(page.js(row), ["Your move · 2 findings", "amber", "pick a session"], "nobody has them: pick a session")
        page.js("moveAs({also: [], told: {at: 'x', what: 'f1', status: 'held'}}, {}, true, {kind: 'checks', mark: 'chk'}); 0")
        self.assertEqual(page.js(row), ["Your move · an approval", "amber", "in API-12&#39;s window"], "held at a prompt in its window")
        self.assertEqual(page.js("mineMove.row(drawnWith.pr, drawnWith.s, drawnWith.view).mark"), "",
                         "a check that runs gives its still dot way to the amber one of your move")
        page.js("moveAs({}); 0")
        self.assertIsNone(page.js(row), "a session on it: the state's own, amber findings and \"waits for API-12\"")
        page.js("moveAs(null, {review: {findings: []}, ci: {state: 'red', failing: [{name: 'build', required: true}]}}, true, {kind: 'behind'}); 0")
        self.assertIsNone(page.js(row), "a state with a word of its own keeps it")
        self.assertEqual(page.errors(), [])

    def test_the_strip_says_where_a_pr_of_yours_stands(self):
        """Item: "My PRs' opened card says whose move it is", part 1 (specs/mycard-owners-accepted.png). Review, Fix,
        Push and Merge in four equal columns: done green, the stage now red when stuck, blue while someone else is on
        it, amber when it is yours; ahead hollow with its name muted; one fact under each, on a phone one word (part 3)."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js("""window.at = new Date(Date.now() - 3600000).toISOString();
          window.view = {when: () => '17:23', seconds: x => (Date.now() - Date.parse(x)) / 1000, span: () => '3 min'};
          window.found = (n, marks = []) => ({reviewedAt: at, findings: Array.from({length: n}, (_, i) => ({id: 'f' + (i + 1), mark: marks[i] || ''}))});
          window.stages = more => mineStrip.stages(Object.assign({repo: 'api', number: 195, current: true, review: found(4), calls: [],
            ci: {state: 'green'}, thread: null, reviewDecision: null}, more), view).map(s => [s.name, s.state, s.fact]);
          window.owners = (kind, ids) => ({owners: Object.fromEntries(ids.map(id => [id, {kind, since: at, at}]))}); 0""")
        self.assertEqual(page.js("stages({review: found(6, ['', '', '', '', 'done', 'not relevant']), thread: owners('stuck', ['f1', 'f2', 'f3', 'f4'])})"),
                         [["Review", "done", "17:23 · 6 found"], ["Fix", "stuck", "2 of 6 · stuck"], ["Push", "wait", "after the fixes"],
                          ["Merge", "wait", "an approval"]], "#195: one owner, stuck")
        self.assertEqual(page.js("stages({review: found(2, ['done']), thread: owners('on it', ['f2']),"
                                 " ci: {state: 'red', failing: [{name: 'build', required: true}]}})"),
                         [["Review", "done", "17:23 · 2 found"], ["Fix", "run", "1 of 2 · on it 3 min"], ["Push", "wait", "after the fixes"],
                          ["Merge", "wait", "the check, an approval"]], "#194: a session on it, a check failed")
        self.assertEqual(page.js("stages({review: found(2)})[1]"), ["Fix", "you", "0 of 2 · yours"], "nobody on it: yours")
        self.assertEqual(page.js("stages({review: found(0), ci: {state: 'running'}})[3]"), ["Merge", "waits", "checks, an approval"],
                         "checks that run: \"checks\", as the accepted card says it (specs/mycard-full-accepted.png)")
        self.assertEqual(page.js("(s => [s.name, s.state, s.fact])(mineStrip.stages({repo: 'api', number: 195, current: true,"
                                 " review: {findings: found(2).findings}, calls: [], ci: {state: 'green'}, thread: null},"
                                 " Object.assign({}, view, {when: x => x ? '17:23' : ''}))[0])"), ["Review", "done", "2 found"],
                         "a review with no time (the page's when says nothing): the count alone, no stray dot (part 5)")
        self.assertEqual(page.js("stages({review: found(2), calls: [{id: 'f1'}], thread: owners('sent', ['f2'])})[1]"),
                         ["Fix", "you", "0 of 2 · your call"])
        self.assertEqual(page.js("stages({review: found(2), thread: owners('sent', ['f1'])})[1]"), ["Fix", "run", "0 of 2 · told 17:23"])
        self.assertEqual(page.js("stages({review: found(2), thread: {tell: {state: 'telling', number: 195, name: 'API-12-api',"
                                 " told: {at, status: 'delivered'}, also: []}}})[1]"), ["Fix", "run", "0 of 2 · with API-12"],
                         "the session told, as the sentence says it: \"API-12 was told 2 findings\"")
        self.assertEqual(page.js("stages({review: found(2), thread: owners('stuck', ['check:build'])})[1]"), ["Fix", "you", "0 of 2 · yours"],
                         "a check's owner is not the findings'")
        self.assertEqual(page.js("stages({review: null, current: false, background: {phase: 'reviewing', startedAt: at}})"),
                         [["Review", "run", "since 17:23"], ["Fix", "wait", "after the review"], ["Push", "wait", "after the fixes"],
                          ["Merge", "wait", "an approval"]], "a review running")
        self.assertEqual(page.js("[stages({review: null, current: false, queued: {place: 2}})[0], stages({current: false})[0],"
                                 " stages({review: null, current: false, startsByItself: true})[0]]"),
                         [["Review", "wait", "queued"], ["Review", "wait", "new push"], ["Review", "wait", "starts by itself"]])
        self.assertEqual(page.js("stages({review: found(2, ['fixed locally', 'not relevant']), autoFix: {on: true}, fixPush: {on: true}}).slice(1, 3)"),
                         [["Fix", "done", "2 settled"], ["Push", "run", "Auto-push"]], "fixes staged, Auto-push on")
        self.assertEqual(page.js("stages({review: found(1, ['fixed locally'])})[2]"), ["Push", "you", "yours to push"])
        self.assertEqual(page.js("stages({review: found(0), reviewDecision: 'APPROVED', merge: {kind: 'ready'}})"),
                         [["Review", "done", "17:23 · nothing found"], ["Fix", "done", "nothing to fix"], ["Push", "done", "nothing to push"],
                          ["Merge", "run", "merges next"]], "clean and approved, Merge on")
        self.assertEqual(page.js("[stages({review: found(0), reviewDecision: 'APPROVED'})[3], stages({review: found(0)})[3],"
                                 " stages({review: found(0), behindMain: {branch: 'main', conflicts: true}})[3]]"),
                         [["Merge", "you", "yours to merge"], ["Merge", "waits", "an approval"], ["Merge", "you", "the conflict, an approval"]])
        self.assertEqual(page.js("['held', 'refused', 'merged'].map(kind => stages({review: found(0), reviewDecision: 'APPROVED',"
                                 " merge: {kind, text: 'held: waits for Lena'}})[3])"),
                         [["Merge", "you", "held"], ["Merge", "you", "refused"], ["Merge", "done", "merged"]], "Merge's line, by its kind")
        page.js("document.querySelector('.gstate .mstrip').parentElement.innerHTML = mineStrip.html({repo: 'api', number: 1,"
                " current: true, review: found(2, ['done']), calls: [], ci: {state: 'green'}, reviewDecision: null, thread: owners('on it', ['f2'])}, view); 0")
        strip = "document.querySelector('.gstate .mstrip')"
        dots = page.js(f"[...{strip}.querySelectorAll('.mdot')].map(d => d.getBoundingClientRect()).map(r => [Math.round(r.top), Math.round(r.width)])")
        self.assertEqual(len({top for top, _ in dots}), 1, "the dots on one line")
        self.assertEqual({width for _, width in dots}, {12})
        cols = page.js(f"[...{strip}.children].map(c => Math.round(c.getBoundingClientRect().width))")
        self.assertEqual(len(set(cols)), 1, "four equal columns")
        self.assertEqual(page.js(f"[...{strip}.children].map(c => [c.className, c.getAttribute('aria-label')])"),
                         [["mstage done", "Review: done, 17:23 · 2 found"], ["mstage run", "Fix: running, 1 of 2 · on it 3 min"],
                          ["mstage wait", "Push: ahead, after the fixes"], ["mstage wait", "Merge: ahead, an approval"]],
                         "each stage says its state in words, not by colour alone")
        line = (f"(i => (s => [s.backgroundImage === 'none' ? s.backgroundColor : 'dashed', Math.round(parseFloat(s.height))])"
                f"(getComputedStyle({strip}.children[i + 1], '::before')))")   # the line after a stage: the next one's, to its left
        green = page.js("(p => { document.body.append(p); p.style.color = 'var(--green)'; const c = getComputedStyle(p).color; p.remove(); return c; })"
                        "(document.createElement('i'))")
        self.assertEqual(page.js(f"[{line}(0), {line}(1), getComputedStyle({strip}.children[0], '::before').content]"),
                         [[green, 2], ["dashed", 2], "none"], "solid green after a done stage, dashed after the others, none before Review")
        shown = (f"[...{strip}.children].map(c => [getComputedStyle(c.querySelector('.mfact')).display, c.querySelector('.mword').textContent,"
                 " getComputedStyle(c.querySelector('.mword')).display, Math.round(c.getBoundingClientRect().width)])")
        self.assertEqual([[row[0] != "none", row[2]] for row in page.js(shown)], [[True, "none"]] * 4, "a wide window: the facts, no word")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        phone = page.js(shown)
        self.assertEqual([row[:3] for row in phone], [["none", "done", "block"], ["none", "running", "block"], ["none", "ahead", "block"],
                                                     ["none", "ahead", "block"]], "a phone: each fact is one word, its state (part 3)")
        self.assertEqual(len({row[3] for row in phone}), 1, "a phone: the four equal columns stay")
        self.assertEqual(page.errors(), [])

    def test_a_pr_github_blocks_says_why_and_merge_s_line_names_what_never_ran(self):
        """Bug: "A PR GitHub blocks says why on its card, also when its checks look green." The maintainer, 2026-10-13,
        on a card that said "all 3 passed" while GitHub blocked the merge: "now what's holding the merge?". Merge's line
        names what never ran (the card's missingChecks, bin/myprs/missingchecks.py) and says GitHub blocks it, in amber
        as a refusal; the strip's Merge stage is yours."""
        page = self.page("/gallery?only=ci", "document.querySelectorAll('.gstate').length > 0")
        green = {"state": "green", "passed": 3, "failing": [], "running": 0}
        text = "GitHub blocks the merge: test, Code Quality never ran on this PR"
        line = page.js(f"(d => (d.innerHTML = mergeLine.html({{kind: 'blocked', text: {json.dumps(text)}}}), document.body.append(d),"
                       " (l => [l.className, l.textContent, getComputedStyle(l).color === (e => { e.style.color = 'var(--amber)';"
                       " document.body.append(e); return getComputedStyle(e).color; })(document.createElement('i'))])(d.firstChild)))"
                       "(document.createElement('div'))")
        self.assertEqual(line, ["mergeline ml-blocked", text, True], "in amber, as a merge GitHub refused")
        stage = page.js(f"(s => [s.name, s.state, s.fact])(mineStrip.stages({{repo: 'api', number: 199, current: true,"
                        f" review: {{reviewedAt: new Date().toISOString(), findings: []}}, calls: [], ci: {json.dumps(green)}, thread: null,"
                        f" reviewDecision: 'APPROVED', merge: {{kind: 'blocked', text: {json.dumps(text)}}}}},"
                        " {when: () => '17:23', seconds: () => 60, span: () => '1 min'})[3])")
        self.assertEqual(stage, ["Merge", "you", "blocked"], "yours: the checks must run on it")
        self.assertEqual(page.errors(), [])

    def test_a_card_names_its_open_points_in_order_in_the_header_and_the_merge_step(self):
        """Item: "A My PRs card names its open points in order, the same in the header, the checklist and the Merge
        step; a step's text is never cut" (mockups/card-one-reason, amber for blue). One function (mineReady.points)
        gives them: the header joins them, the Merge step names the first; the card waits (Not ready): Merge is amber."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        base = {"point": 4, "kind": "base", "say": "Waits for #109 to merge", "owner": "#109"}
        page.js("""window.view = {when: () => '17:23', seconds: x => 60, span: () => '1 min'};
          window.card = ready => Object.assign({repo: 'api', number: 195, current: true, calls: [], ci: {state: 'green'}, thread: null,
            reviewDecision: null, review: {reviewedAt: new Date().toISOString(), findings: []}, ready}, {}); 0""")
        waits = json.dumps({"ready": False, "approval": False, "missing": [base]})
        self.assertEqual(page.js(f"mineReady.row(card({waits}), () => '')"), "Waits for #109 to merge, then a teammate's approval")
        self.assertEqual(page.js(f"(s => [s.state, s.fact])(mineStrip.stages(card({waits}), view)[3])"), ["waits", "after #109"],
                         "Not ready: the first open point, in amber")
        done = json.dumps({"ready": True, "approval": False, "missing": []})
        self.assertEqual(page.js(f"mineReady.row(card({done}), () => '')"), "Waits for a teammate's approval")
        self.assertEqual(page.js(f"(s => [s.state, s.fact])(mineStrip.stages(card({done}), view)[3])"), ["waits", "an approval"])
        page.js(f"document.body.insertAdjacentHTML('beforeend', mineStrip.html(card({waits}), view)); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('.mfact')].filter(e => getComputedStyle(e).textOverflow === 'ellipsis').length"),
                         0, "no step's text is cut with an ellipsis")
        self.assertEqual(page.errors(), [])

    def test_the_state_map_lights_the_prs_diagram_beside_the_list(self):
        """Item: ""Where it is" shows the PR's diagram beside the list, this PR's way lit and the rest faint" (specs/state-map.md,
        mockups/statemap): the panel's picture is statedraw's PR part alone, inlined with no style of its own and no box outside
        "pr:"; a PR at Waits for GitHub has that box
        amber and Merging grey dashed; the boxes off its way are faint; a box says its when and why on hover; at 400 px the page does
        not scroll sideways."""
        page = self.page("/gallery?only=statemap", "document.querySelectorAll('.gstate svg g.b').length > 0")
        box = lambda state, what: page.js(
            f"(e => e && {what})(document.querySelector('.gstate[data-state=\"waits for GitHub\"] g.b[data-state=\"{state}\"]'))")
        amber = page.js("(e => { e.style.color = 'var(--amber)'; document.body.append(e); const c = getComputedStyle(e).color; e.remove(); return c; })"
                        "(document.createElement('i'))")
        self.assertEqual(page.js("document.querySelectorAll('.gstate[data-state=\"waits for GitHub\"] svg style').length"), 0, "no style of its own")
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"waits for GitHub\"] svg g.b[data-state]')]"
                                 ".filter(g => !g.dataset.state.startsWith('pr:')).length"), 0, "the PR's states only")
        self.assertIn("mb-now waits", box("pr:Waits for GitHub", "e.getAttribute('class')"))
        self.assertEqual(box("pr:Waits for GitHub", "getComputedStyle(e.querySelector('rect')).stroke"), amber, "a wait is amber")
        self.assertIn("mb-go", box("pr:Merging", "e.getAttribute('class')"))
        self.assertEqual(box("pr:Merging", "getComputedStyle(e.querySelector('rect')).strokeDasharray"), "5px, 4px", "to go: dashed")
        self.assertIn("mb-d", box("pr:Fixing", "e.getAttribute('class')"))
        self.assertIn("mb-off", box("pr:Check failing", "e.getAttribute('class')"), "off its way: faint")
        self.assertEqual(box("pr:Check failing", "getComputedStyle(e).opacity"), "0.22")
        self.assertEqual(page.js("document.querySelectorAll('.gstate[data-state=\"waits for GitHub\"] path.me-d').length > 0"), True)
        pane = ".gstate[data-state=\"waits for GitHub\"]"
        size = lambda: page.js(f"JSON.stringify(document.querySelector('{pane} .sm-dframe svg').getBoundingClientRect())")
        before = size()
        self.assertEqual(page.js(f"document.querySelectorAll('{pane} .sm-tip').length"), 0, "the legend holds only its keys")
        self.assertEqual(page.js(f"document.querySelectorAll('{pane} svg title').length"), 0, "no native tooltip over ours")
        page.js(f"document.querySelector('{pane} g.b[data-state=\"pr:Merging\"]')"
                ".dispatchEvent(new MouseEvent('mouseover', {bubbles: true})); 0")
        self.assertEqual(page.js(f"document.querySelectorAll('{pane} .sm-hover').length"), 0, "no tooltip before the half second")
        page.wait(f"document.querySelectorAll('{pane} .sm-hover').length === 1")
        self.assertEqual(page.js(f"document.querySelector('{pane} .sm-hover').textContent"), "next, after Waits for GitHub")
        self.assertEqual(size(), before, "the diagram keeps its size while a box is hovered")
        page.js("document.querySelector('.gstate[data-state=\"waits for GitHub\"] g.b[data-state=\"pr:Pushing\"]').dispatchEvent(new MouseEvent('click', {bubbles: true})); 0")
        self.assertEqual(page.js("document.querySelector('.gstate[data-state=\"waits for GitHub\"] .sm-done .sm-why') !== null"), True,
                         "a click on a box picks its row")
        self.assertEqual(page.errors(), [])
        page = self.page("/gallery?only=statemap", "document.querySelectorAll('.gstate svg g.b').length > 0", width=400)
        page.js("document.querySelectorAll('.gstate').forEach(figure => figure.style.width = '400px'); 0")
        self.assertLessEqual(page.js("document.documentElement.scrollWidth"), 400, "no sideways scroll at 400 px")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('.sm-dframe')).display"), "none", "a fold under the list")

    def test_the_state_map_counts_what_the_card_shows_done(self):
        """Item: ""Where it is" opens as a popup…, counts what the card shows done…" (team-repo #120: the card showed the review,
        the fix and the push done, the map said "0 done"). A step the card shows done and the kept moves do not hold is a Done
        row before them, in the card's words; the state now is never also done; the line counts them."""
        page = self.page("/gallery?only=statemap", "document.querySelectorAll('.gstate').length > 0")
        name = "kept from 03:03, card done before"
        one = lambda sel, what="textContent": page.js(f"(e => e && e.{what})(document.querySelector('.gstate[data-state=\"{name}\"] {sel}'))")
        self.assertRegex(one(".sm-line"), r"^3 done · now Waits for GitHub: .+ · 2 to go$")
        self.assertEqual(page.js(f"[...document.querySelectorAll('.gstate[data-state=\"{name}\"] .sm-done .sm-name')].map(e => e.textContent)"),
                         ["In review", "Fixing", "Staged, Pushing"])
        for words in ("01:24 · 1 found", "1 settled", "pushed aa8e194"):
            self.assertIn(words, one(".sm-done"))
        self.assertIsNone(one(".sm-kept"), "the card adds before the kept states: no Kept from")
        page.js(f"(s => {{ const box = document.createElement('div'); box.id = 'fixingNow'; document.body.append(box);"
                " const toGo = ['Staged', 'Pushing', 'Waits for GitHub', 'Merging', 'Merged'].map(state => ({part: 'pr', state, label: state, who: 'you'}));"
                " stateMap.draw(box, {map: Object.assign({}, s.map, {toGo, now: {part: 'pr', state: 'Fixing', label: 'Fixing',"
                " since: s.map.now.since, words: '', running: true}}), pr: s.pr, view: s.view}); })(mapRows.states['" + name + "']); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#fixingNow .sm-done .sm-name')].map(e => e.textContent)"), ["In review"])
        self.assertEqual(page.js("document.querySelector('#fixingNow .sm-nowname').textContent"), "Fixing", "now, not also done")
        self.assertTrue(page.js("document.querySelector('#fixingNow .sm-line').textContent.startsWith('1 done · now Fixing')"))
        names = lambda more, pr="s.pr": page.js(f"(s => mapRows.rows(mapRows.withCard(Object.assign({{}}, s.map, {json.dumps(more)}), {pr}, s.view), {pr}, s.view)"
                                                f".done.map(row => row.label))(mapRows.states['{name}'])")
        self.assertEqual(names({"partial": False}), [], "a history kept from the opening is whole: the card adds nothing")
        self.assertEqual(names({}, "Object.assign({}, s.pr, {review: {reviewedAt: s.pr.review.reviewedAt, findings: []}})"),
                         ["In review", "Staged, Pushing"], "a clean review: no Fixing, it never happened")
        self.assertEqual(page.errors(), [])

    def test_the_state_map_opens_over_the_page_in_the_what_it_did_frame(self):
        """Item: ""Where it is" opens as a popup over the whole window…": Stages on an opened card at the bottom of the window opens a
        centred sheet in What it did's frame (the same rect), the page under it inert and still; its diagram holds the PR's states
        only and fits its pane without scrolling; Esc and a click beside it close it, the focus back on Stages."""
        page = self.dashboard(width=1440, height=900)
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("later('mapstates').then(() => { window.statesIn = true; }); 0")   # the gallery's fixtures: not in the page itself
        page.wait("window.statesIn")
        page.js("""load = async () => {}; window.real = api.get;
          api.get = (path, params) => path === '/api/map' ? Promise.resolve(mapRows.states['waits for GitHub'].map) : real(path, params);
          const one = state.myPrs[0];
          state.myPrs = [Object.assign({}, one, {ci: null, behindMain: null, current: true, queued: null, background: null,
            startsByItself: false, conflict: null, rebase: null, follows: null,
            past: {session: 's-1', head: 'abc1234', at: '2026-10-07T10:00:00Z', ended: 'session ended: nothing to answer'},
            review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: [{id: 'f1', file: 'a.py',
              line: 1, problem: 'The retry never stops.', fix: 'for attempt in range(3):'}]}})];
          tab = MINE_TAB; renderPrs(); document.body.style.paddingBottom = '2400px';
          window.link = () => document.querySelector('.minecard .mmap');
          link().scrollIntoView({block: 'end'}); 0""")
        self.assertTrue(page.js("!!link()"), "an opened card's steps have Stages")
        rect = lambda sel: page.js(f"(r => [r.x, r.y, r.width, r.height])(document.querySelector('{sel}').getBoundingClientRect())")  # noqa: E731
        page.js("didPanel.sample(); 0")
        did = rect("#didPanel .sheet")
        page.js("didPanel.close(); 0")
        before = page.js("[scrollY, (r => [r.x, r.y, r.width, r.height])(document.querySelector('.minecard').getBoundingClientRect())]")
        page.js("link().click(); 0")
        page.wait("!!document.querySelector('#stateMap.open g.b[data-state]')")
        self.assertEqual(did[2], 864, "What it did keeps its 864 px")
        self.assertEqual(rect("#stateMap .sheet"), [40, 40, 1360, 820], "the window's size less 40 px on every side")
        self.assertEqual(page.js("(s => s.getBoundingClientRect().width - Math.min(s.getAttribute('viewBox').split(' ')[2], s.parentNode.clientWidth - 32))"
                                 "(document.querySelector('#stateMap .smap svg'))"), 0, "the diagram is drawn at its own size, smaller only to fit")
        self.assertTrue(page.js("[$('page').inert, topLayer() === $('stateMap')]") == [True, True], "the page under it is inert")
        self.assertEqual(page.js("[scrollY, (r => [r.x, r.y, r.width, r.height])(document.querySelector('.minecard').getBoundingClientRect())]"),
                         before, "the page does not move while it is open")
        page.js("renderPrs(); 0")                          # a status read draws the cards again
        self.assertEqual(page.js("[scrollY, (r => [r.x, r.y, r.width, r.height])(document.querySelector('.minecard').getBoundingClientRect()),"
                                 " document.querySelector('#stateMap').classList.contains('open')]"), before + [True],
                         "nor after a redraw; it stays open")
        self.assertEqual(page.js("[...document.querySelectorAll('#stateMap g.b[data-state]')].filter(g => !g.dataset.state.startsWith('pr:')).length"),
                         0, "the PR's states only")
        self.assertEqual(page.js("document.querySelectorAll('#stateMap .sm-sfold').length"), 0, "no story's session fold")
        self.assertEqual(page.js("(f => [f.scrollHeight === f.clientHeight, f.scrollWidth === f.clientWidth])(document.querySelector('#stateMap .sm-dframe'))"),
                         [True, True], "the diagram fits its pane: no scrolling")
        self.assertTrue(page.js("(pane => (r => r.top >= pane.top && r.bottom <= pane.bottom && r.left >= pane.left && r.right <= pane.right)"
                                "(document.querySelector('#stateMap g.b.mb-now').getBoundingClientRect()))"
                                "(document.querySelector('#stateMap .sm-dframe').getBoundingClientRect())"), "the now box is in view")
        page.key("Escape", 27)
        self.assertEqual(page.js("[document.querySelector('#stateMap').classList.contains('open'), document.activeElement === link()]"),
                         [False, True], "Esc closes it, the focus on Stages")
        page.js("link().click(); 0")
        page.wait("!!document.querySelector('#stateMap.open g.b[data-state]')")
        page.js("$('stateMap').dispatchEvent(new MouseEvent('click', {bubbles: true})); 0")
        self.assertFalse(page.js("document.querySelector('#stateMap').classList.contains('open')"), "a click beside it closes it")
        self.assertEqual(page.errors(), [])

    def test_the_state_map_buttons_and_title_all_say_stages(self):
        """Item: "The state map's button is called "Stages" everywhere": a My PRs card's button, a My tickets row's button and the
        popup's title and label share one name."""
        page = self.dashboard(width=1440, height=900)
        page.wait("typeof stateMap !== 'undefined' && typeof mineStrip !== 'undefined'")
        self.assertEqual(page.js("(d => (d.innerHTML = mineStrip.html({repo: 'api', number: 7, current: true, calls: [], ci: {state: 'green'},"
                                 " thread: null, reviewDecision: null}, undefined, {map: true}), d.querySelector('.mmap').textContent))"
                                 "(document.createElement('div'))"), "Stages", "the card's button")
        page.js("window.box = document.createElement('div'); htmPreact.render(stateMap.link('API-1'), box); 0")
        self.assertEqual(page.js("box.querySelector('.tkmap').textContent"), "Stages", "the ticket row's button")
        page.js("htmPreact.render(htmPreact.html`<${stateMap.Head} back=${''} onClose=${() => {}}/>`, box); 0")
        self.assertEqual(page.js("box.querySelector('.sm-head b').textContent"), "Stages", "the popup's title")
        self.assertEqual(page.js("(stateMap.reviewLink({repo: 'api', number: 7}).match(/>([^<]*)</) || [])[1]"), "Stages", "a review's button")
        self.assertEqual(page.errors(), [])

    def test_the_state_map_lists_done_now_and_to_go(self):
        """Item: "A My PRs card's steps have a Map link that opens "Where it is"" (specs/state-map.md, mockups/statemap).
        The list: Done (a row per state, a state reached again one row with its count), Now (amber while it waits, blue
        while a session or the app works on it), To go; the line under the head; a dropdown only for several PRs; the
        grey lines for a PR with no ticket, a history kept from a day, and nothing kept."""
        page = self.page("/gallery?only=statemap", "document.querySelectorAll('.gstate').length > 0")
        colour = lambda name: page.js(f"(e => {{ e.style.color = 'var(--{name})'; document.body.append(e); const c = getComputedStyle(e).color;"
                                      " e.remove(); return c; })(document.createElement('i'))")
        amber, blue = colour("amber"), colour("blue")
        one = lambda name, sel, what="textContent": page.js(f"(e => e && e.{what})(document.querySelector('.gstate[data-state=\"{name}\"] {sel}'))")
        count = lambda name, sel: page.js(f"document.querySelectorAll('.gstate[data-state=\"{name}\"] {sel}').length")
        paint = lambda name, sel, prop="backgroundColor": page.js(
            f"getComputedStyle(document.querySelector('.gstate[data-state=\"{name}\"] {sel}')).{prop}")
        self.assertIn("sm-now waits", one("waits for GitHub", ".sm-now", "className"))
        self.assertEqual(paint("waits for GitHub", ".sm-now .sm-dot"), amber, "a wait is amber, never blue")
        self.assertEqual(paint("waits for GitHub", ".sm-h.waits", "color"), amber, "the Now heading too")
        self.assertRegex(one("waits for GitHub", ".sm-line"), r"^\d+ done · now Waits for GitHub: .+ · \d+ to go$")
        self.assertIn("sm-now run", one("a fix session runs", ".sm-now", "className"))
        self.assertEqual(paint("a fix session runs", ".sm-now .sm-dot"), blue, "blue only while something runs on it")
        self.assertEqual(count("In review, 3 rounds", ".sm-done .sm-name"), 3)
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"In review, 3 rounds\"] .sm-done .sm-name')]"
                                 ".filter(e => e.textContent === 'In review').length"), 1, "a state reached again: one row")
        self.assertTrue(one("In review, 3 rounds", ".sm-done .sm-row .sm-words").startswith("3 rounds"))
        self.assertEqual(one("In review, 3 rounds", ".sm-done .sm-row:nth-child(3) .sm-name"), "Staged, Pushing",
                         "two app states in a row are one row")
        self.assertEqual([count("waits for GitHub", ".sm-pick"), count("two PRs", ".sm-pick")], [0, 1], "a dropdown only for several PRs")
        self.assertIn("No PR Watch session", one("no ticket", ".sm"))
        self.assertNotIn("No PR Watch session", one("waits for GitHub", ".sm"))
        self.assertEqual([count("history from Oct 22", ".sm-kept"), count("waits for GitHub", ".sm-kept")], [1, 0])
        self.assertIn("Kept from Oct 22", one("history from Oct 22", ".sm-kept"))
        self.assertIn("Nothing kept yet", one("nothing kept", ".sm"))
        self.assertEqual(one("a subtask", ".sm-sub"), "API-13 · subtask of API-12 · api")
        page.js("document.querySelector('.gstate[data-state=\"waits for GitHub\"] .sm-done .sm-row').click(); 0")
        self.assertIn(" · ", one("waits for GitHub", ".sm-done .sm-why"), "a tap opens its when, by and why under it")
        self.assertEqual(one("waits for GitHub", ".sm-done .sm-row", "getAttribute('aria-expanded')"), "true")
        self.assertEqual(page.js("mineStrip.stages({repo: 'api', number: 195, current: true, review: {reviewedAt: new Date().toISOString(),"
                                 " findings: []}, calls: [], ci: {state: 'green'}, thread: null, reviewDecision: null},"
                                 " {when: () => '17:23', seconds: () => 60, span: () => '1 min'})[3].state"), "waits",
                         "the card's Merge step and the map say it by one function")
        self.assertEqual(page.errors(), [])

    def test_the_group_naming_a_session_pr_watch_started_has_open_terminal(self):
        """Item: "A PR's fix session has Open terminal on its card again, on the line that names it". The group of a
        session PR Watch started has the button on its name line, and pressing it opens that session's window
        (dev); a session of your own gets none."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        page.js("window.opened = []; window.openTerminal = b => opened.push([b.dataset.term, b.dataset.dev]); 0")
        state = "(n => document.querySelector(`.gstate[data-state=\"${n}\"]`))"
        self.assertEqual(page.js(f"{state}('one owner, stuck').querySelectorAll('.mogh button.linkbtn').length"), 1)
        page.js(f"{state}('one owner, stuck').querySelector('.mogh button.linkbtn').click(); 0")
        self.assertEqual(page.js("opened"), [["api#195", "1"]], "the fix session's window, as dev")
        self.assertEqual(page.js(f"{state}('three owners').querySelectorAll('.mogh button.linkbtn').length"), 0,
                         "a session of your own: none")
        self.assertEqual(page.errors(), [])

    def test_the_open_part_lists_every_open_item_grouped_by_its_owner(self):
        """Item: "My PRs' opened card says whose move it is", part 2 (specs/mycard-owners-accepted.png: #195, #194).
        Every open item one row: its mark, its ref, the severity word, "new", its title, where, its own clock when it
        differs from its group's, the caret. Grouped by owner, each group under its name and state with a coloured edge:
        a session stuck red ("told 23:10 · no answer"), on it blue, You amber; red first, then amber (You first), then
        blue. The session told is a menu there only when the sentence is not; its group says how it got the PR and when
        it was told, and the others behind a fold with words. Settled ones are the Settled part's. On a phone, the
        state goes under the title. Since "A My PRs card opens in four calm parts" (specs/mycard-full-accepted.png): no
        ref, the state at the row's end, "Open · N that block" over the groups."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        state = "(n => document.querySelector(`.gstate[data-state=\"${n}\"]`))"
        shown = (f"(f => [...f.querySelectorAll('.mogroup')].map(g => [g.className, g.dataset.group, g.querySelector('.mogh').textContent,"
                 " !!g.querySelector('.mogh .mmwho [data-dd]'), (g.querySelector(':scope > .mofold > summary') || {}).textContent || null,"
                 " [...g.querySelectorAll('.moitem')].map(i => [i.querySelector('.momk').className,"
                 f" i.querySelector('.motext').textContent, i.querySelector('.mostate').textContent])]))({state}")
        self.assertEqual(page.js(f"{shown}('one owner, stuck'))"), [["mogroup red", "s:API-12", "API-12 · told 23:10 · no answer Open terminal", False,
            "2 others on this ticket get nothing", [
                ["momk crit", "AC 3 is not met: an empty limit is still refused.", "limits.ts:25"],
                ["momk crit", "AC 5 partly met: the log lacks its code", "order_handler.py:57"],
                ["momk minor", "The description says nothing of AC 5new", "description"],
                ["momk minor", "“The refusal names the limit” holds only sometimesnew", "stuck 22 min"]]]],
            "#195: one owner, stuck, plain (the sentence holds its menu); the review's own titles, f1 its first sentence"
            " (part 4); a row's own clock in place of where")
        heads = "(n => document.querySelector(`.gstate[data-state=\"${n}\"] .mohead`).textContent)"
        self.assertEqual(page.js(f"['one owner, stuck', 'three owners', 'conflicts'].map({heads})"),
                         ["Open · 4 that block", "Open · 3 that block", "Open · 2 that block"], "the not required check does not block")
        self.assertEqual(page.js(f"{state}('one owner, stuck').querySelector('.mogroup > .mofold .mogfacts').textContent"),
                         "API-7-api and API-9-api are on this ticket too: they are told nothing about this PR.")
        self.assertEqual(page.js(f"(f => [f.querySelector('[data-part=settled] .mosettled > summary').textContent, f.querySelector('.mosettled').open,"
                                 f" [...f.querySelectorAll('.mosettled .moitem.settled .mostate')].map(e => e.textContent)])({state}('one owner, stuck'))"),
                         ["Settled · 2 findings", False, ["fixed", "not relevant"]], "the Settled part counts them, closed; each row says what settled it")
        self.assertEqual(page.js(f"{shown}('three owners'))"), [
            ["mogroup amber", "you", "You", False, None, [["momk check", "build (ubuntu-latest) failed: TierUsageIT", "required"]]],
            ["mogroup blue", "s:API-7", "API-7 · on it 3 min · claimed #194 at 23:10 · told 23:10", True, None, [
                ["momk major", "Assignments that start tomorrow are not counted", "tier_usage.py:41"],
                ["momk comment", "lena: Why not reuse the existing window query?", "usage_query.go:88"]]]],
            "#194: you first, then the session on it, its name the menu as the sentence names nobody; f2's own title, the"
            " check's failing test (part 4)")
        self.assertEqual(page.js(f"{shown}('conflicts'))"), [["mogroup amber", "you", "You", False, None, [
            ["momk major", "The timeout is not passed on.", "client.go:12"],
            ["momk conflict", "Conflicts with main", "2 files"]]]], "nobody told: every item yours, but a check not required (a row of its own)")
        page.js("""window.view = {when: () => '23:10', seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => '3 min', local: true};
          window.ago = m => new Date(Date.now() - m * 60000).toISOString(); 0""")
        groups = page.js("""mineOwners.groups({repo: 'api', number: 9, current: true, review: {findings: ['f1', 'f2', 'f3', 'f4', 'f5', 'f6']
            .map(id => ({id, problem: id + '.'}))}, settle: {findings: {f3: {kind: 'call', text: 'your call'}}},
            thread: {owners: {f1: {kind: 'on it', who: 'API-7', since: ago(3)}, f2: {kind: 'stuck', who: 'API-12', since: ago(30)},
              f4: {kind: 'not mine', who: 'API-9', at: ago(5)}, f5: {kind: 'review stuck', since: ago(21)}, f6: {kind: 'waits'}}}}, view)
            .map(g => [g.key, g.who, g.tone, g.facts, g.items.map(i => i.id)])""")
        self.assertEqual(groups, [["s:API-12", "API-12", "red", ["told 23:10 · no answer"], ["f2"]],
                                  ["review", "The review", "red", ["asked 23:10 · no answer"], ["f5"]],
                                  ["you", "You", "amber", [], ["f3"]],
                                  ["s:API-9", "API-9", "amber", ["says not mine, 23:10"], ["f4"]],
                                  ["nobody", "No session", "amber", ["waits for a session"], ["f6"]],
                                  ["s:API-7", "API-7", "blue", ["on it 3 min"], ["f1"]]],
                         "red first, then amber with You first, then blue; your call is yours whoever else had it")
        row = f"{state}('three owners').querySelector('.moitem')"
        page.js(f"{row}.querySelector('.motext').click(); 0")
        self.assertEqual(page.js(f"(i => [i.querySelector('.mobody').hidden, i.querySelector('.moopen').getAttribute('aria-expanded'),"
                                 f" i.querySelector('.moopen > .fcaret').className])({row})"), [False, "true", "fcaret on"],
                         "a click on the row opens it under itself; the caret turns down")
        redraw = "(d => (d.innerHTML = mineGroups.open(parts.mineopen.states['three owners'], {view, bodies: {}}), d.querySelector('.moitem .mobody').hidden))(document.createElement('div'))"
        self.assertFalse(page.js(redraw), "opened, it stays open through a redraw")
        page.js(f"{row}.querySelector('.moopen').click(); 0")
        self.assertEqual(page.js(f"[{row}.querySelector('.mobody').hidden, {redraw}]"), [True, True], "its caret folds it again, and it stays folded")
        call = page.js("""(d => (d.innerHTML = mineGroups.open({repo: 'api', number: 7, current: true, thread: null, review: {findings: [{id: 'f1',
            severity: 'minor', problem: 'A.'}]}, settle: {findings: {f1: {kind: 'call', text: 'your call'}}}}, {view, bodies: {finding: () => '<i>all of it</i>'}}),
            [d.querySelector('.mogroup').dataset.group, d.querySelector('.mobody').hidden, d.querySelector('.mobody').innerHTML]))(document.createElement('div'))""")
        self.assertEqual(call, ["you", False, "<i>all of it</i>"], "one that waits for your call starts open, under You, to all of it")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.js(f"{state}('one owner, stuck').style.width = '360px'; 0")
        self.assertEqual(page.js(f"(f => [...f.querySelectorAll('.morow > *')].filter(e => e.getBoundingClientRect().right"
                                 f" > f.getBoundingClientRect().right + 0.5).map(e => e.className))({state}('one owner, stuck'))"), [],
                         "a phone: nothing runs past the card")
        self.assertTrue(page.js(f"(r => r.querySelector('.mostate').getBoundingClientRect().top >= r.querySelector('.motext')"
                                f".getBoundingClientRect().bottom - 0.5)({state}('one owner, stuck').querySelector('.morow'))"),
                        "a phone: the state goes under the title")
        self.assertEqual(page.errors(), [])

    def test_a_handed_change_on_a_pr_no_session_was_ever_told_about_is_nobodys_yet(self):
        """Bug: "My PRs said the dashboard server stopped" (2026-10-20, #110): a handed change open on a PR with no
        session told (thread.tell null) made the owner groups throw, and the page's load took that for a lost server."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        page.js("window.view = {when: () => '23:10', seconds: () => 60, span: () => '1 min', local: true}; 0")
        groups = page.js("""mineOwners.groups({repo: 'api', number: 110, current: true, thread: {tell: null, owners: {}},
            handed: [{id: 'h1', what: 'Move #110 onto #109.'}]}, view).map(g => [g.key, g.who, g.tone, g.items.map(i => i.id)])""")
        self.assertEqual(groups, [["nobody", "No session", "amber", ["h1"]]])

    def test_a_pr_with_no_fix_session_says_so_and_offers_to_start_one(self):
        """Bug: "doesn't look like it's working, or is it hidden under the hood" (2026-10-27, #121): its fix session
        ended with a comment waiting; the Fix step read "0 of 1 · yours", the row named "You", and nothing offered a
        session. Now the step says "1 comment waits · no session" (amber), the row names "No session", and one
        "Start a fix session" button starts the Auto-fix session (a menu of the other sessions beside it)."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js("""window.view = {when: () => '10:40', seconds: x => 60, span: () => '1 min', local: true};
          window.thread = {id: 'T1', label: 'c1', by: 'roman', name: 'Roman', path: 'a.py', line: 3, answered: false, mark: null,
            comments: [{id: 1, by: 'roman', text: 'Why?'}]};
          window.mk = (state, more) => Object.assign({repo: 'api', number: 121, current: true, calls: [], ci: {state: 'green'},
            reviewDecision: null, review: {reviewedAt: new Date().toISOString(), findings: []}, fromReviewers: {threads: [thread], changesRequested: []},
            thread: {owners: {}, tell: {state, number: 121, ticket: 'API-1', name: null, ended: {name: 'API-1-api'}, menu: [], also: []}}}, more); 0""")
        for state in ("ended", "none"):
            self.assertEqual(page.js(f"(s => [s.state, s.fact])(mineStrip.stages(mk('{state}'), view)[1])"),
                             ["waits", "0 of 1 · 1 comment waits · no session"], f"{state}: amber, and it says why nothing moves")
            self.assertEqual(page.js(f"mineOwners.groups(mk('{state}'), view).map(g => [g.key, g.who])"), [["nobody", "No session"]],
                             f"{state}: the row is nobody's, not \"You\"")
        self.assertEqual(page.js("(s => [s.state, s.fact])(mineStrip.stages(mk('ended', {review: {reviewedAt: new Date().toISOString(),"
                                 " findings: [{id: 'f1', mark: 'fixed locally'}, {id: 'f2'}]}}), view)[1])"),
                         ["waits", "1 of 3 · staged fix waits · no session"], "a staged fix: said first")
        self.assertEqual(page.js("(s => s[1].fact)(mineStrip.stages(mk('telling', {thread: {owners: {}, tell: {state: 'telling', number: 121,"
                                 " name: 'API-1-api', also: [], menu: []}}}), view))"), "0 of 1 · with API-1",
                         "a session takes it: the step reads as before")
        page.js("""window.asked = []; window.act = (name, el, body) => asked.push(body);
          document.body.insertAdjacentHTML('beforeend', '<div id=nos>' + mineMove.under(mk('ended'), view) + '</div>');
          ownerUi.bind(document, [mk('ended')]); 0""")
        self.assertEqual(page.js("[...document.querySelectorAll('#nos [data-owner-do=start]')].map(b => b.textContent)"), ["Start a fix session"])
        page.js("document.querySelector('#nos [data-owner-do=start]').click(); 0")
        self.assertEqual(page.js("asked"), [{"repo": "api", "pr": 121, "do": "start"}], "the button starts the Auto-fix session")
        self.assertEqual(page.js("mineMove.under(mk('telling', {thread: {owners: {}, tell: {state: 'telling', name: 'API-1-api', menu: []}}}), view)"
                                 ".includes('Start a fix session')"), False)
        self.assertEqual(page.errors(), [])

    def test_a_conflict_pr_watch_moves_is_in_its_own_group_and_its_line_says_so(self):
        """Bug: #110 sat in conflict after #109 merged (2026-10-21): the card put the conflict under "You" for the 5 min
        PR Watch's own move took. The ready row names the owner; the group and the line follow it."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        page.js("window.view = {when: () => '08:20', seconds: () => 60, span: () => '1 min', local: true};"
                " window.stacked = who => ({repo: 'api', number: 110, current: true, thread: {tell: null, owners: {}},"
                " behindMain: {branch: 'feature/x', conflicts: true}, ready: {ready: false, missing: [{point: 6, kind: 'conflict', owner: who}]}}); 0")
        groups = lambda who: page.js(f"mineOwners.groups(stacked('{who}'), view).map(g => [g.key, g.who, g.items.map(i => i.id)])")  # noqa: E731
        self.assertEqual(groups("PR Watch"), [["prwatch", "PR Watch", ["conflict"]]])
        self.assertEqual(groups("you"), [["you", "You", ["conflict"]]])
        self.assertEqual(page.js("mineSay.sentence(stacked('PR Watch'), {kind: 'behind'})"),
                         "PR Watch moves it onto main after the PR below merged.")
        self.assertEqual(page.errors(), [])

    def test_a_card_with_two_not_required_failing_checks_shows_them_under_nothing_that_blocks(self):
        """Item: "A My PRs card opens in four calm parts" (specs/mycard-full-accepted.png). The Open part opens with
        "Open · nothing that blocks" and a failing check that is not required is a row of its own: a grey cross, never
        red or amber, "not required" at its end. No "N not required" fold."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        got = page.js("""(d => { document.body.append(d);
            const view = {when: () => '12:00', seconds: () => 60, span: () => '1 min', local: true};
            d.innerHTML = '<div class="mpart"><div class="mpbody">' + mineGroups.open({repo: 'api', number: 107, current: true, thread: null,
              ci: {state: 'red', passed: 3, failing: [{name: 'labeler', required: false}, {name: 'trivy', required: false}]},
              review: {findings: []}}, {view, bodies: {}}) + '</div></div>';
            const colour = v => { const e = document.createElement('i'); e.style.color = 'var(--' + v + ')'; document.body.append(e);
              const c = getComputedStyle(e).color; e.remove(); return c; };
            const marks = [...d.querySelectorAll('.moitem .momk')], image = getComputedStyle(marks[0]).backgroundImage;
            return [d.querySelector('.mohead').textContent, marks.map(m => m.className), [...d.querySelectorAll('.moitem .mostate')]
                .map(e => e.textContent), image.includes(colour('muted')), image.includes(colour('red')) || image.includes(colour('amber')),
              d.querySelectorAll('details').length]; })(document.createElement('div'))""")
        self.assertEqual(got, ["Open · nothing that blocks", ["momk check-soft"] * 2, ["not required"] * 2, True, False, 0])
        self.assertEqual(page.errors(), [])

    def test_a_pr_with_only_others_left_to_act_says_ready_for_review_not_not_ready(self):
        """Item: "A PR with only others left to act says "Ready for review", not "Not ready"". An approval alone, and
        an approval with checks running, say "Ready for review" (blue); any row of yours or PR Watch's stays "Not ready"."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        got = page.js("""(() => {
            const pr = (approval, missing) => ({repo: 'api', number: 7, current: true, thread: null, ci: {state: 'green', passed: 1},
              review: {findings: []}, ready: {ready: false, approval, missing}});
            const run = {point: 6, kind: 'running', say: 'lint running \u00b7 GitHub', owner: 'GitHub'};
            const find = {point: 1, kind: 'gap', say: 'Not reviewed \u00b7 you', owner: 'you'};
            const view = {when: () => '12:00', seconds: () => 60, span: () => '1 min', local: true};
            const line = p => { const d = document.createElement('div'); d.innerHTML = readyFold.closed(p, view);
              return [d.textContent, d.querySelector('.rfreview') ? 'review' : d.querySelector('.rfno') ? 'not' : '']; };
            return [line(pr(false, [])), line(pr(false, [run])), line(pr(false, [find])), line(pr(true, []))]; })()""")
        self.assertEqual(got, [
            ["Ready for review \u00b7 waits for a teammate's approval", "review"],
            ["Ready for review \u00b7 waits for checks and a teammate's approval", "review"],
            ["Not ready \u00b7 2 left before merge", "not"],
            ["Ready to merge \u00b7 all clear", ""]])
        self.assertEqual(page.errors(), [])

    def test_the_steps_line_is_green_between_done_steps(self):
        """Item: "A My PRs card opens in four calm parts". The strip joins its steps by a line: solid green after a
        done step, dashed after one that is not. Push says which commit it pushed: "pushed 4a1b2c3"."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        got = page.js("""(d => { document.body.append(d);
            const view = {when: () => '17:23', seconds: () => 60, span: () => '1 min', local: true};
            const pr = more => Object.assign({repo: 'api', number: 1, head: '4a1b2c3d9e', current: true, calls: [], ci: {state: 'green'}, thread: null,
              reviewDecision: 'APPROVED', review: {reviewedAt: new Date().toISOString(), findings: [{id: 'f1', mark: 'fixed'}]}}, more);
            const colour = (() => { const e = document.createElement('i'); e.style.color = 'var(--green)'; document.body.append(e);
              const c = getComputedStyle(e).color; e.remove(); return c; })();
            const lines = p => { d.innerHTML = mineStrip.html(p, view);
              return [...d.querySelectorAll('.mstage')].map(s => (b => b.backgroundImage === 'none' ? b.backgroundColor : 'dashed')(getComputedStyle(s, '::before'))); };
            const done = lines(pr()), pushed = d.querySelectorAll('.mfact')[2].textContent;
            const stuck = lines(pr({review: {reviewedAt: new Date().toISOString(), findings: [{id: 'f1', mark: ''}]}}));
            return [done.slice(1).map(c => c === colour), pushed, stuck.slice(1).map(c => c === colour ? 'green' : c)]; })(document.createElement('div'))""")
        self.assertEqual(got, [[True, True, True], "pushed 4a1b2c3", ["green", "dashed", "dashed"]])
        self.assertEqual(page.errors(), [])

    ACTIVE = """window.at = new Date(Date.now() - 3600000).toISOString();
        (window.draw = (more, view) => { const box = document.querySelector('.gstate .mstrip').parentElement;
          window.view = view || {when: () => '17:23', seconds: x => (Date.now() - Date.parse(x)) / 1000,
            span: s => Math.round(s / 60) + ' min', local: true};
          const found = {reviewedAt: at, findings: [{id: 'f1', mark: 'done'}, {id: 'f2', mark: ''}]};
          box.innerHTML = mineStrip.html(Object.assign({repo: 'api', number: 195, current: true, review: found, calls: [],
            ci: {state: 'green'}, thread: null, reviewDecision: null}, more), window.view);
          return window.d = box.querySelector('.mstrip'); }); 0"""
    ON_IT = ("thread: {owners: {f2: {kind: 'on it', since: new Date(Date.now() - 120000).toISOString()}}}, "
             "live: [{fix: true, busy: %s, now: 'running tests', nowSince: new Date(Date.now() - 120000).toISOString()}]")

    def test_a_busy_fix_session_s_step_breathes_and_its_line_drifts(self):
        """Item: "A My PRs card shows its fix session at work" (mockups/active-step, B). The step whose session works
        gets the class active: its dot breathes (a ring out every 1.6 s) and the line to the next step drifts; under its
        fact one line says what the session does. The test browser's reduced motion stops every animation: the rules
        are read from the style sheets."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({" + self.ON_IT % "true" + "}); 0")
        self.assertEqual(page.js("[...d.children].map(s => s.className)"),
                         ["mstage done", "mstage run active", "mstage wait", "mstage wait"])
        self.assertEqual(page.js("d.querySelector('.mdoing').textContent"), "running tests \u00b7 2 min")
        self.assertIn("running tests \u00b7 2 min", page.js("d.children[1].getAttribute('aria-label')"))
        rules = page.js("""(() => {
          const flat = list => [...list].flatMap(r => r.cssRules ? [r, ...flat(r.cssRules)] : [r]);
          const all = [...document.styleSheets].flatMap(s => { try { return flat(s.cssRules); } catch (e) { return []; } });
          const of = text => (all.find(r => r.selectorText === text) || {style: {}}).style;
          const ring = of('.mstage.active .mdot::after'), drift = of('.mdrift::before');
          return [[ring.animationName, ring.animationDuration, ring.animationIterationCount],
                  [drift.animationName, drift.animationDuration, drift.animationIterationCount, drift.animationTimingFunction],
                  all.some(r => r.type === CSSRule.KEYFRAMES_RULE && r.name === 'mbreathe'),
                  all.some(r => r.type === CSSRule.KEYFRAMES_RULE && r.name === 'mdrift')]; })()""")
        self.assertEqual(rules, [["mbreathe", "1.6s", "infinite"], ["mdrift", "1.1s", "infinite", "linear"], True, True])
        self.assertEqual(page.errors(), [])

    def test_reduce_animations_stills_all_and_the_sweep_and_drift_move_by_transform(self):
        """Item: "A Reduce animations switch, and the two costly animations drawn cheaply". The sweep and the drift
        animated background-position, which repaints on every frame (70-80 ms a second each); now a moving
        pseudo-element changes only transform, and <html data-motion="reduce"> stops every animation. The test browser
        asks for reduced motion, so the test sets the attribute itself."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({" + self.ON_IT % "true" + "}); 0")
        page.js("window.box = document.body.appendChild(document.createElement('div')); box.className = 'lockbox ok';"
                " box.innerHTML = reviewRail.html(null, {detail: 'review \u00b7 reading the code'});"
                " document.documentElement.dataset.motion = 'full'; 0")
        page.wait("document.getAnimations().length > 0")
        names = page.js("[...new Set(document.getAnimations({subtree: true}).map(a => a.animationName))].sort()")
        self.assertEqual(names, ["mbreathe", "mdrift", "stepsweep", "stepsweep-words"])
        moved = page.js("""document.getAnimations().filter(a => /^(stepsweep|mdrift)/.test(a.animationName)).map(a =>
          [a.animationName, [...new Set(a.effect.getKeyframes().flatMap(k => Object.keys(k)
            .filter(p => !['offset', 'easing', 'composite', 'computedOffset'].includes(p))))].sort().join()])""")
        for name, properties in moved:
            self.assertEqual(properties, "transform", f"{name} changes only transform: the GPU draws it, nothing repaints")
        self.assertEqual(page.js("box.querySelector('.bigstep').textContent"), "Reading the code",
                         "the words once: the sweep's copy is an attribute")
        page.js("window.spin = box.appendChild(document.createElement('span')); spin.className = 'spin'; 0")
        self.assertEqual(page.js("getComputedStyle(spin).animationName"), "spin")
        page.js("document.documentElement.dataset.motion = 'reduce'; 0")
        self.assertEqual(page.js("document.getAnimations({subtree: true}).length"), 0, "nothing moves")
        self.assertEqual(page.js("getComputedStyle(spin).animationName"), "none", "a spinner is still")
        self.assertEqual(page.js("getComputedStyle(box.querySelector('.sweep')).display"), "none")
        self.assertEqual(page.errors(), [])

    def test_a_step_that_waits_on_a_person_is_a_still_hollow_dot(self):
        """Item: "A My PRs card shows its fix session at work". A teammate's approval (or changes asked) is a still
        hollow dot in amber, its fact in the text colour: no active class, no ring, no drift."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({review: {reviewedAt: at, findings: []}, head: '4a1b2c3d9e'}); 0")
        self.assertEqual(page.js("[...d.children].map(s => s.className)"),
                         ["mstage done", "mstage done", "mstage done", "mstage waits waiting"])
        panel = page.js("""(() => { const probe = document.body.appendChild(document.createElement('i'));
          probe.style.background = 'var(--panel)'; const c = getComputedStyle(probe).backgroundColor; probe.remove(); return c; })()""")
        self.assertEqual(page.js("getComputedStyle(d.children[3].querySelector('.mdot')).backgroundColor"), panel)
        self.assertIn("inset", page.js("getComputedStyle(d.children[3].querySelector('.mdot')).boxShadow"))
        page.js("draw({review: {reviewedAt: at, findings: []}, reviewDecision: 'CHANGES_REQUESTED'}); 0")
        self.assertEqual(page.js("d.children[3].className"), "mstage waits waiting", "changes asked waits on a person too")
        page.js("draw({review: {reviewedAt: at, findings: []}, ci: {state: 'running'}}); 0")
        self.assertEqual(page.js("d.children[3].className"), "mstage waits", "running checks are no person")
        self.assertEqual(page.errors(), [])

    def test_an_idle_session_s_step_is_still(self):
        """Item: "A My PRs card shows its fix session at work". A session that is idle (Claude Code says so, no run
        going) leaves its step still and the line under it as it was: no active class, no words of what it does."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({" + self.ON_IT % "false" + "}); 0")
        self.assertEqual(page.js("d.children[1].className"), "mstage run")
        self.assertEqual(page.js("d.querySelectorAll('.mdoing').length"), 0)
        page.js("draw({" + self.ON_IT % "true" + ", review: {reviewedAt: at, findings: [{id: 'f2', mark: ''}]}}); 0")
        self.assertEqual(page.js("d.children[1].className"), "mstage run active")
        page.js("draw({live: [{fix: true, busy: true, doing: 'tests are red', now: '', nowSince: ''}], " + self.ON_IT.split("live")[0] + "}); 0")
        self.assertEqual(page.js("d.querySelector('.mdoing').textContent"), "tests are red", "no call: the session's own line")
        self.assertEqual(page.errors(), [])

    def test_the_on_it_clock_ticks_without_a_redraw(self):
        """Item: "A My PRs card shows its fix session at work". "on it 6 s" on the step's fact, on the sub-line and on
        the Open part's rows goes up each second: one function of the page's 1 s loop writes the text of each
        [data-tick] and never draws the card again."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({" + self.ON_IT % "true" + "}, {when: () => '17:23', seconds: () => 6, span: s => s + ' s', local: true}); 0")
        got = page.js("""(() => { const fix = d.children[1], node = fix.querySelector('.mfact'), before = fix.innerHTML.replace(/\\d+ s/g, '#');
          const first = [...d.querySelectorAll('[data-tick]')].map(e => e.textContent);
          ownerUi.tick(d, {seconds: () => 7, span: s => s + ' s'});
          return [first, [...d.querySelectorAll('[data-tick]')].map(e => e.textContent), node === fix.querySelector('.mfact'),
                  fix.innerHTML.replace(/\\d+ s/g, '#') === before, fix.querySelector('.mfact').textContent]; })()""")
        self.assertEqual(got, [["6 s", "6 s"], ["7 s", "7 s"], True, True, "1 of 2 \u00b7 on it 7 s"])
        line = page.js("""(() => { const d = document.createElement('div'); document.body.append(d);
          const v = {when: () => '15:12', seconds: () => 6, span: s => s + ' s', local: true};
          d.innerHTML = ownerUi.html({repo: 'a', number: 1, thread: {owners: {f1: {kind: 'on it', who: 'API-12', since: new Date().toISOString()}}}}, 'f1', v);
          const node = d.firstChild; ownerUi.tick(d, {seconds: () => 8, span: s => s + ' s'});
          return [node === d.firstChild, d.textContent]; })()""")
        self.assertEqual(line, [True, "API-12 is on it \u00b7 8 s"])
        self.assertEqual(page.js("ownerUi.ticking('API-12 \u00b7 on it 3 min \u00b7 told 13:16', 'S')"),
                         "API-12 \u00b7 on it <span data-tick=\"S\">3 min</span> \u00b7 told 13:16",
                         "the Open part's group head and rows wrap their time the same way")
        with open(os.path.join(REPO, "dashboard", "index.html"), encoding="utf-8") as source:
            self.assertIn("ownerUi.tick();", source.read(), "the page's 1 s loop ticks them")
        self.assertEqual(page.errors(), [])

    def test_under_reduced_motion_the_active_dot_is_still_and_its_clock_ticks(self):
        """Item: "A My PRs card shows its fix session at work". The test browser asks for reduced motion: the active
        step's ring and the line's drift have no animation (common.css stops ::before and ::after too), the ring is
        hidden, and the clock still ticks. Reduce animations is the page's data-motion, set from macOS's Reduce motion."""
        page = self.page("/gallery?only=minestrip", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.ACTIVE)
        page.js("draw({" + self.ON_IT % "true" + "}); 0")
        self.assertEqual(page.js("document.documentElement.dataset.motion"), "reduce")
        self.assertEqual(page.js("d.getAnimations({subtree: true}).length"), 0, "nothing moves, ::before and ::after included")
        self.assertEqual(page.js("[getComputedStyle(d.children[1].querySelector('.mdot'), '::after').opacity,"
                                 " getComputedStyle(d.children[2].querySelector('.mdrift'), '::before').animationName]"), ["0", "none"])
        page.js("ownerUi.tick(d, {seconds: () => 300, span: s => s + ' s'}); 0")
        self.assertEqual(page.js("d.querySelector('.mdoing').textContent"), "running tests \u00b7 300 s")
        self.assertEqual(page.errors(), [])

    def test_settled_is_closed_with_its_counts_and_opens_to_three_headings(self):
        """Item: "A My PRs card opens in four calm parts". Every finding, comment and change that is settled is in one
        closed fold, "Settled · 1 finding, 2 comments, 1 change"; opened, a heading per kind and a row each: a green
        tick and, at its end, what settled it."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        got = page.js("""(d => { document.body.append(d);
            const view = {when: () => '12:00', seconds: () => 60, span: () => '1 min', local: true};
            const t = (id, resolved) => ({id, label: 'c' + id, path: 'src/a.go', line: 3, by: 'lena', url: '#', resolved, kind: 'line',
              comments: [{by: 'lena', text: 'Why?', at: new Date().toISOString()}]});
            const pr = {repo: 'api', number: 5, current: true, thread: null, ci: {state: 'green', passed: 1, failing: []},
              review: {findings: [{id: 'f1', severity: 'major', problem: 'A.', file: 'src/a.go', line: 1, mark: 'fixed'}]},
              fromReviewers: {threads: [t('1', true), t('2', true)], changesRequested: []},
              handed: [{id: 'h1', what: 'Rename it', by: 'API-10-api', at: new Date().toISOString(), done: {did: 'renamed', at: new Date().toISOString()}}]};
            d.innerHTML = '<div class="mpart wide" data-part="settled"><div class="mpbody">' + mineGroups.settled(pr, {view, bodies: {}}) + '</div></div>';
            const fold = d.querySelector('details');
            const closed = [fold.open, fold.querySelector('summary').textContent];
            fold.open = true;
            return [closed, [...d.querySelectorAll('.mosec')].map(e => e.textContent), [...d.querySelectorAll('.moitem .mostate')].map(e => e.textContent),
              [...d.querySelectorAll('.moitem .momk')].map(e => e.className)]; })(document.createElement('div'))""")
        self.assertEqual(got, [[False, "Settled · 1 finding, 2 comments, 1 change"], ["Finding", "Comments", "Change handed to the session"],
                               ["fixed", "resolved", "resolved", "done"], ["momk ok"] * 4])
        self.assertEqual(page.errors(), [])

    def test_a_fixed_finding_opens_to_four_labels_with_the_settle_line_green(self):
        """Item: "A My PRs card opens in four calm parts". A settled finding opens to what it found, how it was
        settled (green when fixed), where, and its replies behind a fold; Copy as prompt stays."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        got = page.js("""(d => { document.body.append(d); window.ICON = window.ICON || {robot: ''};
            const colour = (() => { const e = document.createElement('i'); e.style.color = 'var(--green)'; document.body.append(e);
              const c = getComputedStyle(e).color; e.remove(); return c; })();
            const view = {when: () => '12:00', seconds: () => 60, span: () => '1 min', local: true};
            const pr = {repo: 'api', number: 5, url: '#', current: true, ci: {state: 'green', passed: 1, failing: []},
              review: {head: 'abc1234', findings: [{id: 'f1', severity: 'major', problem: 'The retry never stops.', file: 'src/retry.go', line: 9, mark: 'fixed'}]},
              settle: {findings: {f1: {kind: 'fixed', text: 'fixed in 4a1b2c3, a limit of 3 tries'}}},
              thread: {threads: {f1: [{who: 'API-12', at: new Date().toISOString(), parts: [{kind: 'text', text: 'fixed'}]}]}}};
            d.innerHTML = '<div class="mpart wide"><div class="mpbody">' + mineGroups.settled(pr, {view}) + '</div></div>';
            mineGroups.bind(d); d.querySelector('details').open = true;
            d.querySelector('.moopen').click();
            const body = d.querySelector('.fsettled');
            return [[...body.querySelectorAll('.flab')].map(e => e.textContent), body.querySelector('.fhow').textContent,
              getComputedStyle(body.querySelector('.fhow')).color === colour, body.querySelector('details.ffold summary').textContent,
              !!body.querySelector('[data-copy-id]')]; })(document.createElement('div'))""")
        self.assertEqual(got, [["What it found", "How it was settled", "Where"], "fixed in 4a1b2c3, a limit of 3 tries", True, "1 reply", True])
        self.assertEqual(page.errors(), [])

    def test_you_lists_only_what_is_yours_checks_not_required_fold_and_an_unsent_item_stays_with_its_session(self):
        """Item: "A My PRs card's "You" lists only what is yours". A failing check that is not required is a plain row
        under the groups ("not required"), never under You; a handed change whose send failed stays under its session,
        its line saying when PR Watch sends again; with nothing left for You, the heading is gone."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        page.js("""window.view = {when: at => '12:00', seconds: at => 60, span: () => '1 min', local: true}; 0""")
        shown = page.js("""(d => (d.innerHTML = mineGroups.open({repo: 'api', number: 107, current: true,
            ci: {state: 'red', passed: 3, failing: [{name: 'labeler', required: false}, {name: 'trivy', required: false}]},
            review: {findings: []}, handed: [{id: 'h1', what: 'Drop the timer', why: '', by: 'API-10-api', at: '2026-10-19T10:00:00Z', done: null}],
            thread: {owners: {}, tell: {state: 'telling', number: 107, ticket: 'API-14', name: 'API-14-api', session: 's1', also: [],
              told: {at: '2026-10-19T10:00:00Z', status: 'failed', notice: 'timed out', retryAt: '2026-10-19T12:40:00Z'}}}},
            {view: {when: at => at.slice(11, 16), seconds: () => 60, span: () => '1 min', local: true}, bodies: {}}),
            [[...d.querySelectorAll('.mogroup')].map(g => [g.dataset.group, g.querySelector('.mogh').textContent,
               [...g.querySelectorAll('.moitem')].map(e => e.dataset.moitem.split(' ').pop())]),
             d.querySelector('.mohead').textContent, d.querySelectorAll('details').length,
             [...d.children].filter(e => e.classList.contains('moitem')).map(i => [i.querySelector('.momk').className, i.querySelector('.mostate').textContent])]))(document.createElement('div'))""")
        self.assertEqual(shown, [[["s:API-14", "API-14 · not sent: timed out · PR Watch sends again at 12:40 · picked by PR Watch", ["h1"]]],
                                 "Open · 1 that blocks", 0, [["momk check-soft", "not required"]] * 2])
        self.assertEqual(page.errors(), [])

    def test_the_gallery_shows_each_part_of_an_opened_card_in_the_spec_s_five_states(self):
        """Item: "My PRs' opened card says whose move it is", part 5 (specs/mycard-owners.md). The sentence, the strip
        and the Open part each show the spec's five states first, by the same names and in its order: one owner stuck
        (#195), three owners (#194), a review running, clean and approved, conflicts."""
        five = ["one owner, stuck", "three owners", "a review running", "clean and approved", "conflicts"]
        page = self.page("/gallery", "document.querySelectorAll('.gstate').length > 0")
        states = "(part => [...document.querySelectorAll(`section[data-part=\"${part}\"] .gstate`)].map(f => f.dataset.state))"
        for part in ("minemove", "minestrip", "mineopen"):
            with self.subTest(part=part):
                self.assertEqual(page.js(f"{states}('{part}').slice(0, 5)"), five)
        state = "((part, name) => document.querySelector(`section[data-part=\"${part}\"] .gstate[data-state=\"${name}\"]`))"
        self.assertEqual([page.js(f"{state}('minemove', '{name}').querySelector('.mmsay').textContent") for name in five[2:]],
                         ["The private review runs.", "Approved, nothing open.", "In conflict with main."], "nobody's move: the state's words")
        rows = f"(name => [...{state}('mineopen', name).querySelectorAll('.mogroup .moitem')].map(e => e.dataset.moitem.split(' ').pop()))"
        self.assertEqual(page.js(f"{rows}('a review running')"), ["c14702"], "while a review runs its findings wait; a comment stays")
        self.assertEqual(page.js(f"[{rows}('clean and approved'), {state}('mineopen', 'clean and approved')"
                                 f".querySelector('[data-part=settled] .mosettled > summary').textContent]"),
                         [[], "Settled · 2 findings"], "nothing open: the Settled part alone")
        self.assertEqual(page.errors(), [])

    def test_a_row_s_title_is_the_review_s_else_its_first_sentence_on_one_cut_line(self):
        """Item: "My PRs' opened card says whose move it is", part 4. A finding's row shows the title pr-review wrote; one
        with none (an older one) its problem's first sentence, on up to two lines, never cut with "…". A comment: its
        first line. A check: its name and the failing test its pass named, else its name alone."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        long = ("An empty limit is refused, though the ticket says it means no cap and the form sends it empty on purpose, "
                "so the whole order is turned down for a value nobody typed. Set it in the form.")
        titles = page.js(f"""mineItems.open({{repo: 'api', number: 9, current: true, review: {{findings: [
            {{id: 'f1', severity: 'critical', problem: 'AC 3 is not met. More.', title: 'AC 3 not met: empty cap still refused'}},
            {{id: 'f2', severity: 'minor', problem: {json.dumps(long)}}}]}},
            ci: {{state: 'red', failing: [{{name: 'build', required: true, found: {{verdict: 'v', details: 'd', failingTest: 'TierUsageIT'}}}},
              {{name: 'lint', required: false}}]}}}}).map(i => i.title)""")
        first = long.split(". ")[0] + "."
        self.assertEqual(titles, ["AC 3 not met: empty cap still refused", first, "build failed: TierUsageIT", "lint failed"],
                         "its own title; else its first sentence; a check's failing test when its pass named one")
        frame = page.js("""(d => { d.style.width = '760px'; document.body.append(d);
            parts.mineopen.draw(d, {repo: 'api', number: 9, current: true, thread: null, review: {findings: [{id: 'f2', severity: 'minor',
              problem: %s, file: 'src/Limits.java', line: 25}]}});
            const r = d.querySelector('.morow'), t = r.querySelector('.motitle'), s = getComputedStyle(t), top = e => e.getBoundingClientRect().top;
            return [t.textContent, t.textContent.includes('…'), s.textOverflow, s.whiteSpace, t.scrollWidth <= t.clientWidth + 0.5,
                    Math.round(t.getBoundingClientRect().height / parseFloat(s.lineHeight)),
                    !r.querySelector('.mosev'),   // the severity is the mark's, not a word
                    ['.mostate', '.moopen'].map(c => Math.abs(top(r.querySelector(c)) - top(t)) < 2)]; })(document.createElement('div'))"""
                        % json.dumps(long))
        self.assertEqual(frame, [first, False, "ellipsis", "nowrap", False, 1, True, [True, True]],
                         "the whole first sentence in the text, cut by the row to one line with an ellipsis; the rest beside it")
        self.assertEqual(page.errors(), [])

    def test_an_opened_comment_shows_its_text_once(self):
        """Item: "An open item on a My PRs card shows its text once". Closed, a teammate's long comment is one cut line;
        opened, its full text is in the item's body once and the closed row never holds it twice."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        text = "Why not reuse the existing window query here? " * 8
        got = page.js("""(d => { d.style.width = '760px'; document.body.append(d);
            const view = {when: () => '10:00', seconds: () => 5, span: () => '5 s', local: true};
            const t = {id: 'PRRT_9', label: 'c9', path: 'src/usage_query.go', line: 88, by: 'lena', url: '#',
              comments: [{by: 'lena', text: %s, at: new Date().toISOString()}]};
            d.innerHTML = mineGroups.open({repo: 'api', number: 9, current: true, thread: null, review: {findings: []},
              fromReviewers: {threads: [t], changesRequested: []}},
              {view, bodies: {comment: (pr, i, v) => teamUi.one(pr, i.item, v.when, '', v)}});
            const item = d.querySelector('.moitem'), title = item.querySelector('.motitle'), body = item.querySelector('.mobody');
            item.querySelector('.moopen').click();
            const count = el => el.textContent.split(%s.trim()).length - 1;
            return [getComputedStyle(title).whiteSpace, title.getBoundingClientRect().height <= 19, count(body), title.scrollWidth > title.clientWidth]; })(document.createElement('div'))"""
                      % (json.dumps(text.strip()), json.dumps(text.strip())))
        self.assertEqual(got, ["nowrap", True, 1, True], "one line in the row, cut by its width; the full text once, in the body")
        self.assertEqual(page.errors(), [])

    def test_the_review_says_it_in_one_line_and_a_failing_check_and_a_conflict_are_open_rows(self):
        """Item: "My PRs' opened card says whose move it is", part 2. The failing check is an open row, its line inside
        (grey when not required); no Checks part (since "A My PRs card opens in four calm parts"). Review in
        one line: the criteria's words, then a fold with words, "The review: summary, criteria, what it did", closed
        until you open it, the criteria unfolded inside. A conflict with main leaves Branch for an Open row of yours."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")               # no more reads: the PRs stay as set here
        page.js("""window.setCard = more => { const one = state.myPrs[0], at = '2026-10-09T10:00:00Z';
            state.myPrs = [Object.assign({}, one, {number: 1, current: true, queued: null, background: null, behindMain: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, calls: [], autoFix: {on: false}, merge: null,
              thread: null, past: null, ci: {state: 'red', passed: 9, failing: [{name: 'build', required: true, url: '#', at}]},
              review: {head: one.head, reviewedAt: at, fixed: [], summary: 'A timeout can pay twice.',
                acs: [{ac: '1', says: 'Retries', verdict: 'met'}, {ac: '2', says: 'Drops old', verdict: 'partly'}],
                findings: [{id: 'f1', severity: 'major', file: 'src/pay.py', line: 88, problem: 'The export has no key.'}]}}, more)];
            tab = MINE_TAB; renderPrs(); return 0; }; setCard({})""")
        card, part = "document.querySelector('.minecard.open')", "(k => document.querySelector(`.minecard.open .mpart[data-part=${k}]`))"
        self.assertEqual(page.js(f"[!!{part}('checks'), {part}('open').querySelector('.mohead').textContent,"
                                 f" {part}('open').querySelectorAll('.mpname').length,"
                                 f" !!{part}('open').querySelector('.moitem[data-moitem$=\"check:build\"] > .mobody > .cifail')]"),
                         [False, "Open · 2 that block", 0, True], "no Checks part; the check's own line in its open row")
        page.js("setCard({ci: {state: 'amber', passed: 3, failing: [{name: 'lint', required: false}]}}); 0")
        self.assertEqual(page.js(f"[{part}('open').querySelector('.mohead').textContent, {part}('open').querySelector('.moitem .momk.check-soft') !== null]"),
                         ["Open · 1 that blocks", True], "not required: a grey row that does not block")
        page.js("setCard({ci: {state: 'green', passed: 1, failing: []}}); 0")
        fold = f"{part}('review').querySelector(':scope > .mpbody > details.mrfold')"
        self.assertEqual(page.js(f"(d => [d.querySelector('summary').textContent, d.querySelector('.mrac b').textContent, d.open,"
                                 " d.querySelectorAll('.aclist .acrow').length, d.querySelectorAll('.aclist > summary').length,"
                                 f" d.querySelector('.fhead').textContent])({fold})"),
                         ["AC 1 of 2 met · 1 partlyThe review: summary, criteria, what it did", "1", False, 2, 0, "A timeout can pay twice."],
                         "the criteria's words, then the review's fold, closed; inside, its summary and the criteria unfolded")
        page.js(f"{fold}.open = true; new Promise(done => setTimeout(() => done(0), 50))")
        page.js("setCard({ci: {state: 'green', passed: 1, failing: []}}); 0")
        self.assertTrue(page.js(f"{fold}.open"), "opened, it stays open through a redraw")
        page.js("setCard({behindMain: {branch: 'main', main: 'a0a0a0a', behind: 2, conflicts: true, pr: null, forked: null},"
                " conflict: {files: ['src/a.py']}}); 0")
        self.assertEqual(page.js(f"[!!({part}('branch') || document.createElement('i')).querySelector('.behind'),"
                                 f" (r => [r.closest('.mogroup').dataset.group, r.querySelector('.motext').textContent,"
                                 " r.querySelector('.mostate').textContent, !!r.querySelector('.mobody .behind')])"
                                 f"({part}('open').querySelector('.moitem[data-moitem$=\" conflict\"]'))]"),
                         [False, ["you", "Conflicts with main", "a.py", True]], "a conflict: an open row of yours, its line inside")
        self.assertEqual(page.errors(), [])

    def test_a_handed_change_is_an_open_item_of_the_fix_session_until_it_is_done(self):
        """Item: "A change a ticket's session sends a fix session gets PR Watch's push word": the change shows on the
        card as an open item owned by the session told, "handed" where a finding has its file; done and pushed, it
        folds with the settled ones."""
        page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0")
        state = "document.querySelector('.gstate[data-state=\"a handed change\"]')"
        self.assertEqual(page.js(f"[...{state}.querySelectorAll('.mogroup')].map(g => [g.dataset.group, [...g.querySelectorAll('.moitem')]"
                                 ".map(i => [i.querySelector('.momk').className, i.querySelector('.motitle').textContent,"
                                 " i.querySelector('.mostate').textContent])])"),
                         [["s:API-14", [["momk comment", "Drop the lock's timer: the lock waits with no timeout", "handed"]]]])
        self.assertEqual(page.js(f"[{state}.querySelector('.mosettled > summary').textContent,"
                                 f" [...{state}.querySelectorAll('.mosettled .mosec, .mosettled .mostate')].map(e => e.textContent)]"),
                         ["Settled · 1 finding, 1 change", ["Finding", "not relevant", "Change handed to the session", "pushed"]])

    def test_an_opened_handed_conflict_wraps_in_its_card_and_lists_its_files_as_names_in_a_fold(self):
        """Bug: "An opened item on a My PRs card wraps inside its column, and a handed conflict lists its files as
        names in a fold, not 20 full paths" (2026-10-20, #109): a 200-character path ran over the page's next
        column. At 1440 and 390 px the opened text's right edge stays inside the card; a hand with 20 conflict
        files shows "conflicts in 20 files" and 20 names (the path on hover) in a fold, the command on its own
        line with short shas."""
        for width in (1440, 390):
            page = self.page("/gallery?only=mineopen", "document.querySelectorAll('.gstate').length > 0", width=width, height=900)
            state = "document.querySelector('.gstate[data-state=\"a handed conflict\"]')"
            page.js(f"{state}.querySelector('.moitem .moopen').click(); 0")
            page.js(f"{state}.querySelector('.mohfiles').open = true; 0")
            self.assertEqual(page.js(f"{state}.querySelector('.mohfiles > summary').textContent"), "conflicts in 20 files")
            self.assertEqual(page.js(f"[...{state}.querySelectorAll('.mohfiles li')].length"), 20)
            self.assertEqual(page.js(f"{state}.querySelector('.mohfiles li').textContent"), "RetentionJob.java")
            self.assertGreater(page.js(f"{state}.querySelector('.mohfiles li').title.length"), 150, "the path on hover")
            self.assertEqual(page.js(f"{state}.querySelector('.mohrun').textContent"),
                             "git rebase --onto ddc1e2e bf90760")
            self.assertEqual(page.js(f"{state}.querySelector('.mohrun').title.includes('ddc1e2e0f5a1b2c3d4e5f60718293a4b5c6d7e8f')"), True)
            self.assertTrue(page.js(f"(c => [...c.querySelectorAll('.mobody *')].every(e => e.getBoundingClientRect().right <= c.getBoundingClientRect().right + 0.5))"
                                    f"({state}.querySelector('.minecard'))"), f"nothing past the card at {width} px")
            self.assertEqual(page.errors(), [])

    def test_an_opened_row_shows_the_item_in_full_its_owner_its_replies_its_row_and_its_fix(self):
        """Item: "My PRs' opened card says whose move it is", part 3 (specs/mycard-owners.md). A row opens under itself
        on a click, or on Enter (its caret is a button with aria-expanded): what is wrong in full, its owner line, the
        newest 3 replies of its thread (older behind "2 earlier replies"), one row (where, Send to my session, the
        status menu, Copy as prompt), its fix last behind a blue fold with words. A teammate's comment the same way:
        its first comment in full, then the newest 3 replies."""
        page = self.dashboard()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; 0")               # no more reads: the PR stays as set here
        page.js("""(() => { const one = state.myPrs[0], at = m => new Date(Date.now() - m * 60000).toISOString();
            const said = (who, m, text) => ({who, at: at(m), parts: [{kind: 'text', text}]});
            state.myPrs = [Object.assign({}, one, {number: 1, current: true, queued: null, background: null, behindMain: null,
              startsByItself: false, conflict: null, rebase: null, follows: null, calls: [], autoFix: {on: false}, merge: null,
              past: null, ci: {state: 'green', passed: 3, failing: []},
              review: {head: one.head, reviewedAt: at(60), fixed: [], summary: '', findings: [{id: 'f1', severity: 'critical',
                file: 'src/limits/limits.ts', line: 25, link: one.url, problem: 'An empty cap is refused. The check reads it too early.',
                fix: 'if (cap == null) return allow();'}]},
              fromReviewers: {threads: [{id: 'PRRT_1', label: 'c7', path: 'src/Query.java', line: 8, by: 'lena', url: one.url,
                answered: false, mark: null, outdated: false, comments: [1, 2, 3, 4, 5].map(n => ({by: n % 2 ? 'lena' : 'sam',
                text: `Comment ${n}.`, at: at(50 - n)}))}], changesRequested: []},
              thread: {tell: {state: 'started', name: 'API-12-api', session: 's1', told: {at: at(9), status: 'delivered'}, also: [], others: []},
                owners: {f1: {kind: 'on it', who: 'API-12', since: at(3)}},
                threads: {f1: ['one', 'two', 'three', 'four', 'five'].map((text, i) => said(i % 2 ? 'review' : 'API-12', 20 - i, text))}}})];
            tab = MINE_TAB; renderPrs();
            if (!document.querySelector('.minecard.open')) document.querySelector('.minecard > .top').click();
            return 0; })()""")
        item = "(id => document.querySelector(`.minecard.open .moitem[data-moitem$=\" ${id}\"]`))"
        opened = "(i => [i.querySelector('.moopen').getAttribute('aria-expanded'), i.querySelector(':scope > .mobody').hidden])"
        self.assertEqual(page.js(f"{opened}({item}('f1'))"), ["false", True], "folded at first: nobody waits for you on it")
        page.js(f"{item}('f1').querySelector('.moopen').focus(); 0")
        page.key("Enter", 13)
        self.assertEqual(page.js(f"{opened}({item}('f1'))"), ["true", False], "Enter on its caret opens it under itself")
        self.assertEqual(page.js(f"""(f => [[...f.children].map(e => e.className.split(' ')[0]), f.querySelector('.fproblem').textContent,
            f.querySelector('.ownerline').textContent.startsWith('API-12 is on it'), f.querySelector('.tmore > summary').textContent,
            [...f.querySelectorAll('.thread > .tline')].map(e => e.textContent.split(' · ').pop()),
            [...f.querySelectorAll('.fside > a, .fside > button, .fside > .fend > button')].map(e => e.dataset.mark ? 'mark' : e.textContent),
            f.querySelector('.ffold > summary').textContent, f.querySelector('.ffold').open])({item}('f1').querySelector('.mobody > .finding'))"""),
            [["ftext", "ownerline", "thread", "fside", "ffold"], "An empty cap is refused. The check reads it too early.", True,
             "2 earlier replies", ["three", "four", "five"], ["src/limits/limits.ts:25", "Send to my session", "mark", "Copy as prompt"], "The fix", False],
            "what is wrong in full, its owner, its newest 3 replies, its row, its fix last behind words")
        page.key("Enter", 13)
        self.assertEqual(page.js(f"{opened}({item}('f1'))"), ["false", True], "Enter again folds it")
        page.js(f"{item}('c7').querySelector('.motext').click(); 0")
        self.assertEqual(page.js(f"""(f => [[...f.children].map(e => e.className), [...f.querySelectorAll('.thread > .tline')]
            .map(e => e.textContent.split(' · ').pop()), f.querySelector('.tmore > summary').textContent, f.querySelector('.fside > .fline').textContent,
            getComputedStyle(f.querySelector('.tfirst')).color === getComputedStyle(f).color])({item}('c7').querySelector('.mobody > .finding'))"""),
            [["thread tfirst", "thread", "fside"], ["Comment 1.", "Comment 3.", "Comment 4.", "Comment 5."], "1 earlier reply",
             "src/Query.java:8", True], "a comment: its first in full, in the text's colour, then its newest 3 replies; where in its row")
        self.assertEqual(page.errors(), [])

    def test_every_box_and_menu_opens_our_own_list(self):
        """The maintainer, 2026-10-09: "how about we create a plugin or component whatever for the dropdown ... this way we
        have more control and don't rely on macos", then "one dropdown of our own replaces all 11". A finding's mark, a
        teammate's comment's mark, the card's moves (a box of the sessions), the session's name on the telling row and
        Model per review are boxes or menus of ours (ui/dropdown/), none the system's: a click opens our list with every choice, a box's
        choice in force lit; a pick shows on a box, a menu keeps its words, a row that is off is never picked."""
        every = ("[...document.querySelectorAll('.gstate [data-dd]')].map(b => { b.click();"
                 " const rows = [...document.querySelectorAll('#ddList [role=option]')].map(o => o.textContent),"
                 " lit = document.querySelector('#ddList .at'), now = document.querySelector('#ddList .now'); dropOpen.close();"
                 " return [b.getAttribute('aria-label'), JSON.stringify(rows) === JSON.stringify(dropdown.choices(b).map(c => c.line ? c.label + ' · ' + c.line : c.label)),"
                 " dropdown.menu(b) ? !now : !!now && now === lit]; })")
        for part in ("owner", "teamcomments", "reviewmodels", "minemove", "dropdown"):   # the dropdown gallery last: used below
            with self.subTest(part=part):
                page = self.page(f"/gallery?only={part}", "document.querySelectorAll('.gstate').length > 0")
                self.assertEqual(page.js("document.querySelectorAll('select, datalist, [list]').length"), 0, "none of the system's")
                boxes = page.js(every)
                self.assertGreater(len(boxes), 0)
                self.assertEqual([b for b in boxes if b[1:] != [True, True]], [], "every choice in its list, lit as it should")
                self.assertEqual(page.errors(), [])
        mark, moves = "document.querySelector('[aria-label=\"A mark\"]')", "document.querySelector('[aria-label=\"A menu\"]')"
        page.js(f"{mark}.click(); 0")
        self.assertEqual(page.js("document.querySelector('#ddList .at').textContent"), "Fixed", "the one in force lit")
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        self.assertEqual(page.js(f"[{mark}.value, {mark}.textContent, !!document.getElementById('ddList')]"), ["wontfix", "Won't fix", False],
                         "↓ Enter pick; the box shows the pick")
        page.js(f"window.heard = []; {moves}.addEventListener('change', e => heard.push(e.target.value)); {moves}.click(); 0")
        page.js("document.querySelectorAll('#ddList [role=option]')[1].click(); 0")
        self.assertEqual(page.js("[heard, !!document.getElementById('ddList')]"), [[], True],
                         "a row that is off: nothing picked, the list stays")
        page.js("document.querySelectorAll('#ddList [role=option]')[0].click(); 0")
        page.js(f"{moves}.click(); document.querySelectorAll('#ddList [role=option]')[0].click(); 0")
        self.assertEqual(page.js(f"[heard, {moves}.textContent]"), [["s7", "s7"], "API-12"],
                         "a menu's pick acts each time, its words stay")
        page.js(f"{mark}.click(); {mark}.closest('.gstate').prepend(Object.assign(document.createElement('div'),"
                " {style: 'height: 120px'})); 0")              # the page moves the box: its list follows it
        page.wait(f"(l => {{ const b = {mark}.getBoundingClientRect(), r = l && l.getBoundingClientRect();"
                  " return !!r && Math.min(Math.abs(r.top - b.bottom - 4), Math.abs(b.top - r.bottom - 4)) < 2; })"
                  "(document.getElementById('ddList'))")
        page.js(f"(p => {{ p.innerHTML = p.innerHTML; }})({mark}.parentElement); 0")   # its card drawn again: it closes
        page.wait("!document.getElementById('ddList')")
        self.assertEqual(page.errors(), [])

    WORDS = """window.el = document.createElement('div'); document.body.append(el);
      window.comment = ([n, by, name, text]) => ({id: 'T' + n, label: 'c' + n, by, name, path: 'src/db.py', line: 42,
        comments: [{id: n, by, name, text}]});
      window.prOf = (more = {}) => Object.assign({repo: 'api', number: 74, review: {findings: [
          {id: 'f1', severity: 'major', title: 'AC 9 line lost when the month then fails', problem: 'The line goes.'},
          {id: 'f2', severity: 'minor', title: 'Name the clock'}]},
        fromReviewers: {threads: [701, 702, 703, 704, 705, 706].map(n => comment([n, 'lena-park', 'Lena Park', `Comment ${n} of Lena`]))},
        handed: [{id: 'h1', what: 'Use the shared clock\\nbecause the tests need it'}]}, more);
      window.say = (ids, threads) => itemWords.say(prOf(threads ? {fromReviewers: {threads: threads.map(comment)}} : {}), ids).line;
      0"""

    def test_a_session_line_names_what_it_fixes_in_words(self):
        """Item: "A card names what a session fixes in words". The maintainer, 2026-10-22, on a line that read "is
        fixing c15190, c15191, …": "those hashes don't tell me anything". It says "is fixing 6 comments from Lena ›";
        the › lists each comment's first line, cut in its row, the whole text on hover and in the row's own fold."""
        page = self.page("/gallery?only=minemove", "document.querySelectorAll('.gstate').length > 0")
        name = "fixing #195's six comments"
        state = f'.gstate[data-state="{name}"]'
        self.assertEqual(page.js(f"document.querySelector({json.dumps(state + ' .mmsay')}).textContent"),
                         "ABC-123 · Fixing #195 is fixing 6 comments from Lena Open terminal")
        page.js(f"document.querySelector({json.dumps(state + ' .iwopen')}).click(); 0")
        rows = page.js(f"[...document.querySelectorAll({json.dumps(state + ' .iwfirst')})].map(b => [b.textContent, b.title,"
                       " b.scrollWidth > b.clientWidth])")
        self.assertEqual(len(rows), 6, "every row shows")
        texts = page.js(f"parts.minemove.states[{json.dumps(name)}].pr.fromReviewers.threads"
                        ".map(t => t.comments[0].text)")
        self.assertEqual([first for first, _, _ in rows[:5]], texts[:5], "each the comment's first line")
        first, title, cut = rows[5]
        self.assertEqual((first, len(title), cut), (title, 300, True), "cut in its row by the ellipsis, the whole on hover")
        page.js(f"document.querySelectorAll({json.dumps(state + ' .iwfirst')})[5].click(); 0")
        self.assertEqual(page.js(f"document.querySelector({json.dumps(state + ' .iwfull')}).textContent"), title,
                         "and in its own fold")
        self.assertEqual(page.js(f"(e => (document.body.append(e), mineMove.draw(e, parts.minemove.states[{json.dumps(name)}]),"
                                 " [e.querySelectorAll('.iwrow').length, e.querySelector('.mmsay .iwrows')]))(document.createElement('div'))"),
                         [6, None], "a redraw keeps the fold open; its rows sit under the sentence, not in it")
        self.assertEqual(page.errors(), [])

    def test_item_words_count_by_kind_and_name_who(self):
        """Item: "A card names what a session fixes in words", parts 1 and 5: kinds in order, counted; one item its
        first words; who for comments: the GitHub name's first word, else the login before "-"; an id not found is "1
        item", the id a muted suffix in its row, never alone."""
        page = self.page("/gallery?only=itemwords", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.WORDS)
        lena, ana, bo = [1, "lena-park", "Lena Park", "x"], [2, "ana-k", None, "y"], [3, "bo", None, "z"]
        long = [1, "lena-park", "Lena Park", "Rename the amount field to total, as the API names it\nand more"]
        for ids, threads, line in (
                (["c701", "f1", "c702", "c703", "c704", "c705", "c706", "f2"], None, "2 findings and 6 comments from Lena"),
                (["c1"], [long], "“Rename the amount field to total, as the…” from Lena"),
                (["c1", "c2"], [lena, ana], "2 comments from Lena and ana"),
                (["c1", "c2", "c3"], [lena, ana, bo], "3 comments from 3 teammates"),
                (["f1", "h1"], None, "“AC 9 line lost when the month then fails” and 1 handed change"),
                (["h1", "f1", "f2"], None, "2 findings and “Use the shared clock”"),
                (["f1", "c9"], None, "“AC 9 line lost when the month then fails” and 1 item"),
                (["c701", "c701"], None, "“Comment 701 of Lena” from Lena")):
            with self.subTest(line=line):
                self.assertEqual(page.js(f"say({json.dumps(ids)}, {json.dumps(threads)})"), line)
        bare = page.js("""(said => [said.line, said.rows.map(r => [r.first, r.full, r.unknown])])(itemWords.say(prOf({review: {findings: [
            {id: 'f3', severity: 'major', problem: 'The retry never stops. It loops.'}, {id: 'f4', severity: 'minor'}]}}), ['f3', 'f4']))""")
        self.assertEqual(bare, ["2 findings", [["The retry never stops.", "The retry never stops. It loops.", False],
                                               ["No words on the card", "No words on the card", True]]],
                         "a finding with no title: its problem once; one with no words: says so, its id muted")
        page.js("itemWords.draw(el, {pr: prOf(), ids: ['c9'], k: 'test'}); el.querySelector('.iwopen').click(); 0")
        self.assertEqual(page.js("[el.querySelector('.iwopen').textContent, el.querySelector('.iwfirst').textContent,"
                                 " el.querySelector('.iwid').textContent]"), ["1 item", "Not on the card any more c9", "c9"])
        self.assertEqual(page.errors(), [])

    def test_the_push_line_names_what_it_fixed(self):
        """Item: "A card names what a session fixes in words", part 3: "pushed aa8e194 · fixes f1, h1" names them."""
        page = self.page("/gallery?only=itemwords", "document.querySelectorAll('.gstate').length > 0")
        page.js(self.WORDS)
        page.js("""window.pr = prOf({fixPush: {line: {text: 'pushed aa8e194', needs: false, sha: 'aa8e194' + '0'.repeat(33),
            ids: ['f1', 'h1']}}}); el.innerHTML = autofixUi.pushLine(pr); autofixUi.drawPush(el, [pr]); 0""")
        self.assertEqual(page.js("el.querySelector('.pushline').textContent"),
                         "pushed aa8e194 · fixed “AC 9 line lost when the month then fails” and 1 handed change")
        page.js("el.querySelector('.iwopen').click(); 0")
        self.assertEqual(page.js("[...el.querySelectorAll('.iwfirst')].map(b => [b.textContent, b.title])"),
                         [["AC 9 line lost when the month then fails", "AC 9 line lost when the month then fails. The line goes."],
                          ["Use the shared clock", "Use the shared clock\nbecause the tests need it"]])
        page.js("pr.fixPush.line = {text: 'pushed aa8e194', needs: false}; el.innerHTML = autofixUi.pushLine(pr); autofixUi.drawPush(el, [pr]); 0")
        self.assertEqual(page.js("[el.querySelector('.pushline').textContent, el.querySelectorAll('.iwopen').length]"),
                         ["pushed aa8e194", 0], "a push recorded before the ids: its sha alone")
        self.assertEqual(page.errors(), [])

    def test_no_id_list_stands_as_text(self):
        """Item: "A card names what a session fixes in words": in every state of the session line, the owner moves and
        the push line, no text is an id list, and none follows "fixing", "fixes" or "Send"; an id stays only as the
        muted suffix of a row (.iwid)."""
        for only in ("minemove", "owner", "autofix", "itemwords"):
            with self.subTest(only=only):
                page = self.page(f"/gallery?only={only}", "document.querySelectorAll('.gstate').length > 0")
                page.js("document.querySelectorAll('.iwopen').forEach(b => b.click()); 0")
                found = page.js(r"""(() => {
                  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT), bad = [];
                  const alone = /^\s*(c\d+|f\d+|h\d+)(,\s*(c\d+|f\d+|h\d+))*\.?\s*$/, after = /(fixing|fixes|Send) (c|f|h)\d+/;
                  for (let n = walk.nextNode(); n; n = walk.nextNode())
                    if (!n.parentElement.closest('.iwid, script, style') && (alone.test(n.data) || after.test(n.data))) bad.push(n.data);
                  return bad; })()""")
                self.assertEqual(found, [])

    def test_the_cards_moves_give_the_pr_to_the_session_picked(self):
        """The card's moves (ui/owner/) on our own list: "Send it there" gives the PR to the session its box shows, after a
        pick too."""
        page = self.page("/gallery?only=owner", "document.querySelectorAll('.gstate').length > 0")
        page.js("""window.acted = []; window.act = (what, control, body) => { acted.push([what, body.do, body.session, body.ids]); };
          window.pr = {repo: 'web', number: 199, thread: {tell: {state: 'telling', session: 's12', name: 'API-12-web', also: [],
            menu: [{session: 's7', name: 'API-7-web', branch: 'main'}, {session: 's8', name: 'API-8-web', branch: 'main'}]},
            owners: {f1: {kind: 'not mine', who: 'API-12', at: 'x', why: 'not mine', acts: 'not mine', ids: ['f1']}}}};
          const view = {when: () => '15:12', seconds: () => 60, span: () => '1 min', local: true};
          window.root = document.createElement('div'); document.body.append(root);
          root.innerHTML = ownerUi.html(pr, 'f1', view); ownerUi.bind(root, [pr]); 0""")
        box = "root.querySelector('[data-owner-pick]')"
        self.assertEqual(page.js(f"{box}.textContent"), "API-7-web")
        page.js(f"{box}.click(); 0")
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        page.js("root.querySelector('[data-owner-do=give]').click(); 0")
        self.assertEqual(page.js("acted"), [["thread-tell", "give", "s8", ["f1"]]], "the session its box shows")
        self.assertEqual(page.errors(), [])

    def test_a_stuck_item_points_at_the_sessions_name_and_has_no_menu_of_its_own(self):
        """Item: "A stuck finding has no session picker of its own: the session's name is the one place to switch." The
        maintainer, 2026-10-10, on trading #195's four stuck findings, each with its own Send to another session beside
        the Session line's picker: "do we need the send to another session dropdown?", then "yes" to dropping it. The
        first stuck item's red line ends with where to switch, "above": the session's name is in the card's sentence,
        over every part (ui/minemove/, since "My PRs' opened card says whose move it is", part 1); Open its window stays
        for a session PR Watch started. No other session runs, or the phone (the name is no menu there): no such words.
        A switch on the sentence's name asks first, then sends the items every owner holds to the session picked."""
        page = self.page("/gallery?only=owner", "document.querySelectorAll('.gstate').length > 0")
        page.js("""window.card = (owners, more) => ({repo: 'web', number: 199, thread: {owners, tell: Object.assign({state: 'started',
            session: 's12', name: 'API-12-web', also: [], menu: [{session: 's7', name: 'API-7-web', branch: 'main'}]}, more)}});
          window.stuck = {kind: 'stuck', who: 'API-12', since: new Date(Date.now() - 22 * 60000).toISOString()};
          window.view = local => ({when: () => '15:12', seconds: at => (Date.now() - Date.parse(at)) / 1000, span: () => '1 min', local});
          window.drawn = (pr, id, local = true) => { const el = document.createElement('div'); el.innerHTML = ownerUi.html(pr, id, view(local));
            return [[...el.querySelectorAll('.ownerline')].map(l => [l.textContent, l.className]),
              [...el.querySelectorAll('.owneracts button')].map(b => b.textContent), el.querySelectorAll('[data-dd]').length]; }; 0""")
        findings = "card({f5: Object.assign({}, stuck, {acts: 'stuck', ids: ['f5', 'f6']}), f6: stuck})"
        self.assertEqual(page.js(f"drawn({findings}, 'f5')"),
                         [[["Stuck 22 min: API-12 has not answered · switch the session above", "ownerline red"]], ["Open its window"], 0],
                         "a finding: the sentence's name is above it; its window stays, no menu")
        self.assertEqual(page.js(f"drawn({findings}, 'f6')"), [[["Stuck 22 min: API-12 has not answered", "ownerline red"]], [], 0],
                         "the moves only under the first")
        checks = "card({'check:test': Object.assign({}, stuck, {acts: 'stuck', ids: ['check:test']})}, {state: 'telling'})"
        self.assertEqual(page.js(f"drawn({checks}, 'check:test')"),
                         [[["Stuck 22 min: API-12 has not answered · switch the session above", "ownerline red"]], [], 0],
                         "a check: the same; a session you opened has no window here")
        alone = "card({f5: Object.assign({}, stuck, {acts: 'stuck', ids: ['f5']})}, {menu: []})"
        self.assertEqual(page.js(f"drawn({alone}, 'f5')"), [[["Stuck 22 min: API-12 has not answered", "ownerline red"]], ["Open its window"], 0],
                         "no other session runs: nothing to switch to")
        self.assertEqual(page.js(f"drawn({findings}, 'f5', false)"), [[["Stuck 22 min: API-12 has not answered", "ownerline red"]], [], 0],
                         "the phone: the session's name is no menu there")
        page.js(f"""window.acted = []; window.act = (what, control, body) => {{ acted.push([what, body.do, body.session, body.ids]); }};
          window.ask = o => Promise.resolve('send');
          window.pr = {findings}; window.root = document.createElement('div'); document.body.append(root);
          window.sentence = () => mineMove.draw(root, {{pr, s: {{kind: 'findings'}}, view: view(true),
            onTell: (what, one) => tellingUi.tell(pr, what, one)}}); sentence(); 0""")
        page.js("(s => { s.value = 's7'; s.dispatchEvent(new Event('change')); })(root.querySelector('[data-dd][data-tell-do=change]')); 0")
        page.wait("acted.length > 0")
        self.assertEqual(page.js("acted"), [["thread-tell", "switch", "s7", ["f5", "f6"]]],
                         "the sentence's switch sends the items stuck to the session picked, after it asked")
        page.js("""acted = []; pr.thread.owners = {f5: {kind: 'sent', who: 'API-12', at: 'x'}}; sentence();
          (s => { s.value = 's7'; s.dispatchEvent(new Event('change')); })(root.querySelector('[data-dd][data-tell-do=change]')); 0""")
        page.wait("acted.length > 0")
        self.assertEqual(page.js("acted"), [["thread-tell", "switch", "s7", ["f5"]]], "a message sent counts too: it moves with the PR")
        self.assertEqual(page.errors(), [])

    def test_a_merged_pr_stays_in_violet_with_its_remove_and_its_delete_remote_branch(self):
        """Item: "Merged PRs stay on the page for a day, in violet". Others' in the Merged list at the end of All (not
        in Quiet), yours in the same list last in My PRs: the title opening it on GitHub, then "api #215 · sam · 14:41"
        with the repo bold in the text's colour, no Review now. × takes it off at once and asks the server to keep it off. Delete branch
        asks first, Cancel focused: Cancel sends nothing, Delete branch sends one request. A branch an open PR is on:
        the button disabled, its hover naming that PR; a fork's or a deleted one: none, "branch deleted" said. Not on
        the phone."""
        page = self.dashboard()
        page.js(MERGED_PAGE + """
            const past = (n, more) => merged(n, Object.assign({mergedAt: '2026-10-07T14:41:00Z'}, more));
            state.merged = {mine: [past(199, {mine: true, author: 'me'})], prs: [past(215),
              past(216, {branchState: 'used', usedBy: [231]}), past(217, {fork: true, branchState: 'fork'}),
              past(218, {branchThere: false, branchState: 'deleted'})]};
            tab = 'all'; bandFold.set('done', false); renderPrs(); 0""")
        self.addCleanup(lambda: page.js("api.post = realPost; load = realLoad; 0"))
        at = page.js("when('2026-10-07T14:41:00Z')")
        rows = page.js("""[...document.querySelectorAll('#prs .mergedlist .mrow.merged')].map(r => [r.querySelector('.mrepo').textContent,
            r.querySelector('.mmeta').textContent, r.querySelector('a.title').href, (r.querySelector('.mbranch') || {}).textContent || null,
            !!r.querySelector('[data-mergedbranch]'), (r.querySelector('.mused') || {}).title || null, (r.querySelector('.mgone') || {}).textContent || null,
            !!r.querySelector('[data-revnow]'), (s => [s.color, s.fontWeight])(getComputedStyle(r.querySelector('.mrepo')))])""")
        text = page.js("(e => (e.style.color = 'var(--text)', document.body.append(e), getComputedStyle(e).color))(document.createElement('i'))")
        self.assertEqual([row[:8] for row in rows], [
            ["api", f"api #215 · sam · {at}", "https://github.com/acme/api/pull/215", "Delete branch", True, None, None, False],
            ["api", f"api #216 · sam · {at}", "https://github.com/acme/api/pull/216", "Delete branch", False,
             "#231 is open on feature/f216: deleting it would close that PR on GitHub.", None, False],
            ["api", f"api #217 · sam · {at}", "https://github.com/acme/api/pull/217", None, False, None, None, False],
            ["api", f"api #218 · sam · {at}", "https://github.com/acme/api/pull/218", None, False, None, "branch deleted", False]])
        self.assertEqual({tuple(row[8]) for row in rows}, {(text, "600")}, "the repo bold, as a row's")
        self.assertEqual(page.js("document.querySelectorAll('.band.quiet .merged').length"), 0, "not in Quiet")

        page.js("document.querySelector('#prs [data-mergedbranch=\"api#215\"]').click(); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("[document.getElementById('dlgTitle').textContent, document.activeElement.textContent,"
                                 " [...document.querySelectorAll('#dlgFoot button')].map(b => [b.textContent, b.classList.contains('danger')])]"),
                         ["Delete feature/f215 on GitHub?", "Cancel", [["Cancel", False], ["Delete branch", True]]])
        page.js("document.activeElement.click(); 0")
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("posted"), [], "Cancel deletes nothing")
        page.js("document.querySelector('[data-mergedbranch=\"api#215\"]').click(); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        page.js("[...document.querySelectorAll('#dlgFoot button')].find(b => b.textContent === 'Delete branch').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("posted"), [["/api/merged/branch", {"repo": "api", "pr": 215}]])

        page.js("posted.length = 0; document.querySelector('[data-mergedremove=\"api#215\"]').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("[posted, !!document.getElementById('merged-api-215')]"),
                         [[["/api/merged/remove", {"repo": "api", "pr": 215}]], False], "gone at once")

        page.js("tab = MINE_TAB; renderPrs(); 0")
        self.assertEqual(page.js("(l => [l === [...l.parentElement.children].pop(), l.dataset.mergedlist, [...l.querySelectorAll('.mrow.merged')]"
                                 ".map(r => r.id), document.querySelectorAll('.minecard.merged, details.mgroup').length])"
                                 "(document.querySelector('.band.mine > .band.mergedlist'))"),
                         [True, "mine", ["merged-api-199"], 0], "yours: the same list, last in My PRs, no card")
        page.js("tab = 'all'; 0")
        self.assertEqual(page.js("mergedList.html(state.merged.prs, {when, local: false}).includes('mbranch')"), False,
                         "never on the phone")
        self.assertEqual(page.errors(), [])

    def test_merged_prs_are_one_short_list_at_the_end_of_all_with_clear_all_and_delete_merged_branches(self):
        """Item: "Merged PRs on All are one short list with Clear all, one line each". Last on All, not in Quiet:
        "Merged today N" by the merge icon in violet, one line each newest first, "you" for you; what merged before
        today folded under "N more from yesterday". Delete merged branches… asks first in one dialog: each branch it
        deletes, each it keeps and why (an open PR is on it, a fork's); Cancel deletes nothing. Clear all empties the
        list at once and asks the server to keep it so; drawn again, it stays empty. Neither delete on the phone."""
        page = self.dashboard()
        page.js(MERGED_PAGE + """
            state.merged = {mine: [], prs: [merged(215, {repo: 'web', mergedAt: day(11)}), merged(216, {mergedBy: 'me', byYou: true}),
              merged(217, {branchState: 'used', usedBy: [231]}), merged(218, {fork: true, branchState: 'fork'}),
              merged(219, {mergedAt: day(-14), newCommits: [{sha: 'a1b2c3d', title: 'Fix it'}]}),
              merged(220, {mergedAt: day(-15), branchThere: false, branchState: 'deleted'})]};
            tab = 'all'; bandFold.set('done', false); renderPrs(); 0""")
        self.addCleanup(lambda: page.js("api.post = realPost; load = realLoad; 0"))
        violet = page.js("(e => (e.style.color = 'var(--merged)', document.body.append(e), getComputedStyle(e).color))(document.createElement('i'))")
        self.assertEqual(page.js("""(l => [l === [...$('prs').children].pop(), l.querySelector('.mhead h2').textContent,
            getComputedStyle(l.querySelector('.micon')).color, document.querySelectorAll('.band.quiet .merged').length])(document.querySelector('#prs .mergedlist'))"""),
                         [True, "Merged today 6", violet, 0], "last, its own list, not in Quiet")
        self.assertEqual(page.js("""[...document.querySelectorAll('#prs .mergedlist > .mrow')].map(r => [r.querySelector('.mrepo').textContent,
            r.querySelector('a.title').textContent, r.querySelector('a.title').target, r.querySelector('.mmeta').textContent.split(' · ').slice(0, 2).join(' · ')])"""),
                         [["web", "PR 215", "_blank", "web #215 · sam"], ["api", "PR 216", "_blank", "api #216 · you"],
                          ["api", "PR 217", "_blank", "api #217 · sam"], ["api", "PR 218", "_blank", "api #218 · sam"]], "today's, one line each")
        self.assertEqual(page.js("(d => [d.open, d.querySelector('summary').textContent, d.querySelectorAll('.mrow').length])"
                                 "(document.querySelector('#prs .mergedlist details.molder'))"),
                         [False, "2 more from yesterday", 2], "before today: folded")

        page.js("document.querySelector('#prs [data-mergedbranches]').click(); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("""[$('dlgTitle').textContent, [...$('dlgBody').querySelectorAll('.mbranches code')].map(c => c.textContent),
            $('dlgBody').querySelector('.mbranches').textContent.includes('feature/f219 (1 new commit)'), $('dlgBody').querySelector('.mkept').textContent,
            document.activeElement.textContent, [...document.querySelectorAll('#dlgFoot button')].map(b => [b.textContent, b.classList.contains('danger')])]"""),
                         ["Delete 3 merged branches on GitHub?", ["feature/f215", "feature/f216", "feature/f219"], True,
                          "Kept: feature/f217, an open PR is on it; feature/f218, it lives in a fork.",
                          "Cancel", [["Cancel", False], ["Delete 3 branches", True]]])
        page.js("document.activeElement.click(); 0")
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("posted"), [], "Cancel deletes nothing")
        page.js("document.querySelector('#prs [data-mergedbranches]').click(); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        page.js("[...document.querySelectorAll('#dlgFoot button')].find(b => b.textContent === 'Delete 3 branches').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("posted"), [["/api/merged/branches", {"prs": [{"repo": "web", "pr": 215}, {"repo": "api", "pr": 216},
                                                                              {"repo": "api", "pr": 219}]}]])

        self.assertEqual(page.js("(h => [h.includes('data-mergedbranches'), h.includes('mbranch'), h.includes('data-mergedclear')])"
                                 "(mergedList.html(state.merged.prs, {when, local: false}))"), [False, False, True], "on the phone: Clear all only")
        page.js("posted.length = 0; renderPrs(); document.querySelector('#prs [data-mergedclear]').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("[posted.map(p => [p[0], p[1].prs.length]), document.querySelectorAll('#prs .mergedlist, #prs .merged').length]"),
                         [[["/api/merged/clear", 6]], 0], "every line, the folded ones too; gone at once")
        page.js("renderPrs(); 0")
        self.assertEqual(page.js("document.querySelectorAll('#prs .mergedlist').length"), 0, "drawn again: still empty")
        self.assertEqual(page.errors(), [])

    def test_your_merged_prs_are_their_own_list_on_my_prs_whose_buttons_and_fold_leave_alls_alone(self):
        """Item: "My PRs' merged PRs use the same one-line list as others' on All". Yours: ui/mergedlist/'s list, last in
        My PRs' band, "#89 · you · 17:39" each, today's first and the older folded. Each list keeps its own state, also
        with both on the page: a fold opened in one stays closed in the other; Delete merged branches… asks only for its
        own list's branches; Clear all on one leaves the other as it is, both ways."""
        page = self.dashboard()
        page.js(MERGED_PAGE + """
            const yours = (n, more) => merged(n, Object.assign({mine: true, author: 'me', mergedBy: 'me', byYou: true}, more));
            state.merged = {prs: [merged(215, {mergedAt: day(11)}), merged(216), merged(217, {mergedAt: day(-14)})],
              mine: [yours(89, {mergedAt: day(12)}), yours(90), yours(74, {mergedAt: day(-14)})]};
            tab = MINE_TAB; renderPrs(); 0""")
        self.addCleanup(lambda: page.js("api.post = realPost; load = realLoad; 0"))
        lines = "[...document.querySelectorAll('#prs .mergedlist > .mrow')].map(r => r.id)"
        fold = "(d => d && d.open)(document.querySelector('#prs .mergedlist details.molder'))"
        also = "$('prs').insertAdjacentHTML('beforeend', mergedList.onPage(%s, mergedProps('%s')))"   # the other list drawn after
        also_all, also_mine = also % ("state.merged.prs", "all"), also % ("mergedUi.shown(state.merged.mine)", "mine")
        self.assertEqual(page.js("""(l => [l === [...l.parentElement.children].pop(), l.dataset.mergedlist, l.querySelector('.mhead h2').textContent,
            [...l.querySelectorAll(':scope > .mrow .mmeta')].map(m => m.textContent.split(' · ').slice(0, 2).join(' · ')),
            l.querySelector('details.molder summary').textContent])(document.querySelector('.band.mine > .band.mergedlist'))"""),
                         [True, "mine", "Merged today 3", ["api #89 · you", "api #90 · you"], "1 more from yesterday"],
                         "last in My PRs, one line each, the older folded")

        page.js("document.querySelector('#prs .mergedlist details.molder').open = true; 0")
        page.wait(f"(renderPrs(), {fold}) === true")       # drawn again from the list's own state, once the toggle is in
        page.js("tab = 'all'; renderPrs(); 0")
        self.assertEqual(page.js(f"[{lines}, {fold}]"), [["merged-api-215", "merged-api-216"], False], "All's fold stays closed")
        page.js("tab = MINE_TAB; renderPrs(); 0")
        self.assertEqual(page.js(fold), True, "yours as you left it")

        page.js(f"{also_all}; document.querySelector('#prs [data-mergedbranches=\"mine\"]').click(); 0")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('dlgTitle').textContent, [...$('dlgBody').querySelectorAll('.mbranches code')].map(c => c.textContent)]"),
                         ["Delete 3 merged branches on GitHub?", ["feature/f89", "feature/f90", "feature/f74"]], "only your branches")
        page.js("[...document.querySelectorAll('#dlgFoot button')].find(b => b.textContent === 'Delete 3 branches').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("posted"), [["/api/merged/branches", {"prs": [{"repo": "api", "pr": 89}, {"repo": "api", "pr": 90},
                                                                              {"repo": "api", "pr": 74}]}]])

        page.js(f"posted.length = 0; renderPrs(); {also_all}; document.querySelector('#prs [data-mergedclear=\"mine\"]').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("[posted.map(p => [p[0], p[1].prs.map(one => one.pr)]), document.querySelectorAll('#prs .mergedlist').length]"),
                         [[["/api/merged/clear", [89, 90, 74]]], 0], "Clear all on My PRs: only yours")
        page.js("tab = 'all'; renderPrs(); document.querySelector('#prs .mergedlist details.molder').open = true; 0")
        self.assertEqual(page.js(f"[{lines}, document.querySelectorAll('#prs .mergedlist .mrow').length]"),
                         [["merged-api-215", "merged-api-216"], 3], "All's list as it was")

        page.js("mergedUi.hide(['api#89', 'api#90', 'api#74'], false); posted.length = 0; renderPrs();"
                f" {also_mine}; document.querySelector('#prs [data-mergedclear=\"all\"]').click(); 0")
        page.wait("posted.length > 0")
        self.assertEqual(page.js("[posted.map(p => [p[0], p[1].prs.map(one => one.pr)]), document.querySelectorAll('#prs .mergedlist').length]"),
                         [[["/api/merged/clear", [215, 216, 217]]], 0], "Clear all on All: only others'")
        page.js("tab = MINE_TAB; renderPrs(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#prs .mergedlist .mrow')].map(r => r.id)"),
                         ["merged-api-89", "merged-api-90", "merged-api-74"], "your list as it was")
        self.assertEqual(page.errors(), [])

    def test_merged_today_is_my_prs_last_part_and_alls_list_a_band_surface(self):
        """Item: "Merged today is the last part of My PRs' band, no box of its own". Yours: under a thin line, no other
        border and no surface of its own, as wide as the band and inside it, the band's bottom padding under it; the
        heading in a row's weight. Clear all and Delete merged branches… are blue links. A line reads the title, then
        "api #89 · you · 17:39", then ×. All's list: a band surface after every band, with no border."""
        page = self.dashboard()
        page.js(MERGED_PAGE + """
            const yours = (n, more) => merged(n, Object.assign({mine: true, author: 'me', mergedBy: 'me', byYou: true}, more));
            state.merged = {prs: [merged(215)], mine: [yours(89)]};
            tab = MINE_TAB; renderPrs(); 0""")
        self.addCleanup(lambda: page.js("api.post = realPost; load = realLoad; 0"))
        token = lambda prop, name: page.js(f"(e => (e.style.{prop} = 'var(--{name})', document.body.append(e),"
                                           f" getComputedStyle(e).{prop}))(document.createElement('i'))")
        none = "rgba(0, 0, 0, 0)"
        self.assertEqual(page.js("""(l => { const s = getComputedStyle(l), band = l.parentElement.getBoundingClientRect(), r = l.getBoundingClientRect();
            return [s.borderTopWidth, s.borderTopColor, s.borderLeftWidth, s.borderRightWidth, s.borderBottomWidth, s.backgroundColor,
              r.left === band.left && r.right === band.right, band.bottom - r.bottom, s.paddingBottom,
              (h => [h.fontSize, h.fontWeight])(getComputedStyle(l.querySelector('.mhead h2')))]; })
            (document.querySelector('.band.mine > .band.mergedlist'))"""),
                         ["1px", token("borderTopColor", "hair"), "0px", "0px", "0px", none, True, 0, "6px", ["13.5px", "650"]],
                         "My PRs' last part: a thin line over it, no box, the band's padding under it")
        self.assertEqual(page.js("""[...document.querySelectorAll('.band.mine .mergedlist .mheadacts button')].map(b => (s => [b.textContent,
            b.classList.contains('linkbtn'), s.color, s.borderTopWidth, s.backgroundColor])(getComputedStyle(b)))"""),
                         [["Delete merged branches…", True, token("color", "blue"), "0px", none],
                          ["Clear all", True, token("color", "blue"), "0px", none]], "plain blue links")
        at = page.js("when(state.merged.mine[0].mergedAt)")
        self.assertEqual(page.js("""(r => { const box = q => r.querySelector(q).getBoundingClientRect();
            return [[...r.children].map(c => c.className), r.querySelector('a.title').textContent, r.querySelector('.mmeta').textContent,
              r.querySelector('.mx').textContent, box('a.title').right <= box('.mmeta').left, box('.mmeta').right <= box('.mx').left,
              Math.abs(box('a.title').bottom - box('.mmeta').bottom) < 4]; })
            (document.querySelector('.band.mine .mrow.merged'))"""),
                         [["title", "mmeta", "acts"], "PR 89", f"api #89 · you · {at}", "×", True, True, True],
                         "one line: the title, then the repo and number, who, when, then ×")

        page.js("tab = 'all'; bandFold.set('done', false); renderPrs(); 0")
        self.assertEqual(page.js("""(l => (s => [l === [...$('prs').children].pop(), s.backgroundColor, s.borderTopWidth, s.borderLeftWidth,
            s.borderBottomWidth, s.borderTopLeftRadius])(getComputedStyle(l)))(document.querySelector('#prs > .band.mergedlist'))"""),
                         [True, token("backgroundColor", "panel"), "0px", "0px", "0px", token("borderTopLeftRadius", "radius-l")],
                         "All's: last, a band surface with no border")
        self.assertEqual(page.errors(), [])

    def test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows(self):
        """The picker's menu (ui/pickmenu/): a time field is 24 h text; a click picks its hour or its minutes, ↑ ↓ step
        the one the caret is in (wrapping, the other kept), and the stepped time saves on Enter or on leaving the
        field, as a typed one does; Escape puts back the one in force."""
        page = self.dashboard()
        page.js("window.saved = []; window.pmBox = document.createElement('div'); document.body.append(pmBox);"
                " pickMenu.draw(pmBox, Object.assign({}, pickMenu.states['hours on'],"
                " {onHours: hours => (saved.push(hours), Promise.resolve({ok: true}))})); 0")
        field = "pmBox.querySelector('#pmFrom')"
        said = f"[{field}.value, {field}.selectionStart, {field}.selectionEnd, saved.length]"
        page.js(f"{field}.focus(); {field}.setSelectionRange(1, 1); {field}.click(); 0")
        self.assertEqual(page.js(said), ["08:00", 0, 2, 0], "a click in the hour picks the hour")
        page.key("ArrowUp", 38)
        self.assertEqual(page.js(said), ["09:00", 0, 2, 0], "↑: the hour up, nothing saved yet")
        page.js(f"{field}.setSelectionRange(4, 4); 0")
        page.key("ArrowDown", 40)
        self.assertEqual(page.js(said), ["09:59", 3, 5, 0], "↓ in the minutes: they wrap, the hour stays")
        page.key("Enter", 13)
        page.wait("saved.length === 1")
        self.assertEqual(page.js("saved[0]"), {"from": "09:59", "to": "19:00", "on": True})
        to = "pmBox.querySelector('#pmTo')"
        page.js(f"{to}.focus(); {to}.setSelectionRange(0, 0); 0")
        for _ in range(5):
            page.key("ArrowUp", 38)
        self.assertEqual(page.js(f"{to}.value"), "00:00", "past 23: 00")
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[{to}.value, saved.length]"), ["19:00", 1], "Escape: the one in force, nothing saved")
        page.js(f"{to}.setSelectionRange(0, 0); 0")
        page.key("ArrowDown", 40)
        page.js(f"{to}.blur(); 0")
        page.wait("saved.length === 2")
        self.assertEqual(page.js("saved[1].to"), "18:00", "leaving the field saves a stepped time")
        self.assertEqual(page.js("window.__errors || []"), [])

    def test_the_render_budgets(self):
        """The spec's budgets: the dashboard's render of its data ≤ 150 ms, a change to one component's slice ≤ 16 ms
        (one frame), the panel's render ≤ 80 ms."""
        page = self.dashboard()
        self.assertLessEqual(self.best(page, "render()"), 150)
        self.assertLessEqual(self.best(page, "store.put('repos', store.get('repos').map(r => Object.assign({}, r,"
                                             " {open: r.open + 1})))"), 16)
        panel = self.page("/panel", "!!state && document.body.classList.contains('panel')")
        self.assertLessEqual(self.best(panel, "render()"), 80)


    def test_a_ticket_is_needed_shows_under_its_story_row_with_three_buttons(self):
        """A ticket's session's ask (bin/newticket/needed.py): the gallery's states, then in My tickets under the row of its
        story; Open a ticket… posts to /api/newticket/needed/open and opens the New ticket panel with the chat it gives."""
        page = self.page("/gallery?only=ticketneeded", "document.querySelectorAll('.gstate').length > 0")
        state = lambda name, what: page.js(f"(f => {what})(document.querySelector('.gstate[data-state={json.dumps(name)}]'))")
        self.assertEqual(state("asks", "[...f.querySelectorAll('button')].map(b => b.textContent)"), ["Open a ticket…", "Chat about it", "Not needed"])
        self.assertEqual(state("asks", "f.querySelector('.tknk').textContent.trim()"), "A ticket is needed")
        self.assertEqual(state("asks", "getComputedStyle(f.querySelector('.tknk')).color"), page.colour("--amber"))
        self.assertIn("asked again", state("asked again", "f.querySelector('.tknk').textContent"))
        self.assertNotIn("asked again", state("asks", "f.querySelector('.tknk').textContent"))
        self.assertIn("open the chat", state("chat started", "f.textContent"))
        self.assertEqual(state("created", "[[...f.querySelectorAll('button')].map(b => b.textContent), f.querySelector('.tkndone').textContent.trim()]"),
                         [["hide"], "●API-221 created · API-204's session told the key hide"])
        self.assertEqual(state("created", "getComputedStyle(f.querySelector('.ok')).color"), page.colour("--green"))
        page = self.page("/gallery?only=mytickets", "document.querySelectorAll('.gstate').length > 0")
        page.js("window.posted = []; api.get = async () => ({ok: false}); 0")
        page.js("""(() => { const box = document.body.appendChild(document.createElement('div')); box.id = 'needbox';
          myTickets.draw(box, Object.assign({}, parts.mytickets.states["a ticket is needed under its story's row"],
            {onNeeded: async (what, body) => (posted.push([what, body]), {ok: true, chat: {id: 'c9'}})})); return 0; })()""")
        page.wait("!!document.querySelector('#needbox .tkneed')")
        self.assertEqual(page.js("document.querySelector('#needbox .tkrow[data-key=API-212]').nextElementSibling.className"), "tkneed",
                         "right under its story's row, the card closed")
        self.assertEqual(page.js("document.querySelectorAll('#needbox .tkneed').length"), 2)
        page.js("[...document.querySelectorAll('#needbox .tkneed button')].find(b => b.textContent === 'Open a ticket…').click(); 0")
        page.wait("!!document.querySelector('#needbox .tkpanel')")
        self.assertEqual(page.js("posted"), [["open", {"id": "ab12cd34", "how": "open"}]])
        self.assertEqual(page.js("document.querySelector('#needbox .tkpanel .cht').getAttribute('aria-label')"), "New ticket · about API-213")
        page.js("""api.get = async () => ({ok: true, chat: {id: 'ab12cd34', spec: 'New ticket', state: 'started', hold: '', view: '', buttons: {}},
          messages: [], live: null, noAnswer: false}); api.post = async () => ({ok: true}); 0""")
        page.wait("!!document.querySelector('#needbox .tkpanel .cht-head button.cht-link')")
        page.js("[...document.querySelectorAll('#needbox .tkpanel button')].find(b => b.textContent === 'End chat session').click(); 0")
        page.wait("!document.querySelector('#needbox .tkpanel')")
        self.assertEqual(page.js("document.querySelectorAll('#needbox .cht').length"), 0, "End chat closes the New ticket box")


    def test_the_ticket_groups_show_their_four_states_in_the_gallery(self):
        """My PRs grouped by ticket (ui/ticketgroups/): a ticket's PRs under one title line with its Jira link and count; a
        story's subtasks each a muted line with its PRs; a session without a PR with its card's words and "No PR yet",
        the one that waits for you first; PRs that name no ticket last under "No ticket"."""
        page = self.page("/gallery?only=ticketgroups", "document.querySelectorAll('.gstate').length > 0")
        state = lambda name, what: page.js(f"(f => {what})(document.querySelector('.gstate[data-state={json.dumps(name)}]'))")
        self.assertEqual(state("a ticket with two PRs", "[...f.querySelectorAll('.tgtitle > *')].map(e => e.textContent)"),
                         ["[API-7] Void a market", "API-7 ↗", "2 PRs"])
        self.assertEqual(state("a ticket with two PRs", "f.querySelector('.tgsay').textContent.trim()"), "You: 2 findings")
        self.assertEqual(state("a story and its subtasks", "[...f.querySelectorAll('.tgsub')].map(e => e.textContent.trim())"),
                         ["API-8 ↗ · Settle its bets", "API-9 ↗ · Tell its users"])
        self.assertEqual(state("a session without a PR", "[...f.querySelectorAll('.tgroup')].map(g => g.dataset.ticket)"), ["API-6", "API-7"])
        self.assertEqual(state("a session without a PR", "f.querySelector('.tgcard .byline').textContent.trim()"), "API-6 \u2197 \u00b7 No PR yet")
        self.assertEqual(state("a session without a PR", "f.querySelectorAll('.tgcard .mstrip').length"), 0, "no steps: no strip")
        self.assertEqual(state("a story card with a PR that waits for you", "[[...f.querySelectorAll('.tgcard .pstate > *')].map(e => e.textContent.trim()), f.querySelector('.tgcard .pstate').className]"),
                         [["You", "2 findings"], "pstate m-you"], "a PR row that waits for you speaks for the card, amber")
        self.assertIn("2 open \u00b7 2 merged", state("a story with merged PRs", "f.querySelector('.tgcard .byline').textContent"))
        self.assertEqual(state("no ticket", "[...f.querySelectorAll('.tgroup')].map(g => g.id)"), ["ticket-API-7", "ticket-none"])
        self.assertEqual(state("no ticket", "f.querySelector('#ticket-none .tgsay')"), None, "no sentence: it has no ticket")
        self.assertEqual(state("a ticket card that asks you", "[[...f.querySelectorAll('.tgcard .pstate > *')].map(e => e.textContent.trim()), f.querySelector('.tgcard .byline').textContent.trim(), "
                                "[...f.querySelectorAll('.tgcard .mstage')].map(e => e.querySelector('b').textContent + e.querySelector('.mfact').textContent), "
                                "f.querySelector('.answerbox'), f.querySelectorAll('.tgcard .tgchat ~ button, .tgcard .tchoices button').length]"),
                         [["You", "answer its question before the build."], "payments \u00b7 API-9 \u2197 \u00b7 No PR yet \u00b7 fully automatic \u00b7 My tickets \u203a",
                          ["Readdone", "Plan2 criteria", "Buildyours", "Test", "PR"], None, 0])
        self.assertEqual(state("a ticket card with two PRs", "[f.querySelectorAll('.tgprs-in .minecard').length, f.querySelectorAll('.tgcard .mstrip').length, "
                                "[...f.querySelectorAll('.tgcard > .cardbar button')].map(e => e.classList.contains('cbchat') ? 'Chat' : e.textContent.trim())]"),
                         [2, 0, ["Chat", "Open terminal", "Stop"]])

    def test_the_ticket_card_is_drawn_with_the_pr_cards_parts(self):
        """The maintainer, 2026-10-26: "wtf is this, I thought we have discussed consistency in fonts and sizes". The ticket
        card (ui/groupcard/) is drawn with the PR card's parts: its row (ui/prrow/), steps (ui/minestrip/) and bar
        (ui/cardbar/), so every role has the PR card's size; no pill; Chat and Open terminal blue links, Stop red."""
        page = self.page("/gallery?only=ticketgroups", "document.querySelectorAll('.gstate').length > 0")
        card = lambda what: page.js(f"(c => {what})(document.querySelector('.gstate[data-state=\"a ticket card that asks you\"] .tgcard'))")
        token = lambda name: page.js("(x => { x.style.fontSize = 'var(--%s)'; document.body.append(x); const s = getComputedStyle(x).fontSize; x.remove(); return s; })"
                                     "(document.createElement('i'))" % name)
        self.assertEqual(card("c.querySelectorAll('.tgrail, .tgrow, .tgbot, .tghead, .tgtitle, .tgmeta, a.tabjump').length"), 0, "no part of its own, no pill")
        self.assertEqual(card("[c.querySelectorAll(':scope > .top .prow').length, c.querySelectorAll(':scope > .mstrip').length, c.querySelectorAll(':scope > .cardbar').length]"),
                         [1, 1, 1])
        for what, name in [(".prow .title", "size-title"), (".byline", "size-small"), (".pstate .why", "size-body"), (".mstage > b", "size-body"),
                           (".mfact", "size-small"), (".mrhead", "size-title"), (".cardbar .linkbtn", "size-body")]:
            self.assertEqual(card(f"getComputedStyle(c.querySelector({json.dumps(what)})).fontSize"), token(name), what)
        self.assertEqual(card("[...c.querySelectorAll('.cardbar .linkbtn')].map(b => [b.classList.contains('cbchat') ? 'Chat' : b.textContent.trim(), b.classList.contains('danger')])"),
                         [["Chat", False], ["Open terminal", False], ["Stop", True]])
        self.assertEqual(card("getComputedStyle(c.querySelector('.cardbar .danger')).color"), page.js(
            "(x => { x.style.color = 'var(--red)'; document.body.append(x); const c = getComputedStyle(x).color; x.remove(); return c; })(document.createElement('i'))"),
                         "Stop is red")
        self.assertEqual(card("[c.querySelector('.byline a[href=\"#my-tickets/API-9\"]').textContent, c.querySelector('.byline a[href=\"#my-tickets/API-9\"]').className]"),
                         ["My tickets \u203a", "tglink"], "a plain link in the meta line")
        self.assertEqual(card("[getComputedStyle(c.querySelector('.prow .title')).whiteSpace, getComputedStyle(c.querySelector('.prow .title')).textOverflow]"),
                         ["nowrap", "ellipsis"], "one line, cut with an ellipsis")
        self.assertEqual(card("getComputedStyle(c.querySelector('.byline')).whiteSpace"), "normal", "the meta line wraps, never cut")

    def test_a_clean_row_is_never_amber_with_nothing_open(self):
        """Bug (2026-10-22): a row said amber "Nothing open" beside an open item. A failing check that is not required, or a
        gap in Review, Comments or Criteria, takes the word: "labeler failed", "Not ready"."""
        page = self.dashboard()
        clean = "{number: 7, current: true, review: {reviewedAt: '2026-10-06T10:00:00Z', findings: [{id: 'f1', mark: 'done', severity: 'minor'}]}"
        word = lambda extra: page.js(f"(s => [s.word, s.colour])(mineState(Object.assign({clean}}}, {extra})))")  # noqa: E731
        self.assertEqual(word("{}"), ["Nothing open", "green"])
        self.assertEqual(word("{ci: {state: 'amber', failing: [{name: 'labeler', required: false}]}}"), ["Nothing open", "green"],
                         "a check that is not required never takes the word")
        self.assertEqual(word("{ci: {state: 'amber', failing: [{name: 'a', required: false}, {name: 'b', required: false}]}}"),
                         ["Nothing open", "green"])
        gap = "{ready: {ready: false, approval: true, missing: [{point: 3, kind: 'criteria', say: 'AC 9 partly \u00b7 you', owner: 'you'}]}}"
        self.assertEqual(word(gap), ["Not ready", "amber"])
        stuck = "{thread: {owners: {c1: {kind: 'review stuck', since: new Date(Date.now() - 22 * 60000).toISOString()}}}}"
        self.assertEqual(word(stuck), ["Stuck 22 min", "red"], "a session stuck over a calm card: its word, not \"Nothing open\"")
        self.assertEqual(word("{ready: {ready: false, approval: true, missing: [{point: 6, kind: 'running', say: 'test running', owner: 'GitHub'}]}}"),
                         ["Nothing open", "green"], "a check that runs is not a gap in the review")

    def test_plan_met_takes_the_reviews_partly(self):
        """Bug (2026-10-22): "Plan 12 criteria, 12 met" while the review said AC 9 was partly met."""
        page = self.page("/gallery?only=ticketgroups", "document.querySelectorAll('.gstate').length > 0")
        done = [{"text": f"Criterion {n}", "status": "done"} for n in range(1, 13)]
        acs = lambda *verdicts: json.dumps([{"pr": {"ticket": "API-9", "number": 1, "review": {"acs": [{"ac": str(n), "verdict": v} for n, v in enumerate(verdicts, 1)]}},
                                              "s": {"colour": "green"}}])  # noqa: E731
        tickets = json.dumps({"API-9": {"running": True, "title": "T", "url": "#", "card": {"steps": [], "criteria": done, "prs": {}, "repo": {}}}})
        fold = lambda shown: page.js(f"(d => (d.innerHTML = ticketGroups.html({shown}, {tickets}, () => '', false), d.querySelector('.unfold').textContent.trim()))"  # noqa: E731
                                     "(document.createElement('div'))")
        self.assertEqual(fold(acs("met", "partly")), "12 criteria, 11 met \u00b7 1 partly \u00b7 Show")
        self.assertEqual(fold(acs("partly", "missed", "met")), "12 criteria, 10 met \u00b7 1 partly \u00b7 1 missed \u00b7 Show")
        self.assertEqual(fold(acs("met")), "12 criteria, 12 met \u00b7 Show", "nothing partly: as before")
        twice = json.dumps([{"pr": {"ticket": "API-9", "number": n, "review": {"acs": [{"ac": "9", "verdict": "partly"}]}}, "s": {"colour": "green"}} for n in (1, 2)])
        self.assertEqual(fold(twice), "12 criteria, 11 met \u00b7 1 partly \u00b7 Show", "two PRs on one criterion count it once")

    def test_a_wait_marks_row_line_is_one_short_line(self):
        """Bug (2026-10-22): the row's line printed the five-line reason of a wait mark; the rest is behind the hover and the Waits part."""
        page = self.dashboard()
        what = "The ops PR committed in another session waits for the go to push.\nThe reviewer asks to merge it first, then this one, after the ops team has looked at the rollout plan."
        mark = json.dumps({"who": "Lena", "what": what, "ticket": "API-3", "by": "you", "at": "2026-10-06T10:00:00Z", "link": ""})
        got = page.js(f"(s => [s.line, s.title.startsWith({json.dumps(what)}), s.word])(waitMark.over({{wait: {{mark: {mark}}}}}, {{}}))")
        self.assertEqual(got, ["The ops PR committed in another session waits for the go to\u2026", True, "Waits for Lena"])

    def test_the_ticket_chat_shows_its_three_states_in_the_gallery(self):
        """The Ticket chat in a ticket's group (ui/ticketchat/): the closed row with what waits for you in amber; an open chat
        with a plan card and its Build it, no End chat (it borrows the ticket's session); with no session the box says why
        and Send is off."""
        page = self.page("/gallery?only=ticketchat", "document.querySelectorAll('.gstate').length > 0")
        state = lambda name, what: page.js(f"(f => {what})(document.querySelector('.gstate[data-state={json.dumps(name)}]'))")
        self.assertEqual(state("closed, waiting for you", "[f.querySelector('.tgchat-k').textContent, f.querySelector('.tgchat-line.waits').textContent, f.querySelector('.cht')]"),
                         ["Chat", "Which states count as void: only Voided, or Cancelled too?", None])
        self.assertEqual(state("open, with a plan", "[f.querySelector('.cht-card .cht-k').textContent, f.querySelector('.cht-acts button').textContent, "
                                                   "f.querySelectorAll('.cht-head button').length, f.querySelector('.cht textarea').disabled]"),
                         ["The plan · API-7", "Build it", 0, False])
        self.assertEqual(state("no session", "[f.querySelector('.cht textarea').placeholder, f.querySelector('.cht textarea').disabled, "
                                             "f.querySelector('.cht-bar .primary').disabled]"),
                         ["No session runs for this ticket", True, True])


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class ReposSwitch(unittest.TestCase):
    """The Repos list's switch as Components draws it, in a sandbox of its own: its press saves the repo's Automatic
    review, and a Components test after it would read it."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        installed = self.box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        _, self.base, self.token, _ = self.box.serve(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    page, dashboard = Components.page, Components.dashboard

    def test_the_repos_list_renders_only_its_own_changes_and_a_refused_switch_goes_back(self):
        """The Repos list is the first component: the page's read puts its slice in the store; an unchanged slice
        renders nothing, a changed one only the list; a switch the server refuses shows the server's state again."""
        page = self.dashboard()
        name = page.js("document.querySelector('#repoList input[data-auto-repo]').dataset.autoRepo")
        box = f"document.querySelector('#repoList input[data-auto-repo=\"{name}\"]')"
        repo = f"state.repos.find(r => r.name === {name!r})"
        # one call each: the page's own read cannot come in between
        self.assertEqual(page.js(f"window.draws = 0; store.subscribe('repos', () => draws++); draws = 0; render(); render();"
                                 f" const same = draws; {repo}.autoReview = false; render();"
                                 f" const changed = draws, shown = {box}.checked; {repo}.autoReview = true; render();"
                                 f" [same, changed, shown, draws]"), [0, 1, False, 2],
                         "the same slice renders nothing; a changed one renders, at once (a test reads the new DOM)")
        page.js("window.realPost = api.post; api.post = async () => ({ok: false, message: 'refused'}); 0")
        self.addCleanup(lambda: page.js("api.post = realPost; 0"))
        before = page.js(f"{box}.focus(); draws")
        page.click(f'#repoList input[data-auto-repo="{name}"]')
        page.wait(f"draws > {before} && {box}.checked === true")
        self.assertEqual(page.js("document.activeElement.dataset.autoRepo"), name, "the switch keeps the focus")
        page.js("api.post = realPost; 0")
        page.click(f'#repoList input[data-auto-repo="{name}"]')
        page.wait(f"{repo}.autoReview === false")
        self.assertFalse(page.js(f"{box}.checked"))


if __name__ == "__main__":
    unittest.main()
