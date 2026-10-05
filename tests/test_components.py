"""The dashboard's components (dashboard/ui/) in headless Chrome: the gallery (GET /gallery) shows each one in every
state and every theme with no error, no cut text and readable colours; the Repos list re-renders only when its slice
changes and puts back a switch the server refused; the render budgets. Skipped without Google Chrome."""
import os
import re
import sys
import unittest
import urllib.error
import urllib.request

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

with open(os.path.join(REPO, "dashboard", "common.js"), encoding="utf-8") as source:
    THEMES = re.findall(r'\{id: "([a-z]+)", name:', re.search(r"const THEMES = \[(.*?)\n\];", source.read(), re.S).group(1))
TRIES = 10                                               # a budget takes the best of this many: a busy Mac pauses

# Per state: the problems found in it, as text. A cut text: a box whose content is wider than it. A colour below 4.5
# against the first background under it (3 for bold text from 18.66 px, as WCAG's large text).
PROBLEMS = """[...document.querySelectorAll('.gstate')].flatMap(figure => {
  const where = figure.closest('section').dataset.part + ' · ' + figure.dataset.state, found = [];
  const rgb = text => (text.match(/[\\d.]+/g) || []).map(Number);
  const lum = ([r, g, b]) => [r, g, b].map(v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const under = el => { for (; el; el = el.parentElement) { const style = getComputedStyle(el), c = rgb(style.backgroundColor);
    if (c.length === 3 || c[3] > 0) return c;
    const stop = style.backgroundImage.match(/rgba?\\([^)]*\\)/);   // a gradient (a theme's --primary-bg): its first colour
    if (stop) return rgb(stop[0]); } return [255, 255, 255]; };
  for (const el of figure.querySelectorAll('div *, div')) {
    const style = getComputedStyle(el);
    if (style.display !== 'inline' && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1)
      found.push(where + ': cut: ' + el.className + ' ' + el.textContent.trim().slice(0, 40));
    const text = [...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
    if (!text || style.visibility === 'hidden') continue;
    const [a, b] = [lum(rgb(style.color)), lum(under(el))].sort((x, y) => y - x), ratio = (a + 0.05) / (b + 0.05);
    const large = parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700;
    if (ratio < (large ? 3 : 4.5)) found.push(where + ': contrast ' + ratio.toFixed(2) + ': ' + el.textContent.trim().slice(0, 40));
  }
  return found;
})"""


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Components(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        _, cls.base, cls.token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    def page(self, path, ready):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(f"{self.base}{path}{'&' if '?' in path else '?'}t={self.token}")
        page.wait(ready)
        return page

    def dashboard(self):
        return self.page("/", "document.querySelectorAll('#repoList .repo-line').length > 1 && !!state")

    def test_the_gallery_shows_every_state_of_every_component_in_every_theme(self):
        """The spec: a test renders the gallery in every theme and fails on a console error, a cut text or a
        contrast below the limit. A component is not done without its states there."""
        page = self.page("/gallery", "document.querySelectorAll('.gstate').length > 0")
        shown = page.js("Object.fromEntries([...document.querySelectorAll('#gallery section')]"
                        ".map(s => [s.dataset.part, [...s.querySelectorAll('.gstate')].map(f => f.dataset.state)]))")
        self.assertEqual(shown, page.js("Object.fromEntries(Object.entries(parts).map(([n, p]) => [n, Object.keys(p.states)]))"))
        self.assertIn("repos", shown)
        for theme in THEMES:
            with self.subTest(theme=theme):
                page.open(f"{self.base}/gallery?t={self.token}&theme={theme}")
                page.wait(f"document.documentElement.dataset.theme === {theme!r} && document.querySelectorAll('.gstate').length > 0")
                self.assertEqual(page.js("window.__errors"), [])
                self.assertEqual(page.js(PROBLEMS), [])
        page.js("const c = document.querySelector('.gstate .repo-line .count'); c.style.color = getComputedStyle(c).backgroundColor"
                " === 'rgba(0, 0, 0, 0)' ? getComputedStyle(c.closest('.panel')).backgroundColor : 'red'; 0")
        self.assertTrue(any("contrast 1.00" in problem for problem in page.js(PROBLEMS)), "the check sees a bad colour")

    def test_the_gallery_shows_one_component_and_only_on_the_mac(self):
        page = self.page("/gallery?only=repos", "document.querySelectorAll('.gstate').length > 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#gallery section')].map(s => s.dataset.part)"), ["repos"])
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"none\"] .repo-line')].map(e => e.textContent)"),
                         ["No repos"])
        with self.assertRaises(urllib.error.HTTPError) as refused:
            urllib.request.urlopen(f"{self.base}/gallery?t=wrong", timeout=30)
        self.assertEqual(refused.exception.code, 403, "the token, as every page")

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

    def test_the_repos_slice(self):
        """The rows the list shows: one repo's tab or all, the ones with an error first, "as of" only when stale."""
        page = self.page("/gallery?only=repos", "document.querySelectorAll('.gstate').length > 0")
        rows = page.js("repoList.slice([{name: 'a', url: 'u', prs: [{}, {}], asOf: '2026-10-03T12:00:00Z'},"
                       " {name: 'b', error: 'HTTP 502', stale: true, asOf: '2026-10-03T12:00:00Z', autoReview: false}],"
                       " null, iso => 'at ' + iso.slice(11, 16))")
        self.assertEqual(rows, [{"name": "b", "url": "", "error": "HTTP 502", "open": 0, "asOf": "at 12:00", "autoReview": False,
                                 "autoRebase": True, "rebasing": False},
                                {"name": "a", "url": "u", "error": "", "open": 2, "asOf": "", "autoReview": True,
                                 "autoRebase": True, "rebasing": False}])
        self.assertEqual(page.js("repoList.slice([{name: 'a'}, {name: 'b'}], 'b', String).map(r => r.name)"), ["b"])

    def test_the_cover_says_why_only_when_something_is_wrong(self):
        """Item: back after a minute away, the grey cover ("Reading GitHub…") sat over both columns for the ~15 s of the
        read the return started, every time. Now (ui/cover/, plain functions of the state and the clock): a page shown
        again with old cards keeps them sharp (Checking… while its read runs and for its first 30 s, then "data from");
        the cover only for no read for 2 min while it shows, a failed read, the server down or an update."""
        page = self.page("/gallery?only=repos", "typeof cover === 'object'")
        page.js("window.at = Date.parse('2026-10-06T12:00:00Z'); window.iso = s => new Date(at - s * 1000).toISOString();"
                " window.fresh = (state, shown) => cover.freshness(state, Object.assign({now: at, shownAt: at, stale: 120}, shown));"
                " window.facts = (state, shown) => cover.facts(state, Object.assign({now: at, shownAt: at, stale: 120,"
                " when: () => '11:57', ago: () => '3 min ago'}, shown)); 0")
        old, reading = "{fetchedAt: iso(180)}", "{fetchedAt: iso(180), reading: {since: iso(10)}}"
        for name, state, shown, said in (("fresh cards", "{fetchedAt: iso(20)}", "{}", "current"),
                                         ("no read yet", "{}", "{}", "current"),
                                         ("shown again, its read runs", reading, "{shownAt: at - 5000}", "checking"),
                                         ("shown again, its read not begun", old, "{shownAt: at - 5000}", "checking"),
                                         ("shown 1 min ago, its read runs", reading, "{shownAt: at - 60000}", "checking"),
                                         ("shown 1 min ago, no read runs", old, "{shownAt: at - 60000}", "old"),
                                         ("no read for 2 min while shown", old, "{shownAt: at - 130000}", "stuck"),
                                         ("a read that runs past 2 min", reading, "{shownAt: at - 130000}", "stuck")):
            with self.subTest(name):
                self.assertEqual(page.js(f"fresh({state}, {shown})"), said)
        self.assertIsNone(page.js(f"facts({reading}, {{shownAt: at - 5000}})"), "shown again, its read runs: no cover")
        self.assertIsNone(page.js(f"facts({old}, {{shownAt: at - 60000}})"), "the chip says data from; no cover")
        self.assertEqual(page.js(f"facts({reading}, {{shownAt: at - 130000}})"),
                         {"line": "Waiting for GitHub", "sub": "last read 11:57 (3 min ago)", "retry": True}, "stuck")
        failed = ("{fetchedAt: iso(20), repos: [{error: 'dial tcp: i/o timeout'}], readAt: iso(5), readEvery: 20,"
                  " github: {kind: 'offline', hosts: ['github.example.com'], asOf: iso(180)}}")
        self.assertEqual(page.js(f"facts({failed}, {{}})"),
                         {"line": "Can't reach github.example.com · VPN or network?",
                          "sub": "trying again in 15 s · last read 11:57 (3 min ago)", "retry": True}, "a failed read: at once")
        self.assertEqual(page.js("facts({fetchedAt: iso(20)}, {down: true, downSince: at - 5000, lastOk: at - 5000})"),
                         {"line": "The dashboard is restarting…", "sub": "page not updated since 11:57", "spin": True})
        self.assertEqual(page.js("facts({fetchedAt: iso(20)}, {down: true, downSince: at - 31000, lastOk: at - 31000, inApp: true})"),
                         {"line": "The dashboard stopped", "sub": "Open the app again: this page reconnects by itself.", "log": True})
        self.assertEqual(page.js(f"facts(Object.assign({reading}, {{update: {{installing: {{version: 'v9.9.9', app: true}}}}}}), {{}})"),
                         {"line": "Updating to v9.9.9", "sub": "the app restarts by itself to finish", "spin": True})

    def test_the_page_shell_draws_the_frame_and_its_tabs(self):
        """The page shell (ui/shell/): the frame is drawn before the page's script looks anything up, in the page's
        order, with the page's title; the tabs are its live part: an unchanged slice draws nothing, a click chooses a
        tab and keeps its button (and the focus), only the classes move."""
        page = self.dashboard()
        self.assertEqual(page.js("[...$('page').children].map(e => e.id || e.className)"),
                         ["", "controls", "offStrip", "pauseNote", "banner", "panelTool", "panelStatus", "poffline",
                          "panelBody", "panelErrView", "tabrow", "grid", "panelFoot"])
        self.assertEqual(page.js("[$('page').firstElementChild.tagName, $('title').textContent === document.title]"), ["HEADER", True])
        name = page.js("state.repos[0].name")
        selector = f'[data-tab="{name}"]'
        self.assertEqual(page.js(f"window.tabDraws = 0; store.subscribe('tabs', () => tabDraws++); tabDraws = 0; render();"
                                 f" const same = tabDraws, button = document.querySelector({selector!r}); button.focus(); button.click();"
                                 f" [same, tab, button.isConnected, document.activeElement === button, button.className,"
                                 f" document.querySelector('[data-tab=\"all\"]').className, location.hash]"),
                         [0, name, True, True, "tab on", "tab", "#" + name])

    def test_the_tabs_slice(self):
        """All first, then the repos with an error before the others, then My PRs (none in the panel); each with its
        count of your turn, an error's mark, My PRs its findings."""
        page = self.page("/gallery?only=shell", "document.querySelectorAll('.gstate').length > 0")
        tabs = page.js("pageShell.slice({repos: [{name: 'a', prs: [{turn: 'me'}, {turn: 'them'}]}, {name: 'b', error: 'HTTP 502'}],"
                       " all: [{turn: 'me'}], chosen: 'a', mineTab: ':mine', findings: 2})"
                       ".map(t => [t.key, t.label, t.on, t.err, t.mine, t.findings])")
        self.assertEqual(tabs, [["all", "All ", False, True, 1, 0], ["b", "b ", False, True, 0, 0], ["a", "a ", True, False, 1, 0],
                                [":mine", "My PRs ", False, False, 0, 2]])
        self.assertEqual(page.js("pageShell.slice({repos: [], all: [], chosen: 'all', mineTab: '', findings: 0}).map(t => t.key)"),
                         ["all"], "the panel: no My PRs")
        self.assertEqual(page.js("[...document.querySelectorAll('.gstate[data-state=\"an error\"] .tab')].map(t => t.textContent)"),
                         ["All !2", "web !", "api ", "My PRs"])

    def best(self, page, code):
        """The fastest of TRIES runs of code, in ms, each its own call: a busy moment of the Mac misses only some."""
        return min(page.js(f"(() => {{ const t = performance.now(); {code}; return performance.now() - t; }})()")
                   for _ in range(TRIES))

    def test_the_render_budgets(self):
        """The spec's budgets: the dashboard's render of its data ≤ 150 ms, a change to one component's slice ≤ 16 ms
        (one frame), the panel's render ≤ 80 ms."""
        page = self.dashboard()
        self.assertLessEqual(self.best(page, "render()"), 150)
        self.assertLessEqual(self.best(page, "store.put('repos', store.get('repos').map(r => Object.assign({}, r,"
                                             " {open: r.open + 1})))"), 16)
        panel = self.page("/panel", "!!state && document.body.classList.contains('panel')")
        self.assertLessEqual(self.best(panel, "render()"), 80)


if __name__ == "__main__":
    unittest.main()
