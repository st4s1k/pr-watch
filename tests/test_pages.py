"""The pages themselves. Every theme's colours are checked from ui/tokens.css (no browser). The rest runs the dashboard
and the setup page in headless Chrome (tests/browser.py) against a sandbox server: the check presets (through the
fake launchctl), the header's chip and watch owner, the automatic-review hours, Buy me a coffee, Recent's pages,
Settings with an older config, its Save after a change and its fields that break a rule, the team presets (the
setup page's Your team box, Settings' Apply a team preset… and Team presets…), the setup page's Cancel, the Errors
panel with its Health section and toasts, the Activity panel, the themes, the header and the controls row on one
line (the links in the tabs row), the update dialog and What's new, the page with browser storage off, and the README
pictures (docs/development/make-screenshots.sh, once for real). Without Google Chrome those are skipped. An error
this process reports itself is announced to a file in its own temp folder, never on the screen."""
import base64
import contextlib
import json
import os
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import browser  # noqa: E402
import pngread  # noqa: E402
import prwatch  # noqa: E402
from sandbox import Sandbox, set_clock  # noqa: E402
from zone import local_zone  # noqa: E402

CSS = os.path.join(REPO, "dashboard", "common.css")
TOKENS = os.path.join(REPO, "dashboard", "ui", "tokens.css")   # every theme's colours
STORAGE_OFF = ("Object.defineProperty(window, 'localStorage', {configurable: true,"
               " get() { throw new DOMException('The operation is insecure.', 'SecurityError'); }});")


# ---------- colours: every theme readable ----------

def themes():
    """{"light": {"--bg": "#f4f5f7", ...}, "dark (auto)": ..., "dark": ..., "githublight": ..., "githubdark": ...,
    "ocean": ..., "cosmic": ..., "steampunk": ..., "spring": ..., "springnight": ...}, from the blocks that follow a
    "/* theme: <name> */" comment in ui/tokens.css."""
    with open(TOKENS) as source:
        text = source.read()
    found = {}
    for name, block in re.findall(r"/\* theme: ([a-z ()]+) \*/\s*[^{]*\{([^}]*)\}", text):
        found[name] = dict(re.findall(r"(--[a-z-]+):\s*([^;]+);", block))
    return found


def rgb(colour):
    colour = colour.strip().lstrip("#")
    return tuple(int(colour[i:i + 2], 16) for i in (0, 2, 4))


def luminance(colour):
    def channel(value):
        value /= 255
        return value / 12.92 if value <= 0.03928 else ((value + 0.055) / 1.055) ** 2.4
    r, g, b = (channel(c) for c in rgb(colour))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(one, two):
    high, low = sorted((luminance(one), luminance(two)), reverse=True)
    return (high + 0.05) / (low + 0.05)


def rules(prefix):
    """[(selectors, body)] of the common.css rules whose every selector starts with the prefix."""
    with open(CSS) as source:
        text = re.sub(r"/\*.*?\*/", "", source.read(), flags=re.S)
    found = []
    for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
        names = [name.strip() for name in selectors.split(",")]
        if all(name.startswith(prefix) for name in names):
            found.append((names, body))
    return found


def lit(glow, under):
    """The colour an rgba(r,g,b,a) glow makes over a solid colour."""
    r, g, b, alpha = re.match(r"rgba\((\d+),(\d+),(\d+),(\.\d+)\)", glow).groups()
    return "#" + "".join(f"{round(float(alpha) * int(top) + (1 - float(alpha)) * low):02x}"
                         for top, low in zip((r, g, b), rgb(under)))


def hexed(css):
    """What Chrome reports, "rgb(255, 255, 255)" or a color-mix()'s "color(srgb 1 1 1)" (channels 0 to 1), as "#ffffff".
    Read as rgb(), a color-mix() would be black."""
    values = re.findall(r"[\d.]+", css)[:3]
    if css.startswith("color(srgb"):
        return "#" + "".join(f"{round(float(value) * 255):02x}" for value in values)
    return "#" + "".join(f"{int(float(value)):02x}" for value in values)


def brightened(colour, factor):
    """A colour under filter: brightness(factor), which scales each channel."""
    return "#" + "".join(f"{min(255, round(value * factor)):02x}" for value in rgb(colour))


def hover_brightness(name):
    """The brightness filter a filled button gets under the mouse in a theme (its --btn-hover token in ui/tokens.css):
    the theme's own, or the plain one."""
    with open(TOKENS) as source:
        text = re.sub(r"/\*.*?\*/", "", source.read(), flags=re.S)
    for selector in (f':root[data-theme="{name}"] button', "button"):
        for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
            found = re.search(r"--btn-hover:\s*brightness\(([\d.]+)\)", body)
            if selector in [piece.strip() for piece in selectors.split(",")] and found:
                return float(found.group(1))
    return 1.0


def page_colours(name):
    """Every colour of a theme's own page (its ':root[data-theme="<name>"] body' rule): each stop of its linear
    gradient, and each wide glow (a radial gradient's rgba colour, 100px or more: not a star) at its strongest over
    each stop."""
    [(_, page)] = rules(f':root[data-theme="{name}"] body')
    stops = re.findall(r"#[0-9a-fA-F]{6}", re.search(r"linear-gradient\(([^)]*)\)", page).group(1))
    glows = [glow for size, glow in re.findall(r"radial-gradient\(([\d.]+)px[^,]*,\s*(rgba\([^)]*\))", page)
             if float(size) >= 100]
    assert len(stops) >= 2 and glows, page
    return stops + [lit(glow, stop) for glow in glows for stop in stops]


def band():
    """The colours of Ocean Breeze's header band: its --band-from and --band-to tokens (the header paints them as a
    gradient in its border-image, common.css)."""
    with open(TOKENS) as source:
        text = re.sub(r"/\*.*?\*/", "", source.read(), flags=re.S)
    found = [body for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text)
             if [name.strip() for name in selectors.split(",")] == [':root[data-theme="ocean"]'] and "--band-from" in body]
    assert len(found) == 1, found
    return [re.search(rf"--band-{end}:\s*(#[0-9a-fA-F]{{6}})", found[0]).group(1) for end in ("from", "to")]


def pixel(page, x, y):
    """The colour on screen at one point of the window, as "#rrggbb": a one-pixel screenshot, read from its PNG."""
    png = base64.b64decode(page.call("Page.captureScreenshot", {"format": "png", "clip": {
        "x": x, "y": y, "width": 1, "height": 1, "scale": 1}})["data"])
    return "#%02x%02x%02x" % pngread.pixels(png)[0][0]


# every theme with colours of its own (an Auto shows its family's Light or Dark), in the pickers' order
THEMES = ("light", "dark", "githublight", "githubdark", "spring", "springnight", "ocean", "cosmic", "steampunk")
AUTOS = {"auto": ("light", "dark"), "githubauto": ("githublight", "githubdark"), "springauto": ("spring", "springnight")}
OLD_THEMES = ("auto", "light", "dark", "ocean", "cosmic", "steampunk", "spring", "springnight")   # kept in ui.json before families
READ_FAILED = " state.repos = state.repos.map(r => Object.assign({}, r, {error: 'HTTP 500'}));"   # the check read no repo
NEAR = r"(?:yesterday |tomorrow )?\d\d:\d\d"          # a time minutes ago or ahead: its day said near midnight

# (text, on background): 4.5 is WCAG AA for text; the focus ring needs 3 against what it sits on
TEXT_PAIRS = [("--text", "--bg"), ("--text", "--panel"), ("--text", "--grey-bg"), ("--muted", "--panel"),
              ("--muted", "--bg"), ("--muted", "--grey-bg"), ("--grey", "--grey-bg"), ("--blue", "--panel"),
              ("--blue", "--bg"), ("--blue", "--blue-bg"), ("--amber", "--amber-bg"), ("--amber", "--panel"),
              ("--green", "--green-bg"), ("--green", "--panel"), ("--red", "--red-bg"), ("--red", "--panel"),
              ("--me", "--me-bg"), ("--me", "--panel"), ("--me", "--bg"), ("--hl", "--hl-bg"), ("--hl", "--panel"),
              ("--on-green", "--green"), ("--on-red", "--red"), ("--on-me", "--me"),
              ("--on-primary", "--primary-ink"), ("--merged", "--panel")]


class Colours(unittest.TestCase):
    def test_every_theme_has_every_token_and_both_darks_match(self):
        found = themes()
        self.assertEqual(sorted(found), sorted(THEMES + ("dark (auto)",)))
        names = set(found["light"])
        for name, tokens in found.items():
            self.assertEqual(set(tokens), names, name)
        self.assertEqual(found["dark (auto)"], found["dark"], "Auto's dark and the Dark theme drifted apart")

    def test_a_colour_as_chrome_reports_it_reads_as_its_own_hex(self):
        """A color-mix() (--title, --well) comes as "color(srgb …)", its channels 0 to 1: read as rgb() it was black,
        and the pager's page in the Activity tab read 1:1."""
        self.assertEqual(hexed("rgb(22, 24, 29)"), "#16181d")
        self.assertEqual(hexed("color(srgb 0.159373 0.166588 0.2)"), "#292a33")
        self.assertEqual(hexed("color(srgb 1 1 1 / 0.5)"), "#ffffff")

    def test_text_is_readable_in_every_theme(self):
        for name, tokens in themes().items():
            for text, background in TEXT_PAIRS:
                with self.subTest(theme=name, pair=f"{text} on {background}"):
                    self.assertGreaterEqual(contrast(tokens[text], tokens[background]), 4.5)
            hover = hover_brightness(name)                # under the mouse the filter scales the text and the fill
            for stop in re.findall(r"#[0-9a-fA-F]{6}", tokens["--primary-bg"]):   # a filled button: every colour
                with self.subTest(theme=name, pair=f"--on-primary on {stop}"):
                    self.assertGreaterEqual(contrast(tokens["--on-primary"], stop), 4.5)
                with self.subTest(theme=name, pair=f"--on-primary on {stop}, hover x{hover}"):
                    self.assertGreaterEqual(contrast(brightened(tokens["--on-primary"], hover),
                                                     brightened(stop, hover)), 4.5)
            for background in ("--panel", "--bg"):
                with self.subTest(theme=name, pair=f"--focus on {background}"):
                    self.assertGreaterEqual(contrast(tokens["--focus"], tokens[background]), 3)

    def test_a_ticket_cards_wash_keeps_its_text_readable_at_its_strongest_spot(self):
        """--surface-ticket's first stop (a hue mixed into --panel) is where the card is darkest: the title, text,
        muted text, links and owner words (--blue 62 % into --text) must keep 4.5:1 there."""
        def mixed(one, two, share):
            return "#%02x%02x%02x" % tuple(round(a * share + b * (1 - share)) for a, b in zip(rgb(one), rgb(two)))
        for name, tokens in themes().items():
            hue, share = re.search(r"color-mix\(in srgb, var\((--[a-z-]+)\) ([\d.]+)%, var\(--panel\)\)",
                                   tokens["--surface-ticket"]).groups()
            stop = mixed(tokens[hue], tokens["--panel"], float(share) / 100)
            title = tokens.get("--title", "")          # a mix in the shared block reads as --text
            title = title if re.fullmatch(r"#[0-9a-fA-F]{6}", title) else tokens["--text"]
            for word, colour in (("--title", title), ("--text", tokens["--text"]), ("--muted", tokens["--muted"]),
                                 ("--blue", tokens["--blue"]),
                                 ("owner", mixed(tokens["--blue"], tokens["--text"], .62))):
                with self.subTest(theme=name, pair=f"{word} on the wash"):
                    self.assertGreaterEqual(contrast(colour, stop), 4.5)

    def test_every_theme_has_its_family_icon_and_swatch(self):
        """Every theme belongs to a family and has a mode; a family with Light and Dark has Auto too, one with one
        mode has no Auto. The header's button shows the mode's icon (sun, moon, half moon), the pickers its swatch."""
        with open(os.path.join(REPO, "dashboard", "theme.js")) as source:
            script = source.read()
        with open(TOKENS) as source:
            tokens = source.read()
        listed = re.findall(r'\{id: "([a-z]+)", name: "[^"]+", family: "([a-z]+)", mode: "(light|dark|auto)"\}',
                            re.search(r"const THEMES = \[(.*?)\n\];", script, re.S).group(1))
        families = re.findall(r'\{id: "([a-z]+)", name:', re.search(r"const THEME_FAMILIES = \[(.*?)\n\];", script, re.S).group(1))
        self.assertEqual(families, ["plain", "github", "spring", "ocean", "cosmic", "steampunk"])
        self.assertEqual(sorted(theme for theme, _, mode in listed if mode != "auto"), sorted(THEMES))
        self.assertEqual({theme: (family, mode) for theme, family, mode in listed if mode == "auto"},
                         {theme: (family, "auto") for theme, family in (("auto", "plain"), ("githubauto", "github"),
                                                                        ("springauto", "spring"))})
        for family in families:
            modes = [mode for _, of, mode in listed if of == family]
            with self.subTest(family=family):
                self.assertIn(modes, (["light", "dark", "auto"], ["light"], ["dark"]))
        icons = re.search(r"const THEME_ICON = \{(.*?)\n\};", script, re.S).group(1)
        for theme, family, mode in listed:
            with self.subTest(theme=theme):
                self.assertRegex(icons, rf"\n  {mode}: '<svg ")
                if mode != "auto":
                    self.assertRegex(tokens, rf"--sw-{theme}: ")

    def test_the_header_shows_the_mode_and_settings_is_a_cog(self):
        """The theme button is a sun, a moon or Auto's half moon in every family (GitHub's was the app's own
        pull-request glyph); Settings is a toothed cog, not a circle with rays like the sun."""
        with open(os.path.join(REPO, "dashboard", "theme.js")) as source:
            script = source.read()
        icons = re.search(r"const THEME_ICON = \{(.*?)\n\};", script, re.S).group(1)
        self.assertEqual(re.findall(r"\n  (\w+): '<svg ", icons), ["auto", "light", "dark"])
        self.assertIn("THEME_ICON[theme.mode]", script)
        for path in ("dashboard/ui/shell/shell.js", "dashboard/index.html"):
            with open(os.path.join(REPO, path)) as source:
                text = source.read()
            with self.subTest(path=path):
                self.assertRegex(text, r'<circle cx="8" cy="8" r="2\.1"/>(\'\s*\+ \')?<path d="M6\.88 3\.13')
                self.assertNotIn("M8 1.5v2M8 12.5v2", text)

    def page_is_readable(self, name):
        """A theme that paints its own page: section titles, muted lines, links and "your turn" sit on it, so each
        passes 4.5 on every colour of it (page_colours)."""
        tokens = themes()[name]
        for background in page_colours(name):
            for text in ("--text", "--muted", "--me", "--blue"):
                with self.subTest(theme=name, pair=f"{text} on {background}"):
                    self.assertGreaterEqual(contrast(tokens[text], background), 4.5)
            with self.subTest(theme=name, pair=f"--focus on {background}"):   # a ring on the page itself
                self.assertGreaterEqual(contrast(tokens["--focus"], background), 3)

    def test_cosmic_sky_keeps_the_headings_readable(self):
        """The sky's gradient, also under the faint violet glows."""
        self.page_is_readable("cosmic")

    def test_ocean_page_keeps_the_headings_readable(self):
        """Light sky blue to sea foam, also under the teal glow."""
        self.page_is_readable("ocean")

    def test_steampunk_page_keeps_the_headings_readable(self):
        """Gunmetal, also under the brass and verdigris glows."""
        self.page_is_readable("steampunk")

    def test_spring_pages_keep_the_headings_readable(self):
        """Spring's grey-green and Spring Night's night grey, also under their green glows."""
        self.page_is_readable("spring")
        self.page_is_readable("springnight")

    def test_steampunk_buttons_stay_off_white_under_the_mouse(self):
        """Under the mouse the filter scales a filled button's text and fill: Steampunk's own hover darkens, so
        neither gets any lighter, and none of it passes its text, the theme's lightest colour."""
        tokens, hover = themes()["steampunk"], hover_brightness("steampunk")
        self.assertLessEqual(hover, 1)
        for colour in [tokens["--on-primary"]] + re.findall(r"#[0-9a-fA-F]{6}", tokens["--primary-bg"]):
            with self.subTest(colour=colour):
                self.assertLessEqual(luminance(brightened(colour, hover)), luminance(tokens["--text"]))

    def test_ocean_header_band_keeps_its_text_readable(self):
        """Ocean Breeze's header is a blue band: every text colour its rules set passes 4.5 on each colour of the
        band's gradient, and the focus ring there 3."""
        found = rules(':root[data-theme="ocean"] header')
        stops = band()
        self.assertEqual(len(stops), 2, found)
        texts = {value.strip() for _, body in found for value in re.findall(r"(?<![-\w])color:([^;}]+)", body)}
        rings = {value.strip() for _, body in found for value in re.findall(r"outline-color:([^;}]+)", body)}
        self.assertTrue(texts and rings, found)
        for colour in texts | rings:                      # plain colours only, so this test can check each one
            self.assertRegex(colour, r"^#[0-9a-fA-F]{6}$")
        for stop in stops:
            for colour in texts:
                with self.subTest(pair=f"text {colour} on {stop}"):
                    self.assertGreaterEqual(contrast(colour, stop), 4.5)
            for colour in rings:
                with self.subTest(pair=f"focus {colour} on {stop}"):
                    self.assertGreaterEqual(contrast(colour, stop), 3)

    def test_my_tickets_status_and_priority_colours_read_on_the_band_in_every_theme(self):
        """Item "My tickets colours each status by its kind and each priority by Jira's arrow, a dot before the
        status" (mockups/ticket-colors, C): every colour the tab gives a status, a priority or a Done title is one of
        the mockup's seven theme tokens, and each passes 4.5 on the band (--panel) in every theme."""
        text = ""
        for part in ("mytickets", "ticketsubs", "ticketside"):          # the row, a subtask's status, the side column's priority
            with open(os.path.join(REPO, "dashboard", "ui", part, part + ".css")) as source:
                text += re.sub(r"/\*.*?\*/", "", source.read(), flags=re.S)
        used = {value.strip() for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text)
                if re.search(r"\.(s2st|tkprio)\b|\.tkrow\.done", selectors)
                for value in re.findall(r"(?<![-\w])color:([^;}]+)", body)}
        tokens = ("--muted", "--blue", "--merged", "--red", "--green", "--amber", "--text")
        done = "color-mix(in srgb, var(--green) 80%, var(--text))"      # the Done status: green, a little toward the text
        self.assertEqual(used, {f"var({token})" for token in tokens if token != "--green"} | {done})
        for name, found in themes().items():
            for token in tokens:
                with self.subTest(theme=name, pair=f"{token} on --panel"):
                    self.assertGreaterEqual(contrast(found[token], found["--panel"]), 4.5)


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
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        cls.base, cls.token = base, token
        cls.url = f"{base}/?t={token}"
        Sandbox.settled(base, token)                      # no read the server's own start announces meets a test

    def setUp(self):                                      # the theme a test picked is kept by pr-watch: not the next test's
        with contextlib.suppress(FileNotFoundError):
            os.remove(os.path.join(self.box.state, "ui.json"))

    def ui(self):
        try:
            return json.loads(self.box.read("state/ui.json"))
        except FileNotFoundError:
            return {}

    def page(self, url=None, before=None, ready="document.querySelectorAll('.card').length > 0", box=None):
        page = browser.Browser(box or self.box)
        self.addCleanup(page.close)
        page.open(url or self.url, before=before)
        page.wait(ready)
        return page

    @staticmethod
    def hold_read(page, more="{}"):
        """A read of the page whose answer (its data with `more` over it) is held until `letGo = true`, then lands
        after whatever was drawn meanwhile, as a slow read does on a busy Mac; `heldDone` once load() is through with
        it. The stream's reads are dropped meanwhile, so nothing else lands after it."""
        page.js("(more => { Object.assign(window, {heldDone: false, letGo: false, plainFetch: fetch, plainSoon: readSoon});"
                " readSoon = () => {}; fetch = (url, how) => plainFetch(url, how).then(a => a.json()).then(d => new Promise(go => {"
                " const wait = () => letGo ? go(new Response(JSON.stringify(Object.assign(d, more)))) : setTimeout(wait, 50);"
                f" wait(); }})); load().then(() => {{ heldDone = true; readSoon = plainSoon; }}); fetch = plainFetch; return 0; }})({more})")

    @staticmethod
    def pick(page, seconds):
        """The interval from the control bar's picker: open its menu, pick one."""
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        page.click(f'#everyMenu [data-every="{seconds}"]')

    def plist(self):
        with open(os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist"), "rb") as source:
            return plistlib.load(source)

    def test_your_instructions_are_a_plain_list_at_the_top_of_tickets_and_each_change_acts_at_once(self):
        """Item "Your instructions: your own rules and skills on top of PR Watch's skill", part 1 (specs/mytickets.md
        part 4; mockups/mytickets2's Settings › Tickets): at the top of Tickets its line, the list, Add a file, Add a
        skill and Add text, then the guard's line. Add text keeps it at once, as a file of its own, and Save never
        shows; a file that is not there is refused under the editor (Enter keeps, never the form's Save; Escape drops);
        Edit opens it in place with its words; × takes it off, its file with it. Escape on the closed Where list drops
        the editor, never Settings."""
        page = self.page(self.url + "#settings/tickets", ready="!!document.querySelector('#instrField[data-loaded]')")
        field = "#instrField"
        self.assertEqual(page.js(f"[...document.querySelectorAll('{field} > .help')].map(h => h.textContent)"), [
            "PR Watch's own skill (pr-implement) always runs. These come on top and win over it, the repo's own after every repo's, so the repo's win.",
            "Never, whatever these say: merge, push to main or another branch, work in your checkout. A guard refuses those commands."])
        self.assertEqual(page.js(f"[...document.querySelectorAll('{field} [data-iadd]')].map(b => b.textContent)"),
                         ["Add a file", "Add a skill", "Add text"])
        key = "(k => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: k, bubbles: true})))"
        page.click(f'{field} [data-iadd="text"]')
        page.wait(f"!!document.activeElement && document.activeElement.matches('{field} .iedit textarea')")
        page.js("document.activeElement.value = 'Use AssertJ, never Hamcrest.'; 0")
        page.click(f"{field} [data-isave]")
        page.wait(f"document.querySelectorAll('{field} .irow').length === 1 && !document.querySelector('{field} .iedit')")
        self.assertEqual(page.js(f"[...document.querySelectorAll('{field} .irow > span')].map(s => s.textContent)"),
                         ["Every repo", "Text", "Use AssertJ, never Hamcrest."])
        text = os.path.join(self.box.state, "instructions", "use-assertj-never-hamcrest.md")
        self.assertTrue(os.path.exists(text), "a text is a file of its own")
        self.assertTrue(page.js("document.getElementById('cfgSave').hidden"), "it acted at once: nothing for Save")
        page.click(f'{field} [data-iadd="file"]')
        page.wait(f"!!document.activeElement && document.activeElement.matches('{field} .iedit input')")
        page.js(f"document.activeElement.value = '~/Notes/none.md'; {key}('Enter'); 0")
        page.wait(f"(e => !!e && e.textContent === 'No file at ~/Notes/none.md')(document.querySelector('{field} .iedit .err'))")
        self.assertEqual(page.js(f"document.querySelectorAll('{field} .irow').length"), 1, "refused: nothing kept")
        page.js(f"document.querySelector('{field} .iedit [data-ifield=\"where\"]').focus(); {key}('Escape'); 0")
        page.wait(f"!document.querySelector('{field} .iedit')")
        self.assertTrue(page.js("document.getElementById('settings').classList.contains('open')"), "Escape left Settings open")
        page.click(f"{field} [data-iedit]")
        page.wait(f"!!document.querySelector('{field} .iedit textarea')")
        self.assertEqual(page.js(f"document.querySelector('{field} .iedit textarea').value"), "Use AssertJ, never Hamcrest.\n")
        page.click(f"{field} [data-icancel]")
        page.wait(f"document.querySelectorAll('{field} .irow').length === 1")
        page.click(f"{field} [data-iremove]")
        page.wait(f"document.querySelectorAll('{field} .irow').length === 0")
        self.assertFalse(os.path.exists(text), "× takes its file with it")
        self.assertEqual(page.errors(), [])

    def test_start_in_my_session_is_the_last_row_of_tickets_and_its_pick_acts_at_once(self):
        """Item "Your instructions: your own rules and skills on top of PR Watch's skill", part 2 (specs/mytickets.md
        part 4; mockups/mytickets2's Settings › Tickets, its last row): Start in my session comes after the two
        numbers, in their look; its box has None, then the installed skills but PR Watch's own. A pick is kept at once
        (Save never shows) and is a line in settings.log."""
        skill = os.path.join(self.box.home, ".claude", "skills", "ticket-workflow", "SKILL.md")
        os.makedirs(os.path.dirname(skill), exist_ok=True)
        with open(skill, "w") as out:
            out.write("---\nname: ticket-workflow\n---\n")
        mine = os.path.join(self.box.state, "instructions", "mine.json")
        self.addCleanup(shutil.rmtree, os.path.dirname(skill), True)   # the next tests: no skill, none picked
        self.addCleanup(lambda: os.path.exists(mine) and os.remove(mine))
        page = self.page(self.url + "#settings/tickets",
                         ready="!!document.querySelector('#mySessionField[data-loaded]')")
        self.assertEqual(page.js("[...document.querySelectorAll('#sec_tickets > .field')].slice(-3)"
                                 ".map(f => f.querySelector('.name').textContent)"),
                         ["Testing statuses", "Sessions at once", "Start in my session"])
        choices = page.js("dropdown.choices(document.getElementById('f_mysession')).map(c => c.label)")
        self.assertEqual(choices[0], "None")
        self.assertIn("ticket-workflow", choices)
        self.assertNotIn("pr-implement", choices, "PR Watch's own skill always runs: never yours to pick")
        page.js("(c => { c.value = 'ticket-workflow'; for (const type of ['input', 'change'])"   # as the list does
                " c.dispatchEvent(new Event(type, {bubbles: true})); c.dispatchEvent(new CustomEvent('pick',"
                " {bubbles: true})); })(document.getElementById('f_mysession')); 0")
        page.wait("(c => !c.disabled && c.textContent === 'ticket-workflow')(document.getElementById('f_mysession'))")
        with open(mine) as kept:
            self.assertEqual(json.load(kept), {"skill": "ticket-workflow"})
        self.assertTrue(page.js("document.getElementById('cfgSave').hidden"), "it acted at once: nothing for Save")
        self.assertIn("config changed: Start in my session: ticket-workflow", self.box.state_file("settings.log"))
        self.assertEqual(page.errors(), [])

    def test_jira_moves_four_rows_of_our_dropdowns_saved_with_save(self):
        """Item "Settings › Tickets › Jira moves" (mockups/jira-moves, A): under Your instructions, four rows
        (Work starts, Its PR opens, Its PR merges, A story's last subtask merges), each two of the app's own lists, a
        status and How (By itself, Ask me), never the system's select; the new install's defaults; a pick is a change
        for Save, which writes tickets.jira_moves; Settings' search finds the part by its name and a row's."""
        page = self.page(self.url + "#settings/tickets", ready="!!document.querySelector('#jiraMovesField[data-loaded]')")
        field = "#jiraMovesField"
        self.assertEqual(page.js(f"document.querySelectorAll('{field} select').length"), 0)
        self.assertEqual(page.js(f"[...document.querySelectorAll('{field} .jhead span')].map(s => s.textContent)"),
                         ["When", "Jira status", "How"])
        self.assertEqual(page.js(f"[...document.querySelectorAll('{field} .jrow .jw')].map(s => s.firstChild.textContent)"),
                         ["Work starts", "Its PR opens", "Its PR merges", "A story's last subtask merges"])
        boxes = f"[...document.querySelectorAll('{field} button.ddbox[data-key]')].map(b => [b.dataset.key, b.textContent])"
        self.assertEqual(page.js(boxes), [
            ["tickets.jira_moves.start.status", "In Progress"], ["tickets.jira_moves.start.how", "By itself"],
            ["tickets.jira_moves.pr.status", "Pending"], ["tickets.jira_moves.pr.how", "By itself"],
            ["tickets.jira_moves.merge.status", "Closed"], ["tickets.jira_moves.merge.how", "By itself"],
            ["tickets.jira_moves.story.status", "Ready to Test"], ["tickets.jira_moves.story.how", "Ask me"]])
        self.assertEqual(page.js("dropdown.choices(document.querySelector('[data-key=\"tickets.jira_moves.pr.status\"]'))"
                                 ".map(c => c.label)[0]"), "— (no move)")
        self.assertTrue(page.js("document.getElementById('cfgSave').hidden"), "nothing changed yet")
        set_to = ("((key, value) => { const c = document.querySelector(`[data-key=\"${key}\"]`); c.value = value;"
                  " for (const type of ['input', 'change']) c.dispatchEvent(new Event(type, {bubbles: true})); })")
        page.js(f"{set_to}('tickets.jira_moves.pr.status', 'In Review'); {set_to}('tickets.jira_moves.pr.how', 'ask');"
                f" {set_to}('tickets.jira_moves.merge.status', '—'); 0")
        page.wait("!document.getElementById('cfgSave').hidden")
        page.click("#cfgSave")
        moves = lambda: json.loads(self.box.read("config.json")).get("tickets", {}).get("jira_moves")   # noqa: E731
        self.assertTrue(self.box.wait_for(lambda: moves() is not None), page.js("$('toastText').textContent"))
        self.assertEqual(moves(), {"start": {"status": "In Progress", "how": "auto"},
                                   "pr": {"status": "In Review", "how": "ask"}, "merge": {"status": "—", "how": "auto"},
                                   "story": {"status": "Ready to Test", "how": "ask"}})
        page.js("document.getElementById('cfgSearch').focus(); 0")
        for text in ("jira moves", "last subtask"):
            page.js("document.getElementById('cfgSearch').select(); 0")
            page.call("Input.insertText", {"text": text})
            self.assertEqual(page.js(f"!document.querySelector('{field}').classList.contains('nohit')"), True, text)
        self.assertEqual(page.errors(), [])

    def test_my_tickets_row_asks_jira_move_and_move_posts(self):
        """Item "Settings › Tickets › Jira moves" (mockups/jira-moves, C): a row whose move is asked says the question
        as the row's owner line with Move (primary) and Not now at its right; each press posts "jiramove" with the point
        and the answer; a row with a move done says nothing about it and has no button. The gallery's rows, the presses caught."""
        page = self.page(self.url.replace("/?", "/gallery?only=mytickets&"), ready="typeof myTickets !== 'undefined'")
        page.js("window.done = []; myTickets.draw(document.querySelector('.tickets-frame'), {answer: {login: true,"
                " note: '', stale: false, refused: false, count: 2, points: true, flow: {}, groups: [{"
                " id: 'open', title: '', note: '', fold: false, rows: [{key: 'API-9', title: 'T', url: '#', status: 'In Review',"
                " tone: 'rev', points: '1 pt', priority: '↓ Low', ptone: '', hover: '', now: null, button: null, menu: [],"
                " jira: {text: 'its last subtask merged. Move it to Ready to Test?', ask: {point: 'story'}}},"
                " {key: 'API-8', title: 'U', url: '#', status: 'Pending', tone: 'prog', points: '1 pt', priority: '↓ Low',"
                " ptone: '', hover: '', now: null, button: null, menu: [], jira: {text: 'Moved to Pending', ask: null}}]}]},"
                " local: true, onAct: async (key, act, more) => { done.push([key, act, more]); return {ok: true}; }}); 0")
        row = ".tickets-frame .tkrow[data-key='API-9']"
        self.assertEqual(page.js(f"document.querySelector(\"{row} .tkown\").textContent.trim()"),
                         "You: its last subtask merged. Move it to Ready to Test?", "a move asked is the owner line")
        self.assertEqual(page.js(f"[...document.querySelectorAll(\"{row} .tkact button\")].map(b => [b.textContent, b.classList.contains('primary')])"),
                         [["Move", True], ["Not now", False]])
        page.click(f"{row} .tkact button.primary")
        page.wait("done.length === 1")
        page.click(f"{row} .tkact button:not(.primary)")
        page.wait("done.length === 2")
        self.assertEqual(page.js("done"), [["API-9", "jiramove", {"point": "story", "yes": True}],
                                          ["API-9", "jiramove", {"point": "story", "yes": False}]])
        said = ".tickets-frame .tkrow[data-key='API-8']"
        self.assertEqual(page.js(f"[document.querySelector(\"{said} .tkown\").textContent.trim(), document.querySelector(\"{said} .tkjira\"),"
                                 f" document.querySelectorAll(\"{said} .tkact button\").length]"),
                         ["No session on it", None, 0], "a move done says nothing under the row: the status line shows where it is")
        self.assertEqual(page.errors(), [])

    def test_my_tickets_in_progress_row_says_on_my_prs_and_its_card_has_no_answer_box(self):
        """Item "My PRs groups PRs by ticket…", part 4: a ticket whose session runs has no button in its row; a click on
        the row opens a short card: "On My PRs ›" (a link to its group), Flow (Fully automatic), the Jira comments and
        Open in Jira, with no question box, steps, Stop or plan (those are on its My PRs card)."""
        page = self.page(self.url.replace("/?", "/gallery?only=mytickets&"), ready="typeof myTickets !== 'undefined'")
        page.js("myTickets.draw(document.querySelector('.tickets-frame'), {answer: {login: true,"
                " note: '', stale: false, refused: false, count: 1, points: true, flow: {}, groups: [{"
                " id: 'open', title: '', note: '', fold: false, rows: [{key: 'API-9', title: 'T', url: '#', status: 'In Progress',"
                " tone: 'prog', points: '1 pt', priority: '↓ Low', ptone: '', hover: '', button: null, menu: [],"
                " now: {kind: 'asks', tone: 'you', text: 'Asks you: which states count as void?', title: 'Which?'},"
                " onPrs: '#my-prs/ticket/API-9', card: ticketCard.samples.asks}]}]}, local: true,"
                " readComments: async () => ({ok: true, rows: []})}); 0")
        row = ".tickets-frame .tkrow[data-key='API-9']"
        self.assertEqual(page.js(f"document.querySelectorAll(\"{row} .tkonprs, {row} .tkact button\").length"), 0,
                         "no link in the row, no Build it, no Resume")
        page.click(f"{row} .otitle")
        page.wait("!!document.querySelector(\".tkcard[data-key='API-9']\")")
        card = ".tkcard[data-key='API-9']"
        self.assertEqual(page.js(f"[document.querySelector(\"{card} .tkonprs\").getAttribute('href'),"
                                 f" document.querySelector(\"{card} .tkonprs\").textContent]"),
                         ["#my-prs/ticket/API-9", "On My PRs ›"], "the card has the link: a ticket with no subtasks")
        self.assertEqual(page.js(f"document.querySelectorAll(\"{card} .answerbox, {card} textarea, {card} .danger, {card} .tsteps, {card} .tqs\").length"), 0)
        self.assertEqual(page.js(f"[...document.querySelectorAll(\"{card} .tpart b\")].map(e => e.textContent)"),
                         ["Flow", "Jira comments"])
        self.assertEqual(page.js(f"document.querySelectorAll(\"{card} input[aria-label='Fully automatic']\").length"), 1)
        self.assertEqual(page.js(f"[...document.querySelectorAll(\"{card} .tbtns button\")].map(e => e.textContent)"), ["Open in Jira"])
        self.assertEqual(page.errors(), [])

    def test_a_ticket_s_menu_opens_your_session_and_its_terminal(self):
        """Item "Your instructions: …", part 2: on the Mac a row's ⋯ menu has Start in my session; its press posts
        "mine" for the row, then opens the terminal on your session; Open terminal opens it again. Escape closes the
        menu, never the page's other things. The gallery's rows, the presses caught."""
        page = self.page(self.url.replace("/?", "/gallery?only=mytickets&"), ready="typeof myTickets !== 'undefined'")
        page.js("window.done = []; myTickets.draw(document.querySelector('.tickets-frame'), {answer: {login: true,"
                " note: '', stale: false, refused: false, count: 1, points: true, flow: {}, groups: [{"
                " id: 'open', title: '', note: '', fold: false, rows: [{key: 'API-9', title: 'T', url: '#', status: 'To Do', tone: 'todo',"
                " points: '1 pt', priority: '↓ Low', ptone: '', hover: '', now: null, button: null,"
                " menu: [{label: 'Start in my session', act: 'mine'}]}]}]}, local: true,"
                " onAct: async (key, act) => { done.push([key, act]); return {ok: true}; },"
                " onTerm: b => done.push(['term', b.dataset.ticket, b.dataset.mine])}); 0")
        menu = ".tickets-frame .tkrow[data-key='API-9'] .tkmenu"
        page.click(f"{menu} .cbmorebtn")
        page.wait(f"!!document.querySelector(\"{menu} .cbmenu button\")")
        self.assertEqual(page.js(f"document.querySelector(\"{menu} .cbmenu\").textContent.trim()"),
                         "Start in my session")
        page.js("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 0")
        page.wait(f"!document.querySelector(\"{menu} .cbmenu\")")
        page.click(f"{menu} .cbmorebtn")
        page.wait(f"!!document.querySelector(\"{menu} .cbmenu button\")")
        page.click(f"{menu} .cbmenu button")
        page.wait("done.length === 2")
        self.assertEqual(page.js("done"), [["API-9", "mine"], ["term", "API-9", "1"]], "the press, then its terminal")
        self.assertFalse(page.js(f"!!document.querySelector(\"{menu} .cbmenu\")"), "the menu closed")
        self.assertEqual(page.errors(), [])

    def test_my_tickets_colours_each_status_by_its_kind_and_each_priority_by_its_arrow(self):
        """Item "My tickets colours each status by its kind and each priority by Jira's arrow, a dot before the
        status" (mockups/ticket-colors, C), after "My tickets is calmer" (2026-10-22): a row's status is muted in its
        second line, "<status> in Jira"; the ● and the kind's colour are on the subtask lines of an opened story: To Do
        grey, started blue, In Review purple, Blocked red, Done green, someone else's grey. The priority keeps its
        arrow and colour on the row: Highest red, High amber, Medium the text's, Low and Lowest grey; a Done row's
        title is muted (500). The gallery's tab."""
        page = self.page(self.url.replace("/?", "/gallery?only=mytickets&"), ready="typeof myTickets !== 'undefined'")
        rows = [("API-1", "To Do", "todo", "⇈ Highest", "highest", False), ("API-2", "In Progress", "prog", "↑ High",
                 "high", False), ("API-3", "In Review", "rev", "= Medium", "medium", False),
                ("API-4", "Blocked", "block", "↓ Low", "", False), ("API-5", "Closed", "done", "⇊ Lowest", "", False),
                ("API-6", "In Review", "rev", "⇈ Highest", "highest", True)]
        page.js(f"const one = ([key, status, tone, priority, ptone, theirs]) =>"
                " ({key, title: 'T', url: '#', status, tone, points: '1 pt', priority, ptone, theirs, hover: '',"
                " now: null, button: null, menu: []});"
                f" const rows = {json.dumps(rows)}.map(one);"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'colours',"
                " className: 'band tickets'}), document.body.firstChild);"
                " myTickets.draw(frame, {opened: ['API-9'], answer: {login: true, note: '',"
                " stale: false, refused: false, count: 7, points: true, flow: {}, groups: [{id: 'open', title: '',"
                " note: '', fold: false, rows: [Object.assign(one(['API-9', 'In Progress', 'prog', '= Medium', 'medium', false]),"
                " {subtasks: rows.map(r => Object.assign({}, r, {key: r.key + '1'}))}), ...rows]}]}}); 0")
        page.wait("!!document.querySelector('#colours .tksubs .s2st')")
        tokens = {name: page.colour(name) for name in ("--muted", "--blue", "--merged", "--red", "--green", "--amber",
                                                       "--text", "--title")}
        green = page.js("(e => { document.body.append(e); e.style.color = 'color-mix(in srgb, var(--green) 80%, var(--text))';"
                        " const c = getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
        got = page.js("[...document.querySelectorAll('#colours .tksubs .s2')]"
                      ".map(r => (s => [r.dataset.key, s.textContent, getComputedStyle(s).color,"
                      " getComputedStyle(s, '::before').content, getComputedStyle(s, '::before').color])"
                      "(r.querySelector('.s2st')))")
        muted = tokens["--muted"]
        self.assertEqual(got, [
            ["API-11", "To Do", muted, '"●"', muted],
            ["API-21", "In Progress", tokens["--blue"], '"●"', tokens["--blue"]],
            ["API-31", "In Review", tokens["--merged"], '"●"', tokens["--merged"]],
            ["API-41", "Blocked", tokens["--red"], '"●"', tokens["--red"]],
            ["API-51", "Closed", green, '"●"', green],
            ["API-61", "In Review", muted, '"●"', muted]])
        self.assertEqual(len({tokens[name] for name in ("--muted", "--blue", "--merged", "--red")}), 4,
                         "the theme tells the kinds apart")
        top = page.js("[...document.querySelectorAll('#colours .tkrow')].slice(1)"
                      ".map(r => (([s, p, t]) => [r.dataset.key, s.textContent, p.textContent, getComputedStyle(p).color,"
                      " getComputedStyle(t).color, getComputedStyle(t).fontWeight])"
                      "([r.querySelector('.tkstat'), r.querySelector('.tkprio'), r.querySelector('.otitle')]))")
        title = tokens["--title"]
        self.assertEqual(top, [
            ["API-1", "To Do in Jira \u00b7 1 pt \u00b7 ⇈ Highest", "⇈ Highest", tokens["--red"], title, "600"],
            ["API-2", "In Progress in Jira \u00b7 1 pt \u00b7 ↑ High", "↑ High", tokens["--amber"], title, "600"],
            ["API-3", "In Review in Jira \u00b7 1 pt \u00b7 = Medium", "= Medium", tokens["--text"], title, "600"],
            ["API-4", "Blocked in Jira \u00b7 1 pt \u00b7 ↓ Low", "↓ Low", muted, title, "600"],
            ["API-5", "Closed in Jira \u00b7 1 pt \u00b7 ⇊ Lowest", "⇊ Lowest", muted, muted, "500"],
            ["API-6", "In Review in Jira \u00b7 1 pt \u00b7 ⇈ Highest", "⇈ Highest", muted, muted, "500"]])
        self.assertEqual(page.errors(), [])

    def test_a_config_that_does_not_parse_is_said_with_undo_last_save(self):
        """From the error audit: one typo in config.json and the page loaded nothing. It loads with the settings the
        dashboard had, says what is wrong on its red line, and Settings shows that instead of a form of defaults."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        box.read_cards()                                   # the cards of the last check, before the typo
        good = box.read("config.json")
        with open(box.config + ".bak", "w") as out:
            out.write(good)
        with open(box.config, "w") as out:
            out.write(good.replace('"repos"', '"repos",', 1))
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}", box=box)
        page.wait("$('banner').classList.contains('show')")
        self.assertRegex(page.js("$('banner').textContent"), r"^config\.json does not parse: line \d+: Expecting "
                         r"':' delimiter · nothing is checked until it reads again\. Open Settings · Undo last save$")
        page.click("#badSettings")
        page.wait("!$('cfgProblems').hidden")
        self.assertTrue(page.js("$('settings').classList.contains('broken') && $('cfgForm').offsetHeight === 0"),
                        "no form of the defaults: it would look like your settings were lost")
        self.assertIn("Undo last save puts back the version before the last save", page.js("$('cfgProblems').textContent"))
        page.click("#cfgUndo")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        rows, _, buttons, focus = self.dialog(page, "Undo the last save?")
        self.assertEqual((rows, buttons, focus), (["config.json: does not read now → the version before the last save"],
                                                  ["Cancel", "Undo these changes"], "Cancel"))
        page.click("#dlgB1")                               # Undo these changes
        page.wait("$('settings').classList.contains('open') && !$('settings').classList.contains('broken') && !$('banner').classList.contains('show')")
        self.assertEqual(json.loads(box.read("config.json"))["repos"], json.loads(good)["repos"])
        page.wait("$('cfgForm').offsetHeight > 0")
        self.assertFalse(page.js("$('settings').classList.contains('broken')"))

    def test_shut_down_greys_the_row_and_power_on_brings_it_back(self):
        """Shut down, last in the header: one dialog of plain rows with only what applies (Running: let it finish
        or stop it); then the status is a red dot, "Shut down", "since …" and what is stopped; Check now and the picker
        stay in place, greyed and disabled, their hover says why; no strip: the green Power brings it all back."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}", box=box)
        self.assertEqual(page.js("[document.querySelector('header .hright').lastElementChild.id,"
                                 " $('powerBtn').getAttribute('aria-label')]"),
                         ["powerBtn", "Shut down"])
        page.js("state.background = Object.assign({}, state.background, {running: ['api#214']}); 0")
        page.click("#powerBtn")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        rows = page.js("[...document.querySelectorAll('#dlgBody .offrows dt')].map(t => [t.textContent, t.nextElementSibling.textContent])")
        self.assertEqual(rows[:2], [["Stops", "checks · reviews · updates · auto-rebase · notifications"],
                                    ["Keeps", "dashboard · logs · errors · settings"]])
        self.assertEqual(rows[-1], ["Running", "api #214finishstop"])
        self.assertNotIn("web #80", page.js("$('dlgBody').textContent"), "no holds to ask about")
        self.assertEqual(page.js("[document.querySelector('input[name=dlgReview]:checked').value, !!$('dlgRelease'),"
                                 " $('dlgBody').querySelector('.offafter').textContent]"), ["finish", False, "Stays off after a restart."])
        page.js("openEveryMenu(); 0")
        page.click("#dlgB1")                               # Shut down
        self.assertTrue(page.js("$('everyMenu').hidden"), "Shut down closed the picker's menu")
        page.wait("document.getElementById('toastText').textContent.startsWith('Watcher off')")
        self.assertEqual(box.mutations(), [], "nothing posted")
        status = page.js("[$('chipText').textContent, $('chipNext').textContent, $('chipStops').textContent, $('chip').classList.contains('off'),"
                         " getComputedStyle(document.querySelector('#chip .offdot')).display, getComputedStyle($('ring')).display,"
                         " getComputedStyle(document.querySelector('#chip .hand')).display]")
        self.assertEqual(status[0], "Shut down")
        self.assertRegex(status[1], r"^since " + NEAR + r"$")
        self.assertRegex(status[2], r"^no checks · no reviews · no updates( · .+)?$")
        self.assertEqual(status[3:], [True, "block", "none", "none"], "a red dot, never the hand")
        off = "Shut down: the Power button turns it on"
        self.assertEqual(page.js("[$('powerBtn').getAttribute('aria-label'), $('offStrip'), $('pauseNote').classList.contains('show'),"
                                 " $('runBtn').disabled, $('everyBtn').disabled, $('runBtn').title, $('everyBtn').title,"
                                 " $('everyPick').getClientRects().length > 0]"),
                         ["Power on", None, False, True, True, off, off, True], "greyed in place, its hover says why")
        page.click("#powerBtn")                            # Power on: no question
        page.wait("document.getElementById('toastText').textContent === 'Watcher on, checking now'")
        self.assertEqual(page.js("[$('powerBtn').getAttribute('aria-label'), $('runBtn').disabled, $('everyBtn').disabled,"
                                 " $('chip').classList.contains('off'), $('chipStops').textContent]"), ["Shut down", False, False, False, ""])
        self.assertEqual(page.errors(), [])

    def test_shut_down_says_what_it_stops_the_same_way_in_the_status_and_its_question(self):
        """The status line after "Shut down since …" adds "api #212 finishing" per review let finish and "3 queued"
        only when there are any; the question's rows Queued and Running show only when true; finish or stop is sent as
        before; the panel's question has the same lines, its choice in its rows."""
        page = self.page()
        page.js("window.sent = []; post = (path, body) => (sent.push(body), Promise.resolve({ok: true, message: body.action})); 0")
        off = ("(running, queued) => { state.watcher.off = {since: new Date().toISOString()}; state.watcher.running = false;"
               " (state.myPrs || []).forEach(p => { p.queued = null; });"
               " state.background = Object.assign({}, state.background, {running});"
               " allPrs().forEach((p, i) => { const pr = state.repos.flatMap(r => r.prs).find(x => x.number === p.number && x.repo === p.repo);"
               " pr.queued = i < queued && !running.includes(p.repo + '#' + p.number) ? {place: i + 1, why: 'auto'} : null; }); renderHeader();"
               " return $('chipStops').textContent; }")
        self.assertEqual(page.js(f"({off})([], 0)"), "no checks · no reviews · no updates")
        self.assertEqual(page.js(f"({off})(['api#212'], 0)"), "no checks · no reviews · no updates · api #212 finishing")
        self.assertRegex(page.js(f"({off})(['api#212'], 4)"), r"^no checks · no reviews · no updates · api #212 finishing · \d+ queued$")
        self.assertIn("Shut down since", page.js("$('chip').title"), "all of it in the hover")
        page.js("state.watcher.off = null; state.watcher.running = true; renderHeader(); 0")
        rows = "[...document.querySelectorAll('#dlgBody .offrows dt')].map(t => t.textContent)"
        clear = "state.repos.forEach(r => (r.prs || []).forEach(p => { p.queued = null; })); (state.myPrs || []).forEach(p => { p.queued = null; });"
        page.js("state.background.running = []; " + clear + " 0")
        page.click("#powerBtn")
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js(rows), ["Stops", "Keeps"], "nothing queued or running: only what it stops and keeps")
        page.click("#dlgB0")
        page.js("state.background.running = ['api#212']; state.repos[0].prs[0].queued = {place: 1, why: 'auto'}; 0")
        page.click("#powerBtn")
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js(rows), ["Stops", "Keeps", "Queued", "Running"])
        self.assertEqual(page.js("document.querySelector('#dlgBody .offrows dt:nth-of-type(3)').nextElementSibling.textContent"),
                         "1, start on Power on")
        page.js("document.querySelector('input[name=dlgReview][value=stop]').checked = true; 0")
        page.click("#dlgB1")
        page.wait("sent.length > 0")
        self.assertEqual(page.js("[sent[0].action, sent[0].review]"), ["shutdown", "stop"], "the choice is sent as before")
        panel = self.panel()
        panel.js("window.sent = []; post = (path, body) => (sent.push(body), Promise.resolve({ok: true, message: body.action}));"
                 " state.background = Object.assign({}, state.background, {running: ['api#212']}); " + clear + " 0")
        panel.click("#powerBtn")
        panel.wait("$('dialog').classList.contains('open')")
        self.assertEqual(panel.js(rows), ["Stops", "Keeps", "Running"])
        self.assertEqual(panel.js("[!!document.querySelector('input[name=dlgReview]'), [...$('dlgFoot').querySelectorAll('button')].map(b => b.textContent)]"),
                         [False, ["Shut down, let it finish", "Shut down and stop it", "Cancelesc"]])
        self.assertEqual(page.errors() + panel.errors(), [])

    SWITCH_ANSWER = ("window.sent = []; post = (path, body) => { sent.push(body.action);"   # the server's answer: the change made
                     " if (/^auto-review-(on|off)$/.test(body.action)) state.autoReview.enabled = body.action.endsWith('on');"
                     " if (/^notify-(on|off)$/.test(body.action)) state.watcher.notify = body.action.endsWith('on');"
                     " return Promise.resolve({ok: true, message: body.action, status: state}); }; 0")

    def test_the_bell_turns_notifications_off_and_on_at_once(self):
        """The maintainer: "move notifications to the button in the header", "make the notification button round". A
        round bell between the theme button and Settings, exactly their size: a bell when on, a bell with a slash when
        off; a click switches at once and posts what the switch did; its hover says what a click does."""
        page = self.page()
        page.js(self.SWITCH_ANSWER)
        page.js("state.watcher.notify = true; renderHeader(); 0")
        self.assertEqual(page.js("(b => [b.previousElementSibling, b, b.nextElementSibling].map(e => e.id || e.className))"
                                 "($('bellBox'))"),
                         ["themepick", "bellBox", "gearBtn"], "between the theme button and Settings")
        size = "(b => [Math.round(b.getBoundingClientRect().width), Math.round(b.getBoundingClientRect().height), getComputedStyle(b).borderTopLeftRadius])"
        self.assertEqual(page.js(f"{size}($('bellBtn'))"), page.js(f"{size}($('gearBtn'))"), "round, the size of Settings")
        self.assertEqual(page.js(f"{size}($('bellBtn')).slice(0, 2)"), page.js(f"{size}($('themeBtn')).slice(0, 2)"), "and of the theme button")
        bell = "(b => [b.getAttribute('aria-pressed'), b.title, b.querySelectorAll('svg path').length])($('bellBtn'))"
        self.assertEqual(page.js(bell), ["true", "Notifications on: click to turn them off (a critical error always notifies)", 2])
        page.click("#bellBtn")
        self.assertEqual(page.js(bell), ["false", "Notifications off: click to turn them on", 3], "at once: a bell with a slash")
        page.wait("sent.length === 1")
        page.click("#bellBtn")
        page.wait("sent.length === 2")
        self.assertEqual(page.js("sent"), ["notify-off", "notify-on"], "what the switch posted")
        self.assertEqual(page.js(bell)[0], "true")
        self.assertIsNone(page.js("$('controls').querySelector('#notifySw')"), "no Notifications switch in the control bar")
        self.assertEqual(page.errors(), [])

    def test_one_look_fonts_slim_switches_underlined_tabs_and_flat_cards_but_the_panel_as_accepted(self):
        """One look across the app (look A, the maintainer 2026-10-08), its first part: the section headings in sentence
        case and Ubuntu Sans, their count muted and regular; the rest in Noto Sans, both loaded from PR Watch itself
        (no token: an @font-face cannot add it); every switch the slim one, 28 x 16, glowing when on; the chosen tab
        plain words underlined; no card casts a shadow ("3d is too oldschool"). The menu-bar panel keeps the system
        font and its own 24 x 14 switch: it is frozen."""
        page = self.page()
        self.assertEqual(page.js("Promise.all(['15px \"Ubuntu Sans\"', '14px \"Noto Sans\"'].map(f => document.fonts.load(f)))"
                                 ".then(sets => sets.map(set => set.length))"), [1, 1], "each font's Latin file loads")
        look = page.js("(() => { const s = (q, pseudo) => getComputedStyle(document.querySelector(q), pseudo);"
                       " const size = q => (r => [Math.round(r.width), Math.round(r.height)])(document.querySelector(q).getBoundingClientRect());"
                       " return [s('body').fontFamily.split(',')[0], s('#prs .band > h2').fontFamily.split(',')[0],"
                       " s('#prs .band > h2').textTransform, s('#prs .band > h2 .n').fontWeight, size('#autoSw .track'),"
                       " size('#repoList .switch .track'), s('.switch input:checked + .track').boxShadow.includes('10px'),"
                       " s('.tab.on').backgroundColor, s('.tab.on', '::after').height]; })()")
        self.assertEqual(look, ['"Noto Sans"', '"Ubuntu Sans"', "none", "400", [28, 16], [28, 16], False, "rgba(0, 0, 0, 0)", "2px"])
        glow = "getComputedStyle(document.querySelector('.switch input:checked + .track')).boxShadow.includes('10px')"
        page.dark(True)                                   # the light themes have no glow (v1.237); the dark ones keep it
        page.wait("document.documentElement.dataset.theme === 'dark'")
        self.assertTrue(page.js(glow), "glowing when on, in the dark themes")
        page.dark(False)
        page.wait("document.documentElement.dataset.theme === 'light'")
        lifted = ("[...document.querySelectorAll('.card')].filter(c => getComputedStyle(c).boxShadow.split(/,(?![^(]*\\))/)"
                  ".some(x => !x.includes('inset') && /[1-9]\\d*(\\.\\d+)?px/.test(x))).length")
        self.assertEqual(page.js(lifted), 0, "no card casts a shadow")
        self.assertEqual(page.errors(), [])
        panel = self.panel()
        size = "(r => [Math.round(r.width), Math.round(r.height)])({}.getBoundingClientRect())"
        self.assertEqual(panel.js("[getComputedStyle(document.body).fontFamily.split(',')[0], " + size.format("$('notifySw').querySelector('.track')") + "]"),
                         ["-apple-system", [24, 14]])
        panel.click("#everyBtn")
        panel.wait("!$('everyMenu').hidden && !!$('pmHoursOn')")
        self.assertEqual(panel.js(size.format("$('pmHoursOn').nextElementSibling")), [24, 14], "the picker's hours switch: 30 x 18 at .8")
        self.assertEqual(panel.errors(), [])

    def test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off(self):
        """The maintainer: "move auto review to the repos title aligned with other autoreview buttons", "individual
        repo auto review toggles disable and gray out when global auto review off". The switch on the Repos heading
        has the repos' words (Auto review), their size, and its track's left edge on theirs; its hover says it is for
        all repos and gives today's count. Off: each repo's switch greyed and disabled, keeping its own position, its
        hover says why; on again: as they were."""
        page = self.page()
        page.js(self.SWITCH_ANSWER)
        page.js("state.autoReview = Object.assign({}, state.autoReview, {enabled: true, maxPerDay: 20, today: 3});"
                " state.repos[1].autoReview = false; render(); 0")
        place = ("(() => { const head = $('autoSw').querySelector('.track').getBoundingClientRect(),"
                 " tracks = [...document.querySelectorAll('#repoList .switch .track')].map(t => t.getBoundingClientRect());"
                 " return [$('autoSw').closest('h2').firstElementChild.firstChild.textContent.trim(),"   # its words, not its count
                 " $('autoSw').querySelector('.swname').textContent,"
                 " tracks.length > 1, tracks.every(t => Math.abs(t.left - head.left) <= 1),"
                 " tracks.every(t => Math.round(t.width) === Math.round(head.width) && Math.round(t.height) === Math.round(head.height)),"
                 " $('autoSw').className]; })()")
        self.assertEqual(page.js(place), ["Repos", "Auto review", True, True, True, "switch small wordsfirst"],
                         "on the heading, its words then its switch, as each repo's")
        self.assertTrue(page.js("$('autoSw').title.startsWith('Automatic review, for all repos: on · 3 of 20 today')"), page.js("$('autoSw').title"))
        repos = ("Object.fromEntries([...document.querySelectorAll('#repoList .switch')].map(s => [s.querySelector('input').dataset.autoRepo,"
                 " [s.classList.contains('dim'), s.querySelector('input').disabled, s.querySelector('input').checked, s.title]]))")
        first, second = page.js("state.repos.slice(0, 2).map(r => r.name)")
        self.assertEqual(page.js(repos), {first: [False, False, True, ""], second: [False, False, False, ""]})
        page.click("#autoReview")
        page.wait("sent.length === 1")
        off = "Automatic review is off for all repos: turn it on above to use this repo's switch"
        self.assertEqual(page.js(repos), {first: [True, True, True, off], second: [True, True, False, off]}, "greyed, each in its own position")
        self.assertTrue(page.js("$('autoSw').title.startsWith('Automatic review, for all repos: off')"))
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#repoList .switch')).opacity"), "0.45")
        page.click("#autoReview")
        page.wait("sent.length === 2")
        self.assertEqual(page.js("sent"), ["auto-review-off", "auto-review-on"])
        self.assertEqual(page.js(repos), {first: [False, False, True, ""], second: [False, False, False, ""]}, "back as they were")
        page.click("#gearBtn")                            # Settings → Repos & rules: the same while Reviews' switch is off
        page.wait("cfgDrawn !== '' && !!$('f_auto_review_on')")
        page.click('#cfgNav [data-sec="repos"]')
        lines = "[...document.querySelectorAll('#repoRows .rsw .switch')].map(s => [s.classList.contains('dim'), s.querySelector('input').disabled, s.title])"
        self.assertEqual({tuple(line) for line in page.js(lines)}, {(False, False, "")})
        page.js("$('f_auto_review_on').click(); 0")
        self.assertEqual({tuple(line) for line in page.js(lines)},
                         {(True, True, "Automatic review is off for all repos: turn it on in Automation to use this repo's switch")})
        page.js("$('f_auto_review_on').click(); 0")
        self.assertEqual({tuple(line) for line in page.js(lines)}, {(False, False, "")}, "on again: as they were")
        self.assertEqual(page.errors(), [])

    def test_on_a_phone_the_title_then_the_buttons_then_the_status_then_check_now(self):
        """The maintainer: "on mobile Title > buttons > status > control bar", "buttons aligned to the right", the
        version in the top right corner on the title's row. At 390 px: the title, the header's buttons and Power on
        one row at the right edge, the status across the width, Check now and the picker on one row; no sideways
        scroll; the picker's menu inside the screen."""
        page = self.page()
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 390 ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        laid = page.js("(() => { const r = e => e.getBoundingClientRect(), h = r(document.querySelector('header')),"
                       " t = r(document.querySelector('header .titlebox')), v = r($('versionBtn')), g = r($('gearBtn')),"
                       " c = r($('chip')), bar = r($('controls')), run = r($('runBtn'));"
                       " return {version: Math.abs(v.top - t.top) < 12 && Math.round(h.right - v.right) === 0 && v.left >= r($('title')).right,"
                       " buttons: ['themeBtn', 'bellBtn', 'powerBtn'].every(id => Math.abs(r($(id)).top - g.top) < 2) && g.top >= t.bottom,"
                       " right: Math.round(h.right - r($('powerBtn')).right) === 0, status: c.top >= g.bottom && Math.round(c.width) === Math.round(h.width),"
                       " bar: bar.top >= c.bottom && Math.abs(r($('everyBtn')).top - run.top) < 2,"
                       " scroll: document.documentElement.scrollWidth - document.documentElement.clientWidth}; })()")
        self.assertEqual(laid, {"version": True, "buttons": True, "right": True, "status": True, "bar": True, "scroll": 0})
        page.click("#everyBtn")
        page.wait("!$('everyMenu').hidden")
        self.assertEqual(page.js("(r => [r.left >= 0, r.right <= innerWidth])($('everyMenu').getBoundingClientRect())"), [True, True])
        self.assertEqual(page.errors(), [])

    def test_power_is_an_icon_button_pause_is_gone_and_quit_is_red(self):
        """Power shows an icon, no words; its name is in the aria-label and the title. It is red while PR Watch runs
        (a click shuts it down, and always asks first, also with nothing running: Cancel changes nothing), green while
        shut down or not loaded (a click powers it on, without asking); readable in every theme. No Pause button is
        left (the maintainer: "I wonder if we need pause and manual together"). The panel's Quit is red."""
        page = self.page()
        page.js("window.asked = []; window.realPost = post; post = (path, body) => (asked.push(body.action),"
                " Promise.resolve({ok: true, message: body.action})); 0")
        look = ("(b => [b.textContent.trim(), b.getAttribute('aria-label'), b.title, b.classList.contains('on'),"
                " b.querySelectorAll('svg').length, Math.round(b.getBoundingClientRect().height)])")
        height = page.js("Math.round($('runBtn').getBoundingClientRect().height)")
        self.assertEqual(page.js(f"{look}($('powerBtn'))"),
                         ["", "Shut down", "Shut down: no checks, reviews or updates until you power it on", False, 1, height])
        self.assertEqual(page.js("[$('pauseBtn'), $('pausedStrip'), typeof pauseOrResume, typeof resume]"),
                         [None, None, "undefined", "undefined"], "Pause is gone")
        page.click("#powerBtn")                            # nothing running: it still asks
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('dlgTitle').textContent, document.activeElement.textContent, $('dlgB1').textContent,"
                                 " $('dlgB1').classList.contains('danger'), !!document.querySelector('input[name=dlgReview]')]"),
                         ["Shut down PR Watch?", "Cancel", "Shut down", True, False])
        self.assertIn("Stops", page.js("$('dlgBody').textContent"), "what it stops, in rows (ui/shutdown/)")
        page.click("#dlgB0")                               # Cancel
        page.wait("!$('dialog').classList.contains('open')")
        self.assertEqual(page.js("[asked, !!state.watcher.off, $('powerBtn').getAttribute('aria-label')]"), [[], False, "Shut down"],
                         "Cancel changes nothing")
        page.js("state.watcher.off = {since: new Date().toISOString()}; render(); 0")
        self.assertEqual(page.js(f"{look}($('powerBtn'))")[:4],
                         ["", "Power on", page.js("$('powerBtn').title"), True])
        self.assertTrue(page.js("$('powerBtn').title.startsWith('Power on: checks, reviews and updates start again')"))
        colours = ("(b => { const c = getComputedStyle(b), probe = n => { const e = document.createElement('i');"
                   " e.style.color = `var(${n})`; document.body.append(e); const v = getComputedStyle(e).color; e.remove(); return v; };"
                   " return [c.color, c.backgroundColor, c.borderTopColor, probe('--red'), probe('--red-bg'), probe('--green'),"
                   " probe('--green-bg'), probe('--panel')]; })($('powerBtn'))")
        for theme in THEMES:
            for off in (False, True):
                with self.subTest(theme=theme, off=off):
                    page.js(f"applyTheme('{theme}'); state.watcher.off = {'{since: new Date().toISOString()}' if off else 'null'}; render(); 0")
                    page.js("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")   # the transition
                    ink, fill, edge, red, red_bg, green, green_bg, panel = page.js(colours)
                    self.assertEqual([ink, fill, edge], [green, green_bg, green] if off else [red, red_bg, red])
                    self.assertGreaterEqual(contrast(hexed(ink), hexed(fill)), 4.5)
                    self.assertGreaterEqual(contrast(hexed(edge), hexed(panel)), 3, "the button's edge shows on the row")
        page.js("applyTheme('auto'); state.watcher.off = null; render(); 0")
        page.click("#powerBtn")
        page.wait("$('dialog').classList.contains('open')")
        page.click("#dlgB1")                               # Shut down
        page.wait("asked.length === 1")
        page.wait("$('powerBtn').classList.contains('on')")
        page.click("#powerBtn")                            # Power on: no question
        page.wait("asked.length === 2")
        self.assertEqual(page.js("[asked, $('dialog').classList.contains('open')]"), [["shutdown", "power-on"], False])
        page.js("state.watcher.off = null; state.watcher.running = false; render(); 0")   # not loaded: Power on loads it
        self.assertEqual(page.js(f"{look}($('powerBtn'))")[1:4], ["Power on", page.js("$('powerBtn').title"), True])
        self.assertEqual(page.js("[$('runBtn').disabled, $('runBtn').title, $('controls').classList.contains('off')]"),
                         [True, "Power on first", False], "only Check now waits: the rest of the row stays")
        page.click("#powerBtn")
        page.wait("asked.length === 3")
        self.assertEqual(page.js("[asked.pop(), $('dialog').classList.contains('open')]"), ["power-on", False])
        self.assertEqual(page.errors(), [])
        panel = self.panel()
        self.assertEqual(panel.js("$('panelQuit').hidden = false, (e => { const i = document.createElement('i'); i.style.color = 'var(--red)';"
                                  " document.body.append(i); const red = getComputedStyle(i).color; i.remove();"
                                  " return getComputedStyle(e).color === red; })($('panelQuit'))"), True, "Quit stops everything: red")
        self.assertEqual(panel.js("[$('panelPause'), $('pauseBtn')]"), [None, None], "no Pause in the panel either")

    def test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks(self):
        """My PRs (#my-prs): your own PRs with their private review. Each finding on its line (the problem, where on
        GitHub; the fix in its fold), with Copy as prompt on the right and a mark; Copy all as prompt takes the open ones. The
        prompt is for a coding assistant session already open in the repo: no repo, PR or branch line."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        head = "1990000000000000000000000000000000000199"
        link = f"https://github.com/acme/api/blob/{head}/src/retry.py#L42"
        hint = lambda on, what="a push": (f"The next private review starts after {what}." if on
                                          else "The next private review reads what is on GitHub.")
        # the card with background reviews on or off, its repo's Auto review on or off
        card = ("((pr, on, repoOn = true) => { const was = [state.background, state.repos]; state.background ="
                " Object.assign({}, was[0], {active: on}); state.repos = was[1].map(r => Object.assign({}, r,"
                " r.name === pr.repo ? {autoReview: repoOn} : {})); const d = document.createElement('div');"
                " d.innerHTML = mineCard.html(pr); [state.background, state.repos] = was;"
                " const line = d.querySelector('.pushhint'); return line && line.textContent; })")
        record = {"repo": "api", "pr": 199, "head": head, "reviewedAt": "2026-09-25T10:00:00Z", "summary": "",
                  "previousHead": "1" * 40, "fixed": [{"id": "f1", "file": "src/client.py", "line": 8, "problem": "No timeout."}],
                  "findings": [
                      {"id": "f2", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
                       "fix": "for attempt in range(3):", "since": "earlier", "mark": "", "link": link},
                      {"id": "f3", "file": "src/retry.py", "line": 50, "problem": "The wait does not grow.",
                       "fix": "time.sleep(2 ** attempt)", "since": "new", "mark": "", "link": link[:-2] + "50"},
                      {"id": "f4", "file": "tests/test_retry.py", "line": None, "problem": "No test for it.", "fix": "",
                       "since": "earlier", "mark": "not relevant", "link": "https://github.com/acme/api/pull/199"}]}
        os.makedirs(os.path.join(box.state, "self-review", "api"))
        with open(os.path.join(box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard')")
        self.assertEqual(page.js("document.querySelector('.tab.on').textContent.trim()"), "My PRs 1", "1 PR with open findings")
        self.assertEqual(page.js("['state', 'mfacts'].map(c => document.querySelector('.minecard .' + c).textContent)"),
                         ["2 findings", "reviewed at 1990000: 3 findings, 2 open · since 1111111: 1 fixed, 1 new"])
        carried = ("(() => { const pr = state.myPrs[0], d = document.createElement('div'); d.innerHTML = mineCard.html("
                   "Object.assign({}, pr, {review: Object.assign({}, pr.review, {carried: {from: '2'.repeat(40), "
                   "main: '3'.repeat(40), base: 'main'}})})); return d.querySelector('.mfacts').textContent; })()")
        self.assertTrue(page.js(carried).endswith(" · carried over from 2222222 after a rebase on main 3333333"),
                        "Auto-rebase with the patches unchanged: the review moved to the new head")
        self.assertEqual(page.js(carried.replace("carried: {from: '2'.repeat(40), main: '3'.repeat(40), base: 'main'}",
                                                 "noTicket: true")),
                         "reviewed at 1990000: 3 findings, 2 open · no ticket · since 1111111: 1 fixed, 1 new",
                         "a PR that names no ticket says so (bin/cards/ticketkey.py)")
        self.assertEqual(page.js(carried.replace("carried: {from: '2'.repeat(40), main: '3'.repeat(40), base: 'main'}",
                                                 "recheck: true")),
                         "reviewed at 1990000: 3 findings, 2 open · recheck since 1111111: 1 fixed, 1 new",
                         "a pass after the first review rechecks what changed (bin/selfrecheck.py)")
        local = ("(() => { const pr = state.myPrs[0], f = pr.review.findings.map((x, i) => i < 2 ? Object.assign({}, x, "
                 "{mark: 'fixed locally'}) : x), d = document.createElement('div'), p = Object.assign({}, pr, {review: "
                 "Object.assign({}, pr.review, {findings: f, carried: {from: '2'.repeat(40), local: true}})});"
                 " d.innerHTML = mineCard.html(p); return [d.querySelector('.state').textContent,"
                 " d.querySelector('.mfacts').textContent, d.querySelector('.pushhint').textContent,"
                 " d.querySelector('.finding [data-mark]').value]; })()")
        self.assertEqual(page.js(local), ["all agreed · ready to push", "reviewed at 1990000: 3 findings, 0 open, 2 fixed "
                                          "locally · since 1111111: 1 fixed, 1 new · reviewed before the push",
                                          "A push of what the review read locally needs no new review.", "fixed locally"],
                         "read in your checkout before the push (bin/localreview.py), and a push that held it")
        self.assertRegex(page.js("document.querySelector('.minecard .mwhen').textContent"), r"^[^#\s]",
                         "under the state's words; the number is under the title")
        places = "[...document.querySelectorAll('.finding .fline')].map(a => [a.textContent, a.title.split(',')[0], a.href])"
        self.assertEqual(page.js(places)[:2], [["src/retry.py:42", "src/retry.py", link], ["src/retry.py:50", "src/retry.py", link[:-2] + "50"]],
                         "where, first in each finding's row: the file's path and line, as the comments' (its row: the name alone)")
        self.assertEqual(page.js(places)[2][:2], ["tests/test_retry.py", "tests/test_retry.py"], "no line: the file alone")
        self.assertEqual(page.js("[document.querySelector('.minecard .mpart[data-part=open] .mohead').textContent,"
                                 " [...document.querySelectorAll('.finding > .ffold > summary')].map(e => e.textContent)]"),
                         ["Open · 2 that block", ["The fix", "The fix"]],
                         "the part's heading, \"Open\" and how many block; each fix behind a blue › with words; no fix, no fold")
        self.assertEqual(page.js("[...document.querySelectorAll('.finding')].map(f => [f.classList.contains('marked'),"
                                 " !!f.closest('.moitem').querySelector('.monew'), f.querySelector('[data-mark]').value])"),
                         [[False, False, ""], [False, True, ""], [True, False, "not relevant"]])
        self.assertIn("Fixed since 1111111: 1", page.js("document.querySelector('.mpart[data-part=review] .freview > details.fixedlist').textContent"))
        self.assertEqual(page.js("document.querySelectorAll('.minecard [data-revmine]').length"), 0, "its head is reviewed")
        # its head reviewed, findings open: push the fix, the next review reads GitHub (with automatic review off: Review now)
        self.assertEqual(page.js("document.querySelector('.minecard .pushhint').textContent"),
                         hint(page.js("state.background.active")))
        self.assertEqual([page.js(f"{card}(Object.assign({{}}, state.myPrs[0], {{current: false}}), {on})") for on in ("true", "false")],
                         [None, None], "pushed since the review: no hint")
        self.assertEqual([page.js(f"{card}(state.myPrs[0], {on})") for on in ("true", "false")], [hint(True), hint(False)])
        self.assertEqual(page.js(f"{card}(state.myPrs[0], true, false)"), "After a push, Review now starts the next private review.",
                         "its repo's Auto review off: a push starts nothing by itself")
        self.assertEqual([page.js(f"{card}(Object.assign({{}}, state.myPrs[0], {extra}), true)")
                          for extra in ("{background: {phase: 'reviewing', startedAt: '2026-09-25T10:00:00Z'}}",
                                        "{queued: {place: 1}}")], [None, None], "no hint while it runs or waits in line")
        line = ("(q => { const d = document.createElement('div'); d.innerHTML = mineCard.html(Object.assign({},"
                " state.myPrs[0], {queued: q, ready: null})); return d.querySelector('.state').textContent + ' ' + d.querySelector('.mwhen').textContent; })")
        self.assertEqual([page.js(f"{line}({q})") for q in ("{why: 'auto', place: 2}", "{why: 'auto', place: 1}")],
                         ["Queued 2nd", "Queued starts next"], "its place in its own queue")
        page.js("state.background = Object.assign({}, state.background, {atOnce: {prs: 1, mine: 2},"
                " runs: {prs: [], mine: ['api#198', 'api#197']}}); 0")
        self.assertEqual(page.js(f"{line}({{why: 'auto', place: 2}})"), "Queued 2nd · 2 workers, both busy")
        page.js("state.background.runs.mine = ['api#198']; 0")
        self.assertEqual(page.js(f"{line}({{why: 'auto', place: 2}})"), "Queued 2nd · 2 workers, 1 busy")
        page.js("state.background.atOnce = {prs: 1, mine: 1}; 0")
        waits = "{why: 'auto', place: 1, pushes: true, quietUntil: new Date(Date.now() + 300000).toISOString()}"
        self.assertRegex(page.js(f"{line}({waits})"), r"^Queued waits until you stop pushing · starts " + NEAR + r"$",
                         "a push waits until your pushes stop, and says when it starts")
        # a card drawn opened, as a click on its row leaves it: a folded My PRs card shows no button, the opened one's
        # are on its last line (cardBar)
        opened = ("((pr, s = mineState(pr)) => { const key = pr.repo + '#' + pr.number, was = mineFold[key];"
                  " mineFold[key] = {kind: foldKind(s), open: true}; const d = document.createElement('div');"
                  " d.innerHTML = mineCard.html(pr, s); if (was) mineFold[key] = was; else delete mineFold[key]; return d; })")
        self.assertEqual(page.js(f"({opened}(Object.assign({{}}, state.myPrs[0], {{current: false, queued: {waits}}}))"
                                 ".querySelector('.cardbar .revnow') || {}).textContent"), "Review now",
                         "Review now does not wait: its button stays")
        self.assertRegex(page.js(f"(() => {{ const w = state.watcher.interval; state.watcher.interval = 0;"
                                 f" const t = {line}({waits}); state.watcher.interval = w; return t; }})()"),
                         r"^Queued waits until you stop pushing · starts at a Check now from " + NEAR + r"$", "Manual")
        self.assertEqual(page.js(f"{line}({waits.replace('Date.now() + 300000', 'Date.now() - 1000')})"),
                         "Queued starts next", "the wait is over")
        soon = ("(more => { const was = state.background; state.background = Object.assign({}, was, {active: true});"
                f" const d = {opened}(Object.assign({{}}, state.myPrs[0], {{current: false, review: null, queued: null, background: null, ready: null}}, more));"
                " state.background = was;"
                " return [(d.querySelector('.state').textContent + ' ' + ((d.querySelector('.mwhen') || {}).textContent || '')).trim(), !!d.querySelector('.cardbar .revnow')]; })")
        self.assertEqual(page.js(f"{soon}({{startsByItself: true}})"),
                         ["Starts by itself", False],
                         "the next read queues it: it says so, no Review now (item: \"why do I have to do it manually?\")")
        reviewed = "{current: true, review: {head: state.myPrs[0].head, reviewedAt: '2026-09-25T10:00:00Z', summary: '', fixed: [], findings: []}}"
        self.assertTrue(page.js(f"{soon}({reviewed})[1]"), "reviewed at its head, nothing new: Review now is still there")
        self.assertEqual(page.js(f"{soon}({{startsByItself: false}})"), ["Not reviewed yet", True],
                         "automatic review off, Manual or a limit: Review now stays")
        self.assertRegex(page.js(f"{line}({waits.replace('auto', 'hours')})"), r"^Queued starts at ",
                         "outside the hours: the hours hold it, not the wait")
        page.js("window.copied = []; Object.defineProperty(navigator, 'clipboard', {configurable: true,"
                " value: {writeText: text => { copied.push(text); return Promise.resolve(); }}}); 0")
        row = "document.querySelector('[data-copy-id=\"f2\"]')"
        self.assertEqual(page.js(f"[{row}.textContent, !!{row}.querySelector('svg.robot'), {row}.closest('.fside') !== null]"),
                         ["Copy as prompt", True, True], "the robot after the text, on the right of the row")
        self.assertEqual([page.js(f"document.querySelector('{at}').title") for at in ('[data-copy-id=\"f2\"]', ".cardbar [data-copy]")],
                         ["The finding as text, to paste into a session open in this repo",
                          "The open findings as text, to paste into a session open in this repo"], "the hover says what is copied")
        page.js(f"{self.OPEN_ROW}('[data-copy-id=f2]')")
        page.click('[data-copy-id="f2"]')
        self.assertEqual(page.wait("copied.length && copied[0]"),
                         "Review finding\n\nsrc/retry.py:42\nThe retry never stops.\n\nSuggested fix:\n"
                         "for attempt in range(3):")
        page.click(".cardbar [data-copy]")
        self.assertEqual(page.wait("copied.length > 1 && copied[1]"),
                         "Review findings (2)\n\n1. src/retry.py:42\n   The retry never stops.\n\n   Suggested fix:\n"
                         "   for attempt in range(3):\n\n2. src/retry.py:50\n   The wait does not grow.\n\n   Suggested fix:\n"
                         "   time.sleep(2 ** attempt)", "the open ones only, each line under its number")
        self.assertEqual(page.js("promptOf([{file: 'a.py', line: 3, problem: 'Two\\nlines.\\n', fix: 'x = 1\\n'}, {file: 'b.py', problem: 'No fix.', fix: ''}])"),
                         "Review findings (2)\n\n1. a.py:3\n   Two\n   lines.\n\n   Suggested fix:\n   x = 1\n\n2. b.py\n   No fix.",
                         "every line under its number, no trailing blank lines, no fix line without a fix")
        for text in [*page.js("copied"), page.js("promptOf(state.myPrs[0].review.findings)")]:
            for step in ("Fix", "Change only", "run the tests", "commit", "push", "rebase", "--force"):
                self.assertNotIn(step, text, "the findings only: what to do is the session's call")
        # a finding about the PR's description: "description" where a file would be, no steps in its prompt
        desc = ("{id: 'f9', where: 'description', file: '', line: null, problem: 'It names the wrong ticket.',"
                " fix: 'Fixes ABC-1.', since: 'new', mark: '', link: 'https://github.com/acme/api/pull/199'}")
        about = ("(() => { const d = document.createElement('div'); d.innerHTML = mineCard.html(Object.assign({}, state.myPrs[0],"
                 f" {{review: Object.assign({{}}, state.myPrs[0].review, {{findings: [{desc}], fixed: []}})}})); return"
                 " [d.querySelector('.finding .fline').textContent, d.querySelector('.finding .fline').href,"
                 " d.querySelectorAll('.finding .fline').length, d.querySelector('.pushhint').textContent]; })()")
        self.assertEqual(page.js(about), ["description", "https://github.com/acme/api/pull/199", 1,
                                          hint(page.js("state.background.active"), "an edit of the PR")])
        self.assertEqual(page.js(f"promptOf([{desc}])"),
                         "Review finding\n\nThe PR description\nIt names the wrong ticket.\n\nSuggested fix:\nFixes ABC-1.")
        self.assertEqual(page.js(f"promptOf([state.myPrs[0].review.findings[0], {desc}])").split("\n\n")[3:],
                         ["2. The PR description\n   It names the wrong ticket.", "   Suggested fix:\n   Fixes ABC-1."],
                         "with others: numbered like them")
        edited = f"{opened}(Object.assign({{}}, state.myPrs[0], {{current: false, edited: true}})).querySelector('.mfacts').textContent"
        self.assertEqual(page.js(edited), "title or description edited since the review of 1990000: Review now reviews it again",
                         "the review's facts start the line: its size is on the row")
        page.js("(b => { b.value = 'done'; b.dispatchEvent(new Event('change')); })"
                "(document.querySelector('[data-mark][data-id=\"f2\"]')); 0")
        page.wait("document.getElementById('toastText').textContent === 'api #199: f2 marked done'")
        self.assertEqual(page.wait("(e => e && e.textContent)(document.querySelector('.minecard .pushhint'))"),
                         hint(page.js("state.background.active")), "one left: the same line")
        with open(os.path.join(box.state, "self-review", "api", "199.json")) as saved:
            self.assertEqual([f["mark"] for f in json.load(saved)["findings"]], ["done", "", "not relevant"])
        self.assertEqual(page.js("document.querySelector('.tab.on').textContent.trim()"), "My PRs 1", "f3 still open")
        page.js("(b => { b.value = 'done'; b.dispatchEvent(new Event('change')); })"
                "(document.querySelector('[data-mark][data-id=\"f3\"]')); 0")
        page.wait("document.getElementById('toastText').textContent === 'api #199: f3 marked done'")
        self.assertEqual(page.js("document.querySelector('.tab.on').textContent.trim()"), "My PRs", "no badge when none is open")
        self.assertEqual(page.js("document.querySelectorAll('.minecard .pushhint').length"), 0, "no hint when none is open")
        self.assertEqual(page.js("['state', 'mwhen'].map(c => document.querySelector('.minecard .' + c).className)"
                                 " .concat(document.querySelector('.minecard').classList.contains('open'))"),
                         ["state green", "mwhen", False], "all marked: green, folded by the rule")
        self.assertEqual(box.mutations(), [])
        page.click('[data-tab="all"]')
        self.assertEqual(page.js("[location.hash, document.querySelectorAll('.minecard').length]"), ["", 0])
        # the inline spinner is text-sized wherever it lands (it filled a My PRs card's width on a phone)
        sizes = page.js("""[document.querySelector('.card') || document.body, document.querySelector('.linkbtn') || document.body]
            .map(host => { const d = document.createElement('div'); d.innerHTML = ICON.spinner + 'Reviewing'; host.appendChild(d);
              const r = d.querySelector('svg').getBoundingClientRect(); d.remove(); return Math.round(Math.max(r.width, r.height)); })""")
        self.assertTrue(all(0 < size <= 20 for size in sizes), sizes)
        self.assertEqual(page.errors(), [])

    SURFACE = ("(card => (own => own !== 'rgba(0, 0, 0, 0)' ? own : getComputedStyle(card.closest('.band')).backgroundColor)"
               "(getComputedStyle(card).backgroundColor))")   # what a My PRs card's text sits on: its own surface, else the band's

    def test_my_prs_tab_badge_counts_the_prs_the_header_says_need_you(self):
        """A PR behind main needs you as a PR with a finding does: the tab's badge and the band's "need you" count both."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard')")
        page.js("""(() => { const one = state.myPrs[0], at = '2026-09-25T10:00:00Z';
            const review = findings => ({head: one.head, reviewedAt: at, summary: '', fixed: [], findings: findings.map((p, i) =>
              ({id: 'f' + i, file: 'src/a.py', line: 3, problem: p, fix: '', mark: '', since: 'earlier', link: one.url}))});
            const pr = (number, extra) => Object.assign({}, one, {number, current: true, queued: null, background: null, behindMain: null,
              review: review([])}, extra);
            state.myPrs = [pr(3, {}), pr(2, {behindMain: {branch: 'main', main: 'a0a0a0a'}}), pr(1, {review: review(['The retry never stops.'])})];
            render(); })(); 0""")
        self.assertEqual(page.js("[document.querySelector('.tab.on .badge').textContent, document.querySelector('.band.mine .counts b').textContent]"),
                         ["2", "2 need you"], "one finding and one behind main: both count, in the badge too")
        self.assertEqual(page.errors(), [])

    def groups_page(self, prs, tickets, before=""):
        """My PRs drawn from `prs` (each {number, ticket, findings}: a PR of yours that names that ticket, with that many
        open findings) and the groups the server would give for them (`tickets`), a read of GET /api/tickets/groups
        held to those; the group the page draws, once the part is in. before: JavaScript that runs first (a fake of
        the calls the groups' chats make)."""
        page = self.page(self.url + "#my-prs", ready="!!document.querySelector('.minecard')")
        page.js(before + """;((tickets, specs) => { const plain = api.get; api.get = (path, q) => path === '/api/tickets/groups'
            ? Promise.resolve({ok: true, login: true, tickets}) : plain(path, q);
          const one = state.myPrs[0], at = '2026-09-25T10:00:00Z';
          state.myPrs = specs.map(spec => Object.assign({}, one, {number: spec.number, ticket: spec.ticket, title: 'Change ' + spec.number,
            current: true, queued: null, background: null, behindMain: null, ready: null, head: 'a' + spec.number,
            review: {head: 'a' + spec.number, reviewedAt: at, summary: '', fixed: [], findings: Array.from({length: spec.findings || 0}, (_, i) =>
              ({id: 'f' + i, file: 'src/a.py', line: 3, problem: 'The retry never stops.', fix: '', mark: '', since: 'earlier', link: one.url}))}}));
          renderPrs(); })(%s, %s); 0""" % (json.dumps(tickets), json.dumps(prs)))
        return page

    @staticmethod
    def ticket(key, title, **more):
        return dict({"key": key, "story": key, "title": title, "url": f"https://acme.example/browse/{key}", "now": None,
                     "card": None, "running": False}, **more)

    def test_my_prs_groups_two_prs_of_one_ticket(self):
        """Two PRs that name one ticket show under one title line: "[API-9] Cancel an order", its Jira link, its count and
        its state sentence with whose move it is; a ticket with a PR that needs you comes first. The maintainer,
        2026-10-16: "My PRs should be grouped by ticket"."""
        page = self.groups_page([{"number": 11, "ticket": "API-9"}, {"number": 12, "ticket": "API-9"},
                                 {"number": 13, "ticket": "API-4", "findings": 1}],
                                {"API-9": self.ticket("API-9", "Cancel an order"), "API-4": self.ticket("API-4", "Close the check")})
        page.wait("document.querySelectorAll('.tgroup').length === 2")
        self.assertEqual(page.js("[...document.querySelectorAll('.tgroup')].map(g => g.dataset.ticket)"), ["API-4", "API-9"],
                         "what needs you first")
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 .minecard').length"), 2)
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 .tgtitle > *')].map(e => e.textContent)"),
                         ["[API-9] Cancel an order", "API-9 ↗", "2 PRs"])
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 .tglink')].map(a => [a.getAttribute('href'), a.target])"),
                         [["https://acme.example/browse/API-9", "_blank"]])
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .tgsay').textContent.trim()"), "Nothing for you now: Nothing found")
        self.assertEqual(page.js("document.querySelector('#ticket-API-4').classList.contains('tgone')"), True,
                         "one PR: its card is the ticket's, with no title line")
        self.assertEqual(page.errors(), [])

    def test_my_prs_story_groups_subtasks_prs(self):
        """The PRs of a story's subtasks group under the story's one title line, each subtask a muted line with its
        own PRs under it."""
        page = self.groups_page([{"number": 21, "ticket": "API-8"}, {"number": 22, "ticket": "API-9"}],
                                {"API-5": self.ticket("API-5", "Cancel an order"),
                                 "API-8": self.ticket("API-8", "Pay its refunds", story="API-5"),
                                 "API-9": self.ticket("API-9", "Tell its users", story="API-5")})
        page.wait("document.querySelectorAll('.tgroup').length === 1")
        self.assertEqual(page.js("document.querySelector('.tgroup').dataset.ticket"), "API-5")
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-5 > *')].map(e => e.classList.contains('tgsub') ? "
                                 "e.textContent.trim() : e.classList.contains('minecard') ? 'card' + e.dataset.key.split('#')[1] : e.className)"),
                         ["tghead", "API-8 ↗ · Pay its refunds", "card21", "API-9 ↗ · Tell its users", "card22"])
        self.assertEqual(page.errors(), [])

    def test_my_prs_pr_without_ticket_under_no_ticket(self):
        """A PR that names no ticket is in the last group, "No ticket"."""
        page = self.groups_page([{"number": 31, "ticket": None}, {"number": 32, "ticket": "API-9"}],
                                {"API-9": self.ticket("API-9", "Cancel an order")})
        page.wait("document.querySelectorAll('.tgroup').length === 2")
        self.assertEqual(page.js("[...document.querySelectorAll('.tgroup')].map(g => g.id)"), ["ticket-API-9", "ticket-none"])
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-none .tgtitle > *')].map(e => e.textContent)"), ["No ticket", "1 PR"])
        self.assertEqual(page.js("document.querySelectorAll('#ticket-none .minecard').length"), 1)
        self.assertEqual(page.errors(), [])

    def test_my_prs_started_ticket_without_pr_has_group(self):
        """A ticket whose PR Watch session runs has its group before any PR: its card's sentence and whose move it is,
        "No PR yet"; one that waits for you comes before the groups that need you."""
        card = {"say": "answer its question before the build.", "owner": "You:", "tone": "you", "steps": []}
        page = self.groups_page([{"number": 41, "ticket": "API-9", "findings": 1}],
                                {"API-9": self.ticket("API-9", "Cancel an order"),
                                 "API-6": self.ticket("API-6", "Close the check", running=True, card=card)})
        page.wait("document.querySelectorAll('.tgroup').length === 2")
        self.assertEqual(page.js("[...document.querySelectorAll('.tgroup')].map(g => g.dataset.ticket)"), ["API-6", "API-9"])
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-6 .pstate > *')].map(e => e.textContent.trim())"),
                         ["You", "answer its question before the build."])
        self.assertIn("No PR yet", page.js("document.querySelector('#ticket-API-6 .byline').textContent"))
        self.assertEqual(page.errors(), [])

    def test_my_prs_running_ticket_is_a_card(self):
        """A ticket whose PR Watch session runs is a card on My PRs, drawn with the PR card's parts (mockups/card-type-roles):
        its row with the state beside the title, the Read-Plan-Build-Test-PR steps, the PRs' cards (only there), the Plan
        line and the bar with Chat, Open terminal and Stop; Stop posts the ticket's version to /api/tickets/stop. The maintainer, 2026-10-16: "My PRs should be
        grouped by ticket", and 2026-10-20: "I want to be able to chat with the ticket card"."""
        steps = [{"name": name, "state": state, "words": words} for name, state, words in
                 [("Read", "done", "done"), ("Plan", "done", "2 criteria"), ("Build", "done", "done"),
                  ("Test", "done", "done"), ("PR", "run", "working")]]
        card = {"say": "its PRs are open, on My PRs.", "owner": "Nothing for you now:", "tone": "run", "word": "PR Watch works", "steps": steps,
                "repo": {"name": "api", "why": "", "needs": ""}, "prs": {"full": True, "line": ""},
                "criteria": [{"text": "A void settles its gifts", "status": "done"}, {"text": "A void shows in history", "status": ""}],
                "empty": "", "dialog": None, "term": True, "stop": True}
        page = self.groups_page([{"number": 11, "ticket": "API-9"}, {"number": 12, "ticket": "API-9"}],
                                {"API-9": self.ticket("API-9", "Cancel an order", running=True, card=card, version="3.2")},
                                before="window.posted = []; api.post = (path, body) => { posted.push([path, body]); return Promise.resolve({ok: true}); }")
        page.wait("!!document.querySelector('#ticket-API-9.tgcard')")
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .prow .title').textContent"), "[API-9] Cancel an order")
        self.assertTrue(page.js("document.querySelector('#ticket-API-9 .byline').textContent.startsWith('api · API-9 ↗ · 2 PRs · fully automatic')"))
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 > .top .pstate > *')].map(e => e.textContent.trim())"),
                         ["Nothing for you now", "its PRs are open, on My PRs."])
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 .mstage, #ticket-API-9 .mrhead').length"), 0,
                         "with PRs, their cards show the steps and the plan is not repeated")
        self.assertEqual(page.js("[document.querySelectorAll('#ticket-API-9 .minecard').length, "
                                 "document.querySelectorAll('#ticket-API-9 .tgprs-in .minecard').length]"), [2, 2], "the PRs show once, in the PRs row")
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .byline .tglink').getAttribute('href')"), "https://acme.example/browse/API-9")
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 [data-term]').length"), 1 if page.js("LOCAL_PAGE") else 0)
        page.click("#ticket-API-9 [data-tgstop]")
        page.click("#dlgB1")                              # Stop asks first
        page.wait("posted.length === 1")
        self.assertEqual(page.js("posted"), [["/api/tickets/stop", {"key": "API-9", "version": "3.2"}]])
        self.assertEqual(page.errors(), [])

    def test_my_prs_ticket_link_opens_my_prs_at_that_group(self):
        """My tickets' "On My PRs ›" is #my-prs/ticket/<KEY>: the page shows My PRs and lights that ticket's group."""
        card = {"say": "it builds the change.", "owner": "Nothing for you now:", "tone": "run", "word": "PR Watch works", "steps": [],
                "repo": {"name": "api", "why": "", "needs": ""}, "prs": {"full": False, "line": ""}, "criteria": [],
                "empty": "", "dialog": None, "term": True, "stop": True}
        page = self.groups_page([{"number": 11, "ticket": "API-4"}],
                                {"API-4": self.ticket("API-4", "Close the check"),
                                 "API-9": self.ticket("API-9", "Cancel an order", running=True, card=card, version="3.2")})
        page.wait("!!document.querySelector('#ticket-API-9.tgcard')")
        page.js("location.hash = '#all'; 0")
        page.wait("tab !== ':mine'")
        page.js("location.hash = '#my-prs/ticket/API-9'; 0")
        page.wait("tab === ':mine' && !!document.querySelector('#ticket-API-9.lit')")
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-4.lit').length"), 0)
        self.assertEqual(page.js("document.querySelectorAll('.cardgone').length"), 0, "never the 'no longer open' line")
        self.assertEqual(page.errors(), [])

    def test_my_prs_ticket_card_refused_stop_says_why_and_the_card_stays(self):
        """A Stop the server refuses (the ticket moved since the page read it) shows the reason in a toast and the card's
        Stop is there again; a card with no repo, steps or criteria draws its words and no rail, and Claude Code's
        question shows in its own row, answered in its window."""
        card = {"say": "pick an answer in its window.", "owner": "You:", "tone": "you", "steps": [],
                "dialog": {"text": "Which base?", "choices": ["main", "dev"]}, "stop": True}
        page = self.groups_page([{"number": 41, "ticket": "API-4"}],
                                {"API-4": self.ticket("API-4", "Close the check"),
                                 "API-9": self.ticket("API-9", "Cancel an order", running=True, card=card)},
                                before="window.posted = []; api.post = (path, body) => { posted.push([path, body]); "
                                       "return Promise.resolve({ok: false, message: 'This ticket changed: reload'}); }")
        page.wait("!!document.querySelector('#ticket-API-9.tgcard')")
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 .mstrip').length"), 0, "no steps: no strip")
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 .mpname')].map(e => e.textContent)"), ["In its window"])
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .mpbody').textContent"), "Which base? Answer it in its window.")
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 button:not([data-tgstop], .cbchat), #ticket-API-9 .tchoices').length"), 0)
        page.click("#ticket-API-9 [data-tgstop]")
        page.click("#dlgB1")                              # Stop asks first
        page.wait("document.querySelector('#toast').className.includes('bad')")
        self.assertEqual(page.js("document.querySelector('#toastText').textContent"), "This ticket changed: reload")
        page.wait("!!document.querySelector('#ticket-API-9 [data-tgstop]') && !document.querySelector('#ticket-API-9 [data-tgstop]').disabled")
        self.assertEqual(page.errors(), [])

    def test_my_prs_running_ticket_without_a_card_stays_a_plain_group(self):
        """A ticket whose session runs but has no card yet keeps the plain group: its title line, its chat, its PR."""
        page = self.groups_page([{"number": 41, "ticket": "API-9"}],
                                {"API-9": self.ticket("API-9", "Cancel an order", running=True)})
        page.wait("!!document.querySelector('#ticket-API-9')")
        self.assertEqual(page.js("document.querySelector('#ticket-API-9').className"), "tgroup")
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 > *')].map(e => e.className.split(' ')[0])"),
                         ["tghead", "tgchat", "card"])
        self.assertEqual(page.errors(), [])

    QUESTION = "Which states count as void: only Voided, or Cancelled too?"
    CHAT_FAKE = """window.fakeChat = {state: %(state)s, messages: [], posted: []};
        (plain => { api.get = (path, query) => {
          if (path === '/api/ticketchat') return Promise.resolve({ok: true, chats: {'API-9': {id: 'ab12cd34', on: fakeChat.state === 'started',
            line: %(line)s, waits: %(waits)s}}});
          if (path === '/api/chat') return Promise.resolve({ok: true, chat: {id: 'ab12cd34', spec: 'Ticket', state: fakeChat.state, hold: '',
            view: '', borrowed: true, buttons: {plan: ['Build it']}, tools: [], at: '', last: ''}, messages: fakeChat.messages, live: null, noAnswer: false});
          return plain(path, query); }; })(api.get);
        (plain => { api.post = (path, body) => {
          if (path === '/api/chat/send') { fakeChat.posted.push(body); fakeChat.messages.push({n: fakeChat.messages.length + 1, at: '2026-10-21T10:00:00Z',
            who: 'you', kind: 'say', text: body.text, fields: {sent: true}}); return Promise.resolve({ok: true, messages: [], chat: {}}); }
          return plain(path, body); }; })(api.post)"""

    def chat_group(self, state="started", line=QUESTION, waits=True):
        """My PRs with one PR of ticket API-9 and a ticket group whose session runs (or not), the Ticket chat's calls faked."""
        fake = self.CHAT_FAKE % {"state": json.dumps(state), "line": json.dumps(line), "waits": json.dumps(waits)}
        card = {"say": "answer its question before the build.", "owner": "You:", "tone": "you", "steps": []}
        page = self.groups_page([{"number": 41, "ticket": "API-9"}],
                                {"API-9": self.ticket("API-9", "Cancel an order", running=state == "started", card=card)}, before=fake)
        page.click("#ticket-API-9 .minecard > .top > .caret")   # a green card is folded: its bar, with Chat, shows once it opens
        page.wait("!!document.querySelector('#ticket-API-9 .cbchat:not([hidden])')")
        return page

    def test_my_prs_ticket_group_chat(self):
        """A ticket group has a Chat row under its title line: closed, it says what waits for you (amber); opened, it is the
        chat part, a typed message posts to /api/chat/send, and what the session said shows, also when the chat is opened
        again. The maintainer, 2026-10-20: "I want to be able to chat with the ticket card"."""
        page = self.chat_group()
        page.wait("!!document.querySelector('#ticket-API-9 .tgchat-line.waits')")
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .tgchat-line').textContent"), self.QUESTION)
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 > *')].map(e => e.className.split(' ')[0])"),
                         ["tghead", "tgrow", "tgrow", "tgbot"], "the card's rows: the PR's card, Chat; then the buttons")
        self.assertEqual(page.js("document.querySelectorAll('.cht').length"), 0, "closed: no chat yet")
        page.click("#ticket-API-9 .tgchat-row")
        page.wait("!!document.querySelector('#ticket-API-9 .cht')")
        self.assertEqual(page.js("document.querySelector('#ticket-API-9 .cht').getAttribute('aria-label')"), "Chat · API-9")
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 .cht-head button')].length"), 0, "no End chat on a borrowed session")
        page.js("""((box) => { box.value = 'Both: Voided and Cancelled'; box.dispatchEvent(new Event('input', {bubbles: true})); })(
          document.querySelector('#ticket-API-9 .cht textarea')); 0""")
        page.wait("!document.querySelector('#ticket-API-9 .cht-bar .primary').disabled")
        page.click("#ticket-API-9 .cht-bar .primary")
        page.wait("fakeChat.posted.length === 1")
        self.assertEqual(page.js("fakeChat.posted"), [{"id": "ab12cd34", "text": "Both: Voided and Cancelled", "texts": [], "files": []}])
        page.js("fakeChat.messages.push({n: 9, at: '2026-10-21T10:01:00Z', who: 'session', kind: 'say', text: 'Both count as void.', fields: {}}); 0")
        page.click("#ticket-API-9 .tgchat-row")            # folded, then opened again: the thread is read again
        page.click("#ticket-API-9 .tgchat-row")
        page.wait("[...document.querySelectorAll('#ticket-API-9 .cht-text')].some(e => e.textContent.includes('Both count as void.'))")
        self.assertEqual(page.js("[...document.querySelectorAll('#ticket-API-9 .cht-text')].map(e => e.textContent.trim())"),
                         ["Both: Voided and Cancelled", "Both count as void."])
        page.js("renderPrs(); 0")                          # My PRs draws again: the open chat stays open
        self.assertEqual(page.js("document.querySelectorAll('#ticket-API-9 .cht').length"), 1)
        self.assertEqual(page.errors(), [])

    def test_my_prs_ticket_chat_off_without_session(self):
        """With no session running for the ticket, the chat's box (beside the card) says why and Send is off."""
        page = self.chat_group(state="held", line="No session runs for this ticket.", waits=False)
        page.click("#ticket-API-9 .cbchat")
        page.wait("!!document.querySelector('#sideChat .cht textarea')")
        page.wait("document.querySelector('#sideChat .cht textarea').disabled")
        self.assertEqual(page.js("[document.querySelector('#sideChat .cht textarea').placeholder, "
                                 "document.querySelector('#sideChat .cht-send').disabled]"),
                         ["No session runs for this ticket", True])
        self.assertEqual(page.errors(), [])

    def test_my_prs_a_colour_and_a_word_per_state_what_needs_you_first_every_card_folds(self):
        """Each card of yours has one colour (its edge, a small word on its first line): amber findings, red behind main
        or conflicts, blue reviewing, grey queued or not reviewed, green clean. What needs you comes first and opens;
        the rest are one line each. A click on the first line opens or folds a card, kept until its state word changes.
        The maintainer: "myprs are too crammed, it's blending everything together color-wise as well", then "I want
        all of them to be collapsible"."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard')")
        # six PRs, in the server's order the reverse of the page's; set again before each look (a status read replaces them)
        page.js("""window.setMine = (more = {}) => { const one = state.myPrs[0], at = '2026-09-25T10:00:00Z';
            const review = (findings, head = one.head) => ({head, reviewedAt: at, summary: 'One gap left.', fixed: [], findings: findings.map((p, i) =>
              ({id: 'f' + i, file: 'src/a.py', line: 3, problem: p, fix: '', mark: '', since: 'earlier', link: one.url}))});
            const pr = (number, extra) => Object.assign({}, one, {number, current: true, queued: null, background: null, behindMain: null,
              review: review([])}, extra, more[number] || {});
            state.myPrs = [pr(6, {ready: Object.assign({}, one.ready, {ready: true, missing: [], line: {state: "ready", left: 0, items: []}})}), pr(5, {review: null, current: false}), pr(4, {queued: {why: 'auto', place: 2}}),
              pr(3, {background: {phase: 'reviewing', startedAt: at, name: 'pr-watch-api-3', attach: 'tmux attach'}}),
              pr(2, {behindMain: {branch: 'main', main: 'a0a0a0a'}}), pr(1, {review: review(['The retry never stops.'])})];
            renderPrs(); return 0; }; setMine()""")
        cards = "[...document.querySelectorAll('.minecard')].map(c => [c.id.replace('mine-api-', ''), c.querySelector('.state').textContent, c.className.replace('card minecard ', '')])"
        self.assertEqual(page.js(f"setMine(), {cards}"),
                         [["1", "1 finding", "s-amber open"], ["2", "Behind main", "s-red open"], ["3", "Reviewing", "s-blue"],
                          ["4", "Queued", "s-grey"], ["5", "Not reviewed yet", "s-grey"], ["6", "Nothing found", "s-green"]],
                         "what needs you first and open; reviewing, queued, not reviewed, then the clean ones, folded")
        self.assertEqual(page.js("[document.querySelector('.band.mine > h2').textContent, document.querySelector('.band.mine > .bandnote').textContent]"),
                         ["My PRs 6Auto-rebase?", "2 need you · 1 reviewing · 1 queued · 1 not reviewed · 1 clean · private, nothing goes to GitHub"])
        self.assertEqual(page.js("getComputedStyle(document.querySelector('.band.mine > h2')).textTransform"), "none")
        folded = "[...document.querySelectorAll('.minecard:not(.open)')].map(c => [...c.children].map(e => e.className))"
        self.assertEqual(page.js(f"setMine(), {folded}"), [["top", "minerail"], ["top"], ["top"], ["top"]],
                         "folded: one row, and Reviewing now's bar while its review runs (ui/reviewrail/), never while it waits")
        self.assertEqual(page.js("setMine(), [...document.querySelectorAll('.minecard .revnow, .minecard .stop')]"
                                 ".map(b => [b.closest('.card').id, b.textContent, !!b.closest('.cardbar')])"),
                         [["mine-api-1", "Review now", True], ["mine-api-2", "Review now", True]],
                         "an open card's Review now is in its bar (greyed here: reviews are off); a folded card shows "
                         "no button, a click on its first line opens it")
        self.assertEqual(page.js("setMine(), document.querySelectorAll('.minecard .top button:not(.caret)').length"), 0,
                         "no button on a card's title line")
        self.assertEqual(page.js("setMine(), ['mine-api-1', 'mine-api-6'].map(id => (s => [s.marginLeft, s.marginBottom, s.paddingBottom,"
                                 " s.borderLeftWidth, s.borderTopLeftRadius, s.boxShadow === 'none'])(getComputedStyle(document.getElementById(id))))"),
                         [["10px", "10px", "14px", "0px", "8px", False], ["0px", "5px", "0px", "0px", "0px", True]],
                         "an opened card on its own surface, 10 px in from the band, round, a faint edge (mockups/cardparts:"
                         " .k-well), its buttons 14 px over its edge as at its sides; closed rows on the band's surface: no"
                         " box, no coloured edge")
        fill = "(e => getComputedStyle(e).backgroundColor)"
        self.assertEqual(page.js(f"setMine(), [{fill}(document.getElementById('mine-api-6')), {fill}(document.getElementById('mine-api-1'))"
                                 f" !== {fill}(document.querySelector('.band.mine')), {fill}(document.getElementById('mine-api-1')) !== 'rgba(0, 0, 0, 0)']"),
                         ["rgba(0, 0, 0, 0)", True, True], "the opened card's fill differs from the band's; a closed row has none")
        self.assertEqual(page.js("setMine(), (c => [...c.children].map(e => e.className))(document.getElementById('mine-api-1'))"),
                         ["top", "mstrip built", "rfold ok", "mreview", "cardbar"],
                         "open: where it stands, the Not ready fold, the review, the buttons last (1cafdf7a0)")
        self.assertEqual(page.js("[...document.querySelectorAll('#mine-api-1 .mrhead')].map(p => p.textContent)"), ["Review"],
                         "one Review row, its body folded under the criteria's count (6fbbbfb18)")
        self.assertEqual(page.js("document.querySelector('#mine-api-1 .rvline .pushhint').textContent"),
                         page.js("pushNext(state.myPrs[5], 'a push')"), "the review's line says what starts the next review, no button")
        self.assertEqual(page.js("[...document.querySelectorAll('#mine-api-1 .cardbar .acts > .linkbtn')].map(b => b.textContent)"),
                         ["Review now"], "Copy all as prompt and Send all are in the ⋯ menu (the rare buttons)")
        self.assertEqual(page.js("[...document.querySelectorAll('#mine-api-1 .cbmenu button')].map(b => b.textContent.trim())"),
                         ["Copy all as prompt", "Send all to my session", "Waits for someone…"])
        # the first line folds and opens, its title too; its "#N ↗" link and the buttons do not
        click = "(sel => { setMine(); document.querySelector(sel).click(); return document.querySelector(sel).closest('.card').classList.contains('open'); })"
        self.assertTrue(page.js(f"{click}('#mine-api-6 .pwhat .byline')"), "a click on the row opens a folded card")
        self.assertTrue(page.js("setMine(), document.getElementById('mine-api-6').classList.contains('open')"), "kept across renders")
        self.assertEqual(page.js("(c => [...c.children].map(e => e.className))(document.getElementById('mine-api-6'))"),
                         ["top", "mstrip built", "rfold ok", "mreview", "cardbar"])
        self.assertEqual(page.js("document.querySelector('#mine-api-6 .mfacts').textContent"), "reviewed at "
                         + page.js("state.myPrs[0].head.slice(0, 7)") + ": nothing found")
        under = ("(fold => { state.merged = Object.assign({}, state.merged, {mine: []}); if (fold) mineFold['api#6'].open = false;"
                 " setMine(); const band = document.querySelector('.band.mine'), last = band.lastElementChild;"
                 " return [last.id, Math.round(band.getBoundingClientRect().bottom - last.getBoundingClientRect().bottom)]; })")
        self.assertEqual(page.js(f"{under}(false)"), ["mine-api-6", 10],
                         "the last card opened: the band keeps its 10 px under it (the margin ran out through the band's"
                         " bottom, the maintainer 2026-10-09: \"that missing padding at the bottom bothers me\")")
        self.assertEqual(page.js(f"{under}(true)"), ["mine-api-6", 5],
                         "folded: 5 px under the row, so its hover wash (1 px in) keeps the 6 px gap it has at its sides")
        gap = page.js("(band => { const w = document.querySelector('#mine-api-6 > .top > .caret').getBoundingClientRect(),"
                      " b = band.getBoundingClientRect(); return [Math.round(w.left - b.left), Math.round(b.bottom - w.bottom)]; })"
                      "(document.querySelector('.band.mine'))")
        self.assertLessEqual(abs(gap[0] - gap[1]), 1, f"the last row's wash: its gap under it equals its gap at the side {gap}")
        page.js("mineFold['api#6'].open = true; 0")
        self.assertFalse(page.js(f"{click}('#mine-api-1 .caret')"), "the row's button folds an open one")
        self.assertEqual(page.js("setMine(), document.querySelector('#mine-api-1 .caret').getAttribute('aria-expanded')"), "false")
        page.js("setMine(); document.querySelector('#mine-api-2 a.pnum').addEventListener('click', e => e.preventDefault()); 0")
        self.assertTrue(page.js("document.querySelector('#mine-api-2 a.pnum').click(), document.getElementById('mine-api-2').classList.contains('open')"),
                        "its \"#2 ↗\" opens the PR, never folds the card")
        self.assertEqual(page.js("Object.keys(mineFold).sort()"), ["api#1", "api#6"])
        self.assertFalse(page.js("setMine(), document.querySelector('#mine-api-2 .title').click(), document.getElementById('mine-api-2').classList.contains('open')"),
                         "a click on its title folds it: the title is plain words")
        page.js("delete mineFold['api#2']; setMine(); 0")
        more = "{1: {review: Object.assign({}, state.myPrs[5].review, {findings: state.myPrs[5].review.findings.concat("\
               "[Object.assign({}, state.myPrs[5].review.findings[0], {id: 'f9'})])})}}"
        self.assertEqual(page.js(f"(m => (setMine(m), [document.querySelector('#mine-api-1 .state').textContent,"
                                 f" document.getElementById('mine-api-1').classList.contains('open')]))({more})"),
                         ["2 findings", True], "a new state word: the rule again, it needs you, open")
        self.assertEqual(page.js("Object.keys(mineFold).sort()"), ["api#6"])
        said = "(sel => { reviewMineSaid['api#5'] = 'Over the size limit'; setMine(); if (sel) document.querySelector(sel).click();" \
               " const c = document.getElementById('mine-api-5'); return [c.classList.contains('open'), (c.querySelector('.refused') || {}).textContent || null]; })"
        self.assertEqual(page.js(f"{said}()"), [True, "Over the size limit"], "a refused Review now opens its card and says why")
        self.assertEqual(page.js(f"{said}('#mine-api-5 .caret')"), [False, None], "and it folds again")
        page.js("delete reviewMineSaid['api#5']; delete mineFold['api#5']; 0")
        self.assertEqual(page.js("setMine({4: {behindMain: {branch: 'main', conflicts: true}, ready: (m => ({ready: false, approval: false, missing: [m],"
                                 " line: {state: 'not', left: 1, items: [m]}, headsUp: []}))({point: 6, kind: 'conflict', say: 'Conflicts with main · you', owner: 'you'})}}), (c => [c.querySelector('.state').textContent,"
                                 " c.classList.contains('open'), c.querySelector('.behind span').textContent])(document.getElementById('mine-api-4'))"),
                         ["Queued", True, "Conflicts with main."], "queued, still behind: open, the red line in view")
        page.js("setMine(); 0")
        for theme in THEMES:                              # each state's word readable on the card
            with self.subTest(theme=theme):
                page.js(f"applyTheme('{theme}')")
                for colour, under in page.js(f"setMine(), [...document.querySelectorAll('.minecard .state')].map(e => [getComputedStyle(e).color,"
                                             f" {self.SURFACE}(e.closest('.minecard'))])"):   # an opened card: its own surface
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))   # a color-mix()
        outside = """[...document.querySelectorAll('.minecard')].flatMap(card => { const c = card.getBoundingClientRect();
            return [...card.querySelectorAll('*')].filter(e => { const r = e.getBoundingClientRect();
              return r.width && (r.left < c.left - 0.5 || r.right > c.right + 0.5); }).map(e => e.className.baseVal ?? e.className); })"""
        for width in (1240, 390):
            with self.subTest(width=width):
                page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": width < 700})
                self.assertEqual(page.js(f"setMine(), {outside}"), [], "nothing past the card's edges")
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors(), [])

    def test_my_prs_says_a_branch_behind_main_with_a_prompt_that_states_it(self):
        """An own PR whose branch lacks its base's head: a red line under the status ("Behind main (a0a0a0a): 3 commits
        of main are not in this branch."; "Behind main" links the PR's page, where Update branch is, its hover the
        Stale main status's words; never the status's run on main, the maintainer 2026-10-07), and Copy as prompt, whose
        text states the branch's state only: no fetch, rebase, test or push step. Conflicts say so (with the files
        Auto-rebase met); a repo without the workflow is asked compare main...head, which also gives the branch's base;
        an up-to-date PR has no line. A PR on another PR's branch names that branch and that PR, never main ("1 commit
        of feature/x-1 (#212) is not in this branch"). Nothing goes to GitHub. The maintainer: "no action I can take
        here from UI",
        "only prompts ... or at least a message visible in UI red", then "copy as prompt shouldn't instruct to do
        anything dangerous, it's up to the individual user's session"."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        run, here = "https://github.com/acme/api/actions/runs/1990", "https://github.com/acme/api/pull/199"
        said = "main moved to a0a0a0a: update this branch so the checks run on it"
        own = lambda change: box.repo("acme/api", lambda d: change(next(p for p in d["prs"] if p["number"] == 199)))
        own(lambda pr: pr.update(statusCheckRollup=[{"__typename": "StatusContext", "context": "Stale main",
                                                     "state": "FAILURE", "targetUrl": run, "description": said}]))
        box.repo("acme/api", lambda d: d.update(merge_base={"1990000000000000000000000000000000000199": "f" * 40}))
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard')")
        line = "(e => e && [e.querySelector('span').textContent, (e.querySelector('a') || {}).href || null])(document.querySelector('#mine-api-199 .behind'))"
        self.assertEqual(page.js(line), ["Behind main (a0a0a0a): main has commits that are not in this branch.", here],
                         "the check says so, compare counts none: no number")
        self.assertEqual(page.js("document.querySelector('#mine-api-199 .behind a').title"), said, "the status's words")
        self.assertNotIn(run, page.js("document.getElementById('mine-api-199').outerHTML"), "the run on main: nowhere")
        self.assertEqual(page.js("(c => [c.querySelector('.mparts > .mpart').dataset.part, c.querySelector('.mpart > .mpname').textContent,"
                                 " !!c.querySelector('.mparts > .mpart:first-child > .mpbody > .behind:first-child')])(document.getElementById('mine-api-199'))"),
                         ["branch", "Branch", True], "under its row and its sentence, the first part, before the rest")
        self.assertEqual(page.js("(c => [c.className, c.querySelector('.state').textContent])(document.getElementById('mine-api-199'))"),
                         ["card minecard s-red open", "Behind main"], "red, and open: it needs you")
        page.js("window.copied = []; Object.defineProperty(navigator, 'clipboard', {configurable: true,"
                " value: {writeText: text => { copied.push(text); return Promise.resolve(); }}}); 0")
        button = "document.querySelector('#mine-api-199 .behind [data-rebase]')"
        self.assertEqual(page.js(f"[{button}.textContent, !!{button}.querySelector('svg.robot'), {button}.title]"),
                         ["Copy as prompt", True, "The branch's state as text, to paste into a session open in this repo"])
        page.click("#mine-api-199 .behind [data-rebase]")
        self.assertEqual(page.wait("copied.length && copied[0]"), f"Branch behind main: main is at a0a0a0a; the branch's base is {'f' * 7}.",
                         "the Stale main check says it; compare gives the base")
        page.wait("document.getElementById('toastText').textContent === 'Copied the prompt'")
        for theme in THEMES:                              # red, readable on the card
            with self.subTest(theme=theme):
                page.js(f"applyTheme('{theme}')")
                colour = page.js("getComputedStyle(document.querySelector('#mine-api-199 .behind span')).color")
                under = page.js(f"{self.SURFACE}(document.getElementById('mine-api-199'))")   # opened: its own surface
                self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        outside = """(c => [...c.querySelectorAll('*')].filter(e => { const r = e.getBoundingClientRect(), b = c.getBoundingClientRect();
            return r.width && (r.left < b.left - 0.5 || r.right > b.right + 0.5); }).map(e => e.className || e.tagName))(document.getElementById('mine-api-199'))"""
        for width in (1240, 390):
            with self.subTest(width=width):
                page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": width < 700})
                page.js("render(); 0")
                self.assertEqual(page.js(outside), [], "the line stays inside the card")
        reread = lambda: (box.read_cards(), page.js("load(); 0"))   # the next check's cards
        own(lambda pr: (pr.pop("statusCheckRollup"), pr.update(mergeable="CONFLICTING")))
        reread()
        self.assertEqual(page.wait(f"(l => l && l[0].startsWith('Conflicts') && l)({line})"), ["Conflicts with main.", None])
        self.assertEqual(page.js("document.querySelector('#mine-api-199 .state').textContent"), "Conflicts")
        conflicts = ("(r => { const pr = Object.assign({}, state.myPrs[0], {rebase: r}), d = document.createElement('div');"
                     " d.innerHTML = rebaseUi.line(pr); return [d.querySelector('span').textContent, rebaseUi.prompt(pr)]; })")
        self.assertEqual(page.js(f"{conflicts}(null)")[1], f"Branch behind main: main is at a0a0a0a; the branch's base is "
                         f"{'f' * 7}.\nConflicts with main.", "compare was asked for this head: its base too")
        met = ("{state: 'skipped', why: 'conflicts', text: 'not rebased: conflicts with main in a.py, b.py', files: ['a.py', 'b.py'],"
               " main: state.myPrs[0].behindMain.main + '0'.repeat(33)}")
        self.assertEqual(page.js(f"{conflicts}({met})"), ["Conflicts with main in a.py, b.py.",
                         f"Branch behind main: main is at a0a0a0a; the branch's base is {'f' * 7}.\nConflicts with main in: a.py, b.py."],
                         "the files Auto-rebase met at this head and main")
        self.assertEqual(page.js(f"{conflicts}({met.replace('state.myPrs[0].behindMain.main', chr(39) + 'b' * 7 + chr(39))})")[0],
                         "Conflicts with main.", "met at an older main: its files may differ")
        compares = lambda: [c for c in box.calls() if "/compare/" in " ".join(c.get("args") or [])]
        self.assertEqual(len(compares()), 1, "compare asked once for this head and main (the red check's read, then none)")
        new_head = "1991000000000000000000000000000000000199"
        box.repo("acme/api", lambda d: d.update(behind={new_head: 3}, merge_base={new_head: "3f2c1d0" + "0" * 33}))
        own(lambda pr: pr.update(mergeable="MERGEABLE", headRefOid=new_head))
        reread()
        self.assertEqual(page.wait(f"(l => l && l[0].startsWith('Behind') && l)({line})"),
                         ["Behind main (a0a0a0a): 3 commits of main are not in this branch.", None])
        page.click("#mine-api-199 .behind [data-rebase]")
        self.assertEqual(page.wait("copied.length > 1 && copied[1]"),
                         "Branch behind main: main is at a0a0a0a; the branch's base is 3f2c1d0.")
        box.repo("acme/api", lambda d: d.update(main_sha="a1" * 20, behind={}))
        reread()
        page.wait("!document.querySelector('#mine-api-199 .behind') && state.myPrs.length === 1")
        self.assertEqual(len(compares()), 3, "asked again after main moved")
        box.repo("acme/api", lambda d: d.update(default_branch="develop"))
        own(lambda pr: pr.update(mergeable="CONFLICTING", baseRefName="release"))
        reread()
        self.assertEqual(page.wait(f"{line}"), ["Conflicts with release.", None], "the PR's own base, by name")
        page.js(f"{self.OPEN_ROW}('#mine-api-199 .behind [data-rebase]')")   # a conflict: its line in its Open row
        page.click("#mine-api-199 .behind [data-rebase]")
        self.assertEqual(page.wait("copied.length > 2 && copied[2]"), "Branch behind release.\nConflicts with release.",
                         "another base: no sha of the default branch")
        for text in page.js("copied"):
            for step in ("Fix", "fetch", "Fetch", "rebase", "run the tests", "commit", "push", "--force"):
                self.assertNotIn(step, text, "the branch's state only")
        self.assertIn(["api", "repos/acme/api/branches/release", "--jq", "{sha: .commit.sha}"],
                      [c.get("args") for c in box.calls()], "another base is compared too, at its own head")
        self.assertEqual(len(compares()), 3, "its head is main's here: the compare already kept")
        stacked = "2120000000000000000000000000000000000212"     # billing #73 on #72's branch, 1 behind it
        box.repo("acme/api", lambda d: (next(p for p in d["prs"] if p["number"] == 212).update(headRefName="feature/x-1"),
                                        d.update(behind={new_head: 1})))
        own(lambda pr: pr.update(mergeable="MERGEABLE", baseRefName="feature/x-1", statusCheckRollup=[
            {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "targetUrl": run}]))
        reread()
        word = "(s => [s.textContent, s.title])(document.querySelector('#mine-api-199 .state'))"
        self.assertEqual(page.wait(f"(w => w[0] === 'Base moved' && w)({word})"), ["Base moved", ""],
                         "another open PR's branch moved: grey Base moved, never main")
        self.assertEqual(page.js("document.getElementById('mine-api-199').className"), "card minecard s-grey",
                         "quiet: folded, it does not need you")
        page.click("#mine-api-199 .top .byline")
        self.assertEqual(page.wait(f"(l => l && l)({line})"),
                         ["Base moved: 1 commit of feature/x-1 (#212) is not in this branch.", here])
        self.assertEqual(page.js("document.querySelector('#mine-api-199 .behind').className"), "behind moved", "its line muted")
        self.assertNotIn("main", page.js("document.querySelector('#mine-api-199 .behind').textContent"))
        self.assertIn(f"/compare/{stacked}...{new_head}", " ".join(" ".join(c.get("args") or []) for c in compares()),
                      "compared with #212's head, read with the PR list")
        long = "a-very-long-branch-name-for-the-fix-of-the-week"
        box.repo("acme/api", lambda d: d.update(branches={long: "4" * 40}))
        own(lambda pr: pr.update(baseRefName=long))
        reread()
        self.assertEqual(page.wait(f"(w => w[0] !== 'Base moved' && w)({word})"),
                         ["Behind a-very-long-branch-name…", f"Behind {long}"], "cut to fit, whole in its hover")
        self.assertEqual(page.js(line)[0], f"Behind {long}: 1 commit of {long} is not in this branch.",
                         "no PR's branch: its head read from GitHub, and no number")
        self.assertIn(f"/compare/{'4' * 40}...{new_head}", " ".join(" ".join(c.get("args") or []) for c in compares()))
        self.assertEqual(box.mutations(), [])
        self.assertEqual(box.unhandled(), [])
        self.assertEqual(page.errors(), [])

    def test_my_prs_fix_switch_in_the_flow_saves_at_once_and_logs_the_flip(self):
        """Item: "Findings reach your Claude session in the repo by themselves", then "Auto-fix per PR", then "My PRs'
        switches as one flow". Fix (Auto-fix, on by default) is the flow's second step, after Review; a flip
        saves auto_fix.on at once, one settings.log line."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('[data-switch=auto-fix]')")
        box_js = "document.querySelector('[data-switch=auto-fix]')"
        self.assertEqual(page.js(f"[{box_js}.checked, !!{box_js}.closest('.mineflow'), {box_js}.closest('.switch').querySelector('b').textContent,"
                                 f" {box_js}.closest('.switch').querySelector('.swhelp').dataset.help, {box_js}.getAttribute('aria-label')]"),
                         [True, True, "Fix", "auto_fix", "Auto-fix"], "on by default, in the flow, its name says what it does")
        fixing = lambda: json.loads(box.read("config.json")).get("auto_fix")   # noqa: E731
        page.click("[data-switch=auto-fix] + .track")
        self.assertEqual(box.wait_for(fixing), {"on": False}, page.js("$('toastText').textContent"))
        page.wait("!state.autoFix.on && !locks.size")
        self.assertIn("auto_fix.on: true → false (dashboard: Auto-fix switch)", box.state_file("settings.log"))
        self.assertFalse(page.js(f"{box_js}.checked"))
        page.click("[data-switch=auto-fix] + .track")
        self.assertTrue(box.wait_for(lambda: fixing() == {"on": True}))
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors(), [])

    def test_the_automation_tab_turns_the_keys_of_the_steppers(self):
        """Item: "Settings has an Automation tab". Three groups, each head before its first row; a switch of the
        tab is the same key as its stepper: Merge turned on in My PRs' flow shows on in the tab, and turned off
        there and saved it is off in the config and in the flow."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('[data-switch=auto-merge]')")
        page.click("[data-switch=auto-merge] + .track")
        merging = lambda: json.loads(box.read("config.json")).get("auto_merge", {}).get("on")   # noqa: E731
        self.assertTrue(box.wait_for(merging), page.js("$('toastText').textContent"))
        page.wait("state.autoMerge.on && !locks.size")
        page.js("location.hash = '#settings/automation'; 0")
        page.wait("cfgDrawn && !!document.getElementById('f_auto_merge_on')")
        heads = "[...document.querySelectorAll('#sec_automation .agroup')].map(h => [h.textContent, h.nextElementSibling.querySelector('[data-key]').dataset.key])"
        self.assertEqual(page.js(heads), [["Your tickets", "tickets.auto_plan"], ["Your PRs", "auto_review.mine.on"],
                                          ["Teammates' PRs", "auto_review.on"]])
        self.assertTrue(page.js("document.getElementById('f_auto_merge_on').checked"), "the stepper's flip is in the tab")
        page.js("document.getElementById('cfgSearch').focus(); document.getElementById('cfgSearch').select()")
        page.call("Input.insertText", {"text": "merge"})
        self.assertEqual(page.js("[...document.querySelectorAll('#sec_automation .agroup')].filter(h => h.getClientRects().length).length"),
                         0, "a search shows the matching rows, not the heads of the groups")
        page.js("document.getElementById('cfgSearch').select()")
        page.key("Backspace", 8)
        page.click("#f_auto_merge_on + .track")
        page.click("#cfgSave")
        self.assertTrue(box.wait_for(lambda: merging() is False), "saved from the tab")
        page.click("#cfgClose")
        page.wait("!document.getElementById('settings').classList.contains('open')")
        page.wait("!document.querySelector('[data-switch=auto-merge]').checked")
        self.assertEqual(page.errors(), [])

    def test_my_tickets_flow_names_the_first_switch_that_is_off(self):
        """Item: "Settings has an Automation tab": the My tickets stepper says where the flow stops."""
        page = self.page()
        tail = lambda on, mine: page.js(f"mineFlow.tickets({on}, () => {{}}, action => !{mine}.includes(action)).tail")   # noqa: E731
        both = "{plan: true, build: true}"
        self.assertEqual(tail(both, "[]"), "then My PRs: Review, Fix, Push, Merge", "all on: nothing stops it")
        self.assertEqual(tail(both, "['auto-merge']"), "then My PRs: Review, Fix, Push, Merge · stops at Merge: off")
        self.assertEqual(tail("{build: true}", "[]"), "then My PRs: Review, Fix, Push, Merge · stops at Plan: off")
        self.assertEqual(tail(both, "['auto-fix']"), "then My PRs: Review, Fix, Push, Merge · stops at Fix: off")
        self.assertEqual(page.errors(), [])

    def test_my_prs_auto_rebase_switch_next_to_the_title_and_what_it_did_on_the_card(self):
        """Item: "My PRs rebase themselves when main moves". The switch next to "My PRs" (off by default) saves
        auto_rebase.on at once, logged as the switch; a card behind main says it is rebased at the next check, a skip
        of this head stays red with its details, and a push it made says what it did."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        head = "1990000000000000000000000000000000000199"
        box.repo("acme/api", lambda d: d.update(behind={head: 2}))
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('#mine-api-199 .behind')")
        self.assertEqual(page.js("[$('autoRebase').checked, $('rebaseSw').parentElement.tagName, !!document.querySelector('.rbnote')]"),
                         [False, "H2", False], "off by default, in the title")
        page.click("#autoRebase")
        rebasing = lambda: json.loads(box.read("config.json")).get("auto_rebase")
        self.assertEqual(box.wait_for(rebasing), {"on": True}, page.js("$('toastText').textContent"))
        page.wait("state.autoRebase.on && !locks.size")
        self.assertIn("auto_rebase.on: false → true (dashboard: Auto-rebase switch)", box.state_file("settings.log"))
        self.assertEqual(page.js("[$('autoRebase').checked, document.querySelector('#mine-api-199 .rbnote').textContent]"),
                         [True, "Auto-rebase is on: rebased at the next check."])
        note = "(renderPrs(), document.querySelector('#mine-api-199 .rbnote').textContent)"
        self.assertEqual(page.js(f"state.watcher = Object.assign({{}}, state.watcher, {{interval: 0}}), {note}"),
                         "Auto-rebase is on: rebased at the next Check now.", "Manual: never by itself")
        self.assertEqual(page.js(f"state.autoReview.hours = Object.assign({{}}, state.autoReview.hours, {{active: false, from: '08:00'}}),"
                                 f" state.watcher.interval = 60, {note}"),
                         "Auto-rebase is on: rebased when the working hours start (08:00).")
        skipped = {"state": "skipped", "why": "check", "text": "not rebased: the check failed (make test)",
                   "detail": "Test x failed", "main": "a0" * 20, "head": head, "base": "main", "at": "2026-09-25T10:00:00Z"}
        box.put_state("rebase/api.json", {"199": skipped})   # whole: the dashboard reads it the moment it is there
        reread = lambda: (box.read_cards(), page.js("load(); 0"))   # the next check's cards
        reread()
        skip = "document.querySelector('#mine-api-199 .behind .rbskip')"
        self.assertTrue(page.wait(f"{skip} && {skip}.textContent.startsWith('Not rebased: the check failed (make test) (')"))
        self.assertEqual(page.js("document.querySelector('#mine-api-199 .behind details pre').textContent"), "Test x failed")
        self.assertIsNone(page.js("document.querySelector('#mine-api-199 .rbnote')"), "a skip says why, not that it comes")
        new = "1992000000000000000000000000000000000199"
        box.repo("acme/api", lambda d: (next(p for p in d["prs"] if p["number"] == 199).update(headRefOid=new),
                                        d.update(behind={})))
        rebased = {"state": "rebased", "text": "rebased on main a0a0a0a, patches unchanged, check passed",
                   "main": "a0" * 20, "head": head, "newHead": new, "base": "main", "at": "2026-09-25T10:00:00Z"}
        box.put_state("rebase/api.json", {"199": rebased})
        reread()
        page.wait("(state.myPrs[0].rebase || {}).state === 'rebased'")
        page.click("#mine-api-199 .caret")                 # nothing needs you now: folded, a click opens it
        line = "document.querySelector('#mine-api-199 .rebased')"
        self.assertTrue(page.wait(f"{line} && {line}.textContent.startsWith('Rebased on main a0a0a0a, patches unchanged, check passed · ')"))
        self.assertIsNone(page.js("document.querySelector('#mine-api-199 .behind')"))
        page.click("#autoRebase")
        self.assertTrue(box.wait_for(lambda: rebasing() == {"on": False}))
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors(), [])

    def test_rebase_now_asks_first_and_the_one_switch_in_the_panel(self):
        """Item: "Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch". Rebase now on a card
        behind main asks first (the push, main, what follows, the check; Cancel focused, a red Rebase), then sends the
        press; the card says Rebasing… while it runs. Two behind: Rebase all behind (2) in the title. Item: "Auto-rebase
        has one switch, not one per repo": Repos has no Auto-rebase switch and the server takes no repo's. The panel:
        Auto-rebase after Notifications, Rebase now on the row."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        head = "1990000000000000000000000000000000000199"
        box.repo("acme/api", lambda d: (d.update(behind={head: 2}), next(p for p in d["prs"] if p["number"] == 199).update(
            headRefName="feature/x", latestReviews=[{"author": {"login": "lena"}, "state": "APPROVED"}])))
        box.edit_config(lambda c: c["repos"][0].update(auto_rebase={"check": "make test"}))
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('#mine-api-199 .behind')")
        page.click("#mine-api-199 [data-rebasenow]")
        page.wait("$('dialog').classList.contains('open') && !!document.querySelector('#rbaskBody .rbask')")
        self.assertEqual(page.js("[...document.querySelectorAll('#rbaskBody .rbask > span')].map(e => e.textContent)"),
                         ["Pushes", "feature/x 1990000 → (new head) with --force-with-lease", "Main",
                          "a0a0a0a (2 commits ahead of the branch)", "Then", "CI reruns · approvals by lena may be dismissed",
                          "Check", "make test before the push"])
        self.assertEqual(page.js("(() => { const d = document.createElement('div'); rebaseUi.draw(d, {prs: [Object.assign("
                                 "{}, rebaseUi.states['one, nothing else'].prs[0], {follow: [{key: 'api#150', branch: 'feature/y'}]})]});"
                                 " return [...d.querySelectorAll('.rbask > span')].slice(-2).map(e => e.textContent); })()"),
                         ["Follows", "api #150 feature/y: built on it, moved onto the new head"],
                         "item: the question names the PRs that follow")
        left = ("Object.assign({}, state.myPrs[0], {number: 150, behindMain: {branch: 'feature/x', main: null, conflicts: true},"
                " follows: 199, background: null})")
        self.assertIn("Move its own commits onto #199's rebased head", page.js(f"rebaseUi.nowButton({left})"),
                      "a PR left behind by its base PR's rebase: Rebase now on its own card")
        self.assertEqual(page.js(f"rebaseUi.allButton([{left}, {left}])"), "", "not one of Rebase all behind main")
        self.assertEqual(page.js("[$('dlgTitle').textContent, document.activeElement.textContent, $('dlgB1').textContent,"
                                 " $('dlgB1').classList.contains('danger')]"), ["Rebase api #199 on main?", "Cancel", "Rebase", True])
        page.js("window.sent = []; window.realPost = api.post;"
                " api.post = async (path, body) => (sent.push(body), {ok: true, message: 'Rebasing api #199…'}); 0")
        page.click("#dlgB1")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent[0]"), {"action": "rebase-now", "prs": ["api#199"]})
        page.js("api.post = realPost; 0")
        self.assertEqual(page.js("state.autoRebase.running = ['api#199'], renderPrs(),"
                                 " document.querySelector('#mine-api-199 .rbnow').textContent"), "Rebasing…")
        self.assertIsNone(page.js("document.querySelector('#mine-api-199 [data-rebasenow]')"))
        self.assertEqual(page.js("state.autoRebase.running = [], state.myPrs.push(Object.assign({}, state.myPrs[0], {number: 300})),"
                                 " state.autoRebase.summary = {at: new Date().toISOString(), text: '1 rebased'}, renderPrs(),"
                                 " [document.querySelector('.band.mine h2 [data-rebaseall]').textContent,"
                                 " document.querySelector('.band.mine h2 [data-rebaseall]').dataset.rebaseall,"
                                 " document.querySelector('.band.mine .rbsum').textContent.replace(/· .*:/, '· t:')]"),
                         ["Rebase all behind (2)", "api#199 api#300", "Rebase now · t: 1 rebased"])
        self.assertEqual(page.js("[...document.querySelectorAll('#repoList .repo-line')].map(l => [...l.querySelectorAll('input')]"
                                 ".map(i => i.getAttribute('aria-label')))"), [["Auto review for api"], ["Auto review for web"]],
                         "Repos: Auto review alone, Auto-rebase is the switch next to My PRs")
        before = box.read("config.json")
        refused = page.js("api.post('/api/action', {action: 'repo-auto-rebase-off', repo: 'api'}).then(b => b.error || b.message)")
        self.assertEqual((refused, box.read("config.json")), ("unknown action", before))
        panel = self.page(f"{base}/panel?t={token}", box=box, ready="document.querySelectorAll('#panelBody .ptile').length === 4")
        self.assertEqual(panel.js("[...$('panelSwitches').children].map(e => e.id)"),
                         ["autoSw", "notifySw", "panelRebaseSw", "panelMineReviewSw"])
        self.assertEqual(panel.js("$('panelRebaseSw').textContent.trim()"), "Auto-rebase?", "its name, then its ?")
        self.assertTrue(panel.js("panelPick = 'mine', renderPanel(), !!document.querySelector('#panelBody [data-rebasenow]')"))
        panel.click("#panelRebaseSw input")
        self.assertTrue(box.wait_for(lambda: json.loads(box.read("config.json")).get("auto_rebase") == {"on": True}))
        panel.wait("state.autoRebase.on && !locks.size")   # the log line is written after config.json: wait for the answer
        self.assertIn("auto_rebase.on: false → true (panel: Auto-rebase switch)", box.state_file("settings.log"))
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors() + panel.errors(), [])

    def test_my_prs_review_switch_first_in_the_flow_and_in_the_panel(self):
        """Item: "My PRs gets its own Auto review switch", then "My PRs' switches as one flow". On by default, Review
        is the flow's first step; a click saves auto_review.mine.on at once, logged as the switch; the panel's
        "Private review" row after Auto-rebase shows it and flips it back (Settings → Reviews: the
        sections' layout test)."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!$('mineReview')")
        self.assertEqual(page.js("[$('mineReview').checked, $('mineReviewSw').parentElement === document.querySelector('.flowstep'),"
                                 " $('mineReviewSw').previousElementSibling, $('mineReviewSw').textContent.trim()]"),
                         [True, True, None, "Review"], "on by default, the flow's first step, its name only")
        page.click("#mineReviewSw .track")
        mine = lambda: (json.loads(box.read("config.json")).get("auto_review") or {}).get("mine")
        self.assertEqual(box.wait_for(lambda: mine() == {"on": False} and mine()), {"on": False},
                         page.js("$('toastText').textContent"))
        page.wait("state.mineReview.on === false && !locks.size")
        self.assertIn("auto_review.mine.on: true → false (dashboard: Private review switch)", box.state_file("settings.log"))
        self.assertFalse(page.js("$('mineReview').checked"))
        panel = self.page(f"{base}/panel?t={token}", box=box, ready="!!state && document.body.classList.contains('panel')")
        self.assertEqual(panel.js("[...$('panelSwitches').children].map(e => e.id).slice(-2)"), ["panelRebaseSw", "panelMineReviewSw"])
        self.assertEqual(panel.js("[$('panelMineReviewSw').textContent.trim(), $('panelMineReviewSw').querySelector('input').checked]"),
                         ["Private review?", False], "its name, then its ?; off, as saved")
        panel.click("#panelMineReviewSw input")
        self.assertTrue(box.wait_for(lambda: mine() == {"on": True}), mine())
        panel.wait("state.mineReview.on && !locks.size")   # the log line is written after config.json: wait for the answer
        self.assertIn("auto_review.mine.on: false → true (panel: Private review switch)", box.state_file("settings.log"))
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors() + panel.errors(), [])

    def test_my_prs_flow_review_fix_push_merge_in_order_push_waits_for_fix_and_merge_saves_at_once(self):
        """Item: "My PRs' switches as one flow: Review, Fix, Push, Merge, with Auto-rebase by the title". The title
        and its count on one line, never wrapped, Auto-rebase at its right end; under the summary the flow's four
        steps in order, each its name only (its words on hover); Push greyed and locked while Fix is off, Merge never
        locked by Push; the line between two lit steps glows; Merge (off by default) saves auto_merge.on at once,
        logged as the switch, and a card of yours says what it waits for. Item "My PRs' flow stays one row down to
        300 px" (specs/flowrow-accepted.png): a window of 300 px and wider keeps the four steps in one row, every
        phone too; under 300 px each step has a row of its own."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        box.edit_config(lambda c: c.update(auto_fix={"on": False}))   # Fix on by default: off here, to see Push locked
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.mineflow') && !!$('mine-api-199')")
        heading = ("(h => [h.querySelector('.mtitle').textContent, h.querySelector('.mtitle').getClientRects().length,"
                   " getComputedStyle(h.querySelector('.mtitle')).whiteSpace, h.lastElementChild.id])(document.querySelector('.band.mine > h2'))")
        self.assertEqual(page.js(heading), [f"My PRs {page.js('state.myPrs.length')}", 1, "nowrap", "rebaseSw"])
        self.assertEqual(page.js("document.querySelector('.band.mine > .bandnote').nextElementSibling.firstElementChild.className"),
                         "mineflow", "under the summary line")
        panel = ("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c = getComputedStyle(e).color;"
                 " e.remove(); return c; })(document.createElement('i'))")
        look = ("(b => { const s = getComputedStyle(b), flow = getComputedStyle(b.querySelector('.mineflow')), sw = b.querySelector('#rebaseSw');"
                " return [s.backgroundColor, s.borderTopLeftRadius, flow.backgroundColor, flow.borderTopWidth, flow.borderLeftWidth,"
                " sw.querySelector('.track').getBoundingClientRect().left > sw.querySelector('span:not(.track)').getBoundingClientRect().right,"
                " getComputedStyle(b.querySelector('h2')).fontSize]; })(document.querySelector('.band.mine'))")
        self.assertEqual(page.js(look), [page.js(panel), "14px", "rgba(0, 0, 0, 0)", "1px", "0px", True, "20px"],
                         "one surface (look A, mockups/redesign-rows): the flow under a faint line, no box of its own;"
                         " Auto-rebase's words, then its switch; the title larger than a band's")
        steps = ("[...document.querySelectorAll('.mineflow .flowstep')].map(s => [s.querySelector('b').textContent,"
                 " s.textContent.trim(), s.querySelector('input').checked, s.querySelector('input').disabled,"
                 " s.querySelector('.swhelp').dataset.help])")
        self.assertEqual(page.js(steps), [["Review", "Review", True, False, "mine_review"],
                                          ["Fix", "Fix", False, False, "auto_fix"],
                                          ["Push", "Push", True, True, "auto_push"],
                                          ["Merge", "Merge", False, False, "auto_merge"]],
                         "names only; Push on by default but locked while Fix is off; Merge off by default, never locked by Push")
        links = "[...document.querySelectorAll('.mineflow .flowlink')].map(l => l.classList.contains('on'))"
        self.assertEqual(page.js(links), [False, False, False])
        self.assertEqual(page.js("document.querySelector('[data-switch=auto-push]').closest('.switch').title"),
                         "Turn Fix on first")
        page.click("[data-switch=auto-fix] + .track")
        page.wait("state.autoFix.on && !locks.size")
        self.assertEqual([page.js(links), page.js("document.querySelector('[data-switch=auto-push]').disabled")],
                         [[True, True, False], False], "Fix on: Push may be turned, the lines between lit steps glow")
        merging = lambda: (json.loads(box.read("config.json")).get("auto_merge") or {}).get("on")   # noqa: E731
        page.click("[data-switch=auto-merge] + .track")
        self.assertTrue(box.wait_for(merging), page.js("$('toastText').textContent"))
        page.wait("state.autoMerge.on && !locks.size")
        self.assertIn("auto_merge.on: false → true (dashboard: Auto-merge switch)", box.state_file("settings.log"))
        self.assertEqual(page.js(links), [True, True, True])
        self.assertEqual(page.js("state.myPrs.find(p => p.repo === 'api' && p.number === 199).merge"),
                         {"kind": "waits", "text": "waits for an approval"})
        if not page.js("$('mine-api-199').classList.contains('open')"):
            page.click("#mine-api-199 .caret")
        self.assertEqual(page.js("[!!document.querySelector('#mine-api-199 .mergeline'), (s => s && s.getAttribute('aria-label'))("
                                 "[...document.querySelectorAll('#mine-api-199 .mstage')].find(s => s.textContent.includes('Merge')))]"),
                         [False, "Merge: ahead, No private review of this head"],
                         "Merge waits: the step says what for, no line under it (only a hold, a refusal or another base has one)")
        boxes = ("[...document.querySelectorAll('.mineflow .flowstep, .mineflow .flowlink')].map(e => e.getBoundingClientRect())"
                 ".map(r => [Math.round(r.left), Math.round(r.top), r.height > r.width])")
        for width, one_row in ((546, True), (390, True), (320, True), (300, True), (299, False), (290, False)):
            with self.subTest(width=width):
                page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1,
                                                                 "mobile": True})
                page.wait(f"innerWidth === {width}")
                placed = page.js(boxes)
                steps_at, links_at = placed[0::2], placed[1::2]
                if one_row:
                    self.assertEqual(len({top for _, top, _ in steps_at}), 1, "the four steps in one row")
                    self.assertEqual([left for left, _, _ in steps_at], sorted({left for left, _, _ in steps_at}))
                    self.assertFalse(any(tall for _, _, tall in links_at), "the lines between them across")
                else:
                    self.assertEqual(len({left for left, _, _ in steps_at}), 1, "one step per row, under each other")
                    self.assertEqual([top for _, top, _ in placed], sorted(top for _, top, _ in placed))
                    self.assertTrue(all(tall for _, _, tall in links_at), "the lines between them vertical")
                self.assertTrue(page.js("(f => f.scrollWidth <= f.clientWidth)(document.querySelector('.mineflow'))"),
                                "the flow fits its place")
        self.assertEqual(box.mutations(), [])
        self.assertEqual(page.errors(), [])

    def test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted(self):
        """The maintainer: "'send to channel' in my prs, near the copy as prompt button", then "yes queue it" to Send to
        channel becoming "Send to my session". A press tells the Claude session on the PR's branch (none here: the
        toast says so); with the PR's Auto-fix on, a finding told by itself has no Send: its owner line says "Sent to
        your session at 18:40", muted, until your session answers it (bin/owners.py), and Send all stays for the one
        not told. Told 2 min ago: the server's own answer clock (bin/answerclock.py) turns one told 20 min ago stuck."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "summary": "",
                  "findings": [{"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
                                "fix": "", "since": "new", "mark": ""},
                               {"id": "f2", "file": "src/retry.py", "line": 7, "problem": "The wait does not grow.",
                                "fix": "", "since": "new", "mark": ""}], "fixed": []}
        os.makedirs(os.path.join(box.state, "self-review", "api"))
        with open(os.path.join(box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard')")
        send = "#fside-api-199-f2 [data-thread-send]"
        self.assertEqual(page.js(f"document.querySelector('{send}').textContent"), "Send to my session")
        page.js(f"{self.OPEN_ROW}('{send}')")
        page.click(send)
        page.wait("$('toastText').textContent === 'api #199: f2 to your session; no Claude session on its branch to tell'")
        box.edit_config(lambda c: c.update(auto_fix={"on": True}))   # and the PR's own: f2 told by itself, no answer
        with open(os.path.join(box.state, "autofix.json"), "w") as out:
            json.dump({"api#199": True}, out)
        told = (datetime.now(timezone.utc) - timedelta(minutes=2)).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(box.state, "talk.json"), "w") as out:
            json.dump({"api#199": {"told": {"f2": told}}}, out)
        page.js("load(); 0")
        owner = "#finding-api-199-f2 .ownerline"
        page.wait(f"/^Sent to your session at /.test((document.querySelector('{owner}') || {{}}).textContent || '')")
        self.assertEqual(page.js(f"document.querySelectorAll('{send}').length"), 0, "told, not answered: no Send")
        self.assertFalse(page.js(f"getComputedStyle(document.querySelector('{owner}')).color === "
                                 "getComputedStyle(document.body).color"), "muted")
        self.assertEqual(page.js("document.querySelector('#fside-api-199-f1 [data-thread-send]').textContent"),
                         "Send to my session")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard .cardbar [data-copy], .minecard .cardbar [data-thread-send]')]"
                                 ".map(b => b.textContent)"),
                         ["Copy all as prompt", "Send all to my session"], "f1 is not told: Send all sends it")
        self.assertEqual(page.js("document.querySelectorAll('.minecard .chan, .minecard [data-chan-open]').length"), 0,
                         "no channel box, no Open channel")
        self.assertFalse(os.path.exists(os.path.join(box.state, "channels")), "no channel file")
        self.assertEqual(page.errors(), [])

    def test_a_cards_own_auto_fix_sends_its_open_findings_to_the_session_on_the_branch(self):
        """Item: "Auto-fix per PR". The maintainer: "autofix should be per PR ... so that I would have some time to
        review the findings", then "the button on the card should say Auto-fix", "can be a toggle". With Enable
        Auto-fix on, each card has its own Auto-fix, off: nothing went by itself. Turned on, the two open findings
        (not the one marked Not relevant) go to the Claude session on the PR's branch (a fake claude), to fix; the
        card says what was sent, under the switch; settings.log has the flip."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "summary": "",
                  "branch": "feature/retry", "findings": [
                      {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "",
                       "since": "new", "mark": ""},
                      {"id": "f2", "file": "src/retry.py", "line": 7, "problem": "Tabs.", "fix": "", "since": "new",
                       "mark": "not relevant"},
                      {"id": "f3", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "",
                       "since": "new", "mark": ""}], "fixed": []}
        os.makedirs(os.path.join(box.state, "self-review", "api"))
        with open(os.path.join(box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        clone = os.path.join(box.home, "code", "api")    # your checkout on the PR's branch, a session open in it
        box.git(box.home, "init", "-q", clone)
        box.git(clone, "remote", "add", "origin", "git@github.com:acme/api.git")
        box.git(clone, "checkout", "-q", "-b", "feature/retry")
        box.git(clone, "commit", "-q", "--allow-empty", "-m", "work")   # a branch git can name
        sleeper = subprocess.Popen(["sleep", "300"])
        self.addCleanup(sleeper.kill)
        os.makedirs(os.path.join(box.home, ".claude", "sessions"))
        with open(os.path.join(box.home, ".claude", "sessions", f"{sleeper.pid}.json"), "w") as out:
            json.dump({"pid": sleeper.pid, "sessionId": "id-api-12", "cwd": clone, "name": "API-12", "status": "idle",
                       "peerProtocol": 1, "messagingSocketPath": os.path.join(box.home, "api-12.sock")}, out)
        told, fake = os.path.join(box.home, "told.txt"), os.path.join(box.home, "claude-fake")
        # the messenger's run writes what it was asked to send and says SENT
        with open(fake, "w") as out:
            out.write(f"#!/bin/sh\ncase \"$*\" in *messenger*) printf '%s\\n' \"$@\" >> '{told}' ;; esac\necho SENT\n")
        os.chmod(fake, 0o755)
        box.edit_config(lambda c: c.update(auto_fix={"on": True}, session_list=True))
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "PR_WATCH_CLAUDE": fake})
        switch = "document.querySelector('.minecard [data-autofix-pr=\"api#199\"]')"
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready=f"!!{switch}")
        self.assertEqual(page.js(f"[{switch}.checked, {switch}.closest('.switch').textContent, "
                                 f"!!{switch}.closest('.cardbar .cbleft'), {switch}.closest('.switch').querySelector('.swhelp').dataset.help]"),
                         [False, "Auto-fix?", True, "pr_auto_fix"], "off by default, at the left of the card's bar, its ? says what it does")
        self.assertFalse(os.path.exists(told), "nothing goes by itself")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard [data-autopush-pr=\"api#199\"]')].map(b => b.disabled)"),
                         [True], "Auto-push is shown beside it, greyed while the PR's Auto-fix is off")
        page.click('.minecard [data-autofix-pr="api#199"]')
        page.wait("$('toastText').textContent.startsWith('api #199: Auto-fix on: f1, f3 go to its Claude session now')")
        sent = box.wait_for(lambda: os.path.exists(told) and open(told).read())
        self.assertIn("sent from its My PRs card, 2 findings of the private review at 1990000.", sent)
        self.assertIn("f1 · src/retry.py:42\nThe retry never stops.", sent)
        self.assertIn("f3 · src/db.py:9\nThe connection leaks.", sent)
        self.assertNotIn("Tabs.", sent, "f2 is marked Not relevant: it stays out")
        self.assertIn("Auto-fix is on: for each finding, take the review's fix", sent)
        self.assertIn("do not commit or push: when every fix is staged", sent, "Auto-push is on by default")
        page.wait("/(^|· )told \\d\\d:\\d\\d( ·|$)/.test("   # in the session's owner group (ui/mineopen/)
                  "(document.querySelector('.minecard .mogh .mogfacts') || {}).textContent || '')")
        self.assertTrue(page.js(f"{switch}.checked"))
        self.assertTrue(page.js(f"(s => s.textContent.startsWith('API-12') && s.getBoundingClientRect().bottom <= "
                                f"{switch}.closest('.switch').getBoundingClientRect().top)(document.querySelector('.minecard .mmsay'))"),
                        "the sentence names the session told, above the buttons")
        self.assertIn("config changed: auto_fix of api #199: false → true (dashboard: its My PRs card)",
                      box.state_file("settings.log"))
        self.assertEqual(json.loads(box.state_file("autofix.json")), {"api#199": True, "met": True}, "kept in the state folder")
        self.assertEqual([m for m in box.mutations() if "/199" in m["path"]], [], "nothing on GitHub")
        self.assertEqual(page.errors(), [])

    def test_each_findings_thread_shows_under_it_and_the_telling_line_where_the_channel_box_was(self):
        """The maintainer: "yes queue it" to "no channel box, no Open channel, no join line; each finding's talk shows
        under it on the card". One line per message, "<who> · <time> · <text>", newest last, folded past 3; its text
        as written, its code a code block, a diff one line that opens to it, one past 6 lines folded with Show all; a
        question waiting for the review's answer says so; the card's sentence says which session pr-watch tells, and
        with none on the PR's ticket "Your move: 2 findings wait for a session ⌄", each open finding "Waits for a
        session", and the note under the sentence gives the claim command (the maintainer, on "No Claude session on
        <branch>": "why is nothing happening"; then "ok" to the mockup mockups/session-protocol)."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "summary": "",
                  "branch": "feature/retry",
                  "findings": [{"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
                                "fix": "", "since": "new", "mark": ""},
                               {"id": "f2", "file": "src/retry.py", "line": 7, "problem": "Tabs.", "fix": "",
                                "since": "new", "mark": "not relevant", "why": "IDE formatting wins"},
                               {"id": "f3", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "",
                                "since": "new", "mark": ""}], "fixed": []}
        os.makedirs(os.path.join(box.state, "self-review", "api"))
        with open(os.path.join(box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        box.edit_config(lambda c: c.update(auto_fix={"on": True}))   # Auto-fix and the PR's own on
        with open(os.path.join(box.state, "autofix.json"), "w") as out:
            json.dump({"api#199": True}, out)
        said = lambda minute, sender, ids, text: {"at": f"2026-10-03T15:{minute:02d}:00Z", "from": sender, "ids": ids,
                                                  "to": "review" if sender == "you" else "you", "kind": "reply",
                                                  "who": "API-12" if sender == "you" else "review", "text": text}
        diff = ("diff --git a/src/retry.py b/src/retry.py\n--- a/src/retry.py\n+++ b/src/retry.py\n@@ -40,0 +41,4 @@\n"
                "+    if self.tries >= 3:\n+        return\n+    # stop\n+\ndiff --git a/tests/test_retry.py "
                "b/tests/test_retry.py\n--- a/tests/test_retry.py\n+++ b/tests/test_retry.py\n@@ -1,0 +2,2 @@\n"
                "+def test_stops():\n+    assert Retry().stops()")
        log = [said(1, "you", ["f1"], "is three tries enough?"), said(2, "review", ["f1"], "yes: the client retries too"),
               said(3, "you", ["f1"], "fixed locally"), said(4, "review", ["f1"], "read it: f1 fixed locally"),
               said(5, "you", ["f1"], "noted, ready to push"), said(6, "you", ["f3"], "why does it leak?"),
               dict(said(7, "you", ["f2"], "fixed locally, staged:\n```python\nif self.tries >= 3:\n    return\n```"),
                    diff=diff),
               said(8, "review", ["f2"], "\n".join(f"line {n} of what the review said" for n in range(1, 11)))]
        with open(os.path.join(box.state, "talk.json"), "w") as out:   # given both ways: nothing left to carry
            json.dump({"api#199": {"log": log, "given": {"review": 8, "you": 8}}}, out)
        clock = os.path.join(box.tmp, "now")              # f3's question 6 min old: late, under the 10-min reminder (bin/answerclock.py)
        set_clock(clock, "2026-10-03T15:12:00Z")
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "PR_WATCH_NOW": clock})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard .thread')")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard .fside')]"   # the open ones by owner, then the
                                 ".map(side => [side.closest('.finding').id.split('-').pop(),"   # settled one
                                 " [...side.querySelectorAll('.linkbtn')].map(b => b.textContent)])"),
                         [["f1", ["Send to my session", "Copy as prompt"]], ["f3", ["Send to my session", "Copy as prompt"]],
                          ["f2", ["Copy as prompt"]]],
                         "Send to my session at the left of each open finding's row (f1, f3), Copy as prompt at its right; "
                         "the marked f2 keeps only Copy as prompt")
        lines = "(id => [...document.querySelectorAll(`#finding-api-199-${id} .thread > .tline`)].map(e => e.textContent))"
        at = lambda minute: page.js(f"when('2026-10-03T15:{minute:02d}:00Z')")
        self.assertEqual(page.js(f"{lines}('f1')"), [f"API-12 · {at(3)} · fixed locally",
                                                    f"review · {at(4)} · read it: f1 fixed locally",
                                                    f"API-12 · {at(5)} · noted, ready to push"], "the newest 3, newest last")
        self.assertEqual(page.js("document.querySelector('#finding-api-199-f1 .thread .tmore summary').textContent"),
                         "2 earlier replies", "the older ones fold behind words")
        self.assertEqual(page.js("document.querySelectorAll('#finding-api-199-f1 .twait').length"), 0,
                         "\"noted, ready to push\" asks nothing: nobody waits")
        self.assertEqual(page.js("document.querySelector('#finding-api-199-f3 .twait').textContent"),
                         f"waiting for the review's answer since {at(6)} · the review's session ended: your session's "
                         "next message opens it again", "a question, late, says why")
        self.assertEqual(page.js("document.querySelector('.minecard > .mmnote .waitnote').textContent"),
                         "A session claims a PR with one command: pr-watch-ctl.sh claim api 199. With Auto-fix on and no "
                         "claim in 10 min, PR Watch starts one.",
                         "none is on the PR's ticket in this sandbox: the note under the card's sentence says how to claim it")
        self.assertEqual(page.js("[document.querySelector('.minecard .mmsay').textContent, "
                                 "document.querySelectorAll('.minecard .pushhint').length]"),
                         ["Your move: 2 findings wait for a session.", 0], "the sentence says nobody has it; the note "
                         "stands in place of the next review's")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard .finding .ownerline')].map(e => e.textContent)"),
                         ["Waits for a session", "Waits for a session"], "each open finding says it waits")
        self.assertEqual(page.js("[...document.querySelector('.minecard > .mmnote').children].map(e => e.className)"),
                         ["waitnote"], "its own line under whose move it is, no button with it")
        note = lambda tell: page.js(f"tellingUi.note({json.dumps({'repo': 'api', 'number': 199, 'thread': {'tell': tell}})})")  # noqa: E731
        none = {"state": "none", "number": 199, "branch": "feature/retry", "waits": 1, "others": []}
        self.assertEqual(note(none), '<span class="waitnote">A session claims a PR with one command: <code>pr-watch-ctl.sh '
                         'claim api 199</code>. With Auto-fix on and no claim in 10 min, PR Watch starts one.</span>')
        self.assertEqual([note(dict(none, state="off")), note(dict(none, waits=0)),
                          note({"state": "telling", "branch": "feature/retry", "name": "API-12"})], ["", "", ""],
                         "no note with Auto-fix off, with nothing that waits (marked, or gone to you), or with a "
                         "session told")
        self.assertEqual(page.js("document.querySelectorAll('.minecard .chan, .minecard [data-chan-open], "
                                 ".minecard code:not(.waitnote code)').length"), 0,
                         "no channel box, no Open channel, no join line (the claim note's command is its own)")
        self.assertEqual(page.js("[...document.querySelectorAll('.minecard .fsettled .fhow')].map(e => e.textContent)"),
                         ["agreed: not a problem (IDE formatting wins)"], "how a finding the review marked was settled, in the Settled part")
        page.js(f"{self.OPEN_ROW}('#finding-api-199-f2')")   # settled: its row in the settled fold
        # a reply reads as written (the maintainer, on a staged diff pasted in one: "this doesn't even fit in my screen")
        self.assertEqual(page.js("[...document.querySelectorAll('#finding-api-199-f2 .thread > .tline')]"
                                 ".map(e => e.querySelector('.ttext').textContent)"),
                         ["fixed locally, staged:", "line 1 of what the review said\n" + "\n".join(
                             f"line {n} of what the review said" for n in range(2, 11))], "its lines kept")
        self.assertEqual(page.js("document.querySelector('#finding-api-199-f2 .tline pre').textContent"),
                         "if self.tries >= 3:\n    return", "its code fence is a code block")
        unfolded = "document.querySelector('#finding-api-199-f2 .unfolded')"
        self.assertEqual(page.js(f"[document.querySelector('#finding-api-199-f2 .unfold').textContent, {unfolded}.hidden]"),
                         ["staged diff · 2 files, +6 −0 · Show", True], "the diff: one line with its files and lines")
        page.click("#finding-api-199-f2 .unfold .linkbtn")
        self.assertEqual(page.js(f"[{unfolded}.hidden, {unfolded}.textContent.startsWith('diff --git a/src/retry.py'), "
                                 "document.querySelector('#finding-api-199-f2 .unfold .linkbtn').textContent]"),
                         [False, True, "Hide"], "Show opens it")
        long = ("(() => { const b = document.querySelectorAll('#finding-api-199-f2 .thread > .tline')[1]; "
                "return [b.classList.contains('fold'), b.scrollHeight > b.clientHeight + 1, b.nextElementSibling.textContent, "
                "b.nextElementSibling.hidden]; })()")
        self.assertEqual(page.js(long), [True, True, "Show all", False], "past 6 lines: its first 6, then Show all")
        self.assertEqual(page.js("document.querySelectorAll('#finding-api-199-f2 .thread > .fmore').length"), 1,
                         "a short reply has no Show all")
        page.click("#finding-api-199-f2 .thread > .fmore")
        self.assertEqual(page.js(long), [False, False, "Show less", False], "Show all opens it")
        self.assertEqual(page.errors(), [])

    def test_my_prs_findings_read_cleanly_at_both_widths(self):
        """The findings panel in normal flow: no finding's box runs into the next, nothing wider than its card at 1240
        and 390 px, code lines wrap (no sideways scroll) and a long box folds with Show all, and folds again with Show
        less (the maintainer: "having show all needs show less as well"), either kept across renders. A file heading is
        the name with its folder muted before it, the full path on hover. The band says "My PRs 2" with a short line under it;
        the tab's badge counts PRs that need you, as the other tabs count PRs. The open "Fixed since" list reads
        the same way, muted, with a check before each: the maintainer: "this is ugly" (one run of path and line past
        the card's edge), and stays open or folded as it was left across status reads, until a new head."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        box.repo("acme/web", lambda d: d["prs"].append({"number": 82, "title": "Tidy the cart", "author": {"login": "octo-reviewer"},
                                                        "additions": 12, "deletions": 3, "headRefOid": "0820000000000000000000000000000000000082"}))
        path = "billing-service/src/main/java/com/example/billing/application/charging/DoubleStampGuardService.java"
        test_path = ("infrastructure/adapters/persistence/src/test/java/com/example/billing/persistence/"
                     "LetterRecordRepositoryAdapterIntegrationTest.java")
        long_line = ("final var result = chargeService.charge(order, "   # wider than a card, under 12 lines on a phone
                     + ", ".join(f"argument{i}" for i in range(20)) + ");")
        tall = "\n".join(f"line {i}: x = x + {i}" for i in range(30))
        records = {("api", 199): {"head": "199" + "0" * 34 + "199", "findings": [
                       {"id": "f1", "file": path, "line": 222, "problem": "The order is charged twice when the retry fires.",
                        "fix": long_line, "mark": ""},
                       {"id": "f2", "file": path, "line": 90, "problem": "CHARGING is never left on a timeout.", "fix": tall, "mark": ""},
                       {"id": "f3", "file": "README.md", "line": None, "problem": "Nothing says how to run it.", "fix": "", "mark": "done"}],
                   "previousHead": "1" * 40, "fixed": [
                       {"id": "f0", "file": test_path, "line": 646, "problem": "The test never waits for the second write.",
                        "link": f"https://github.com/acme/api/blob/{'1' * 40}/{test_path}#L646"},
                       {"id": "f9", "file": test_path, "line": None, "problem": "No test for an empty batch."},
                       {"id": "f8", "file": test_path, "line": 12, "problem": "An older record: no link."}]},
                   ("web", 82): {"head": "082" + "0" * 34 + "082", "findings": [
                       {"id": "f1", "file": "src/cart.js", "line": 4, "problem": "The cart is emptied twice.", "fix": "cart.clear();",
                        "mark": ""}]}}
        for (repo, number), record in records.items():
            os.makedirs(os.path.join(box.state, "self-review", repo), exist_ok=True)
            for f in record["findings"]:
                f.update(since="earlier", link=f"https://github.com/acme/{repo}/pull/{number}")
            with open(os.path.join(box.state, "self-review", repo, f"{number}.json"), "w") as out:
                json.dump(dict({"fixed": []}, **record, repo=repo, pr=number, reviewedAt="2026-09-25T10:00:00Z", summary=""), out)
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}#my-prs", box=box, ready="document.querySelectorAll('.minecard .finding').length === 4")
        self.assertEqual(page.js("[document.querySelector('.tab.on').textContent.trim(), document.querySelector('.tab.on .badge').title]"),
                         ["My PRs 2", "PRs that need you"], "two PRs with 2 and 1 open findings: 2")
        self.assertEqual(page.js("[document.querySelector('.band.mine > h2').textContent, document.querySelector('.band.mine > .bandnote').textContent]"),
                         ["My PRs 2Auto-rebase?", "2 need you · private, nothing goes to GitHub"])
        place = "document.querySelector('#finding-api-199-f1 .fline')"
        self.assertEqual(page.js(f"[{place}.textContent, {place}.title.split(',')[0]]"), [f"{path}:222", path],
                         "where, first in the opened row: the file's whole path and line, wrapping anywhere")
        page.js("document.querySelectorAll('.minecard details.ffold').forEach(d => d.open = true); 0")   # each finding's fix in view
        page.js(self.OPEN_ALL)                            # in its open row (ui/mineopen/), the review's fold too
        overlaps = """(() => { const boxes = [...document.querySelectorAll('.finding')].map(f => f.getBoundingClientRect()), bad = [];
            for (let i = 1; i < boxes.length; i++) if (boxes[i].top < boxes[i - 1].bottom - 0.5 && boxes[i].left < boxes[i - 1].right) bad.push(i);
            return bad; })()"""
        outside = """[...document.querySelectorAll('.minecard')].flatMap(card => { const c = card.getBoundingClientRect();
            return [...card.querySelectorAll('*')].filter(e => { const r = e.getBoundingClientRect();
              return r.width && (r.left < c.left - 0.5 || r.right > c.right + 0.5); }).map(e => e.className || e.tagName); })"""
        sideways = "[...document.querySelectorAll('.finding pre')].filter(p => p.scrollWidth > p.clientWidth).length"
        page.js("document.querySelector('#mine-api-199 details.fixedlist').open = true; 0")
        fixed = "document.querySelector('#mine-api-199 details.fixedlist')"
        self.assertEqual(page.js(f"[...{fixed}.querySelectorAll('.ffile a')].map(a => [a.querySelector('.fdir').textContent,"
                                 " a.querySelector('.fname').textContent, a.title])"),
                         [[test_path[:test_path.rindex("/") + 1], "LetterRecordRepositoryAdapterIntegrationTest.java", test_path]],
                         "one file heading: the name, its folder muted before it")
        self.assertEqual(page.js(f"[...{fixed}.querySelectorAll('.ffix')].map(f => [!!f.querySelector('svg'),"
                                 " (f.querySelector('.fline') || {}).textContent || null, (f.querySelector('a.fline') || {}).href || null,"
                                 " f.querySelector('.fproblem').textContent])"),
                         [[True, "L646", f"https://github.com/acme/api/blob/{'1' * 40}/{test_path}#L646",
                           "The test never waits for the second write."],
                          [True, None, None, "No test for an empty batch."], [True, "L12", None, "An older record: no link."]],
                         "a check, the line chip, the text; no bullets")
        self.assertEqual(page.js(f"{fixed}.querySelectorAll('li').length"), 0)
        for theme in THEMES:                              # muted, still readable on the card
            with self.subTest(theme=theme):
                page.js(f"applyTheme('{theme}')")
                colour = page.js(f"getComputedStyle({fixed}.querySelector('.ffix .fproblem')).color")
                under = page.js("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c ="
                                " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
                self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        for width in (1240, 390):
            with self.subTest(width=width):
                page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": width < 700})
                page.js("render(); 0")
                page.wait("document.querySelectorAll('.minecard .finding').length === 4")
                self.assertEqual(page.js(overlaps), [], "each finding below the one before")
                page.js(f"{fixed}.open = true; 0")
                self.assertEqual(page.js(outside), [], "nothing past the card's edges, with the Fixed list open too")
                self.assertEqual(page.js(sideways), 0, "code lines wrap")
                self.assertEqual(page.js("[...document.querySelectorAll('.finding .fmore')].map(b => [b.closest('.finding').id, b.hidden])"),
                                 [["finding-api-199-f2", False]], "only the 30-line box is folded")
        code = ("(() => { const b = document.querySelector('#finding-api-199-f2 pre'); "
                "return [b.classList.contains('fold'), b.scrollHeight > b.clientHeight + 1, b.nextElementSibling.textContent, "
                "b.nextElementSibling.getAttribute('aria-expanded')]; })()")
        page.click("#finding-api-199-f2 .fmore")
        self.assertEqual(page.js(code), [False, False, "Show less", "true"], "opened: all of it, with Show less under it")
        page.js("render(); 0")
        self.assertEqual(page.js(code), [False, False, "Show less", "true"], "it stays open after a new render")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 300, "deviceScaleFactor": 1, "mobile": True})
        page.js("document.querySelector('#finding-api-199-f2 pre').scrollIntoView({block: 'end'}); 0")
        self.assertLess(page.js("document.getElementById('finding-api-199-f2').getBoundingClientRect().top"), 0,
                        "scrolled past the finding's top")
        page.click("#finding-api-199-f2 .fmore")
        self.assertEqual(page.js(code), [True, True, "Show all", "false"], "Show less folds it again")
        self.assertGreaterEqual(page.js("document.getElementById('finding-api-199-f2').getBoundingClientRect().top"), 0,
                                "the finding's top is back in view")
        page.js("render(); 0")
        self.assertEqual(page.js(code), [True, True, "Show all", "false"], "and it stays folded after a new render")
        # the maintainer: "when I expand fixed since spoiler it closes shortly after": each status read draws My PRs again
        page.js("fixedShown.clear(); render(); 0")
        is_open = "document.querySelector('#mine-api-199 details.fixedlist').open"
        self.assertFalse(page.js(is_open), "folded at first")
        page.click("#mine-api-199 details.fixedlist summary")
        page.wait("fixedShown.size === 1")
        self.assertTrue(page.js(f"load().then(() => {is_open})"), "opened, it stays open after a status read")
        page.click("#mine-api-199 details.fixedlist summary")
        page.wait("fixedShown.size === 0")
        self.assertFalse(page.js(f"load().then(() => {is_open})"), "folded, it stays folded")
        page.click("#mine-api-199 details.fixedlist summary")
        page.wait("fixedShown.size === 1")
        self.assertFalse(page.js("(r => { const was = r.head; r.head = '2'.repeat(40); render(); const open = "
                                 f"{is_open}; r.head = was; render(); return open; }})(state.myPrs.find(p => p.number === 199).review)"),
                         "a new head, a new review: folded again")
        self.assertTrue(page.js(is_open), "its own head: still open")
        self.assertEqual(page.errors(), [])

    def test_the_interval_says_the_time_between_checks_never_every(self):
        """PR Watch waits from the end of a check (a fixed delay), so the picker says "1m between checks", not "every 1m"
        (a fixed rate); the panel's line is short: "1m between"; the menu's heading is "Time between checks"."""
        page = self.page()
        self.assertEqual(page.js("[60, 30, 7200, 0, 120, 5400].map(s => gapText(s))"),
                         ["1m between checks", "30s between checks", "2h between checks", "manual", "2m between checks", "90m between checks"])
        page.js("state.watcher.interval = 1800; renderPresets(); 0")
        self.assertEqual(page.js("[$('everyBtn').textContent, $('everyBtn').title, $('everyBtn').getAttribute('aria-label'),"
                                 " $('everyMenu').textContent]").pop().count("Time between checks"), 1, "the menu's heading")
        for text in page.js("[$('everyBtn').textContent, $('everyBtn').title, $('everyBtn').getAttribute('aria-label')]"):
            self.assertNotRegex(text, r"(?i)\bevery\b")
        panel = self.panel()
        panel.js("state.watcher.interval = 1800; renderPresets(); 0")
        self.assertEqual(panel.js("$('everyBtn').textContent"), "30m between")
        self.assertIn("30m between checks", panel.js("$('everyBtn').title"))
        self.assertEqual(page.errors() + panel.errors(), [])

    def test_the_chips_pill_sets_the_interval_and_needs_no_reload(self):
        """The interval is one picker in the control bar, after Check now ("every 1m"), not six buttons: its menu
        (manual, 1m … 1h; no icons, nothing ticked) picks one. The watcher reads check_interval at each start (every
        10 s), so a pick only saves it. A value from Settings that is not a preset shows as it is."""
        page = self.page()
        self.assertEqual(page.js("[$('everyBtn').textContent, $('everyBtn').closest('#controls') !== null, $('everyBtn').closest('#chip'), $('presets')]"),
                         ["1m", True, None, None], "in the control bar; no row of presets on the page")
        self.assertEqual(page.js("[...document.querySelectorAll('#everyMenu [role=menuitem]')].map(b => b.textContent)"),
                         ["manual", "1m", "5m", "15m", "30m", "1h"])
        self.assertEqual(page.js("[document.querySelectorAll('#everyMenu svg, #everyMenu [aria-checked]').length,"
                                 " $('everyMenu').querySelector('[data-every=\"0\"]').title]"), [0, "Manual: checks only when you press Check now"])
        said = "(w => { const was = w.interval; w.interval = %d; renderPresets(); const t = $('everyBtn').textContent;" \
               " w.interval = was; renderPresets(); return t; })(state.watcher)"
        self.assertEqual([page.js(said % s) for s in (60, 300, 0, 120, 3600, 5400)],
                         ["1m", "5m", "manual", "2m", "1h", "90m"])
        before = len(self.box.launchctl())
        self.pick(page, 900)
        self.assertEqual(page.js("[$('everyMenu').hidden, $('everyBtn').textContent]"), [True, "15m"], "at once")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "checking every 15 min")
        self.assertEqual(page.js("$('everyBtn').textContent"), "15m", "the answer keeps it")
        self.assertEqual([call for call in self.box.launchctl()[before:] if call[0] in ("bootout", "bootstrap")], [])
        self.assertEqual(self.plist()["StartInterval"], 10)
        with open(self.box.config) as saved:
            self.assertEqual(json.load(saved)["check_interval"], 900)
        self.pick(page, 60)
        page.wait("document.getElementById('toastText').textContent === 'checking every 1 min'")
        self.assertEqual(page.errors(), [])

    def test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone(self):
        """Enter opens the menu at the interval in force, the arrows move, Enter picks; Escape and a click outside
        close it and change nothing. At phone width it opens inside the screen and nothing scrolls sideways."""
        page = self.page()
        page.js("$('everyBtn').focus(); 0")
        page.key("Enter", 13)
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(page.js("[document.activeElement.textContent, $('everyBtn').getAttribute('aria-expanded')]"), ["1m", "true"])
        page.key("ArrowDown", 40)
        page.key("ArrowDown", 40)
        self.assertEqual(page.js("document.activeElement.textContent"), "15m")
        seen = ("[$('everyBtn'), ...document.querySelectorAll('#everyMenu button')].map(e => { let under = e;"
                " while (getComputedStyle(under).backgroundColor === 'rgba(0, 0, 0, 0)') under = under.parentElement;"
                " return [e.textContent, getComputedStyle(e).color, getComputedStyle(under).backgroundColor]; })")
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            for text, colour, under in page.js(seen):
                with self.subTest(theme=theme, text=text):
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        page.js("applyTheme(themeChoice())")
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('everyMenu').hidden, document.activeElement.id, $('everyBtn').getAttribute('aria-expanded')]"),
                         [True, "everyBtn", "false"])
        self.assertEqual(page.js("$('everyMenu').title"), "", "no tooltip covers the menu")
        page.js("$('everyBtn').focus(); 0")
        page.key(" ", 32)                                  # Space opens it too
        page.wait("!document.getElementById('everyMenu').hidden")
        page.js("document.querySelector('.tabrow').dispatchEvent(new PointerEvent('pointerdown', {bubbles: true})); 0")   # a tap outside
        self.assertTrue(page.js("$('everyMenu').hidden"))
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        page.js("document.querySelector('.tabrow').click(); 0")   # a click outside
        self.assertTrue(page.js("$('everyMenu').hidden"))
        self.pick(page, 60)                                # the one in force: nothing is saved again
        self.assertEqual(page.js("[$('everyMenu').hidden, document.querySelectorAll('#toast.show').length]"), [True, 0])
        with open(self.box.config) as saved:
            self.assertEqual(json.load(saved)["check_interval"], 60, "nothing picked")
        page.js("$('everyBtn').focus(); 0")
        page.key("Enter", 13)
        page.wait("!document.getElementById('everyMenu').hidden")
        page.key("ArrowDown", 40)
        page.key("Enter", 13)                              # 5 min
        page.wait("document.getElementById('toastText').textContent === 'checking every 5 min'")
        self.assertEqual(page.js("[$('everyMenu').hidden, $('everyBtn').textContent]"), [True, "5m"])
        for width in (390, 320):
            page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": False})
            page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                    " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
            page.click("#everyBtn")
            page.wait("!document.getElementById('everyMenu').hidden")
            with self.subTest(width=width):
                box = page.js("(b => [b.left, b.right, b.width])($('everyMenu').getBoundingClientRect())")
                self.assertGreaterEqual(box[0], 0)
                self.assertLessEqual(box[1], width)
                self.assertLessEqual(box[2], width - 16, "inside the screen, a margin each side")
                self.assertLessEqual(page.js("Math.max(...[...$('everyMenu').querySelectorAll('*')].map(e => e.getBoundingClientRect().right))"),
                                     box[1], "nothing past the menu's edge: at 320 the working hours' times go under its words")
                self.assertEqual(page.js("document.documentElement.scrollWidth"), width, "nothing scrolls sideways")
            page.key("Escape", 27)
        # near an edge the menu moves to stay on screen: the picker put at the left, then at the right of a 320 px screen
        for side in ("left: 2px", "right: 2px"):
            page.js(f"$('everyPick').style.cssText = 'position: fixed; top: 60px; {side}'; 0")
            page.click("#everyBtn")
            page.wait("!document.getElementById('everyMenu').hidden")
            with self.subTest(side=side):
                box = page.js("(b => [b.left, b.right])($('everyMenu').getBoundingClientRect())")
                self.assertGreaterEqual(box[0], 8)
                self.assertLessEqual(box[1], 320 - 8)
            page.key("Escape", 27)
        page.js("$('everyPick').style.cssText = ''; 0")
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.pick(page, 60)
        page.wait("document.getElementById('toastText').textContent === 'checking every 1 min'")
        self.assertEqual(page.errors(), [])

    def test_the_presets_answer_at_once_and_an_interval_out_of_manual_checks(self):
        """The pill and the chip change the moment a preset is picked, not when the server answers (its launchctl
        step takes about a second; here 3 s); its answer then keeps them. An interval picked in Manual asks for a
        check (as Resume did): the chip says so until it starts. A pick the server refuses puts back what it says."""
        page = self.page()
        flag = os.path.join(self.box.state, ".pr-watchd.check-now")
        self.addCleanup(lambda: os.path.exists(flag) and os.remove(flag))   # nothing takes it here (no job runs)
        if os.path.exists(flag):
            os.remove(flag)                                # the install's own first check: no job runs here to take it
        page.js("window.slow = post; post = (path, body) => new Promise(go => setTimeout(go, 3000)).then(() => slow(path, body)); 0")
        seen = "[$('everyBtn').textContent, $('chipText').textContent]"
        self.pick(page, 0)
        pill, chip = page.js(seen)
        self.assertEqual(pill, "manual")
        self.assertRegex(chip, r"^(OK · |no check yet)", "the last check's result, as in every mode")
        page.wait("document.getElementById('toastText').textContent === 'manual checking'")
        self.assertEqual(page.js(seen)[0], "manual", "the answer keeps it")
        self.assertFalse(os.path.exists(flag), "Manual asks for no check")
        page.js("window.plain = fetch; fetch = (url, how) => new Promise(go => setTimeout(go, 1000)).then(() => plain(url, how))"
                ".then(answer => { setTimeout(() => window.landed = true, 200); return answer; }); load(); fetch = plain; 0")
        self.pick(page, 60)                                # out of Manual, while a status asked before it is on its way
        self.assertEqual(page.js(seen), ["1m between checks", "checking now"])
        page.wait("window.landed")
        self.assertEqual(page.js(seen), ["1m between checks", "checking now"], "the older status (Manual) is dropped")
        page.wait("document.getElementById('toastText').textContent === 'checking every 1 min, checking now'")
        self.assertTrue(page.js("state.watcher.asked"))
        self.assertTrue(os.path.exists(flag), "a check asked for at once")
        self.pick(page, 900)
        self.assertEqual(page.js("$('everyBtn').textContent"), "15m between checks")
        page.wait("document.getElementById('toastText').textContent === 'checking every 15 min'")
        page.js("post = async () => ({ok: false, message: 'refused'}); 0")   # no state in the answer: back to the server's
        self.pick(page, 0)
        page.wait("document.getElementById('toastText').textContent === 'refused'")
        page.wait("document.getElementById('everyBtn').textContent === '15m between checks'")
        self.assertEqual(page.errors(), [])

    def test_a_read_that_lands_after_a_newer_one_is_dropped(self):
        """On a busy Mac a read of the page can come back after one asked later (seen: a My PRs card lost a channel's
        side the newer read had just drawn). The page keeps what the newer one drew."""
        page = self.page()
        self.hold_read(page, "{title: 'older'}")
        page.js("load().then(() => letGo = true); 0")
        page.wait("heldDone")
        self.assertEqual(page.js("[state.title, $('title').textContent].filter(t => t === 'older')"), [],
                         "the older answer is dropped")
        self.assertEqual(page.errors(), [])

    def test_a_pause_from_before_is_said_once_with_a_way_back(self):
        """A pause an older version left is Manual now (bin/prwatch.py pause_to_manual): the page says it once, with
        the interval it had one click away; OK closes it for good. Not in the panel."""
        page = self.page()
        page.js("window.asked = []; post = async (path, body) => { asked.push(body); return {ok: true, message: 'ok'}; }; load = async () => {};"
                " Object.assign(state.watcher, {interval: 0, pauseNote: {interval: 60, at: new Date().toISOString()}}); render(); 0")
        self.assertEqual(page.js("[$('pauseNote').classList.contains('show'), $('pauseNoteText').textContent, $('pauseNoteBack').textContent,"
                                 " $('pauseNoteBack').hidden]"),
                         [True, "Pause is now Manual: press Check now, or pick 1m between checks to check by itself again.", "Back to 1m between checks", False])
        page.click("#pauseNoteBack")
        page.wait("asked.length === 2")
        self.assertEqual(sorted(page.js("asked.map(a => a.action)")), ["interval", "pause-note-seen"])
        self.assertEqual(page.js("[asked.find(a => a.action === 'interval').seconds, $('pauseNote').classList.contains('show')]"), [60, False])
        page.js("asked.length = 0; post = async (path, body) => (asked.push(body), {ok: false, message: 'refused'});"
                " Object.assign(state.watcher, {interval: 0, pauseNote: {interval: 300}}); render(); 0")
        page.click("#pauseNoteBack")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("[asked[0].action, $('pauseNote').classList.contains('show')]"), ["interval", True],
                         "refused: the note and its interval stay")
        page.js("asked.length = 0; post = async (path, body) => (asked.push(body), {ok: true, message: 'ok'});"
                " Object.assign(state.watcher, {interval: 0, pauseNote: {interval: 120}}); render(); 0")
        self.assertTrue(page.js("$('pauseNoteBack').hidden"), "2 min is no preset: only OK")
        page.click("#pauseNoteOk")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("[asked[0].action, $('pauseNote').classList.contains('show')]"), ["pause-note-seen", False])
        panel = self.panel()
        panel.js("load = async () => {}; state.watcher.pauseNote = {interval: 60}; render(); 0")
        self.assertFalse(panel.js("$('pauseNote').classList.contains('show')"), "not in the panel")
        self.assertEqual(page.errors() + panel.errors(), [])

    def test_the_chips_caret_opens_the_checks_steps(self):
        """The header's status opens the check's four steps (ui/checksteps/, the maintainer, 2026-10-20: "lgtm" to the
        mockup check-round): while a check runs the chip says "step 2 of 4"; its panel has a row per step (✓ done, ●
        running, ○ waiting) with its lines, an amber line for what needs a look, and closes with Esc. Read GitHub has a row
        per repo on one time scale (the maintainer, 2026-10-20: "yes" to the full-panel picture): a click opens one to its
        calls (when it made more than one or retried) and its PRs, a repo with one call opens to its PRs only, the bars
        of a split row and of its call rows share left and width, and a changed PR shows under a shut row."""
        page = self.page()
        at = "(s => new Date(Date.now() - s * 1000).toISOString())"
        steps = json.dumps({"startedAt": "2026-10-20T14:58:02Z", "endedAt": None, "prs": [
            {"repo": "api", "number": 12, "said": [{"text": "pushed abc1234", "amber": False}]},
            {"repo": "api", "number": 13, "said": [{"text": "test failed", "amber": True}]},
            {"repo": "api", "number": 14, "said": [{"text": "no change", "amber": False}]},
            {"repo": "web", "number": 8, "said": [{"text": "no change", "amber": False}]}], "steps": [
            {"key": "github", "name": "Read GitHub", "state": "done", "seconds": 8, "summary": "2 repos, 9 PRs", "atOnce": 4,
             "startedAt": "2026-10-20T14:58:02Z", "lines": [{"text": "api: 6 PRs · 4 s", "amber": False}], "repos": [
                {"name": "api", "start": "2026-10-20T14:58:03.000+00:00", "end": "2026-10-20T14:58:09.000+00:00", "error": None,
                 "slow": True, "calls": [
                    {"name": "GraphQL", "start": "2026-10-20T14:58:03.000+00:00", "end": "2026-10-20T14:58:04.500+00:00", "tries": 1, "slow": False},
                    {"name": "main branch CI", "start": "2026-10-20T14:58:05.000+00:00", "end": "2026-10-20T14:58:08.000+00:00", "tries": 3, "slow": True},
                    {"name": "authors' names", "start": "2026-10-20T14:58:08.500+00:00", "end": "2026-10-20T14:58:09.000+00:00", "tries": 1, "slow": False}]},
                {"name": "web", "start": "2026-10-20T14:58:03.000+00:00", "end": "2026-10-20T14:58:05.500+00:00", "error": None,
                 "slow": False, "calls": [
                    {"name": "GraphQL", "start": "2026-10-20T14:58:03.000+00:00", "end": "2026-10-20T14:58:05.500+00:00", "tries": 1, "slow": False}]}]},
            {"key": "cards", "name": "Write the cards", "state": "running", "seconds": 0, "summary": "", "lines": []},
            {"key": "act", "name": "Act on each PR", "state": "waiting", "seconds": 0, "summary": "", "lines": []},
            {"key": "jira", "name": "Read Jira", "state": "waiting", "seconds": 0, "summary": "", "lines": []}],
            "last": {"startedAt": "2026-10-20T14:50:00Z", "endedAt": "2026-10-20T14:50:38Z", "steps": [], "prs": []}})
        page.js("(given => { state.fetchedAt = new Date().toISOString(); state.health = {level: 'green', kind: 'ok', text: 'OK',"
                " since: " + at + "(600)}; Object.assign(state.watcher, {running: true, paused: null, interval: 300, asked: false,"
                " afterHours: null, checking: true, lastEnd: " + at + "(60), steps: given}); renderChip(); })(" + steps + ")")
        self.assertEqual(page.js("$('chipText').textContent"), "checking now · step 2 of 4")
        self.assertTrue(page.js("$('checkSteps') === null || $('checkSteps').hidden"), "closed until a click")
        page.click("#chip")
        rows = page.js("[...document.querySelectorAll('#checkSteps .cs-row')].map(r => [r.querySelector('.cs-mark').textContent,"
                       " r.querySelector('.cs-name').textContent])")
        self.assertEqual(rows, [["✓", "Read GitHub"], ["●", "Write the cards"], ["○", "Act on each PR"], ["○", "Read Jira"]])
        self.assertEqual(page.js("$('chip').getAttribute('aria-expanded')"), "true")
        self.assertIn("This check", page.js("document.querySelector('#checkSteps .cs-head').textContent"))
        text = lambda selector: page.js(f"[...document.querySelectorAll('#checkSteps {selector}')].map(e => e.textContent)")
        self.assertEqual(text(".cs-rw .cs-tn"), ["api", "web"], "a row per repo")
        self.assertIn("4 at once", page.js("document.querySelector('#checkSteps .cs-what').textContent"))
        labels = text(".cs-axis em")
        self.assertEqual((text(".cs-blk"), labels[0], labels[-1][-2:]), ([], "0", " s"), "every repo shut; a scale with its unit last")
        self.assertEqual(text(".cs-rw > .cs-tc"), ["#12 · pushed abc1234", "#13 · test failed"], "a changed PR shows under its shut row")
        self.assertEqual(page.js("document.querySelectorAll('#checkSteps .cs-gw .cs-bar.slow').length"), 1, "the retried call is amber")
        page.click("#checkSteps [data-repo=api] .cs-gw")
        self.assertEqual(page.js("document.querySelector('#checkSteps [data-repo=api] .cs-gw').getAttribute('aria-expanded')"), "true")
        self.assertEqual(text("[data-repo=api] .cs-call .cs-cn"), ["GraphQL", "main branch CIretried twice", "authors' names"])
        self.assertEqual(text("[data-repo=api] .cs-pr"), ["#12 · pushed abc1234", "#13 · test failed", "#14 · no change"],
                         "every PR of the repo, none cut")
        self.assertEqual(text("[data-repo=api] .cs-pr.warn"), ["#12 · pushed abc1234", "#13 · test failed"], "the changed ones amber")
        self.assertEqual(text("[data-repo=api] > .cs-tc"), [], "its changed PR is in its block now")
        place = "(s => [...document.querySelectorAll(s)].map(e => e.style.left + ' ' + e.style.width))"
        self.assertEqual(page.js(place + "('#checkSteps [data-repo=api] > .cs-gw .cs-bar')"),
                         page.js(place + "('#checkSteps [data-repo=api] .cs-call .cs-bar')"), "a call's bar is under its part of the row's")
        page.click("#checkSteps [data-repo=web] .cs-gw")
        self.assertEqual((text("[data-repo=web] .cs-call"), text("[data-repo=web] .cs-pr")), ([], ["#8 · no change"]),
                         "one call: its PRs only")
        page.click("#checkSteps [data-repo=api] .cs-gw")
        self.assertEqual(text("[data-repo=api] .cs-blk"), [], "a click shuts it again")
        page.js("state.watcher.steps.steps[0].repos[1].error = 'HTTP 502'; renderChip()")
        self.assertEqual(text("[data-repo=web] > .cs-tc.warn"), ["failed: HTTP 502"], "a repo that failed says why under its row")
        page.js("delete state.watcher.steps.steps[0].repos; renderChip()")
        self.assertEqual((text(".cs-rw"), text(".cs-what .cs-line")[:1]), ([], ["api: 6 PRs · 4 s"]), "a check saved before: its lines")
        page.key("Escape", 27)
        self.assertTrue(page.js("$('checkSteps').hidden"), "Esc closes it")
        self.assertEqual(page.js("$('chip').getAttribute('aria-expanded')"), "false")
        page.js("Object.assign(state.watcher.steps, {endedAt: '2026-10-20T14:58:40Z'}); state.watcher.steps.steps[1].state = 'done';"
                " state.watcher.checking = false; renderChip()")
        page.click("#chip")
        self.assertIn("Last check", page.js("document.querySelector('#checkSteps .cs-head').textContent"))
        self.assertIn("Check now", page.js("document.querySelector('#checkSteps .cs-foot').textContent"))
        page.js("document.body.click()")
        self.assertTrue(page.js("$('checkSteps').hidden"), "a click outside closes it")

    def test_check_steps_scale_fits_its_width(self):
        """The Read GitHub scale takes its step from the axis's width (1, 2, 5, 10, 15, 20, 30, 60 s, then minutes): no two
        labels closer than a label's width plus a gap, the unit "s" on the last label only, the last inside the axis. A
        45 s pass of 9 repos has 10, 6 and 4 labels at a 580, 318 and 178 px axis; a pass under one step shows 0 and one."""
        page = self.page()
        stamp = lambda s: f"2026-10-20T14:58:{2 + s:06.3f}+00:00".replace("14:58:60", "14:59:00")
        def check(ends):
            repos = [{"name": f"r{i}", "start": stamp(0), "end": stamp(e), "error": None, "slow": False, "calls": []}
                     for i, e in enumerate(ends)]
            return json.dumps({"startedAt": "2026-10-20T14:58:02Z", "endedAt": None, "prs": [], "steps": [
                {"key": "github", "name": "Read GitHub", "state": "done", "seconds": 45, "summary": "", "atOnce": 4,
                 "startedAt": "2026-10-20T14:58:02Z", "lines": [], "repos": repos},
                {"key": "cards", "name": "Write the cards", "state": "running", "seconds": 0, "summary": "", "lines": []}],
                "last": {"startedAt": "2026-10-20T14:50:00Z", "endedAt": "2026-10-20T14:50:38Z", "steps": [], "prs": []}})
        given = check([5 * i for i in range(1, 9)] + [43])
        page.js("(given => { state.fetchedAt = new Date().toISOString(); state.health = {level: 'green', kind: 'ok', text: 'OK',"
                " since: new Date(Date.now() - 600000).toISOString()}; Object.assign(state.watcher, {running: true, paused: null,"
                " interval: 300, asked: false, afterHours: null, checking: true, lastEnd: new Date(Date.now() - 60000).toISOString(),"
                " steps: given}); renderChip(); })("
                + given + ")")
        page.click("#chip")
        axis = lambda: page.js("(() => { const t = document.querySelector('#checkSteps .cs-track'), a = t.getBoundingClientRect();"
                               " return {w: t.clientWidth, labels: [...t.querySelectorAll('em')].map(e => { const r = e.getBoundingClientRect();"
                               " return [e.textContent, r.left - a.left, r.right - a.left]; })}; })()")
        for want, count in ((580, 10), (318, 6), (178, 4)):
            page.js("(w => { const g = document.querySelector('#checkSteps .cs-gantt'), t = g.querySelector('.cs-track');"
                    " g.style.width = (g.clientWidth + w - t.clientWidth) + 'px'; })(" + str(want) + ")")
            page.wait(f"document.querySelector('#checkSteps .cs-track').clientWidth === {want} && "
                      f"document.querySelectorAll('#checkSteps .cs-axis em').length === {count}")
            got = axis()
            names = [name for name, _, _ in got["labels"]]
            self.assertEqual([n.endswith(" s") for n in names], [False] * (count - 1) + [True], "the unit on the last only")
            self.assertLessEqual(got["labels"][-1][2], got["w"] + 0.5, "the last ends inside the axis")
            for (_, _, before), (_, after, _) in zip(got["labels"], got["labels"][1:]):
                self.assertGreaterEqual(after - before, 8, f"labels apart at {want} px")
        page.js("state.watcher.steps = " + check([0.5]) + "; renderChip()")
        self.assertEqual(page.js("[...document.querySelectorAll('#checkSteps .cs-axis em')].map(e => e.textContent)"), ["0", "1 s"])

    def test_manual_from_the_pill_and_a_hand_in_the_chip(self):
        """Manual: the first item of the pill's menu, plain "manual"; the pill then says "manual", at once (no holds to
        ask about: a Settings save to 0 only asks to reload the watcher). The watcher checks on no schedule (its starts
        every 5 min only look for updates, which the chip's tooltip says when a look is on); the chip shows a still hand
        and the last check's result and age ("OK · 14 h ago"), as in every mode, no countdown. The setup page opened in Manual
        keeps it, and ends its install without waiting for a first check. 1m brings the schedule back."""
        page = self.page()
        every = self.plist()["StartInterval"]
        page.click("#gearBtn")                            # Settings: a save to 0 asks before it reloads
        page.wait("cfgDrawn && !!document.getElementById('f_check_interval')")
        self.choose(page, "f_check_interval", 0)
        page.click("#cfgSave")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('dlgTitle').textContent, !!document.querySelector('#dlgBody .warnbox')]"),
                         ["Reload the watcher?", False])
        page.click("#dlgB0")
        page.js("closeSettings()")
        self.assertEqual(self.plist()["StartInterval"], every, "Cancel: nothing saved")
        self.pick(page, 0)                               # nothing to ask: no dialog
        self.assertFalse(page.js("document.getElementById('dialog').classList.contains('open')"))
        self.assertEqual(page.wait("document.getElementById('toastText').textContent === 'manual checking'"
                                   " && document.getElementById('toastText').textContent"), "manual checking")
        self.assertEqual(page.js("$('everyBtn').textContent"), "manual")
        self.assertEqual((self.plist()["StartInterval"], self.plist()["RunAtLoad"]), (300, False), "starts for updates only")
        chip = page.js("[$('chip').classList.contains('manual'), getComputedStyle(document.querySelector('#chip .hand')).display,"
                       " getComputedStyle($('ring')).display, $('chipText').textContent, $('chipNext').textContent,"
                       " (s => s ? s.getBoundingClientRect().width : 0)(document.querySelector('#chip .hand svg'))]")
        self.assertEqual(chip[:3], [True, "flex", "none"], "a still hand instead of the ring")
        self.assertGreater(chip[5], 0, "the hand is drawn")
        self.assertRegex(chip[3], r"^(no check yet|OK · .+)$")
        self.assertEqual(chip[4], "", "no countdown")
        said = ("Object.assign(state.update, {autoUpdate: %s, checkInterval: %d}); renderChip();"
                " $('chip').title.split('\\n').pop()")
        self.assertEqual([page.js(said % case) for case in (("true", 21600), ("false", 21600), ("true", 0))],
                         ["Manual: PRs are checked only when you press Check now; the cards are as of the last check; updates still install",
                          "Manual: PRs are checked only when you press Check now; the cards are as of the last check; updates are still looked for",
                          "Manual: PRs are checked only when you press Check now; the cards are as of the last check"],
                         "update_check_interval 0: no look by itself")
        self.assertEqual(page.js("[$('runBtn').disabled, $('runBtn').className]"), [False, "primary"], "Check now works in Manual")
        setup = self.page(f"{self.base}/setup?t={self.token}", ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        said = setup.js("step = 2; render(); [document.querySelector('#interval .tpick').textContent, buildConfig().check_interval]")
        self.assertEqual(said, ["Manual", 0], "opened in Manual: Save and reinstall keeps it")
        said = setup.js("step = 4; render(); document.getElementById('step').textContent")
        self.assertIn("manual checks", said)
        self.assertIn("(manual: no first check)", said)
        done = setup.js("post = async () => ({ok: true}); get = async path => path === '/api/setup/progress'"
                        " ? {done: true, ok: true, lines: ['LaunchAgent: test.pr-watch', 'manual checking: no check until you"
                        " press Check now on the dashboard', 'test notification sent (terminal-notifier)']}"
                        " : Object.assign({}, S, {dryRun: true}); install().then(() =>"
                        " [document.querySelector('.bigdone .icon').className, document.querySelector('.bigdone .what').textContent,"
                        " document.querySelector('.bigdone .meta').textContent, document.querySelector('#progress .steps').textContent])")
        self.assertEqual(done[:3], ["icon green", "Installed", "Opening the dashboard…"], "no first check to wait for")
        self.assertIn("Manual checking: press Check now on the dashboard", done[3])
        self.assertIn("Test notification sent", done[3])
        kept = ("(open => { render_progress([], ['a', 'b']); document.querySelector('#progress details.raw').open = open;"
                " render_progress([], ['a', 'b', 'c']); return document.querySelector('#progress details.raw').open; })(%s)")
        self.assertEqual([setup.js(kept % "true"), setup.js(kept % "false")], [True, False],
                         "each progress read draws it again: All output stays as it was left")
        self.assertEqual(setup.js("answers.interval = ''; buildConfig().check_interval"), 60, "empty: the default")
        self.pick(page, 60)                               # 1 min brings the schedule back, and a check at once
        page.wait("document.getElementById('toastText').textContent === 'checking every 1 min, checking now'")
        self.assertEqual((self.plist()["StartInterval"], self.plist()["RunAtLoad"]), (10, True))
        page.wait("!document.getElementById('chip').classList.contains('manual')")
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_the_chip_says_checking_now_alone_while_a_check_runs(self):
        page = self.page()

        def chip(health, watcher):                        # the chip for this health and watcher; `at(s)`: s seconds ago
            return page.js("(at => { state.fetchedAt = at(0); state.health = " + health + "; const given = " + watcher + ";"
                           " Object.assign(state.watcher, {running: true, paused: null, interval: 60, asked: false, afterHours: null},"
                           " {lastEnd: given.lastFinished}, given);"   # lastEnd: the last finished check's, unless given
                           " renderChip(); return [$('chipText').textContent, $('chipNext').textContent,"
                           " $('ring').getAttribute('class')]; })(s => new Date(Date.now() - s * 1000).toISOString())")
        ok = "{level: 'green', kind: 'ok', text: 'OK', since: at(600)}"   # the OK state's own since is not the age
        self.assertEqual(chip(ok, "{checking: true, lastCheck: at(5), lastFinished: at(65)}"),
                         ["checking now", "", "ring checking"], "during a check: no age next to it")
        self.assertEqual(chip(ok, "{checking: true, asked: true, lastCheck: at(5), lastFinished: at(65)}"),
                         ["checking now · again right after", "", "ring checking"], "Check now pressed during it")
        tails = "[...document.querySelectorAll('#chip .tail')].map(e => e.textContent)"   # what goes first: ui/headerfit/
        self.assertEqual(page.js(tails), [" · again right after"], "its tail goes first when the header lacks room")
        self.assertEqual(chip(ok, "{checking: false, lastCheck: at(80), lastFinished: at(15)}"),
                         ["OK · 15 s ago", "next in 45 s", "ring"],
                         "after it: the age and the countdown from its end, however long it ran")
        self.assertEqual(page.js(tails), ["next in 45 s"], "the countdown is the tail")
        self.assertEqual(chip(ok, "{checking: false, lastCheck: at(116), lastFinished: at(56)}"),
                         ["OK · 56 s ago", "next in 4 s", "ring"], "a minute after its start, not due yet")
        self.assertEqual(chip(ok, "{checking: false, lastCheck: at(20), lastFinished: at(300), lastEnd: at(15)}"),
                         ["OK · 5 min ago", "next in 45 s", "ring"],
                         "a check that broke: the next one counts from its end, the age stays the last finished one's")
        self.assertEqual(chip(ok, "{checking: false, interval: 3600, lastCheck: at(80), lastFinished: at(67)}"),
                         ["OK · 1 min ago", "next in 59 min", "ring"], "an hour's interval: whole minutes, not 3533 s")
        self.assertEqual(chip(ok, "{checking: false, interval: 3600, lastCheck: at(3570), lastFinished: at(3558)}"),
                         ["OK · 59 min ago", "next in 42 s", "ring"], "seconds only in the last minute")
        self.assertEqual(chip(ok, "{checking: false, interval: 7200, lastCheck: at(3310), lastFinished: at(3300)}"),
                         ["OK · 55 min ago", "next in 1 h 5 min", "ring"], "over an hour: hours and minutes")
        self.assertEqual(chip(ok, "{checking: false, interval: 7200, lastCheck: at(10), lastFinished: at(0)}"),
                         ["OK · just now", "next in 2 h", "ring"], "whole hours alone")
        ring = lambda: page.js("$('ringFg').style.strokeDashoffset")
        chip(ok, "{checking: false, interval: 3600, lastCheck: at(80), lastFinished: at(67)}")
        first = ring()
        chip(ok, "{checking: false, interval: 3600, lastCheck: at(90), lastFinished: at(77)}")
        self.assertEqual(ring(), first, "before the last minute the ring moves once a minute, not once a second")
        chip(ok, "{checking: false, interval: 3600, lastCheck: at(140), lastFinished: at(127)}")
        self.assertNotEqual(ring(), first, "a minute later it has moved")
        last = chip(ok, "{checking: false, interval: 3600, lastCheck: at(3570), lastFinished: at(3558)}"), ring()
        chip(ok, "{checking: false, interval: 3600, lastCheck: at(3580), lastFinished: at(3568)}")
        self.assertNotEqual(ring(), last[1], "in the last minute it moves every second")
        self.assertEqual(page.js("[59, 60, 61, 3600, 3601].map(countdown)"), ["59 s", "1 min", "2 min", "1 h", "1 h 1 min"])
        self.assertEqual(chip(ok, "{checking: false, lastCheck: at(70), lastFinished: at(61)}"),
                         ["checking now", "", "ring checking"], "the countdown at zero, the check not started yet")
        self.assertEqual(chip(ok, "{checking: false, asked: true, lastCheck: at(20), lastFinished: at(15)}"),
                         ["checking now", "", "ring checking"], "Check now asked: it starts at once")
        self.assertEqual(chip(ok, "{checking: false, lastCheck: null, lastFinished: null}"),
                         ["checking now", "", "ring checking"], "before the first check")
        down = "{level: 'amber', kind: 'down', text: 'GitHub down', since: '2026-09-25T14:02:00Z'}"
        self.assertEqual(chip(down, "{checking: true, asked: true, lastCheck: at(5), lastFinished: at(65)}")[:2],
                         ["GitHub down since " + page.js("when('2026-09-25T14:02:00Z')"), "checking now"],
                         "kept, and the header stays one line: again right after only in its tooltip")
        self.assertTrue(page.js("$('chip').title").endswith("\nChecking now · again right after"))
        offline = ("{level: 'amber', kind: 'offline', text: \"Can't reach GitHub · VPN?\", since: '2026-09-25T14:02:00Z',"
                   " detail: \"Can't reach github.example.com from this Mac · check the VPN or the network\"}")
        self.assertEqual(chip(offline, "{checking: true, lastCheck: at(5), lastFinished: at(65)}")[:2],
                         ["Can't reach GitHub · VPN?", ""], "the Mac, not GitHub: no \"down\"; one line")
        self.assertTrue(page.js("$('chip').title").endswith("\nChecking now"), "what comes next is in its tooltip")
        self.assertTrue(page.js("$('chip').title").startswith("Can't reach github.example.com from this Mac · check the VPN"
                                                              " or the network\nSince " + page.js("when('2026-09-25T14:02:00Z')")))
        stopped = "{level: 'red', kind: 'plain', text: 'Stopped'}"
        self.assertEqual(chip(stopped, "{checking: false, lastCheck: at(420), lastFinished: at(415)}"),
                         ["Stopped", "", "ring"], "no check for 7 min and none running: not \"checking now\"")
        manual = "[$('chip').classList.contains('manual')]"
        self.assertEqual(chip(ok, "{interval: 0, checking: false, lastCheck: at(720), lastFinished: '2026-09-25T14:02:00Z'}")
                         + page.js(manual), ["OK · " + page.js("ago('2026-09-25T14:02:00Z')"), "", "ring", True],
                         "Manual: the last check's result and age, as in every mode; a still hand, no countdown")
        self.assertEqual(chip(ok, "{interval: 0, checking: false, lastCheck: null, lastFinished: null}") + page.js(manual),
                         ["no check yet", "", "ring", True], "never due: nothing starts by itself")
        tail = "[$('chipNext').classList.contains('tail'), $('chip').className, $('chip').title.includes('Next check')]"
        self.assertEqual(chip(offline, "{interval: 0, checking: false, lastCheck: at(10800), lastFinished: at(10800)}")
                         + page.js(tail), ["Can't reach GitHub · VPN?", "3 h ago", "ring", True, "chip amber manual", False],
                         "Manual, a failed check: its result as in every mode, its age where a countdown would be, the"
                         " first words to go when the header is short; its colour; no next check")
        self.assertEqual(chip(down, "{interval: 0, checking: false, lastCheck: at(600), lastFinished: at(600)}")[:2],
                         ["GitHub down since " + page.js("when('2026-09-25T14:02:00Z')"), "10 min ago"])
        self.assertEqual(chip(offline, "{interval: 0, checking: false, lastCheck: null, lastFinished: null}")[:2],
                         ["Can't reach GitHub · VPN?", ""], "no finished check: no age")
        self.assertEqual(chip(ok, "{interval: 0, checking: true, lastCheck: at(3), lastFinished: at(715)}") + page.js(manual),
                         ["checking now", "", "ring checking", False],
                         "Check now runs: the ring turns (the header's words wait for it to end: ui/headerfit/)")
        self.assertEqual(page.js(f"(() => {{ state.watcher.interval = 60; renderChip(); return {manual}; }})()"), [False])
        local = datetime(2026, 9, 28, 16, 0, tzinfo=timezone.utc).astimezone().strftime("%H:%M")   # the page's local time
        night = "{checking: false, lastCheck: at(1200), lastFinished: at(1190), afterHours: {every: %d, next: '2026-09-28T16:00:00Z', from: '08:00'}}"
        said = chip(ok, night % 3600)                     # the picker says the after-hours interval: the status its state
        self.assertEqual([said[0][:5], *said[1:]], ["OK · ", "next " + local, "ring"],
                         "outside the working hours: the time of the next slow check, not a countdown in seconds")
        self.assertIn("Next check: " + local, page.js("$('chip').title"))
        self.assertIn("1 h between checks, no notifications", page.js("$('chip').title"))
        said = chip(ok, night % 0)
        self.assertEqual([said[0][:5], *said[1:]], ["OK · ", "next " + local, "ring"], "Manual after hours: the start of the hours")
        self.assertIn("manual, only Check now checks until they start", page.js("$('chip').title"))
        self.assertEqual(chip(ok, "{interval: 0, checking: false, lastCheck: null, lastFinished: null,"
                                  " afterHours: {every: 3600, next: null, from: '08:00'}}")[0], "no check yet",
                         "Manual keeps its rule")

        pressed = page.js("post = () => new Promise(() => {}); state.health = {level: 'green', kind: 'ok', text: 'OK'};"
                          " Object.assign(state.watcher, {running: true, paused: null, interval: 60, checking: true, asked: false});"
                          " checkNow(); $('chipText').textContent")
        self.assertEqual(pressed, "checking now · again right after", "Check now during a check: said at once")
        # no check runs in this sandbox: the read an event of the server brings, also while Check now waits, says so;
        # the press is still out, so the chip still says it checks
        page.js("readSoon()")
        page.wait("$('chipText').textContent !== 'checking now · again right after'")
        self.assertEqual(page.js("$('chipText').textContent"), "checking now")
        self.assertEqual(page.errors(), [])

    # Check now's slow check: a page read in between (the server's watcher says neither checking nor asked), then its answer
    PRESS = ("(at => { window.answer = null; post = () => new Promise(done => window.answer = done); load = () => Promise.resolve();"
             " state.health = {level: 'green', kind: 'ok', text: 'OK'};"
             " Object.assign(state.watcher, {running: true, paused: null, off: null, interval: 60, checking: false, asked: false,"
             " afterHours: null, lastFinished: at(45), lastEnd: at(45)}); renderChip(); 0 })"
             "(s => new Date(Date.now() - s * 1000).toISOString())")
    BETWEEN = ("(() => { state = JSON.parse(JSON.stringify(state)); Object.assign(state.watcher, {checking: false, asked: false});"
               " render(); 0 })()")
    ANSWER = ("(() => { const status = JSON.parse(JSON.stringify(state)), now = new Date().toISOString();"
              " Object.assign(status.watcher, {checking: false, asked: false, lastFinished: now, lastEnd: now});"
              " window.answer({ok: true, message: 'nothing new', status}); return new Promise(done => setTimeout(done, 50)); })()")

    def test_check_now_says_checking_now_from_the_press_until_its_answer(self):
        """The maintainer: "the countdown is still going even I pressed check now". From the press until the answer the
        chip says "checking now" with the turning ring, no countdown, also after a read in between that does not say a
        check runs; the answer brings the state it carries: "OK · just now" and a fresh countdown. Manual the same."""
        page = self.page()
        chip = "[$('chipText').textContent, $('chipNext').textContent, $('ring').getAttribute('class')]"
        page.js(self.PRESS)
        self.assertEqual(page.js(chip), ["OK · 45 s ago", "next in 15 s", "ring"], "before: the countdown")
        page.js("checkNow(); 0")
        self.assertEqual(page.js(chip), ["checking now", "", "ring checking"], "at once")
        page.js(self.BETWEEN)
        self.assertEqual(page.js(chip), ["checking now", "", "ring checking"], "a read in between brings no countdown back")
        page.js(self.ANSWER)
        said = page.js(chip)
        self.assertEqual([said[0], said[1][:8], said[2]], ["OK · just now", "next in ", "ring"], "the answer: a fresh countdown")
        self.assertEqual(page.js("$('runBtn').textContent"), "Check now")
        page.js(self.PRESS + "; state.watcher.interval = 0; renderChip(); checkNow(); 0")
        page.js(self.BETWEEN)
        self.assertEqual(page.js(chip), ["checking now", "", "ring checking"], "Manual: the same")
        page.js(self.ANSWER)
        self.assertEqual(page.js("$('chipText').textContent"), "OK · just now")
        self.assertEqual(page.errors(), [])

    # stamps around Monday 28 Sept 2026, 12:00 in Tokyo: today, its midnight (the day before in UTC), yesterday, the
    # weekday up to 6 days back, the date from 7, tomorrow, a weekday ahead, another year
    TIMES_NOW = "2026-09-28T03:00:00Z"
    TIMES = ["2026-09-28T00:30:00Z", "2026-09-27T15:00:00Z", "2026-09-27T14:59:00Z", "2026-09-26T05:41:00Z",
             "2026-09-22T05:41:00Z", "2026-09-21T05:41:00Z", "2026-09-29T00:00:00Z", "2026-10-02T00:00:00Z",
             "2025-12-31T05:41:00Z"]

    def test_each_row_names_its_repo_and_author_under_the_title(self):
        """The maintainer: "I don't like how names are displayed ... github handles this better", then look A
        (mockups/redesign-rows: "I'd go with A"). A PR's row holds its title alone on the first line; a small line
        under it says "web · by Lena Kim" (the repo first, the login when there is no name, the login on hover; the
        number is the title line's, after it), then its notes ("· review: auto"). Recent ends its time line with the name, unless its text names
        them already. A quiet row the same. At 390 px nothing runs off."""
        page = self.page()
        line = ("(c => [c.querySelector('.pwhat > .byline').textContent.split(' · ').slice(0, 2).join(' · '), c.querySelector('.pwhat > .byline').title,"
                " c.querySelector('.byline .repo').textContent])(document.getElementById('pr-{}'))")
        self.assertEqual([page.js(line.format("web-81")), page.js(line.format("api-214"))],
                         [["web · by Lena Kim", "lena", "web"], ["api · by mia", "mia", "api"]])
        self.assertEqual(page.js("[...document.querySelectorAll('.prow .title')].filter(t => /Lena|James|mia|#\\d|^(api|web)/.test(t.textContent)).length"), 0,
                         "the title line holds neither the author, the number nor the repo")
        self.assertEqual(page.js("[...document.querySelectorAll('.card .pwhat')].filter(w => w.querySelector('.title').nextElementSibling.nextElementSibling !== w.querySelector('.byline')).length"), 0,
                         "the line comes right under the title and its number")
        rows = page.js("""(() => { const at = new Date().toISOString(); state.timeline = [
            {kind: "new", repo: "web", number: 81, short: "web #81: new PR by Lena Kim", at, author: {login: "lena", name: "Lena Kim", said: true}},
            {kind: "released", repo: "web", number: 80, short: "web #80 released: the Stale-main guard left pr-watch", at, author: {login: "james", name: "James Okafor"}}];
            recentPage = 1; renderTimeline();
            document.querySelectorAll("[data-at]").forEach(el => el.textContent = whenAgo(el.dataset.at));   // the 1 s refresh keeps the name
            return [...document.querySelectorAll("#timeline .item")].map(i => [i.querySelector(".what").textContent,
                i.querySelector(".when").textContent, (i.querySelector(".when .by") || {}).title || null]); })()""")
        self.assertEqual([r[0] for r in rows], ["web #81: new PR by Lena Kim", "web #80 released: the Stale-main guard left pr-watch"])
        self.assertNotIn("Lena", rows[0][1], "a text that names the author adds none")
        self.assertRegex(rows[1][1], r"^\d\d:\d\d · .+ · by James Okafor$")
        self.assertEqual(rows[1][2], "james")
        page.js("bandFold.set('done', false); render(); 0")   # Quiet opened: approved and drafts, api #203 by mia, #212 by james
        self.assertEqual(sorted(page.js("[...document.querySelectorAll('.quiet .row')].map(r => [r.querySelector('.title').textContent.includes('James') || r.querySelector('.title').textContent.includes('mia'),"
                                        " r.querySelector('.byline').textContent, r.querySelector('.byline').title])")),
                         [[False, "api · by James Okafor", "james"], [False, "api · by mia", "mia"]], "a quiet row names its repo and author under its title too")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.js("state.repos.forEach(r => r.prs.forEach(p => { if (p.number === 209) p.title = 'Move the footer under the fold and keep it there on every page'; })); render(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('.card .pwhat, .card .pstate')].filter(t => t.scrollWidth > t.clientWidth"
                                 " || t.getBoundingClientRect().right > t.closest('.card').getBoundingClientRect().right).length"), 0,
                         "no title line runs off its row (Your turn keeps two lines on a phone)")
        lines = page.js("[...document.querySelectorAll('#prs .onerow')].map(r => r.getBoundingClientRect().right <= r.closest('.band').getBoundingClientRect().right + 0.5)")
        self.assertTrue(lines and all(lines), "a phone shows Author's turn and Quiet one line per PR, inside the band")
        self.assertEqual(page.js("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), True)
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])

    def test_each_band_is_one_surface_and_each_pr_a_row(self):
        """Look A (mockups/redesign-rows; the maintainer, 2026-10-08: "I'd go with A"): a band is one surface with its
        heading inside; its PRs are rows on it, split by a faint line, with no coloured edge and no box of their own.
        A row has three columns: the title, the state with its mark, the time. The mark says whose move it is: an
        amber dot for you, a blue one while reviewing, a red diamond for the author to fix, a hollow ring waiting.
        A card's buttons are plain links on the row, with no darker strip around them (the maintainer: "hope this
        stupid dark card/line will go away")."""
        page = self.page()
        # the heading's words inside: its own box is the band's width, its padding the inset (ui/bandfold/)
        band = ("(b => { const s = getComputedStyle(b), h = b.querySelector(':scope > h2 > :first-child').getBoundingClientRect(),"
                " r = b.getBoundingClientRect(); return [s.backgroundColor !== 'rgba(0, 0, 0, 0)', s.borderTopLeftRadius,"
                " h.top > r.top && h.left > r.left]; })(document.querySelector('#prs > .band.me'))")
        self.assertEqual(page.js(band), [True, "14px", True], "a surface, its heading inside")
        rows = ("[...document.querySelectorAll('#prs > .band > .card:not(.lit, .onround)')].map(c => { const s = getComputedStyle(c);"
                " return [s.backgroundColor, s.borderLeftWidth, s.boxShadow]; })")
        self.assertEqual({tuple(r) for r in page.js(rows)}, {("rgba(0, 0, 0, 0)", "0px", "none")}, "rows, no box, no edge")
        lit = ("(c => { c.classList.add('lit'); const s = getComputedStyle(c), seen = [s.boxShadow !== 'none', s.backgroundColor !== 'rgba(0, 0, 0, 0)'];"
               " c.classList.remove('lit'); return seen; })(document.getElementById('pr-web-77'))")
        self.assertEqual(page.js(lit), [True, True], "a lit row (a link's, Next's) keeps its blue edge and wash (ui/cardfocus/)")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#prs > .band.author > .card + .card'), '::before').height"),
                         "1px", "a faint line between two rows")
        columns = "getComputedStyle(document.querySelector('#pr-web-80 .prow')).gridTemplateColumns.split(' ').length"
        self.assertEqual(page.js(columns), 3)
        marks = ("['api-209', 'api-214', 'web-80', 'web-77'].map(id => [...document.querySelector(`#pr-${id} .pstate`).classList]"
                 ".find(c => c.startsWith('m-')))")
        self.assertEqual(page.js(marks), ["m-you", "m-run", "m-fix", "m-idle"])
        self.assertEqual(page.js("[document.querySelector('#pr-web-80 .why').textContent, !!document.querySelector('#pr-web-80 .ptime .age[data-age]'),"
                                 " [...document.querySelectorAll('#pr-web-80 .pstate .pill')].length > 0]"),
                         ["Author must fix: changes requested by anna", True, True], "the state's words, the time, the facts under them")
        bar = "(b => [getComputedStyle(b).backgroundColor, getComputedStyle(b).borderTopWidth])(document.querySelector('#prs .cardbar'))"
        self.assertEqual(page.js(bar), ["rgba(0, 0, 0, 0)", "0px"], "the buttons on the row's own surface")
        self.assertEqual(page.errors(), [])

    def test_reviewing_now_writes_its_step_large_over_one_bar(self):
        """Look A: Reviewing now is the one bold place, a faint blue wash on its band; the step the review is at,
        written large in the title font, over one bar of the five stages, the running Review split in its six steps,
        the current one lit; what it waits for on a line of its own under them. A light theme has a blue line on top of
        the band instead of the wash."""
        page = self.page()
        page.js("state.repos.forEach(r => r.prs.forEach(p => { if (p.number === 214) { p.liveLock = true; p.lock = Object.assign({},"
                " p.lock, {step: 4, of: 6, name: 'Find', detail: 'looking for problems in 12 files', waiting: 'the verify checks'}); } }));"
                " renderPrs(); 0")
        page.click("#pr-api-214 .caret")                  # a closed row first (one row per PR); opened, it shows the step and the bar
        page.wait("!!document.querySelector('#pr-api-214 .lockbox')")
        drawn = ("(c => [c.querySelector('.bigstep').textContent, getComputedStyle(c.querySelector('.bigstep')).fontFamily.startsWith('\"Ubuntu Sans\"'),"
                 " [...c.querySelectorAll('.rail > li')].map(l => l.className), c.querySelectorAll('.rail .split .bar i').length,"
                 " c.querySelectorAll('.rail .split .bar i.now').length, c.querySelector('.rail .split small').textContent,"
                 " c.querySelector('.lockbox .waiting').textContent,"
                 " getComputedStyle(c.closest('.band')).backgroundImage.startsWith('radial-gradient')])(document.getElementById('pr-api-214'))")
        self.assertEqual(page.js(drawn), ["Looking for problems in 12 files", True,
                                          ["stg done", "stg done", "stg done", "stg now split", "stg wait"], 6, 1,
                                          "Find, step 4 of 6", "Waiting for: the verify checks", False])
        wash = "getComputedStyle(document.getElementById('pr-api-214').closest('.band')).backgroundImage.startsWith('radial-gradient')"
        self.assertEqual(page.js("getComputedStyle(document.getElementById('pr-api-214').closest('.band')).boxShadow.includes('3px')"),
                         True, "a light theme: a blue line on top of the band, no wash")
        page.dark(True)
        page.wait("document.documentElement.dataset.theme === 'dark'")
        self.assertTrue(page.js(wash), "a dark theme: a faint blue wash on its band")
        self.assertEqual(page.errors(), [])

    def test_the_side_column_is_three_surfaces_with_the_count_and_the_pages_on_their_headings(self):
        """Look A: Review queue, Repos and Recent are each one surface, the heading inside; the queue's workers a
        − 1 + stepper; Repos counts its repos on its heading, Auto review at its right; each repo's switch at the
        right of its row, its words gone (the heading's say it); Recent pages with ‹ 1 2 › on its heading."""
        page = self.page()
        surfaces = ("[...document.querySelectorAll('.side > section')].map(s => [s.classList.contains('sec'),"
                    " getComputedStyle(s).backgroundColor !== 'rgba(0, 0, 0, 0)', !!s.querySelector('h2')])")
        self.assertEqual(page.js(surfaces), [[True, True, True]] * 3)
        self.assertEqual(page.js("[$('reposCount').textContent, String(document.querySelectorAll('#repoList .repo-line').length)]"),
                         ["2", "2"], "Repos counts its repos on its heading")
        self.assertEqual(page.js("[...document.querySelectorAll('#repoList .repo-line .switch')].map(l => l.textContent.trim())"),
                         ["?", "?"], "each repo's switch and its ?, no words")
        right = ("(l => Math.round(l.closest('.repo-line').getBoundingClientRect().right - l.querySelector('.track').getBoundingClientRect().right))"
                 "(document.querySelector('#repoList .switch'))")
        self.assertEqual(page.js(right), 18, "the switch at the row's right, at the section's inner edge")
        page.js("state.timeline = Array.from({length: 7}, (_, i) => ({kind: 'push', text: `web #${i}: new push`, at: new Date().toISOString()}));"
                " recentPage = 1; renderTimeline(); 0")
        pager = ("[$('pager').parentElement.className, [...$('pager').querySelectorAll('button')].map(b => [b.textContent, b.getAttribute('aria-label')]),"
                 " $('pager').getBoundingClientRect().top < document.querySelector('.sechead h2').getBoundingClientRect().bottom]")
        self.assertEqual(page.js(pager), ["sechead", [["‹", "Previous page"], ["1", "Page 1 of 2"], ["2", "Page 2 of 2"],
                                                      ["›", "Next page"]], True], "on Recent's heading")
        self.assertEqual(page.errors(), [])

    def test_nothing_runs_off_the_side_at_phone_width(self):
        """At phone width the header, the controls row, the repo tabs and their links, the cards, the repo switches
        and the Recent pager all wrap inside the window: no sideways scroll, nothing past the right edge. With many
        repos (long names), the Update button and a Recent pager."""
        page = self.page()
        offenders = """(() => {
            const more = ['payments-gateway', 'notifications-service', 'ledger', 'frontend-admin', 'reporting'];
            state.repos = state.repos.filter(r => !more.includes(r.name)).concat(more.map(name => ({name, url: '#', prs: [], autoReview: true})));
            state.update = Object.assign({}, state.update, {newVersion: 'v9.9.9', behind: 3, autoUpdate: false});
            state.timeline = Array.from({length: 40}, (_, i) => ({kind: 'new', repo: 'web', number: i, short: 'web #' + i + ': new PR', at: new Date().toISOString()}));
            recentPage = 4; render(); renderVersion();
            const width = document.documentElement.clientWidth, out = [];
            for (const e of document.body.querySelectorAll('*')) {
              const b = e.getBoundingClientRect();
              if (b.width && b.height && b.right > width + 0.5 && !e.closest('.modal, .menu, [hidden]'))
                out.push((e.id ? '#' + e.id : e.tagName.toLowerCase() + '.' + e.className) + ' right=' + Math.round(b.right));
            }
            return [document.documentElement.scrollWidth - width, out.slice(0, 12)]; })()"""
        for width in (390, 360, 320):
            page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": False})
            page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                    " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
            with self.subTest(width=width):
                self.assertEqual(page.js(offenders), [0, []])
                self.assertTrue(page.js("$('updBtn').getBoundingClientRect().width > 0"), "the Update button is shown")
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])

    def test_a_long_file_path_shows_as_its_name_and_never_widens_the_page(self):
        """Seen: "resolved your comment on <a path eleven folders deep>/<a long name>.java" ran off Recent's card
        and the whole page scrolled sideways. The file's name alone, the full text on hover; a long word wraps."""
        page = self.page()
        path = "/".join(["infrastructure", "adapters", "clients", "src", "main", "java", "acme", "api", "adapter",
                         "clients", "dto"]) + "/PlaceRequestWithAVeryLongNameThatKeepsGoing.java"
        text = f"api #215: lena resolved your comment on {path}"
        shown = page.js(f"""(() => {{ state.timeline = [{{kind: "resolved", repo: "api", text: {json.dumps(text)},
            at: new Date().toISOString()}}]; recentPage = 1; renderTimeline();
            const what = document.querySelector("#timeline .what");
            return [what.textContent, what.title, document.documentElement.scrollWidth <= document.documentElement.clientWidth]; }})()""")
        self.assertEqual(shown, ["api #215: lena resolved your comment on PlaceRequestWithAVeryLongNameThatKeepsGoing.java",
                                 text, True])
        self.assertEqual(page.js("['acme/api #7: new PR by lena', 'pushed 7052e4e -> 5cc0620', 'https://github.com/acme/api/pull/7']"
                                 ".map(fileNames)"),
                         ["acme/api #7: new PR by lena", "pushed 7052e4e -> 5cc0620", "https://github.com/acme/api/pull/7"],
                         "owner/name, commits and links stay as they are")

    def test_every_time_on_the_page_follows_one_rule(self):
        """Today the time alone, then "yesterday 14:41" ("tomorrow 09:00"), the weekday within a week ("Sat 14:41"),
        then the date ("21 Sept 14:41", with the year when it is another). The dashboard's when() says each time as
        prwatch.when() does for the setup page and the Health lines (its own table is in test_decisions), also where
        the Mac's language writes "Sep" and "02:41 PM" (US English). Recent's rows say the time and the age, also once
        the page's second tick redrew them."""
        page = self.page()
        page.local("Asia/Tokyo", "en-US")                 # no summer time in Tokyo
        local_zone(self, "Asia/Tokyo")                    # prwatch.when() in this process
        now = prwatch.parse_stamp(self.TIMES_NOW)
        said = page.js(f"{json.dumps(self.TIMES)}.map(t => when(t, '{self.TIMES_NOW}'))")
        self.assertEqual(said, [prwatch.when(stamp, now) for stamp in self.TIMES])
        self.assertEqual(said[3:6], ["Sat 14:41", "Tue 14:41", "21 Sept 14:41"])
        page.js("renderTimeline(); document.querySelector('#timeline [data-at]').textContent = ''")
        page.wait("document.querySelector('#timeline [data-at]').textContent")   # the tick wrote the rows again
        rows = page.js("[...document.querySelectorAll('#timeline [data-at]')].map(e => [e.textContent,"
                       " when(e.dataset.at) + ' · ' + ago(e.dataset.at)])")
        self.assertTrue(rows)
        for shown, expected in rows:
            self.assertEqual(shown, expected)
            self.assertRegex(shown, r"^(yesterday |[A-Z][a-z]{2} |\d{1,2} [A-Z][a-z]{2,3} )?\d\d:\d\d · (just now|\d+ (s|min|h|d|w) ago)$")
        self.assertEqual(page.errors(), [])

    def test_every_span_reads_s_min_h_d_then_weeks(self):
        """Weeks are the largest unit, never months: the maintainer, on "CI red · 126 d": "more than 24h 1d, 7d - 1w,
        max in weeks, months are variable". As setup.py's span() (test_decisions.Spans); a card 126 days old says
        "18 w", alone in the row's time column (ui/prrow/, no "·" before it since PRs became rows)."""
        page = self.page()
        self.assertEqual(page.js("[59, 150, 59 * 60, 3570, 23 * 3600, 84600, 6 * 86400, 561600, 7 * 86400, 126 * 86400,"
                                 " 400 * 86400].map(span)"),
                         ["59 s", "3 min", "59 min", "1 h", "23 h", "1 d", "6 d", "1 w", "1 w", "18 w", "57 w"])
        since = (datetime.now(timezone.utc) - timedelta(days=126)).strftime("%Y-%m-%dT%H:%M:%SZ")
        self.assertEqual(page.js(f"""(() => {{ state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209).activeAt = '{since}';
            render(); return [...document.querySelectorAll('.ptime .age[data-age="{since}"]')].map(e => e.textContent); }})()"""),
                         ["18 w"])
        self.assertEqual(page.errors(), [])

    def test_manual_and_off_keep_their_real_time_in_the_chip_also_on_an_old_page(self):
        """Finding: in Manual the chip said "data from 09:53" (when the page last read GitHub) while the last check was
        two days old. Manual and Off always say their state with its real time ("OK · 2 d ago", "Shut down"
        "since Sat 09:11"); a page whose data is old adds "data from …" next to it, and one that lost its
        server "page not updated since …", grey, with no countdown. The cards are the check's: they are old only when
        the check could read no repo ("data from …", the time of the cards), never by their age alone."""
        page = self.page()
        page.local("Asia/Tokyo")
        now = datetime.now(timezone.utc).replace(microsecond=0)
        at = {"checked": now - timedelta(days=2), "paused": now - timedelta(days=2, hours=5),
              "read": now - timedelta(days=3), "until": now + timedelta(days=3)}   # weekdays: no midnight in between
        iso = {name: moment.strftime("%Y-%m-%dT%H:%M:%SZ") for name, moment in at.items()}
        day = {name: moment.astimezone(timezone(timedelta(hours=9))).strftime("%a %H:%M") for name, moment in at.items()}

        def chip(health, watcher, read=None, failed=False, down=False):   # read: when the cards were read (None: now)
            return page.js(f"(() => {{ const repos = state.repos; state.health = {health}; Object.assign(state.watcher,"
                           f" {{running: true, checking: false, lastCheck: null, off: null}}, {watcher});"
                           f" state.fetchedAt = {json.dumps(read)} || new Date().toISOString();"
                           f" if ({json.dumps(failed)}) state.repos = repos.map(r => Object.assign({{}}, r, {{error: 'HTTP 500'}}));"
                           f" serverDown = {json.dumps(down)}; lastOk = Date.parse('{iso['read']}'); renderChip();"
                           " const said = [$('chipText').textContent, $('chipNext').textContent, $('chip').className];"
                           " serverDown = false; state.repos = repos; state.fetchedAt = new Date().toISOString(); return said; })()")
        ok = "{level: 'green', kind: 'ok', text: 'OK'}"
        manual = f"{{interval: 0, lastFinished: '{iso['checked']}'}}"
        checked = "OK · " + page.js(f"ago('{iso['checked']}')")
        self.assertEqual(chip(ok, manual), [checked, "", "chip green manual"])
        self.assertEqual(chip(ok, manual, read=iso["read"]), [checked, "", "chip green manual"],
                         "Manual: the cards are the last check's, however old: nothing wrong")
        self.assertEqual(chip(ok, manual, read=iso["read"], failed=True), [checked, "data from " + day["read"], "chip stale manual"],
                         "the check could read no repo: the state stays, the time of the cards next to it")
        tail = "$('chipNext').classList.contains('tail')"   # a tail goes first when the header lacks room: ui/headerfit/
        self.assertFalse(page.js(tail), "a warning stays when the header lacks room")
        self.assertEqual(chip(ok, manual, down=True), [checked, "page not updated since " + day["read"], "chip stale manual"],
                         "the server stopped: the state stays, since when the page stands still next to it")
        off = (f"{{level: 'grey', kind: 'off', text: 'Off', since: '{iso['paused']}'}}",
               f"{{interval: 60, running: false, lastFinished: '{iso['checked']}', off: {{since: '{iso['paused']}'}}}}")
        since = "since " + day["paused"]
        self.assertEqual(chip(*off), ["Shut down", since, "chip grey off"])
        self.assertFalse(page.js(tail), "since when it is shut down stays too")
        self.assertEqual(chip(*off, down=True), ["Shut down", since + " · page not updated since " + day["read"], "chip stale off"])
        self.assertEqual(chip(*off, read=iso["read"]), ["Shut down", since, "chip grey off"], "old cards while off: the state alone")
        self.assertEqual(page.errors(), [])

    WN_OPEN = "$('dialog').classList.contains('open') && $('dlgTitle').textContent === \"What's new\""

    def seen(self, version, box=None):
        """ui.json's whatsNewSeen, as What's new's Close keeps it (the theme with it), written whole."""
        path = os.path.join((box or self.box).state, "ui.json")
        try:
            with open(path) as source:
                ui = json.load(source)
        except FileNotFoundError:
            ui = {}
        with open(path + ".tmp", "w") as out:
            json.dump(dict(ui, whatsNewSeen=version), out)
        os.replace(path + ".tmp", path)

    def after_update(self, page, seen, shows, box=None):
        """The page as after an update from `seen`, once its data says whether What's new shows by itself (a read
        from before a Save would say the old value); a read still on its way is dropped, as a control's press drops it."""
        page.wait(f"load().then(() => (state.update.showWhatsNew !== false) === {json.dumps(shows)})")
        self.seen(seen, box)
        page.js("acted++; versionNoted = false; load()")

    # the app's window (its told list) and the page's report to Errors (kept here, not sent: other tests read Errors)
    START_FAKES = ("window.told = []; window.webkit = {messageHandlers: {app: {postMessage: m => told.push(m)}}};"
                   " window.reported = []; const realFetch = window.fetch;"
                   " window.fetch = (url, options) => String(url).startsWith('/api/page-error')"
                   " ? (reported.push(JSON.parse(options.body)), Promise.resolve(new Response('{}')))"
                   " : !String(url).startsWith('/api/status') ? realFetch(url, options)"
                   " : window.blockStatus ? new Promise(() => {})"
                   " : window.badStatus ? Promise.resolve(new Response('{\"configured\": true, \"repos\": 5}')) : realFetch(url, options);")

    def start_line(self, page):
        page.wait("!document.getElementById('cover').hidden && !document.getElementById('coverReload').hidden")
        return page.js("[document.getElementById('coverLine').textContent, document.getElementById('coverReload').textContent,"
                       " document.getElementById('coverSpin').hidden, told, reported.map(r => [r.message, r.page])]")

    def test_a_page_error_in_render_says_it_is_the_pages_and_a_failed_read_still_says_the_server_stopped(self):
        """Bug: "A page error says it is one, not "Dashboard server stopped"" (2026-10-20): render() threw with both
        servers up and load()'s catch took it for a lost server. A render that throws shows the page's own words and
        reports it to Errors; a read that fails still says the server stopped."""
        page = self.page(before=self.START_FAKES, ready="typeof load === 'function' && !!state")
        page.js("window.realRender = render; window.render = () => { throw new TypeError('x is undefined'); }; acted++; 0")
        page.wait("load().then(() => document.getElementById('banner').textContent.startsWith('This page hit an error'))")
        self.assertEqual(page.js("[document.getElementById('banner').textContent, serverDown, reported.map(r => r.message)]"),
                         ["This page hit an error: x is undefined. Errors has it", False, ["x is undefined"]])
        page.js("window.render = realRender; window.fetch = () => Promise.reject(new Error('down')); 0")
        page.wait("load().then(() => serverDown)")
        self.assertTrue(page.js("document.getElementById('banner').textContent.startsWith('Dashboard server stopped')"))

    def test_a_page_that_cannot_start_says_so_reports_it_and_tells_the_app(self):
        """The maintainer, on a grey window with "…" in the chip: "there should be something informing the user (me) of
        a problem". v1.62.0's page died at its first line on a server from before (whileShown is not defined): the
        start guard, a script of its own before every other, says it over the grey cards with Reload, reports it to
        Errors and tells the app's window."""
        broken = "Object.defineProperty(window, 'whileShown', {value: 0, writable: false, configurable: false});"
        page = self.page(before=self.START_FAKES + broken, ready="document.readyState === 'complete'")
        line, button, spin, told, reported = self.start_line(page)
        self.assertRegex(line, r"^The page could not start: .*whileShown")
        self.assertEqual((button, spin, told[-1]["pageFailed"] in line), ("Reload", True, True))
        self.assertEqual(len(reported), 1, "one report, the first cause")
        self.assertEqual(reported[0][1], "dashboard")
        self.assertNotIn("page-started", told)

    def test_a_page_whose_frame_cannot_draw_still_says_so(self):
        """The page's frame is a component (ui/shell/): when the components' script fails, there is no cover to put the
        line on; the start guard puts it alone at the top of the page, with Reload, and reports it."""
        broken = "Object.defineProperty(window, 'pageShell', {value: 0, writable: false, configurable: false});"
        page = self.page(before=self.START_FAKES + broken, ready="!!document.getElementById('startFailed')")
        line, button, reported = page.js("[document.getElementById('startFailed').firstChild.textContent,"
                                         " document.getElementById('startReload').textContent, reported.map(r => r.message)]")
        self.assertTrue(line.startswith("The page could not start: "), line)
        self.assertEqual((button, len(reported)), ("Reload", 1))
        self.assertIsNone(page.js("document.getElementById('cover')"))

    def test_a_first_render_that_fails_keeps_the_start_line(self):
        """Its data came, and drawing it threw: the line stays, also when the cover's own timer draws it again."""
        page = self.page(before=self.START_FAKES + "window.badStatus = true;", ready="document.readyState === 'complete'")
        line, _, _, told, _ = self.start_line(page)
        self.assertTrue(line.startswith("The page could not start: "), line)
        self.assertIsNone(self.box.within(lambda: page.js("document.getElementById('coverReload').hidden"), 3))
        self.assertNotIn("page-started", told)

    def test_a_page_with_no_data_after_10_s_says_so_and_a_page_that_starts_tells_the_app(self):
        page = self.page(before=self.START_FAKES)
        self.assertEqual(page.js("[told.filter(m => m === 'page-started').length, $('coverReload').hidden, reported]"),
                         [1, True, []])
        page = self.page(before=self.START_FAKES + "window.blockStatus = true;", ready="document.readyState === 'complete'")
        line, _, _, told, reported = self.start_line(page)   # 10 s with no answer to its first read
        self.assertEqual(line, "The page could not start: no data 10 s after opening")
        self.assertEqual(([m for m in told if "painted" not in m], reported),
                         ([{"pageFailed": "no data 10 s after opening"}], [["no data 10 s after opening", "dashboard"]]))

    def test_an_update_says_the_app_restarts_and_then_what_it_brought(self):
        """Item: while an update of the app installs, a line over the cards says "Updating to v… · the app restarts
        by itself to finish" (a git checkout's: none); after it, What's new opens by itself, once, with every release
        since the version the page last showed: not on a plain reload, not while it installs, never in a page that
        had no version before. Close marks it seen. The server's sections are this checkout's own CHANGELOG.md, which
        has no "Unreleased" right after a release: an update is from one of its releases, never from a version the
        test assumes (since the running one or "v9.9.8": nothing then)."""
        self.seen("v0.0.1")                                 # kept by pr-watch: a page with no storage of its own (as on a
        page = self.page(before=STORAGE_OFF)                # new port) knows it
        version = page.js("state.update.version")
        page.wait(self.WN_OPEN)
        since = page.js("fetch('/api/whatsnew' + Q + '&since=v0.0.1').then(r => r.json()).then(d => d.entries.map(e => e.title))")
        self.assertGreater(len(since), 1, "an update that jumped releases: each of them")
        earlier = since[-1]                                # a release before the running one: what an update came from
        self.assertEqual(page.js("[...$('dlgBody').querySelectorAll('.entry .etitle')].map(e => e.textContent)"), since)
        self.assertIn("from v0.0.1", page.js("$('dlgSub').textContent"))
        self.assertEqual(page.js("[$('toast').classList.contains('show'), $('wnOff').checked, document.activeElement.textContent]"),
                         [False, False, "Close"], "in place of the toast; the box unchecked")
        self.assertEqual(self.ui()["whatsNewSeen"], "v0.0.1", "seen only once closed")
        page.click("#dlgB1")
        self.box.wait_for(lambda: self.ui()["whatsNewSeen"] == version)
        page.js("location.reload()")                       # a plain reload: nothing
        page.wait("document.querySelectorAll('.card').length > 0 && versionNoted")
        self.assertFalse(page.js("$('dialog').classList.contains('open') || $('toast').classList.contains('show')"))
        # while it installs: the line over the cards, and What's new only once it is done
        self.seen(earlier)
        page.js("window.craft = null; const real = window.fetch; window.fetch = async (url, opts) => {"
                " if (!String(url).startsWith('/api/status') || !window.craft) return real(url, opts);"
                " const data = window.craft(await (await real(url, opts)).json());"
                " return new Response(JSON.stringify(data), {status: 200, headers: {'Content-Type': 'application/json'}}); }; 0")
        page.js("acted++; versionNoted = false; window.craft = d => (d.update = Object.assign(d.update, {version: 'v9.9.9',"
                " installing: {version: 'v9.9.9', app: true, at: new Date().toISOString()}}), d); load()")
        page.wait("!$('cover').hidden")
        self.assertEqual(page.js("[$('coverLine').textContent, $('coverSub').textContent, !$('coverSpin').hidden, $('coverRetry').hidden]"),
                         ["Updating to v9.9.9", "the app restarts by itself to finish", True, True])
        self.assertTrue(page.js("installWatch > 0"), "read again in 2 s while it installs")
        self.assertEqual(page.js("[$('dialog').classList.contains('open'), versionNoted]"), [False, False])
        page.js("window.craft = d => (d.update = Object.assign(d.update, {version: 'v9.9.9', installing: null}), d); load()")
        page.wait("$('cover').hidden && " + self.WN_OPEN)
        self.assertIn("Updated to v9.9.9", page.js("$('dlgSub').textContent"))
        page.click("#dlgB1")
        self.box.wait_for(lambda: self.ui()["whatsNewSeen"] == "v9.9.9")
        # an error toast stays: What's new comes once it is closed
        self.seen(earlier)
        page.wait(f"load().then(() => state.whatsNewSeen === {json.dumps(earlier)})")
        page.js("versionNoted = false; toast('Updated, but re-applying it failed', true); noteVersion(); 0")
        self.assertEqual(page.js("[$('toastText').textContent, versionNoted, $('dialog').classList.contains('open')]"),
                         ["Updated, but re-applying it failed", False, False])
        page.click("#toastClose")
        page.wait(self.WN_OPEN)
        page.click("#dlgB1")
        # a git checkout's update: no line over the cards
        page.js("window.craft = d => (d.update = Object.assign(d.update, {installing: {version: 'v9.9.10', app: false,"
                " at: new Date().toISOString()}}), d); load()")
        page.wait("state.update.installing && state.update.installing.version === 'v9.9.10'")
        self.assertTrue(page.js("$('cover').hidden"))
        self.assertEqual(page.errors(), [])

    def test_whats_new_after_an_update_waits_for_settings_and_never_opens_in_the_panel(self):
        """It never jumps in front of your work: with Settings open it waits until Settings closes; the menu-bar
        panel never opens it (and leaves it for the dashboard); with nothing seen and no update since, nothing opens."""
        self.seen("v0.0.1")
        page = self.page(f"{self.url}#settings")
        page.wait("cfgLoaded && state && state.update")
        page.js("load().then(() => 0)")
        self.assertEqual(page.js("[$('dialog').classList.contains('open'), versionNoted]"), [False, False], "waits while Settings is open")
        self.assertEqual(self.ui()["whatsNewSeen"], "v0.0.1")
        page.click("#cfgClose")
        page.wait(self.WN_OPEN)
        page.js("ask({title: 'Another', buttons: [{label: 'OK', value: 'ok'}], focus: 'ok'}); 0")   # e.g. the app's menu: #update
        self.assertEqual(page.js("$('dlgTitle').textContent"), "Another")
        self.box.wait_for(lambda: self.ui()["whatsNewSeen"] == page.js("state.update.version"))   # replaced: seen all the same
        page.click("#dlgB0")
        self.seen("v0.0.1")
        panel = self.panel()
        panel.js("noteVersion(); 0")
        self.assertEqual(panel.js("[$('dialog').classList.contains('open'), $('toast').classList.contains('show')]"), [False, False])
        self.assertEqual(self.ui()["whatsNewSeen"], "v0.0.1")
        os.remove(os.path.join(self.box.state, "ui.json"))   # a new install: nothing seen, no update in actions.log
        fresh = self.page()
        fresh.wait("versionNoted")
        self.assertFalse(fresh.js("$('dialog').classList.contains('open') || $('toast').classList.contains('show')"))
        self.assertEqual(self.ui(), {}, "nothing written")
        for one in (page, panel, fresh):
            self.assertEqual(one.errors(), [])

    def test_earlier_releases_and_an_update_row_open_their_release(self):
        """The maintainer: "I can see only the last release changelog", "I can't even click on recent update and see
        the changelog". What's new ends with Earlier releases, five more a press; an update's row in Recent (and in
        Activity) opens What's new at the release it went to."""
        page = self.page()
        titles = "[...$('dlgBody').querySelectorAll('.entry .etitle')].map(e => e.textContent)"
        page.click("#versionBtn")                          # by hand: the running one's, then Earlier releases
        page.wait(self.WN_OPEN + " && !!$('dlgBody').querySelector('.earlier')")
        first = page.js(titles)
        older = page.js(f"api.get('/api/whatsnew', {{before: {json.dumps(first[-1])}}}).then(d => d.entries.map(e => e.title))")
        self.assertEqual(len(older), 5)
        page.click("#dlgBody .earlier")
        page.wait(f"{titles}.length === {len(first) + 5}")
        self.assertEqual(page.js(titles), first + older)
        self.assertTrue(page.js("!!$('dlgBody').querySelector('.earlier')"), "more after them: the button stays")
        page.key("Escape", 27)
        page.wait("!$('dialog').classList.contains('open')")
        line = "pr-watch auto-updated v1.62.1 -> v1.63.0 (app): swapped"
        page.js(f"state.timeline.unshift({{at: new Date().toISOString(), kind: 'update', text: {json.dumps(line)},"
                " short: 'Updated', repo: null, number: null, url: null}); recentPage = 1; renderTimeline(); 0")
        self.assertEqual(page.js("[$('timeline').querySelector('[data-release]').dataset.release,"
                                 " $('timeline').querySelector('[data-release]').title]"), ["v1.63.0", "What's new in v1.63.0"])
        page.click("#timeline [data-release]")
        page.wait(self.WN_OPEN + f" && {titles}.length > 0")
        self.assertIsNone(self.box.within(lambda: not page.js("$('dlgSub').textContent.startsWith('Release v1.63.0')"), 1),
                          "the row's click only: #whatsnew's route does not replace it")
        self.assertEqual(page.js(f"[{titles}[0], $('dlgSub').textContent.startsWith('Release v1.63.0')]"), ["v1.63.0", True])
        page.key("Escape", 27)
        self.assertEqual(page.js(f"activityTab.row({{at: new Date().toISOString(), kind: 'update', text: 'Updated',"
                                 f" detail: {json.dumps(line)}}}).match(/data-release=\"([^\"]+)\"/)[1]"), "v1.63.0")
        self.assertEqual(page.errors(), [])

    def test_a_long_test_name_wraps_inside_whats_new_earlier_releases_and_the_update_dialog(self):
        """The maintainer: "would be nice to wrap words here, fixed popup width afterall", "I don't want vertical
        scrolling, it's weird how it wraps". A note's 90-character test name has no space, as code or as plain text
        (older notes): it breaks onto the next line inside the note, and the dialog keeps its width with no sideways
        scroll, in Earlier releases too. So does a commit's title in the update dialog."""
        name = "test_a_features_file_runs_its_own_tests_its_old_module_those_that_import_it_and_the_guards"
        self.assertEqual(len(name), 90)
        release = lambda title: {"title": title, "version": title, "date": "2026-10-09", "lines": [], "parts": [
            {"title": "A change", "lines": [f"- **Fixed** The suite ran `{name}` twice.", f"- **Fixed** {name} failed now and then."]}]}
        page = self.page()
        page.js("api.get = (real => (path, params) => path !== '/api/whatsnew' ? real.call(api, path, params)"
                f" : Promise.resolve(params.before ? {{ok: true, entries: [{json.dumps(release('v1.0.1'))}], more: false}}"
                f" : {{ok: true, entries: [{json.dumps(release('v1.0.2'))}], more: true}}))(api.get);"
                " showWhatsNew({at: 'v1.0.2'}); 0")
        page.wait(self.WN_OPEN + " && !!$('dlgBody').querySelector('.earlier')")
        # [no sideways scroll, per note or commit: [its text inside its row, a code span on two lines inside the row]]
        fits = ("[$('dlgBody').scrollWidth === $('dlgBody').clientWidth, [...$('dlgBody').querySelectorAll('li')].map(li => {"
                " const text = li.querySelector('.text'), code = li.querySelector('code'), row = li.getBoundingClientRect().right + 0.5;"
                " return [text.getBoundingClientRect().right <= row,"
                " !code || code.getClientRects().length > 1 && code.getBoundingClientRect().right <= row]; })]")
        fit = [True, True]
        self.assertEqual(page.js(fits), [True, [fit] * 2], "What's new")
        page.click("#dlgBody .earlier")
        page.wait("$('dlgBody').querySelectorAll('.entry').length === 2")
        self.assertEqual(page.js(fits), [True, [fit] * 4], "Earlier releases")
        page.key("Escape", 27)
        page.wait("!$('dialog').classList.contains('open')")
        commits = json.dumps([{"sha": "def5678", "title": name}])
        # the update dialog: the commits as its "Changes" (no release notes), then under the notes in "All 1 commit"
        for changes, rows in (([], 1), ([release("v1.0.2")], 3)):
            page.js("state.update = Object.assign({}, state.update, {version: 'v1.0.0', newVersion: 'v1.0.2', behind: 1,"
                    f" ahead: 0, dirty: [], autoWait: null, autoResult: null, changes: {json.dumps(changes)}, commits: {commits}}});"
                    " showUpdate(); $('dlgBody').querySelectorAll('details').forEach(d => d.open = true); 0")
            page.wait("$('dialog').classList.contains('open') && $('dlgTitle').textContent === 'Update available'")
            self.assertEqual(page.js(fits), [True, [fit] * rows], f"the update dialog, {rows} rows")
            page.key("Escape", 27)
            page.wait("!$('dialog').classList.contains('open')")
        self.assertEqual(page.errors(), [])

    def test_dont_show_after_updates_gives_the_short_note_and_settings_turns_it_back(self):
        """The opened-by-itself What's new has "Don't show this after updates" left of Close, with a "?" whose
        tooltip says how to turn it back on (hover, Tab, tap). Checked and closed: update_show_whats_new false, and
        the next update shows the short note. Opened by hand: no box. Settings → Updates turns it back on; Beta
        updates there, off by default, saves with it."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.seen("v0.0.1", box)
        page = self.page(f"{base}/?t={token}", box=box)
        page.wait(self.WN_OPEN)
        back = "To turn it back on: Settings → Updates → Show What's new after an update."
        self.assertEqual(page.js("[$('wnOff').closest('label').textContent.trim(), $('wnHelp').getAttribute('aria-label'),"
                                 " $('wnHelp').querySelector('.qtip').textContent, getComputedStyle($('wnHelp').querySelector('.qtip')).display]"),
                         ["Don't show this after updates", back, back, "none"])
        page.key("Tab", 9, shift=True)                     # from Close, one back: the "?"
        self.assertEqual(page.js("[document.activeElement.id, getComputedStyle($('wnHelp').querySelector('.qtip')).display]"),
                         ["wnHelp", "block"], "reachable by Tab, its tooltip shown")
        page.click("#wnOff")
        page.click("#dlgB1")
        page.wait("$('toastText').textContent.startsWith(\"What's new will not open\")")
        with open(box.config) as source:
            self.assertIs(json.load(source)["update_show_whats_new"], False)
        self.after_update(page, "v0.0.2", shows=False, box=box)
        page.wait("versionNoted && $('toastText').textContent.startsWith('Updated to')")
        self.assertEqual(page.js("[$('toastText').textContent, $('toastAct').textContent, $('dialog').classList.contains('open')]"),
                         ["Updated to " + page.js("state.update.version"), "What's new", False])
        page.click("#versionBtn")                          # by hand: no box
        page.wait(self.WN_OPEN)
        self.assertEqual(page.js("[!!$('wnOff'), !!$('wnHelp'), $('dlgFoot').querySelector('.left').textContent.startsWith('Last looked') ||"
                                 " $('dlgFoot').querySelector('.left').textContent.startsWith('Not checked')]"), [False, False, True])
        page.click("#dlgB1")
        page.click("#gearBtn")
        page.wait("cfgLoaded && !!document.getElementById('f_update_show_whats_new')")
        self.assertFalse(page.js("$('f_update_show_whats_new').checked"))
        self.assertFalse(page.js("$('f_update_beta').checked"), "Beta updates: off by default")
        page.click("#f_update_show_whats_new")
        page.click("#f_update_beta")
        page.click("#cfgSave")
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual((saved["update_show_whats_new"], saved["update_beta"]), (True, True))
        self.after_update(page, "v0.0.3", shows=True, box=box)
        page.wait(self.WN_OPEN)
        self.assertEqual(page.errors(), [])

    def test_a_grey_page_says_why_over_the_cards(self):
        """Item: every card grey, the chip "OK · 2 min ago · data from 17:39", and nothing said why (a read of GitHub
        ran past the 2 min limit). Over both columns, blurred, a line says why, only when something is wrong: the check
        could read no repo (with Retry, which is Check now), a server that restarts or stopped; never a check that runs
        (the maintainer: "everytime I open the app it's blurring my UI"). It goes the moment fresh data comes. The server's
        answers are crafted in the page (its fetch), the rest of each answer is the server's own."""
        page = self.page()
        page.local("Asia/Tokyo")
        page.js("window.craft = null; window.asked = []; const real = window.fetch; window.fetch = async (url, opts) => {"
                " if (!String(url).startsWith('/api/status') || !window.craft) return real(url, opts);"
                " window.asked.push(String(url)); if (window.craft === 'down') throw new TypeError('Failed to fetch');"
                " const data = window.craft(await (await real(url, opts)).json());"
                " return new Response(JSON.stringify(data), {status: 200, headers: {'Content-Type': 'application/json'}}); }; 0")
        now = datetime.now(timezone.utc).replace(microsecond=0)
        iso = lambda moment: moment.strftime("%Y-%m-%dT%H:%M:%SZ")   # noqa: E731
        read = now - timedelta(minutes=3)
        hhmm = read.astimezone(timezone(timedelta(hours=9))).strftime("%H:%M")

        def cover(craft):                                 # the page's next answer; the cover it shows then
            page.js(f"window.craft = {craft}; load()")
            return page.js("({shown: !$('cover').hidden, line: $('coverLine').textContent, sub: $('coverSub').textContent,"
                           " spin: !$('coverSpin').hidden, retry: !$('coverRetry').hidden, log: !$('coverLog').hidden,"
                           " grey: document.body.classList.contains('stale')})")
        self.assertFalse(page.js("!$('cover').hidden"), "fresh data: no cover")
        checking = "d => Object.assign(d, {{fetchedAt: '{at}', watcher: Object.assign(d.watcher, {{checking: true}})}})"
        for since in (now - timedelta(seconds=20), now - timedelta(minutes=10)):   # a check, a slow one
            shown = cover(checking.format(at=iso(read)).replace("checking: true", f"checking: true, startedAt: '{iso(since)}'"))
            self.assertEqual((shown["shown"], shown["grey"]), (False, False),
                             "a check that runs never covers or greys the cards: the chip says it")
        offline = (" repos: d.repos.map(r => Object.assign(r, {error: 'dial tcp: i/o timeout', errorKind: 'offline', stale: true})),"
                   f" github: {{kind: 'offline', hosts: ['github.example.com'], repos: [], every: true, detail: '', asOf: '{iso(read)}'}}")
        shown = cover(f"d => Object.assign(d, {{watcher: Object.assign(d.watcher, {{checking: false, interval: 60}}), {offline}}})")
        self.assertEqual((shown["line"], shown["spin"], shown["retry"], shown["grey"]),
                         ("Can't reach github.example.com · VPN or network?", False, True, True))
        self.assertEqual(shown["sub"], f"checked again at the next check · last read {hhmm} (3 min ago)")
        page.js("window.checked = 0; window.checkNow = () => { window.checked += 1; }; $('coverRetry').click(); 0")
        self.assertEqual(page.js("window.checked"), 1, "Retry is Check now: the watcher checks again")
        self.assertEqual(page.js("[$('coverSub').textContent, !$('coverSpin').hidden]"), ["Checking…", True],
                         "Retry: Checking… until an answer comes")
        page.js("coverPressedAt = 0; 0")                  # the answer came
        shown = cover(f"d => Object.assign(d, {{watcher: Object.assign(d.watcher, {{checking: false, interval: 0}}), {offline}}})")
        self.assertEqual(shown["sub"], f"press Check now · last read {hhmm} (3 min ago)", "Manual")
        shown = cover(f"d => Object.assign(d, {{watcher: Object.assign(d.watcher, {{checking: true}}), {offline}}})")
        self.assertEqual((shown["sub"], shown["spin"]), (f"checking again now · last read {hhmm} (3 min ago)", True))
        self.assertNotIn("Reading GitHub", page.js("document.body.innerText"))
        shown = cover("'down'")
        self.assertEqual((shown["line"], shown["spin"], shown["log"]), ("The dashboard is restarting…", True, False))
        self.assertTrue(page.wait("$('coverLine').textContent === 'The dashboard is restarting…' && (downSince -= 31000) && (renderCover(), $('coverLine').textContent === 'The dashboard stopped')"))
        self.assertFalse(page.js("!$('coverLog').hidden"), "Open the log: only in the app, which can open the file")
        # over both columns, blurred: the header, the controls and the tabs row stay usable; the box in the middle
        box = page.js("(() => { const c = $('cover').getBoundingClientRect(), p = $('prs').getBoundingClientRect(),"
                      " s = document.querySelector('.side').getBoundingClientRect(), x = document.querySelector('.coverbox').getBoundingClientRect(),"
                      " t = document.querySelector('.tabrow').getBoundingClientRect(), b = $('runBtn'), r = b.getBoundingClientRect(),"
                      " cs = getComputedStyle($('cover')), blur = cs.backdropFilter || cs.webkitBackdropFilter,"
                      " card = document.querySelector('#prs .card, #prs .row, #repoList .repo-line');"
                      " return {prs: c.left <= p.left && c.right >= p.right && c.top <= p.top && c.bottom >= p.bottom,"
                      " side: c.left <= s.left && c.right >= s.right && c.top <= s.top && c.bottom >= s.bottom,"
                      " below: c.top >= t.bottom && c.top > r.bottom, centred: Math.abs((x.left + x.right) - (c.left + c.right)) <= 2,"
                      " inside: x.top >= c.top && x.bottom <= c.bottom, blur, card: !!card,"
                      " grey: !!card && getComputedStyle(card.closest('.card, .row, .repos')).filter !== 'none',"
                      " control: document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) === b}; })()")
        self.assertEqual(box, {"prs": True, "side": True, "below": True, "centred": True, "inside": True, "blur": "blur(3px)",
                               "card": True, "grey": False, "control": True})
        self.assertEqual(page.js("[$('prs').closest('[inert]') !== null, document.querySelector('.side').closest('[inert]') !== null]"),
                         [True, True], "Tab does not reach the blurred cards")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 390 ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        phone = page.js("(() => { const c = $('cover').getBoundingClientRect(), p = $('prs').getBoundingClientRect(),"
                        " s = document.querySelector('.side').getBoundingClientRect(), x = document.querySelector('.coverbox').getBoundingClientRect();"
                        " return {both: c.top <= p.top && c.bottom >= s.bottom && s.top > p.top, fits: x.left >= 0 && x.right <= innerWidth,"
                        " sideways: document.documentElement.scrollWidth > innerWidth}; })()")
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(phone, {"both": True, "fits": True, "sideways": False}, "a phone: one column, the box on the screen")
        shown = cover("d => d")                           # fresh data: the cover goes at once
        self.assertEqual((shown["shown"], shown["grey"]), (False, False))
        self.assertEqual(page.js("[document.body.classList.contains('covered'), $('prs').closest('[inert]') !== null]"), [False, False])
        page.js("window.craft = null; 0")
        self.assertEqual(page.errors(), [])

    def test_coming_back_to_the_window_never_blurs_the_cards(self):
        """Item: "everytime I open the app it's blurring my UI": back after a minute away, the cards counted as stale and
        the grey cover sat over them for the ~15 s of the read the return started. Now the cards are what the last check
        read: back at the window they stay sharp, also while a check runs (the chip says checking now), and they redraw
        when it ends. The page is hidden and shown as the app's window is; its answers are crafted in the page (its
        fetch): cards from a check 5 min ago, then a check that runs, then its end."""
        page = self.page()
        page.wait("document.querySelectorAll('.card').length > 0 && $('cover').hidden")
        old = (datetime.now(timezone.utc) - timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ")
        page.js("window.craft = null; const real = window.fetch; window.fetch = async (url, opts) => {"
                " if (!String(url).startsWith('/api/status') || !window.craft) return real(url, opts);"
                " const data = window.craft(await (await real(url, opts)).json());"
                " return new Response(JSON.stringify(data), {status: 200, headers: {'Content-Type': 'application/json'}}); };"
                " window.away = false; Object.defineProperty(document, 'hidden', {configurable: true, get: () => window.away});"
                " window.blurred = 0; new MutationObserver(() => { if (!$('cover').hidden || document.body.classList.contains('stale'))"
                " blurred++; }).observe(document.body, {attributes: true, subtree: true, attributeFilter: ['hidden', 'class']}); 0")
        page.js("away = true; document.dispatchEvent(new Event('visibilitychange')); 0")   # away: nothing runs
        page.js(f"window.craft = d => Object.assign(d, {{fetchedAt: '{old}',"
                " watcher: Object.assign(d.watcher, {interval: 60, off: null, running: true, checking: true})}); 0")
        page.js("away = false; document.dispatchEvent(new Event('visibilitychange')); 0")   # back: its stream, one read
        said = "($('chipText').textContent + ' ' + $('chipNext').textContent)"
        page.wait(f"state.fetchedAt === '{old}' && {said}.includes('checking now')")
        self.assertEqual(page.js(f"[!$('cover').hidden, document.body.classList.contains('stale'), {said}.includes('data from'), blurred]"),
                         [False, False, False, 0], "sharp while the check runs; the chip says checking now")
        page.js("window.craft = d => Object.assign(d, {watcher: Object.assign(d.watcher, {checking: false, asked: false,"
                " lastEnd: new Date().toISOString()})}); load()")   # it ends: the next one is a minute away
        page.wait("state.fetchedAt !== " + json.dumps(old))
        self.assertEqual(page.js(f"[!$('cover').hidden, document.body.classList.contains('stale'), {said}.includes('checking now'), blurred]"),
                         [False, False, False, 0])
        page.js("window.craft = null; 0")
        self.assertEqual(page.errors(), [])

    def test_the_header_names_the_watch_owner_only_while_its_heartbeat_is_fresh(self):
        box = Sandbox()                                   # its own server, on a clock the test moves (PR_WATCH_NOW)
        self.addCleanup(box.close)
        beat = datetime.now(timezone.utc).replace(microsecond=0) - timedelta(minutes=10)
        clock, owner = os.path.join(box.tmp, "now"), os.path.join(box.state, "watch-owner.json")

        def now(after):
            set_clock(clock, beat + after)
        now(timedelta(minutes=1))
        session, heartbeat = "5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b", beat.strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(owner, "w") as out:
            json.dump({"session": session, "pid": 4242, "heartbeat": heartbeat}, out)
        proc, base, token = box.start_server(env={"PR_WATCH_NOW": clock})
        page = self.page(f"{base}/?t={token}", box=box)
        line = "[document.getElementById('owner').textContent, document.getElementById('owner').title]"
        seen = page.js(f"when('{heartbeat}')")
        detail = f"Session {session}, pid 4242, last heartbeat {seen}"
        self.assertEqual(page.js(line), ["Watched by session 5e55a0b1", detail])
        now(timedelta(minutes=3, seconds=1))
        page.js("load()")
        self.assertEqual(page.js(line), [f"Nobody is watching\n(last seen {seen})", detail])
        os.remove(owner)
        page.js("load()")
        self.assertEqual(page.js(line), ["Nobody is watching", "No coding-agent session follows the events"])
        self.assertEqual(page.errors(), [])

    def test_the_hours_in_the_check_menu_say_when_it_runs_and_save(self):
        """The working hours live in the picker's menu, not the control bar: the bar reads Check now | the picker …
        | Power. Outside the hours the picker says the after-hours interval in a night tint, and Automatic review's
        hover says "waits until tomorrow 08:00". The times save on Enter or leaving the field; a wrong one is refused
        and goes back; Escape puts back a time typed and not saved."""
        box = Sandbox()                                   # its own server, on a clock the test sets, in one time zone
        self.addCleanup(box.close)
        box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        clock = os.path.join(box.tmp, "now")
        set_clock(clock, "2026-09-25T12:30:00Z")          # 21:30 in Tokyo
        proc, base, token = box.start_server(env={"PR_WATCH_NOW": clock, "TZ": "Asia/Tokyo"})
        page = self.page(f"{base}/?t={token}", box=box)
        shown = "[$('pmFrom').value, $('pmTo').value, ($('autoSw').title.match(/waits until .*/) || [''])[0]]"
        self.assertEqual(page.js("[[...$('controls').querySelectorAll('input')].every(i => $('everyMenu').contains(i)), $('everyMenu').contains($('pmFrom')),"
                                 " [...$('controls').children].map(e => e.id || e.className)]"),
                         [True, True, ["runBtn", "everyPick"]],
                         "the header: Check now, the picker; the hours are in the picker's menu")
        self.assertEqual(page.js("[$('everyBtn').textContent, $('everyBtn').classList.contains('night'), !!$('everyBtn').querySelector('svg.moon')]"),
                         ["1h between checks", True, False], "outside the hours: the after-hours interval, plain, in a night tint")
        self.assertIn("After hours until tomorrow 08:00", page.js("$('everyBtn').title"))
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")

        def saved():
            with open(box.config) as source:
                return json.load(source)["working_hours"]

        def toast():
            text = page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent")
            bad = page.js("document.getElementById('toast').classList.contains('bad')")
            page.js("document.getElementById('toast').className = 'toast'")
            return text, bad

        def type_in(field, text, commit):                  # what a person does: select, type, then Enter or Tab away
            page.js(f"document.getElementById('{field}').focus(); document.getElementById('{field}').select()")
            page.call("Input.insertText", {"text": text})
            if commit == "Enter":
                page.key("Enter", 13)
            else:
                page.js(f"document.getElementById('{field}').blur()")
        self.assertEqual(page.js(shown), ["08:00", "19:00", "waits until tomorrow 08:00"])
        self.assertIsNone(page.js("document.querySelector('#everyMenu .pm-off')"), "no state word in the menu")
        card = page.js("[...document.querySelectorAll('.card')].find(c => c.textContent.includes('#215')).textContent")
        self.assertIn("notify only (outside 08:00–19:00)", card)
        type_in("pmTo", "22:00", "Enter")
        self.assertEqual(toast(), ("Working hours: 08:00–22:00 (active now)", False))
        self.assertEqual(saved(), {"on": True, "from": "08:00", "to": "22:00"})
        self.assertEqual(page.js(shown), ["08:00", "22:00", ""])
        self.assertEqual(page.js("[$('everyBtn').textContent, $('everyMenu').hidden]"), ["1m between checks", False],
                         "inside the hours the picker says the interval; the menu stays open")
        type_in("pmFrom", "25:00", "Tab")
        self.assertEqual(toast(), ("Not saved: 25:00 is not a time of day, 24 h (HH:MM, e.g. 08:00)", True))
        self.assertEqual(saved(), {"on": True, "from": "08:00", "to": "22:00"}, "a wrong time writes nothing")
        self.assertEqual(page.js(shown), ["08:00", "22:00", ""], "the field shows the hours in force again")
        type_in("pmTo", "24:00", "Enter")                   # Enter: the field keeps the focus
        self.assertEqual(toast(), ("Not saved: 24:00 is not a time of day, 24 h (HH:MM, e.g. 08:00)", True))
        self.assertEqual(page.js("[document.activeElement.id, document.activeElement.value]"), ["pmTo", "22:00"],
                         "back to the hours in force while it still has the focus")
        page.js("document.activeElement.focus(); document.activeElement.value = '06:00'; 0")
        page.key("Escape", 27)                             # typed, not saved: put back, the menu closes, nothing saved
        self.assertEqual(page.js("[$('pmTo').value, $('everyMenu').hidden, document.activeElement.id]"), ["22:00", True, "everyBtn"])
        self.assertEqual(saved(), {"on": True, "from": "08:00", "to": "22:00"})
        self.assertEqual(page.js("['08:00 19:00', '08:30 19:00', '09:00 09:00'].map(t => { const [from, to] = t.split(' ');"
                                 " return hoursSplit({on: true, from, to}); })"), [True, True, False], "all day: one list")
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        page.js("load()")                                 # a read of the page leaves a field being typed in alone
        page.js("document.getElementById('pmFrom').focus(); document.getElementById('pmFrom').value = '09:'")
        page.js("load()")
        self.assertEqual(page.js("document.getElementById('pmFrom').value"), "09:")
        page.js("document.getElementById('pmFrom').value = '08:00'; document.activeElement.blur()")
        page.click("#gearBtn")                            # Settings shows the same hours and saves them the same way
        page.wait("cfgDrawn && !!document.getElementById('f_working_hours_from')")
        self.assertEqual(page.js("['f_working_hours_from', 'f_working_hours_to'].map(id => document.getElementById(id).value)"),
                         ["08:00", "22:00"])
        self.type_in(page, "f_working_hours_to", "7pm")
        page.click("#cfgSave")
        self.assertEqual(page.wait("document.querySelector('#cfgForm .bad .err') && document.querySelector('#cfgForm .bad .err').textContent"),
                         "a time of day, 24 h (HH:MM, e.g. 08:00)")
        self.type_in(page, "f_working_hours_to", "")   # empty: the default
        page.click("#cfgSave")
        self.saved_and_closed(page)
        self.assertEqual(saved(), {"on": True, "from": "08:00", "to": "19:00"})
        page.wait("document.getElementById('pmTo').value === '19:00'")
        self.assertEqual(page.js(shown), ["08:00", "19:00", "waits until tomorrow 08:00"])
        setup = self.page(f"{base}/setup?t={token}", box=box,     # the setup page's Options step shows them too
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = 2; render()")
        self.assertEqual(setup.js("['hoursFrom', 'hoursTo'].map(id => [document.getElementById(id).value, document.getElementById(id).placeholder])"),
                         [["08:00", "08:00"], ["19:00", "19:00"]])
        setup.js("(f => { f.value = '06:00'; f.dispatchEvent(new Event('input')); })(document.getElementById('hoursTo'))")
        setup.js("(f => { f.value = '22:00'; f.dispatchEvent(new Event('input')); step = 4; render(); })(document.getElementById('hoursFrom'))")
        self.assertIn("automatic review 22:00–06:00", setup.js("document.querySelector('.summary').textContent"))
        self.assertEqual(setup.js("buildConfig().working_hours"), {"on": True, "from": "22:00", "to": "06:00"})
        setup.js("step = 2; render()")
        setup.js("(f => { f.value = '22:00'; f.dispatchEvent(new Event('input')); step = 4; render(); })(document.getElementById('hoursTo'))")
        self.assertIn("automatic review all day", setup.js("document.querySelector('.summary').textContent"),
                      "the same time twice")
        page.click("#autoReview")                         # off: the hours stay (the whole checker's), the picker its tint
        page.wait("state.autoReview.enabled === false")
        self.assertEqual(page.js(shown), ["08:00", "19:00", ""])
        self.assertTrue(page.js("$('everyBtn').classList.contains('night')"))
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_working_hours_are_optional_and_the_pill_serves_both_intervals(self):
        """Outside the working hours the picker says the after-hours interval ("every 1h", no moon, a night tint
        readable in every theme); its menu has the hours on top, then "During hours" and "After hours" rows, each
        with its own in force lit, and a pick in "After hours" writes after_hours_interval. The menu's switch turns
        the hours off at once: "off: the same at any hour" under it in place of the times (one line on a phone), one
        "Check every" row; Settings greys the times, which stay; the setup page has the same switch."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(working_hours={"from": "08:00", "to": "19:00"}))   # saved before the switch: on
        clock = os.path.join(box.tmp, "now")
        set_clock(clock, "2026-09-25T12:30:00Z")          # 21:30 in Tokyo
        proc, base, token = box.start_server(env={"PR_WATCH_NOW": clock, "TZ": "Asia/Tokyo"})
        page = self.page(f"{base}/?t={token}", box=box)

        def saved():
            with open(box.config) as source:
                config = json.load(source)
            return config["working_hours"], config.get("after_hours_interval"), config["check_interval"]

        pill = "[$('everyBtn').textContent, $('everyBtn').classList.contains('night'), !!$('everyBtn').querySelector('svg.moon')]"
        self.assertEqual(page.js(pill), ["1h between checks", True, False])
        self.assertIn("Working hours 08:00–19:00: 1 min between checks · after hours: 1 h between checks", page.js("$('everyBtn').title"))
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            colour, under = page.js("[getComputedStyle($('everyBtn')).color, getComputedStyle($('everyBtn')).backgroundColor]")
            with self.subTest(theme=theme):                # color-mix() reads as "color(srgb 0.8 0.85 0.95)"
                self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        page.js("applyTheme(themeChoice())")
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(page.js("[$('everyMenu').querySelector('.pm-hours').textContent, [...document.querySelectorAll('#everyMenu .pm-head')].map(e => e.textContent)]"),
                         ["Working hours?–", ["During hours", "After hours"]])
        self.assertEqual(page.js("[...document.querySelectorAll('#everyMenu .sel')].map(b => [b.textContent, !!b.dataset.after, b.getAttribute('aria-current')])"),
                         [["1m", False, "true"], ["1h", True, "true"]], "each row's own in force lit")
        self.assertEqual(page.js("[document.querySelectorAll('#everyMenu [role=menuitem]').length, document.activeElement.textContent,"
                                 " document.activeElement.dataset.after]"), [12, "1h", "1"])
        page.click('#everyMenu [data-after="1"][data-every="60"]')
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "after hours: checking every 1 min")
        self.assertEqual(saved(), ({"from": "08:00", "to": "19:00"}, 60, 60), "check_interval untouched")
        self.assertEqual(page.js(pill), ["1m between checks", True, False])
        page.js("document.getElementById('toast').className = 'toast'")
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        page.click("#pmHoursOn")                          # off: always working; the menu stays open
        self.assertEqual(page.js("[document.querySelector('#everyMenu .pm-off').textContent, !!$('pmFrom'), $('everyMenu').hidden]"),
                         ["off: the same at any hour", False, False], "at once")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "Working hours: off, always working")
        self.assertEqual(saved(), ({"on": False, "from": "08:00", "to": "19:00"}, 60, 60), "the times are kept")
        page.wait("!state.watcher.afterHours")
        self.assertEqual(page.js(pill), ["1m between checks", False, False])
        self.assertEqual(page.js("[[...document.querySelectorAll('#everyMenu .pm-head')].map(e => e.textContent), document.querySelectorAll('#everyMenu [role=menuitem]').length]"),
                         [["Time between checks"], 6], "one row")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 390 ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        page.js("closeEveryMenu(false); openEveryMenu(true); 0")   # opened on the phone: it is placed as it opens
        self.assertLess(page.js("document.querySelector('#everyMenu .pm-hours').getBoundingClientRect().height"), 34,
                        "the switch and its words keep to one line")
        self.assertEqual(page.js("(r => [r.left >= 0, r.right <= innerWidth])($('everyMenu').getBoundingClientRect())"), [True, True],
                         "the menu inside the screen")
        page.js("closeEveryMenu(false); $('everyBtn').focus(); 0")   # Tab goes through the menu; leaving it closes it
        page.key("Enter", 13)
        page.wait("!document.getElementById('everyMenu').hidden")
        page.js("$('pmHoursOn').focus(); 0")
        self.assertFalse(page.js("$('everyMenu').hidden"), "the hours' switch takes the focus inside the menu")
        self.assertEqual(page.js("[...$('everyMenu').querySelectorAll('[tabindex=\"0\"]')].map(b => b.textContent)"), ["?", "1m"],
                         "Tab reaches the hours' ? and the list at the one in force")
        page.js("$('gearBtn').focus(); 0")
        self.assertTrue(page.js("$('everyMenu').hidden"), "the focus left the menu: closed")
        page.call("Emulation.clearDeviceMetricsOverride", {})
        page.click("#gearBtn")                            # Settings: the switch off, the times and the after-hours check greyed
        page.wait("cfgDrawn && !!document.getElementById('f_working_hours_on')")
        dim = "['f_working_hours_from', 'f_working_hours_to', 'f_after_hours_interval'].map(id => $(id).closest('.field').classList.contains('dim'))"
        self.assertEqual(page.js("$('f_working_hours_on').checked"), False)
        self.assertEqual(page.js(dim), [True, True, True])
        self.assertEqual(page.js("presetFromConfig(cfgLoaded).hours"), {"from": "", "to": ""},
                         "a preset made from it carries no hours, so applying it leaves theirs")
        self.assertEqual(page.js("dropdown.choices($('f_after_hours_interval_p')).map(c => c.value)"),
                         ["0", "60", "300", "900", "1800", "3600"], "the same values as the check interval")
        page.click("#f_working_hours_on")
        self.assertEqual(page.js(dim), [False, False, False])
        page.click("#cfgSave")
        self.saved_and_closed(page)
        self.assertEqual(saved()[0], {"on": True, "from": "08:00", "to": "19:00"})
        page.wait("state.watcher.afterHours && $('everyBtn').classList.contains('night')")
        setup = self.page(f"{base}/setup?t={token}", box=box,
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = 2; render()")
        self.assertEqual(setup.js("[$('hoursOn').checked, $('hoursPair').hidden]"), [True, False])
        setup.click("#hoursOn")
        self.assertEqual(setup.js("[$('hoursPair').hidden, $('hoursHint').textContent.startsWith('Off: always working')]"), [True, True])
        setup.js("step = 4; render()")
        self.assertIn("automatic review always", setup.js("document.querySelector('.summary').textContent"))
        self.assertEqual(setup.js("buildConfig().working_hours"), {"on": False, "from": "08:00", "to": "19:00"})
        fresh = setup.js("(() => { const c = S.config; S.config = {}; const a = initialAnswers(); S.config = c; return a.hoursOn; })()")
        self.assertEqual(fresh, False, "a new install: off")
        self.assertEqual(page.errors() + setup.errors(), [])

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
        above = ("$('pager').compareDocumentPosition($('timeline')) & Node.DOCUMENT_POSITION_FOLLOWING"
                 " && $('pager').getBoundingClientRect().bottom <= $('timeline').getBoundingClientRect().top")
        self.assertTrue(page.js(above), "the pager sits on top of the list: a shorter page does not move it")
        where = page.js("$('pager').getBoundingClientRect().top")
        page.click('#pager [data-page="next"]')
        self.assertEqual(page.js("document.querySelector('#pager [aria-current=\"page\"]').textContent"), "2")
        self.assertEqual(page.js("$('pager').getBoundingClientRect().top"), where)
        second = page.js("[...document.querySelectorAll('#timeline [data-at]')].map(e => e.dataset.at)")
        self.assertEqual(len(second), min(5, total - 5))
        self.assertLess(second[0], times[-1])
        page.js("load()")                                 # a read of the page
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

    def test_a_settings_save_that_raises_reviews_at_once_asks_first(self):
        """Settings → Reviews has the two numbers too: a Save that raises one asks first, in the page's dialog;
        Cancel puts the old number back and saves nothing; its yes saves, and the question stays quiet for a day."""
        box = Sandbox()
        self.addCleanup(box.close)
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        field = "document.getElementById('f_auto_review_at_once_mine')"
        raise_it = f"(f => {{ f.value = '2'; f.dispatchEvent(new Event('input', {{bubbles: true}})); }})({field}); 0"
        dialog = "document.getElementById('dialog').classList.contains('open')"

        def numbers():
            with open(box.config) as source:
                return json.load(source)["auto_review"].get("at_once")
        page.click("#gearBtn")
        page.wait(f"cfgLoaded && !!{field}")
        self.assertEqual(page.js(f"[{field}.value, {field}.placeholder]"), ["1", "1"], "missing: 1")
        page.js(raise_it)
        page.click("#cfgSave")
        page.wait(dialog)
        self.assertEqual(page.js("[$('dlgTitle').textContent, $('dlgSub').textContent]"),
                         ["Add another My PRs worker?", "2 reviews would run at the same time, each using your Claude usage."])
        page.click("#dlgB1")                              # Cancel
        page.wait("$('cfgNote').textContent === 'Not saved: the workers are as they were.'")
        self.assertEqual((page.js(f"{field}.value"), numbers()), ("", None), "the old number back, nothing saved")
        page.js(raise_it)
        page.click("#cfgSave")
        page.wait(dialog)
        self.assertEqual(page.js("$('dlgB2').textContent"), "Add a worker")
        page.click("#dlgB2")                              # its yes
        self.saved_and_closed(page)
        self.assertEqual(numbers(), {"prs": 1, "mine": 2})
        self.assertTrue(box.state_file("at-once.json"), "quiet for a while")
        self.assertEqual(page.errors(), [])

    def test_settings_show_a_missing_key_as_its_default_and_save(self):
        box = Sandbox()                                   # its own config: an older version wrote it
        self.addCleanup(box.close)
        box.edit_config(lambda c: [c.pop(key) for key in ("update_check_interval", "check_interval", "label")]
                        + [c.update(approval_skip_checks=["Deploy"])])
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        field = "document.getElementById('f_update_check_interval')"

        def saved(*keys):
            with open(box.config) as source:
                config = json.load(source)
            return tuple(config[key] for key in keys)
        page.click("#gearBtn")
        page.wait(f"cfgLoaded && !!{field}")
        self.assertEqual(page.js(f"[{field}.dataset.value, {field}.querySelector('.tpick').textContent, {field}.querySelector('.tnum').value]"),
                         ["", "6 h", ""], "the value in force: its preset chosen")
        self.assertFalse(page.js("!!document.getElementById('f_approval_skip_checks')"), "the review waits for no check")
        page.click("#f_auto_update")
        page.click("#cfgSave")
        self.saved_and_closed(page)                                 # the interval and label in force: no "Reload the watcher?"
        self.assertEqual(saved("auto_update", "update_check_interval", "check_interval", "label", "approval_skip_checks"),
                         (True, 21600, 60, "local.pr-watch", ["Deploy"]), "a key with no field stays as it was")
        page.click("#gearBtn")                            # a typo in a number is an error
        page.wait(f"cfgDrawn !== '' && cfgLoaded.auto_update === true && !!{field}")
        self.type_in(page, "f_update_check_interval_n", "90e")
        page.click("#cfgSave")
        self.assertEqual(page.wait("document.querySelector('#cfgForm .bad .err') && document.querySelector('#cfgForm .bad .err').textContent"),
                         "at least 5 min, or Off")
        self.type_in(page, "f_update_check_interval_n", "")
        page.js("['f_title', 'f_label'].forEach(id => (f => { f.value = ''; f.dispatchEvent(new Event('input', {bubbles: true})); })"
                "(document.getElementById(id)))")
        self.assertEqual(page.js("document.getElementById('f_title').placeholder"), "PR watch")
        page.click("#cfgSave")                            # an emptied field goes back to its default
        self.saved_and_closed(page)
        self.assertEqual(saved("update_check_interval", "title", "label"), (21600, "PR watch", "local.pr-watch"))
        setup = self.page(f"{base}/setup?t={token}", box=box,     # the setup page's Options shows them the same way
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = 2; render()")
        self.assertEqual(setup.js("[document.getElementById('title').placeholder, document.querySelector('#interval .tpick').textContent]"),
                         ["PR watch", "1 min"])
        setup.js("step = 4; render()")
        self.assertIn("checks PRs, 1 min between checks", setup.js("document.querySelector('.summary').textContent"))
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_time_fields_take_presets_or_minutes_and_hours(self):
        """Check PRs every and Look for updates every: the header's presets in a compact dropdown (no pill row), or a
        number in min or h; config.json keeps seconds. A preset value is chosen in the dropdown; another says Other and
        shows in the unit that makes it whole (7200: 2 h, 90: 1.5 min). Each preset saves its seconds, and the header
        shows the same one after the save. The setup page's field (first in Options) builds seconds too."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(check_interval=90, update_check_interval=7200))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        shown = ("(id => (f => [f.querySelector('.tpick').textContent, f.querySelector('.tnum').value,"
                 " f.querySelector('.tunit').textContent])(document.getElementById(id)))")
        opened = "cfgDrawn && !!document.getElementById('f_check_interval')"

        def saved():
            with open(box.config) as source:
                config = json.load(source)
            return config["check_interval"], config["update_check_interval"]
        page.click("#gearBtn")
        page.wait(opened)
        self.assertEqual(page.js(f"[{shown}('f_check_interval'), {shown}('f_update_check_interval')]"),
                         [["Other", "1.5", "min"], ["Other", "2", "h"]], "no preset: Other; each in the unit that makes it whole")
        self.assertEqual(page.js("document.querySelectorAll('#cfgForm .timefield [role=radio], #cfgForm .timefield .presets').length"), 0, "no pill row")
        look = ("(id => (s => [s.backgroundColor, s.color, s.borderTopColor, s.borderTopWidth, s.borderTopLeftRadius, s.fontSize])"
                "(getComputedStyle(document.getElementById(id))))")
        self.assertEqual(page.js(f"[{look}('f_check_interval_p'), {look}('f_check_interval_u')]"),
                         [page.js(f"{look}('f_check_interval_n')")] * 2, "its lists look like its number: no system white")
        self.assertTrue(page.js("document.getElementById('cfgSave').hidden"), "opened as saved: no change")
        presets = "(id => dropdown.choices(document.getElementById(id)).map(c => c.label + '=' + c.value))"
        self.assertEqual(page.js(f"{presets}('f_update_check_interval_p')"),
                         ["Off=0", "5 min=300", "30 min=1800", "1 h=3600", "6 h=21600", "1 day=86400", "Other=other"],
                         "Other in its list while it is in force")
        self.assertEqual(page.js(f"{presets}('f_check_interval_p')"),
                         ["Manual=0", "1 min=60", "5 min=300", "15 min=900", "30 min=1800", "1 h=3600", "Other=other"])
        for check, update in ((60, 0), (300, 300), (900, 1800), (1800, 3600), (3600, 21600), (60, 86400)):
            self.choose(page, "f_check_interval", check)
            self.choose(page, "f_update_check_interval", update)
            self.assertEqual(page.js("['f_check_interval_n', 'f_update_check_interval_n'].map(id => document.getElementById(id).value)"), ["", ""])
            page.click("#cfgSave")
            self.saved_and_closed(page)
            self.assertEqual(saved(), (check, update))
            page.wait(f"$('everyBtn').textContent === gapText({check})")   # the picker follows
            page.click("#gearBtn")
            page.wait(f"{opened} && cfgLoaded.update_check_interval === {update}")
            self.assertEqual(page.js(f"[{shown}('f_check_interval')[0], {shown}('f_update_check_interval')[0]]"),
                             [{0: "Manual", 60: "1 min", 300: "5 min", 900: "15 min", 1800: "30 min", 3600: "1 h"}[check],
                              {0: "Off", 300: "5 min", 1800: "30 min", 3600: "1 h", 21600: "6 h", 86400: "1 day"}[update]])
        self.assertEqual(page.js("document.getElementById('f_update_check_interval_u').value"), "60", "a preset: back to min")
        self.pick_box(page, "f_update_check_interval_u", "3600")   # a unit, then a number: 2 h
        self.type_in(page, "f_update_check_interval_n", "2")
        self.type_in(page, "f_check_interval_n", "5")         # 5 min: the 5 min preset is chosen, the number stays
        self.assertEqual(page.js(f"{shown}('f_check_interval')"), ["5 min", "5", "min"])
        self.choose(page, "f_check_interval", 900)            # a preset: the number emptied
        self.assertEqual(page.js("[document.getElementById('f_check_interval').dataset.value, document.getElementById('f_check_interval_n').value]"), ["900", ""])
        page.click("#cfgSave")
        self.saved_and_closed(page)
        self.assertEqual(saved(), (900, 7200))
        setup = self.page(f"{base}/setup?t={token}", box=box,
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = 2; render()")
        self.assertEqual(setup.js("[document.querySelector('#step .form label').textContent, document.querySelector('#interval .tpick').textContent]"),
                         ["Check PRs every", "15 min"], "first in Options, named for what it checks")
        self.type_in(setup, "interval_n", "0.25")         # 15 s: the rule says so as you type
        self.assertEqual(setup.js("[document.getElementById('intervalErr').textContent, buildConfig().check_interval]"),
                         ["at least 30 seconds, or Manual", 15])
        self.pick_box(setup, "interval_u", "3600")
        self.type_in(setup, "interval_n", "1.5")
        self.assertEqual(setup.js("[document.getElementById('intervalErr').hidden, buildConfig().check_interval]"), [True, 5400])
        self.type_in(setup, "interval_n", "90e")
        self.assertEqual(setup.js("step = 4; render(); document.querySelector('.summary').textContent.includes('not a number')"), True)
        setup.js("step = 2; render()")
        self.assertEqual(setup.js("[document.getElementById('interval').dataset.value, document.getElementById('intervalErr').textContent]"),
                         ["?", "at least 30 seconds, or Manual"], "still not a number, still red")
        self.choose(setup, "interval", 0)
        self.assertEqual(setup.js("[buildConfig().check_interval, manualChecks(), document.getElementById('interval_n').value]"), [0, True, ""])
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_settings_keep_the_technical_fields_under_advanced(self):
        """LaunchAgent name and Update from branch sit in Advanced, the last section, apart from the
        others; one not at its default says what the default is. A Save with a problem there opens Advanced and puts
        the cursor in the field."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(label="local.web-watch"))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        part = "document.getElementById('sec_advanced')"
        page.click("#gearBtn")
        page.wait(f"cfgLoaded && !!{part}")
        self.assertEqual(page.js(f"[{part}.classList.contains('on'), {part} === document.getElementById('cfgForm').lastElementChild,"
                                 " document.querySelector('#cfgNav [data-sec=advanced]').previousElementSibling.className]"), [False, True, "apart"])
        self.assertEqual(page.js(f"[...{part}.querySelectorAll('[data-key]')].map(el => el.dataset.key)"),
                         ["label", "update_branch"], "no State folder field: ~/.pr-watch (core/home.py)")
        self.assertFalse(page.js("!!document.getElementById('f_state_dir')"))
        note = "(n => n.hidden ? '' : n.textContent)(document.getElementById('d_f_label'))"
        self.assertEqual(page.js(note), "Default: local.pr-watch", "a name not the default says what it is")
        self.assertEqual(page.js("document.getElementById('d_f_update_branch').hidden"), True, "no default: nothing")
        self.type_in(page, "f_label", "local.pr-watch")
        self.assertEqual(page.js(note), "", "typed back to the default")
        self.type_in(page, "f_label", "web watch!")
        self.section(page, "general")
        page.click("#cfgSave")                            # nothing saved: Advanced opens on the field to fix
        page.wait(f"{part}.classList.contains('on') && document.activeElement.id === 'f_label'")
        self.assertEqual(page.js("document.querySelector('#cfgNav [data-sec=advanced] .dot').className"), "dot bad", "its section is marked")
        self.assertEqual(page.errors(), [])

    @staticmethod
    def choose(page, field, seconds):
        """A time field's presets: one picked in its list, as a person picks it."""
        Pages.pick_box(page, f"{field}_p", seconds)

    @staticmethod
    def pick_box(page, box, value):
        """A box of ours (ui/dropdown/): a press opens its list, a press on the row with that value picks it."""
        page.js(f"(p => {{ if (p.closest('[hidden]')) throw new Error('chose in a hidden field'); p.click();"
                f" const at = dropdown.choices(p).findIndex(c => c.value === '{value}');"
                f" if (at < 0) throw new Error('no such choice: {value}'); document.getElementById('ddList-' + at).click(); }})"
                f"(document.getElementById('{box}')); 0")

    @staticmethod
    def section(page, field):
        """Settings: the field's section, as a person opens it from the sidebar (a field id, or a section's id)."""
        page.js(f"(sec => {{ if (sec && !sec.classList.contains('on')) document.querySelector(`#cfgNav [data-sec=\"${{sec.dataset.sec}}\"]`).click(); }})"
                f"(document.getElementById('sec_{field}') || (document.getElementById('{field}') || document.body).closest('.cfgsec')); 0")

    @staticmethod
    def saved_and_closed(page):
        """A Save keeps Settings open and says "Saved at HH:MM" in its bar: wait for that, then close it as ✕ does."""
        page.wait("/^Saved at /.test($('cfgNote').textContent)")
        page.js("closeSettings(); 0")

    def type_in(self, page, field, text):
        """What a person does: open the field's section, select the field's text and type over it; no text deletes it."""
        self.section(page, field)
        page.js(f"document.getElementById('{field}').focus(); document.getElementById('{field}').select()")
        if text:
            page.call("Input.insertText", {"text": text})
        else:
            page.key("Backspace", 8)

    def test_settings_save_shows_only_after_a_change(self):
        """Save shows once a field differs from what Settings opened with, and goes when the change is undone; a
        field emptied to the default of a key the config leaves out is no change, so an older config opens with Save
        hidden. Enter saves only while Save shows. Close is always there, and asks first only after a change."""
        box = Sandbox()                                   # its own config: an older version wrote it
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.pop("update_check_interval"))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        shown = "!document.getElementById('cfgSave').hidden"
        opened = "document.getElementById('settings').classList.contains('open')"
        asked = "document.getElementById('dialog').classList.contains('open')"
        page.click("#gearBtn")
        page.wait("cfgLoaded && !!document.getElementById('f_update_check_interval')")
        self.assertEqual(page.js(f"[{shown}, !document.getElementById('cfgClose').hidden]"), [False, True], "nothing changed yet")
        page.js("document.getElementById('f_title').focus()")
        page.key("Enter", 13)                             # no Save shown: Enter saves nothing
        self.assertEqual(page.js(f"[{opened}, document.getElementById('cfgNote').textContent]"), [True, ""])
        steps = [("f_update_check_interval_n", "60", True), ("f_update_check_interval_n", "360", False),   # typed back, in min
                 ("f_update_check_interval_n", "", False),  # emptied: the default, as the config had no key
                 ("f_title", "Mine", True), ("f_title", "Test PR watch", False)]
        for field, text, change in steps:
            self.type_in(page, field, text)
            self.assertEqual(page.js(shown), change, (field, text))
        page.click("#f_auto_update")                      # a switch
        self.assertTrue(page.js(shown))
        page.click("#f_auto_update")
        self.assertFalse(page.js(shown))
        page.click("#repoRows .rmore")                    # a repo taken out
        page.click("#repoRows .rstop")
        self.assertTrue(page.js(shown))
        page.click("#cfgClose")                           # a change: it asks first
        page.wait(asked)
        page.click("#dlgB1")                              # Discard
        page.wait(f"!{opened}")
        page.click("#gearBtn")                            # opened again: no change, so Close and Escape ask nothing
        page.wait("document.querySelectorAll('#repoRows .rline:not(.gone)').length === 2")   # Discard kept both
        self.assertFalse(page.js(shown))
        page.click("#cfgClose")
        self.assertEqual(page.js(f"[{opened}, {asked}]"), [False, False])
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[{opened}, {asked}]"), [False, False])
        with open(box.config) as source:
            self.assertNotIn("update_check_interval", json.load(source), "nothing saved")
        self.assertEqual(page.errors(), [])

    def test_settings_save_stays_in_reach_and_leaving_offers_it(self):
        """While there are changes, Save sits in the bar at the bottom of the sheet with their count and their sections,
        and only the section above it scrolls: in view at any scroll, in every theme and at phone width. Leaving with changes
        asks Save / Discard / Keep editing (Escape keeps editing): Save saves as the sheet's Save does, and a field
        with a problem keeps the sheet open with the cursor in it."""
        box = Sandbox()
        self.addCleanup(box.close)
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        opened = "document.getElementById('settings').classList.contains('open')"
        asked = "document.getElementById('dialog').classList.contains('open')"
        row = ("(a => [a.classList.contains('pinned'), document.getElementById('cfgCount').hidden ? '' : "
               "document.getElementById('cfgCount').textContent])(document.getElementById('cfgActions'))")
        in_view = """(() => { const b = document.getElementById('cfgSave').getBoundingClientRect();
            return b.height > 0 && b.top >= 0 && b.bottom <= innerHeight
              && document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2) === document.getElementById('cfgSave'); })()"""
        top = "document.getElementById('cfgMain').scrollTop = 0; document.getElementById('cfgMain').scrollTop"
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        self.assertEqual(page.js(row), [False, ""], "nothing to save: no row pinned")
        self.type_in(page, "f_title", "Mine")
        self.assertEqual(page.js(row), [True, "1 change · General"])
        self.type_in(page, "f_update_check_interval_n", "60")
        self.assertEqual(page.js(row), [True, "2 changes · General, Updates"])
        shown = "['cfgUndo', 'cfgClose', 'cfgSetup'].map(id => document.getElementById(id).getClientRects().length > 0)"
        self.assertEqual(page.js(shown), [True, True, True], "pinned: Undo last save, the changes and Save; the sidebar's foot stays")
        self.section(page, "reviews")                     # a long section: it scrolls, the bar stays
        self.assertGreater(page.js("(m => m.scrollHeight - m.clientHeight)(document.getElementById('cfgMain'))"), 0, "a section longer than its part")
        page.js("document.getElementById('cfgMain').scrollTop = 1e6; 0")
        self.assertTrue(page.js(in_view), "scrolled to the end")
        self.assertFalse(page.js("document.getElementById('cfgMain').contains(document.getElementById('cfgActions'))"), "the bar does not scroll")
        for theme in themes():                            # the row covers what scrolls under it, in every theme
            name = theme.split()[0]
            page.js(f"document.documentElement.setAttribute('data-theme', {json.dumps(name)}); 0")
            self.assertEqual(page.js(f"{top}"), 0)
            self.assertTrue(page.js(in_view), theme)
            self.assertNotIn(page.js("getComputedStyle(document.getElementById('cfgActions')).backgroundColor"),
                             ("rgba(0, 0, 0, 0)", "transparent"), theme)
        page.js("document.documentElement.setAttribute('data-theme', 'auto'); 0")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 700, "deviceScaleFactor": 1, "mobile": True})
        page.js(top)
        self.assertTrue(page.wait(in_view), "phone width")
        page.call("Emulation.clearDeviceMetricsOverride")
        page.js("document.getElementById('settings').click()")   # outside the sheet: it asks, with Save
        self.assertEqual(self.dialog(page, "Save changes?")[2:], [["Keep editing", "Discard", "Save"], "Keep editing"])
        self.assertEqual(page.js("document.getElementById('dlgSub').textContent"), "Your edits in Settings are not saved.")
        page.key("Escape", 27)                            # Escape keeps editing
        page.wait(f"!{asked}")
        self.assertEqual(page.js(f"[{opened}, document.getElementById('f_title').value]"), [True, "Mine"])
        self.type_in(page, "f_update_check_interval_n", "0.5")   # a problem: Save from the question saves nothing
        page.click("#cfgClose")
        self.dialog(page, "Save changes?")
        page.click("#dlgB2")
        page.wait(f"!{asked} && document.activeElement.id === 'f_update_check_interval_n'")
        self.assertTrue(page.js(opened), "a problem: the sheet stays, at the field")
        with open(box.config) as source:
            self.assertNotEqual(json.load(source).get("title"), "Mine", "nothing saved")
        self.type_in(page, "f_update_check_interval_n", "60")
        page.key("Escape", 27)                            # Escape asks too; Save saves and closes
        self.dialog(page, "Save changes?")
        page.click("#dlgB2")
        page.wait(f"!{opened}")
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual([saved["title"], saved["update_check_interval"]], ["Mine", 3600])
        page.click("#gearBtn")                            # opened again: as saved, nothing pinned
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        self.assertEqual(page.js(row), [False, ""])
        self.assertEqual(page.js(shown), [True, True, True])
        self.assertEqual(page.errors(), [])

    def test_settings_are_in_sections_with_a_sidebar(self):
        """Settings is in sections, most used first, Advanced apart and last; every field of the sheet and every list
        of Model per review is in exactly one, and one section shows at a time, picked in the sidebar. Each field has
        one line of help, the rest behind More, in place. #settings opens General; #settings/<section> and
        #settings/<field key> open there, the cursor in the field."""
        page = self.page()
        opened = "document.getElementById('settings').classList.contains('open')"
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        self.assertEqual(page.js("[...document.querySelectorAll('#cfgNav [data-sec] .nm')].map(n => n.textContent)"),
                         ["General", "GitHub", "Checking", "Automation", "Reviews", "Usage", "My PRs", "Tickets", "Repos & rules",
                          "Jira", "Updates", "Claude Code", "Phone", "Advanced"])
        self.assertEqual(page.js("document.querySelector('#cfgNav [data-sec=\"tickets\"] .sum').textContent"),
                         "1 session at once", "what the section holds (ui/settingssum/)")
        self.assertEqual(page.js("document.querySelector('#cfgNav [data-sec=\"automation\"] .sum').textContent"), "11 of 16 on")
        self.assertRegex(page.js("document.querySelector('#cfgNav [data-sec=\"reviews\"] .sum').textContent"), r" · 1 \+ 1 workers$")
        layout = page.js("Object.fromEntries([...document.querySelectorAll('#cfgForm .cfgsec')].map(sec => [sec.dataset.sec,"
                         " [...sec.querySelectorAll(':scope > .field')].map(f => (f.querySelector('[data-key]') || f).dataset.key || f.id)]))")
        self.assertEqual(layout, {
            "general": ["title", "themeField", "motionField", "merged_keep"],
            "github": ["github_host", "me", "checkField"],
            "checking": ["check_interval", "working_hours.on", "working_hours.from", "working_hours.to", "after_hours_interval",
                         "notifications.on", "errors.still_failing_minutes"],
            "automation": ["tickets.auto_plan", "tickets.auto_build", "tickets.ask_reviewers",
                           "tickets.finish_in_jira",
                           "auto_review.mine.on", "auto_fix.on", "auto_push.on", "post_every_reply.on",
                           "ask_again.on", "auto_rebase.on", "solve_conflicts.on", "auto_merge.on",
                           "auto_review.on", "auto_approve.on", "suggest_conflicts.on", "investigate_checks.on"],
            "reviews": ["review_level", "auto_review.max_lines", "auto_review.max_per_day",
                        "auto_review.quiet_minutes", "auto_review.max_wait", "auto_review.at_once.prs",
                        "auto_review.at_once.mine", "auto_review.when_busy", "auto_review.background",
                        "auto_review.session_minutes",
                        "auto_review.stay_open_minutes", "auto_review.models.full.model"],
            "usage": ["usage.read", "usage.window"],
            "mine": ["auto_merge.method"],
            "tickets": ["instrField", "tickets.jira_moves.start.status", "tickets.testing_statuses", "tickets.at_once",
                        "mySessionField"],
            "repos": ["repoField", "reference_repos", "rulesField"],
            "jira": ["jira_site", "jira_team", "tickets_dir"],
            "updates": ["auto_update", "update_beta", "update_show_whats_new", "update_check_interval"],
            "claude": ["session_list", "permField"],
            "phone": ["phoneField"],
            "advanced": ["label", "update_branch"]})
        fields = ("(keys => [keys.filter(el => !el.closest('.cfgsec > .field')).length, keys.length, new Set(keys.map(el => el.dataset.key)).size,"
                  " FIELDS.length, Object.keys(cfgRules).filter(key => key.startsWith('auto_review.models.')).length])"
                  "([...document.querySelectorAll('#cfgForm [data-key]')])")
        outside, drawn, distinct, sheet, models = page.js(fields)
        self.assertTrue(models, "Model per review's lists come with the rules")
        self.assertEqual([outside, drawn, distinct], [0, sheet + models + 8 + 6, sheet + models + 8 + 6],
                         "every field once, each in a section: the sheet's, each kind's two lists of Model per review, "
                         "Jira moves' eight lists and the Usage tab's six limits")
        shown = "[...document.querySelectorAll('#cfgForm .cfgsec')].filter(s => s.getClientRects().length).map(s => s.dataset.sec)"
        current = "[...document.querySelectorAll('#cfgNav [aria-current]')].map(b => b.dataset.sec)"
        self.assertEqual([page.js(shown), page.js(current)], [["general"], ["general"]])
        page.click('#cfgNav [data-sec="automation"]')
        self.assertEqual([page.js(shown), page.js(current)], [["automation"], ["automation"]])
        help_line = "(h => [h.firstChild.textContent.trim(), h.querySelector('.hmore').hidden, h.querySelector('.more').textContent])(document.getElementById('f_auto_review_on').closest('.field').querySelector('.help'))"
        self.assertEqual(page.js(help_line), ["A new PR or push of a teammate's gets a review by itself.", True, "More"])
        page.click(".field:has(#f_auto_review_on) .more")
        self.assertEqual(page.js(help_line)[1:], [False, "Less"], "the rest, in place")
        self.assertIn("Off: PRs are reviewed only when you ask", page.js("document.getElementById('f_auto_review_on').closest('.field').querySelector('.hmore').textContent"))
        for link, section, focus in (("#settings/check_interval", "checking", "f_check_interval_n"),
                                     ("#settings/reviews", "reviews", "cfgTitle"), ("#settings", "general", "f_title")):
            page.click("#cfgClose")
            page.wait(f"!{opened}")
            page.js(f"location.hash = {json.dumps(link)}; 0")
            page.wait(f"{opened} && cfgDrawn && document.getElementById('sec_{section}').classList.contains('on')")
            page.wait(f"document.activeElement.id === {json.dumps(focus)}")
        self.assertEqual(page.errors(), [])

    def test_usage_tab_asks_before_any_read(self):
        """Settings › Usage: the read of your plan is off on a new install, its consent line is shown, and the tab says
        only what PR Watch used here, with how to see it in % (the plan is not read)."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        page.click('#cfgNav [data-sec="usage"]')
        page.wait("!!document.querySelector('#sec_usage .usetab .big')")
        field = "document.getElementById('f_usage_read')"
        self.assertFalse(page.js(f"{field}.checked"), "off until you turn it on")
        self.assertIn("only the numbers kept here", page.js(f"{field}.closest('.field').querySelector('.help').textContent"))
        self.assertIn("Turn on the read to see your plan", page.js("document.querySelector('#sec_usage .usetab').textContent"))
        self.assertEqual(page.errors(), [])

    def test_usage_grid_is_greyed_until_the_read_and_two_by_two_at_390(self):
        """Settings › Usage: PR Watch may use and Stop PR Watch when I'm at, a window and a week each, greyed (kept)
        while the read is off; turning the read on with no limit set picks week 20 %, both stops 90 %; the resume row
        keeps a gap with a switch; at 390 px the grid is two rows of two beside their names, with no sideways scroll."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        page.click('#cfgNav [data-sec="usage"]')
        page.wait("!!document.querySelector('#sec_usage .usetab .big')")
        boxes = ("[...document.querySelectorAll('#sec_usage .ugrid .ddbox')].map(el => [el.dataset.key, el.textContent, el.disabled])")
        names = "[...document.querySelectorAll('#sec_usage .ugrid .n, #sec_usage .ugrid .h')].map(el => el.textContent)"
        self.assertEqual(page.js(names), ["5-hour window", "Week", "PR Watch may use", "Stop PR Watch when I'm at"])
        self.assertEqual(page.js(boxes), [["usage.window", "No limit", True], ["usage.week", "No limit", True],
                                          ["usage.stop_window", "Off", True], ["usage.stop_week", "Off", True]])
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#sec_usage .ulimits')).opacity"), "0.45")
        self.assertTrue(page.js("document.getElementById('f_usage_gap').classList.contains('ugrey')"), "the gap waits for its switch")
        page.click("#f_usage_read + .track")
        self.assertEqual(page.js(boxes), [["usage.window", "No limit", False], ["usage.week", "20 %", False],
                                          ["usage.stop_window", "90 %", False], ["usage.stop_week", "90 %", False]])
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#sec_usage .ulimits')).opacity"), "1")
        self.assertEqual(page.js("document.getElementById('f_usage_gap').placeholder"), "1", "the budget's default gap, 1 % at 20 %")
        page.click("#f_usage_resume + .track")
        self.assertFalse(page.js("document.getElementById('f_usage_gap').classList.contains('ugrey')"))
        page.click("#f_usage_read + .track")             # off again: greyed, what was picked is kept
        self.assertEqual(page.js(boxes)[1], ["usage.week", "20 %", True])
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.js("new Promise(done => { const wait = () => innerWidth === 390 ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        rows = page.js("[...new Set([...document.querySelectorAll('#sec_usage .ugrid .ddbox')].map(el => Math.round(el.getBoundingClientRect().top)))].length")
        self.assertEqual(rows, 2, "two rows of two")
        self.assertTrue(page.js("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), "no sideways scroll")
        self.assertEqual(page.errors(), [])

    def test_settings_search_dots_and_a_problem_in_another_section(self):
        """The search shows the fields of every section whose name or help has it, under their section's name;
        Escape clears it and Settings stays. A section with unsaved changes has a dot in the sidebar and the bar
        names it; Discard puts it all back. A Save with a problem in Reviews, from another section, jumps there with
        the cursor in the field and a red dot on Reviews; nothing is saved."""
        box = Sandbox()
        self.addCleanup(box.close)
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        opened = "document.getElementById('settings').classList.contains('open')"
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        found = ("[...document.querySelectorAll('#cfgForm .cfgsec')].filter(s => s.getClientRects().length).map(s =>"
                 " [s.querySelector('h3').textContent, [...s.querySelectorAll(':scope > .field')].filter(f => f.getClientRects().length)"
                 ".map(f => f.querySelector('.name').textContent)])")

        def search(text):
            page.js("document.getElementById('cfgSearch').focus(); document.getElementById('cfgSearch').select()")
            page.call("Input.insertText", {"text": text})
            return page.js(found)
        jira = dict(search("Jira"))
        self.assertEqual(jira["Jira"], ["Jira site", "Jira team", "Tickets folder"], "the Jira section, with the rows that say Jira in others")
        self.assertEqual(search("Reference repos"), [["Repos & rules", ["Reference repos"]]], "found in Repos & rules")
        hits = dict(search("notifications"))
        self.assertIn("Notifications", hits["Checking"], "found under its section's name")
        self.assertNotIn("Reference repos", sum(hits.values(), []))
        self.assertEqual([search("no such setting"), page.js("document.getElementById('cfgNone').hidden")], [[], False])
        self.assertEqual(search("more"), [["Reviews", ["PR review workers", "My PRs workers", "Model per review"]]],
                         "only the helps that say it, not the More buttons")
        page.key("Escape", 27)                            # Escape clears the search; Settings stays
        self.assertEqual(page.js(f"[{opened}, document.getElementById('cfgSearch').value, {found}.map(s => s[0])]"), [True, "", ["General"]])

        dots = "[...document.querySelectorAll('#cfgNav [data-sec]')].filter(b => !b.querySelector('.dot').hidden).map(b => b.dataset.sec + (b.querySelector('.dot.bad') ? '!' : ''))"
        bar = "document.getElementById('cfgCount').hidden ? '' : document.getElementById('cfgCount').textContent"
        self.type_in(page, "f_title", "Mine")
        self.type_in(page, "f_auto_review_max_lines", "50")
        self.assertEqual([page.js(dots), page.js(bar)], [["general", "reviews"], "2 changes · General, Reviews"])
        page.click("#cfgDiscard")
        self.assertEqual([page.js(dots), page.js(bar), page.js("[$('f_title').value, $('cfgSave').hidden, $('cfgDiscard').hidden]")],
                         [[], "", ["Test PR watch", True, True]])
        with open(box.config) as source:
            before = source.read()
        self.type_in(page, "f_auto_review_session_minutes", "0")
        self.type_in(page, "f_title", "Mine")             # in General when Save is pressed
        page.click("#cfgSave")
        page.wait("document.getElementById('sec_reviews').classList.contains('on') && document.activeElement.id === 'f_auto_review_session_minutes'")
        self.assertEqual(page.js(dots), ["general", "reviews!"])
        self.assertIn("Time limit per pass", page.js("document.getElementById('cfgProblems').textContent"))
        with open(box.config) as source:
            self.assertEqual(source.read(), before, "nothing saved")
        self.assertEqual(page.errors(), [])

    def test_settings_on_a_phone_list_the_sections_then_one(self):
        """At phone width Settings is first a list of the sections, each with a line of what it holds and a dot for
        unsaved changes; a tap opens one section full screen with "‹ Settings" back (the changes stay pending), the
        switches on the right of their labels; nothing runs off the side."""
        page = self.page()
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 800, "deviceScaleFactor": 1, "mobile": True})
        self.addCleanup(lambda: page.call("Emulation.clearDeviceMetricsOverride"))
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        parts = "['cfgSide', 'cfgMain', 'cfgBack'].map(id => getComputedStyle(document.getElementById(id)).display !== 'none')"
        sums = "Object.fromEntries([...document.querySelectorAll('#cfgNav [data-sec]')].map(b => [b.dataset.sec, b.querySelector('.sum').textContent]))"
        sideways = "document.documentElement.scrollWidth <= innerWidth && (m => m.scrollWidth <= m.clientWidth)(document.getElementById('cfgMain'))"
        self.assertEqual(page.js(parts)[:2], [True, False], "first the list")
        listed = page.js(sums)
        self.assertRegex(listed["checking"], r"^\S+ \S+ between checks · ")
        self.assertRegex(listed["repos"], r"^\d+ repos? · \d+ rules? · \d+ groups?$")
        self.assertEqual(listed["phone"], "off")
        page.click('#cfgNav [data-sec="checking"]')
        self.assertEqual(page.js(parts), [False, True, True], "then one section, with ‹ Settings")
        self.assertTrue(page.js("(l => document.getElementById('f_notifications_on').closest('.switch').getBoundingClientRect().left"
                                " > l.getBoundingClientRect().right)(document.querySelector('label[for=f_notifications_on]'))"), "the switch on the right")
        self.assertTrue(page.js(sideways))
        self.type_in(page, "f_check_interval_n", "5")
        page.click("#cfgBack")
        self.assertEqual(page.js(parts)[:2], [True, False])
        self.assertEqual([page.js(sums)["checking"].split(" · ")[0], page.js("!document.querySelector('#cfgNav [data-sec=checking] .dot').hidden"),
                          page.js("document.getElementById('cfgSave').hidden")], ["5 min between checks", True, False], "the change stays pending")
        page.click('#cfgNav [data-sec="repos"]')
        self.assertTrue(page.js(sideways), "Repos & rules")
        page.key("Escape", 27)                            # Escape in a section: back to the list, Settings stays
        self.assertEqual([page.js(parts)[:2], page.js("document.getElementById('settings').classList.contains('open')")], [[True, False], True])
        self.assertEqual(page.errors(), [])

    def test_settings_errors_you_cannot_miss(self):
        """A value that breaks its rule turns its field red with the rule right under it as you type (the rules the
        server applies on Save), and back once it is right. A Save with two bad fields sends nothing: the cursor goes
        to the first one, in view, and a line on top of the sheet names both; going up by keyboard, no field hides
        under it; it goes once they are fixed. Enter in a field saves. What the server refuses (the login check) lands
        the same way."""
        box = Sandbox()
        self.addCleanup(box.close)
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)

        def field(name):                                  # red, its line under it, and what screen readers hear
            return page.js(f"(f => [f.closest('.field').classList.contains('bad'), document.getElementById('e_' + f.id).hidden ? '' : "
                           f"document.getElementById('e_' + f.id).textContent, (f.querySelector('.tnum') || f).getAttribute('aria-invalid')])"
                           f"(document.getElementById('{name}'))")
        line = "(l => l.hidden ? '' : l.textContent)(document.getElementById('cfgProblems'))"
        with open(box.config) as source:
            before = source.read()
        page.click("#gearBtn")
        page.wait("cfgLoaded && !!document.getElementById('f_update_check_interval')")
        page.js("window.posted = []; const sent = post; post = (path, body) => { posted.push(path); return sent(path, body); }; 0")
        self.type_in(page, "f_update_check_interval_n", "0.5")    # 30 s: the rule in minutes
        self.assertEqual(field("f_update_check_interval"), [True, "at least 5 min, or Off", "true"])
        self.assertTrue(page.js("document.getElementById('e_f_update_check_interval').previousElementSibling"
                                ".contains(document.getElementById('f_update_check_interval'))"), "right under the field")
        red = page.js("(e => { e.style.color = 'var(--red)'; document.body.append(e); const c = getComputedStyle(e).color;"
                      " e.remove(); return c; })(document.createElement('i'))")
        self.assertEqual(page.js("(s => [s.borderTopColor, s.outlineColor])(getComputedStyle(document.getElementById('f_update_check_interval_n')))"),
                         [red, red], "a red border, and a red ring while it has the cursor")
        self.type_in(page, "f_working_hours_to", "7pm")
        self.assertEqual(field("f_working_hours_to"), [True, "a time of day, 24 h (HH:MM, e.g. 08:00)", "true"])
        self.type_in(page, "f_working_hours_to", "19:00")
        self.assertEqual(field("f_working_hours_to"), [False, "", "false"], "right again")
        self.type_in(page, "f_working_hours_to", "25:00")
        self.assertEqual(page.js(line), "", "no line on top before a Save")
        page.js("(m => m.scrollTop = m.scrollHeight)(document.getElementById('settings'))")   # down at Save, as a person is
        page.click("#cfgSave")
        self.assertEqual(page.js(line), "Not saved: 2 fields need fixing: Working hours to, Look for updates every")
        self.assertEqual(page.js("[document.activeElement.id, posted.length]"), ["f_working_hours_to", 0],
                         "the cursor in the first; nothing sent")
        seen = "(e => { const r = e.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight; })"
        self.assertEqual(page.js(f"[{seen}(document.activeElement), {seen}(document.getElementById('cfgProblems'))]"), [True, True],
                         "the field and the line on top both in view")
        under = ("(a => { const l = document.getElementById('cfgProblems').getBoundingClientRect();"
                 " return a.top < l.bottom && a.bottom > l.top; })(document.activeElement.getBoundingClientRect())")
        for _ in range(10):                               # up by keyboard: each field scrolls in below the line, not under it
            page.key("Tab", 9, shift=True)
            self.assertFalse(page.js(under), page.js("document.activeElement.id || document.activeElement.outerHTML"))
        self.type_in(page, "f_working_hours_to", "18:00")
        self.assertEqual(page.js(line), "Not saved: 1 field needs fixing: Look for updates every")
        self.type_in(page, "f_update_check_interval_n", "5")
        self.assertEqual(page.js(line), "", "all fixed: the line goes")
        with open(box.config) as source:
            self.assertEqual(source.read(), before, "nothing saved")
        page.key("Enter", 13)                             # Enter in the field saves
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual((saved["update_check_interval"], saved["working_hours"]["to"]), (300, "18:00"))
        page.click("#gearBtn")                            # the login check on Save: its answer lands on its field
        page.wait("cfgDrawn && !!document.getElementById('f_me')")   # drawn anew from what is saved
        self.type_in(page, "f_me", "someone-else")
        self.assertEqual(field("f_me"), [False, "", "false"], "a login looks right until GitHub is asked")
        page.click("#cfgSave")
        page.wait(f"{line}")
        self.assertEqual(page.js(f"[{line}, document.activeElement.id]"), ["Not saved: 1 field needs fixing: Your login", "f_me"])
        self.assertEqual(field("f_me"), [True, "gh is logged in as octo-reviewer, not someone-else", "true"])
        with open(box.config) as source:
            self.assertEqual(json.load(source)["me"], "octo-reviewer")
        self.type_in(page, "f_me", "octo-reviewer")        # typed back: no change, no line, no red
        self.assertEqual([page.js(line), field("f_me"), page.js("document.getElementById('cfgSave').hidden")], ["", [False, "", "false"], True])
        self.assertEqual(page.errors(), [])

    def test_settings_rules_and_groups_read_back_as_save_sends_them(self):
        """Settings → Rules: two new rules on a repo and a group wait under the list, then move to the top of Repo +
        author once their words name one; the form sends them as config.json keeps them (the higher one later), and
        the check under the lower one says the higher decides every PR it matches (mia is in both groups)."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        self.assertFalse(page.js("cfgChanged()"), "no rules yet: nothing changed")
        page.click("#addGroup")
        page.click("#addGroup")
        page.click("#addRule")
        page.click("#addRule")
        self.assertEqual(page.js("document.querySelectorAll('#ruleRows .rr-new .ruleline').length"), 2, "new: under the list")
        page.js("""(() => {
            const set = (el, value) => { el.value = value; el.dispatchEvent(new Event("input", {bubbles: true})); };
            const enter = el => el.dispatchEvent(new KeyboardEvent("keydown", {key: "Enter", bubbles: true}));
            const [one, two] = document.querySelectorAll("#groupRows .gline");
            set(one.querySelector('[data-g="name"]'), "web team"); set(one.querySelector('[data-g="add"]'), "mia, james");
            enter(one.querySelector('[data-g="add"]'));
            set(two.querySelector('[data-g="name"]'), "ops"); set(two.querySelector('[data-g="add"]'), "mia");
            document.querySelectorAll("#ruleRows .ruleline").forEach((row, i) => {
                row.querySelector('[data-q="repo"]').value = "api";
                row.querySelector('[data-q="who"]').value = i ? "ops" : "web team";
                row.querySelector('[data-q="review_level"]').value = i ? "none" : "full";
                row.querySelector('[data-q="auto_approve"]').value = i ? "" : "off";
            });
            document.querySelector('#ruleRows [data-q="review_level"]').dispatchEvent(new Event("input", {bubbles: true}));
            return true; })()""")
        self.assertEqual(page.js("[...document.querySelectorAll('#ruleRows .rr-zone[data-rank=\"4\"] [data-q=who]')].map(w => w.value)"),
                         ["web team", "ops"], "both in Repo + author, the one placed last on top")
        self.assertEqual(page.js("(({groups, rules}) => ({groups, rules}))(readForm())"), {
            "groups": {"web team": ["mia", "james"], "ops": ["mia"]},
            "rules": [{"repo": "api", "group": "ops", "review_level": "none"},
                      {"repo": "api", "group": "web team", "review_level": "full", "auto_approve": False}]})
        lower = "document.querySelector('#ruleRows .rr-zone[data-rank=\"4\"] .ruleline:last-child .rr-w')"
        page.wait(f"!!{lower}")
        self.assertEqual(page.js(f"{lower}.textContent.trim()"),
                         'Never applies: "In api, PRs by web team get Full review · approval manual" decides every PR it matches (mia).')
        self.assertTrue(page.js("cfgChanged() && !document.getElementById('cfgSave').hidden"))
        self.assertEqual(page.errors(), [])

    def test_settings_one_mistake_marks_one_row_and_its_red_goes_once_fixed(self):
        """Item: "when I mess up a field in settings, everything (many fields) become red, and when I fix it, red
        doesn't go away until I save" (one rule's problem turned every rule and group red until a Save). Now a time
        field, a rule's group and a repo's name, each broken: exactly those three are red, each with its rule under
        it; each fixed: its red, the sidebar's dot and the line on top go at once, with no Save. What only Save can
        check (a folder) is red on its own row, and goes the moment that row changes."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(groups={"web team": ["mia", "james"]}, rules=[
            {"repo": "api", "group": "web team", "review_level": "none"}, {"author": "lena", "review_level": "comments"}]))
        with open(box.config) as source:
            before = source.read()
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        said = "[...document.querySelectorAll('#cfgForm .err:not([hidden])')].map(e => e.textContent).filter(Boolean)"
        red = ("[...document.querySelectorAll('#cfgForm [aria-invalid=\"true\"]')].map(el => el.closest('.ruleline') ? 'rule ' + el.dataset.q"
               " : el.closest('.rline') ? el.closest('.rline').dataset.repo + ' ' + el.dataset.r : el.id)")
        line = "(l => l.hidden ? '' : l.textContent)(document.getElementById('cfgProblems'))"
        dots = "['repos', 'updates'].map(id => document.querySelector(`#cfgNav [data-sec=${id}] .dot`).classList.contains('bad'))"
        who = "document.querySelector('#ruleRows .ruleline [data-q=who]')"
        web = '#repoRows .rline[data-repo="acme/web"]'

        def type_into(selector, text):                    # a row's control: the cursor in it, its text typed over
            page.js(f"(el => {{ el.focus(); el.select(); }})(document.querySelector({json.dumps(selector)})); 0")
            page.call("Input.insertText", {"text": text})
        self.assertEqual([page.js(said), page.js(red)], [[], []], "nothing wrong as it opens")
        self.section(page, "repos")
        page.click(f"{web} .rmore")
        type_into(f'{web} [data-r="name"]', "api")         # the name of the repo above it
        type_into("#ruleRows .ruleline [data-q=who]", "web tea")   # its group, mistyped
        self.type_in(page, "f_update_check_interval_n", "0.5")
        self.assertEqual(page.js(said), ["short name must be unique, letters/digits/dashes", "rule 1: not a GitHub login: web tea",
                                         "at least 5 min, or Off"], "three mistakes, three lines (web tea, a login: its rule moved"
                                                                    " to Repo + author, still the first on screen)")
        self.assertEqual(page.js(red), ["acme/web name", "rule who", "f_update_check_interval_n"], "only the control at fault")
        self.assertFalse(page.js("document.getElementById('rulesField').classList.contains('bad')"), "never the whole Rules block")
        colour = "(el => getComputedStyle(el).borderTopColor)"
        crimson = page.js("(e => { e.style.color = 'var(--red)'; document.body.append(e); const c = getComputedStyle(e).color;"
                          " e.remove(); return c; })(document.createElement('i'))")
        self.assertEqual(page.js(f"{colour}({who})"), crimson)
        self.assertNotEqual(page.js(f"{colour}(document.querySelectorAll('#ruleRows [data-q=review_level]')[1])"), crimson,
                            "the other rule's controls keep their colour")
        self.assertNotEqual(page.js(f"{colour}(document.querySelector('#groupRows [data-g=name]'))"), crimson, "and the group's")
        self.assertEqual(page.js(dots), [True, True])
        page.click("#cfgSave")
        self.assertEqual(page.js(line), "Not saved: 3 fields need fixing: acme/web, Rule 1, Look for updates every")
        self.section(page, "repos")
        type_into(f'{web} [data-r="name"]', "web")
        self.assertEqual([page.js(line), page.js(red)], ["Not saved: 2 fields need fixing: Rule 1, Look for updates every",
                                                         ["rule who", "f_update_check_interval_n"]], "fixed: its red goes at once")
        type_into("#ruleRows .ruleline [data-q=who]", "web team")
        self.assertEqual([page.js(line), page.js(dots)], ["Not saved: 1 field needs fixing: Look for updates every", [False, True]],
                         "the section's dot goes with its last red")
        self.type_in(page, "f_update_check_interval_n", "5")
        self.assertEqual([page.js(line), page.js(said), page.js(red), page.js(dots)], ["", [], [], [False, False]], "all fixed, no Save")
        with open(box.config) as source:
            self.assertEqual(source.read(), before, "nothing saved")
        self.section(page, "repos")
        type_into('#ruleRows .rr-zone[data-rank="3"] .ruleline [data-q=who]', "b@d")   # lena's rule
        page.click("#cfgSave")                            # Save's own answer, on its own row
        page.wait("!document.getElementById('cfgProblems').hidden")
        self.assertEqual([page.js(said), page.js(red)], [["rule 2: not a GitHub login: b@d"], ["rule who"]])
        type_into('#ruleRows .rr-zone[data-rank="3"] .ruleline [data-q=who]', "bob")
        self.assertEqual([page.js(said), page.js(red), page.js(line), page.js(dots)], [[], [], "", [False, False]],
                         "fixed after a Save: its red goes at once too")
        api = '#repoRows .rline[data-repo="acme/api"]'
        self.section(page, "repos")
        page.click(f"{api} .rmore")
        type_into(f'{api} [data-r="folder"]', "/no/such/folder")
        page.click("#cfgSave")                            # a folder: only Save can check it
        page.wait("!document.getElementById('cfgProblems').hidden")
        self.assertEqual([page.js(said), page.js(red)], [["local folder: /no/such/folder is not a git folder"], ["acme/api folder"]],
                         "on its own row")
        type_into(f'{api} [data-r="folder"]', "/no/such/folder2")
        self.assertEqual([page.js(said), page.js(red), page.js(line)], [[], [], ""], "the row changed: its red goes at once")
        type_into(f'{api} [data-r="folder"]', "/no/such/folder")
        self.assertEqual(page.js(red), [], "back only from a Save")
        self.assertEqual(page.errors(), [])

    def test_settings_a_repo_renamed_is_renamed_in_its_rules_at_once_and_save_writes_it(self):
        """Item: "changing the alias of a repo doesn't change it instantly in the list for rules". Typing a repo's new
        short name renames it in every rule's dropdown at once, the rule on it keeps pointing at it, Save writes the
        new name and the rule still applies; a repo no longer watched shows in its rule in red until Undo."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(rules=[{"repo": "api", "author": "mia", "review_level": "none"},
                                                  {"repo": "acme/web", "review_level": "comments"}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        chosen = ("[...document.querySelectorAll('#ruleRows [data-q=repo]')]"
                  ".map(s => [s.value, dropdown.chosen(s).label, s.classList.contains('unwatched')])")
        choices = "dropdown.choices(document.querySelector('#ruleRows [data-q=repo]')).map(c => c.label)"
        self.assertEqual(page.js(chosen), [["api", "api", False], ["acme/web", "web", False]], "owner/name shows as its repo")
        self.assertFalse(page.js("cfgChanged()"), "drawn as saved: nothing changed")
        api, web = '#repoRows .rline[data-repo="acme/api"]', '#repoRows .rline[data-repo="acme/web"]'
        self.section(page, "repos")
        page.click(f"{api} .rmore")
        page.js(f"(el => {{ el.focus(); el.select(); }})(document.querySelector('{api} [data-r=\"name\"]')); 0")
        page.call("Input.insertText", {"text": "api2"})
        self.assertEqual(page.js(chosen)[0], ["api2", "api2", False], "the rule follows at once, no Save")
        self.assertIn("api2", page.js(choices))
        self.assertNotIn("api", page.js(choices), "the old name is gone from every rule")
        page.click(f"{web} .rmore")
        page.click(f"{web} .rstop")                       # Stop watching web: its rule says so, in red
        self.assertEqual(page.js(chosen)[1], ["acme/web", "acme/web (no longer watched)", True])
        page.js("$('cfgCheck').click(); 0")               # the form drawn again unsaved: each rule keeps its repo
        page.wait("/ and your login read: all good$/.test(document.getElementById('cfgCheckNote').textContent)")
        self.assertEqual(page.js(chosen), [["api2", "api2", False], ["acme/web", "acme/web (no longer watched)", True]])
        page.click(f"{web} .rundo")
        self.assertEqual(page.js(chosen)[1], ["acme/web", "web", False], "Undo: back as it was")
        page.click("#cfgSave")
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual([r["repo"] for r in saved["rules"]], ["api2", "acme/web"])
        entry = next(r for r in saved["repos"] if r["repo"] == "acme/api")
        self.assertEqual(entry["name"], "api2")
        repo = {"repo": "acme/api", "name": entry["name"], "host": "github.com"}
        self.assertEqual(prwatch.pr_settings(saved, repo, "mia")["review_level"], "none", "the rule still applies")
        self.assertEqual(page.errors(), [])

    def test_settings_rule_approval_box_shows_only_where_a_review_can_approve(self):
        """A rule's approval word reads "default (manual) / auto / manual" and shows only on a Full review or default
        rule; on Comments only and Not reviewed it hides, and Save drops an old value there."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(rules=[{"repo": "api", "author": "mia", "review_level": "comments", "auto_approve": True},
                                                  {"author": "james", "auto_approve": False}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        shown = "[...document.querySelectorAll('#ruleRows .ruleline')].map(r => !r.querySelector('[data-opt=auto_approve]').hidden)"
        self.assertEqual(page.js(shown), [False, True])
        self.assertEqual(page.js("dropdown.choices(document.querySelector('#ruleRows [data-q=auto_approve]')).map(c => c.label)"),
                         ["default (manual)", "auto", "manual"])

        def level(i, value):
            page.js(f"(s => {{ s.value = '{value}'; s.dispatchEvent(new Event('input', {{bubbles: true}})); return true; }})"
                    f"(document.querySelectorAll('#ruleRows [data-q=review_level]')[{i}])")
        for value, visible in (("full", True), ("none", False), ("", True), ("comments", False)):
            with self.subTest(level=value):
                level(1, value)
                self.assertEqual(page.js(shown)[1], visible)
        level(1, "")
        self.assertEqual(page.js("readForm().rules"), [{"repo": "api", "author": "mia", "review_level": "comments"},
                                                       {"author": "james", "auto_approve": False}],
                         "the hidden value is not sent")
        page.js("(s => { s.value = 'on'; s.dispatchEvent(new Event('input', {bubbles: true})); return true; })"
                "(document.querySelectorAll('#ruleRows [data-q=auto_approve]')[1])")
        page.click("#cfgSave")                            # saved for another change: the old value goes with it
        self.saved_and_closed(page)
        with open(box.config) as source:
            self.assertEqual(json.load(source)["rules"], [{"repo": "api", "author": "mia", "review_level": "comments"},
                                                          {"author": "james", "auto_approve": True}])
        self.assertEqual(page.errors(), [])

    def test_settings_rules_drag_within_their_group_and_the_grid_follows_an_edit(self):
        """Item: rules in four groups. A rule dragged by its grip moves within its group and Save writes the new order
        (the higher, the later in config.json); held over another group it lifts in red with the reason and a "can't
        drop here" line, and letting go puts it back. A built-in rule's word flips its switch in Repos, and the
        switch its word. The effective settings under the rules follow an edit before Save."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(groups={"web team": ["mia"], "ops": ["olga"]}, rules=[
            {"group": "web team", "review_level": "comments"}, {"group": "ops", "review_level": "none"},
            {"repo": "api", "review_level": "none"}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        self.section(page, "repos")
        self.assertFalse(page.js("cfgChanged()"), "drawn and read back: the same, in the same order")
        groups = "[...document.querySelectorAll('#ruleRows .rr-zone[data-rank=\"2\"] [data-q=who]')].map(w => w.value)"
        self.assertEqual(page.js(groups), ["ops", "web team"], "the later in config.json on top")
        drag = """((who, to, up) => {
            const row = name => [...document.querySelectorAll('#ruleRows .ruleline')].find(r => r.querySelector('[data-q=who]').value === name
              || name === 'api' && r.querySelector('[data-q=repo]').value === 'api');
            const grip = row(who).querySelector('.rr-grip'), target = row(to);
            target.scrollIntoView({block: 'center'});
            const x = grip.getBoundingClientRect().left + 4, y = target.getBoundingClientRect().top + 3;
            const fire = (kind, at) => grip.dispatchEvent(new PointerEvent(kind, {bubbles: true, pointerId: 1, button: 0, clientX: x, clientY: at}));
            fire('pointerdown', grip.getBoundingClientRect().top + 2); fire('pointermove', y);
            const held = {lifted: row(who).classList.contains('lifted'), said: (row(who).querySelector('.rr-err') || {}).textContent || '',
              line: [...document.querySelectorAll('.rr-drop')].map(d => d.textContent)};
            if (up) fire('pointerup', y);
            return held; })"""
        held = page.js(f"{drag}('web team', 'ops', true)")
        self.assertEqual(held, {"lifted": False, "said": "", "line": []})
        self.assertEqual(page.js(groups), ["web team", "ops"], "moved up within Authors")
        self.assertTrue(page.js("cfgChanged()"))
        held = page.js(f"{drag}('ops', 'api', false)")
        self.assertEqual(held, {"lifted": True, "line": ["can't drop here"], "said": "An author's rule always wins over a"
                                " repo's, wherever it sits: it stays in Authors or Repo + author."})
        page.js("document.dispatchEvent(new PointerEvent('pointerup', {bubbles: true, pointerId: 1})); 0")
        self.assertEqual(page.js("[document.querySelectorAll('.rr-drop, .ruleline.lifted, .rr-err').length]"), [0], "let go: back")
        self.assertEqual(page.js(groups), ["web team", "ops"], "and still in its place")
        self.assertEqual(page.js("[...document.querySelectorAll('#ruleRows .rr-grp')].map(g => g.lastElementChild.className)"),
                         ["rr-fixed"] * 4, "the switches: the lowest line of their group")
        self.assertEqual(page.js("dropdown.choices(document.querySelector('#rulesField [data-dd][data-b=\"level\"]')).map(c => c.value)"),
                         ["full", "comments", "ask", "none"], "Everyone's one question, four answers")
        api = "[...document.querySelectorAll('#ruleRows .ruleline')].find(r => r.querySelector('[data-q=repo]').value === 'api')"
        page.js(f"(s => {{ s.value = 'ask'; s.dispatchEvent(new Event('input', {{bubbles: true}})); return true; }})"
                f"({api}.querySelector('[data-q=review_level]'))")
        self.assertEqual(page.js(f"[{api}.querySelector('.rr-verb').textContent, {api}.querySelector('[data-q=review_level]')"
                                 ".closest('.wp').querySelector('.wp-w').textContent]"), ["are reviewed", "only when you ask"])
        cell = ("(row => row ? row.querySelector('td.c:last-child').textContent : '')([...document.querySelectorAll('#ruleGrid tr')]"
                ".find(tr => tr.querySelector('th') && tr.querySelector('th').textContent === 'api'))")
        page.wait(f"{cell} === 'Only when you ask'")    # the rule on api, just set
        page.js("(s => { s.value = 'comments'; s.dispatchEvent(new Event('input', {bubbles: true})); return true; })"
                "([...document.querySelectorAll('#ruleRows .ruleline')].find(r => r.querySelector('[data-q=repo]').value === 'api')"
                ".querySelector('[data-q=review_level]'))")
        page.wait(f"{cell} === 'Comments only'")          # unsaved: the grid follows
        switch = "document.querySelector('#repoRows .rline[data-repo=\"acme/api\"] [data-r=auto_review]')"
        page.js("(s => { s.value = 'off'; s.dispatchEvent(new Event('input', {bubbles: true})); return true; })"
                "(document.querySelector('#rulesField [data-dd][data-b=\"repo:acme/api\"]'))")
        self.assertFalse(page.js(f"{switch}.checked"), "the built-in rule's word flips the repo's switch")
        page.wait("[...document.querySelectorAll('#rulesField [data-fixed=repo] .rr-lost')]"
                  ".some(note => note.textContent === 'the rules above win for every api PR')")   # the rules on api win
        self.assertEqual(page.js(cell), "Comments only", "a repo's switch is the lowest rule on that repo")
        web = "document.querySelector('#repoRows .rline[data-repo=\"acme/web\"] [data-r=auto_review]')"
        page.js(f"(box => {{ box.checked = false; box.dispatchEvent(new Event('input', {{bubbles: true}})); return true; }})({web})")
        self.assertEqual(page.js("document.querySelector('#rulesField [data-dd][data-b=\"repo:acme/web\"]').value"), "off",
                         "and the switch its word")
        page.js("(s => { s.value = 'comments'; s.dispatchEvent(new Event('input', {bubbles: true})); return true; })"
                "(document.querySelector('#rulesField [data-dd][data-b=\"level\"]'))")
        self.assertEqual(page.js("[$('f_review_level').value, $('f_review_level').textContent]"), ["comments", "Comments only"],
                         "Everyone's answer is what a review may do in Reviews, and its box shows it")
        page.js("(s => { s.value = 'ask'; s.dispatchEvent(new Event('input', {bubbles: true})); return true; })"
                "(document.querySelector('#rulesField [data-dd][data-b=\"level\"]'))")
        self.assertFalse(page.js("document.getElementById('f_auto_review_on').checked"),
                         "Everyone's Only when you ask: the switch in Reviews off")
        self.assertTrue(page.js("document.querySelector('#rulesField [data-dd][data-b=\"repo:acme/web\"]').disabled"),
                        "off for all: the repos' words greyed, as their switches")
        for answer in ("none", "ask"):                  # Not reviewed, then Only when you ask
            page.js(f"(s => {{ s.value = '{answer}'; s.dispatchEvent(new Event('input', {{bubbles: true}})); return true; }})"
                    "(document.querySelector('#rulesField [data-dd][data-b=\"level\"]'))")
        self.assertEqual(page.js("$('f_review_level').value"), "comments",
                         "a review may then leave comments only: Full review is never picked for you")
        page.click("#cfgSave")
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual(saved["rules"], [{"group": "ops", "review_level": "none"}, {"group": "web team", "review_level": "comments"},
                                          {"repo": "api", "review_level": "comments"}])
        self.assertEqual({r["repo"]: r.get("auto_review", True) for r in saved["repos"]}, {"acme/api": False, "acme/web": False})
        self.assertFalse(saved["auto_review"]["on"])
        self.assertEqual(saved["review_level"], "comments")
        self.assertEqual(page.errors(), [])

    def test_settings_a_right_hand_cell_of_the_grid_shows_its_tooltip_whole_inside_the_window(self):
        """Bug: a right-hand cell of the effective settings showed its tooltip cut mid-word at the pane's edge (the
        maintainer, 2026-10-09: "tooltips get cut"). It sits at the end of the page as the "?" tooltips do
        (ui/tipplace/): under the cell or above it, 8 px inside the window, on top at its corners. Hover and keyboard
        focus show it, also on a cell Tab scrolls into view; leaving, a scroll or Escape hides it."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(groups={"web team": ["mia"], "ops": ["olga"]}, rules=[
            {"group": "web team", "review_level": "comments"}, {"group": "ops", "review_level": "none"},
            {"repo": "api", "review_level": "ask"}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.call("Emulation.setDeviceMetricsOverride", {"width": 760, "height": 700, "deviceScaleFactor": 1, "mobile": False})
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRule')")
        self.section(page, "rulesField")
        page.wait("document.querySelectorAll('#ruleGrid td.c').length > 3")
        last = "[...document.querySelectorAll('#ruleGrid tr')][1].querySelector('td.c:last-child')"
        settled = "new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))"
        page.js(f"{last}.scrollIntoView({{block: 'center'}}); {settled}")   # its scroll is over before the hover
        tip = "(t => [!!t && !t.hidden, t ? t.parentElement === document.body : false])(document.getElementById('ruleGridTip'))"
        placed = f"""((t, cell) => {{
            const r = t.getBoundingClientRect(), c = cell.getBoundingClientRect();
            t.style.pointerEvents = 'auto';               // elementFromPoint skips a box the mouse goes through
            const top = [[r.left + 10, r.top + 10], [r.right - 10, r.top + 10], [r.left + 10, r.bottom - 10],
              [r.right - 10, r.bottom - 10]].every(([x, y]) => t.contains(document.elementFromPoint(x, y)));   // inside its round corners
            t.style.pointerEvents = '';
            return {{inside: r.left >= 8 && r.top >= 8 && r.right <= innerWidth - 8 && r.bottom <= innerHeight - 8,
              onTop: top, offCell: r.top >= c.bottom || r.bottom <= c.top, said: cell.textContent.startsWith(t.querySelector('b').textContent),
              described: cell.getAttribute('aria-describedby')}}; }})(document.getElementById('ruleGridTip'), {last})"""
        self.assertGreater(page.js(f"{last}.getBoundingClientRect().left + 330"), 760, "a cell whose old tooltip ran past the pane")
        page.js(f"{last}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")
        self.assertEqual(page.js(tip), [True, True], "hover shows it, at the end of the page")
        self.assertEqual(page.js(placed), {"inside": True, "onTop": True, "offCell": True, "said": True, "described": "ruleGridTip"})
        page.js(f"{last}.dispatchEvent(new MouseEvent('mouseout', {{bubbles: true, relatedTarget: document.body}})); 0")
        self.assertEqual(page.js(f"[{tip}[0], {last}.hasAttribute('aria-describedby')]"), [False, False], "leaving hides it")
        scroll = "(m => { m.scrollTop += m.scrollTop > 40 ? -40 : 40; })(document.getElementById('cfgMain')); 0"
        page.js(f"{last}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")
        page.js(scroll)
        page.wait(f"!{tip}[0]")                            # a scroll hides it

        away = f"""((m, cell) => {{                         // the cell out of the pane's view, above or below it
            const out = () => {{ const c = cell.getBoundingClientRect(), p = m.getBoundingClientRect(); return c.bottom < p.top || c.top > p.bottom; }};
            m.scrollTop -= m.getBoundingClientRect().bottom - cell.getBoundingClientRect().top + 10;
            if (!out()) m.scrollTop += cell.getBoundingClientRect().bottom - m.getBoundingClientRect().top + 10;
            return out(); }})(document.getElementById('cfgMain'), {last})"""
        self.assertTrue(page.js(away), "the right-hand cell scrolled out of view")
        page.js(f"{last}.previousElementSibling.focus({{preventScroll: true}}); {settled}")
        page.key("Tab", 9)                                # Tab brings the cell into view and focuses it
        page.wait(f"{tip}[0]")
        self.assertEqual(page.js(tip), [True, True], "keyboard focus shows it, after the scroll that brought the cell in")
        self.assertEqual(page.js(placed), {"inside": True, "onTop": True, "offCell": True, "said": True, "described": "ruleGridTip"})
        self.assertEqual(page.js("document.activeElement.getAttribute('aria-describedby')"), "ruleGridTip")
        page.js(scroll)
        page.wait(f"!{tip}[0]")                            # a scroll hides it, the focused cell's too
        page.js(f"{last}.dispatchEvent(new MouseEvent('mouseover', {{bubbles: true}})); 0")
        self.assertTrue(page.js(tip)[0])
        page.key("Escape", 27)
        self.assertFalse(page.js(tip)[0], "Escape hides it")
        self.assertEqual(page.errors(), [])

    def test_settings_group_members_are_a_list_with_add_and_remove(self):
        """A group is one line (its name, its members, Edit, ×); Edit opens its members, one row per login with × on
        it, and the box under them adds by Enter: a paste with commas or spaces adds several, a login already there or
        nothing is ignored; Delete on a focused row removes it. Save keeps the list of logins; at phone width nothing
        runs off."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(groups={"web team": ["mia"]}))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.querySelector('#groupRows .gline')")
        self.section(page, "repos")
        members = "[...document.querySelectorAll('#groupRows .members li')].map(li => li.dataset.login)"
        rows = "[...document.querySelectorAll('#groupRows .members li')].map(li => li.textContent)"
        self.assertEqual(page.js("[document.querySelector('#groupRows .gwho').textContent, document.querySelector('#groupRows .gedit').hidden]"),
                         ["mia", True], "one line: its members, the list closed")
        page.click("#groupRows [data-g=edit]")
        self.assertEqual(page.js("[document.querySelector('#groupRows [data-g=edit]').textContent, document.querySelector('#groupRows .gwho').textContent]"),
                         ["Done", "1 person"])
        self.assertEqual(page.js(rows), ["mia×"])
        self.assertEqual(page.js("document.querySelectorAll('#groupRows [data-g=logins]').length"), 0, "no comma field")
        add = "document.querySelector('#groupRows [data-g=add]')"
        page.js(f"{add}.focus()")
        page.call("Input.insertText", {"text": "james"})
        page.key("Enter", 13)                             # Enter adds; it does not save
        self.assertEqual(page.js(members), ["mia", "james"])
        self.assertEqual([page.js(f"{add}.value"), page.js(f"document.activeElement === {add}")], ["", True])
        self.assertTrue(page.js("document.getElementById('settings').classList.contains('open')"))
        page.call("Input.insertText", {"text": "ana, @bo  cy"})  # a paste: three; "@bo" is bo
        page.key("Enter", 13)
        self.assertEqual(page.js(members), ["mia", "james", "ana", "bo", "cy"])
        page.call("Input.insertText", {"text": "MIA, ana"})       # already there: nothing
        page.key("Enter", 13)
        page.key("Enter", 13)                             # empty: nothing
        self.assertEqual(page.js(members), ["mia", "james", "ana", "bo", "cy"])
        page.click("#groupRows .members li[data-login=bo] [data-unmember]")
        self.assertEqual(page.js(members), ["mia", "james", "ana", "cy"])
        self.assertEqual(page.js("document.activeElement.dataset.login"), "cy", "the focus moves to the next row")
        page.js("document.querySelector('#groupRows .members li[data-login=james]').focus()")
        page.key("Delete", 46)
        self.assertEqual(page.js(members), ["mia", "ana", "cy"])
        page.js("document.querySelector('#groupRows .members li[data-login=ana]').focus()")
        page.key("Backspace", 8)
        self.assertEqual(page.js(members), ["mia", "cy"])
        named = page.js("(p => [p.author, p.authorName])(allPrs().find(p => p.authorName && p.authorName !== p.author))")
        page.js(f"{add}.focus()")
        page.call("Input.insertText", {"text": named[0]})
        page.key("Enter", 13)
        self.assertEqual(page.js(f"document.querySelector('#groupRows .members li[data-login=\"{named[0]}\"]').title"), named[1],
                         "the name on hover")
        page.click(f'#groupRows .members li[data-login="{named[0]}"] [data-unmember]')
        page.js(f"{add}.focus()")
        page.call("Input.insertText", {"text": "ana"})
        page.key("Enter", 13)
        self.assertEqual(page.js(members), ["mia", "cy", "ana"])
        self.assertEqual(page.js("readForm().groups"), {"web team": ["mia", "cy", "ana"]})
        for width in (390, 320):
            page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": False})
            page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                    " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
            with self.subTest(width=width):
                right = page.js("Math.max(...[...document.querySelectorAll('#groupRows .gline *')].map(e => e.getBoundingClientRect().right))")
                self.assertLessEqual(right, width)
        page.click("#cfgSave")
        self.saved_and_closed(page)
        with open(box.config) as source:
            self.assertEqual(json.load(source)["groups"], {"web team": ["mia", "cy", "ana"]})
        self.assertEqual(page.errors(), [])

    def test_settings_group_names_show_whole_in_one_column(self):
        """The maintainer saw "…-dotnet" as "…-d": the names were 70 px wide. Now they take one column as wide as the
        longest name (70 px at least, a third of the row at most), set from the names, and it follows a rename as you
        type; past a third a name ends in an ellipsis, the whole name on hover. The member line and the opened member
        list start at that column."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c.update(groups={"backend-dotnet": ["mia"], "qa": ["bo"]}))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.querySelector('#groupRows .gline')")
        self.section(page, "repos")
        names = "[...document.querySelectorAll('#groupRows .gname')]"
        whole = f"{names}.map(n => n.scrollWidth <= n.clientWidth)"
        widths = f"{names}.map(n => Math.round(n.getBoundingClientRect().width))"
        row = "document.querySelector('#groupRows .gline').clientWidth"
        self.assertEqual(page.js(whole), [True, True], "a 14-letter name shows whole")
        first, second = page.js(widths)
        self.assertEqual(first, second, "the longest name sets the column for all")
        self.assertGreater(first, 70)
        page.click("#groupRows .gline:nth-child(2) [data-g=edit]")
        start = "(r => Math.round(r.querySelector('{}').getBoundingClientRect().left - r.getBoundingClientRect().left))"
        self.assertEqual(page.js(f"[...document.querySelectorAll('#groupRows .gline')].map({start.format('.gwho')})"),
                         [first + 12] * 2, "the member lines start at the column (2 px padding, 10 px gap)")
        self.assertEqual(page.js(f"{start.format('.members')}(document.querySelector('#groupRows .gline:nth-child(2)'))"),
                         first + 12, "and the opened member list")
        rename = "document.querySelector('#groupRows .gline:nth-child(2) .gname')"
        page.js(f"{rename}.focus(); {rename}.select()")
        page.call("Input.insertText", {"text": "qa-and-release-team"})
        wider = page.js(widths)
        self.assertGreater(wider[0], first, "a long rename widens it as you type")
        self.assertEqual(wider[0], wider[1])
        self.assertEqual(page.js(whole), [True, True])
        long = "everyone-who-reviews-the-mobile-apps-each-week"
        page.js(f"{rename}.select()")
        page.call("Input.insertText", {"text": long})
        page.js(f"{rename}.blur()")
        third = page.js(f"{row} / 3")
        self.assertLessEqual(page.js(widths)[1], third + 1, "a third of the row at most")
        self.assertEqual(page.js(whole), [True, False])
        self.assertEqual(page.js(f"getComputedStyle({rename}).textOverflow"), "ellipsis")
        hover = "(n => { n.dispatchEvent(new MouseEvent('mouseover', {bubbles: true})); return n.title; })"
        self.assertEqual(page.js(f"{hover}({rename})"), long, "the whole name on hover")
        self.assertEqual(page.js(f"{hover}(document.querySelector('#groupRows .gname'))"), "", "a whole one has none")
        drop = "document.querySelector('#groupRows .gline:nth-child(2) [data-drop]')"
        self.assertEqual(page.js(f"[{drop}.textContent, {drop}.classList.contains('danger')]"), ["Remove", True],
                         "a red Remove, never an × that reads as closing Edit")
        page.click("#groupRows .gline:nth-child(2) [data-drop]")
        self.assertEqual(page.js(widths), [first], "a removed group's name no longer sets it")
        self.assertEqual(page.errors(), [])

    def test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice(self):
        """The maintainer: "how about we create a plugin or component whatever for the dropdown ... this way we have more
        control and don't rely on macos": the app's WebKit drew the author's datalist as wide as its field ("bayv",
        "Dani"). Now a rule's words and a group's "+ add a GitHub login" open one list of ours (ui/dropdown/): as wide as
        its widest choice, never past the window, under its word or above it where there is no room, about 10 rows
        before it scrolls; ↑ ↓ Enter Esc, typing narrows it, Tab goes on; a listbox for a screen reader, the field keeping
        the focus. No select and no datalist is left in Rules. On a phone a rule's settings wrap inside its row, and a
        name wider than the row scrolls inside its word (the typed word used to follow its text past the row); a rule's
        problem goes on a line under its sentence."""
        box = Sandbox()
        self.addCleanup(box.close)
        name, long = "backend-release-owners", "everyone-who-reviews-the-mobile-apps-each-week"   # a group's, as a login's
        box.edit_config(lambda c: c.update(groups={name: ["mia"], long: ["bo"]},
                                           rules=[{"author": "mia", "review_level": "comments"}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.querySelector('#ruleRows .ruleline [data-q=who]')")
        self.section(page, "repos")
        self.assertEqual(page.js("document.querySelectorAll('#rulesField select, #rulesField datalist, #rulesField [list]').length"),
                         0, "no list of the system's is left in Rules")
        who = "document.querySelector('#ruleRows .ruleline [data-q=who]')"
        level = "document.querySelector('#ruleRows .ruleline [data-q=review_level]')"
        shown, lit, opened, rect, laid = self.DD_SHOWN, self.DD_LIT, self.DD_OPENED, self.DD_RECT, self.DD_LAID
        settings = "document.getElementById('settings').classList.contains('open')"

        page.js(f"{who}.scrollIntoView({{block: 'center'}}); new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")   # room under it: the list opens under its word; its scroll event has passed
        page.js(f"(el => {{ el.focus(); el.select(); }})({who}); 0")
        self.assertFalse(page.js(opened), "the focus alone opens nothing")
        page.call("Input.insertText", {"text": "e"})        # typed: the list under it, narrowed to what the field holds
        names = page.js(shown)
        self.assertIn(name, names)
        self.assertIn(long, names)
        self.assertTrue(all("e" in n.lower() for n in names), names)
        self.assertEqual(page.js(f"[document.getElementById('ddList').getAttribute('role'), {who}.getAttribute('aria-expanded'),"
                                 f" {who}.getAttribute('aria-controls'), document.activeElement === {who}]"),
                         ["listbox", "true", "ddList", True], "a listbox; the field keeps the focus")
        self.assertIsNone(page.js(lit), "nothing lit until ↓: Enter stays the field's own")
        listed = page.js(f"{rect}(document.getElementById('ddList'))")
        self.assertGreaterEqual(listed[4] + 1, page.js(f"{laid}({json.dumps(long)})") + 16, "the widest name shows whole")
        word = page.js(f"{rect}({who}.closest('.wp'))")
        self.assertLess(word[4], page.js(f"{laid}({json.dumps(name)})"), "the word keeps its own width")
        self.assertGreaterEqual(listed[1], word[3], "under its word")
        self.assertEqual(listed[0], word[0])
        page.call("Input.insertText", {"text": "very"})     # "every…": one left
        self.assertEqual(page.js(shown), [long])
        page.key("ArrowDown", 40)
        self.assertEqual(page.js(lit), long)
        self.assertEqual(page.js(f"{who}.getAttribute('aria-activedescendant')"), page.js("document.querySelector('#ddList .at').id"))
        page.key("Enter", 13)
        self.assertEqual(page.js(f"[{who}.value, {opened}, {settings}]"), [long, False, True],
                         "Enter picks it, and neither saves nor closes Settings")
        page.key("Tab", 9)
        self.assertTrue(page.js(f"document.activeElement === {level}"), "Tab reaches the next word")
        page.js("new Promise(done => { let timer; const quiet = () => { clearTimeout(timer); timer = setTimeout(() => { seen.disconnect(); done(0); }, 400); };"
                " const seen = new MutationObserver(quiet); seen.observe(document.getElementById('ruleRows'), {childList: true, subtree: true,"
                " attributes: true}); quiet(); })")       # the pick's save drew the rules again: a list opened before that closes with it

        page.click("#ruleRows .ruleline [data-q=review_level]")
        labels, choices = page.js(f"[{shown}, dropdown.choices({level}).map(c => c.label)]")
        self.assertEqual(labels, choices, "a click opens the word's list, every choice in it")
        self.assertEqual(page.js(lit), page.js(f"dropdown.chosen({level}).label"), "the one in force lit")
        self.assertEqual(page.js(f"[{level}.getAttribute('role'), {level}.getAttribute('aria-expanded')]"), ["combobox", "true"])
        page.key("ArrowDown", 40)
        self.assertEqual(page.js(lit), labels[(labels.index(page.js(f"dropdown.chosen({level}).label")) + 1) % len(labels)])
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[{opened}, {settings}, {level}.value]"), [False, True, "comments"],
                         "Esc closes the list, not Settings, and picks nothing")
        page.key("ArrowDown", 40)                            # the keyboard opens it too
        self.assertTrue(page.js(opened))
        for letter, code in (("n", 78), ("o", 79), ("t", 84)):   # typing narrows it, the first match lit
            page.key(letter, code)
        self.assertEqual(page.js(shown), [label for label in labels if "not" in label.lower()])
        page.key("Enter", 13)
        self.assertEqual(page.js(f"[{level}.value, {opened}, document.activeElement === {level}]"), ["none", False, True])
        self.assertEqual(page.js(f"{level}.textContent"), page.js(f"(c => c.word || c.label)(dropdown.chosen({level}))"),
                         "the word shows the pick")
        second = page.js(f"dropdown.choices({level})[1].value")
        page.click("#ruleRows .ruleline [data-q=review_level]")
        page.js("document.querySelectorAll('#ddList [role=option]')[1].click(); 0")   # a press on a row picks it
        self.assertEqual(page.js(f"[{level}.value, {opened}]"), [second, False])
        page.js(f"{level}.focus(); 0")
        for key, code in (("Enter", 13), (" ", 32)):      # a closed word: the key opens it once, its click never shuts it
            page.key(key, code)
            self.assertTrue(page.js(opened), key)
            page.key("Escape", 27)
        every = ("[...document.querySelectorAll('#rulesField [data-dd]:not(:disabled)')].map(w => { w.click();"
                 " const rows = [...document.querySelectorAll('#ddList [role=option]')].map(o => o.textContent); dropOpen.close();"
                 " return [w.getAttribute('aria-label'), JSON.stringify(rows) === JSON.stringify(dropdown.choices(w).map(c => c.label))]; })")
        words = page.js(every)
        self.assertGreaterEqual(len(words), 10, "the rule's repo, answer and switches, and the built-in rules' words")
        self.assertEqual([word for word in words if not word[1]], [], "every word opens its list, every choice in it")

        page.click("#groupRows .gline [data-g=edit]")      # a group's "+ add a GitHub login": the same list
        add = "document.querySelector('#groupRows .gline [data-g=add]')"
        page.js(f"{add}.focus(); 0")
        page.key("ArrowDown", 40)
        picked = page.js(lit)
        self.assertIsNotNone(picked, "↓ opens the logins on the page, the first lit")
        page.key("Enter", 13)
        self.assertIn(picked, page.js("[...document.querySelectorAll('#groupRows .gline .members li')].map(li => li.dataset.login)"),
                      "a pick adds the login")
        self.assertEqual(page.js(f"[{add}.value, {opened}, {settings}]"), ["", False, True])

        logins = json.dumps([f"login-{i}" for i in range(30)])   # more than 10: it scrolls
        page.js(f"dropdown.list('ruleAuthors', {logins}); {who}.focus(); dropOpen.show({who}, 'login', -1); 0")
        self.assertEqual(page.js("(l => [l.scrollHeight > l.clientHeight, Math.round(l.clientHeight"
                                 " / l.querySelector('[role=option]').offsetHeight)])(document.getElementById('ddList'))"), [True, 10])
        page.js("dropOpen.close(); 0")
        low = ("(() => { const b = document.createElement('button'); b.id = 'lowWord'; b.setAttribute('aria-label', 'Low');"
               " b.dataset.dd = ''; b.dataset.choices = JSON.stringify(['one', 'two', 'three'].map(v => ({value: v, label: v})));"
               " b.value = 'one'; b.style.cssText = 'position: fixed; left: 40px; bottom: 4px'; document.body.append(b);"
               " dropOpen.show(b); return true; })()")
        page.js(low)                                         # no room under its word: it opens upward
        self.assertLessEqual(page.js(f"{rect}(document.getElementById('ddList'))")[3], page.js(f"{rect}($('lowWord'))")[1])
        page.js("dropOpen.close(); $('lowWord').remove(); 0")

        page.call("Emulation.setDeviceMetricsOverride", {"width": 320, "height": 900, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 320"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        inside = ("[...document.querySelectorAll('.rulesf .rr-row')].every(row => [...row.querySelectorAll('.rr-s *')]"
                  ".every(e => e.getBoundingClientRect().right <= row.getBoundingClientRect().right + 1))")
        self.assertTrue(page.js(inside), "on a phone, every rule's settings wrap inside its row")
        self.assertEqual(page.js(f"[{who}.value, {who}.scrollWidth > {who}.clientWidth]"), [long, True],
                         "a name wider than the row keeps whole and scrolls inside its word")
        page.js(f"dropdown.list('ruleAuthors', [{json.dumps(long)}]); {who}.focus(); dropOpen.show({who}, '', -1); 0")
        listed = page.js(f"{rect}(document.getElementById('ddList'))")
        self.assertGreaterEqual(listed[0], 8, "the window caps it")
        self.assertLessEqual(listed[2], 312)
        self.assertTrue(page.js("(o => o.scrollWidth <= o.clientWidth)(document.querySelector('#ddList [role=option]'))"),
                        "a name wider than a phone wraps, never cut")
        page.js(f"dropOpen.close(); (el => {{ el.focus(); el.select(); }})({who}); 0")
        page.call("Input.insertText", {"text": "b@d"})
        self.assertEqual(page.js(f"(row => [!row.querySelector(':scope > .err').hidden, row.querySelector(':scope > .err')"
                                 f".getBoundingClientRect().top >= row.querySelector('.rr-s').getBoundingClientRect().bottom,"
                                 f" {who}.clientWidth > 0])({who}.closest('.ruleline'))"), [True, True, True],
                         "a rule's problem goes on a line under it, the sentence keeps its width")
        self.assertEqual(page.errors(), [])

    def test_settings_check_as_you_type_says_what_save_says(self):
        """The page checks as you type with its own few lines, Save with the server's; both read the same rules, and
        the same value must get the same answer. Each value goes into its field, then the form goes to the server as
        Save sends it (check only): a wrong one breaks its rule on both sides, one at its edge passes both, and the
        near ones (300.5, 3e2, -0, " 7:05 ", https://) get one answer."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_update_check_interval')")
        rules = page.js("cfgRules")
        lists = sorted(key for key, rule in rules.items() if rule.get("choices"))   # a list: only its choices are typed
        self.assertEqual(lists, sorted(["review_level", "auto_merge.method", "auto_review.when_busy"] + [
            f"auto_review.models.{kind}.{field}" for kind in ("full", "recheck", "mine_first", "mine_recheck",
                                                              "description", "conflict", "checks", "channel",
                                                              "planning", "building")
            for field in ("model", "effort")]))
        rules = {key: rule for key, rule in rules.items() if key not in lists}
        both = """(async values => {
            drawConfig(cfgLoaded, {});
            Object.entries(values).forEach(([key, value]) => {
              const f = document.querySelector(`#cfgForm [data-key="${key}"]`);
              if (f.classList.contains('timefield')) f.dataset.value = value; else f.value = value;   // a time field: its seconds
              f.dispatchEvent(new Event('input', {bubbles: true}));
            });
            const typing = {};
            document.querySelectorAll('#cfgForm [aria-invalid="true"]').forEach(n => { const f = n.closest('[data-key]');
              typing[f.dataset.key] = document.getElementById('e_' + f.id).textContent; });
            return [typing, (await post('/api/config', {config: readForm(), check: true})).errors];
          })(VALUES)"""
        wrong = {"github_host": "git hub", "me": "", "label": "a label", "check_interval": "29",
                 "errors.still_failing_minutes": "-1", "jira_site": "acme.atlassian.net", "auto_review.max_lines": "-1",
                 "auto_review.max_per_day": "2.5", "working_hours.from": "24:00", "working_hours.to": "7pm",
                 "auto_review.session_minutes": "0", "auto_review.stay_open_minutes": "-1", "update_check_interval": "299",
                 "update_branch": "no branch", "auto_review.quiet_minutes": "-1",
                 "after_hours_interval": "59", "auto_review.max_wait": "59", "auto_review.at_once.prs": "9",
                 "auto_review.at_once.mine": "0", "merged_keep": "59", "tickets.at_once": "5"}
        self.assertEqual(sorted(wrong), sorted(rules), "a wrong value for each rule")
        edge = {"check_interval": "30", "update_check_interval": "300", "errors.still_failing_minutes": "0",
                "auto_review.max_lines": "1", "auto_review.max_per_day": "0", "working_hours.from": "7:30",
                "working_hours.to": "23:59", "auto_review.session_minutes": "1", "auto_review.stay_open_minutes": "0",
                "jira_site": "https://acme.atlassian.net/", "label": "my.label-2", "update_branch": "",
                "auto_review.quiet_minutes": "0", "after_hours_interval": "60", "auto_review.max_wait": "60",
                "merged_keep": "60", "tickets.at_once": "4"}
        off = {"check_interval": "0", "update_check_interval": "0", "auto_review.max_lines": "0", "after_hours_interval": "0",
               "auto_review.max_wait": "0", "merged_keep": "0"}
        near = {"check_interval": "30.5", "update_check_interval": "3e2", "errors.still_failing_minutes": "-0",
                "auto_review.max_lines": "1.0", "auto_review.max_per_day": "-1", "working_hours.from": " 7:05 ",
                "working_hours.to": "07:5", "auto_review.session_minutes": "0.9", "auto_review.stay_open_minutes": "1e1",
                "github_host": "ghe.acme.io:8443", "jira_site": "https://"}
        for name, values, wanted in (("wrong", wrong, {key: rule["rule"] for key, rule in rules.items()}), ("edge", edge, {}),
                                     ("off", off, {}), ("near", near, {key: rules[key]["rule"] for key in (
                                         "check_interval", "auto_review.max_per_day", "working_hours.to",
                                         "auto_review.session_minutes", "jira_site")})):
            typing, saving = page.js(both.replace("VALUES", json.dumps(values)))
            self.assertEqual(typing, saving, f"{name}: as you type and on Save")
            self.assertEqual(typing, wanted, name)
        page.js("closeSettings()")
        self.assertEqual(page.errors(), [])

    def test_model_per_review_a_row_per_kind_a_hand_written_value_red_on_its_row_and_no_trial_line(self):
        """Settings → Reviews, Model per review: a row per kind, its model and effort lists with the value in force
        (Default, Claude Code's own, for every kind; no row has a trial line); a value config.json has by hand that is
        none of the choices shows, red under its own row only, and Save refuses it; a choice fixes it and Save keeps
        every kind's two values. Each Default choice says what it is: Claude Code's effort from its settings.json, its
        model from a session that ran on it (bin/reviews/claudedefaults.py); the effort's, what the row's model gets
        (its own modelSettings entry), as the model list changes."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: c["auto_review"].update(model="", effort="", models={"conflict": {"model": "gpt"}}))
        claude = os.path.join(box.home, ".claude")
        os.makedirs(os.path.join(claude, "projects", "-code"), exist_ok=True)
        with open(os.path.join(claude, "settings.json"), "w") as out:   # the sandbox's own Claude Code
            json.dump({"effortLevel": "high", "modelSettings": {"claude-opus-5-5": {"effortLevel": "xhigh"}}}, out)
        for session, model, ran_on in (("s1", "default", "claude-opus-5-5"), ("s2", "sonnet", "claude-sonnet-5-5")):
            with open(os.path.join(claude, "projects", "-code", session + ".jsonl"), "w") as out:
                out.write(json.dumps({"type": "assistant", "message": {"model": ran_on}}) + "\n")
            with open(os.path.join(box.state, "sessions.log"), "a") as out:
                out.write(json.dumps({"at": prwatch.clock().strftime(prwatch.STAMP), "event": "start",
                                      "tmux": "pr-watch-" + session, "session": session, "model": model}) + "\n")
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_auto_review_models_full_model')")
        rows = page.js("[...document.querySelectorAll('#modelField .mrow')].map(r => [r.querySelector('.name').textContent,"
                       " ...[...r.querySelectorAll('[data-dd]')].map(s => s.value)])")
        self.assertEqual(rows, [["Full review of others' PRs", "default", "default"], ["Recheck of others' PRs", "default", "default"],
                                ["Your first private review", "default", "default"], ["Your private recheck", "default", "default"],
                                ["Description-only pass", "default", "default"], ["Conflict pass", "gpt", "default"],
                                ["Failing-check pass", "default", "default"], ["Answering your session", "default", "default"],
                                ["Planning a ticket", "default", "default"], ["Building a ticket", "default", "default"]])
        self.assertEqual(page.js("$('f_auto_review_models_full_model').textContent"), "Default (recommended)",
                         "the box says the name only, as /model does")
        self.assertEqual(page.js("document.querySelectorAll('#modelField .mtrial').length"), 0, "no row says trial")
        self.assertEqual(page.js("dropdown.choices($('f_auto_review_models_full_model')).map(o => o.value + '=' + o.label)"),
                         ["default=Default (recommended)", "opus=Opus", "fable=Fable", "sonnet=Sonnet", "haiku=Haiku"])
        page.js("location.hash = '#settings/auto_review.models.full.model'; 0")   # its section, Reviews, shows
        page.wait("document.activeElement.id === 'f_auto_review_models_full_model'")
        page.js("$('f_auto_review_models_full_model').click(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#ddList [role=option]')].map(o => o.textContent)"),
                         ["Default (recommended) · Opus 5.5 · Best for everyday, complex tasks",
                          "Opus · Opus 5.5 · Best for everyday, complex tasks",
                          "Fable · Fable 5.1 · Most capable for your hardest and longest-running tasks",
                          "Sonnet · Sonnet 5.5 · Efficient for routine tasks", "Haiku · Haiku 5.5 · Fastest for quick answers"],
                         "the open list adds each model's version and line (a session's, the cache's, else the table's)")
        page.key("Escape", 27)                            # closes the list, not Settings
        page.wait("!document.getElementById('ddList')")
        for word in ("haiku", "fable"):
            page.js("document.getElementById('cfgSearch').focus(); document.getElementById('cfgSearch').select()")
            page.call("Input.insertText", {"text": word})
            self.assertTrue(page.js("document.getElementById('modelField').getClientRects().length > 0"),
                            f"Settings' search for {word} finds Model per review")
        page.key("Escape", 27)
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        efforts = "dropdown.choices($('f_auto_review_models_KIND_effort')).map(o => o.label)"
        self.assertEqual(page.js(efforts.replace("KIND", "full")),
                         ["Default (Extra high)", "Low", "Medium", "High", "Extra high", "Max"],
                         "Opus, Claude Code's own model here: its own modelSettings entry, not the top effortLevel")
        pick = ("(() => { const f = document.getElementById('f_auto_review_models_mine_recheck_model'); f.value = 'MODEL';"
                " ['input', 'change'].forEach(t => f.dispatchEvent(new Event(t, {bubbles: true}))); })()")
        page.js(pick.replace("MODEL", "sonnet"))
        self.assertEqual(page.js(efforts.replace("KIND", "mine_recheck"))[0], "Default (High)",
                         "Sonnet 5.5 has no entry of its own")
        page.js(pick.replace("MODEL", "opus"))
        self.assertEqual([page.js(efforts.replace("KIND", "mine_recheck"))[0],
                          page.js("$('f_auto_review_models_mine_recheck_effort').textContent")],
                         ["Default (Extra high)"] * 2, "the list and its box follow the row's model")
        page.js(pick.replace("MODEL", "sonnet"))
        self.assertEqual(page.js(efforts.replace("KIND", "mine_recheck"))[0], "Default (High)", "and back")
        self.assertEqual(page.js("dropdown.choices($('f_review_level'))[0].label"), "Default (Comments only)",
                         "a list of the sheet's own says its default too")
        self.assertEqual(page.js("[[...document.querySelectorAll('#cfgForm .field.bad')].map(f => f.querySelector('.name').textContent),"
                                 " document.getElementById('e_f_auto_review_models_conflict_model').textContent]"),
                         [["Conflict pass · model"], "default, opus, fable, sonnet or haiku"], "only the list at fault")
        page.js("(() => { const f = document.getElementById('f_auto_review_models_conflict_effort'); f.value = 'low';"
                " f.dispatchEvent(new Event('input', {bubbles: true})); })()")
        self.assertEqual(page.js("[...document.querySelectorAll('#cfgForm .field.bad')].length"), 1,
                         "a change of the other list leaves the wrong one red")
        self.assertEqual(page.js("(async () => (await post('/api/config', {config: readForm(), check: true})).errors)()"),
                         {"auto_review.models.conflict.model": "default, opus, fable, sonnet or haiku"})
        page.js("(() => { for (const [id, v] of [['f_auto_review_models_conflict_model', 'sonnet'], ['f_auto_review_models_mine_recheck_model', 'opus']]) {"
                " const f = document.getElementById(id); f.value = v; ['input', 'change'].forEach(t => f.dispatchEvent(new Event(t, {bubbles: true}))); } })()")
        self.assertEqual(page.js("[document.querySelectorAll('#cfgForm .field.bad').length, document.getElementById('cfgSave').hidden,"
                                 " document.getElementById('cfgCount').textContent]"), [0, False, "3 changes · Reviews"])
        page.click("#cfgSave")
        self.saved_and_closed(page)
        models = json.loads(open(box.config).read())["auto_review"]["models"]
        self.assertEqual((models["conflict"], models["mine_recheck"], models["full"]),
                         ({"model": "sonnet", "effort": "low"}, {"model": "opus", "effort": "default"},
                          {"model": "default", "effort": "default"}))
        back = json.loads(open(box.config).read())       # Undo last save names a Default as its row says it
        back["auto_review"]["models"]["conflict"]["effort"] = "default"
        with open(box.config + ".bak", "w") as out:
            json.dump(back, out)
        page.click("#gearBtn")
        page.wait("cfgDrawn !== '' && !$('cfgUndo').disabled")
        page.click("#cfgUndo")
        rows = self.dialog(page, "Undo the last save?")[0]
        effort = [row for row in rows if row.endswith(" auto_review.models.conflict.effort")]
        self.assertEqual(len(effort), 1, rows)
        self.assertTrue(effort[0].endswith("Conflict pass · effort: Low → Default (High) auto_review.models.conflict.effort"),
                        "the row is on Sonnet: not Claude Code's own model's Extra high")
        page.click("#dlgB0")
        self.assertEqual(page.errors(), [])

    def test_settings_repos_one_line_each(self):
        """Settings → Repos: a line per repo, its short name and the whole owner/name, its switch with its label
        lined up down the list; ⋯ opens its short name, host, local folder and Stop watching in place (Escape
        closes them before the sheet). Stop watching greys the line with Undo, and Save takes the repo out. Adding
        searches your repos, or takes an owner/name as typed. At phone width nothing runs off the side."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: (c["repos"][1].update(repo="acme/a-repo-with-a-rather-long-name-that-used-to-be-cut-off"),
                                   c["repos"][0].update(auto_rebase={"check": "make test", "on": False})))   # an earlier version's
        os.makedirs(os.path.join(box.home, "code", "api", ".git"))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('repoRows')")
        self.section(page, "repos")
        lines = page.js("[...document.querySelectorAll('#repoRows .rline')].map(l => [l.querySelector('.rname').textContent,"
                        " l.querySelector('.rfull').textContent, l.querySelector('.rfull').scrollWidth <= l.querySelector('.rfull').clientWidth,"
                        " [...l.querySelectorAll('.rsw label')].map(s => s.textContent.trim()),"
                        " Math.round(l.querySelector('[data-r=auto_review]').getBoundingClientRect().x)])")
        self.assertEqual([line[:4] for line in lines],
                         [["api", "acme/api", True, ["Auto review"]],
                          ["web", "acme/a-repo-with-a-rather-long-name-that-used-to-be-cut-off", True, ["Auto review"]]],
                         "Auto-rebase has one switch, in Reviews and next to My PRs: none per repo")
        self.assertEqual(len({line[4] for line in lines}), 1, "the switches line up")
        self.assertEqual(page.js("document.getElementById('repoCount').textContent"), "2 watched")

        more = "document.querySelector('#repoRows .rmore')"
        self.assertEqual(page.js(f"[{more}.getAttribute('aria-expanded'), document.querySelector('#repoRows .rdetails').offsetHeight]"),
                         ["false", 0])
        page.js(f"{more}.focus()")
        page.key("Enter", 13)                             # ⋯ opens the details; they follow it in Tab order
        details = page.js("[...document.querySelector('#repoRows .rdetails').querySelectorAll('label, button')].map(e => e.textContent)")
        self.assertEqual(details, ["Short name", "Host", "Local folder", "Auto-rebase check", "Stop watching api"])
        self.assertEqual(page.js(f"[{more}.getAttribute('aria-expanded'), document.querySelector('#repoRows .rdetails').offsetHeight > 0]"),
                         ["true", True])
        page.key("Tab", 9)
        self.assertEqual(page.js("document.activeElement.dataset.r"), "name")
        page.key("Escape", 27)                            # the details close first, the sheet stays
        self.assertEqual(page.js(f"[{more}.getAttribute('aria-expanded'), document.activeElement === {more},"
                                 " document.getElementById('settings').classList.contains('open')]"), ["false", True, True])

        page.click("#repoRows .rmore")                    # edited in the details: the line says it at once
        page.js("document.querySelector('#repoRows [data-r=name]').focus(); document.querySelector('#repoRows [data-r=name]').select()")
        page.call("Input.insertText", {"text": "core"})
        page.js("document.querySelector('#repoRows [data-r=folder]').focus()")
        page.call("Input.insertText", {"text": "~/code/api"})
        self.assertEqual(page.js("(l => [l.querySelector('.rname').textContent, l.querySelector('.rtag').hidden])"
                                 "(document.querySelector('#repoRows .rline'))"), ["core", False])

        second = "document.querySelectorAll('#repoRows .rline')[1]"
        page.js(f"{second}.querySelector('.rmore').click(); {second}.querySelector('.rstop').click()")
        self.assertEqual(page.js(f"[{second}.classList.contains('gone'), {second}.querySelector('.rundo').hidden,"
                                 f" document.activeElement === {second}.querySelector('.rundo'), document.getElementById('repoCount').textContent]"),
                         [True, False, True, "1 watched"])
        page.js(f"{second}.querySelector('.rundo').click()")   # Undo: back as it was
        self.assertEqual(page.js(f"[{second}.classList.contains('gone'), {second}.querySelector('[data-r=auto_review]').disabled]"), [False, False])

        page.js("document.getElementById('addRepoName').focus()")   # typed by hand: a bad one says so, a good one is added
        page.call("Input.insertText", {"text": "nope"})
        page.click("#addRepo")
        self.assertEqual(page.js("document.getElementById('addRepoErr').textContent"), "owner/name, e.g. acme/api")
        page.js("document.getElementById('addRepoName').value = ''")
        page.call("Input.insertText", {"text": "acme/api"})
        page.key("Enter", 13)
        self.assertEqual(page.js("document.getElementById('addRepoErr').textContent"), "acme/api is watched already")
        self.assertTrue(page.js("document.getElementById('settings').classList.contains('open')"), "Enter there adds, never saves")
        page.js(f"{second}.querySelector('.rstop').click()")   # web out, then back from the search of your repos
        page.js("document.getElementById('addRepoName').value = ''")
        page.call("Input.insertText", {"text": "cut-off"})
        self.assertEqual(page.js("document.getElementById('repoChoices').hidden"), False)
        page.js("document.getElementById('addRepoName').value = ''")
        page.call("Input.insertText", {"text": "acme/"})
        choices = page.wait("(b => b.hidden || b.querySelector('.meta') && /Loading/.test(b.textContent) ? null"
                            " : [...b.querySelectorAll('[data-add]')].map(x => x.textContent))(document.getElementById('repoChoices'))")
        self.assertIn("acme/web", choices)
        self.assertNotIn("acme/api", choices, "one watched is not offered")
        page.click('#repoChoices [data-add="acme/web"]')
        added = page.js("(l => [l.querySelector('.rname').textContent, !!l.querySelector('[data-r=blocker]'),"
                        " l.querySelector('[data-r=auto_review]').checked])(document.querySelector('#repoRows .rline:last-child'))")
        self.assertEqual(added, ["web", False, True])
        self.assertEqual(page.js("document.getElementById('repoChoices').offsetHeight"), 0)

        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.click("#repoRows .rmore")
        self.assertTrue(page.js("(m => m.scrollWidth <= m.clientWidth)(document.getElementById('settings'))"
                                " && document.documentElement.scrollWidth <= document.documentElement.clientWidth"), "no sideways scroll")
        self.assertTrue(page.js("(l => l.querySelector('.rsw').getBoundingClientRect().top >= l.querySelector('.rid').getBoundingClientRect().bottom - 1)"
                                "(document.querySelector('#repoRows .rline'))"), "the switches wrap under the names")
        page.call("Emulation.clearDeviceMetricsOverride", {})

        page.js("$('cfgCheck').click(); 0")               # Check draws the form again: the stopped repo stays, with Undo
        page.wait("/ and your login read: all good$/.test(document.getElementById('cfgCheckNote').textContent)")
        self.assertEqual(page.js("[...document.querySelectorAll('#repoRows .rline.gone')].map(l => [l.dataset.repo, l.querySelector('.rundo').hidden])"),
                         [["acme/a-repo-with-a-rather-long-name-that-used-to-be-cut-off", False]])
        page.click("#cfgSave")                            # the long-named repo stopped, web added, api renamed
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)["repos"]
        self.assertEqual([(r["repo"], r["name"], r.get("folder"), r.get("auto_rebase")) for r in saved],
                         [("acme/api", "core", "~/code/api", {"check": "make test"}), ("acme/web", "web", None, None)],
                         "an old Auto-rebase switch per repo is dropped on Save, its check kept")
        self.assertEqual(page.errors(), [])

    def test_settings_open_with_what_is_already_wrong_marked(self):
        """A value config.json already has wrong (by hand, or from an older version) is red when Settings opens, with
        what Save would say under it: the Errors panel's Config line sends you there. Save still waits for a change,
        and the line on top for a Save. The server's "add at least one repo" goes once a repo is typed in."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.edit_config(lambda c: (c.update(update_check_interval=30), c["repos"][0].update(folder="/nonexistent/api")))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        red = ("[...document.querySelectorAll('#cfgForm .field.bad, #cfgForm .rline.bad')]"
               ".map(b => b.querySelector(':scope > .err:not([hidden])').textContent)")
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_update_check_interval')")
        self.assertEqual(page.js(red), ["local folder: /nonexistent/api is not a git folder", "at least 5 min, or Off"])
        self.assertEqual(page.js("['cfgSave', 'cfgProblems'].map(id => document.getElementById(id).hidden)"), [True, True])
        self.type_in(page, "f_title", "Mine")
        page.click("#cfgDiscard")                         # Discard: back to what opened, the server's marks too
        self.assertEqual(page.js(red), ["local folder: /nonexistent/api is not a git folder", "at least 5 min, or Off"])
        self.assertEqual(page.js("[...document.querySelectorAll('#cfgNav .dot.bad')].map(d => d.closest('[data-sec]').dataset.sec)"), ["repos", "updates"])
        self.type_in(page, "f_update_check_interval_n", "60")
        self.assertEqual(page.js(red), ["local folder: /nonexistent/api is not a git folder"], "fixed: no longer red")
        self.assertFalse(page.js("document.getElementById('cfgSave').hidden"))
        line = "(l => l.hidden ? '' : l.textContent)(document.getElementById('cfgProblems'))"
        self.assertTrue(page.js("!!document.querySelector('#repoRows .rline.bad .rdetails:not([hidden]) [data-r=folder].bad')"),
                        "a problem in the details: they are open, the field marked")
        page.js("document.querySelectorAll('#repoRows .rstop').forEach(b => b.click())")   # no repo left: the server's "add at least one repo"
        page.click("#cfgSave")
        page.wait(line)
        self.assertEqual([page.js(line), page.js(red)], ["Not saved: 1 field needs fixing: Repos", ["add at least one repo"]])
        self.assertEqual(page.js("document.activeElement.id"), "addRepoName", "the cursor goes where a repo is added")
        page.call("Input.insertText", {"text": "acme/api"})
        self.assertEqual(page.js(line), "Not saved: 1 field needs fixing: Repos", "typed, not added yet")
        page.key("Enter", 13)
        self.assertEqual([page.js(line), page.js(red)], ["", []], "a repo in the list: fixed")
        self.assertEqual(page.errors(), [])

    def test_a_card_has_a_pill_per_failing_check_red_when_required_amber_when_not(self):
        """One pill per failing check, named as on GitHub, its link the check's Details; red when GitHub requires it,
        amber when not; required first; past 3, "+2 more" with the rest on hover. Running: one muted pill."""
        page = self.page()

        def pills(ci):
            return page.js("(ci => { const box = document.createElement('div');"
                           " box.innerHTML = cardOf({repo: 'web', number: 1, title: 't', url: 'https://x/pull/1', turn: 'author',"
                           " reason: 'r', ci});"
                           " return [...box.querySelectorAll('.pill')].map(p => [p.textContent.trim(), p.className,"
                           " p.getAttribute('href'), p.title]); })(" + json.dumps(ci) + ")")
        check = lambda name, required: {"name": name, "required": required, "url": f"https://x/runs/{name}/job/1"}
        self.assertEqual(pills({"state": "amber", "failing": [check("PR Size Labeler", False)], "running": 0}),
                         [["PR Size Labeler", "pill amber", "https://x/runs/PR Size Labeler/job/1",
                           "PR Size Labeler failed. Not required: it does not block the merge"]])
        self.assertEqual(pills({"state": "red", "failing": [check("test", True), check("labeler", False)], "running": 1}),
                         [["test", "pill red", "https://x/runs/test/job/1",
                           "test failed. GitHub requires it: it blocks the merge"],
                          ["labeler", "pill amber", "https://x/runs/labeler/job/1",
                           "labeler failed. Not required: it does not block the merge"],
                          ["Checks running", "pill ", "https://x/pull/1/checks", "The PR's checks, on GitHub"]])
        many = pills({"state": "red", "failing": [check(n, n in "ab") for n in "abcde"]})
        self.assertEqual([p[:3] for p in many[3:]], [["+2 more", "pill amber", None]])
        self.assertEqual(many[3][3], "d (not required), e (not required)")
        self.assertEqual([p[0] for p in many[:3]], ["a", "b", "c"])
        self.assertEqual(pills({"state": "green", "failing": [], "running": 0}), [])
        self.assertEqual(page.errors(), [])

    def test_a_card_from_a_repos_first_look_says_its_review_starts_at_the_next_push(self):
        """The maintainer, on a repo just added: "why it is not starting, if higher overrides?". Its first look reviews
        nothing by itself: while that is a PR's last event, the server's review text says so (bin/autohandled.py) and
        the card shows it where it said "review: auto". A notify-only text shows as it was."""
        page = self.page()

        def notes(review):
            return page.js("(review => { const box = document.createElement('div');"
                           " box.innerHTML = cardOf({repo: 'web', number: 1, title: 't', url: 'https://x/pull/1', turn: 'author',"
                           " reason: 'r', review});"
                           " return [...box.querySelectorAll('.byline .note')].map(n => n.textContent); })("
                           + json.dumps(review) + ")")
        self.assertEqual(notes({"auto": True, "text": "from the next push (repo just added)"}),
                         ["review: from the next push (repo just added)"])
        self.assertEqual(notes({"auto": True, "text": "auto"}), ["review: auto"], "after a push: the rules' words")
        self.assertEqual(notes({"auto": False, "text": "notify only (over 400 lines)"}), ["notify only (over 400 lines)"])
        self.assertEqual(page.errors(), [])

    def test_a_card_shows_the_repos_stale_main_check_as_a_red_pill_not_ci_red(self):
        """The Stale-main check is the repo's own workflow: web #80 (its status red in the fixture) shows a red Stale
        main pill linking the PR's page, where GitHub's Update branch is, its hover the status's words, apart from the
        PR's own CI pill; no Unblock, no Held pill. Red, as its check blocks the merge (the maintainer: "why not red?
        dev ops made this check merge blocking"). Never the status's own link: the workflow on main posts it, so it
        opened a green run of main's push, nothing about the PR (the maintainer, 2026-10-07). A green one: no pill."""
        page = self.page()
        card = page.js("(c => [[...c.querySelectorAll('.pill')].map(p => [p.textContent.trim(), p.className, p.getAttribute('href')]),"
                       " !!c.querySelector('[data-unblock]')])(document.getElementById('pr-web-80'))")
        self.assertEqual(card[0][0], ["Stale main", "pill red", "https://github.com/acme/web/pull/80"])
        self.assertFalse([pill for pill in card[0] if pill[0].startswith("Held")], card[0])
        self.assertEqual([pill[1:] for pill in card[0] if pill[0] == "test"],
                         [["pill red", "https://github.com/acme/web/actions/runs/80"]], "its own CI run, not the Stale main check")
        self.assertFalse(card[1])
        self.assertEqual(page.js("document.querySelector('#pr-web-80 .pill').title"),
                         "main moved to b0b0b0b; checks ran on c0c0c0c: update the branch", "the status's words")
        self.assertNotIn("actions/runs/8000", page.js("document.getElementById('pr-web-80').outerHTML"),
                         "the run on main is nowhere on the card")
        green = page.js("(p => cardOf(Object.assign({}, p, {staleMain: {state: 'green', text: 'checks ran on main'}})))"
                        "(allPrs().find(p => p.repo === 'web' && p.number === 80))")
        self.assertNotIn("Stale main", green, "a green Stale main: no pill, no link")
        self.assertEqual(page.js("(c => c.querySelector('.why').textContent.split(' · ')[0])(document.getElementById('pr-web-80'))"),
                         "Author must fix: changes requested by anna")
        self.assertEqual(page.errors(), [])

    def test_settings_shows_each_reference_repos_last_fetch_and_fetches_now(self):
        box = Sandbox()                                   # its own server, with two reference repos
        self.addCleanup(box.close)
        arch = box.reference_repo("architecture", {"docs/adr/0001-use-events.md": "Status: proposed\n"})
        platform = box.reference_repo("platform", {"schemas/account.json": "{}\n"})
        box.edit_config(lambda c: c.update(reference_repos=[arch, platform]))
        five_ago = (datetime.now(timezone.utc) - timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ")
        box.run(["/usr/bin/python3", "bin/refs.py", "sync"], env={"PR_WATCH_NOW": five_ago})
        first, kept = (box.git(folder, "rev-parse", "--short=7", "origin/main") for folder in (arch, platform))
        newer = box.push_to("architecture", {"docs/adr/0001-use-events.md": "Status: accepted\n"})[:7]
        os.rename(os.path.join(box.home, "remotes", "platform.git"), os.path.join(box.home, "remotes", "moved.git"))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        lines = "[...document.querySelectorAll('#refState > div')].map(line => line.textContent)"
        page.wait(f"{lines}.length === 2")
        self.assertEqual(page.js("(f => [f.closest('.cfgsec').dataset.sec, f.previousElementSibling.id, f.nextElementSibling.id,"
                                 " !!f.querySelector('#refState #refFetch')])(document.getElementById('f_reference_repos').closest('.field'))"),
                         ["repos", "repoField", "rulesField", True], "in Repos & rules, under the watched repos")
        shown = page.js(lines)                            # 5 min, or 6 once the page takes over 30 s to get there
        self.assertRegex(shown[0], rf"^architecture fetched [56] min ago · main at {first}$")
        self.assertRegex(shown[1], rf"^platform fetched [56] min ago · main at {kept}$")
        self.assertEqual(page.js("document.getElementById('refFetch').textContent"), "Fetch now")
        page.click("#refFetch")
        toast = page.wait("document.querySelector('#toast.show.bad') && document.getElementById('toastText').textContent")
        self.assertRegex(toast, r"^platform: fetch failed: .*does not appear to be a git repository")
        after = page.wait(f"!document.getElementById('refFetch').disabled && {lines}")
        self.assertEqual(after[0], f"architecture fetched just now · main at {newer}")
        self.assertRegex(after[1], rf"^platform fetch failed: .* · reading main at {kept}, fetched [56] min ago$")
        red = page.js("(e => { e.style.color = 'var(--red)'; document.body.append(e); const c = getComputedStyle(e).color;"
                      " e.remove(); return c; })(document.createElement('i'))")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#refState .bad')).color"), red)
        self.assertEqual(json.loads(box.state_file("refs.json"))[arch]["sha"][:7], newer)
        self.assertEqual(page.errors(), [])

    def test_uninstall_from_settings_and_the_apps_menu(self):
        """Item: Uninstall in Settings' sidebar and the app's menu (#uninstall): one dialog with Keep my settings,
        ticked (no holds to release any more); the result says whether anything still runs; in the app
        the page tells it (the login item goes, then Quit moves it to the Trash); the page reads nothing more."""
        fake = ("window.sent = []; window.told = []; window.webkit = {messageHandlers: {app: {postMessage: m => told.push(m)}}};"
                " post = async (path, body) => { sent.push(body); return {ok: true, lines: ['Removed the LaunchAgent.', 'Nothing of PR Watch is running any more.'], left: [], nothingLeft: true}; }; 0")
        page = self.page()
        page.click("#gearBtn")
        self.assertEqual(page.js("[$('cfgOut').hidden, $('cfgUninstall').textContent]"), [False, "Uninstall"])
        page.js(fake)
        page.click("#cfgUninstall")
        rows, _, buttons, focus = self.dialog(page, "Uninstall PR Watch?")
        self.assertEqual((rows, buttons, focus), ([
            "The watcher, the review sessions and the dashboard stop.",
            "The watcher, the skill links, the session hook and the login item are removed.",
            "The app moves to the Trash and quits.",
            "Nothing else changes on GitHub: a review that runs is stopped, and its lock comes off its PR.",
            "Your ticket notes and review records stay."], ["Cancel", "Uninstall"], "Cancel"))
        self.assertEqual(page.js("[!!$('dlgRelease'), $('dlgKeep').checked]"), [False, True])
        page.click("#dlgB0")                              # Cancel: nothing runs
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("[sent, told, uninstalling]"), [[], [], False])
        page.js("history.replaceState(null, '', location.pathname + location.search + '#uninstall');"
                " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")   # the app's menu loads #uninstall
        self.dialog(page, "Uninstall PR Watch?")
        page.click("#dlgKeep")                            # unticked: everything goes
        page.click("#dlgB1")
        _, _, buttons, _ = self.dialog(page, "PR Watch is uninstalled")
        self.assertEqual(page.js("[$('dlgSub').textContent, sent[0], told, uninstalling, location.hash]"),
                         ["Nothing of PR Watch is running any more.",
                          {"keep": False, "inApp": True},
                          ["uninstall-start", "uninstalled-all"], True, ""])
        self.assertEqual(buttons, ["Quit PR Watch"])
        page.click("#dlgB0")
        page.wait("told.length === 3")
        self.assertEqual(page.js("told[2]"), "uninstall-quit")
        page.js("window.reads = 0; const real = window.fetch; window.fetch = (...a) => { reads++; return real(...a); }; load(); 0")
        self.assertEqual(page.js("reads"), 0, "its server stopped: the page reads nothing more")

    def test_settings_bar_keeps_save_s_parts_and_the_sidebar_ends_with_uninstall(self):
        """Item: Settings: Uninstall at the foot, clear Check and Undo. The bar keeps the status line and Undo last
        save, then after a change the count, Discard and Save, in that order (Check GitHub access is on the GitHub
        tab); the sidebar ends with Take
        the tour, Re-run setup, a line, then Uninstall, the word alone, full width on the theme's red, which asks
        first: Cancel does nothing. Below 700 px the same three end the list of sections, and go with it when a
        section opens."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn !== ''")
        bar = "[...$('cfgActions').querySelectorAll('button')].filter(b => b.getClientRects().length).map(b => b.textContent)"
        self.assertEqual(page.js(bar), ["Undo last save"])
        self.type_in(page, "f_title", "Bar order")
        self.assertEqual(page.js(bar), ["Undo last save", "Discard", "Save"])
        order = ("(ids => ids.map(id => $(id).getBoundingClientRect()))(['cfgUndo', 'cfgCount', 'cfgDiscard', 'cfgSave'])"
                 ".map(r => [r.left, r.top + r.height / 2])")
        lefts = [x for x, _ in page.js(order)]
        self.assertEqual(lefts, sorted(lefts), "Undo, the count, Discard, Save from the left")
        foot = "[...$('cfgFoot').querySelectorAll('button, [role=separator]')].map(e => e.getAttribute('role') || e.textContent)"
        self.assertEqual(page.js(foot), ["Take the tour", "Re-run setup", "separator", "Uninstall"])
        red = "(d => { d.style.background = 'var(--red)'; document.body.append(d); const c = getComputedStyle(d).backgroundColor; d.remove(); return c; })(document.createElement('div'))"
        placed = ("(() => { const side = $('cfgSide').getBoundingClientRect(), f = $('cfgFoot').getBoundingClientRect(),"
                  " n = $('cfgNav').getBoundingClientRect(), b = $('cfgUninstall').getBoundingClientRect();"
                  f" return [Math.abs(f.bottom - side.bottom) < 1, n.bottom <= f.top + 1, b.width >= f.width - 30,"
                  f" getComputedStyle($('cfgUninstall')).backgroundColor === {red}]; }})()")
        self.assertEqual(page.js(placed), [True, True, True, True], "at the sidebar's bottom, under the sections, full width, red")
        page.click("#cfgUninstall")
        _, _, buttons, focus = self.dialog(page, "Uninstall PR Watch?")
        self.assertEqual((buttons, focus), (["Cancel", "Uninstall"], "Cancel"))
        page.click("#dlgB0")
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(page.js("[uninstalling, $('settings').classList.contains('open')]"), [False, True], "Cancel: nothing done")

        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 760, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 390"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        page.js("$('settings').classList.remove('picked'); 0")   # the list of sections
        listed = ("(() => { const last = [...$('cfgNav').querySelectorAll('[data-sec]')].pop().getBoundingClientRect(),"
                  " f = $('cfgFoot'); return [f.getClientRects().length > 0, f.getBoundingClientRect().top >= last.bottom - 1]; })()")
        self.assertEqual(page.js(listed), [True, True], "the foot ends the list of sections")
        page.click('#cfgNav [data-sec="checking"]')
        self.assertEqual(page.js("$('cfgFoot').getClientRects().length"), 0, "one section open: the list goes, its foot too")
        middles = [y for _, y in page.js(order)]
        self.assertLessEqual(max(middles) - min(middles), 2, "on a phone the same order, one row")
        self.assertEqual([x for x, _ in page.js(order)], sorted(x for x, _ in page.js(order)))
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])

    def test_settings_has_a_github_tab_with_the_host_the_login_and_the_check(self):
        """Item: Settings has a GitHub tab with the host, your login and Check GitHub access. The tab holds the host,
        the login and the check; General holds none of them; a search for "access", "login" or "host" lands there
        only; #settings/me and #settings/github_host open it. The check reads the form's repos and answers beside
        its button, saving nothing."""
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        layout = page.js("Object.fromEntries([...document.querySelectorAll('#cfgForm .cfgsec')].map(sec => [sec.dataset.sec,"
                         " [...sec.querySelectorAll(':scope > .field')].map(f => (f.querySelector('[data-key]') || f).dataset.key || f.id)]))")
        self.assertEqual(layout["github"], ["github_host", "me", "checkField"])
        self.assertFalse({"github_host", "me", "checkField"} & set(layout["general"]))
        found = ("[...document.querySelectorAll('#cfgForm .cfgsec')].filter(s => s.getClientRects().length).map(s => s.dataset.sec)")
        for text in ("access", "login", "host"):
            page.js("document.getElementById('cfgSearch').focus(); document.getElementById('cfgSearch').select()")
            page.call("Input.insertText", {"text": text})
            self.assertEqual(page.js(found), ["github"], f"a search for {text}")
        page.key("Escape", 27)
        for at in ("me", "github_host"):
            page.js(f"location.hash = '#settings/{at}'; 0")
            page.wait(f"cfgSection === 'github' && document.activeElement.id === 'f_{at}'")
        self.assertEqual(page.js("$('cfgCheck').title"), "Can each watched repo and your login be read from GitHub? Saves nothing.")
        before = self.box.read("config.json")
        page.click("#cfgCheck")
        page.wait("/and your login read: all good$/.test(document.getElementById('cfgCheckNote').textContent)")
        self.assertEqual(self.box.read("config.json"), before, "saves nothing")
        self.assertEqual(page.js("$('cfgNote').textContent"), "", "the answer is beside the button, not in the bar")
        self.assertEqual(page.errors(), [])

    def test_save_and_undo_last_save_keep_settings_open(self):
        """Item: Save and Undo last save keep Settings open. After Save the sheet is open with no change counted, and
        the bar says "Saved at HH:MM" and what applied until the next change; Undo last save leaves it open too, the
        form redrawn with what it put back."""
        backup = self.box.config + ".bak"
        self.addCleanup(lambda: os.path.exists(backup) and os.remove(backup))
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_title')")
        old = page.js("$('f_title').value")
        self.type_in(page, "f_title", "Kept open")
        page.click("#cfgSave")
        page.wait("/^Saved at /.test($('cfgNote').textContent)")
        self.assertTrue(page.js("$('settings').classList.contains('open')"))
        self.assertEqual(page.js("[$('cfgSave').hidden, $('cfgCount').hidden, $('cfgDiscard').hidden, $('f_title').value]"),
                         [True, True, True, "Kept open"])
        self.assertRegex(page.js("$('cfgNote').textContent"), r"^Saved at \d\d:\d\d · config\.json saved")
        self.type_in(page, "f_title", "Kept open again")
        self.assertEqual(page.js("$('cfgNote').textContent"), "", "the note goes with the next change")
        page.click("#cfgDiscard")
        page.wait("!$('cfgUndo').disabled")
        page.click("#cfgUndo")
        self.dialog(page, "Undo the last save?")
        page.click("#dlgB1")
        page.wait("$('f_title').value !== 'Kept open' && !$('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('settings').classList.contains('open'), $('f_title').value, $('cfgCount').hidden]"), [True, old, True])
        self.assertEqual(page.errors(), [])

    def test_undo_last_save_lists_only_what_it_changes(self):
        """Item: Undo last save opens a dialog of only the settings it changes back, each as Settings names it (its
        section and label, the key small), now → back in shown units, a list as + and −, never phone_access; it says
        which save it undoes; Cancel (focused) changes nothing, Undo these changes (red) sends the preview's mark. No
        backup: the button is greyed and its hover says why, no dialog."""
        backup, kept = self.box.config + ".bak", None
        if os.path.exists(backup):
            with open(backup) as source:
                kept = source.read()

        def put_back():
            if kept is None:
                with contextlib.suppress(FileNotFoundError):
                    os.remove(backup)
            else:
                with open(backup, "w") as out:
                    out.write(kept)
        self.addCleanup(put_back)
        now = json.loads(self.box.read("config.json"))
        back = dict(now, title="Undo test title", errors={"still_failing_minutes": 47}, phone_access=True,
                    auto_review=dict(now.get("auto_review") or {}, max_wait=7200),
                    repos=now["repos"] + [{"repo": "acme/extra", "name": "extra"}])
        with open(backup, "w") as out:
            json.dump(back, out)
        saved = self.box.read("config.json")
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn !== '' && !$('cfgUndo').disabled")
        page.click("#cfgUndo")
        rows, _, buttons, focus = self.dialog(page, "Undo the last save?")
        self.assertEqual((buttons, focus), (["Cancel", "Undo these changes"], "Cancel"))
        self.assertEqual(len(rows), 4, rows)
        self.assertRegex(rows[0], r"^General · Title: .+ → Undo test title title$")
        self.assertRegex(rows[1], r"^Checking · Still failing after \(min\): \d+ → 47 errors\.still_failing_minutes$")
        self.assertRegex(rows[2], r"^Reviews · Goes first after waiting: .+ → 2 h auto_review\.max_wait$")
        self.assertEqual(rows[3], "Repos & rules · Repos: + extra repos")
        self.assertRegex(page.js("$('dlgSub').textContent"), r"^It undoes the save of \d\d:\d\d(, from .+)?\. Only these change:$")
        self.assertEqual(page.js("$('dlgB1').classList.contains('danger')"), True, "a destructive action: red")
        page.click("#dlgB0")                              # Cancel: nothing changes
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(self.box.read("config.json"), saved)

        mark = page.js("api.get('/api/config/undo').then(p => p.mark)")
        page.js("window.posted = []; window.realPost = api.post; api.post = async (path, body) => {"
                " if (path === '/api/rules/check') return realPost(path, body);"   # Settings' own check of its rules, 250 ms after it draws
                " posted.push([path, body]); return {ok: true, message: 'previous config restored'}; }; 0")
        page.click("#cfgUndo")
        self.dialog(page, "Undo the last save?")
        page.click("#dlgB1")                              # Undo these changes: exactly what the preview showed
        page.wait("posted.length === 1")
        self.assertEqual(page.js("posted"), [["/api/config/rollback", {"mark": mark}]])

        os.remove(backup)                                 # nothing to undo: greyed, the hover says why
        page.js("closeSettings(); 0")
        page.click("#gearBtn")
        page.wait("cfgDrawn !== '' && $('cfgUndo').disabled")
        self.assertEqual(page.js("$('cfgUndo').title"), "No earlier save to go back to.")
        page.js("$('cfgUndo').click(); 0")
        self.assertFalse(page.js("$('dialog').classList.contains('open')"), "never a dialog that lists nothing")
        self.assertEqual(page.errors(), [])

    TOUR_NOW = ("[$('tour').hidden, $('tourCount').textContent, $('tourTitle').textContent, $('tourNext').textContent,"
                " $('tourNextChapter').hidden ? '' : $('tourNextChapter').textContent, $('tourBack').disabled]")

    TOUR_READY = ("(s => (!s.settings || cfgDrawn !== '') && tourPanel.ready(s) && (!s.panel || tourTargets(s).length > 0)"
                  " && !$('tour').classList.contains('waiting'))(tourSteps[tourAt])")   # Settings drawn, a panel's list read, its stop lit there

    TOUR_LIT = ("(() => { const h = $('tourHole').getBoundingClientRect(), c = $('tourCard').getBoundingClientRect();"
                " const t = tourTargets(tourSteps[tourAt]).map(e => e.getBoundingClientRect());"
                " return [t.every(r => r.left >= h.left && r.right <= h.right && r.top >= h.top && r.bottom <= h.bottom),"
                " c.left >= 0 && c.right <= innerWidth && c.top >= 0 && c.bottom <= innerHeight,"
                " c.bottom <= h.top || c.top >= h.bottom || c.right <= h.left || c.left >= h.right]; })()")

    def test_the_tour_runs_in_chapters_and_lights_one_element_at_a_time(self):
        """Items: a guided tour, then "The tour runs in chapters, shows an example wherever a part is empty, and each
        card is one short line." #tour/main (the first setup's way to the dashboard) dims the page and lights one
        element, a card next to it: "Main page · 1 of n". Each card a title of up to 4 words and a line of up to 15.
        A chapter's last card has Next: <the next chapter> and Done; Back from a chapter's first goes to the one
        before. Next, Back, the arrows, Escape and Skip tour; every stop points at an element of the page or its
        example; a stop whose element is not shown is skipped. #tour (the app's menu) and Settings → Take the tour
        open the menu of chapters (rows, no pills), each row starting its chapter. The card stays in the window, also
        on a phone, and reads 4.5:1 in every theme."""
        page = self.page(self.url + "#tour/main", ready="!document.getElementById('tour').hidden")
        self.assertEqual(page.js("TOUR.map(c => c.name)"), ["Main page", "My PRs", "Panels and menus", "Settings", "Menu-bar panel"])
        for title, in_title, in_text in page.js("TOUR.flatMap(c => c.stops).map(s => [s.title, s.title.split(/\\s+/).length, s.text.split(/\\s+/).length])"):
            with self.subTest(stop=title):                # a tooltip, not a manual
                self.assertLessEqual(in_title, 4, "a title of up to 4 words")
                self.assertLessEqual(in_text, 15, "one line of up to 15 words")
        shown = ("c => c.stops.filter(step => !step.settings).map(step => [step.title, step.panel || step.example ? tourHas(step) && 1"
                 " : tourTargets(step).length])")
        steps = page.js(f"TOUR.map({shown})")
        mine = page.js(f"(yours => {{ chooseTab(MINE_TAB); const there = ({shown})(TOUR[1]); chooseTab(yours); return there; }})(tab)")
        found = {}                                        # a stop of two places (the card's buttons: Your turn or Ready): one of them
        for title, there in steps[0] + mine:              # My PRs' on its own tab, as the tour opens it
            found[title] = max(found.get(title, 0), there or 0)
        for title, there in found.items():
            if title not in ("Update.", "Support.", "The ticket."):    # a new release, a support link; the side column, only on My tickets (e050027cd)
                with self.subTest(step=title):
                    self.assertGreater(there, 0, "no element on the page, nor its example")
        # every part of the page has its stop (the tour follows the page); none speaks of the old guard or its holds
        parts = [".titlebox", "#chip", "#everyBtn", "#powerBtn", "#runBtn", "#bellBtn", "#autoSw", "#everyMenu .pm-hours", "#tabs",
                 '[data-tab=":mine"]', "#needsYou .needsyou", "#logsBtn", "#checkUpd", "#activityBtn", "#sessionsBtn", "#errorsBtn", "#versionBtn",
                 "#coffeeBtn", "#themeBtn", "#gearBtn", "#repoList", "#timeline", "#pager", "#prs .band.me > .card", "#prs .band.me > h2",
                 "#prs .band.ready > h2", "#prs .band.reviewing > h2", "#prs .band.author > h2", "#prs .band.quiet:not(.skipped) > h2",
                 "#prs .band.skipped > h2", "#prs .band.me .cardbar.inround", "#prs .band.ready .cardbar.inround", "#repoList .cidot", "#updBtn",
                 "#rebaseSw", "#prs .mineflow", "#prs .tkflow"]
        self.assertEqual(page.js("(parts => { const lit = TOUR.flatMap(c => c.stops).flatMap(s => [].concat(s.at, s.or || []));"
                                 " return parts.filter(p => !lit.includes(p)); })(%s)" % json.dumps(parts)), [])
        self.assertEqual(page.js("TOUR.flatMap(c => c.stops).filter(s => /guard|\\bhold/i.test(s.title + ' ' + s.text)).map(s => s.title)"), [])
        self.assertIn("team preset", page.js("TOUR[0].stops.find(s => s.title === 'Repos.').text"), "they live in Settings: named, not lit")
        n = page.js("tourSteps.length")
        self.assertEqual(page.js(self.TOUR_NOW), [False, f"Main page · 1 of {n}", "The title.", "Next", "", True])
        self.assertEqual(page.js("location.hash"), "", "the tour starts once from the address")
        lit = self.TOUR_LIT
        self.assertEqual(page.js(lit), [True, True, True], "lit, the card in the window and beside it")
        self.assertTrue(page.js("$('page').inert && document.activeElement === $('tourNext')"))
        page.key("ArrowRight", 39)
        self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"Main page · 2 of {n}", "The status."])
        page.key("ArrowLeft", 37)
        self.assertEqual(page.js(self.TOUR_NOW)[1], f"Main page · 1 of {n}")
        for _ in range(n - 1):
            page.click("#tourNext")
            self.assertEqual(page.js(lit), [True, True, True], page.js("$('tourTitle').textContent"))
        self.assertEqual(page.js(self.TOUR_NOW), [False, f"Main page · {n} of {n}", "Recent.", "Done", "Next: My PRs", False])
        page.click("#tourNextChapter")
        m = len(self.MINE_STOPS)
        self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"My PRs · 1 of {m}", "My PRs."])
        page.key("ArrowLeft", 37)
        self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"Main page · {n} of {n}", "Recent."], "Back from a chapter's first: the one before, at its end")
        page.click("#tourNextChapter")
        for _ in range(m - 1):
            page.click("#tourNext")
        self.assertEqual(page.js(self.TOUR_NOW)[1:5], [f"My PRs · {m} of {m}", "Your merged PRs.", "Done", "Next: Panels and menus"])
        page.click("#tourNextChapter")                     # the hours' stop opens the check menu and lights them there
        p = page.js("tourSteps.length")
        self.assertEqual(page.js("[$('tourCount').textContent, $('tourTitle').textContent, $('everyMenu').hidden, (h => h.width > 0 && h.height > 0)(document.querySelector('#everyMenu .pm-hours').getBoundingClientRect())]"),
                         [f"Panels and menus · 1 of {p}", "Working hours.", False, True])
        page.js("tourAt = tourSteps.length - 1; showTourStep(); 0")
        page.wait(self.TOUR_READY)
        self.assertEqual(page.js(self.TOUR_NOW)[2:5], ["Earlier runs.", "Done", "Next: Settings"])
        page.click("#tourNextChapter")                     # a click outside the sheet: the tour's; the next stop closes it
        s = page.js("TOUR.find(c => c.id === 'settings').stops.filter(tourHas).length")
        self.assertEqual(page.js("[$('tourCount').textContent, $('tourTitle').textContent, $('everyMenu').hidden, errorsOpen()]"),
                         [f"Settings · 1 of {s}", "Settings.", True, False])
        page.click("#tourBack")
        page.wait(self.TOUR_READY)
        self.assertEqual(page.js("[$('tourTitle').textContent, didPanel.shown()]"), ["Earlier runs.", True], "back: open again")
        page.js("tourBegin(TOUR.findIndex(c => c.id === 'settings'), true); 0")
        page.wait("cfgDrawn !== ''")
        self.assertEqual(page.js(self.TOUR_NOW), [False, f"Settings · {s} of {s}", "Save.", "Done", "", False],
                         "the last chapter with a stop: Done only (the menu-bar panel's is not in a browser)")
        page.click("#tourNext")
        self.assertEqual(page.js("[$('tour').hidden, $('settings').classList.contains('open'), $('everyMenu').hidden, $('page').inert]"),
                         [True, False, True, False], "Done: Settings the tour opened closes")

        page.js("history.replaceState(null, '', location.pathname + location.search + '#tour');"
                " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")   # the app's menu: the menu of chapters
        page.wait("!document.getElementById('tour').hidden")
        self.assertEqual(page.js("[$('tourTitle').textContent, [...document.querySelectorAll('#tourChapters [role=menuitem]')].map(b => b.textContent),"
                                 " document.activeElement.dataset.chapter, ['tourBack', 'tourNext', 'tourNextChapter', 'tourHole'].map(id => getComputedStyle($(id)).display),"
                                 " $('page').inert, location.hash]"),
                         ["Take the tour.", ["Main page", "My PRs", "Panels and menus", "Settings"], "main", ["none"] * 4, True, ""],
                         "a row per chapter with a stop to show, the keys on the first")
        self.assertEqual(page.js("(c => [c.left >= 0 && c.right <= innerWidth, Math.abs(c.left + c.width / 2 - innerWidth / 2) < 2])($('tourCard').getBoundingClientRect())"),
                         [True, True], "the card amid the dimmed page")
        page.key("ArrowDown", 40)
        self.assertEqual(page.js("document.activeElement.dataset.chapter"), "mine", "↓ to the next row")
        page.key("End", 35)
        self.assertEqual(page.js("document.activeElement.dataset.chapter"), "settings", "End: the last row")
        page.key("Home", 36)
        page.key("ArrowRight", 39)
        self.assertEqual(page.js("[$('tour').hidden, $('tour').classList.contains('picking'), document.activeElement.dataset.chapter]"),
                         [False, True, "main"], "Home: the first row; the arrows that walk a chapter do nothing here")
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"My PRs · 1 of {m}", "My PRs."], "Enter starts the row's chapter")
        for chapter, name, first in (("main", "Main page", "The title."), ("mine", "My PRs", "My PRs."),
                                     ("panels", "Panels and menus", "Working hours."), ("settings", "Settings", "Settings.")):
            page.js("startTour(); 0")                     # the menu again, from where the tour is
            page.click(f'#tourChapters [data-chapter="{chapter}"]')
            with self.subTest(chapter=chapter):
                self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"{name} · 1 of {page.js('tourSteps.length')}", first], "it starts its chapter")
                self.assertEqual(page.js("[$('tour').classList.contains('picking'), $('tourChapters').children.length]"), [False, 0])
                self.assertEqual(page.js(lit), [True, True, True])
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('tour').hidden, $('page').inert, $('settings').classList.contains('open')]"), [True, False, False])

        page.js("startTour('main'); 0")
        at, n, after = page.js("tourAt = tourSteps.findIndex(s => s.title === 'A PR.'); showTourStep(); const after = tourSteps[tourAt + 1].title;"
                               " tourSteps[tourAt] = {at: '#prs .card.merged', title: 'A PR.', text: ''}; [tourAt, tourSteps.length, after]")
        page.wait(f"document.getElementById('tourCount').textContent === 'Main page · {at + 1} of {n - 1}'")   # the card went: so does its step
        self.assertEqual(page.js("$('tourTitle').textContent"), after)
        page.js("history.replaceState(null, '', location.pathname + location.search + '#errors');"
                " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")   # the app's menu: what it opens is on top
        page.wait("errorsOpen()")
        self.assertEqual(page.js("[$('tour').hidden, $('errorsPanel').contains(document.activeElement)]"), [True, True])
        page.js("closeErrors(); render(); 0")
        self.assertEqual(page.js("(was => { state.loading = true; const ready = tourReady(); state.loading = was; return [ready, tourReady()]; })(state.loading)"),
                         [False, True], "a read that runs: the tour waits for the cards")
        page.js("$('bellBtn').style.display = 'none'; 0")   # not shown: skipped
        page.click("#gearBtn")
        page.wait("cfgDrawn !== ''")
        page.click("#cfgTour")
        page.wait("!document.getElementById('tour').hidden")
        self.assertEqual(page.js("[$('tour').classList.contains('picking'), $('settings').classList.contains('open')]"), [True, False],
                         "Settings closes first, then the menu of chapters")
        page.click('#tourChapters [data-chapter="main"]')
        self.assertNotIn("Notifications.", page.js("tourSteps.map(s => s.title)"), "not shown: skipped")
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            colours = page.js("[...document.querySelectorAll('#tourCard .count, #tourCard p, #tourCard button:not(.primary)')].map(e =>"
                              " [e.id || e.className, getComputedStyle(e).color, getComputedStyle(e.tagName === 'BUTTON'"
                              " && getComputedStyle(e).backgroundColor !== 'rgba(0, 0, 0, 0)' ? e : $('tourCard')).backgroundColor])")
            self.assertEqual(len(colours), 6)                # the filled Next is the dialogs' own button, checked there
            for name, colour, under in colours:
                with self.subTest(theme=theme, element=name):
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        page.click("#tourSkip")
        self.assertTrue(page.js("$('tour').hidden"))
        page.js("$('bellBtn').style.display = ''; 0")
        for width in (390, 320):                          # a phone: the card fits and stays beside what it lights
            page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 760, "deviceScaleFactor": 1, "mobile": False})
            page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                    " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
            page.js("history.replaceState(null, '', location.pathname + location.search + '#tour/main');"
                    " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")   # a chapter by its address
            page.wait("!document.getElementById('tour').hidden")
            for chapter in page.js("TOUR.map(c => c.id)"):
                page.js(f"startTour('{chapter}'); 0")
                for at in range(page.js("tourShown() ? tourSteps.length : 0")):
                    page.js(f"tourAt = {at}; showTourStep()")
                    page.wait(self.TOUR_READY)
                    with self.subTest(width=width, step=page.js("$('tourTitle').textContent")):
                        self.assertEqual(page.js(lit), [True, True, True])
            page.key("Escape", 27)
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])

    TOUR_PLACE = ("(() => { const step = tourSteps[tourAt], main = $('cfgMain'), lit = tourTargets(step).map(e => (r => main.contains(e)"
                  " ? {left: r.left, right: r.right, top: r.top + main.scrollTop, bottom: r.bottom + main.scrollTop} : r)(e.getBoundingClientRect()));"   # Settings' fields: where in its scrolling part
                  " const onPage = !step.settings && !step.panel, x = onPage ? scrollX : 0, y = onPage ? scrollY : 0;"
                  " const section = SECTIONS.some(([id]) => id === step.settings);"   # one section shown at a time: each its own place
                  " return {title: step.title, place: step.settings ? 'Settings' + (section ? ': ' + step.settings : '') : step.panel ? 'panel: ' + step.panel : 'the page',"
                  " left: Math.min(...lit.map(r => r.left)) + x, right: Math.max(...lit.map(r => r.right)) + x,"
                  " top: Math.min(...lit.map(r => r.top)) + y, bottom: Math.max(...lit.map(r => r.bottom)) + y,"
                  " exampleTop: (ex => ex ? ex.getBoundingClientRect().top + y : null)(document.querySelector('.tourex')),"
                  " example: step.example ? step.example.say : null}; })()")

    @staticmethod
    def reads_after(before, now):
        """Reading order: below the one before, or on its row and not left of it (inside it counts), or in a column to
        its right."""
        if now["top"] >= before["bottom"] - 1:
            return True
        same_row = now["top"] < before["bottom"] and before["top"] < now["bottom"]
        return now["left"] >= (before["left"] if same_row else before["right"]) - 1

    @staticmethod
    def takes_its_place(before, now):
        """An example goes when the tour moves on: what follows may take its place (another example drawn where the
        one before began), or come below where it began. The same example drawn again in place (the next stop on it)
        is no move: its parts keep the reading order."""
        if before.get("exampleTop") is None:
            return False
        if now.get("example") != before.get("example"):
            return now["top"] >= before["exampleTop"] - 1
        return now.get("exampleTop") != before["exampleTop"] and now["top"] >= before["exampleTop"] - 1

    def test_each_chapter_of_the_tour_walks_in_reading_order(self):
        """Item: "The tour runs in chapters, …". The maintainer: "it jumps around". Inside a chapter each stop's element
        is below the one before, or on its row to the right of it, or in a column to its right; a stop inside a panel
        or a menu the tour opened counts in that one; an example goes when the tour moves on, and what follows may take
        its place. Settings shows one section at a time, each its own place, where its fields are in its scrolling part;
        its frame is one more: Search, the sidebar's foot, then the Save bar ("every setting gets a stop")."""
        self.assertTrue(self.reads_after({"left": 0, "right": 100, "top": 0, "bottom": 30}, {"left": 120, "right": 200, "top": 0, "bottom": 30}))
        self.assertTrue(self.reads_after({"left": 600, "right": 700, "top": 0, "bottom": 30}, {"left": 0, "right": 500, "top": 40, "bottom": 80}))
        self.assertTrue(self.reads_after({"left": 0, "right": 500, "top": 900, "bottom": 940}, {"left": 520, "right": 900, "top": 100, "bottom": 300}))
        self.assertTrue(self.reads_after({"left": 0, "right": 500, "top": 100, "bottom": 300}, {"left": 20, "right": 80, "top": 260, "bottom": 290}))
        self.assertFalse(self.reads_after({"left": 120, "right": 200, "top": 0, "bottom": 30}, {"left": 0, "right": 100, "top": 0, "bottom": 30}))
        self.assertFalse(self.reads_after({"left": 0, "right": 500, "top": 400, "bottom": 440}, {"left": 0, "right": 500, "top": 100, "bottom": 140}))
        page = self.page()
        for chapter in page.js("TOUR.map(c => c.id)"):
            page.js(f"startTour('{chapter}'); 0")
            before = None
            for at in range(page.js("tourShown() ? tourSteps.length : 0")):
                page.js(f"tourAt = {at}; showTourStep()")
                page.wait(self.TOUR_READY)
                now = page.js(self.TOUR_PLACE)
                with self.subTest(chapter=chapter, stop=now["title"]):
                    if before and before["place"] == now["place"]:
                        self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))
                before = now
            page.js("endTour(); 0")
        self.assertEqual(page.errors(), [])

    EVERY_BAND = ("load = async () => {}; { const p = allPrs()[0], r = state.repos.find(x => x.name === p.repo);"
                  " ['me', 'ready', 'reviewing', 'queued', 'author', 'done', 'skipped'].forEach((turn, i) => r.prs.push(Object.assign({}, p, {number: 9000 + i, turn}))); }"
                  " state.background = Object.assign({}, state.background, {running: ['api#214']});")   # and a review in line

    MAIN_STOPS = ["The title.", "The status.", "Check steps.", "Check now.", "Time between checks.", "Update.", "What's new.", "Support.",
                  "Themes.", "Notifications.", "Shut down.", "The tabs.", "My tickets.", "Logs.", "Check for updates.", "Activity.", "Sessions.", "Errors.",
                  "My tickets' flow.", "New ticket.", "A ticket is needed.", "Questions for others.", "A ticket.", "The ticket.", "Who acts.", "Ticket stages.",
                  "Subtasks.", "Your turn.", "A PR.", "The card's buttons.", "Ready for your approval.", "The card's buttons.", "Reviewing now.",
                  "Queued.", "Author's turn.", "Review stages.", "Approve again.", "A review's result.", "Quiet.", "Not reviewed.", "Merged today.", "The review queue.", "Automatic review.", "Repos.",
                  "Main's CI.", "Recent."]
    BANDS = ["Your turn", "Ready for your approval", "Reviewing now", "Queued", "Author's turn", "Quiet", "Not reviewed"]

    def walk_main(self, page):
        """Each shown stop of chapter 1: where it lights, the band heading it lights, and whether it shows an example."""
        page.js("startTour('main'); 0")
        stops = []
        for at in range(page.js("tourSteps.length")):
            page.js(f"tourAt = {at}; showTourStep(); 0")
            stop = page.js(self.TOUR_PLACE)
            stop.update(page.js("(t => ({band: t && t.querySelector('.btitle') ? t.querySelector('.btitle').textContent : null,"
                                " example: !!document.querySelector('.tourex'), said: $('tourEx').hidden ? null : $('tourEx').textContent}))"
                                "(tourTargets(tourSteps[tourAt])[0])"))
            stops.append(stop)
        page.js("endTour(); 0")
        return stops

    def test_the_main_page_chapter_walks_the_whole_page_in_reading_order(self):
        """Item: "The tour's Main page chapter walks the whole page in reading order." The maintainer: "it jumps around,
        doesn't show Your turn example item, should go over the whole main page". Chapter 1: the header left to right,
        the tabs and the links on their row, then the PR column top to bottom (Your turn, one card and its buttons,
        each band, Merged today), then the side column. Every band has its stop, in the bands' order; a band with no PR
        shows an example band in its place, and Your turn with no PR an Example card. On a phone the same order in its
        one column; an example goes when the tour moves on, and what follows takes its place or comes below it."""
        page = self.page()
        self.assertEqual(page.js("TOUR[0].stops.map(s => s.title)"), self.MAIN_STOPS)
        page.js(self.EVERY_BAND + " render(); 0")         # a PR in every band: each stop lights its own heading
        stops = self.walk_main(page)
        self.assertEqual([s["band"] for s in stops if s["band"]], self.BANDS, "a stop per band, in the bands' order")
        self.assertEqual([s["title"] for s in stops if s["band"]], ["Your turn.", "Ready for your approval.", "Reviewing now.",
                                                                    "Queued.", "Author's turn.", "Quiet.", "Not reviewed."])
        self.assertEqual([s["title"] for s in stops if s["example"]], ["My tickets' flow.", "New ticket.", "A ticket is needed.", "Questions for others.", "A ticket.", "Who acts.",
                                                                  "Ticket stages.", "Subtasks.", "Approve again.", "A review's result.", "Merged today."],
                         "real bands: no example but those of My tickets, above them, Approve again's and the review result's (no card "
                         "of others' PRs is opened or has it) and the merged list's")
        for before, now in zip(stops, stops[1:]):
            with self.subTest(stop=now["title"]):
                self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))

        page.js("state.repos.forEach(r => r.prs = []); render(); 0")   # no PR at all: an example in each band's place
        for stop in self.walk_main(page):
            if stop["band"]:
                with self.subTest(band=stop["band"]):
                    self.assertTrue(stop["example"], stop)
            if stop["title"] in ("Ready for your approval.", "Reviewing now.", "Queued.", "Author's turn.", "Quiet.", "Not reviewed."):
                page.js(f"startTour('main'); tourAt = tourSteps.findIndex(s => s.title === {stop['title']!r}); showTourStep(); 0")
                self.assertEqual(page.js("[...$('prs').children].map(e => e.classList.contains('tourex') ? 'example' : e.dataset.band || e.className)"
                                         ".slice(0, 2)"), ["me", "example"], "right under Your turn, the only band drawn")
                self.assertEqual(page.js("(b => [b.querySelector('.btitle').textContent, b.querySelectorAll('.card, .row, .onerow').length,"
                                         " b.querySelector('.extag').textContent, b.inert])(document.querySelector('#prs > .band.tourex'))"),
                                 [stop["band"], 1, "Example", True])
                page.js("endTour(); 0")
        page.js("startTour('main'); tourAt = tourSteps.findIndex(s => s.title === 'Your turn.'); showTourStep(); 0")
        self.assertEqual(page.js("[$('tourEx').textContent, !!document.querySelector('#prs .band.me > .card.tourex')]"),
                         ["An example: your turn is empty right now.", True], "Your turn empty: an Example card")
        page.js("endTour(); 0")

        phone = self.page()                               # a phone: the same order, one column from the tabs on
        phone.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 760, "deviceScaleFactor": 1, "mobile": False})
        phone.js("new Promise(done => { const wait = () => innerWidth === 390"
                 " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        phone.js(self.EVERY_BAND + " render(); 0")
        stops = self.walk_main(phone)
        titles = [s["title"] for s in stops]
        order = iter(self.MAIN_STOPS)
        self.assertTrue(all(title in order for title in titles), ("the same order", titles))
        column = stops[titles.index("The tabs."):]
        for before, now in zip(column, column[1:]):
            with self.subTest(width=390, stop=now["title"]):
                self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now)
                                or before["example"] and now["top"] >= before["top"] - 1, (before, now))
        phone.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])
        self.assertEqual(phone.errors(), [])

    # the Open part's rows (ui/mineopen/) start closed: OPEN_ROW opens the one that holds what q finds, and the settled
    # fold around it; OPEN_ALL opens every row and fold of the opened cards, the review's too
    OPEN_ROW = ("(q => { const e = document.querySelector(q), f = e && e.closest('.mofold'), i = e && e.closest('.moitem');"
                " if (f) f.open = true; if (i && i.querySelector(':scope > .mobody').hidden) i.querySelector(':scope > .morow > .moopen').click();"
                " return 0; })")
    OPEN_ALL = ("document.querySelectorAll('.minecard .mofold, .minecard details.mrfold').forEach(d => d.open = true);"
                " document.querySelectorAll('.minecard .moitem > .mobody[hidden]').forEach(b => b.parentElement.querySelector(':scope > .morow > .moopen').click()); 0")

    MINE_STOPS = ["My PRs.", "Auto-rebase.", "The flow.", "Grouped by ticket.", "A PR of yours.", "Where it stands.", "Not ready.", "All clear.",
                  "Optional checks.", "Review.", "Ask about it.", "Auto-fix.", "A ticket's chat.", "Review now.", "Stages.", "More actions.", "Your merged PRs."]
    CARD_STOPS = MINE_STOPS[MINE_STOPS.index("A PR of yours."):MINE_STOPS.index("More actions.") + 1]   # What it did is in the Review part's fold
    MINE_PR = """(() => { const one = state.myPrs[0];
        state.myPrs = [Object.assign({}, one, {ci: {state: 'running', running: 1, passed: 3, runningChecks: [{name: 'test',
          required: true, url: '#', since: '2026-10-07T10:00:00Z'}]}, behindMain: null, current: true, queued: null, background: null,
          startsByItself: false, conflict: null, rebase: null, follows: null, calls: [], autoFix: {on: false},
          wait: {ticket: 'api#' + one.number, mark: null},
          past: {session: 's-1', at: '2026-10-07T10:00:00Z', reviewed: {title: '1 step done', did: [],
            steps: [{name: 'Code', what: 'Reads every changed file at the PR head', state: 'done', actions: 3}]}},
          review: {head: one.head, reviewedAt: '2026-10-06T10:00:00Z', fixed: [], findings: [{id: 'f1', file: 'a.py',
            line: 1, problem: 'The retry never stops.', fix: 'for attempt in range(3):'}, {id: 'f2', file: 'b.py', line: 2,
            problem: 'A name is unclear.', mark: 'fixed'}]}})]; render(); })(); 0"""

    def walk_mine(self, page):
        """Each shown stop of chapter 2: where it lights, what it lights, and the example it shows, if any."""
        page.js("startTour('mine'); 0")
        stops = []
        for at in range(page.js("tourSteps.length")):
            page.js(f"tourAt = {at}; showTourStep(); 0")
            stop = page.js(self.TOUR_PLACE)
            stop.update(page.js("(lit => ({parts: lit.map(e => e.className + (e.dataset.part ? ' ' + e.dataset.part : '')), example: lit.some(e => !!e.closest('.tourex')),"
                                " said: $('tourEx').hidden ? null : $('tourEx').textContent}))(tourTargets(tourSteps[tourAt]))"))
            stops.append(stop)
        return stops

    def test_an_opened_card_whose_fix_session_is_at_work_draws(self):
        """A My PRs card opened with a fix session at work (its line has nowSince) drew its stages without a view and threw
        "Cannot read properties of undefined (reading 'span')": the card showed nothing."""
        page = self.page()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; chooseTab('api'); 0")
        page.js(self.MINE_PR)
        page.js("Object.assign(state.myPrs[0], {thread: {owners: {f1: {kind: 'on it', who: 'PAY-1', since: new Date(Date.now() - 180e3).toISOString()}}},"
                " live: [{fix: true, busy: true, now: 'running tests', nowSince: new Date(Date.now() - 120e3).toISOString()}]});"
                " chooseTab(MINE_TAB); render(); 0")
        self.assertIn("running tests", page.js("(document.querySelector('.minecard.open .mstrip .mdoing') || {}).textContent"))
        self.assertEqual(page.errors(), [])

    def test_the_my_prs_chapter_walks_a_pr_of_yours_from_top_to_bottom(self):
        """Item: "The tour's My PRs chapter walks a PR of yours from top to bottom." The maintainer: "doesn't cover the
        whole app". Chapter 2 opens the My PRs tab and walks it in reading order: the tab and its count, Auto-rebase,
        the flow, one row (its state sentence and its ›), where it stands, the Not ready fold with what is clear and the
        optional checks, the Review, its Auto-fix, Review now, Stages, then your merged PRs. With no PR of yours an Example row with findings stands in. The tab you were on comes
        back after Done, Skip or Escape, and while another chapter shows."""
        page = self.page()
        page.wait("state.myPrs && state.myPrs.length > 0")
        page.js("load = async () => {}; chooseTab('api'); 0")   # no more reads: the PRs stay as set here
        self.assertEqual(page.js("TOUR[1].stops.map(s => s.title)"), self.MINE_STOPS)
        back = "[tab, location.hash, localStorage.getItem('prwatch.tab'), !!document.querySelector('#prs .band.mine')]"
        last = "tourAt = tourSteps.length - 1; showTourStep(); 0"
        leaves = {"Skip": lambda: page.click("#tourSkip"), "Escape": lambda: page.key("Escape", 27),
                  "Done": lambda: (page.js(last), page.click("#tourNext")),
                  "the next chapter": lambda: (page.js(last), page.click("#tourNextChapter")),
                  "the chapter before": lambda: page.key("ArrowLeft", 37), "the menu of chapters": lambda: page.js("startTour(); 0")}
        for leave, act in leaves.items():
            page.js("startTour('mine'); 0")
            with self.subTest(leave=leave):
                self.assertEqual(page.js("[tab === MINE_TAB, location.hash, tourSteps.map(s => s.title)]"), [True, "#my-prs", self.MINE_STOPS])
                act()
                self.assertEqual(page.js(back), ["api", "#api", "api", False], "your tab back")
                page.js("endTour(); 0")
                self.assertEqual(page.js(back + ".concat(document.querySelectorAll('.tourex').length)"), ["api", "#api", "api", False, 0])
        page.js("startTour('mine'); history.replaceState(null, '', location.pathname + location.search + '#settings');"
                " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")   # the app's menu opens Settings meanwhile
        page.wait("$('settings').classList.contains('open')")
        self.assertEqual(page.js("[tab, location.hash, tourShown()]"), ["api", "#settings", False], "your tab back, the menu's address kept")
        page.js("closeSettings(); chooseTab('api'); 0")
        page.js("chooseTab(MINE_TAB); 0")                 # started on My PRs: it stays there
        page.js("startTour('mine'); 0")
        page.key("Escape", 27)
        self.assertEqual(page.js("[tab === MINE_TAB, location.hash]"), [True, "#my-prs"])
        page.js("chooseTab('api'); 0")

        page.js(self.MINE_PR)                             # a PR of yours with an open finding: every stop on it, no example
        stops = self.walk_mine(page)
        page.js("endTour(); 0")
        NOPE = ("Optional checks.", "Ask about it.")   # MINE_PR: no failing check that nothing requires, no criterion row to ask about
        self.assertEqual([s["title"] for s in stops], [t for t in self.MINE_STOPS if t not in NOPE])
        parts = {s["title"]: s["parts"] for s in stops}
        self.assertEqual([parts[t] for t in ("A PR of yours.", "Where it stands.", "Not ready.", "All clear.", "Review.")],
                         [["top"], ["mstrip built"], [""], ["rfgreen"], ["mrtoggle"]],
                         "its row, where it stands, the Not ready fold (a summary, no class), what is clear, the Review count"
                         " (ui/minestrip/, ui/readyfold/, ui/mineparts/)")
        self.assertEqual(parts["A ticket's chat."], ["cardbar"], "the ticket has no chat button here: the bar it would be in")
        self.assertEqual(page.js("TOUR.find(c => c.id === 'mine').stops.find(s => s.title === 'A PR of yours.').text"),
                         "Ready to merge, or how much is left. Click to open.", "the stop says the row opens")
        self.assertEqual(parts["Auto-fix."], ["fixslot"])
        self.assertIn("revnow", parts["Review now."][0])
        self.assertEqual(parts["Stages."], ["stages small mmap"])
        self.assertEqual(parts["More actions."], ["cbmorebtn"], "the card's ⋯: Waits for someone… is in it")
        for before, now in zip(stops, stops[1:]):
            with self.subTest(stop=now["title"]):
                self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))
        self.assertEqual(page.js("tab"), "api")
        page.js("state.myPrs[0].autoFix = null; render(); 0")   # Fix off: no Auto-fix on the card, so no stop, no example
        stops = self.walk_mine(page)
        page.js("endTour(); 0")
        self.assertEqual([s["title"] for s in stops], [t for t in self.MINE_STOPS if t not in NOPE + ("Auto-fix.",)])
        self.assertEqual([s["title"] for s in stops if s["example"] and s["title"] in self.CARD_STOPS], [], "one card, never the example beside it")
        for before, now in zip(stops, stops[1:]):
            with self.subTest(stop=now["title"], fix=False):
                self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))
        page.js("state.myPrs = []; render(); 0")          # none of yours: an Example row with findings in its place
        stops = self.walk_mine(page)
        self.assertEqual([s["title"] for s in stops], self.MINE_STOPS)
        self.assertEqual([s["title"] for s in stops if s["example"] and s["title"] in self.CARD_STOPS], self.CARD_STOPS)
        self.assertEqual(stops[self.MINE_STOPS.index("A PR of yours.")]["said"], "An example: you have no open PR right now.")
        for before, now in zip(stops, stops[1:]):
            with self.subTest(stop=now["title"], none=True):
                self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))
        page.js("tourAt = tourSteps.findIndex(s => s.title === 'A PR of yours.'); showTourStep(); 0")
        self.assertEqual(page.js("(c => [c.inert, c.querySelector('.extag').textContent, !!c.querySelector('.mstrip'), !!c.querySelector('.rfold'),"
                                 " !!c.querySelector('.fixslot .switch'), !!c.querySelector('.revnow'),"
                                 " getComputedStyle(document.querySelector('#prs .band.mine > .clear')).display])"
                                 "(document.querySelector('#prs .band.mine > .minecard.open.tourex'))"),
                         [True, "Example", True, True, True, True, "none"],
                         "one row with its steps, the Not ready fold, Auto-fix and Review now, in place of the empty line")
        page.key("Escape", 27)
        self.assertEqual(page.js(back + ".concat(document.querySelectorAll('.tourex').length)"), ["api", "#api", "api", False, 0])
        self.assertEqual(page.errors(), [])

    def test_the_tour_card_never_covers_what_it_lights_on_a_phone(self):
        """At 320 px the card of a stop (My PRs.) can be taller than the room left above or below its tab once the
        header takes a line more (a longer chip text, a note): the tab goes up, the card under it. Seen as a flake: the
        tour test failed there whenever the header was taller. Words longer than a 320 × 760 window (made so here: the
        stops are one short line since the tour runs in chapters) leave no side that holds the card whole, so it takes
        the taller side and its words scroll (ui/tourspot/), by keys too, Next still in the window; placed again (its
        timer) it keeps where the reader scrolled, the next stop starts at its first word, and one that fits is whole
        again. What it lights below the window (the page scrolled) keeps the card in it."""
        page = self.page(self.url + "#tour/mine", ready="!document.getElementById('tour').hidden")
        spot = "tourSpot.spot({left: 20, top: %d, bottom: %d}, {width: 300, height: %d, words: %d}, {width: 320, height: 760})"
        for (top, bottom, height, words), want in (
                ((100, 140, 400, 300), {"left": 12, "top": 150, "words": None, "whole": True}),     # below it
                ((500, 540, 400, 300), {"left": 12, "top": 90, "words": None, "whole": True}),      # above it
                ((300, 340, 900, 800), {"left": 12, "top": 350, "words": 302, "whole": False}),     # the taller side: below, cut
                ((500, 540, 900, 800), {"left": 12, "top": 8, "words": 382, "whole": False}),       # above, cut
                ((20, 740, 400, 300), {"left": 12, "top": 352, "words": None, "whole": False}),     # no room for a cut: over it
                ((900, 940, 400, 300), {"left": 12, "top": 350, "words": None, "whole": True})):    # it is below the window
            with self.subTest(lit=(top, bottom), card=height):
                self.assertEqual(page.js(spot % (top, bottom, height, words)), want)
        page.call("Emulation.setDeviceMetricsOverride", {"width": 320, "height": 760, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 320"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        page.js("$('page').style.marginTop = '60px'; scrollTo(0, 0); tourAt = tourSteps.findIndex(s => s.title === 'My PRs.'); showTourStep(); 0")
        self.assertEqual(page.js("$('tourTitle').textContent"), "My PRs.")
        self.assertEqual(page.js(self.TOUR_LIT), [True, True, True], "lit, the card in the window and beside it")
        tour_words = "$('tourWords')"
        page.js("[tourAt, tourAt + 1].forEach(at => tourSteps[at] = (s => Object.assign({}, s, {text: s.text.repeat(Math.ceil(5000 / s.text.length))}))"
                "(tourSteps[at])); showTourStep(); 0")   # words far longer than the window, here and at the next stop
        self.assertEqual(page.js(self.TOUR_LIT), [True, True, True], "still in the window and beside its tab")
        self.assertEqual(page.js(f"(s => [s.scrollHeight > s.clientHeight + 100, s.tabIndex, (n => n.top >= 0 && n.bottom <= innerHeight)"
                                 f"($('tourNext').getBoundingClientRect())])({tour_words})"), [True, 0, True],
                         "its words scroll, by keys too; Next in view")
        page.js(f"{tour_words}.scrollTop = 200; placeTour(); 0")
        self.assertEqual(page.js(f"{tour_words}.scrollTop"), 200, "placed again: the reader's place kept")
        page.click("#tourNext")
        self.assertEqual(page.js(f"(s => [$('tourTitle').textContent !== 'My PRs.', s.scrollTop, s.scrollHeight > s.clientHeight])({tour_words})"),
                         [True, 0, True], "the next long stop: from its first word")
        self.assertEqual(page.js(self.TOUR_LIT), [True, True, True])
        page.js("tourSteps[tourAt] = Object.assign({}, tourSteps[tourAt], {text: 'Short.'}); showTourStep(); 0")
        self.assertEqual(page.js(f"(s => [s.style.maxHeight, s.scrollHeight === s.clientHeight, s.tabIndex])({tour_words})"), ["", True, -1],
                         "a stop that fits: whole again")
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.errors(), [])

    TOUR_IN_SETTINGS = ("(() => { const h = $('tourHole').getBoundingClientRect(), c = $('tourCard').getBoundingClientRect();"
                        " const t = tourTargets(tourSteps[tourAt]).map(e => e.getBoundingClientRect()), m = $('cfgMain').getBoundingClientRect();"
                        " const shown = [...document.querySelectorAll('#cfgForm .cfgsec')].filter(e => e.getClientRects().length).map(e => e.dataset.sec);"
                        " return {title: $('tourTitle').textContent, count: $('tourCount').textContent, open: $('settings').classList.contains('open'),"
                        " shown, picked: $('settings').classList.contains('picked'), lit: t.length > 0 && t.every(r => r.left >= h.left"
                        " && r.right <= h.right && r.top >= h.top && r.bottom <= h.bottom && r.bottom > 0 && r.top < innerHeight),"
                        " inMain: tourTargets(tourSteps[tourAt]).every(e => !$('cfgMain').contains(e) || (r => r.top >= m.top - 1 && r.bottom <= m.bottom + 1)(e.getBoundingClientRect())),"
                        " card: c.left >= 0 && c.right <= innerWidth && c.top >= 0 && c.bottom <= innerHeight"
                        " && (c.bottom <= h.top || c.top >= h.bottom || c.right <= h.left || c.left >= h.right)}; })()")

    def test_the_tour_walks_through_settings(self):
        """Items: the tour walks through Settings too, its own chapter since the tour runs in chapters, then "The tour's
        Settings chapter has a stop for every setting." From the ⚙ stop, Next opens Settings and walks each section in
        the sidebar's order, its heading and then every setting in it, then Search, the sidebar's foot and the Save bar;
        Back to ⚙ or the tour's end closes it, and nothing is saved. Edits are never dropped: the end asks Save /
        Discard / Keep editing. On a phone the stops follow the list of sections, then one section; the frame's stops
        show the list."""
        page = self.page()
        saved = self.box.read("config.json")
        sections = page.js("SECTIONS.map(([id]) => id)")
        walk = page.js("TOUR.find(c => c.id === 'settings').stops.filter(s => s.settings && !s.phone).map(s => s.settings)")
        self.assertEqual([at for i, at in enumerate(walk) if not i or walk[i - 1] != at], sections + ["search", "foot", "save"],
                         "each section once, in the sidebar's order, then Search, the sidebar's foot and the Save bar")
        page.js("startTour('settings'); 0")
        self.assertEqual(page.js("$('tourTitle').textContent"), "Settings.", "the chapter starts at ⚙")
        self.assertFalse(page.js("$('settings').classList.contains('open')"))
        page.click("#tourNext")
        page.wait("cfgDrawn !== ''")
        for at, section in enumerate(walk):
            now = page.js(self.TOUR_IN_SETTINGS)
            with self.subTest(stop=now["title"]):
                self.assertEqual(now["count"], f"Settings · {at + 2} of {len(walk) + 1}")
                self.assertTrue(now["open"] and now["lit"] and now["inMain"] and now["card"], now)
                if section in sections:
                    self.assertEqual(now["shown"], [section], "its section is the one shown")
            if at < len(walk) - 1:
                page.click("#tourNext")
        self.assertEqual(page.js(self.TOUR_NOW)[2:5], ["Save.", "Done", ""], "the last chapter with a stop: no next one")
        self.assertEqual([self.box.read("config.json"), page.js("cfgChanged()")], [saved, False], "walked through: nothing changed")
        page.js("tourAt = tourSteps.findIndex(s => s.settings); showTourStep(); 0")
        page.click("#tourBack")
        self.assertEqual(page.js("[$('tourTitle').textContent, $('settings').classList.contains('open'), $('page').inert]"),
                         ["Settings.", False, True], "Back to ⚙: Settings closes, the tour goes on")
        page.click("#tourNext")
        page.wait("cfgDrawn !== ''")
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('tour').hidden, $('settings').classList.contains('open'), $('page').inert]"), [True, False, False])

        page.js("startTour('settings'); tourAt = tourSteps.findIndex(s => s.settings); showTourStep(); 0")   # an edit under the tour
        page.wait("cfgDrawn !== ''")
        page.js("$('f_title').value = 'Changed'; $('f_title').dispatchEvent(new Event('input', {bubbles: true})); 0")
        self.assertTrue(page.js("cfgChanged()"))
        page.click("#tourBack")
        self.assertTrue(page.js("$('settings').classList.contains('open')"), "never closed with changes without asking")
        page.click("#tourSkip")
        _, _, buttons, _ = self.dialog(page, "Save changes?")
        self.assertEqual(buttons, ["Keep editing", "Discard", "Save"])
        page.click("#dlgB1")
        self.assertEqual(page.js("[$('tour').hidden, $('settings').classList.contains('open')]"), [True, False])
        self.assertEqual(self.box.read("config.json"), saved, "the tour saved nothing")
        self.assertEqual(self.box.mutations(), [])

        page.js("startTour('settings'); tourAt = tourSteps.findIndex(s => s.settings) + 4; showTourStep(); 0")   # the app's menu: Settings
        page.wait("cfgDrawn !== ''")
        page.js("history.replaceState(null, '', location.pathname + location.search + '#settings/updates');"
                " window.dispatchEvent(new HashChangeEvent('hashchange')); 0")
        page.wait("cfgDrawn !== '' && cfgSection === 'updates'")
        self.assertEqual(page.js("[$('tour').hidden, $('settings').classList.contains('open')]"), [True, True], "it stays, at what was asked")
        page.js("closeSettings(); 0")

        page.js("window.realFetch = window.fetch; window.fetch = (url, opts) => /^\\/api\\/config/.test(url)"   # config.json does not read
                " ? realFetch(url, opts).then(r => r.json()).then(d => new Response(JSON.stringify(Object.assign(d, {broken: 'config.json: a typo'}))))"
                " : realFetch(url, opts); startTour('settings'); 0")
        page.click("#tourNext")
        page.wait("$('tourTitle').textContent === 'Settings.' && !$('settings').classList.contains('open')")
        self.assertEqual(page.js(self.TOUR_NOW)[1:4], ["Settings · 1 of 1", "Settings.", "Done"], "no stop in it: back at ⚙")
        page.js("endTour(); window.fetch = (url, opts) => /^\\/api\\/config/.test(url) ? new Promise(() => {})"   # never read
                " : realFetch(url, opts); startTour('settings'); tourAt = tourSteps.findIndex(s => s.settings); showTourStep();"
                " for (let i = 0; i < 25; i++) placeTour(); 0")
        self.assertEqual(page.js("[tourSteps.some(s => s.settings), $('tourTitle').textContent, $('settings').classList.contains('open')]"),
                         [False, "Settings.", False], "not read in 10 s: no stop in it")
        page.js("endTour(); window.fetch = realFetch; 0")

        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 760, "deviceScaleFactor": 1, "mobile": False})
        page.js("new Promise(done => { const wait = () => innerWidth === 390"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        page.js("startTour('settings'); tourAt = tourSteps.findIndex(s => s.settings); showTourStep(); 0")
        page.wait("cfgDrawn !== ''")
        for at, section in enumerate(["list"] + walk):
            now = page.js(self.TOUR_IN_SETTINGS)
            with self.subTest(phone=now["title"]):
                self.assertEqual(now["count"], f"Settings · {at + 2} of {len(walk) + 2}")
                self.assertTrue(now["open"] and now["lit"] and now["inMain"] and now["card"], now)
                self.assertEqual(now["picked"], section in sections, "one section, or the list (with Search, its foot and Save)")
                if section in sections:
                    self.assertEqual(now["shown"], [section])
            if at < len(walk):
                page.click("#tourNext")
        page.key("Escape", 27)
        page.call("Emulation.clearDeviceMetricsOverride", {})
        self.assertEqual(page.js("[$('tour').hidden, $('settings').classList.contains('open')]"), [True, False])
        self.assertEqual(self.box.read("config.json"), saved)
        self.assertEqual(page.errors(), [])

    SETTING_STOPS = """(() => {
      const stops = TOUR.find(c => c.id === 'settings').stops.filter(s => SECTIONS.some(([id]) => id === s.settings));
      const found = s => [].concat(s.at).map(sel => document.querySelector(sel)), lit = stops.flatMap(found).filter(Boolean);
      const name = el => ((el.querySelector('.name') || {}).textContent || el.id || el.className).trim();
      const after = (a, b) => !!(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
      return {
        astray: stops.flatMap(s => [].concat(s.at).filter(sel => !(el => el && el.closest('#sec_' + s.settings))(document.querySelector(sel)))
          .map(sel => s.title + ' ' + sel)),
        unlit: [...document.querySelectorAll('#cfgForm .cfgsec > .field')].filter(f => !lit.some(el => el === f || f.contains(el))).map(name),
        rules: [...document.querySelectorAll('#rulesField > .rr-head, #ruleRows .rr-grp, #addRule, #ruleGrid, #groupRows')]
          .filter(part => !lit.includes(part)).map(name),
        jumps: SECTIONS.flatMap(([id]) => stops.filter(s => s.settings === id).map(s => [s.title, found(s)[0]])).filter(([, el]) => el)
          .filter(([, el], i, all) => i && all[i - 1][1].closest('.cfgsec') === el.closest('.cfgsec') && !after(all[i - 1][1], el)).map(([title]) => title),
        heads: SECTIONS.map(([id]) => stops.find(s => s.settings === id)).map(s => s && (found(s)[0] || {}).id),
      };
    })()"""

    def test_the_settings_chapter_has_a_stop_for_every_setting(self):
        """Item: "The tour's Settings chapter has a stop for every setting." The maintainer: "the settings tour doesn't
        cover everything", then "go, queue them" to "every setting gets a stop, in the order shown on screen". Every
        field Settings draws is lit by a stop (a new setting without one fails here), and so is each part of the rules:
        their heading, each group, Add rule, the effective settings and Groups. A section's stops start at its heading
        and follow it top to bottom; each stop's part is in its own section."""
        page = self.page()
        page.js("openSettings(); 0")
        page.wait("cfgDrawn !== ''")
        found = page.js(self.SETTING_STOPS)
        self.assertEqual(found["astray"], [], "each stop's part is drawn, in its section")
        self.assertEqual(found["unlit"], [], "every setting has its stop")
        self.assertEqual(found["rules"], [], "each part of the rules has its stop")
        self.assertEqual(found["jumps"], [], "a section's stops follow it top to bottom")
        self.assertEqual(found["heads"], [f"sh_{id}" for id in page.js("SECTIONS.map(([id]) => id)")], "each section starts at its heading")
        page.js("$('sec_advanced').insertAdjacentHTML('beforeend', '<div class=\"field\"><label class=\"name\">A new one</label></div>'); 0")
        self.assertEqual(page.js(self.SETTING_STOPS)["unlit"], ["A new one"])
        page.js("closeSettings(); 0")
        self.assertEqual(page.errors(), [])

    TOUR_EXAMPLE = ("(() => { const ex = [...document.querySelectorAll('.tourex')], h = $('tourHole').getBoundingClientRect();"
                    " const t = tourTargets(tourSteps[tourAt]).map(e => e.getBoundingClientRect());"
                    " return {title: $('tourTitle').textContent, said: $('tourEx').hidden ? null : $('tourEx').textContent,"
                    " n: ex.length, tag: ex.map(e => e.querySelector('.extag') && e.querySelector('.extag').textContent),"
                    " inert: ex.every(e => e.inert), leads: ex.flatMap(e => [e, ...e.querySelectorAll('*')])"
                    ".filter(e => [...e.attributes].some(a => /^(data-(?!stop$|part$)|href$|id$)/.test(a.name))).length,"   # a part's name leads nowhere
                    " lit: t.length > 0 && t.every(r => r.left >= h.left && r.right <= h.right && r.top >= h.top && r.bottom <= h.bottom)}; })()")

    def test_the_tour_shows_an_example_where_the_page_has_nothing_to_show(self):
        """Items: the tour shows an example where the page has nothing to show, then "The tour runs in chapters, shows
        an example wherever a part is empty, …". With no PRs at all every stop with an example is still shown; a stop
        with nothing of its own (no card, nothing in line, nothing lately) shows a sample drawn by the page's own
        functions, tagged Example, inert, lit with it (never a bare heading), and the tour card says so; it is gone
        when the tour moves on or ends, and nothing is sent. With real PRs no example shows."""
        page = self.page()
        page.js("load = async () => {}; window.sent = []; const real = window.fetch;"
                " window.fetch = (url, opts) => { if (opts && opts.method && opts.method !== 'GET') sent.push(String(url)); return real(url, opts); };"
                " post = async (path, body) => { sent.push(path); return {ok: true}; };"
                " state.repos.forEach(r => r.prs = []); state.myPrs = []; state.timeline = [];"
                " state.background = Object.assign({}, state.background, {running: []}); render(); 0")
        self.panel_lists(page, full=False)                # and nothing in the panels' lists
        self.assertEqual(page.js("[document.querySelectorAll('#prs .card').length, [...$('lineList').querySelectorAll('.lnone')].map(e => e.textContent).join(' / '), $('timeline').textContent.trim()]"),
                         [0, "Nothing queued / Nothing queued", "Nothing yet"], "the page has nothing to show")
        page.js("startTour('main')")
        self.assertTrue(page.js("TOUR[0].stops.filter(s => s.example).every(s => tourSteps.includes(s))"), "every stop with an example is shown, also A PR.")
        examples = {"My tickets' flow.": "An example: the flow at the top of My tickets.",
                    "New ticket.": "An example: the New ticket button on My tickets.",
                    "A ticket is needed.": "An example: a session's ask for a ticket.",
                    "Questions for others.": "An example: a session's question for someone else.",
                    "A ticket.": "An example: a ticket on My tickets.",
                    "Who acts.": "An example: a ticket's owner line.",
                    "Ticket stages.": "An example: a ticket row's Stages button.",
                    "Subtasks.": "An example: a story's subtasks, in its card.",
                    "Grouped by ticket.": "An example: no PR of yours names a ticket right now.",
                    "Your turn.": "An example: your turn is empty right now.",
                    "A PR.": "An example: a PR waiting for you.",
                    "The card's buttons.": "An example: nothing waits for you right now.",
                    "Ready for your approval.": "An example: nothing waits for your approval.",
                    "Reviewing now.": "An example: no review runs right now.",
                    "Queued.": "An example: nothing is queued for review.",
                    "Author's turn.": "An example: no PR waits for its author.",
                    "Review stages.": "An example: no teammate's PR has a review map.",
                    "Approve again.": "An example: no review dropped your approval.",
                    "A review's result.": "An example: no opened card shows a review.",
                    "Quiet.": "An example: no PR is quiet right now.",
                    "Not reviewed.": "An example: no rule leaves a PR out.",
                    "The review queue.": "An example: nothing is queued right now.",
                    "Merged today.": "An example: nothing merged lately.",
                    "Recent.": "An example: nothing happened lately.",
                    "One event.": "An example: nothing was logged yet.",
                    "One action.": "An example: PR Watch did nothing yet.",
                    "Live sessions.": "An example: no session ran yet.",
                    "One session.": "An example: no session ran yet.",
                    "One error.": "An example: no error so far.",
                    "A PR of yours.": "An example: you have no open PR right now.",
                    **{title: "An example: no PR of yours is opened right now." for title in self.CARD_STOPS[1:]},
                    "Your merged PRs.": "An example: nothing of yours merged lately."}
        seen = []
        for part in range(page.js("TOUR.length")):
            page.js(f"tourBegin({part})")
            card_part = page.js(f"TOUR[{part}].id") == "mine"   # a title of a card part is its stop in My PRs only: Main page's Sessions. is the header's link, the settings have an Auto-fix.
            shows = {title: said for title, said in examples.items() if card_part or title not in self.CARD_STOPS and title != "Sessions."}
            for at in range(page.js("tourShown() ? tourSteps.length : 0")):
                page.js(f"tourAt = {at}; showTourStep()")
                page.wait(self.TOUR_READY)
                now = page.js(self.TOUR_EXAMPLE)
                with self.subTest(step=now["title"]):
                    self.assertTrue(now["lit"], "lit, its example with it")
                    if now["title"] in shows:
                        seen.append(now["title"])
                        self.assertEqual([now["said"], now["n"], now["tag"], now["inert"], now["leads"]],
                                         [shows[now["title"]], 1, ["Example"], True, 0])
                    else:
                        self.assertEqual([now["said"], now["n"]], [None, 0], "no example where the page has its own")
                if now["title"] == "A PR.":
                    card = page.js("(c => [c.closest('.band.me') !== null, c.querySelector('.title').textContent,"
                                   " [...c.querySelectorAll('.pill')].map(p => p.textContent), [...c.querySelectorAll('button')].map(b => b.textContent),"
                                   " getComputedStyle(document.querySelector('.band.me .clear')).display])(document.querySelector('#prs .card.tourex'))")
                    self.assertEqual(card, [True, "Add a retry to the payment call", ["test", "PR Size Labeler"], ["Approve", "Review now"], "none"])
                    page.js("render(); 0")                # the page is drawn again: the example stays
                    self.assertEqual(page.js("document.querySelectorAll('#prs .card.tourex').length"), 1)
                    page.js("document.querySelectorAll('.tourex button, .tourex a').forEach(b => b.click()); 0")
                    for theme in THEMES:
                        page.js(f"applyTheme('{theme}')")
                        colour, under = page.js("(t => [getComputedStyle(t).color, getComputedStyle(t).backgroundColor])"
                                                "(document.querySelector('.tourex .extag'))")
                        with self.subTest(theme=theme):
                            self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        self.assertEqual(seen, ["My tickets' flow.", "New ticket.", "A ticket is needed.", "Questions for others.", "A ticket.", "Who acts.", "Ticket stages.", "Subtasks.",
                                "Your turn.", "A PR.", "The card's buttons.", "Ready for your approval.", "Reviewing now.", "Queued.", "Author's turn.",
                                "Review stages.", "Approve again.", "A review's result.", "Quiet.", "Not reviewed.", "Merged today.", "The review queue.", "Recent.",
                                "Grouped by ticket.", "A PR of yours.", *self.CARD_STOPS[1:], "Your merged PRs.", "One event.", "One action.", "Live sessions.", "One session.", "One error."])
        page.key("Escape", 27)
        self.assertEqual(page.js("[document.querySelectorAll('.tourex').length, $('tourEx').hidden, [...$('lineList').querySelectorAll('.lnone')].map(e => e.textContent).join(' / '),"
                                 " getComputedStyle(document.querySelector('.band.me .clear')).display,"
                                 " sent.filter(url => !url.startsWith('/api/rules/check'))]"),   # Rules' check as drawn: it changes nothing
                         [0, True, "Nothing queued / Nothing queued", "block", []], "gone after the tour; nothing sent")
        self.assertEqual(self.box.mutations(), [])
        self.assertEqual(page.errors(), [])

        real = self.page()                                # real PRs in every band, a line, a merged one and Recent: no example anywhere
        real.js(self.EVERY_BAND + " state.merged = {mine: [mergedUi.fixture({mergedAt: new Date().toISOString(), byYou: true})],"
                " prs: [mergedUi.fixture({mergedAt: new Date().toISOString()})]}; render(); startTour()")
        real.js(self.MINE_PR)                             # and an opened PR of yours with an open finding
        self.panel_lists(real, full=True)                 # and a row in each of the panels' lists
        for part in range(real.js("TOUR.length")):
            real.js(f"tourBegin({part})")
            for at in range(real.js("tourShown() ? tourSteps.length : 0")):
                real.js(f"tourAt = {at}; showTourStep()")
                real.wait(self.TOUR_READY)
                title = real.js("$('tourTitle').textContent")   # My tickets' parts are on My tickets only, no PR of yours names a ticket, and no card here
                self.assertEqual(real.js("[document.querySelectorAll('.tourex').length, $('tourEx').hidden]"),   # lost its approval
                                 [1, False] if title in ("My tickets' flow.", "New ticket.", "A ticket is needed.", "Questions for others.", "A ticket.",
                                                         "Who acts.", "Ticket stages.", "Subtasks.", "Grouped by ticket.", "Approve again.",
                                                         "A review's result.") else [0, True], title)
        self.assertEqual(real.errors(), [])

        other = self.page()                               # Your turn empty, PRs in the other bands: its heading is never bare
        other.js("load = async () => {}; state.repos.forEach(r => r.prs.forEach(p => { if (p.turn === 'me') p.turn = 'author'; }));"
                 " render(); startTour('main'); tourAt = tourSteps.findIndex(s => s.title === 'Your turn.'); showTourStep()")
        now = other.js(self.TOUR_EXAMPLE)
        self.assertEqual([now["title"], now["said"], now["n"], now["lit"], other.js("!!document.querySelector('#prs .band.me .card.tourex')")],
                         ["Your turn.", "An example: your turn is empty right now.", 1, True, True])
        other.js("tourAt = tourSteps.findIndex(s => s.title === 'A PR.'); showTourStep()")
        now = other.js(self.TOUR_EXAMPLE)
        self.assertEqual([now["said"], now["n"], now["lit"], other.js("!!document.querySelector('#prs .band.me > .card.tourex')")],
                         ["An example: a PR waiting for you.", 1, True, True], "a PR in another band: A PR. still shows one in Your turn")
        real.js("endTour(); document.querySelector('#prs .band.me .bandfold').click(); 0")   # Your turn folded, its PRs counted
        real.js("startTour('main'); tourAt = tourSteps.findIndex(s => s.title === 'Your turn.'); showTourStep()")
        self.assertEqual(real.js("[$('prs').querySelector('.band.me .bandfold').getAttribute('aria-expanded'), $('tourTitle').textContent,"
                                 " document.querySelectorAll('.tourex').length, $('tourEx').hidden]"),
                         ["false", "Your turn.", 0, True], "a folded band with PRs is not empty")
        self.assertFalse(real.js("tourSteps.some(s => s.title === 'A PR.')"), "its cards hidden: A PR. is skipped, never a made-up card")
        real.js("endTour(); document.querySelector('#prs .band.me .bandfold').click(); 0")   # open again: the browser keeps a fold
        self.assertEqual(real.errors(), [])
        self.assertEqual(other.errors(), [])

    @staticmethod
    def panel_lists(page, full):
        """The panels' lists as the server answers them, from now on: empty, or one row each (an event, an action, a
        session, an error)."""
        at = "2026-10-09T08:00:00Z"
        one = lambda row: [row] if full else []
        lists = {"/api/logs": {"lines": one({"at": at, "kind": "push", "repo": "api", "number": 214, "text": "new push"}),
                               "end": int(full), "older": False, "total": int(full), "file": "events.log", "path": ""},
                 "/api/activity": {"items": one({"kind": "config", "text": "Settings changed", "at": at}),
                                   "kinds": {"config": int(full)}, "repos": [], "models": [], "page": 1, "pages": 1, "path": ""},
                 "/api/sessions": {"rows": one({"repo": "api", "pr": 214, "job": "review", "state": "running", "startedAt": at,
                                                "tmux": "pr-watch-api-214", "can": {}}),
                                   "page": 1, "pages": 1, "live": int(full), "rogue": 0, "path": ""},
                 "/api/errors": {"errors": one({"id": "e1", "severity": "error", "source": "github", "message": "gh failed",
                                                "count": 1, "firstSeen": at, "lastSeen": at, "text": "exit 1"}),
                                 "summary": {"open": int(full), "worst": "error"}, "path": ""}}
        page.js("(lists => { const get = api.get; api.get = (path, query) => lists[path]"
                " ? Promise.resolve(JSON.parse(JSON.stringify(lists[path]))) : get(path, query); })(%s); 0" % json.dumps(lists))

    PANEL_STOPS = ["Working hours.", "How often.", "After hours.", "What's new.", "Last update check.", "Theme families.", "Light, Dark, Auto.",
                   "Notifications on or off.", "Power.", "Three logs.", "Filter the events.", "One event.", "Check for updates.",
                   "Kind and repo.", "One action.", "Live sessions.", "One session.", "Health.", "Severity and source.", "One error.", "Earlier runs."]
    OPEN_NOW = ("[!$('everyMenu').hidden && 'every', $('dialog').classList.contains('open') && $('dlgTitle').textContent,"
                " !$('themeMenu').hidden && 'theme', logSheet.shown() && 'logs: ' + logSheet.tab(), sessionSheet.shown() && 'sessions',"
                " errorsOpen() && 'errors', didPanel.shown() && 'did'].filter(Boolean)")

    def test_the_panels_chapter_opens_each_one_walks_it_and_closes_it(self):
        """Item: "The tour's Panels and menus chapter opens each one, walks it and closes it." The maintainer:
        "doesn't cover the whole app", then "go, queue them". Chapter 3 opens, in the header's order and then the link
        row's, the interval menu, What's new, Themes, the Logs sheet, Activity, Sessions and Errors, lights their parts
        one stop each, and closes each before the next; Notifications, Power and Check for updates are shown, never
        pressed. Nothing is sent to the server but reads, and nothing in what the tour opened takes a key. A list with
        nothing in it shows an Example (an event, an action, a session, an error) over its empty line; leaving the
        tour closes them all."""
        page = self.page()
        self.assertEqual(page.js("TOUR[2].stops.map(s => s.title)"), self.PANEL_STOPS)
        page.js("window.sent = []; { const real = window.fetch; window.fetch = (url, opts) => {"
                " if (((opts || {}).method || 'GET') !== 'GET') sent.push(String(url)); return real(url, opts); }; } 0")
        self.panel_lists(page, full=False)
        page.js("startTour('panels'); 0")
        split = page.js("!!$('pmAfter')")                   # During and After hours apart: a stop of their own
        self.assertEqual(page.js("tourSteps.map(s => s.title)"), [t for t in self.PANEL_STOPS if split or t != "After hours."])
        roots = {"every": "#everyMenu", "whatsnew": "#dialog", "theme": "#themeMenu", "logs": "#logsPanel", "activity": "#logsPanel",
                 "sessions": "#sessionsPanel", "errors": "#errorsPanel", "did": "#didPanel"}
        opens = {"every": ["every"], "whatsnew": ["What's new"], "theme": ["theme"], "logs": ["logs: events"],
                 "activity": ["logs: activity"], "sessions": ["sessions"], "errors": ["errors"], "did": ["did"], None: []}
        walked = []
        for at in range(page.js("tourSteps.length")):
            if at:
                page.click("#tourNext")
            page.wait(self.TOUR_READY)
            title, panel = page.js("[tourSteps[tourAt].title, tourSteps[tourAt].panel || null]")
            walked.append(panel)
            with self.subTest(stop=title):
                self.assertEqual(page.js(self.OPEN_NOW), opens[panel], "its panel open, every other closed")
                self.assertEqual(page.js(self.TOUR_LIT), [True, True, True])
                self.assertTrue(page.js("document.activeElement === $('tourNext')"), "the keys stay the tour's")
                if panel:
                    root = json.dumps(roots[panel])
                    self.assertTrue(page.js(f"tourTargets(tourSteps[tourAt]).every(el => !!el.closest({root}))"), "lit in it")
                    self.assertTrue(page.js(f"!!document.querySelector({root}).closest('[inert]')"), "lit only: nothing in it takes a key")
                if title in ("One event.", "One action.", "Live sessions.", "One session.", "One error."):
                    self.assertEqual(page.js("[[...document.querySelectorAll('.tourex')].map(e => [e.querySelector('.extag').textContent, e.inert]),"
                                             " tourTargets(tourSteps[tourAt]).every(el => !!el.closest('.tourex')), $('tourEx').hidden]"),
                                     [[["Example", True]], True, False], "an example, lit")
                    self.assertEqual(page.js(f"[...document.querySelector({root}).querySelectorAll('.errempty')]"
                                             ".filter(e => e.getClientRects().length).map(e => e.textContent)"), [], "its empty line hidden")
        self.assertEqual([p for i, p in enumerate(walked) if p and p != (walked[i - 1] if i else None)],
                         ["every", "whatsnew", "theme", "logs", "activity", "sessions", "errors", "did"],
                         "each opened once: the header's, then the link row's")
        self.assertEqual(page.js(self.TOUR_NOW)[3:5], ["Done", "Next: Settings"])
        page.click("#tourNext")                           # Done: what the tour opened closes
        self.assertEqual(page.js(f"[$('tour').hidden, {self.OPEN_NOW}, document.querySelectorAll('.tourex').length, $('page').inert,"
                                 " $('errorsPanel').inert, $('dialog').inert]"), [True, [], 0, False, False, False])

        page.js("startTour('panels'); tourAt = tourSteps.findIndex(s => s.title === 'Kind and repo.'); showTourStep(); 0")
        page.wait(self.TOUR_READY)
        page.click("#tourBack")                           # Check for updates: on the page, the sheet closed
        self.assertEqual([page.js("$('tourTitle').textContent"), page.js(self.OPEN_NOW)], ["Check for updates.", []])
        page.click("#tourBack")                           # back in the Logs sheet: open again at Events
        page.wait(self.TOUR_READY)
        self.assertEqual([page.js("$('tourTitle').textContent"), page.js(self.OPEN_NOW)], ["One event.", ["logs: events"]])
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[$('tour').hidden, {self.OPEN_NOW}, document.querySelectorAll('.tourex').length]"), [True, [], 0])
        self.assertEqual(page.js("sent"), [], "nothing sent but reads: no check, no update, no setting saved")
        self.assertEqual(page.errors(), [])

    def test_the_first_setup_ends_in_the_tour_and_a_setup_run_again_does_not(self):
        """Item: the tour starts once after the first setup: its Open the dashboard goes to #tour/main, the tour's
        first chapter; Save and reinstall goes to the dashboard as before."""
        for installed in (False, True):
            setup = self.page(f"{self.base}/setup?t={self.token}", ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
            setup.js("S.installed = %s; S.dryRun = false; step = 4; render(); post = async () => ({ok: true}); get = async path =>"
                     " path === '/api/setup/progress' ? {done: true, ok: true, lines: ['LaunchAgent: test.pr-watch',"
                     " 'manual checking: no check until you press Check now on the dashboard']} : Object.assign({}, S,"
                     " {installed: true}); install().then(() => 0)" % ("true" if installed else "false"))
            setup.click("#openDash")
            setup.wait("location.pathname === '/' && document.querySelectorAll('.card').length > 0")
            with self.subTest(installed=installed):
                if installed:
                    self.assertTrue(setup.js("new Promise(done => setTimeout(() => done($('tour').hidden), 600))"))
                else:
                    setup.wait("!document.getElementById('tour').hidden")
                    self.assertRegex(setup.js(self.TOUR_NOW)[1], r"^Main page · 1 of \d+$")
            self.assertEqual(setup.errors(), [])

    def dialog(self, page, title):
        """The open dialog once it has this title: its rows ("li"), the line under them, its buttons, the focus."""
        page.wait(f"document.getElementById('dialog').classList.contains('open') && document.getElementById('dlgTitle').textContent === {json.dumps(title)}")
        return page.js("[[...document.querySelectorAll('#dlgBody li')].map(li => li.textContent),"
                       " (document.querySelector('#dlgBody > p.meta') || {}).textContent || '',"
                       " [...document.querySelectorAll('#dlgFoot button')].map(b => b.textContent), document.activeElement.textContent]")

    def test_the_setup_page_chooses_your_team_in_the_repos_step(self):
        """No "Your team" step: step 2 has a "Your team (optional)" box. Use it ticks the preset's repos (tagged with
        its name, its evidence on hover) with their switches and fills its hours, interval and an empty Jira team; your
        own ticks stay; a second team adds on top; Undo goes back to before the last one; Install sends what was used."""
        ready = "typeof S !== 'undefined' && S && document.getElementById('stepper').children.length"
        stepper = "[...document.querySelectorAll('#stepper button')].map(b => b.textContent)"
        steps = ["1Check", "2You & repos", "3Options", "4Extras", "5Install"]
        toast = "document.querySelector('#toast.show') && document.getElementById('toastText').textContent.startsWith({}) && document.getElementById('toastText').textContent"
        line = "(document.getElementById('teamDone') || {}).textContent"
        pills = "[...document.querySelectorAll('.chosen .pill')].map(p => p.textContent)"
        plain = self.page(f"{self.base}/setup?t={self.token}", ready=ready)
        self.assertEqual(plain.js(stepper), steps)
        plain.js("step = 1; render()")
        self.assertIsNone(plain.js("document.getElementById('teamBox')"), "no presets: no box")
        self.assertEqual(plain.js("document.querySelector('#step .lead').textContent"), "Pick the repos whose PRs you review.")
        box = Sandbox(config=False, seed=False)           # a first setup, with gh logged in on a second host too
        self.addCleanup(box.close)
        box.presets()
        box.hosts(lambda hosts: hosts.update({"ghe.example.com": dict(hosts["github.com"], login="octo-ghe", extra_repos=[])}))
        box.readable_repo("corp/one", "ghe.example.com")
        with open(box.env["PR_WATCH_PRESETS"], "w") as out:   # a wrong presets file: the box says why
            out.write('{"host": "github.com", "presets": "none"}')
        url = "{}/setup?t={}".format(*box.start_server("--setup")[1:])
        page = self.page(url, box=box, ready=ready)
        self.assertEqual(page.js(stepper), steps)
        page.js("step = 1; render()")
        self.assertEqual(page.js("document.querySelector('#teamBox #teamsError').textContent"),
                         "Team presets not shown: presets.json: presets: a list")
        self.assertIsNone(page.js("document.getElementById('teamUse')"))
        box.presets()
        page.open(url)
        page.wait(ready)
        self.assertEqual(page.js(stepper), steps, "no Your team step")
        page.js("step = 1; render()")
        self.assertIsNone(page.js("document.getElementById('teamsError')"))
        self.assertEqual(page.js("document.querySelector('#step .lead').textContent"),
                         "Start from your team, or pick the repos whose PRs you review.")
        self.assertEqual(page.js("[document.querySelector('#teamBox > b').textContent, document.querySelector('#teamBox .hint').textContent]"),
                         ["Your team (optional)", "Ticks your team's repos below with their switches, and fills its hours and interval."
                          " You can still change every repo after."])
        self.assertTrue(page.js("document.getElementById('teamBox').compareDocumentPosition(document.getElementById('picker'))"
                                " & Node.DOCUMENT_POSITION_FOLLOWING"), "the box comes before the repo list")
        self.pick_box(page, "host", "ghe.example.com")
        page.js("const me = document.getElementById('me'); me.value = 'octo-ghe'; me.dispatchEvent(new Event('input'))")
        page.wait("!!document.querySelector('[data-pick=\"corp/one\"]')")
        self.assertEqual(page.js("dropdown.choices(document.getElementById('teamPick')).map(c => c.label)"),
                         ["Rockets: acme/api, acme/web, acme/jobs · on github.com", "Moons: acme/tools · on github.com"])
        page.click("#next")                               # no repo yet
        self.assertEqual(page.wait(toast.format("'Use'")), "Use your team, or choose at least one repo")
        self.pick_box(page, "teamPick", "1")
        page.js("{ const b = document.getElementById('teamUse'); b.click(); b.click() }")   # Moons, pressed twice: used once
        self.assertEqual(page.wait(line), "Moons applied: 1 repo ticked, GitHub host github.com.Undo")   # its host becomes yours
        self.assertEqual(page.js("teamUsed.length"), 1)
        self.assertEqual(page.wait("!!document.querySelector('[data-pick=\"acme/api\"]') && document.querySelector('.chosen .pill.green')"
                                   " && [document.getElementById('host').value, document.getElementById('me').value,"
                                   " !!document.querySelector('[data-pick=\"corp/one\"]'), document.querySelector('.chosen').textContent,"
                                   " document.querySelector('.chosen .teamtag').title, document.getElementById('teamPick').value]"),
                         ["github.com", "octo-reviewer", False, "acme/toolsMoons✕", "PRs: 9 of 10 by @acme/moons", "1"])
        page.click("#teamUndo")                           # back: the host, your login there, no repo
        self.assertEqual(page.wait("!!document.querySelector('[data-pick=\"corp/one\"]') && !document.getElementById('teamDone')"
                                   " && [answers.host, answers.me, answers.repos.length, document.querySelectorAll('.teamtag').length]"),
                         ["ghe.example.com", "octo-ghe", 0, 0])
        page.click("#teamUse")
        page.wait("!!document.querySelector('[data-pick=\"acme/api\"]') && answers.repos.length === 1")
        page.js("document.getElementById('addName').value = 'acme/mine'"); page.click("#addBtn")   # a tick of your own
        page.js("answers.jiraTeam = 'ACME-Mine'")          # a Jira team already set stays
        self.pick_box(page, "teamPick", "0")
        page.click("#teamUse")
        self.assertEqual(page.wait(f"{line} && {line}.startsWith('Rockets') && {line}"),
                         "Rockets applied on top of Moons: 3 repos ticked, working hours 09:00–17:00, checks PRs every 5 min.Undo")
        self.assertEqual(page.js(pills), ["acme/toolsMoons✕", "acme/mine✕", "acme/apiRockets✕", "acme/webRockets✕", "acme/jobsRockets✕"])
        self.assertEqual(page.js("[document.querySelector('[data-pick=\"acme/api\"]').checked,"
                                 " document.querySelector('[data-pick=\"acme/api\"]').parentElement.querySelector('.teamtag').title]"),
                         [True, "CODEOWNERS: * @acme/rockets"])
        self.assertEqual(page.js("buildConfig().repos.map(r => [r.name, 'blocker' in r, r.auto_review !== false])"),
                         [["tools", False, True], ["mine", False, True], ["api", False, True], ["web", False, False], ["jobs", False, True]],
                         "each repo keeps its own switch; a preset's blocker is ignored")
        self.assertEqual(page.js("(c => [c.check_interval, c.working_hours, c.jira_team])(buildConfig())"),
                         [300, {"on": True, "from": "09:00", "to": "17:00"}, "ACME-Mine"])
        page.click("#teamUse")                            # again: nothing left to change, nothing stacked
        self.assertEqual(page.wait(toast.format("'Rockets'")), "Rockets: nothing to change, you watch its repos with these switches already")
        page.js("answers.notifications = false")           # changed after it: Undo keeps it
        page.click("#teamUndo")                           # Rockets goes; Moons and your own tick stay
        self.assertEqual(page.wait(f"{line} && {line}.startsWith('Moons') && {line}"), "Moons applied: 1 repo ticked, GitHub host github.com.Undo")
        self.assertEqual(page.js(pills), ["acme/toolsMoons✕", "acme/mine✕"])
        self.assertEqual(page.js("[answers.interval, answers.hoursFrom, answers.jiraTeam, answers.notifications]"), [60, "08:00", "ACME-Mine", False])
        page.js("answers.jiraTeam = ''")                  # an empty Jira team: the preset fills it
        page.click("#teamUse")
        self.assertEqual(page.wait(f"{line} && {line}.startsWith('Rockets') && {line}"),
                         "Rockets applied on top of Moons: 3 repos ticked, working hours 09:00–17:00, checks PRs every 5 min, Jira team ACME-Rockets.Undo")
        page.click('[data-drop="acme/jobs"]')             # unticked and ticked again by hand: yours, no tag
        page.js("document.getElementById('addName').value = 'acme/jobs'"); page.click("#addBtn")
        self.assertEqual(page.js(pills), ["acme/toolsMoons✕", "acme/mine✕", "acme/apiRockets✕", "acme/webRockets✕", "acme/jobs✕"])
        page.js("step = at(stepOptions); render()")
        self.assertEqual(page.js("[document.getElementById('interval').dataset.value, document.querySelector('#interval .tpick').textContent, document.getElementById('hoursFrom').value]"), ["300", "5 min", "09:00"])
        page.js("step = at(stepInstall); render()")
        self.assertEqual(page.js("document.querySelector('#step h2').textContent"), "5 · Install")
        self.assertIn("acme/tools, acme/mine, acme/api, acme/web, acme/jobs", page.js("document.querySelector('.summary').textContent"))
        self.assertFalse(os.path.exists(box.config), "nothing saved before Install")
        page.js("{ window.sent = null; const real = post; post = (path, body) => path === '/api/setup/install'"
                " ? (window.sent = body, Promise.resolve({ok: false, message: 'stopped by the test'})) : real(path, body) }")
        page.click("#installBtn")                         # what Install sends: what was applied
        self.assertEqual(page.wait("window.sent && (c => [c.repos.map(r => r.repo), c.check_interval, c.working_hours, c.jira_team,"
                                   " c.github_host])(window.sent.config)"),
                         [["acme/tools", "acme/mine", "acme/api", "acme/web", "acme/jobs"], 300, {"on": True, "from": "09:00", "to": "17:00"},
                          "ACME-Rockets", "github.com"])
        self.assertEqual(plain.errors() + page.errors(), [])

    def test_settings_apply_a_team_preset_after_its_changes_through_the_normal_save(self):
        plain = self.page()                               # no presets at all: only Team presets…, to make one
        plain.click("#gearBtn")
        plain.wait("cfgLoaded && !!document.getElementById('teamBox')")
        self.assertEqual(plain.js("loadTeams().then(() => [...document.querySelectorAll('#teamBox button')].map(b => b.textContent))"),
                         ["Team presets…"])
        box = Sandbox()                                   # its own server, with the test presets
        self.addCleanup(box.close)
        box.presets()
        box.edit_config(lambda config: config["repos"].append({"repo": "acme/tools", "name": "tools", "blocker": False}))
        with open(box.env["PR_WATCH_PRESETS"], "w") as out:   # a wrong presets file first: no Apply, and why
            out.write('{"host": "github.com", "presets": "none"}')
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        page.click("#gearBtn")
        self.assertEqual(page.wait("document.querySelector('#teamBox .err') && document.querySelector('#teamBox .err').textContent"),
                         "presets.json: presets: a list")
        self.assertIsNone(page.js("document.getElementById('teamBtn')"))
        box.presets()
        page.js("closeSettings()")
        page.click("#gearBtn")
        page.wait("!!document.getElementById('teamBtn')")
        page.js("document.getElementById('f_title').value = 'Team watch'")   # an edit not saved yet
        page.click("#teamBtn")
        self.dialog(page, "Apply a team preset")
        self.assertEqual(page.js("[...document.querySelectorAll('#dlgBody .team')].map(t => t.textContent)"),
                         ["Rockets3 repos: api, web, jobs · you watch 2Choose…", "Moons1 repo: tools · you watch them allChoose…"])
        page.click('#dlgBody [data-team="0"]')
        rows, stays, buttons, focused = self.dialog(page, "Apply Rockets?")
        self.assertEqual(rows, ["jobsacme/jobsCODEOWNERS: * @acme/rockets",
                                "webautomatic review on → off",
                                "Working hoursall day → 09:00–17:00", "Check PRs every1 min → 5 min",
                                "Jira teamnone → ACME-Rockets"])
        self.assertEqual((stays, buttons, focused),
                         ("Already watched, no change: api. Not in this preset, kept: tools.", ["Cancel", "Apply"], "Cancel"))
        self.assertEqual(page.js("document.querySelector('#dlgBody .warnbox').textContent"),
                         "Your other unsaved changes in Settings are saved too.")
        before, form = box.read("config.json"), page.js("JSON.stringify(readForm())")
        page.click("#dlgB0")                              # Cancel: nothing changes
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        self.assertEqual((page.js("JSON.stringify(readForm())"), box.read("config.json")), (form, before))
        page.click("#teamBtn")
        self.dialog(page, "Apply a team preset")
        page.click('#dlgBody [data-team="0"]')
        self.dialog(page, "Apply Rockets?")
        page.click("#dlgB1")                              # Apply: the Save of Settings (1 min to 5 min needs no reload)
        self.saved_and_closed(page)
        with open(box.config) as source:
            config = json.load(source)
        self.assertEqual(config["repos"], [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web", "auto_review": False},
                                           {"repo": "acme/tools", "name": "tools"}, {"repo": "acme/jobs", "name": "jobs"}],
                         "an old blocker key goes on Save")
        self.assertEqual((config["check_interval"], config["working_hours"], config["jira_team"], config["title"]),
                         (300, {"on": True, "from": "09:00", "to": "17:00"}, "ACME-Rockets", "Team watch"))
        self.assertEqual(plain.errors() + page.errors(), [])

    def test_the_team_presets_manager_makes_yours_and_only_hides_built_in_ones(self):
        """⚙ Settings → Team presets…: New from your config, Edit, Duplicate a built-in one, Delete one of yours,
        Delete (hide) a built-in one, Restore built-ins; an edit another tab saved first is not lost unasked. Yours
        come first in both choosers; the built-in file never changes."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.presets()
        box.hosts(lambda hosts: hosts.update({"ghe.example.com": dict(hosts["github.com"], login="octo-ghe", extra_repos=[])}))
        box.readable_repo("corp/one", "ghe.example.com")   # a repo you watch on another host keeps it in a preset
        box.edit_config(lambda config: config["repos"].append({"repo": "corp/one", "name": "one", "host": "ghe.example.com",
                                                               "blocker": False}))
        with open(box.env["PR_WATCH_PRESETS"], "rb") as source:
            built_in = source.read()
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        rows = ("[...document.querySelectorAll('#preBody .prelist .team')].map(t => t.querySelector('.pretitle').textContent"
                " + ' | ' + [...t.querySelectorAll('button')].map(b => b.textContent).join(' '))")
        listed = "!document.getElementById('p_title') && !!document.querySelector('#preBody .prelist')"
        toast = "document.getElementById('toastText').textContent === {}"

        def saved():
            with open(os.path.join(box.state, "presets.json")) as source:
                return json.load(source)
        page.click("#gearBtn")
        page.wait("!!document.getElementById('presetsBtn') && !!document.getElementById('teamBtn')")
        self.section(page, "repos")
        page.js("document.getElementById('presetsBtn').focus()")   # as from the keyboard: Close gives the focus back
        page.click("#presetsBtn")
        page.wait(f"document.getElementById('presetsPanel').classList.contains('open') && {listed}")
        self.assertEqual(page.js(rows), ["Rocketsbuilt-in | Duplicate Delete", "Moonsbuilt-in | Duplicate Delete"])
        self.assertEqual(page.js("[document.getElementById('preRestore').disabled, document.activeElement.id]"), [True, "preTitle"])
        page.click("#preFromConfig")                      # the repos you watch with their switches, your hours and interval
        page.wait("!!document.getElementById('p_title')")
        self.assertEqual(page.js("readPreset()"), {"title": "", "host": "github.com", "jira_team": "",
                                                   "hours": {"from": "00:00", "to": "00:00"}, "check_interval": "60", "repos": [
            {"repo": "acme/api", "name": "api", "host": "", "auto_review": True, "evidence": ""},
            {"repo": "acme/web", "name": "web", "host": "", "auto_review": True, "evidence": ""},
            {"repo": "corp/one", "name": "one", "host": "ghe.example.com", "auto_review": True, "evidence": ""}]})
        page.click("#preSave")                            # no title: said under it, as Settings does, and nothing saved
        self.assertEqual(page.wait("document.querySelector('#preBody .field.bad .err') && [document.querySelector("
                                   "'#preBody .field.bad .err').textContent, document.activeElement.id]"), ["no title", "p_title"])
        self.assertFalse(os.path.exists(os.path.join(box.state, "presets.json")))
        page.js("document.getElementById('p_title').value = 'Suns'")
        page.click("#preSave")
        page.wait(toast.format("'Saved Suns'") + f" && {listed}")
        self.assertEqual(page.js(rows), ["Suns | Edit Duplicate Delete", "Rocketsbuilt-in | Duplicate Delete",
                                         "Moonsbuilt-in | Duplicate Delete"])
        page.click('[data-pre-edit="0"]')                 # Edit: an evidence line and the interval
        page.wait("document.getElementById('p_title') && document.getElementById('p_title').value === 'Suns'")
        page.js("document.querySelector('#preRows [data-r=\"evidence\"]').value = 'CODEOWNERS: * @acme/suns';"
                "")
        self.choose(page, "p_check_interval", 300)
        chosen = "(f => [f.dataset.value, f.querySelector('.tpick').value])(document.getElementById('p_check_interval'))"
        self.assertEqual(page.js(chosen), ["300", "300"])
        self.choose(page, "p_check_interval", "")         # no default here: Not set is none chosen (yours stays)
        self.assertEqual(page.js(chosen), ["", ""])
        self.choose(page, "p_check_interval", 300)
        for escape in (False, True):                      # Cancel, then Escape: not saved yet, it asks first; Settings stays
            if escape:
                page.key("Escape", 27)
            else:
                page.click("#preCancel")
            self.assertEqual(self.dialog(page, "Save changes?")[2:], [["Keep editing", "Discard", "Save"], "Keep editing"])
            self.assertEqual(page.js("document.getElementById('dlgSub').textContent"), "This preset is not saved.")
            page.click("#dlgB0")
            page.wait("!document.getElementById('dialog').classList.contains('open')")
            self.assertEqual(page.js("['presetsPanel', 'settings'].map(id => document.getElementById(id).classList.contains('open'))"),
                             [True, True])
        page.js("document.getElementById('p_title').value = ''")   # Save from the question: a problem keeps the editor, at the field
        page.click("#preCancel")
        self.dialog(page, "Save changes?")
        page.click("#dlgB2")
        page.wait("document.activeElement.id === 'p_title' && !!document.querySelector('#preBody .field.bad')")
        self.assertEqual(saved()["presets"][0]["check_interval"], 60, "nothing saved")
        page.js("document.getElementById('p_title').value = 'Suns'")
        page.key("Escape", 27)                            # then it saves, and the panel closes
        self.dialog(page, "Save changes?")
        page.click("#dlgB2")
        page.wait("!document.getElementById('presetsPanel').classList.contains('open')")
        self.assertTrue(page.js("document.getElementById('settings').classList.contains('open')"))
        page.click("#presetsBtn")
        page.wait(f"document.getElementById('presetsPanel').classList.contains('open') && {listed}")
        self.assertEqual([(p["title"], p["check_interval"], p["repos"][0]["evidence"], p["repos"][2]["host"])
                          for p in saved()["presets"]], [("Suns", 300, "CODEOWNERS: * @acme/suns", "ghe.example.com")])
        page.click('[data-pre-edit="0"]')                 # another tab saves Suns while it is open here
        page.wait("document.getElementById('p_title') && document.getElementById('p_title').value === 'Suns'")
        self.assertTrue(page.js("post('/api/presets/save', {title: 'Suns', preset: Object.assign({}, teams.presets[0],"
                                " {check_interval: 600})}).then(d => d.ok)"))
        page.js("document.getElementById('p_jira_team').value = 'ACME-Suns'")
        page.click("#preSave")
        self.assertEqual(self.dialog(page, "Suns changed in another tab")[2:],
                         [["Keep editing", "Discard mine", "Save mine over it"], "Keep editing"])
        self.assertEqual(saved()["presets"][0]["check_interval"], 600, "not saved over unasked")
        page.click("#dlgB2")
        page.wait(toast.format("'Saved Suns'") + f" && {listed}")
        self.assertEqual([(p["jira_team"], p["check_interval"]) for p in saved()["presets"]], [("ACME-Suns", 300)])
        page.click('[data-pre-dup="1"]')                  # Duplicate a built-in one: yours, with its repos and evidence
        page.wait("document.getElementById('p_title') && document.getElementById('p_title').value === 'Rockets copy'")
        self.assertEqual(page.js("(p => [p.hours, p.check_interval, p.repos.map(r => r.evidence)])(readPreset())"),
                         [{"from": "09:00", "to": "17:00"}, "300", ["CODEOWNERS: * @acme/rockets",
                          "Jira: 12 of 12 tickets in its PRs are Team = ACME-Rockets", "CODEOWNERS: * @acme/rockets"]])
        page.click("#preSave")
        page.wait(toast.format("'Saved Rockets copy'") + f" && {listed}")
        self.assertEqual(page.js(rows)[:2], ["Suns | Edit Duplicate Delete", "Rockets copy | Edit Duplicate Delete"])
        page.click('[data-pre-del="1"]')                  # Delete one of yours
        self.assertEqual(self.dialog(page, "Delete Rockets copy?")[2:], [["Cancel", "Delete"], "Cancel"])
        page.click("#dlgB1")
        page.wait(toast.format("'Deleted Rockets copy'"))
        page.click('[data-pre-del="2"]')                  # Delete a built-in one: only hidden here
        self.assertEqual(self.dialog(page, "Hide Moons?")[2:], [["Cancel", "Hide"], "Cancel"])
        page.click("#dlgB1")
        page.wait(toast.format("'Hid Moons: Restore built-ins brings it back'"))
        self.assertEqual(page.js(rows), ["Suns | Edit Duplicate Delete", "Rocketsbuilt-in | Duplicate Delete"])
        self.assertEqual(page.js("[document.getElementById('preRestore').textContent, document.getElementById('preRestore').disabled,"
                                 " document.querySelector('#preBody > p.meta').textContent.endsWith('Hidden: Moons.')]"),
                         ["Restore built-ins (1)", False, True])
        self.assertEqual(saved()["hidden"], ["Moons"])
        page.click("#preClose")                           # back in Settings: the chooser has yours first, not the hidden one
        page.wait("!document.getElementById('presetsPanel').classList.contains('open') && document.activeElement.id === 'presetsBtn'")
        page.click("#teamBtn")
        self.dialog(page, "Apply a team preset")
        self.assertEqual(page.js("[...document.querySelectorAll('#dlgBody .team')].map(t => t.textContent)"),
                         ["Suns3 repos: api, web, one · you watch them allChoose…",
                          "Rockets3 repos: api, web, jobs · you watch 2Choose…"])
        page.click("#dlgB0")
        page.wait("!document.getElementById('dialog').classList.contains('open')")
        page.click("#presetsBtn")
        page.wait(listed)
        page.click("#preRestore")
        page.wait(toast.format("'Back: Moons'"))
        self.assertEqual(page.js(rows), ["Suns | Edit Duplicate Delete", "Rocketsbuilt-in | Duplicate Delete",
                                         "Moonsbuilt-in | Duplicate Delete"])
        setup = self.page(f"{base}/setup?t={token}", box=box,
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = at(stepRepos); render()")
        self.assertEqual(setup.js("dropdown.choices(document.getElementById('teamPick')).map(c => c.label.split(':')[0])"),
                         ["Suns", "Rockets", "Moons"])
        with open(box.env["PR_WATCH_PRESETS"], "rb") as source:
            self.assertEqual(source.read(), built_in, "the built-in file never changes")
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_themes_auto_follows_macos_and_the_choice_is_kept(self):
        page = self.page()
        bg = "getComputedStyle(document.body).backgroundColor"
        self.assertEqual(page.js("themeChoice()"), "auto", "Plain · Auto: the default")
        page.dark(False)                                  # macOS's switch reaches the page at its next frame
        page.wait("document.documentElement.dataset.theme === 'light'")
        self.assertEqual(page.js(bg), "rgb(238, 240, 243)")
        page.dark(True)
        page.wait("document.documentElement.dataset.theme === 'dark'")
        self.assertEqual(page.js(bg), "rgb(15, 17, 21)")
        page.click("#themeBtn")                           # the header menu: one row per family
        self.assertEqual(page.js("[...document.querySelectorAll('#themeMenu .tm-tx b')].map(e => e.textContent)"),
                         ["Plain", "GitHub", "Spring", "Ocean Breeze", "Cosmic", "Steampunk"])
        picked = "[document.getElementById('themeMenu').hidden, document.documentElement.dataset.theme," \
                 " [...document.querySelectorAll('#themeMenu [aria-checked=true]')].map(b => b.dataset.themePick)," \
                 " document.activeElement.dataset.themePick]"
        page.click('#themeMenu [data-theme-pick="cosmic"]')   # the menu stays open, the picked theme keeps the focus
        self.assertEqual(page.js(picked), [False, "cosmic", ["cosmic"], "cosmic"])
        self.assertEqual(page.js(bg), "rgb(18, 20, 40)")
        self.assertIn("radial-gradient", page.js("getComputedStyle(document.body).backgroundImage"), "the starfield")
        page.key("ArrowUp", 38)                           # the keys too: Enter and Space pick, the menu stays
        page.key("Enter", 13)
        self.assertEqual(page.js(picked), [False, "ocean", ["ocean"], "ocean"])
        page.key("ArrowDown", 40)
        page.key(" ", 32)
        self.assertEqual(page.js(picked), [False, "cosmic", ["cosmic"], "cosmic"])
        page.key("Escape", 27)                            # Escape closes it and gives the focus back to the button
        self.assertTrue(page.js("document.getElementById('themeMenu').hidden"))
        self.assertEqual(page.js("document.activeElement.id"), "themeBtn")
        page.click("#gearBtn")                            # the same choice in Settings: the family's tile, its mode
        page.wait("document.querySelector('#themeRadios input[name=themefamily][value=\"cosmic\"]').checked")
        page.click('#themeRadios input[name=themefamily][value="plain"]')   # Cosmic's Dark carries over
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "dark")
        page.click('#themeRadios input[name=thememode][value="light"]')
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "light")
        self.assertEqual(page.js("document.querySelector('#themeMenu [aria-checked=\"true\"]').dataset.themePick"), "light")
        page.dark(True)
        self.assertEqual(page.js(bg), "rgb(238, 240, 243)", "Light stays light on a dark Mac")
        self.assertEqual(self.box.wait_for(lambda: self.ui().get("theme") == "light", timeout=10), True, "kept by pr-watch")
        page.open(self.url)
        page.wait("document.querySelectorAll('.card').length > 0")
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "light")
        page.open(self.url + "&theme=dark")               # a link can show another theme without keeping it
        page.wait("document.querySelectorAll('.card').length > 0")
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "dark")
        self.assertEqual(page.js("localStorage.getItem('prwatch.theme')"), "light")
        self.assertEqual(self.ui(), {"theme": "light"})
        self.assertEqual(page.errors(), [])

    def test_the_theme_menu_has_a_row_per_family_with_its_modes_and_the_arrows_cross_them(self):
        page = self.page(f"{self.url}&theme=dark")
        page.click("#themeBtn")                           # a row per family, named; only the modes it has
        self.assertEqual(page.js("[...document.getElementById('themeMenu').children].map(g => [g.getAttribute('role'),"
                                 " document.getElementById(g.getAttribute('aria-labelledby')).textContent,"
                                 " [...g.querySelectorAll('[role=menuitemradio]')].map(b => b.textContent)])"),
                         [["group", "Plain", ["Light", "Dark", "Auto"]], ["group", "GitHub", ["Light", "Dark", "Auto"]],
                          ["group", "Spring", ["Light", "Dark", "Auto"]], ["group", "Ocean Breeze", ["Light"]],
                          ["group", "Cosmic", ["Dark"]], ["group", "Steampunk", ["Dark"]]])
        self.assertEqual(page.js("[...document.querySelectorAll('#themeMenu button, #themeMenu a[href], #themeMenu input,"
                                 " #themeMenu [tabindex]')].map(e => e.dataset.themePick)"),
                         ["light", "dark", "auto", "githublight", "githubdark", "githubauto", "spring", "springnight",
                          "springauto", "ocean", "cosmic", "steampunk"], "only the modes can take the focus")
        self.assertEqual(page.js("document.activeElement.dataset.themePick"), "dark", "the current theme has the focus")
        self.assertEqual(page.js("[[...document.querySelectorAll('#themeMenu [aria-checked=true]')].map(b => b.dataset.themePick),"
                                 " [...document.querySelectorAll('#themeMenu .tm-row.on b')].map(b => b.textContent)]"),
                         [["dark"], ["Plain"]])
        self.assertEqual(page.js("['springnight', 'springauto', 'githubauto'].map(id => {"   # its word is its name
                                 " const b = document.querySelector(`#themeMenu [data-theme-pick=\"${id}\"]`);"
                                 " return [b.textContent, b.hasAttribute('aria-label'), b.title]; })"),
                         [["Dark", False, "Spring Night"],
                          ["Auto", False, "Auto: Spring by day, Spring Night by night, as macOS"],
                          ["Auto", False, "Auto: GitHub Light by day, GitHub Dark by night, as macOS"]])
        moves = []
        for name, code in (("ArrowDown", 40), ("ArrowDown", 40), ("ArrowDown", 40), ("ArrowDown", 40), ("ArrowRight", 39),
                           ("ArrowRight", 39), ("ArrowLeft", 37), ("ArrowDown", 40), ("ArrowUp", 38), ("Home", 36),
                           ("End", 35)):
            page.key(name, code)
            moves.append(page.js("document.activeElement.dataset.themePick"))
        self.assertEqual(moves, ["githubdark", "springnight", "ocean", "cosmic", "steampunk", "light", "steampunk", "dark",
                                 "steampunk", "light", "steampunk"],
                         "down keeps the mode where the row has it, else its first; round the ends")
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "dark", "moving picks nothing")
        page.key("Escape", 27)
        page.click("#gearBtn")                            # Settings: one row of family tiles, one Mode under them
        page.wait("cfgLoaded && document.querySelector('#themeRadios input[name=themefamily][value=\"plain\"]').checked")
        tiles = "[[...document.querySelectorAll('#themeRadios .tt-tile')].map(t => t.textContent.trim()), new Set([...document" \
                ".querySelectorAll('#themeRadios .tt-tile')].map(t => t.getBoundingClientRect().top)).size]"
        self.assertEqual(page.js(tiles), [["Plain", "GitHub", "Spring", "Ocean Breeze", "Cosmic", "Steampunk"], 1])
        mode = "[[...document.querySelectorAll('#themeRadios input[name=thememode]')].map(i => [i.value, i.checked, i.disabled])," \
               " document.getElementById('themeModeNote').textContent]"
        self.assertEqual(page.js(mode), [[["light", False, False], ["dark", True, False], ["auto", False, False]], ""])
        page.click('#themeRadios input[name=themefamily][value="cosmic"]')   # a family of one mode: the others greyed, why
        self.assertEqual(page.js(mode), [[["light", False, True], ["dark", True, False], ["auto", False, True]],
                                         "Cosmic is dark only"])
        self.assertEqual(page.js("document.querySelector('#themeRadios input[value=light]').parentElement.title"),
                         "Cosmic is dark only")
        page.click('#themeRadios input[name=themefamily][value="spring"]')   # Dark carries over: Spring Night
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "springnight")
        page.click('#themeRadios input[name=thememode][value="auto"]')
        self.assertEqual(page.js(mode), [[["light", False, False], ["dark", False, False], ["auto", True, False]],
                                         "Auto: Spring by day, Spring Night by night, as macOS"])
        self.assertEqual(page.js("[themeChoice(), document.querySelector('#themeMenu [aria-checked=true]').dataset.themePick]"),
                         ["springauto", "springauto"])
        page.js("document.querySelector('#themeRadios input[name=themefamily][value=\"spring\"]').focus()")
        page.key("ArrowRight", 39)                        # the arrows go over the tiles: Ocean Breeze has no Auto, so Light
        page.wait("document.documentElement.dataset.theme === 'ocean'")
        self.assertEqual(page.js("[document.activeElement.value, themeChoice()]"), ["ocean", "ocean"])
        self.assertEqual(page.errors(), [])

    def test_each_family_auto_follows_macos(self):
        """A family with Light and Dark has Auto: its Light by day, its Dark by night, as macOS switches; the page's
        colours follow without a reload."""
        page = self.page()
        bg = "getComputedStyle(document.body).backgroundColor"
        token = "getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()"
        found = themes()
        for auto, (light, dark) in AUTOS.items():
            with self.subTest(theme=auto):
                page.dark(False)
                page.js(f"pickTheme({auto!r}); 0")
                page.wait(f"document.documentElement.dataset.theme === {light!r}")
                self.assertEqual(page.js(token), found[light]["--bg"])
                page.dark(True)                           # macOS's switch reaches the page at its next frame
                page.wait(f"document.documentElement.dataset.theme === {dark!r}")
                self.assertEqual(page.js(f"[{token}, themeChoice()]"), [found[dark]["--bg"], auto])
                self.assertNotEqual(page.js(bg), "rgba(0, 0, 0, 0)")
        page.dark(False)
        page.js("pickTheme('springnight'); 0")            # not an Auto: it stays as it is
        page.dark(True)
        page.dark(False)
        page.js("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")   # both switches seen
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "springnight")
        self.assertEqual(page.errors(), [])

    def test_a_theme_kept_before_the_families_still_loads(self):
        """ui.json keeps "auto" and the old ids as they are: each shows, and both pickers light it."""
        for theme in OLD_THEMES:
            with self.subTest(theme=theme):
                with open(os.path.join(self.box.state, "ui.json"), "w") as out:
                    json.dump({"theme": theme}, out)
                page = self.page()
                self.assertEqual(page.js("[themeChoice(), document.documentElement.dataset.theme === themeShown(themeChoice()),"
                                         " document.querySelector('#themeMenu [aria-checked=true]').dataset.themePick,"
                                         " document.querySelector('#themeRadios input[name=themefamily]:checked').value]"),
                                 [theme, True, theme, page.js(f"themeFamilyOf({theme!r}).id")])
                self.assertEqual(page.errors(), [])
                page.close()

    def test_the_theme_menu_fits_a_phone(self):
        """At 390 px the menu takes the header's width under it: inside the window, nothing scrolls sideways, and the
        modes of every row are in view."""
        page = self.page()
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 844, "deviceScaleFactor": 1, "mobile": True})
        page.click("#themeBtn")
        page.wait("!document.getElementById('themeMenu').hidden")
        inside = page.js("(r => [r.left >= 0, r.right <= innerWidth, document.documentElement.scrollWidth <= innerWidth,"
                         " [...document.querySelectorAll('#themeMenu [role=menuitemradio]')].every(b => { const m = b"
                         ".getBoundingClientRect(); return m.left >= r.left && m.right <= r.right; })])"
                         "(document.getElementById('themeMenu').getBoundingClientRect())")
        self.assertEqual(inside, [True, True, True, True])
        self.assertEqual(page.errors(), [])

    def test_no_theme_tile_name_is_cut_at_600_px(self):
        page = self.page()
        page.call("Emulation.setDeviceMetricsOverride", {"width": 600, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.click("#gearBtn")
        page.wait("cfgLoaded && document.querySelectorAll('#themeRadios .tt-tile').length === 6")
        page.js("showSection('general', true); 0")
        names = page.js("[...document.querySelectorAll('#themeRadios .tt-name')].map(n => { const t = n.closest('.tt-tile')"
                        ".getBoundingClientRect(), r = n.getBoundingClientRect(), line = parseFloat(getComputedStyle(n).lineHeight);"
                        " return [n.textContent, n.scrollWidth <= n.clientWidth + 1, r.left >= t.left && r.right <= t.right,"
                        " Math.round(r.height / line) <= n.textContent.split(' ').length]; })")
        self.assertEqual(names, [[name, True, True, True] for name in
                                 ("Plain", "GitHub", "Spring", "Ocean Breeze", "Cosmic", "Steampunk")],
                         "inside its tile, never wider, a line break only between words")
        self.assertEqual(page.errors(), [])

    def band_is_readable(self, page):
        """On Ocean Breeze's blue band: every text with no fill of its own passes 4.5 on each colour of the band, and
        every focus ring in the header (Tab from the top) 3 on what it sits on: the band, or a pill's fill. Returns
        the names of both, so the test can say which were seen."""
        stops = band()
        texts = page.js("[...document.querySelectorAll('header *')].filter(e => !e.closest('.menu') && e.getClientRects().length"
                        " && [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim())"
                        " && (a => { for (; a.tagName !== 'HEADER'; a = a.parentElement) { const s = getComputedStyle(a);"
                        " if (s.backgroundColor !== 'rgba(0, 0, 0, 0)' || s.backgroundImage !== 'none') return false; }"
                        " return true; })(e)).map(e => [e.id || e.className || e.tagName, getComputedStyle(e).color])")
        for name, colour in texts:
            for stop in stops:
                with self.subTest(text=name, on=stop):
                    self.assertGreaterEqual(contrast(hexed(colour), stop), 4.5, colour)
        rings = []
        for _ in range(20):                               # nothing has the focus yet: Tab goes through the header first
            page.key("Tab", 9)
            ring = page.js("(e => { if (!e.closest('header')) return null; let a = e.parentElement;"
                           " while (a.tagName !== 'HEADER' && getComputedStyle(a).backgroundColor === 'rgba(0, 0, 0, 0)') a = a.parentElement;"
                           " const s = getComputedStyle(e); return [e.id || e.textContent, s.outlineStyle, s.outlineColor,"
                           " a.tagName === 'HEADER' ? null : getComputedStyle(a).backgroundColor]; })(document.activeElement)")
            if ring is None:
                break
            rings.append(ring)
        for name, style, colour, under in rings:
            for background in [hexed(under)] if under else stops:
                with self.subTest(ring=name, on=background):
                    self.assertEqual(style, "solid")
                    self.assertGreaterEqual(contrast(hexed(colour), background), 3, colour)
        page.js("document.activeElement.blur()")
        return {name for name, _ in texts}, {name for name, *_ in rings}

    def band_reaches_the_window_edges(self, page):
        """Ocean Breeze's band starts at the window's top and runs out to both sides: the header sits at the top, and
        the screen's two top corners show the band's colour on that side, not the page's."""
        self.assertEqual(page.js("scrollY + document.querySelector('header').getBoundingClientRect().top"), 0)
        stops, width = band(), page.js("innerWidth")
        for x, stop in ((2, stops[0]), (width - 3, stops[-1])):
            with self.subTest(corner=x, band=stop):
                seen = pixel(page, x, 2)
                self.assertLessEqual(max(abs(a - b) for a, b in zip(rgb(seen), rgb(stop))), 16, seen)

    def test_ocean_stays_light_on_a_dark_mac_with_a_blue_header(self):
        page = self.page(f"{self.url}&theme=ocean")
        page.dark(True)
        style = "(s => [s.backgroundColor, s.color])(getComputedStyle(document.querySelector({})))"
        self.assertEqual(page.js("getComputedStyle(document.body).backgroundColor"), "rgb(238, 246, 251)")
        self.assertIn("linear-gradient", page.js("getComputedStyle(document.body).backgroundImage"), "sky to sea foam")
        self.assertIn("linear-gradient", page.js("getComputedStyle(document.querySelector('header')).borderImageSource"))
        self.band_reaches_the_window_edges(page)
        self.assertEqual(page.js("getComputedStyle(document.getElementById('title')).color"), "rgb(255, 255, 255)")
        page.js("(() => { const plain = renderVersion; renderVersion = function () {"   # Update and "auto-update on" show
                " state.update = Object.assign({}, state.update, {version: 'v1.4.2', release: 'v1.4.2',"
                " localShort: 'abc1234', localDate: new Date().toISOString(), newVersion: 'v1.5.0', behind: 3,"
                " autoUpdate: true}); plain(); }; renderVersion(); })()")
        page.js("(() => { const plain = needsYouUi.draw; needsYouUi.draw = (el, props) => plain(el, Object.assign({},"   # Needs you shows
                " props, {prs: [{repo: 'api', number: 199, calls: [{key: 'call:f2'}]}]})); renderHeader(); })()")
        texts, rings = self.band_is_readable(page)
        self.assertLessEqual({"title", "owner"}, texts)   # the version is a pill and a dot (checked on its own below)
        self.assertLessEqual({"runBtn", "everyBtn", "updBtn", "versionBtn", "coffeeBtn", "themeBtn", "bellBtn", "gearBtn",
                              "Needs you · 1"}, rings)
        card = "document.querySelector('.card')"   # a row on its band (look A): the band's white, navy text
        self.assertEqual(page.js(f"[{self.SURFACE}({card}), getComputedStyle({card}).color]"),
                         ["rgb(255, 255, 255)", "rgb(11, 37, 64)"])
        page.click("#themeBtn")                           # the menu inside the band stays a white panel, navy text
        self.assertEqual(page.js(style.format("'#themeMenu'"))[0], "rgb(255, 255, 255)")
        self.assertEqual(page.js(style.format("'#themeMenu b'"))[1], "rgb(11, 37, 64)")
        self.assertTrue(page.js("document.documentElement.scrollWidth <= document.documentElement.clientWidth"),
                        "the band adds no sideways scroll")
        page.click('#themeMenu [data-theme-pick="light"]')
        title = ("(probe => { probe.style.color = 'var(--title)'; document.body.append(probe); const want = getComputedStyle(probe).color;"
                 " probe.remove(); return [getComputedStyle($('title')).color === want, want]; })(document.createElement('i'))")
        self.assertEqual(page.js(title)[0], True, "the title in Light's own title colour, no longer the band's white")
        for theme in ("auto",) + tuple(t for t in THEMES if t != "ocean"):   # no band in the other themes
            page.js(f"applyTheme('{theme}')")
            with self.subTest(theme=theme):
                self.assertEqual(page.js("getComputedStyle(document.querySelector('header')).borderImageSource"), "none")
        owner = self.page(f"{self.url}&theme=ocean")      # the owner line as a link: its ring on the band, white too
        owner.dark(True)
        owner.js("(() => { const plain = bgLine.line; bgLine.line = (bg, v) => plain(Object.assign({}, bg, {active: true,"
                 " failing: {why: 'not logged in', since: new Date().toISOString()}}), v); renderHeader(); })()")
        self.assertIn("Background reviews not starting", self.band_is_readable(owner)[1])
        setup = self.page(f"{self.base}/setup?t={self.token}&theme=ocean",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        self.assertIn("linear-gradient", setup.js("getComputedStyle(document.querySelector('header')).borderImageSource"))
        self.band_reaches_the_window_edges(setup)
        self.assertEqual(setup.js("getComputedStyle(document.querySelector('header h1')).color"), "rgb(255, 255, 255)")
        self.assertEqual(self.band_is_readable(setup), ({"H1"}, {"cancel"}))
        self.assertEqual(page.errors() + owner.errors() + setup.errors(), [])

    def whites(self, page):
        """What is brighter than Steampunk's text (#e6ecef, its lightest colour) on the page: the text colour or
        the fill of every visible element (a switch's own input is see-through: skipped), and the knob of every
        switch, a color-mix() too ("color(srgb 0.9 0.9 0.9)", its channels 0 to 1). Returns "<element> <what> <colour>" lines."""
        return page.js("(limit => { const lum = c => { const p = (c.match(/[\\d.]+/g) || []).map(Number)"
                       ".map((v, i) => c.startsWith('color(srgb') && i < 3 ? v * 255 : v);"
                       " if (p.length < 3 || p[3] === 0) return 0;"
                       " const ch = v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;"
                       " return 0.2126 * ch(p[0]) + 0.7152 * ch(p[1]) + 0.0722 * ch(p[2]); }; const out = [];"
                       " for (const e of document.querySelectorAll('body, body *')) {"
                       " const s = getComputedStyle(e); if (!e.getClientRects().length || s.visibility === 'hidden'"
                       " || s.opacity === '0') continue;"
                       " const knob = e.classList.contains('track') && getComputedStyle(e, '::after').backgroundColor;"
                       " for (const [what, c] of [['color', s.color], ['fill', s.backgroundColor], ['knob', knob]])"
                       " if (c && lum(c) > limit) out.push(`${e.id || e.className || e.tagName} ${what} ${c}`); }"
                       f" return out; }})({luminance(themes()['steampunk']['--text']) + 1e-6})")

    def test_steampunk_keeps_its_colours_on_any_mac_with_no_white(self):
        page = self.page(f"{self.url}&theme=steampunk")
        for dark in (False, True):                        # neither Light nor Auto's dark takes over
            page.dark(dark)
            self.assertEqual(page.js("getComputedStyle(document.body).backgroundColor"), "rgb(30, 35, 38)", dark)
        self.assertIn("radial-gradient", page.js("getComputedStyle(document.body).backgroundImage"), "the brass glow")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('header')).borderImageSource"), "none", "no band")
        self.assertIn("linear-gradient", page.js("getComputedStyle(document.querySelector('header'), '::after').backgroundImage"),
                      "the trim under the header")
        self.assertEqual(page.js("getComputedStyle(document.getElementById('title')).color"), "rgb(230, 236, 239)")
        room = "(h => [h.getBoundingClientRect().top, h.offsetHeight, h.nextElementSibling.getBoundingClientRect().top])" \
               "(document.querySelector('header'))"
        trimmed = page.js(room)
        page.js("applyTheme('dark')")
        self.assertEqual(page.js(room), trimmed, "the trim takes no room: the page does not move")
        page.js("applyTheme('steampunk')")
        self.assertEqual(self.whites(page), [], "the dashboard")
        page.click("#themeBtn")
        self.assertEqual(self.whites(page), [], "the theme menu")
        page.key("Escape", 27)
        page.click("#gearBtn")
        page.wait("cfgLoaded && document.querySelector('#themeRadios input[value=\"steampunk\"]').checked")
        self.assertEqual(self.whites(page), [], "Settings")
        page.click("#cfgClose")
        page.click("#powerBtn")                           # "Shut down PR Watch?" asks first
        page.wait("document.getElementById('dialog').classList.contains('open')")
        self.assertEqual(self.whites(page), [], "a dialog")
        setup = self.page(f"{self.base}/setup?t={self.token}&theme=steampunk",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.dark(False)
        self.assertEqual(setup.js("document.documentElement.dataset.theme"), "steampunk")
        for step in range(5):                             # every step of the setup page
            setup.js(f"step = {step}; render()")
            with self.subTest(setup_step=step):
                self.assertEqual(self.whites(setup), [])
        self.assertEqual(page.errors() + setup.errors(), [])

    def errors_page(self, url_extra="", ready="document.querySelectorAll('.card').length > 0", env=None):
        """Its own sandbox and server, with four errors in errors.log, minutes apart: the updates one acknowledged, the
        watcher's "api watch" twice. Returns (page, sandbox)."""
        box = Sandbox()
        self.addCleanup(box.close)
        now = datetime.now(timezone.utc)
        for source, severity, message, hint, link, minutes_ago in (
                ("updates", "warning", "Update check failed: no network", None, None, 10),
                ("reference repos", "error", "architecture: fetch failed: no answer in 60 s",
                 "Check the folder, then Fetch now.", None, 7),
                ("watcher", "critical", "web block failed: gh is logged in as other-user, not octo-reviewer",
                 "Set Your login in ⚙ Settings.", None, 5),
                ("watcher", "warning", "api watch failed: error connecting to api.github.com", "Nothing to do.",
                 "https://www.githubstatus.com", 6),
                ("watcher", "warning", "api watch failed: error connecting to api.github.com", "Nothing to do.",
                 "https://www.githubstatus.com", 1)):
            prwatch.report(source, severity, message, detail="gh: error connecting", fix_hint=hint, link=link,
                           state_dir=box.state, at=(now - timedelta(minutes=minutes_ago)).strftime("%Y-%m-%dT%H:%M:%SZ"))
        prwatch.acknowledge(box.state, {next(r["id"] for r in prwatch.read_errors(box.state) if r["source"] == "updates")})
        proc, base, token = box.start_server(env=env(box) if env else None)
        return self.page(f"{base}/?t={token}{url_extra}", box=box, ready=ready), box

    ROWS = ("[...document.querySelectorAll('#errList > .eitem')].map(e => [e.querySelector('.pill').textContent,"
            " e.querySelector('.tag').textContent, e.querySelector('.emsg').textContent])")

    # our list (ui/dropdown/) while open: its rows' words, the lit row's, whether it is open; a box's edges and width;
    # a text laid out in the list's own font, in it and unseen: how wide the list must be to show it whole
    DD_TEXT = "(c => c.label + (c.line ? ' · ' + c.line : ''))"      # a model list's option: its label and its line
    DD_SHOWN = "[...document.querySelectorAll('#ddList [role=option]')].map(o => o.textContent)"
    DD_LIT = "(l => l ? l.textContent : null)(document.querySelector('#ddList [role=option].at'))"
    DD_OPENED = "!!document.getElementById('ddList')"
    DD_RECT = "(el => (r => [r.left, r.top, r.right, r.bottom, r.width].map(Math.round))(el.getBoundingClientRect()))"
    DD_LAID = ("(text => { const s = document.createElement('span'), list = document.getElementById('ddList');"
               " s.style.cssText = 'position: absolute; visibility: hidden; white-space: pre'; s.textContent = text;"
               " list.append(s); const w = s.getBoundingClientRect().width; s.remove(); return w; })")

    def opens(self, page, name):
        """A click on a box of ours: our list at the box, every choice in it, the one in force lit, its widest choice
        whole; the box keeps the focus. Its choices' words and lines."""
        page.js(f"$('{name}').click(); 0")
        labels = page.js(f"dropdown.choices($('{name}')).map(c => c.label)")
        texts = page.js(f"dropdown.choices($('{name}')).map({self.DD_TEXT})")
        self.assertEqual(page.js(self.DD_SHOWN), texts, name)
        self.assertEqual(page.js(self.DD_LIT), page.js(f"({self.DD_TEXT})(dropdown.chosen($('{name}')))"), f"{name}: the one in force lit")
        listed, at = page.js(f"[{self.DD_RECT}($('ddList')), {self.DD_RECT}($('{name}'))]")
        widest = max(page.js(f"{self.DD_LAID}({json.dumps(label)})") for label in texts)
        self.assertGreaterEqual(listed[4] + 1, widest + 16, f"{name}: its widest choice shows whole")
        self.assertTrue(listed[1] >= at[3] or listed[3] <= at[1], f"{name}: under its box, or over it")
        self.assertEqual(page.js(f"[$('{name}').getAttribute('role'), $('{name}').getAttribute('aria-expanded'),"
                                 f" document.activeElement === $('{name}')]"), ["combobox", "true", True], name)
        return labels

    def test_the_pages_lists_are_ours_as_wide_as_their_widest_choice(self):
        """The maintainer, 2026-10-09: "how about we create a plugin or component whatever for the dropdown ... this way we
        have more control and don't rely on macos", then "one dropdown of our own replaces all 11". The Errors sheet's,
        the Logs' and Activity's filters and Settings' lists (a field's, Model per review's) are boxes of ours
        (ui/dropdown/): a click opens our list at the box, every choice in it, the one in force lit, as wide as its widest
        choice; ↓ and Enter pick, the box shows the pick and the page follows; typing narrows the list; Esc closes the
        list, not the sheet."""
        page, box = self.errors_page("#errors", ready="errorsOpen() && document.querySelectorAll('#errList .eitem').length > 0")
        shown, lit, opened = self.DD_SHOWN, self.DD_LIT, self.DD_OPENED

        self.assertEqual(self.opens(page, "errSeverity"), ["All", "Critical", "Error", "Warning", "Info"])
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        self.assertEqual(page.js(f"[$('errSeverity').value, $('errSeverity').textContent, {opened}]"), ["critical", "Critical", False],
                         "↓ Enter pick; the box shows the pick")
        self.assertEqual(page.js(self.ROWS), [["Critical", "watcher", "web block failed: gh is logged in as other-user, not octo-reviewer"]],
                         "the sheet follows")
        self.assertEqual(self.opens(page, "errSource"), ["All", "reference repos", "updates", "watcher"])
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[{opened}, errorsOpen(), $('errSource').value]"), [False, True, ""],
                         "Esc closes the list, not the sheet, and picks nothing")
        for letter in "up":                                 # typing opens it, narrowed, the first match lit
            page.key(letter, ord(letter.upper()))
        self.assertEqual(page.js(f"[{shown}, {lit}]"), [["updates"], "updates"])
        page.key("Enter", 13)
        self.assertEqual(page.js("[$('errSource').value, $('errSource').textContent]"), ["updates", "updates"])
        page.js("closeErrors(); logSheet.open('errors'); 0")
        page.wait("logSheet.shown() && logSheet.tab() === 'errors'")
        for name, tab in (("errorsSeverity", "errors"), ("errorsSource", "errors"), ("eventsRepo", "events"),
                          ("actKind", "activity"), ("actRepo", "activity")):
            page.js(f"logSheet.open('{tab}'); 0")
            page.wait(f"logSheet.tab() === '{tab}' && ('{tab}' !== 'activity' || !!activityTab.data())")
            self.assertEqual(self.opens(page, name)[0], "All", name)
            page.key("Escape", 27)
            self.assertEqual(page.js(f"[{opened}, logSheet.shown()]"), [False, True], f"{name}: Esc closes the list, not the Logs")
        page.js("logSheet.close(); 0")
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!$('f_review_level') && !!$('f_auto_review_models_full_model')")
        for name in ("f_review_level", "f_auto_review_models_full_model", "f_auto_review_models_full_effort"):
            self.section(page, name)
            labels = self.opens(page, name)
            page.key("Escape", 27)
            self.assertTrue(page.js("$('settings').classList.contains('open')"), f"{name}: Esc closes the list, not Settings")
        page.key("ArrowDown", 40)                            # the keyboard opens it too; the pick goes into the form
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        picked = page.js("$('f_auto_review_models_full_effort').value")
        self.assertEqual(page.js("$('f_auto_review_models_full_effort').textContent"),
                         labels[[c["value"] for c in page.js("dropdown.choices($('f_auto_review_models_full_effort'))")].index(picked)])
        self.assertEqual(page.js("getKey(readForm(), 'auto_review.models.full.effort')"), picked)
        self.assertEqual(page.js("document.querySelectorAll('select, datalist, [list]').length"), 0, "none of the system's lists")
        self.assertEqual(page.errors(), [])

    def test_the_time_fields_and_the_setup_pages_lists_are_ours(self):
        """The item's last part (the maintainer, 2026-10-09: "one dropdown of our own replaces all 11"): a time field's
        presets and its unit, and the setup page's GitHub host and team are boxes of ours (ui/dropdown/), the setup page
        loading the component. A click opens our list, the one in force lit, as wide as its widest choice; Other is in a
        time field's list only while it is in force; the keys pick and the seconds follow; Esc closes the list, not Settings or the setup; no list of
        the system's is left on either page."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.presets()
        box.hosts(lambda hosts: hosts.update({"ghe.example.com": dict(hosts["github.com"], login="octo-ghe", extra_repos=[])}))
        box.edit_config(lambda c: c.update(check_interval=90))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box)
        lit, opened = self.DD_LIT, self.DD_OPENED
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!$('f_check_interval')")
        self.section(page, "f_check_interval")
        self.assertEqual([self.opens(page, "f_check_interval_p"), page.js(lit)],
                         [["Manual", "1 min", "5 min", "15 min", "30 min", "1 h", "Other"], "Other"], "90 s: Other, in force and lit")
        page.key("ArrowUp", 38)
        page.key("Enter", 13)
        self.assertEqual(page.js(f"[{opened}, $('f_check_interval').dataset.value, $('f_check_interval_p').textContent,"
                                 " $('f_check_interval_n').value, $('cfgSave').hidden]"), [False, "3600", "1 h", "", False],
                         "↑ Enter pick a preset: its seconds, the number emptied, a change to save")
        self.assertEqual([self.opens(page, "f_check_interval_p"), page.js(lit)], [["Manual", "1 min", "5 min", "15 min", "30 min", "1 h"], "1 h"],
                         "a preset in force: no Other")
        page.key("Escape", 27)
        self.assertEqual(page.js(f"[{opened}, $('settings').classList.contains('open')]"), [False, True], "Esc closes the list, not Settings")
        self.assertEqual([self.opens(page, "f_check_interval_u"), page.js(lit)], [["min", "h"], "min"])
        page.key("ArrowDown", 40)
        page.key("Enter", 13)
        self.assertEqual(page.js("[$('f_check_interval').dataset.value, $('f_check_interval_u').textContent]"), ["3600", "h"],
                         "a unit with no number: the preset stays")
        self.type_in(page, "f_check_interval_n", "2")
        self.assertEqual(page.js("[$('f_check_interval').dataset.value, $('f_check_interval_p').textContent, getKey(readForm(), 'check_interval')]"),
                         ["7200", "Other", 7200], "then a number: 2 h, no preset")
        self.assertEqual(page.js("document.querySelectorAll('select, datalist, [list]').length"), 0)

        setup = self.page(f"{base}/setup?t={token}", box=box,
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = at(stepRepos); render()")
        self.assertEqual(setup.js("[getComputedStyle($('host')).paddingRight, getComputedStyle($('host'), '::after').content,"
                                  " Math.round($('host').getBoundingClientRect().width) === Math.round($('me').getBoundingClientRect().width)]"),
                         ["26px", '""', True], "the setup page loads the component: its chevron, as wide as the login field")
        hosts = self.opens(setup, "host")
        self.assertEqual([hosts[-1], sorted(hosts[:-1]), setup.js(lit)], ["Other…", ["ghe.example.com", "github.com"], "github.com"],
                         "the hosts gh knows, then Other…; the one in force lit")
        setup.key("Escape", 27)
        self.assertEqual(setup.js(f"[{opened}, left, !!$('host')]"), [False, False, True], "Esc closes the list, not the setup")
        self.pick_box(setup, "host", "ghe.example.com")
        self.assertEqual(setup.wait("answers.host === 'ghe.example.com' && [$('host').textContent, $('host').value]"),
                         ["ghe.example.com", "ghe.example.com"], "a pick sets the host; the page draws it again")
        setup.js("window.prompt = () => 'git.example.org'; 0")
        self.pick_box(setup, "host", "__other")
        self.assertEqual(setup.wait("answers.host === 'git.example.org' && $('host').textContent"), "git.example.org", "Other…: a host of your own")
        self.assertEqual([row.split(":")[0] for row in self.opens(setup, "teamPick")] + [setup.js(lit).split(":")[0]], ["Rockets", "Moons", "Rockets"])
        setup.key("ArrowDown", 40)
        setup.key("Enter", 13)
        self.assertEqual(setup.js("[window.teamChoice, $('teamPick').textContent.split(':')[0]]"), [1, "Moons"])
        setup.js("step = at(stepOptions); render()")
        self.opens(setup, "interval_p")
        self.assertEqual(setup.js(lit), "Other", "90 s")
        setup.key("ArrowUp", 38)
        setup.key("Enter", 13)
        self.assertEqual(setup.js("[buildConfig().check_interval, $('interval_p').textContent]"), [3600, "1 h"])
        self.assertEqual(setup.js("document.querySelectorAll('select, datalist, [list]').length"), 0)
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_the_errors_panel_lists_filters_acknowledges_and_copies(self):
        page, box = self.errors_page()
        button = "[$('errorsBtn').textContent, $('errorsBtn').querySelector('.badge') && $('errorsBtn').querySelector('.badge')" \
                 ".className, $('errorsBtn').getAttribute('aria-label')]"
        self.assertEqual(page.js(button), ["Errors3", "badge err", "Errors: 3 open"], "red: the worst is critical")
        rows, right = self.rows_at(page, 1240)
        self.assertEqual(len(rows["controls"]), 1, "the control bar keeps to one line")
        self.assertEqual(list(rows["links"][0])[-1], "errorsBtn", "the Errors button, with its count, ends the links' line")
        page.js("$('errorsBtn').focus()")
        page.key("Enter", 13)
        page.wait("errorsOpen() && document.querySelectorAll('#errList .eitem').length")
        self.assertEqual(page.js(self.ROWS), [
            ["Warning", "watcher", "api watch failed: error connecting to api.github.com"],
            ["Critical", "watcher", "web block failed: gh is logged in as other-user, not octo-reviewer"],
            ["Error", "reference repos", "architecture: fetch failed: no answer in 60 s"]], "newest first, open ones")
        first, record = "document.querySelector('#errList .eitem')", page.js("errorsData.errors[0]")
        self.assertEqual(page.js(f"{first}.querySelector('.etimes').textContent"),
                         f"2 times · first {prwatch.when(record['firstSeen'])} · last {prwatch.when(record['lastSeen'])}",
                         "each time as every page says it")
        self.assertEqual(page.js(f"[{first}.querySelector('.efix').textContent, {first}.querySelector('.eacts a').href]"),
                         ["Fix: Nothing to do.", "https://www.githubstatus.com/"])
        self.assertEqual(page.js("$('errPath').textContent"), os.path.join(box.state, "errors.log"))

        def choose(select, value):
            page.js(f"$('{select}').value = '{value}'; $('{select}').dispatchEvent(new Event('change'))")
            return [row[2].split(":")[0] for row in page.js(self.ROWS)]
        self.assertEqual(page.js("dropdown.choices($('errSource')).map(o => o.label)"),
                         ["All", "reference repos", "updates", "watcher"])
        self.assertEqual(choose("errSeverity", "critical"), ["web block failed"])
        self.assertEqual(choose("errSeverity", "info"), [])
        self.assertEqual(page.js("$('errList').textContent.trim()"), "Nothing matches these filters.")
        choose("errSeverity", "")
        self.assertEqual(choose("errSource", "watcher"), ["api watch failed", "web block failed"])
        choose("errSource", "")
        self.assertEqual(page.js("$('errResolved').open + ' ' + $('errResolved').querySelector('summary').textContent"),
                         "false Resolved (1)", "the acknowledged one folds under the open ones")
        page.click("#errResolved > summary")                # opened: greyed, with when
        self.assertEqual(page.js("[...document.querySelectorAll('#errResolved .eitem .emsg')].map(e => e.textContent)"),
                         ["Update check failed: no network"])
        record = page.js("errorsData.errors.find(r => r.acknowledged)")
        self.assertEqual(page.js("document.querySelector('#errResolved .eitem.acked .etimes').textContent"),
                         f"once · {prwatch.when(record['lastSeen'])} · acknowledged {prwatch.when(record['acknowledgedAt'])}")
        self.assertFalse(page.js("!!document.querySelector('#errList .eitem.acked [data-err-ack]')"))
        page.click("#errResolved > summary")
        page.call("Browser.grantPermissions", {"permissions": ["clipboardReadWrite", "clipboardSanitizedWrite"],
                                               "origin": page.js("location.origin")}, browser=True)
        page.click("#errList [data-err-copy]")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && $('toastText').textContent"), "Copied the details")
        copied = page.js("navigator.clipboard.readText()")
        self.assertEqual(copied, page.js("errorsData.errors[0].text"))
        self.assertTrue(copied.startswith("[warning] watcher: api watch failed: error connecting to api.github.com\n2 times, "
                                          "first seen "), copied)
        self.assertIn("\nFix: Nothing to do.\nLink: https://www.githubstatus.com\nDetail:\ngh: error connecting", copied)
        page.js("document.querySelector('#errList [data-err-ack]').focus()")
        page.key("Enter", 13)                               # acknowledge one: its row goes, the badge counts down
        page.wait("$('errorsBtn').textContent === 'Errors2'")
        self.assertEqual([row[2].split(":")[0] for row in page.js(self.ROWS)], ["web block failed", "architecture"])
        self.assertEqual(page.js("document.activeElement.dataset.errAck"), page.js("errorsData.errors[1].id"),
                         "the keyboard moves on to the next one")
        self.assertTrue(next(r for r in prwatch.read_errors(box.state) if r["message"].startswith("api watch"))["acknowledged"])
        self.assertEqual(choose("errSource", "reference repos"), ["architecture"])
        self.assertEqual(page.js("$('errAckAll').textContent"), "Acknowledge shown")
        page.click("#errAckAll")                            # with a filter set: only the rows it shows
        page.wait("$('errorsBtn').textContent === 'Errors1'")
        self.assertFalse(next(r for r in prwatch.read_errors(box.state) if r["severity"] == "critical")["acknowledged"],
                         "the critical one the filter hid stays open")
        choose("errSource", "")
        self.assertEqual(page.js("$('errAckAll').textContent"), "Acknowledge all")
        page.click("#errAckAll")
        page.wait("$('errorsBtn').textContent === 'Errors'")
        self.assertEqual(page.js("$('errorsBtn').getAttribute('aria-label')"), "Errors")
        self.assertEqual(page.js("$('errList').querySelector('.errempty').textContent + ' · '"
                                 " + $('errResolved').querySelector('summary').textContent"), "No open errors. · Resolved (4)")
        self.assertTrue(page.js("$('errAckAll').disabled"))
        self.assertEqual(prwatch.errors_summary(box.state), {"open": 0, "worst": None})
        page.click("#errResolved > summary")
        page.click("#errResolved .eitem summary")
        [opened] = page.js("[...document.querySelectorAll('#errList details[open][data-err-details]')].map(d => d.dataset.errDetails)")
        prwatch.report("setup", "error", "Install failed: no output", state_dir=box.state)
        page.js("load()")                                   # what the page does at an event: the open panel follows
        page.wait("document.querySelectorAll('#errList .eitem').length === 5")
        self.assertEqual(page.js(self.ROWS)[0], ["Error", "setup", "Install failed: no output"])
        self.assertEqual(page.js("$('errorsBtn').textContent"), "Errors1")
        self.assertEqual(page.js("[...document.querySelectorAll('#errList details[open][data-err-details]')].map(d => d.dataset.errDetails)"),
                         [opened], "the Details that were open stay open")
        self.assertTrue(page.js("$('errResolved').open"), "and so does the Resolved fold")
        page.js("focusables($('errorsPanel')).pop().focus()")
        page.key("Tab", 9)
        self.assertTrue(page.js("$('errorsPanel').contains(document.activeElement) && $('page').inert"),
                        "Tab goes round inside the panel; the page behind takes no focus")
        page.key("Escape", 27)
        page.wait("!errorsOpen()")
        self.assertEqual(page.js("document.activeElement.id"), "errorsBtn", "the focus goes back")
        self.assertEqual(page.errors(), [])

    def test_the_errors_panel_is_readable_in_every_theme(self):
        """Each severity pill, message, time, fix, link and button in the panel, and the button's badge, stand out
        4.5:1 from what they sit on, in every theme; #errors opens the panel."""
        page, _ = self.errors_page("#errors", ready="document.querySelectorAll('#errList .eitem').length === 4")
        page.click("#errResolved > summary")
        page.wait("document.querySelectorAll('#healthList .hline b').length > 5")
        seen = ("[...document.querySelectorAll('#errList .pill, #errList .tag, #errList .emsg, #errList .etimes, #errList .efix,"
                " #errList .eacts a, #errList button, #errList summary, .errbar label, .errbar .ddbox, #errorsBtn,"
                " #errorsBtn .badge, .health h3, #healthAgain, #healthList b, #healthList .htext, #healthList .hfix')]"
                ".map(e => { let under = e;"
                " while (getComputedStyle(under).backgroundColor === 'rgba(0, 0, 0, 0)') under = under.parentElement;"
                " return [e.className || e.tagName, e.textContent.trim().slice(0, 30), getComputedStyle(e).color,"
                " getComputedStyle(under).backgroundColor]; })")
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            self.assertEqual(page.js("getComputedStyle(document.querySelector('#errorsPanel .sheet')).backgroundColor"),
                             page.js("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c ="
                                     " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))"))
            found = page.js(seen)
            self.assertGreater(len(found), 30)
            for name, text, colour, under in found:
                with self.subTest(theme=theme, element=name, text=text):
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        self.assertEqual(page.errors(), [])

    # ---------- the light themes: their own shades, an edge on each surface, no glow ----------

    LIGHT_THEMES = ("light", "githublight", "ocean", "spring")
    DARK_THEMES = ("dark", "githubdark", "springnight", "cosmic", "steampunk")
    # (name, markup, the element read inside it, its pseudo-element, whether it goes into #prs)
    PROBES = [
        ("switch on", '<label class="switch"><input type=checkbox checked><span class="track"></span></label>', ".track", "", False),
        ("switch off", '<label class="switch"><input type=checkbox><span class="track"></span></label>', ".track", "", False),
        ("knob on", '<label class="switch"><input type=checkbox checked><span class="track"></span></label>', ".track", "::after", False),
        ("knob off", '<label class="switch"><input type=checkbox><span class="track"></span></label>', ".track", "::after", False),
        ("dim switch", '<label class="switch dim"><input type=checkbox checked><span class="track"></span></label>', ".track", "", False),
        ("locked switch", '<div class="flowstep locked"><label class="switch"><input type=checkbox checked><span class="track">'
                          '</span></label></div>', ".track", "", False),
        ("flow line", '<i class="flowlink on"></i>', ".flowlink", "", False),
        ("running bar", '<div class="lockbox"><ol class="rail"><li class="stg now"><i class="bar"></i></li></ol></div>', ".bar", "", False),
        ("running mark", '<span class="m-run"><i class="mk" style="--c: var(--blue)"></i></span>', ".mk", "", False),
        ("running dot", '<span class="cidot run"></span>', ".cidot", "", False),
        ("active stage", '<div class="mstage active"><i class="mdot"></i></div>', ".mdot", "::after", False),
        ("band", '<div class="band"></div>', ".band", "", True),
        ("reviewing band", '<div class="band reviewing"></div>', ".band", "", True),
        ("my band", '<div class="band mine"></div>', ".band", "", True),
        ("merged list", '<div class="band mergedlist"></div>', ".band", "", True),
        ("merged list in my band", '<div class="band mine"><div class="band mergedlist"></div></div>', ".mergedlist", "", True),
        ("side section", '<div class="side"><section class="sec"></section></div>', ".sec", "", False),
        ("opened card", '<div class="card minecard open"></div>', ".card", "", False),
    ]
    SURFACES = ("band", "reviewing band", "my band", "merged list", "side section")
    # what each probe drew before the light themes got values of their own: the dark themes still draw it
    GLOW = "0 0 0 3px color-mix(in srgb, var(--blue) 24%, transparent), 0 0 18px var(--blue)"
    RING = "inset 0 0 0 1px color-mix(in srgb, var(--text) 8%, transparent)"
    WASH = "radial-gradient(640px 260px at 72% -60px, color-mix(in srgb, var(--blue) 17%, transparent), transparent 72%)"
    BEFORE = {
        "switch on": {"box-shadow": "0 0 10px color-mix(in srgb, var(--green) 35%, transparent)",
                      "background-image": "linear-gradient(135deg, color-mix(in srgb, var(--green) 78%, white), var(--green))"},
        "switch off": {"box-shadow": RING, "background-color": "color-mix(in srgb, var(--muted) 35%, var(--panel))"},
        "knob on": {"background-color": "var(--knob)"},
        "knob off": {"background-color": "var(--knob)"},
        "dim switch": {"box-shadow": RING},
        "locked switch": {"box-shadow": RING},
        "flow line": {"box-shadow": "0 0 8px color-mix(in srgb, var(--green) 50%, transparent)",
                      "background-image": "linear-gradient(90deg, color-mix(in srgb, var(--green) 70%, var(--panel)), var(--green))"},
        "running bar": {"box-shadow": GLOW},
        "running mark": {"box-shadow": "0 0 0 3px color-mix(in srgb, var(--c) 22%, transparent), 0 0 10px var(--c)"},
        "running dot": {"box-shadow": "0 0 6px var(--blue)"},
        "active stage": {"box-shadow": "0 0 0 2px color-mix(in srgb, var(--blue) 55%, transparent),"
                                       " 0 0 6px color-mix(in srgb, var(--blue) 35%, transparent)"},
        "reviewing band": {"box-shadow": "inset 0 0 0 1px transparent, 0 0 transparent", "background-image": WASH + ", none"},
        "opened card": {"box-shadow": "inset 0 0 0 1px color-mix(in srgb, var(--line) 60%, transparent)"},
    }

    def probes(self, page):
        """{name: {"box-shadow": ..., "background-image": ..., "background-color": ...}} of each probe, in the theme the page
        shows: the probe's markup put into the page, the part named read (its pseudo-element too)."""
        probes = json.dumps([[name, html, inner, pseudo, in_prs] for name, html, inner, pseudo, in_prs in self.PROBES])
        return page.js("(probes => { const out = {}; for (const [name, html, inner, pseudo, inPrs] of probes) {"
                       " const host = document.createElement('div'); host.innerHTML = html; const e = host.firstElementChild;"
                       " (inPrs ? document.getElementById('prs') : document.body).append(e);"
                       " const target = e.matches(inner) ? e : e.querySelector(inner), s = getComputedStyle(target, pseudo || null);"
                       " out[name] = {'box-shadow': s.boxShadow, 'background-image': s.backgroundImage,"
                       " 'background-color': s.backgroundColor}; e.remove(); } return out; })(" + probes + ")")

    @staticmethod
    def computed(page, css):
        """What a property reads as, `css` being "<property>: <value>" with the page's tokens in it, the way the page reports it."""
        prop, value = css
        return page.js(f"(e => {{ e.style.setProperty('--c', 'var(--blue)'); e.style.setProperty({json.dumps(prop)}, {json.dumps(value)});"
                       f" document.body.append(e); const v = getComputedStyle(e).getPropertyValue({json.dumps(prop)}); e.remove(); return v; }})"
                       "(document.createElement('i'))")

    @staticmethod
    def shade(page, name):
        """A token's colour as the page computes it, "#rrggbb" (a color-mix() included)."""
        return hexed(page.js(f"(e => {{ e.style.color = 'var({name})'; document.body.append(e); const c = getComputedStyle(e).color;"
                             " e.remove(); return c; })(document.createElement('i'))"))

    @staticmethod
    def shadows(css):
        """[(colour, [lengths], inset)] of a computed box-shadow: "rgb(0, 0, 0) 0px 0px 6px 0px inset" and so on."""
        return [(colour, [float(n) for n in re.findall(r"-?[\d.]+", lengths)], bool(inset))
                for colour, lengths, inset in re.findall(r"((?:rgba?|color)\([^)]*\))((?:\s+-?[\d.]+(?:px)?)+)(\s+inset)?", css)]

    def test_the_light_themes_meet_their_contrast_limits(self):
        """In Light, GitHub Light, Ocean Breeze and Spring: titles, text, muted, faint and blue read 4.5:1 on the surface and
        the opened card's well (muted and blue on the page too), the title darker than the text, the switch's knob 3:1 on
        its green, the off knob 3:1 on both, the edge at least 1.3:1 from the surface (item "The light themes get values of
        their own"; the numbers as the page computes them)."""
        page = self.page()
        for theme in self.LIGHT_THEMES:
            page.js(f"applyTheme('{theme}')")
            c = {name: self.shade(page, f"--{name}") for name in ("title", "text", "muted", "faint", "blue", "bg", "panel", "well",
                                                                  "knob", "knob-off", "track-on", "edge")}
            with self.subTest(theme=theme):
                for name in ("title", "text", "muted", "faint", "blue"):
                    for under in ("panel", "well"):
                        self.assertGreaterEqual(contrast(c[name], c[under]), 4.5, (name, under, c[name], c[under]))
                for name in ("muted", "blue"):
                    self.assertGreaterEqual(contrast(c[name], c["bg"]), 4.5, (name, "bg", c[name], c["bg"]))
                self.assertLess(luminance(c["title"]), luminance(c["text"]), "titles darker than the text")
                self.assertGreaterEqual(contrast(c["knob"], c["track-on"]), 3, "the knob on the green")
                for under in ("panel", "well"):
                    self.assertGreaterEqual(contrast(c["knob-off"], c[under]), 3, ("the off knob", under))
                self.assertGreaterEqual(contrast(c["edge"], c["panel"]), 1.3, "the edge")
        self.assertEqual(page.errors(), [])

    def test_the_light_themes_draw_no_glow(self):
        """In the four light themes no switch, flow line, running step, running dot or stage dot has a blurred shadow, each
        surface (bands, My PRs, Merged, side section, the opened card's well) draws a 1 px inset edge in the theme's --edge, a
        merged list inside My PRs none, the reviewing band no wash and a 3 px blue top edge."""
        page = self.page()
        for theme in self.LIGHT_THEMES:
            page.js(f"applyTheme('{theme}')")
            edge, blue = self.shade(page, "--edge"), self.shade(page, "--blue")
            found = self.probes(page)
            with self.subTest(theme=theme):
                for name, style in found.items():
                    for colour, lengths, inset in self.shadows(style["box-shadow"]):
                        self.assertEqual(lengths[2], 0, (name, "no blur", style["box-shadow"]))
                for name in self.SURFACES:
                    self.assertIn((edge, [0, 0, 0, 1], True), [(hexed(c), l, i) for c, l, i in self.shadows(found[name]["box-shadow"])],
                                  (name, "a 1 px edge", edge, found[name]["box-shadow"]))
                self.assertEqual(found["opened card"]["box-shadow"], found["band"]["box-shadow"], "the well has the edge too")
                self.assertEqual(found["merged list in my band"]["box-shadow"], "none", "inside My PRs: its band's edge")
                self.assertEqual(found["reviewing band"]["background-image"], "none, none", "no wash")
                self.assertIn((blue, [0, 3, 0, 0], True), [(hexed(c), l, i) for c, l, i in self.shadows(found["reviewing band"]["box-shadow"])],
                              "a 3 px blue top edge")
                self.assertEqual(found["flow line"]["background-image"], "none", "the lit flow line is one solid green")
        self.assertEqual(page.errors(), [])

    def test_the_dark_themes_look_as_before(self):
        """The five dark themes draw the glows, the wash and the shades they drew before the light themes got values of their
        own (each probe against the old rule), and --edge is see-through, so the surfaces gain nothing."""
        page = self.page()
        for theme in self.DARK_THEMES:
            page.js(f"applyTheme('{theme}')")
            found = self.probes(page)
            with self.subTest(theme=theme, part="edge"):
                self.assertEqual(page.js("(e => { e.style.color = 'var(--edge)'; document.body.append(e);"
                                         " const c = getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))"),
                                 "rgba(0, 0, 0, 0)")
                for name in self.SURFACES:
                    for colour, _, _ in self.shadows(found[name]["box-shadow"]):
                        self.assertEqual(colour, "rgba(0, 0, 0, 0)", (name, "no edge"))
            for name, props in self.BEFORE.items():
                for prop, value in props.items():
                    with self.subTest(theme=theme, probe=name, property=prop):
                        self.assertEqual(found[name][prop], self.computed(page, (prop, value)))
        self.assertEqual(page.errors(), [])

    @unittest.skipUnless(os.path.exists(os.path.join(REPO, "dev", "pictures", "contrast.js")), "the dev tools are not here")
    def test_no_text_under_its_limit_in_the_light_themes(self):
        """The dashboard with an opened My PRs card, Settings and the menu-bar panel show no text under 4.5:1 (3:1 for large)
        that is not disabled, in the four light themes (dev/pictures/contrast.js, as shoot.py --scan reads it). A step's
        words under the light that sweeps them are painted by their background: the scan cannot read those."""
        with open(os.path.join(REPO, "dev", "pictures", "contrast.js")) as source:
            scan = source.read()
        box = Sandbox()
        self.addCleanup(box.close)
        box.install()
        head = "1990000000000000000000000000000000000199"
        record = {"repo": "api", "pr": 199, "head": head, "reviewedAt": "2026-09-25T10:00:00Z", "summary": "",
                  "previousHead": "1" * 40, "fixed": [{"id": "f1", "file": "src/client.py", "line": 8, "problem": "No timeout."}],
                  "findings": [{"id": "f2", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.",
                                "fix": "for attempt in range(3):", "since": "earlier", "mark": "",
                                "link": f"https://github.com/acme/api/blob/{head}/src/retry.py#L42"},
                               {"id": "f3", "file": "tests/test_retry.py", "line": None, "problem": "No test for it.", "fix": "",
                                "since": "new", "mark": "not relevant", "link": "https://github.com/acme/api/pull/199"}]}
        os.makedirs(os.path.join(box.state, "self-review", "api"))
        with open(os.path.join(box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        mine = self.page(f"{base}/?t={token}#my-prs", box=box, ready="!!document.querySelector('.minecard.open')")
        settings = self.page(self.url + "#settings/automation", ready="!!document.querySelector('#settings .switch')")
        panel = self.panel()
        for theme in self.LIGHT_THEMES:
            for name, page in (("My PRs", mine), ("Settings", settings), ("the panel", panel)):
                page.js(f"applyTheme('{theme}')")
                hits = [h for h in page.js(scan) if not h["disabled"] and not h["color"].endswith("@0.00")]   # that: the sweep's words
                with self.subTest(theme=theme, page=name):
                    self.assertEqual(hits, [])

    def test_open_terminal_shows_the_session_in_the_page_and_close_leaves_it_running(self):
        """Open terminal on the card: xterm.js attached to the session (the fake tmux's attach), keys typed there reach
        it, Esc stays in it, Close detaches and the session goes on."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.background_on()
        started = (datetime.now(timezone.utc) - timedelta(minutes=3)).strftime("%Y-%m-%dT%H:%M:%SZ")
        os.makedirs(os.path.join(box.state, "background"))
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": {"session": "s-209", "limit": 30, "stay": 30, "startedAt": started,
                                            "name": "pr-watch-api-209", "repo": "api", "pr": 209}}, out)
        self.assertEqual(box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", "pr-watch-api-209", "-c", box.home,
                                  "sleep", "300"]).returncode, 0)
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-209') !== null")
        screen = "(document.querySelector('#termScreen .xterm-rows') || {}).textContent || ''"
        page.click("#pr-api-209 [data-cardmenu]")
        page.click("#pr-api-209 [data-term]")
        self.assertEqual(page.wait(f"({screen}).includes('attached to pr-watch-api-209') && "
                                   "document.getElementById('termTitle').textContent"), "api #209: its review session")
        self.assertIn("tmux -L pr-watch attach -t pr-watch-api-209", page.js("document.getElementById('termPath').textContent"))
        self.assertTrue(page.js("document.getElementById('termEnd').hidden"), "a pass that runs: Stop on its card, no End session")
        page.wait("document.activeElement && document.activeElement.classList.contains('xterm-helper-textarea')")
        page.call("Input.insertText", {"text": "yes"})
        page.key("Enter", 13)
        page.wait(f"({screen}).includes('got: yes')")
        page.key("Escape", 27)                            # the session's key: the panel stays
        self.assertTrue(page.js("termShown()"))
        page.js("window.dispatchEvent(new Event('resize'))")
        page.js("document.getElementById('termClose').focus()")
        page.key("Escape", 27)                            # outside the terminal it closes the panel, as Close does
        page.wait("!termShown() && document.getElementById('termScreen').textContent === ''")
        with open(os.path.join(box.home, ".fake-gh", "tmux", "attached")) as source:
            [pid] = [int(line) for line in source if line.strip()]
        self.assertTrue(box.wait_for(lambda: subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True,
                                                            text=True).stdout.strip()[:1] in ("", "Z"), timeout=10),
                        "its tmux client detached")
        self.assertEqual(box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=pr-watch-api-209"]).returncode, 0, "the session goes on")
        self.assertEqual(page.js("document.activeElement.dataset.cardmenu"), "api#209",
                         "the focus back on its button's ⋯: Open terminal is in its closed menu")
        self.assertEqual(page.errors(), [])

    def test_reopen_terminal_opens_a_closed_session_and_reopen_switches_to_a_newer_one(self):
        """A pass's window closed: its card says Reopen terminal (and Export); the terminal opens it with its memory
        and says the PR moved; once a newer pass runs, the bar says so and Reopen opens that one."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.background_on()
        started = (datetime.now(timezone.utc) - timedelta(hours=2)).strftime("%Y-%m-%dT%H:%M:%SZ")
        os.makedirs(os.path.join(box.state, "background"))
        with open(os.path.join(box.state, "background", "past.json"), "w") as out:
            json.dump({"api#209": [{"session": "s-old", "name": "pr-watch-api-209", "repo": "api", "pr": 209,
                                    "where": box.home, "head": "a" * 40, "startedAt": started,
                                    "passEndedAt": started}]}, out)
        with open(os.path.join(box.state, "background", "ended.json"), "w") as out:   # it ended with nothing to answer
            json.dump({"api#209": {"session": "s-old", "at": started}}, out)
        log = os.path.join(box.home, ".claude", "projects", "-x", "s-old.jsonl")
        os.makedirs(os.path.dirname(log))
        with open(log, "w") as out:
            out.write(json.dumps({"type": "user", "message": {"role": "user", "content": "Review PR 209"}}) + "\n")
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-209') !== null")
        self.assertEqual(page.js("[...document.querySelectorAll('#pr-api-209 .cbmenu button')].map(b => b.textContent)"),
                         ["Reopen terminal", "Export"], "the rare ones, in the title line's ⋯")
        self.assertEqual(page.js("document.querySelectorAll('#pr-api-209 .bgline button').length"), 0, "no button on the fact line")
        self.assertEqual(page.js("document.querySelector('#pr-api-209 .bgline .meta + .dot + .meta').textContent"),
                         "session ended: nothing to answer", "one muted line")
        screen = "(document.querySelector('#termScreen .xterm-rows') || {}).textContent || ''"
        page.click("#pr-api-209 [data-cardmenu]")
        page.click("#pr-api-209 [data-term]")
        self.assertEqual(page.wait(f"({screen}).includes('attached to review-api-209-2') && "
                                   "document.getElementById('termTitle').textContent"),
                         "api #209: its review session, reopened with its memory")
        self.assertEqual(page.js("document.getElementById('termNote').textContent"),
                         "Review of aaaaaaa · the PR is now at 2090000")
        self.assertTrue(page.js("document.getElementById('termNewer').hidden"))
        page.js("load()")                                 # the server now says the reopened session is open
        self.assertEqual(page.wait("!document.getElementById('termEnd').hidden && document.getElementById('termEnd').title"),
                         "The review is done; this ends its session early. Nothing changes on GitHub.", "a done review's session: End session in the terminal too")
        self.assertEqual(page.js("(b => [b.textContent, b.title])(document.querySelector('#pr-api-209 [data-bg]'))"),
                         ["End session", "The review is done; this ends its session early. Nothing changes on GitHub."], "the reopened session's card")
        self.assertNotIn("session ended", page.js("document.querySelector('#pr-api-209 .bgline').textContent"))
        with open(os.path.join(box.state, "background", "ended.json")) as kept:
            self.assertEqual(json.load(kept), {}, "reopened: once closed again, it does not say it ended so")
        now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": {"session": "s-new", "limit": 30, "stay": 30, "startedAt": now,
                                            "name": "pr-watch-api-209", "repo": "api", "pr": 209}}, out)
        self.assertEqual(box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", "pr-watch-api-209", "-c", box.home,
                                  "sleep", "300"]).returncode, 0)
        page.js("load()")
        page.wait("!document.getElementById('termNewer').hidden")
        self.assertTrue(page.js("document.getElementById('termEnd').hidden"), "it would end the newer session, not this one")
        page.click("#termReopen")
        self.assertEqual(page.wait(f"({screen}).includes('attached to pr-watch-api-209 ') && "
                                   "document.getElementById('termTitle').textContent"), "api #209: its review session")
        self.assertTrue(page.js("document.getElementById('termNewer').hidden"))
        self.assertTrue(page.js("document.getElementById('termEnd').hidden"), "its pass runs")
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:   # its pass ends: open for questions
            json.dump({"pr-watch-api-209": {"session": "s-new", "limit": 30, "stay": 30, "startedAt": now, "passEndedAt": now,
                                            "name": "pr-watch-api-209", "repo": "api", "pr": 209}}, out)
        page.js("load()")
        page.wait("!document.getElementById('termEnd').hidden")
        self.assertTrue(page.js("(id => { termNow.id = null; termNewer(); const hidden = $('termEnd').hidden;"
                                " termNow.id = id; termNewer(); return hidden; })(termNow.id)"),
                        "its stream ended: a later session of the PR is not the one shown")
        page.click("#termEnd")
        self.assertEqual(page.wait("!termShown() && document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "api #209: session closed", "the terminal closes and the session ends")
        self.assertEqual(json.loads(box.state_file("background/sessions.json")), {})
        self.assertEqual(page.errors(), [])

    def test_a_background_session_shows_on_its_card_with_stop_and_end_session(self):
        box = Sandbox()                                   # its own server: api #209 in its pass, web #77 open for questions
        self.addCleanup(box.close)
        box.background_on()
        os.remove(os.path.join(box.state, "watch-owner.json"))
        now = datetime.now(timezone.utc).replace(microsecond=0)
        at = lambda minutes: (now - timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")   # noqa: E731
        record = {"session": "b1b2b3b4-0000-4000-8000-000000000209", "limit": 30, "stay": 30, "startedAt": at(3)}
        os.makedirs(os.path.join(box.state, "background"))
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": dict(record, name="pr-watch-api-209", repo="api", pr=209),
                       "pr-watch-web-77": dict(record, name="pr-watch-web-77", repo="web", pr=77, session="s-77",
                                               passEndedAt=at(2))}, out)
        box.put_state("background/queue.json", [{"repo": "api", "pr": 215, "lines": 2, "why": "auto", "at": at(1)},
                                                {"repo": "web", "pr": 80, "lines": 52, "why": "hours", "at": at(1)}])
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-209') !== null")

        def line(number):
            return page.js(f"[...document.querySelectorAll('#pr-{number} .bgline > :not(.dot)')].map(e => [e.textContent, e.title])")

        def bar(number):
            return page.js(f"[...document.querySelectorAll('#pr-{number} .cardbar button')].map(e => [e.textContent, e.title])")
        self.assertEqual(page.js("document.getElementById('owner').textContent"), "Reviews run in the background")
        self.assertEqual(page.js("document.querySelector('#pr-api-209 .lockbox .what').textContent"), "Starting in the background")
        self.assertEqual(line("api-209"), [], "no claim yet: no \"by session\", no fact line")
        [stop, more, term] = bar("api-209")               # Stop in the bar; Open terminal in its ⋯
        self.assertEqual((stop[0], more[0], term[0]), ("Stop", "⋯", "Open terminal"))
        self.assertEqual(more[1], "More: Open terminal")
        self.assertTrue(term[1].startswith("Open the review's terminal: tmux pr-watch-api-209 (tmux -L pr-watch attach -t pr-watch-api-209 in a terminal opens it too)."), term)
        self.assertIn("it stops by itself at ", stop[1])
        claimed = ("(() => { state.repos.forEach(r => r.prs.forEach(p => { if (p.number === 209) p.claim = {session: '35fba710-0000-4000-8000-000000000001', at: new Date().toISOString()}; }));"
                   " render(); const b = document.querySelector('#pr-api-209 .lockbox');"
                   " return [b.querySelector('.bgline').textContent, [...b.querySelectorAll('.meta')].filter(m => m.textContent.startsWith('by session')).length]; })()")
        self.assertEqual(page.js(claimed), ["by session 35fba710", 1],
                         "the fact line names the session once; Open terminal and Stop are in the bar")
        recheck = ("(() => { state.repos.forEach(r => r.prs.forEach(p => { if (p.number === 77) { p.turn = 'reviewing'; p.liveLock = true;"
                   " p.claim = {session: '9a8b7c6d-0000-4000-8000-000000000002', at: new Date().toISOString()}; } })); render();"
                   " return [...document.querySelectorAll('#pr-web-77 .meta')].filter(m => m.textContent === 'by session 9a8b7c6d').length; })()")
        self.assertEqual(page.js(recheck), 1, "a recheck in the open window still says whose it is, once")
        self.assertEqual(page.js("(b => [b.textContent, b.dataset.bgAct])(document.querySelector('#pr-web-77 [data-bg]'))"),
                         ["Stop", "review-stop"], "a recheck runs: Stop, never End session (its claim and lock come off)")
        page.js("load()")                                  # back to the server's state
        page.wait("document.querySelector('#pr-web-77') && !document.querySelector('#pr-web-77 .lockbox')")
        closes = page.js(f"when('{(now + timedelta(minutes=28)).strftime('%Y-%m-%dT%H:%M:%SZ')}')")
        self.assertEqual([text for text, _ in line("web-77")], [f"review ended · open for questions until {closes}"],
                         "its pass saved no finished steps: it ended, not \"done\"")
        self.assertTrue(page.js("document.querySelector('#pr-web-77 .revline').textContent").startswith("Stopped early"),
                        "the card's one review line says the result (ui/reviewline/)")
        menu = page.js("[...document.querySelectorAll('#pr-web-77 .cbmenu button')].map(e => [e.textContent, e.title])")
        self.assertEqual([text for text, _ in menu], ["Open terminal", "End session"], "a done review: no Stop, both in ⋯")
        self.assertEqual(menu[1][1], "The review is done; this ends its session early. Nothing changes on GitHub.",
                         "End session, not Close: Close read like closing the PR")
        self.assertIn("tmux pr-watch-web-77", menu[0][1], "the session's name on Open terminal's hover")
        self.assertIn("review: next in the background", page.js("document.querySelector('#pr-api-215 .byline').textContent"))
        self.assertIn("review: at 00:00, in the background", page.js("document.querySelector('#pr-web-80 .byline').textContent"))
        owes = ("(() => { state.repos.forEach(r => r.prs.forEach(p => { if (p.number === 77) Object.assign(p.background, {owes: true, closesAt: null}); }));"
                " render(); return [...document.querySelectorAll('#pr-web-77 .bgline > :not(.dot)')].map(e => e.textContent); })()")
        self.assertEqual(page.js(owes), ["review ended · open until it answers your session"],
                         "it owes your session an answer: it stays past its time, so no time")
        path = os.path.join(box.state, "background", "sessions.json")
        with open(path) as source:
            sessions = json.load(source)
        sessions["pr-watch-api-209"]["asking"] = at(0)                      # no claim 3 min after its start
        with open(path, "w") as out:
            json.dump(sessions, out)
        page.js("load()")
        self.assertEqual(page.wait("document.querySelector('#pr-api-209 .lockbox.slow .what') && "
                                   "document.querySelector('#pr-api-209 .lockbox .what').textContent"),
                         "May be waiting for your answer")
        self.assertEqual(line("api-209")[0][0], "open the terminal to answer (tmux pr-watch-api-209)")

        page.click("#pr-api-209 [data-bg]")               # Stop asks first
        self.assertEqual(page.wait("document.getElementById('dialog').classList.contains('open') && "
                                   "document.getElementById('dlgTitle').textContent"), "Stop the review of api #209?")
        page.click("#dlgB0")                              # Cancel
        self.assertIn("pr-watch-api-209", box.state_file("background/sessions.json"))
        page.click("#pr-api-209 [data-bg]")
        page.wait("document.getElementById('dialog').classList.contains('open')")
        page.click("#dlgB1")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "api #209: review stopped")
        page.wait("!document.querySelector('#pr-api-209 .bgline')")
        page.click("#pr-web-77 [data-cardmenu]")
        page.click("#pr-web-77 [data-bg]")                # End session: no question
        self.assertEqual(page.wait("document.getElementById('toastText').textContent === 'web #77: session closed' && "
                                   "!document.querySelector('#pr-web-77 [data-bg]') && "
                                   "document.querySelector('#pr-web-77 .bgline').textContent.split('·').pop()"),
                         "Nothing to reopen: Claude Code no longer has its session", "closed: kept in past.json, no End session")
        self.assertEqual(json.loads(box.state_file("background/sessions.json")), {})

        os.makedirs(os.path.join(box.home, "code", "api", ".git"))   # Settings: the repo's folder and the time limit
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('f_auto_review_session_minutes')")
        self.assertEqual(page.js("['background', 'session_minutes', 'stay_open_minutes'].map(k => { const f = "
                                 "document.getElementById('f_auto_review_' + k); return f.type === 'checkbox' ? f.checked : f.value; })"),
                         [True, "30", "30"])
        self.type_in(page, "f_auto_review_session_minutes", "20")
        self.section(page, "repos")
        page.click("#repoRows .rmore")
        page.js("document.querySelector('#repoRows [data-r=\"folder\"]').focus(); document.querySelector('#repoRows [data-r=\"folder\"]').select()")
        page.call("Input.insertText", {"text": "~/code/api"})
        page.click("#cfgSave")
        self.saved_and_closed(page)
        with open(box.config) as source:
            saved = json.load(source)
        self.assertEqual((saved["auto_review"]["session_minutes"], saved["repos"][0]["folder"]), (20, "~/code/api"))
        self.assertNotIn("folder", saved["repos"][1])
        with open(os.path.join(box.state, "background", "failing.json"), "w") as out:   # e.g. Claude Code logged out
            json.dump({"": {"why": "Claude Code is not logged in (claude auth login)", "since": at(0)}}, out)
        page.js("load()")                                 # link and title read at once: an older answer may land late
        link, where, title = page.wait("(a => a && [a.textContent, new URL(a.href).pathname, "
                                       "document.getElementById('owner').title])(document.querySelector('#owner a'))")
        self.assertEqual((link, where), ("Background reviews not starting", "/setup"), "Setup's Check fixes a login")
        self.assertTrue(title.startswith("Claude Code is not logged in (claude auth login) (since "), title)
        # the maintainer, 2026-10-10: "that's a weird easteregg, clicking on background reviews not starting opens the
        # setup": Setup has nothing for tmux's "command too long", the Errors panel's Health row names it
        with open(os.path.join(box.state, "background", "failing.json"), "w") as out:
            json.dump({"": {"why": "tmux: command too long", "since": at(0)}}, out)
        page.js("load()")
        link, href, title = page.wait("(o => o.title.startsWith('tmux') && [o.querySelector('a').textContent, "
                                      "o.querySelector('a').getAttribute('href'), o.title])(document.getElementById('owner'))")
        self.assertEqual((link, href), ("Background reviews not starting", "#errors"), "no link to the setup")
        self.assertTrue(title.endswith("Errors says what to do"), title)
        page.click("#owner a")
        page.wait("document.getElementById('errorsPanel').classList.contains('open')")
        page.js("closeErrors(); 0")
        with open(os.path.join(box.state, "background", "failing.json"), "w") as out:   # one PR's own start fails
            json.dump({"api#220": {"why": "tmux: command too long", "since": at(0)}}, out)
        page.js("load()")
        text, title = page.wait("(o => !o.querySelector('a') && o.textContent.startsWith('Review ') "
                                "&& [o.textContent, o.title])(document.getElementById('owner'))")
        self.assertEqual(text, "Review can't start: api #220", "which PR waits, no link to the setup")
        self.assertTrue(title.startswith("api #220: tmux: command too long (since "), title)
        self.assertTrue(title.endswith("This PR waits and is tried again at each check; the others start"), title)
        self.assertEqual(page.errors(), [])

        box.stop(proc)                                    # a Mac without tmux: the header sends you to the setup
        proc, base, token = box.start_server(env={"PR_WATCH_TMUX": os.path.join(box.home, "no-tmux")})
        page = self.page(f"{base}/?t={token}", box=box)
        self.assertEqual(page.js("[document.querySelector('#owner a').textContent, "
                                 "new URL(document.querySelector('#owner a').href).pathname]"),
                         ["Background reviews need tmux", "/setup"])
        self.assertEqual(page.errors(), [])

    def test_the_reviewing_card_follows_the_pass_live(self):
        """The maintainer: "UI was out of date showing your turn, and not showing same steps in sync with github lock
        progress". A pass that starts is Reviewing now as the server's event stream says so; its step, detail, actions
        and what it waits for come from its status file, as the lock's do, and follow each change: only its card is
        drawn again, with no read of the whole page."""
        box = Sandbox()                                   # its own server: nothing runs when the page opens
        self.addCleanup(box.close)
        box.background_on()
        os.remove(os.path.join(box.state, "watch-owner.json"))
        proc, base, token = box.start_server()
        Sandbox.settled(base, token)                      # no read the server's own start announces meets the page
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-209') !== null")
        page.wait("state.background.active && !state.loading")
        # only the stream's events may load the page from here on (the safety read does nothing), until `held`;
        # asked counts the reads the page asks for, from the stream or from a read that came back older than a patch
        page.js("Object.assign(window, {loads: 0, loaded: 0, asked: 0, held: false});"
                " (real => { load = () => /readHeard/.test(new Error().stack) && !held ? (loads++, real().finally(() => loaded++)) : Promise.resolve(); })(load);"
                " (real => { readSoon = () => { asked++; real(); }; })(readSoon); 0")
        self.assertNotIn("reviewing", page.js("document.getElementById('pr-api-209').className"))
        name = "pr-watch-api-209"
        own = os.path.join(box.state, "background", name)
        os.makedirs(own)
        with open(os.path.join(own, "status"), "w") as out:
            out.write("3 reading the code, 9 of 19 files\n")
        with open(os.path.join(own, "status.steps.json"), "w") as out:
            json.dump({"log": None, "starts": {"3": 4}, "shown": {"step": 3, "actions": 15}}, out)
        at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({name: {"name": name, "repo": "api", "pr": 209, "session": "s-209", "limit": 30, "stay": 30,
                              "startedAt": at}}, out)
        box_text = "(b => b && [b.querySelector('.what').textContent, [...b.querySelectorAll('.meta')].map(e => e.textContent)," \
                   " (b.querySelector('.waiting') || {}).textContent || '', (b.querySelector('.bigstep') || {}).textContent || ''])" \
                   "(document.querySelector('#pr-api-209.reviewing .lockbox'))"
        # drawn by the read the pass's start asked for; no read left running, the page knows the pass: from here on
        # reads are held (one asked before is not drawn) and only the stream's patch can move the card
        what, meta, waiting, big = page.wait(f"(r => r && (held = true, asked = 0, r))(loads === loaded"
                                             f" && (state.background.running || []).includes('api#209') && {box_text})")
        self.assertEqual(what, "Reviewing · 3/6 Code")
        self.assertEqual(big, "Reading the code, 9 of 19 files", "the step written large over the stages' bar")
        self.assertIn("15 actions", meta)
        self.assertEqual(waiting, "")
        with open(os.path.join(own, "status"), "w") as out:   # the next step: no count until the lock has one
            out.write("4 looking for problems\nthe architecture check\n")
        what, meta, waiting, big = page.wait(f"(r => r && r[0] !== {json.dumps(what)} && r)({box_text})")
        self.assertEqual((what, waiting), ("Reviewing · 4/6 Find", "Waiting for: the architecture check"))
        self.assertEqual(page.js("asked"), 0, "the status file's event redraws the card, no read of the page")
        self.assertEqual(big, "Looking for problems")
        self.assertEqual(page.errors(), [])

    def test_a_read_asked_before_the_stream_moved_a_card_reads_again(self):
        """A read of the page asked before the stream moved a reviewing card's step, and drawn after it, would put the
        card back a step until its next change (the live card test's "never true" on a busy Mac): the page reads once
        more, and only once."""
        page = self.page()
        # every read waits for the test; again counts the ones the page asks for itself (readSoon), never the safety
        # read; done, the answers given. No event of the server's own, no read it had asked for
        page.js("Object.assign(window, {held: [], again: 0, done: 0}); listening.stop(); clearTimeout(rereading);"
                " (real => { fetch = (...args) => String(args[0]).startsWith('/api/status')"
                " ? (again += /readHeard/.test(new Error().stack), new Promise(go => held.push(() => go(real(...args).then(r => (done++, r))))))"
                " : real(...args); })(fetch); 0")
        reviewing = "allPrs().find(p => p.turn === 'reviewing')"
        self.assertTrue(page.js(f"!!{reviewing}"), "the fixtures have a card in review")
        page.js("load(); 0")
        page.wait("held.length >= 1")
        page.js(f"again = 0; (pr => HEARD.session({{running: (state.background || {{}}).running || [], cards: {{[pr.repo + '#' + pr.number]:"
                f" {{lock: Object.assign({{}}, pr.lock, {{step: (pr.lock.step || 1) % 6 + 1}}), reason: pr.reason}}}}}}))({reviewing}); 0")
        page.js("held.splice(0).forEach(go => go()); 0")
        page.wait("again >= 1 && held.length >= 1")
        page.js("held.splice(0).forEach(go => go()); 0")   # asked after the patch: drawn, and no read more
        page.wait("done >= 2")
        self.assertIsNone(Sandbox.within(lambda: page.js("again") > 1, 1), "once")
        self.assertEqual(page.errors(), [])

    def test_a_not_reviewed_card_has_review_now_that_runs_comments_only(self):
        """Item: "I want to be able to manually trigger a review" (ops #148 under Not reviewed, no button). The card
        stays under Not reviewed; the button says what it runs; a review running on it hides the button."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.background_on()
        box.edit_config(lambda c: c.update(groups={"frontend": ["mia"]}, rules=[{"author": "james", "review_level": "none"},
                                                                              {"group": "frontend", "review_level": "none"}]))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.querySelector('#prs .band.skipped') !== null")
        page.js("bandFold.set('skipped', false); render(); 0")
        for number in (209, 214):                          # five lines: each one opens as its card
            page.click(f"#prs .band.skipped #pr-api-{number} .caret")
        button = "#prs .band.skipped #pr-api-209 button[data-revnow]"
        self.assertEqual(page.js(f"(b => b && [b.textContent, b.title])(document.querySelector('{button}'))"),
                         ["Review now", "Comments only: no approval, no change request"])
        running = "#prs .band.skipped #pr-api-214"             # api #214 holds a live lock: it runs
        self.assertTrue(page.js(f"!!document.querySelector('{running}')"), "still under Not reviewed")
        self.assertFalse(page.js(f"!!document.querySelector('{running} [data-revnow]')"), "no button while it runs")
        self.assertFalse(page.js("!!document.querySelector('#pr-api-209 .byline .note')"), "no 'review: auto' on a rule's Not reviewed")
        self.assertEqual(page.errors(), [])

    def test_review_now_on_a_card_says_what_happens(self):
        """Seen live: a PR whose background pass was stopped had no way back from the dashboard but a new event.
        Review now is on every card no review runs on, also in Author's turn (web #77, #80, #81: nothing new since
        their passes): a full review; what stops it is said on the card."""
        box = Sandbox()                                   # its own server: api #215 and #209 wait, nothing runs
        self.addCleanup(box.close)
        box.background_on()
        box.edit_config(lambda c: c["auto_review"].update(max_lines=1))
        # 215's pass, once started, holds the one worker to the end: a pass that ended would free it, and a start step
        # would then start 209, whose notes this test reads
        proc, base, token = box.start_server(env={"FAKE_CLAUDE": "hang"})
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-215') !== null")
        buttons = "[...document.querySelectorAll('[data-revnow]')].map(b => b.closest('.card').id)"
        self.assertEqual(page.js(buttons), ["pr-api-209", "pr-api-215", "pr-web-80", "pr-web-77", "pr-web-81"],
                         "on every card no review runs on: Your turn, and Author's turn too (item: a full review)")
        self.assertIn("A full review of this PR", page.js("document.querySelector('#pr-web-77 [data-revnow]').title"))
        page.click("#pr-api-215 [data-revnow]")
        said = "api #215: no review: it has 2 lines, over automatic review's limit of 1 (⚙ Settings)"
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         said)
        refused = "(document.querySelector('#pr-api-215 .bgline.refused') || {}).textContent"
        note = "document.querySelector('#pr-api-215 .byline .note').textContent"
        self.assertEqual(page.wait(refused), said[10:], "the card says why, under its title")
        page.js("state.seen = true; load()")
        self.assertEqual(page.wait(f"!state.seen && {refused}"), said[10:], "a new status: nothing changed, it stays")
        box.edit_config(lambda c: c["auto_review"].update(max_lines=None))
        page.js("load()")
        self.assertEqual(page.wait(f"{note} === 'review: auto' && {note}"), "review: auto", "a new limit: said no more")
        self.assertIsNone(page.js(refused))
        page.js(f"reviewNowSaid['api#215'] = {{text: 'an old answer', facts: cardFacts(allPrs().find(p => p.number === 215))}}")
        page.click("#pr-api-215 [data-revnow]")
        page.wait("document.getElementById('toastText').textContent === 'api #215: review starting in the background'")
        self.assertEqual(page.js("reviewNowSaid['api#215'] || null"), None, "a press that works says no more why not")
        self.assertTrue(box.wait_for(lambda: "pr-watch-api-215" in box.state_file("background/sessions.json")))
        page.js("load()")
        page.wait("document.querySelector('#pr-api-215.card.reviewing') !== null")
        self.assertEqual(page.js(buttons), ["pr-api-209", "pr-web-80", "pr-web-77", "pr-web-81"], "not on a card being reviewed")
        for theme in ("light", "dark"):                   # a quiet link, readable on the card
            page.js(f"applyTheme('{theme}')")
            colour = page.js("getComputedStyle(document.querySelector('#pr-api-209 [data-revnow]')).color")
            under = page.js("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c ="
                            " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
            self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, theme)
        just = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        box.put_state("background/queue.json", [{"repo": "api", "pr": 209, "lines": 291, "why": "auto", "at": just}])  # 209 waits in line
        page.js("load()")
        page.wait("(document.querySelector('#pr-api-209 .byline .note') || {}).textContent === 'review: next in the background'")
        self.assertEqual(page.js("[...document.querySelectorAll('[data-revnow]')].map(b => b.textContent)"), ["Go first"] + ["Review now"] * 3,
                         "a card already in line: Go first")
        waited = (datetime.now(timezone.utc) - timedelta(minutes=20)).strftime("%Y-%m-%dT%H:%M:%SZ")
        box.put_state("background/queue.json",   # in line 20 min: it goes first
                      [{"repo": "api", "pr": 209, "lines": 291, "why": "auto", "at": just, "since": waited}])
        page.js("load()")
        page.wait("(document.querySelector('#pr-api-209 .byline .note') || {}).textContent === "
                  "'review: next in the background · waited 20 min, goes first'")
        box.put_state("background/queue.json",   # 209's event waits for the hours
                      [{"repo": "api", "pr": 209, "lines": 291, "why": "hours", "at": "2026-09-25T22:00:00Z"}])
        page.js("load()")
        page.wait("((document.querySelector('#pr-api-209 .byline .note') || {}).textContent || '').startsWith('review: at ')")
        self.assertEqual(page.js(buttons), ["pr-api-209", "pr-web-80", "pr-web-77", "pr-web-81"], "Review now does not wait for the hours")
        box.edit_config(lambda c: c["auto_review"].update(quiet_minutes=5))   # 209's last event 2 min ago
        last = datetime.now(timezone.utc) - timedelta(minutes=2, seconds=5)
        box.put_state("background/queue.json", [{"repo": "api", "pr": 209, "lines": 291, "why": "auto", "at": last.strftime("%Y-%m-%dT%H:%M:%SZ"),
                                                 "wait": {"since": last.strftime("%Y-%m-%dT%H:%M:%SZ"), "unanswered": 2, "open": 3}}])
        page.js("load()")
        by = (last + timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ")
        page.wait("(document.querySelector('#pr-api-209 .byline .note') || {}).textContent === "
                  f"'waits: 2 of your 3 comments unanswered · starts by ' + when('{by}') + ' at the latest'")
        self.assertRegex(page.js("document.querySelector('#pr-api-209 .byline .note').textContent"), r"starts by " + NEAR + r" at")
        self.assertEqual(page.js(buttons), ["pr-api-209", "pr-web-80", "pr-web-77", "pr-web-81"], "Review now does not wait for the author")
        self.assertEqual(page.js(f"quietText('{by}', 1, 1)"), page.js(f"'waits: your comment unanswered · starts by ' + when('{by}') + ' at the latest'"))
        manual = f"(was => {{ state.watcher.interval = 0; const t = quietText('{by}', 2, 3); state.watcher.interval = was; return t; }})(state.watcher.interval)"
        self.assertEqual(page.js(manual), page.js(f"'waits: 2 of your 3 comments unanswered · starts at a Check now once all are answered, or from ' + when('{by}')"), "Manual")
        soon = datetime.now(timezone.utc) - timedelta(minutes=5) + timedelta(seconds=3)   # its wait ends in 3 s
        box.put_state("background/queue.json", [{"repo": "api", "pr": 209, "lines": 291, "why": "auto", "at": soon.strftime("%Y-%m-%dT%H:%M:%SZ"),
                                                 "wait": {"since": soon.strftime("%Y-%m-%dT%H:%M:%SZ"), "unanswered": 2, "open": 3}}])
        page.js("load()")                                 # the page's clock moves it, also between two reads
        page.wait("document.querySelector('#pr-api-209 .byline .note').textContent === 'review: next in the background'")
        box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        page.js("load()")
        page.wait("state.background && state.background.active === false")
        self.assertEqual(page.js(buttons), [], "automatic review off: no background pass to start")
        self.assertEqual(page.errors(), [])

    def test_review_now_on_several_cards_at_once(self):
        """The maintainer: "I had multiple YOUR TURN and I couldn't press both review now until one is reviewing now".
        Each control is busy only for its own request: a switch works while a Review now is on its way, and a second
        card can be pressed within a second of the first. A press only puts its PR in line and answers at once, also
        while the start takes long (here a fetch that waits until the test lets it go); the second card says its place
        and the PR it starts after."""
        box = Sandbox()                                   # its own server: api #215 and #209 wait, nothing runs
        self.addCleanup(box.close)
        installed = box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        box.background_on()
        slow, go = os.path.join(box.home, "slow-git"), os.path.join(box.home, "fetch-go")
        os.makedirs(slow)                                 # git whose fetch (the start of a pass) waits for `go`
        with open(os.path.join(slow, "git"), "w") as out:
            out.write(f'#!/bin/sh\ncase " $* " in *" fetch "*) i=0; while [ ! -e "{go}" ] && [ $i -lt 600 ]; do '
                      f'sleep 0.1; i=$((i+1)); done;; esac\nexec /usr/bin/git "$@"\n')
        os.chmod(os.path.join(slow, "git"), 0o755)
        box.edit_config(lambda c: c["auto_review"].update(max_lines=1))
        proc, base, token = box.start_server(env={"PATH": f"{slow}:{box.env['PATH']}", "FAKE_LAUNCHCTL_NO_RUN": "1"})
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-209') !== null")
        button = lambda n: f"(document.querySelector('#pr-api-{n} .acts .revnow') || {{}}).textContent"  # noqa: E731
        line = lambda n: f"((document.querySelector('#pr-api-{n} .bgline.queued') || {{}}).textContent || '')"   # noqa: E731
        page.js("window.realPost = post; post = (path, body) => body.action === 'review-now' ? new Promise(go =>"
                " setTimeout(go, 3000)).then(() => realPost(path, body)) : realPost(path, body); 0")
        page.click("#pr-api-215 [data-revnow]")           # on its way for 3 s: a switch meanwhile
        page.click("#bellBtn")
        self.assertEqual(page.wait("document.getElementById('toastText').textContent === 'Notifications off'"
                                   " && $('bellBtn').getAttribute('aria-pressed') === 'false'"), True)
        self.assertEqual(page.js(button(215)), "Queuing…", "the card's own request is still on its way")
        page.wait("(document.querySelector('#pr-api-215 .bgline.refused') || {}).textContent")
        page.click("#bellBtn")
        page.wait("document.getElementById('toastText').textContent === 'Notifications on'")
        box.edit_config(lambda c: c["auto_review"].update(max_lines=None))
        page.js("window.took = {}; post = (path, body) => realPost(path, body)"
                ".then(a => { if (body.action === 'review-now') took[body.pr] = a.message; return a; }); 0")
        page.click("#pr-api-209 [data-revnow]")           # 209 reads GitHub longer (replies, reviews) than 215
        page.click("#pr-api-215 [data-revnow]")           # at once: not held back by the first card's request
        self.assertEqual(page.wait("Object.keys(took).length === 2 && took"),
                         {"209": "api #209: review starting in the background",
                          "215": "api #215 is 2nd in the queue: it starts at the first check after api #209"},
                         "both answered while the start's fetch still waits, in press order")
        for n in (209, 215):                              # a queued card folds to one line: open it to read its line
            page.click(f"#pr-api-{n} > .caret")
        self.assertEqual(page.wait(f"{line(215)}.includes('2nd') && {line(215)}"),
                         "Review queued · 2nd · starts after api #209")
        self.assertEqual([page.js(button(209)), page.js(button(215))], ["Queued", "Queued"])
        open(go, "w").close()
        self.assertTrue(box.wait_for(lambda: "review-api-209" in box.state_file("background/sessions.json")),
                        "the first pressed starts first")
        queued = lambda: [(e["pr"], e.get("asked")) for e in json.loads(box.state_file("background/queue.json"))]  # noqa
        self.assertTrue(box.wait_for(lambda: queued() == [(215, True)]), queued())
        page.js("load()")
        self.assertEqual(page.wait(f"document.querySelector('#pr-api-209.card.reviewing') && {line(215)}"),
                         "Review queued · starts after api #209")
        self.assertEqual(page.errors(), [])

    def test_go_first_sends_a_card_in_line_to_the_front(self):
        """The maintainer, on a PR waiting 28 min in line: "do you see a button there saying review now?". A card in
        line has Go first (the others' PRs and My PRs alike): it goes ahead of the ones that only came in; the pass
        that runs is not stopped, and its card has none."""
        box = Sandbox()                                   # api #209 in its pass; #215 and your #199 in line
        self.addCleanup(box.close)
        box.background_on()
        os.remove(os.path.join(box.state, "watch-owner.json"))
        now = datetime.now(timezone.utc).replace(microsecond=0).strftime("%Y-%m-%dT%H:%M:%SZ")
        os.makedirs(os.path.join(box.state, "background"))
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": {"session": "s-209", "limit": 30, "stay": 30, "startedAt": now,
                                            "name": "pr-watch-api-209", "repo": "api", "pr": 209},
                       "pr-watch-api-198": {"session": "s-198", "limit": 30, "stay": 30, "startedAt": now,
                                            "name": "pr-watch-api-198", "repo": "api", "pr": 198, "private": True}},
                      out)                                # each queue's one slot busy
        box.put_state("background/queue.json", [{"repo": "api", "pr": 215, "lines": 2, "why": "auto", "at": now},
                                                {"repo": "api", "pr": 199, "lines": 6, "why": "auto", "at": now, "private": True}])
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-215') !== null")
        buttons = "[...document.querySelectorAll('#prs .acts .revnow')].map(b => [b.closest('.card').id, b.textContent, b.disabled])"
        web = [[f"pr-web-{n}", "Review now", False] for n in (80, 77, 81)]   # Author's turn, newest first: a full review
        self.assertEqual(page.js(buttons), [["pr-api-215", "Go first", False]] + web, "none on the card being reviewed")
        self.assertEqual(page.js("document.querySelector('#pr-api-215 .acts .revnow').title"),
                         "Review this one next, ahead of the others in the queue")
        page.click("#pr-api-215 [data-revnow]")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent"),
                         "api #215 moved to the front; it is first in the queue: it starts at the first check after the "
                         "review that runs now")
        page.wait("(document.querySelector('#pr-api-215 .bgline.queued') || {}).textContent === "
                  "'Review queued · you sent it to the front · starts after api #209'")
        self.assertEqual(page.js(buttons), [["pr-api-215", "Queued", True]] + web)
        self.assertNotIn("passEndedAt", json.loads(box.state_file("background/sessions.json"))["pr-watch-api-209"])
        page.js("location.hash = '#my-prs'")
        page.click("#mine-api-199 .caret")                 # nothing needs you: folded; its buttons are on the opened card's bar
        page.wait("!!document.querySelector('.minecard [data-revmine]')")
        self.assertEqual(page.js("document.querySelector('.minecard [data-revmine]').textContent"), "Go first")
        self.assertEqual(page.js("(h => { h.active = false; const label = mineCard.html(state.myPrs[0]).match(/>(Go first|Review now)</)[1];"
                                 " h.active = true; return label; })(state.autoReview.hours)"), "Review now",
                         "outside the hours a PR in line waits for them: Review now starts it")
        page.click(".minecard [data-revmine]")
        page.wait("document.getElementById('toastText').textContent.startsWith('api #199 moved to the front')")
        page.wait("document.querySelector('.minecard .mwhen').textContent === "
                  "'starts next · you sent it to the front'")
        self.assertEqual(page.js("document.querySelectorAll('.minecard .revnow').length"), 0, "in line, asked: no button")
        self.assertEqual(page.errors(), [])

    def test_go_first_shows_only_while_every_worker_of_its_queue_is_busy(self):
        """The maintainer: "what's the point of go first if it automatically picked up and there's little time it is
        visible". A queued card that a free worker of its queue takes at once (ui/queuestart/, bin/startsoon.py) has no
        Go first, on others' PRs and on yours; with every worker busy it has, as before; so in Manual and after Shut
        down, where nothing starts it by itself."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); state.background = Object.assign({}, state.background, {active: true,"
                " failing: null, atOnce: {prs: 2, mine: 1}, runs: {prs: ['api#209'], mine: []}}); 0")
        label = "(html => (html.match(/>(Go first|Review now)</) || [])[1] || '')"
        theirs = (f"(q => {label}(reviewNowHtml(Object.assign({{}}, state.repos.find(r => r.name === 'api').prs"
                  ".find(p => p.number === 215), {turn: 'me', claim: null, queued: q}), false, 'Review now')))")
        mine = f"(q => {label}(mineButton(Object.assign({{}}, state.myPrs[0], {{background: null, queued: q}}))))"
        first, second, yours = "{why: 'auto', place: 1}", "{why: 'auto', place: 2}", "{why: 'auto', place: 1, private: true}"
        self.assertEqual([page.js(f"{theirs}({first})"), page.js(f"{theirs}({second})"), page.js(f"{mine}({yours})")],
                         ["", "Go first", ""], "a free worker takes the first at once; the one after it: Go first")
        page.js("state.background.runs = {prs: ['api#209', 'web#77'], mine: ['api#198']}; 0")
        self.assertEqual([page.js(f"{theirs}({first})"), page.js(f"{mine}({yours})")], ["Go first", "Go first"],
                         "every worker busy: Go first")
        page.js("state.background.runs = {prs: [], mine: []}; 0")
        for change in ("state.watcher.interval = 0", "state.watcher.off = {since: 'x'}"):
            with self.subTest(change=change):
                page.js(f"window.was = JSON.stringify(state.watcher); {change}; 0")
                self.assertEqual([page.js(f"{theirs}({first})"), page.js(f"{mine}({yours})")], ["Go first", "Go first"],
                                 "nothing starts it by itself")
                page.js("state.watcher = JSON.parse(was); 0")
        soon = "q => queueStart.soon(state, q)"
        self.assertEqual(page.js(f"[{first}, {yours}, {second}, {{why: 'auto'}}, {{place: 1, conflict: true}}, null].map({soon})"),
                         [True, True, True, False, False, False], "two free workers: the second too; none without a place")
        for change in ("state.background.failing = {why: 'not logged in'}", "state.background.active = false",
                       "state.autoReview.hours.active = false"):
            with self.subTest(change=change):
                page.js(f"window.was = JSON.stringify([state.background, state.autoReview]); {change}; 0")
                self.assertFalse(page.js(f"({soon})({first})"))
                page.js("[state.background, state.autoReview] = JSON.parse(was); 0")
        self.assertEqual(page.errors(), [])

    def test_review_now_answers_at_once_on_its_card(self):
        """The maintainer pressed Review now and nothing on the page changed for four minutes, until the pass started:
        "otherwise it seems like the app ignored my input". The press answers at once: Queuing…, then In line and
        when it starts, from the server's answer; a refusal says why in red; a reload keeps the queued line. The
        maintainer, on a card that said "Review queued · starts at 08:00" and "notify only (outside 08:00–23:00)":
        "so I'm a hostage of working hours". In line, the card says only its queue line, and never waits for them."""
        box = Sandbox()                                   # its own server: api #209 in its pass, #215 waits
        self.addCleanup(box.close)
        box.background_on()
        os.remove(os.path.join(box.state, "watch-owner.json"))
        now = datetime.now(timezone.utc).replace(microsecond=0).strftime("%Y-%m-%dT%H:%M:%SZ")
        os.makedirs(os.path.join(box.state, "background"))
        with open(os.path.join(box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": {"session": "s-209", "limit": 30, "stay": 30, "startedAt": now,
                                            "name": "pr-watch-api-209", "repo": "api", "pr": 209}}, out)
        box.edit_config(lambda c: c["auto_review"].update(max_lines=1))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/?t={token}", box=box, ready="document.getElementById('pr-api-215') !== null")
        button = "(b => b && [b.textContent, b.disabled])(document.querySelector('#pr-api-215 .acts .revnow'))"
        line = "(document.querySelector('#pr-api-215 .bgline.queued') || {}).textContent"
        refused = "(document.querySelector('#pr-api-215 .bgline.refused') || {}).textContent"
        page.js("window.realPost = post; post = (...a) => new Promise(r => setTimeout(() => r(realPost(...a)), 1500))")
        page.click("#pr-api-215 [data-revnow]")
        self.assertEqual(page.js(button), ["Queuing…", True], "at once, before the server answers")
        self.assertEqual(page.wait(refused), "no review: it has 2 lines, over automatic review's limit of 1 (⚙ Settings)")
        self.assertEqual(page.js(button), ["Review now", False], "refused: it can be pressed again")
        self.assertIsNone(page.js(line))
        box.edit_config(lambda c: c["auto_review"].update(max_lines=None))
        page.js("post = realPost")
        page.click("#pr-api-215 [data-revnow]")
        self.assertEqual(page.wait(f"{line} && {line}"), "Review queued · starts after api #209")
        self.assertEqual(page.js(button), ["Queued", True])
        self.assertIsNone(page.js(refused), "a press that works says no more why not")
        entry = json.loads(box.state_file("background/queue.json"))
        self.assertEqual([(e["pr"], e.get("asked")) for e in entry], [(215, True)])
        page.js("window.before = true; location.reload()")   # the queue entry is on the server; the new page, not this one
        self.assertEqual(page.wait(f"!window.before && document.getElementById('pr-api-215') && {line}"),
                         "Review queued · starts after api #209")
        self.assertEqual(page.js(button), ["Queued", True])
        notes = "[...document.querySelectorAll('#pr-api-215 .byline .note')].map(n => n.textContent)"
        outside = ("state.autoReview.hours = {active: false, from: '08:00'}; allPrs().find(p => p.number === 215)"
                   ".review = {auto: false, text: 'notify only (outside 08:00–23:00)'}")
        for change, said in ((outside, "Review queued · starts after api #209"),):   # the hours never hold it
            page.js(f"window.kept = JSON.stringify(state); {change}; renderPrs()")
            self.assertEqual(page.js(line), said)
            self.assertEqual(page.js(notes), [], "in line: its queue line alone says what next")
            page.js("state = JSON.parse(kept); renderPrs()")
        box.put_state("background/queue.json",   # web #81 asked for first: 215 is 2nd
                      entry + [dict(entry[0], repo="web", pr=81, at="2000-01-01T00:00:00Z")])
        page.js("load()")
        self.assertEqual(page.wait(f"{line}.includes('2nd') && {line}"), "Review queued · 2nd · starts after web #81")
        box.put_state("background/sessions.json", {})   # nothing runs: it starts
        box.put_state("background/queue.json", entry)
        page.js("load()")
        self.assertEqual(page.wait(f"{line} === 'Review starting…' && {line}"), "Review starting…")
        self.assertEqual(page.js("document.querySelectorAll('#pr-api-215 .bgline.queued svg.spin').length"), 1)
        box.put_state("background/failing.json", {"api#215": {"why": "tmux: command too long", "since": now}})
        page.js("load()")                                 # its own start fails: why, never "starting" all night
        self.assertEqual(page.wait(f"{line}.includes('too long') && {line}"),
                         "Review queued · can't start yet: tmux: command too long")
        box.put_state("background/failing.json", {})
        page.js("load()")
        self.assertEqual(page.wait(f"{line} === 'Review starting…' && {line}"), "Review starting…")
        for theme in ("light", "dark"):                   # the line and the refusal, readable on the card
            page.js(f"applyTheme('{theme}')")
            under = page.js("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c ="
                            " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
            for colour in ("var(--blue)", "var(--red)"):
                shown = page.js(f"(e => {{ e.style.color = '{colour}'; document.body.append(e); const c ="
                                " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
                self.assertGreaterEqual(contrast(hexed(shown), hexed(under)), 4.5, (theme, colour))
        self.assertEqual(page.errors(), [])

    def test_the_setup_keeps_each_repos_local_folder_and_asks_for_none(self):
        setup = self.page(f"{self.base}/setup?t={self.token}",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("answers.repos[0].folder = '~/code/api'; step = at(stepExtras); render()")
        self.assertEqual(setup.js("buildConfig().repos.map(r => r.folder || null)"), ["~/code/api", None],
                         "a folder set in ⚙ Settings stays")
        self.assertEqual(setup.js("document.querySelectorAll('#step input[type=text]:not(#jTickets), #step .rules, [data-hookdir], [data-hook]').length"),
                         0, "no folder field, no per-repo box, no permission rules in the setup")
        self.assertEqual(setup.errors(), [])

    def test_the_setup_asks_for_the_jira_team_and_the_tickets_folder(self):
        setup = self.page(f"{self.base}/setup?t={self.token}",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("S.config = Object.assign({}, S.config); delete S.config.tickets_dir; delete S.config.jira_team;"
                 " delete S.config.jira_site; answers = initialAnswers(); step = at(stepExtras); render()")
        rows = ("[...document.querySelectorAll('.jirabox > label')].map(l => [l.textContent, document.getElementById(l.htmlFor).placeholder,"
                " document.getElementById(l.htmlFor).value, (n => n && n.classList.contains('help') ? n.textContent : '')"
                "(document.getElementById(l.htmlFor).nextElementSibling)])")
        tickets = ["Tickets folder", "~/tickets", "", "Where Claude keeps its notes on each ticket and its review records."]
        self.assertEqual(setup.js(rows), [tickets], "Jira off: the tickets folder still (the review records go there)")
        self.assertEqual(setup.js("[buildConfig().tickets_dir, buildConfig().jira_team]"), ["~/tickets", ""], "empty: the default")
        setup.click("#oJira")
        self.assertEqual(setup.js(rows)[-2:], [
            ["Jira team", "optional", "", "Your team's value in the ticket's Team field, so Claude can tell your team's "
                                          "tickets from others'."], tickets])
        for field, value in (("jTeam", " Rockets "), ("jTickets", " ~/notes/tickets ")):
            setup.js(f"(i => {{ i.value = {json.dumps(value)}; i.dispatchEvent(new Event('input')); }})(document.getElementById('{field}'))")
        self.assertEqual(setup.js("[buildConfig().jira_team, buildConfig().tickets_dir]"), ["Rockets", "~/notes/tickets"])
        self.assertTrue(setup.js("changed()"), "a change: Cancel asks first")
        setup.click("#oJira")                             # off: the team is kept, as a preset's is
        self.assertEqual(setup.js("[!!document.getElementById('jTeam'), document.getElementById('jTickets').value,"
                                  " buildConfig().tickets_dir]"), [False, " ~/notes/tickets ", "~/notes/tickets"])
        setup.js("S.config = Object.assign({}, S.config, {tickets_dir: '~/t', jira_team: 'Owls', jira_site: 'https://acme.atlassian.net'});"
                 " answers = initialAnswers(); render()")   # a setup run again shows what is saved
        self.assertEqual(setup.js("[document.getElementById('jTeam').value, document.getElementById('jTickets').value]"), ["Owls", "~/t"])
        self.assertEqual(setup.js("['tickets_dir', 'jira_team'].map(k => [problemLabel(k), problemStep(k) === at(stepExtras)])"),
                         [["Tickets folder", True], ["Jira team", True]], "an Install problem with them: Fix in the Extras step")
        self.assertEqual(setup.errors(), [])

    def test_the_setup_extras_are_five_switches_that_say_what_each_gives(self):
        setup = self.page(f"{self.base}/setup?t={self.token}",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("step = at(stepExtras); render()")
        self.assertEqual(setup.js("document.querySelector('#step .lead').textContent"),
                         "All optional. The defaults work; you can change each one later in ⚙ Settings.")
        self.assertEqual(setup.js("[...document.querySelectorAll('#step .opt')].map(o => [o.querySelector('input').id, o.querySelector('b').textContent])"),
                         [["oSkills", "Install the review skills"], ["oTicketWorkflow", "Install the ticket-workflow skill"],
                          ["oTicketBoard", "Install the ticket board"],
                          ["oSessions", "Show waiting PRs when you start Claude in one of these repos"], ["oJira", "Jira"]])
        said = "[...document.querySelectorAll('#step .why, #step .detail')].map(e => [e.className, e.textContent.replace(/\\s+/g, ' ')])"
        self.assertEqual(setup.js(said), [
            ["why", "What Claude follows to review a PR the pr-watch way. Edits you or Claude make in them stay: "
                    "an update merges them with the new release."],
            ["detail", "A copy of each in pr-watch's state folder (skills/), linked from ~/.claude/skills."],
            ["why", "Claude takes a Jira ticket from plan to merge in your own session."],
            ["detail", "Installed like the review skills. Your team's details go in its TEAM.md, which updates never touch. "
                       "Needs Jira, below."],
            ["why", "A Claude Code pane with your stories, their PRs and checks. Start runs ticket-workflow on one."],
            ["detail", "A Claude Code plugin; off removes it. Installs ticket-workflow too."],
            ["why", "A Claude session you open in a clone of a watched repo starts with the list of PRs waiting for you, "
                    "and on your PR's branch, with that PR's own Auto-fix on, its open findings when it is the ticket's session. "
                    "Nothing is written in the repo."],
            ["detail", "Adds one hook to ~/.claude/settings.json, at a session's start and at each prompt; it finds the repo "
                       "by its GitHub address and the PR by the branch."],
            ["why", "Lets Claude read the ticket behind a PR. Needs your Jira site and a token."]],
                         "each option: what it gives first, the paths after")
        state = setup.js("tilde(S.stateDir)")
        self.assertEqual(setup.js("document.getElementById('where').textContent"),
                         f"Where reviews run: in copies pr-watch keeps of your repos ({state}/checkouts/<repo>), so your "
                         "own clones and branches are never touched. To use your own clone instead: ⚙ Settings → Repos → "
                         "a repo → Local folder.")
        detail, why = setup.js("['.detail', '.why'].map(s => parseFloat(getComputedStyle(document.getElementById('oSessions')"
                               ".closest('.opt').querySelector(s)).fontSize))")
        self.assertLess(detail, why, "the detail smaller")
        self.assertEqual(setup.js("[answers.sessionList, buildConfig().session_list, !!document.getElementById('jSite')]"),
                         [False, False, False], "off by default; Jira's fields only when it is on")
        setup.click("#oSessions")
        setup.click("#oJira")
        self.assertEqual(setup.js("[buildConfig().session_list, !!document.getElementById('jSite')]"), [True, True])
        setup.js("(i => { i.value = 'https://acme.atlassian.net/'; i.dispatchEvent(new Event('input')); })(document.getElementById('jSite'))")
        self.assertEqual(setup.js("buildConfig().jira_site"), "https://acme.atlassian.net")
        setup.js("step = at(stepInstall); render()")      # the summary says it in the same words
        self.assertTrue(setup.js("document.querySelector('.summary li:last-child').textContent")
                        .endswith("waiting PRs when you start Claude · Jira"))
        setup.js("step = at(stepExtras); render()")
        setup.click("#oJira")                             # off: no Jira site saved
        self.assertEqual(setup.js("[buildConfig().jira_site, !!document.getElementById('jSite')]"), ["", False])
        setup.js("S = Object.assign({}, S, {oldHooks: true, config: Object.assign({}, S.config)}); delete S.config.session_list;"
                 " answers = initialAnswers(); 0")
        self.assertTrue(setup.js("answers.sessionList"), "an older version hooked a repo's folder: on")
        setup.js("step = at(stepOptions); render()")     # automatic review names what it needs, and where to get it
        self.assertEqual(setup.js("document.getElementById('oAuto').closest('.opt').querySelector('.detail').textContent"),
                         "Needs Claude Code and tmux (step 1) and the review skills (step 4).")
        self.assertEqual(setup.errors(), [])
        page = self.page()                                # Settings keeps the folder, and has the one switch
        page.click("#gearBtn")
        page.wait("cfgLoaded && !!document.getElementById('repoRows')")
        folder = "document.querySelector('#repoRows [data-r=folder]')"
        shown, hint = page.js(f"(i => [i.placeholder, i.closest('div').querySelector('.hint').textContent])({folder})")
        self.assertRegex(shown, r"^a copy pr-watch keeps in \S.*/checkouts/api$", "empty: its default, in grey")
        self.assertEqual(hint, "Only if you want reviews to run in your own clone. Nothing is written in it.")
        self.assertEqual(page.js(f"getComputedStyle({folder}, '::placeholder').color === getComputedStyle({folder}).color"), False)
        page.js("(i => { i.value = 'core'; i.dispatchEvent(new Event('input', {bubbles: true})); })"
                "(document.querySelector('#repoRows [data-r=name]'))")   # the short name names the copy
        self.assertEqual(page.js(f"{folder}.placeholder"),
                         "a copy pr-watch keeps in ~/state/checkouts/core", "in the state folder (the sandbox's), which is no setting")
        self.assertFalse(page.js("!!document.getElementById('f_state_dir')"), "Settings has no State folder field")
        self.assertEqual(page.js("(i => [i.type, i.checked, i.closest('.field').querySelector('.name').textContent])"
                                 "(document.getElementById('f_session_list'))"),
                         ["checkbox", False, "Show waiting PRs when you start Claude"])
        self.assertEqual(page.errors(), [])

    def arrive(self, page, path):
        """Waits until a navigation the page started lands on `path`: while it goes, asking the old page may fail,
        and is asked again."""
        end = time.time() + 30
        while True:
            try:
                if page.js(f"location.pathname === {json.dumps(path)} && document.readyState === 'complete'"):
                    return
            except browser.BrowserError:
                pass
            if time.time() > end:
                raise AssertionError(f"never at {path}")
            time.sleep(0.1)

    def test_cancel_leaves_a_setup_run_again_without_saving(self):
        ready = "typeof S !== 'undefined' && S && document.getElementById('stepper').children.length"
        url = f"{self.base}/setup?t={self.token}"
        asked = "document.getElementById('dialog').classList.contains('open')"
        with open(self.box.config, "rb") as source:
            config = source.read()
        reloads = [call for call in self.box.launchctl() if call[0] in ("bootout", "bootstrap", "kickstart")]
        page = self.page(url, ready=ready)
        self.assertEqual(page.js("(b => [b.textContent, b.getClientRects().length > 0, b.title])(document.getElementById('cancel'))"),
                         ["✕ Cancel", True, "Back to the dashboard, without saving"])
        page.click("#cancel")                             # nothing changed: straight back
        self.arrive(page, "/")
        page.open(url)
        page.wait(ready)
        page.js("step = at(stepRepos); render(); const f = document.getElementById('filter'); f.focus(); f.value = 'api';"
                " f.dispatchEvent(new Event('input')); render()")   # the repos list lands while you type: drawn again
        self.assertEqual(page.js("[document.activeElement.id, document.activeElement.value]"), ["filter", "api"],
                         "the search keeps the focus")
        page.key("Escape", 27)                            # Escape in a search with text only empties it
        self.assertEqual(page.js(f"[location.pathname, {asked}]"), ["/setup", False])
        page.js("step = at(stepOptions); render()")
        page.click("#oNotify")                            # one change
        page.click("#cancel")
        self.assertEqual(self.dialog(page, "Discard your changes?")[2:], [["Keep editing", "Discard"], "Keep editing"])
        self.assertEqual(page.js("document.getElementById('dlgSub').textContent"), "Nothing is saved.")
        page.click("#dlgB0")                              # Keep editing: still here, with the change
        page.wait(f"!{asked}")
        self.assertEqual(page.js("[location.pathname, answers.notifications]"), ["/setup", False])
        page.key("Escape", 27)                            # Escape asks the same; Escape again keeps editing
        self.dialog(page, "Discard your changes?")
        page.key("Escape", 27)
        page.wait(f"!{asked}")
        self.assertTrue(page.js("(e => (dispatchEvent(e), e.defaultPrevented))(new Event('beforeunload', {cancelable: true}))"),
                        "the browser asks before the tab closes")
        page.click("#oNotify")                            # undone: nothing to discard
        self.assertFalse(page.js("changed()"))
        page.js("step = at(stepExtras); render()")
        flip = "(e => e.type === 'checkbox' ? e.click() : (e.value = e.value ? '' : 'a-token', e.dispatchEvent(new Event('input'))))" \
               "(document.querySelector({}))"
        for change in ("#oSkills", "#oSessions", "#oJira"):   # what Install saves besides config.json is a change too
            page.js(flip.format(json.dumps(change)))
            page.click("#cancel")
            self.dialog(page, "Discard your changes?")
            page.click("#dlgB0")
            page.wait(f"!{asked}")
            page.js(flip.format(json.dumps(change)))    # and undone
            self.assertFalse(page.js("changed()"), change)
        page.click("#oSkills")                            # a change again, for the rest
        leaving = f"[document.getElementById('cancel').disabled, location.pathname, {asked}]"
        page.js("step = at(stepInstall); render(); post = () => new Promise(done => window.answer = done); install(); 0")
        page.wait("installing")                           # an install runs (its post answers when the test says)
        page.key("Escape", 27)
        self.assertEqual(page.js(leaving), [True, "/setup", False], "no Cancel, and Escape does not ask")
        self.assertEqual(page.js(f"prwatchBeforeClose().then(close => [close, location.pathname, {asked}])"),
                         [True, "/setup", False], "the window just closes")
        page.js("answer({ok: false, message: 'Not installed.'}); 0")
        page.wait("!installing && !document.getElementById('cancel').disabled")
        page.js("post = async (path, body) => body.preview ? {holds: []} : new Promise(done => window.answer = done); 0")
        page.click("#uninstall")
        self.dialog(page, "Uninstall PR Watch?")
        page.click("#dlgB1")
        page.wait("uninstalling")                         # an uninstall runs: the same
        page.key("Escape", 27)
        self.assertEqual(page.js(leaving), [True, "/setup", False])
        page.js("answer({ok: false, lines: ['rm: denied']}); 0")
        self.dialog(page, "Uninstall failed")             # its result is read, then Cancel works again
        page.click("#dlgB0")
        page.wait("!uninstalling && !document.getElementById('cancel').disabled")
        # the desktop app asks prwatchBeforeClose() before it closes the window, quits, or loads Settings or Update
        # over the page (tests/test_app.py, Source)
        page.js("window.__first = null; ask({title: 'Another question', buttons: [{label: 'Close', value: 'close'}]})"
                ".then(choice => window.__first = choice); null")
        self.dialog(page, "Another question")
        page.js("window.__close = null; prwatchBeforeClose().then(close => window.__close = close); null")   # not awaited: it asks
        self.dialog(page, "Discard your changes?")        # the question on screen is answered as Escape does
        self.assertEqual(page.js("window.__first"), "cancel")
        page.click("#dlgB0")
        self.assertEqual(page.wait("window.__close !== null && [window.__close]"), [False], "Keep editing: the window stays")
        self.assertEqual(page.errors(), [])
        page.js("addEventListener('beforeunload', e => sessionStorage.setItem('prompted', e.defaultPrevented));"   # after the page's own
                " prwatchBeforeClose().then(close => sessionStorage.setItem('close', close)); null")
        self.dialog(page, "Discard your changes?")
        page.click("#dlgB1")                              # Discard: the window closes, on the dashboard
        self.arrive(page, "/")
        self.assertEqual(page.js("[sessionStorage.getItem('close'), sessionStorage.getItem('prompted')]"), ["true", "false"],
                         "and the browser does not ask a second time")
        with open(self.box.config, "rb") as source:
            self.assertEqual(source.read(), config, "nothing saved")
        self.assertEqual([call for call in self.box.launchctl() if call[0] in ("bootout", "bootstrap", "kickstart")],
                         reloads, "the watcher not reloaded")
        box = Sandbox(config=False, seed=False)           # a first setup: no Cancel, and the window just closes
        self.addCleanup(box.close)
        first = self.page("{}/setup?t={}".format(*box.start_server("--setup")[1:]), box=box, ready=ready)
        self.assertEqual(first.js("document.getElementById('cancel').getClientRects().length"), 0)
        first.js("step = at(stepOptions); render()")
        first.click("#oNotify")
        first.key("Escape", 27)
        self.assertEqual(first.js(f"prwatchBeforeClose().then(close => [close, location.pathname, {asked}])"), [True, "/setup", False])
        self.assertEqual(page.errors() + first.errors(), [])

    def test_what_the_setup_page_fills_in_itself_is_nothing_to_discard(self):
        """Settings it imports, answers an install saved: after each, Cancel goes straight back to the dashboard."""
        ready = "typeof S !== 'undefined' && S && document.getElementById('stepper').children.length"
        cases = (
            ("imported settings", "(was => { post = async () => ({ok: true, message: 'imported'});"
             " get = (real => async path => path === '/api/setup/state'"
             " ? Object.assign({}, was, {config: Object.assign({}, was.config, {title: 'Imported'})}) : real(path))(get);"
             " S = Object.assign({}, was, {importFrom: {where: '/elsewhere/pr-watch'}, configured: false}); step = 0; render();"
             " document.getElementById('importBtn').click(); })(S)", "answers.title === 'Imported' && S.configured"),
            ("an install", "answers.notifications = !answers.notifications; step = at(stepInstall); render();"
             " post = async () => ({ok: true}); get = (real => async path => path === '/api/setup/progress'"
             " ? {done: true, ok: true, lines: ['LaunchAgent: test.pr-watch']}"
             " : path === '/api/setup/state' ? Object.assign({}, S, {dryRun: false, config: buildConfig()}) : real(path))(get);"
             " install()", "!installing && !!document.querySelector('.bigdone')"),
        )
        for name, script, done in cases:
            page = self.page(f"{self.base}/setup?t={self.token}", ready=ready)
            page.js(script + "; 0")
            page.wait(done)
            self.assertEqual(page.js("[changed(), document.getElementById('dialog').classList.contains('open')]"),
                             [False, False], name)
            self.assertEqual(page.errors(), [], name)
            page.click("#cancel")
            self.arrive(page, "/")

    def test_the_review_skills_follow_automatic_review_until_switched(self):
        """Automatic review needs the review skills: their switch is on with it (a line says why) and off without
        it, until you switch it yourself. Off with automatic review on: a line says what it costs, and the Install
        step warns, with a button to install them too, but installs as answered."""
        ready = "typeof S !== 'undefined' && S && document.getElementById('stepper').children.length"
        page = self.page(f"{self.base}/setup?t={self.token}", ready=ready)
        self.assertEqual(page.js("[Object.values(S.skills).some(Boolean), answers.autoReview, answers.skills, changed()]"),
                         [False, True, True, False], "not linked yet, on with automatic review: nothing to discard")
        extras = ("(step = at(stepExtras), render(), (line => [document.getElementById('oSkills').checked, line.className,"
                  " line.textContent, line.getClientRects().length > 0])(document.getElementById('because')))")
        self.assertEqual(page.js(extras), [True, "because hint", "On because automatic review is on (step 3): it reviews with these.", True])
        automatic = "step = at(stepOptions); render(); document.getElementById('oAuto').click()"
        page.js(automatic)                                # off: the skills follow
        self.assertEqual(page.js(extras), [False, "because hint", "", False])
        page.js(automatic)
        self.assertEqual(page.js(extras)[0], True)
        page.click("#oSkills")                            # switched by hand: off, and it says what that costs
        self.assertEqual(page.js("[document.getElementById('because').className, document.getElementById('because').textContent]"),
                         ["because err", "Automatic review is on (step 3): without these it cannot review a PR."])
        page.js(automatic)
        page.js(automatic)
        self.assertEqual(page.js("[answers.autoReview, answers.skills]"), [True, False], "it no longer follows")
        page.js("step = at(stepInstall); render()")
        warn = "(w => w && w.textContent.trim())(document.getElementById('skillsWarn'))"
        self.assertEqual(page.js(warn), "Automatic review is on, but the review skills are off: without them Claude cannot "
                                        "review a PR. Install them too")
        page.js("post = (path, body) => new Promise(done => { window.sent = body; window.answer = done; }); install(); 0")
        self.assertEqual(page.wait("window.sent && [installing, document.getElementById('skillsOn').disabled]"), [True, True],
                         "the install has its answer already")
        page.js("window.answer({ok: false, message: 'Not installed.'}); 0")
        self.assertEqual(page.wait("!installing && [window.sent.skills, window.sent.config.auto_review.on,"
                                   " document.getElementById('skillsOn').disabled]"), [False, True, False], "a warning, not a block")
        page.click("#skillsOn")
        self.assertEqual(page.js(f"[answers.skills, {warn}, document.querySelector('.summary li:last-child').textContent]"),
                         [True, None, "Extrasreview skills"])
        # some skills linked already: the switch stays on without automatic review
        page.js("S.skills = Object.fromEntries(Object.keys(S.skills).map((name, i) => [name, i === 0])); answers = initialAnswers(); 0")
        page.js(automatic)
        self.assertEqual(page.js(extras), [True, "because hint", "", False])
        page.js(automatic)
        self.assertEqual(page.js(extras), [True, "because hint", "On because automatic review is on (step 3): it reviews with these.", True])
        # all linked: off by hand costs nothing, so no warning here or at Install
        page.js("S.skills = Object.fromEntries(Object.keys(S.skills).map(name => [name, true])); 0")
        page.click("#oSkills")
        self.assertEqual(page.js(extras), [False, "because hint", "", False])
        page.js("step = at(stepInstall); render()")
        self.assertEqual(page.js(f"[answers.autoReview, answers.skills, {warn}]"), [True, False, None])
        self.assertEqual(page.errors(), [])
        box = Sandbox(config=False, seed=False)           # a first setup installs automatic review with its skills
        self.addCleanup(box.close)
        first = self.page("{}/setup?t={}".format(*box.start_server("--setup")[1:]), box=box, ready=ready)
        self.assertEqual(first.js("answers.repos = [{repo: 'acme/api', name: 'api'}]; step = at(stepInstall); render();"
                                  " post = async (path, body) => { window.sent = body; return {ok: false}; }; install();"
                                  " [answers.autoReview, answers.skills, !!document.getElementById('skillsWarn')]"),
                         [True, True, False])
        self.assertEqual(first.wait("window.sent && [window.sent.skills]"), [True])
        self.assertEqual(first.errors(), [])

    def test_add_them_for_me_in_settings_puts_the_rules_in_the_claude_settings_and_says_what_it_added(self):
        page = self.page()
        page.click("#gearBtn")
        page.wait("cfgDrawn && !!document.getElementById('addRules')")
        self.assertEqual(page.js("[...document.querySelectorAll('#permField .repo-actions button')].map(b => b.textContent)"),
                         ["Add them for me", "Copy rules"])
        self.assertTrue(page.js("document.querySelector('#permField .help').textContent").startswith(
            "Only matter for Claude in auto mode (it acts without asking you)"))
        settings = os.path.join(self.box.home, ".claude", "settings.json")
        repo = REPO

        def press():
            page.js("document.getElementById('rulesResult').textContent = ''; document.getElementById('addRules').click()")
            return page.wait("(line => line.textContent && !document.getElementById('addRules').disabled"
                             " && line.textContent !== 'Adding…' && [line.className, line.textContent])(document.getElementById('rulesResult'))")
        rules = ["Bash(launchctl:*)", "Bash(plutil:*)", f"Edit(~/Library/LaunchAgents/test.pr-watch.{self.box.id}.plist)",
                 f"Bash({repo}/install.sh:*)", f"Bash({repo}/bin/pr-watch-ctl.sh:*)"]
        self.assertEqual(page.js("document.getElementById('permRules').textContent"), ",\n".join(f'"{rule}"' for rule in rules),
                         "shown as written")
        had = os.path.exists(settings)
        [kind, said] = press()
        self.assertEqual(kind, "")
        self.assertRegex(said, r"^Added 5 rules to ~/\.claude/settings\.json" + (r" \(backup: .+/backups/settings\.json\.\d{14}(-\d+)?\)" if had else "") + r"\.$")
        self.assertEqual(press(), ["", "Already there: all 5 are in ~/.claude/settings.json. Nothing changed."])
        with open(settings) as source:
            self.assertEqual(json.load(source)["permissions"]["allow"][-5:], rules)
        # a file it refuses (test_server has them): said in red; not here, where errors.log is shared
        page.js("post = async () => ({ok: false, message: 'Not added: ~/.claude/settings.json is not valid JSON'}); 0")
        self.assertEqual(press(), ["err", "Not added: ~/.claude/settings.json is not valid JSON"])
        self.assertEqual(page.errors(), [])

    def test_health_sits_on_top_of_the_errors_panel_and_an_announced_error_is_a_toast(self):
        def moved(box, minutes=0):                          # the server's clock (PR_WATCH_NOW), a file the test moves
            clock = os.path.join(box.tmp, "now")
            set_clock(clock, datetime.now(timezone.utc) + timedelta(minutes=minutes))
            return {"PR_WATCH_NOW": clock}
        page, box = self.errors_page(env=moved)
        page.click("#errorsBtn")
        page.wait("document.querySelectorAll('#healthList .hline b').length > 5")
        lines = page.js("[...document.querySelectorAll('#healthList .hline')].map(e => [e.dataset.health, e.className,"
                        " e.querySelector('b').textContent, e.querySelector('.htext').textContent])")
        self.assertEqual([line[0] for line in lines],
                         ["watcher", "repo:api", "repo:web", "login:github.com", "state", "config", "updates"])
        self.assertEqual(lines[0][1:], ["hline red", "Watcher", "not installed: nothing is checked"])
        self.assertEqual(lines[3][1:], ["hline green", "gh on github.com", "logged in as octo-reviewer"])
        self.assertEqual(page.js("[...document.querySelectorAll('#healthList .hfix')].map(e => e.textContent)")[0],
                         "Fix: ⚙ Settings → Re-run setup → Install.", "a fix under each line that is not green")
        self.assertLess(page.js("document.querySelector('.health').getBoundingClientRect().bottom"),
                        page.js("document.querySelector('.errbar').getBoundingClientRect().top") + 1, "above the list")
        box.hosts(lambda h: h["github.com"].update(state="logged-out"))
        page.click("#healthAgain")                          # asks gh again: it is logged out now
        page.wait("document.querySelector('[data-health=\"login:github.com\"]').classList.contains('red')")
        page.wait("[...document.querySelectorAll('#errList .emsg')].some(e => e.textContent === 'gh on github.com: not logged in')")
        page.key("Escape", 27)
        page.wait("!errorsOpen()")
        page.js("load()")                                   # a read of the page: what was announced since, as a toast
        self.assertEqual(page.wait("document.querySelector('#toast.show') && [$('toastText').textContent,"
                                   " $('toast').className]"), ["gh on github.com: not logged in", "toast show bad"])
        page.click("#toastClose")
        box.hosts(lambda h: h["github.com"].update(state="ok"))
        page.click("#errorsBtn")
        page.click("#healthAgain")
        page.wait("document.querySelector('[data-health=\"login:github.com\"]').classList.contains('green')")
        moved(box, 11)                                      # "works again" once it stayed fixed 10 min
        self.assertTrue(page.js("(async () => (await (await fetch('/api/health' + Q, {cache: 'no-store'})).json()).ok)()"),
                        "the health check, as every 5 min")
        page.key("Escape", 27)
        page.js("load()")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && [$('toastText').textContent,"
                                   " $('toast').className]"), ["Fixed: gh on github.com: not logged in", "toast show"])
        self.assertEqual(page.errors(), [])

    def activity_page(self):
        """Its own sandbox and server; its actions.log has 25 more lines than the fixture's: two pages. Its
        sessions.log, two sessions with their kind and model this week (Activity's numbers on top)."""
        box = Sandbox()
        self.addCleanup(box.close)
        start = datetime.now(timezone.utc) - timedelta(days=2)      # older than the fixture's lines
        with open(os.path.join(box.state, "actions.log"), "a") as log:
            for i in range(25):
                log.write(f"{(start + timedelta(seconds=i)).strftime('%Y-%m-%dT%H:%M:%SZ')} api PR {300 + i}: "
                          f"unblocked from the dashboard\n")
        stamp = start.strftime('%Y-%m-%dT%H:%M:%SZ')
        with open(os.path.join(box.state, "sessions.log"), "a") as log:
            for line in ({"event": "start", "tmux": "pr-watch-api-301", "session": "s-week-1", "repo": "api", "pr": 301,
                          "job": "recheck", "kind": "mine_recheck", "model": "sonnet", "effort": "default"},
                         {"event": "found", "session": "s-week-1", "found": 2, "missed": None, "by": None},
                         {"event": "start", "tmux": "pr-watch-web-80", "session": "s-week-2", "repo": "web", "pr": 80,
                          "job": "review", "kind": "full", "model": "opus", "effort": "high"}):
                log.write(json.dumps(dict(line, at=stamp)) + "\n")
        proc, base, token = box.start_server()
        return self.page(f"{base}/?t={token}", box=box), box

    ACTS = "[...document.querySelectorAll('#actList .item .what')].map(e => e.textContent)"

    def test_activity_lists_what_was_done_under_your_name_filters_and_pages(self):
        page, box = self.activity_page()
        at = page.js("[...document.querySelectorAll('.grid > .links > *')].filter(e => e.getBoundingClientRect().width)"
                     ".map(e => [e.id || e.className, (b => [Math.round(b.top + b.height / 2), Math.round(b.left)])"
                     "(e.getBoundingClientRect())])")
        at = dict((name, where) for name, where in at)
        self.assertEqual(at["activityBtn"][0], at["errorsBtn"][0], "next to Errors, on the links' line")
        self.assertLess(at["activityBtn"][1], at["errorsBtn"][1], "before it")
        page.js("$('activityBtn').focus()")
        page.key("Enter", 13)
        page.wait("logSheet.tab() === 'activity' && logSheet.shown() && document.querySelectorAll('#actList .item').length === 20")
        self.assertEqual(page.js("document.activeElement.id"), "logsTitle", "the Logs sheet's title")
        self.assertEqual(page.js("[...document.querySelectorAll('#actModels .mwline')].map(l => [...l.children].map(c => c.textContent))"),
                         [["Full review of others' PRs · Opus · high effort", "1 pass"],
                          ["Your private recheck · Sonnet", "1 pass · 2 new findings a pass"]],
                         "the numbers of the week per kind and model, over the list")
        rows = page.js(self.ACTS)
        self.assertEqual(rows[:2], ["api #214 review pass running (session 5e55a0b1)", "api #214 review pass done at 2140000"])
        self.assertEqual(page.js("$('actFoot').textContent"), "37 actions · newest first", "the foot, as the other tabs'")
        self.assertIn("web #80 held: checks ran on old main", rows)
        link = page.js("[...document.querySelectorAll('#actList a.item')].find(a => a.textContent.includes('web #80 held')).href")
        self.assertEqual(link, "https://github.com/acme/web/pull/80")
        self.assertEqual(page.js("[...document.querySelectorAll('#actPager .nums button')].map(b => b.textContent)"), ["1", "2"])
        self.assertTrue(page.js("$('actPager').compareDocumentPosition($('actList')) & Node.DOCUMENT_POSITION_FOLLOWING"
                                " && $('actPager').getBoundingClientRect().bottom <= $('actList').getBoundingClientRect().top"),
                        "the pager sits on top of the list")
        page.js("document.querySelector('#actPager [data-act-page=\"next\"]').focus()")
        page.key("Enter", 13)
        page.wait("activityTab.data().page === 2")
        self.assertEqual(page.js("document.querySelectorAll('#actList .item').length"), 17)
        self.assertEqual(page.js(self.ACTS)[-1], "api #300 unblocked by you", "the oldest last")
        self.assertEqual(page.js("[document.activeElement.dataset.actPage, document.activeElement.textContent]"),
                         ["2", "2"], "Next is off on the last page: the keyboard stays on the pager")
        self.assertEqual(page.js("dropdown.choices($('actKind')).map(o => o.label)"),
                         ["All", "Old Stale-main guard (30)", "Review passes (7)", "Updates (0)", "Settings changed (0)"])

        def choose(select, value):
            page.js(f"$('{select}').value = '{value}'; $('{select}').dispatchEvent(new Event('change'))")
            page.wait(f"activityTab.data().page === 1 && (!'{value}' || activityTab.data().items.every(i => i.kind === '{value}'"
                      f" || i.repo === '{value}'))")
            return page.js(self.ACTS)
        self.assertEqual(choose("actKind", "guard")[:5], ["web #80 held: checks ran on old main",
                                                         "api #205 released: checks now on latest main",
                                                         "api #205 held: checks ran on old main",
                                                         "web #74 released: checks now on latest main", "web #74 held: conflicts with main"])
        self.assertEqual(choose("actRepo", "web"), ["web #80 held: checks ran on old main",
                                                    "web #74 released: checks now on latest main", "web #74 held: conflicts with main"])
        self.assertEqual(page.js("$('actFoot').textContent"), "37 actions · newest first", "all of them, as Events' foot")
        self.assertTrue(page.js("document.getElementById('actPager').hidden"))
        choose("actKind", "config")
        self.assertEqual(page.js("$('actList').textContent.trim()"), "Nothing matches these filters.")
        choose("actRepo", "")
        self.assertTrue(page.js("(async () => { const c = (await (await fetch('/api/config' + Q)).json()).config;"
                                " return (await post('/api/config', {config: Object.assign(c, {title: 'Other title'})})).ok; })()"),
                        "a Settings save")
        page.js("load()")                                   # the open panel follows a read of the page
        page.wait("document.querySelectorAll('#actList .item').length === 1")
        self.assertEqual(page.js(self.ACTS), ["Settings changed: title: Test PR watch → Other title (dashboard: Settings)"])
        page.click("#actList [data-act-open='settings']")   # a change of Settings opens them
        page.wait("$('settings').classList.contains('open') && !logSheet.shown()")
        page.js("closeSettings()")
        page.click("#activityBtn")
        page.wait("logSheet.shown() && logSheet.tab() === 'activity'")
        page.key("Escape", 27)
        page.wait("!logSheet.shown()")
        self.assertEqual(page.js("document.activeElement.id"), "activityBtn", "the focus goes back")
        self.assertEqual(page.errors(), [])

    def test_the_activity_panel_is_readable_in_every_theme(self):
        page, _ = self.activity_page()
        page.click("#activityBtn")
        page.wait("document.querySelectorAll('#actList .item').length === 20")
        seen = ("[...document.querySelectorAll('#actList .what, #actList .when, #actPager button:not(:disabled), #logsPath,"
                " #logs-activity label, #logs-activity .ddbox, #logsTitle, #logsClose, .ltabs [role=tab], #activityBtn')].map(e => { let under = e;"
                " while (getComputedStyle(under).backgroundColor === 'rgba(0, 0, 0, 0)') under = under.parentElement;"
                " return [e.className || e.id || e.tagName, e.textContent.trim().slice(0, 30), getComputedStyle(e).color,"
                " getComputedStyle(under).backgroundColor]; })")
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            found = page.js(seen)
            self.assertGreater(len(found), 40)
            for name, text, colour, under in found:
                with self.subTest(theme=theme, element=name, text=text):
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        self.assertEqual(page.errors(), [])

    def test_the_pages_work_with_browser_storage_off(self):
        page = self.page(before=STORAGE_OFF)
        self.assertEqual(page.js("(() => { try { localStorage; return 'reachable'; } catch (e) { return 'throws'; } })()"), "throws")
        self.assertEqual(page.js("[themeChoice(), document.documentElement.dataset.theme === themeShown('auto')]"), ["auto", True])
        page.click("#themeBtn")
        page.click('#themeMenu [data-theme-pick="dark"]')
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "dark")
        self.assertTrue(self.box.wait_for(lambda: self.ui() == {"theme": "dark"}, timeout=10), "pr-watch keeps it")
        self.assertFalse(page.js("document.querySelector('#toast.show') !== null"))
        page.click('#pager [data-page="next"]')           # the rest of the page still works
        self.assertEqual(page.js("document.querySelector('#pager [aria-current=\"page\"]').textContent"), "2")
        setup = self.page(f"{self.base}/setup?t={self.token}", before=STORAGE_OFF,
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        self.assertEqual(setup.js("document.documentElement.dataset.theme"), "dark", "the theme pr-watch keeps")
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_the_theme_kept_by_pr_watch_wins_and_open_pages_follow_it(self):
        """The maintainer: "when I restarted my theme was back to dark". The page's storage belongs to its port; the
        theme pr-watch keeps is in every page before it paints, a theme only in this browser moves to pr-watch once,
        and a theme chosen in another page (the panel, the phone) shows at the next read."""
        page = self.page(before="localStorage.setItem('prwatch.theme', 'ocean')")   # from before pr-watch kept it
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "ocean")
        self.assertTrue(self.box.wait_for(lambda: self.ui() == {"theme": "ocean"}, timeout=10), "moved to pr-watch")
        other = self.page(before="localStorage.setItem('prwatch.theme', 'steampunk')")   # another port's storage
        self.assertEqual(other.js("[document.documentElement.dataset.theme, localStorage.getItem('prwatch.theme')]"),
                         ["ocean", "ocean"], "pr-watch's wins; the browser's copy follows")
        with open(os.path.join(self.box.state, "ui.json"), "w") as out:   # chosen in another page meanwhile
            json.dump({"theme": "cosmic"}, out)
        page.js("load(); 0")
        page.wait("document.documentElement.dataset.theme === 'cosmic'")
        self.assertEqual(page.js("$('themeBtn').title"), "Theme: Cosmic")
        self.assertEqual(self.ui(), {"theme": "cosmic"})
        page.js("pickTheme('light'); 0")                  # an answer asked before a pick does not undo it
        self.assertEqual(page.js("[themeFollow({theme: 'cosmic'}, Date.now() - 1000), document.documentElement.dataset.theme]"),
                         [False, "light"])
        self.assertTrue(self.box.wait_for(lambda: self.ui() == {"theme": "light"}, timeout=10))
        page.js("themeSend = () => Promise.resolve({ok: false}); pickTheme('spring'); 0")   # pr-watch could not keep it
        self.assertEqual(page.wait("document.querySelector('#toast.show') && $('toastText').textContent"),
                         "Spring on this page only: pr-watch could not keep it")
        self.assertEqual(page.js("[themeFollow({theme: 'light'}, Date.now() + 1000), document.documentElement.dataset.theme]"),
                         [False, "spring"], "this page stays on it, not flipped back at the next read")
        self.assertEqual(page.errors() + other.errors(), [])

    def test_reduce_animations_follows_macos_until_set_and_is_kept(self):
        """The maintainer, 2026-10-22: "let's have a reduce animations toggle for dashboard". Not set, the page follows
        macOS's Reduce motion (the test browser forces it on); the switch in Settings > General keeps its choice in
        ui.json beside the theme, over macOS's, and makes no Save."""
        page = self.page(self.url + "#settings/general", ready="!!document.getElementById('motionField')")
        self.assertEqual(page.js("document.documentElement.dataset.motion"), "reduce", "not set: macOS's")
        self.assertEqual(page.js("[document.getElementById('themeField').nextElementSibling.id,"
                                 " document.getElementById('motionOn').checked]"), ["motionField", True])
        page.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-motion", "value": "no-preference"}]})
        page.wait("document.documentElement.dataset.motion === 'full' && !document.getElementById('motionOn').checked")   # macOS switched
        page.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-motion", "value": "reduce"}]})
        page.wait("document.documentElement.dataset.motion === 'reduce' && document.getElementById('motionOn').checked")
        page.click("#motionOn")
        self.assertEqual(page.js("document.documentElement.dataset.motion"), "full", "Off wins over macOS")
        self.assertTrue(self.box.wait_for(lambda: self.ui() == {"motion": "full"}, timeout=10), "kept by pr-watch")
        self.assertTrue(page.js("document.getElementById('cfgSave').hidden"), "a look: no Save")
        with open(os.path.join(self.box.state, "ui.json"), "w") as out:   # chosen in another page meanwhile
            json.dump({"motion": "reduce"}, out)
        page.js("load(); 0")
        page.wait("document.documentElement.dataset.motion === 'reduce' && document.getElementById('motionOn').checked")
        page.js("themeSend = () => Promise.resolve({ok: false}); 0")   # pr-watch could not keep it: said, this page stays on it
        page.click("#motionOn")
        self.assertEqual(page.wait("document.querySelector('#toast.show') && $('toastText').textContent"),
                         "Reduce animations off on this page only: pr-watch could not keep it")
        self.assertEqual(page.errors(), [])

    def test_the_clock_writes_an_age_only_when_it_changed(self):
        page = self.page()
        counts = page.js("['[data-at]', '.age[data-age]'].map(q => document.querySelectorAll(q).length)")
        self.assertTrue(all(counts), f"a page with each kind of age: {counts}")
        watch = "[data-at], .age[data-age], [data-quiet], [data-minequiet], [data-tick]"
        page.js("window.writes = new MutationObserver(() => 0);"
                f" document.querySelectorAll('{watch}').forEach(el => writes.observe(el, {{childList: true, characterData: true, subtree: true}})); 0")
        page.js("tickAges(); tickAges(); tickAges(); 0")
        self.assertEqual(page.js("writes.takeRecords().length"), 0, "no age changed in 3 ticks: nothing written")
        self.assertEqual(page.errors(), [])

    def test_every_theme_shows_dialogs_and_focus_rings(self):
        colour = "(v => { const e = document.createElement('i'); e.style.color = `var(${v})`; document.body.append(e);" \
                 " const c = getComputedStyle(e).color; e.remove(); return c; })"
        for theme in THEMES:
            with self.subTest(theme=theme):
                page = self.page(f"{self.url}&theme={theme}")
                self.assertEqual(page.js("document.documentElement.dataset.theme"), theme)
                page.click("#powerBtn")                   # "Shut down PR Watch?" asks first
                page.wait("document.getElementById('dialog').classList.contains('open')")
                self.assertEqual(page.js("getComputedStyle(document.querySelector('.dialog .box')).backgroundColor"),
                                 page.js(f"{colour}('--panel')"))
                page.key("Tab", 9)                        # keyboard focus inside the dialog: a visible ring
                ring = page.js("(() => { const s = getComputedStyle(document.activeElement);"
                               " return [s.outlineStyle, s.outlineColor, !!document.activeElement.closest('#dialog')]; })()")
                self.assertEqual(ring, ["solid", page.js(f"{colour}('--focus')"), True])
                setup = self.page(f"{self.base}/setup?t={self.token}&theme={theme}",
                                  ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
                self.assertEqual(setup.js("document.documentElement.dataset.theme"), theme)
                self.assertEqual(setup.js("getComputedStyle(document.querySelector('.card')).backgroundColor"),
                                 setup.js(f"{colour}('--panel')"))
                self.assertEqual(page.errors() + setup.errors(), [])

    def test_red_buttons_look_like_power_in_every_theme(self):
        """Item: "this shut down should have the same style as the power off button". Every button.danger (Shut down,
        Stop, Quit, Delete…) has Power's red words, soft red fill and red border; a link button and the panel's red
        question rows keep their own look (no fill)."""
        look = "(e => { const s = getComputedStyle(e); return [s.color, s.backgroundColor, s.borderTopColor]; })"
        made = "((cls, inside = document.body) => { const b = document.createElement('button'); b.className = cls;" \
               " b.textContent = 'Shut down'; inside.append(b); return b; })"
        # the panel's question box, where its red rows live
        ask = "document.body.appendChild(Object.assign(document.createElement('div'), {className: 'pask'}))"
        page = self.page()
        for theme in THEMES:
            with self.subTest(theme=theme):
                page.js(f"document.documentElement.dataset.theme = '{theme}'")
                power = page.js(f"{look}($('powerBtn'))")
                self.assertNotEqual(power[1], "rgba(0, 0, 0, 0)")
                self.assertEqual(page.js(f"{look}({made}('danger'))"), power)
                self.assertEqual(page.js(f"{look}({made}('linkbtn danger'))")[1], "rgba(0, 0, 0, 0)")
                self.assertEqual(page.js(f"{look}({made}('mi danger', {ask}))")[1], "rgba(0, 0, 0, 0)")
        setup = self.page(f"{self.base}/setup?t={self.token}&theme={THEMES[-1]}",
                          ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        self.assertEqual(setup.js(f"{look}({made}('danger'))"), power)   # the setup's dialogs too, in the last theme
        self.assertEqual(page.errors() + setup.errors(), [])

    # ---------- the header with an update waiting ----------

    # the watch owner under the title, as the status sends it: nobody, a live session (the widest line), and one
    # whose heartbeat stopped yesterday: "Nobody is watching", then "(last seen <day> <time>)" on a line of its own,
    # so the title box has three lines (the tallest)
    OWNERS = {"nobody": "null",
              "watched": "{session: '5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b', pid: 4242,"
                         " heartbeat: new Date().toISOString(), live: true}",
              "last seen": "{session: '5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b', pid: 4242,"
                           " heartbeat: new Date(Date.now() - 86400000).toISOString(), live: false}"}

    def header_page(self):
        """The dashboard with its chip held at a long, everyday text (it changes every second otherwise; the countdown
        is its tail, as renderChip draws it: the first part to go when the header lacks room), version v1.10.0+12 (a
        copy of main, 12 commits after release v1.10.0: the widest version) with auto-update on and no update waiting (an
        offer shows the button with auto-update on when the copy is ahead of its branch: it cannot install by itself),
        nobody watching, and two functions: one sets the release the Update button offers (None: no button), whether
        auto-update is on and the version here, the other the watch owner (a name in OWNERS), as the status would; a
        read of the page keeps both. The second checks the owner line."""
        page = self.page()
        page.js("$('chipText').textContent = 'OK · 12 min ago'; $('chipNext').textContent = 'next in 45 s';"
                " $('chipNext').className = 'next tail'; renderChip = () => {}; window.offer = null; window.auto = true;"
                " window.version = 'v1.10.0+12';"
                " (plain => { renderVersion = function () { state.update = Object.assign({}, state.update,"
                " {version: window.version, release: window.version.split('+')[0], localShort: 'abc1234',"
                " localDate: new Date().toISOString(), newVersion: window.offer, behind: window.offer ? 3 : 0,"
                " ahead: window.offer ? 1 : 0, dirty: [], autoUpdate: window.auto}); plain(); }; })(renderVersion); renderVersion();"
                " window.owner = null; (plain => { renderHeader = function () { state.watchOwner = window.owner; plain(); };"
                " })(renderHeader); renderHeader();")

        def watched(owner):
            text, lines = page.js(f"window.owner = {self.OWNERS[owner]}; renderHeader();"
                                  " (o => [o.textContent, Math.round(o.getBoundingClientRect().height"
                                  " / parseFloat(getComputedStyle(o).lineHeight))])($('owner'))")
            expected = {"nobody": r"Nobody is watching", "watched": r"Watched by session 5e55a0b1",
                        "last seen": r"Nobody is watching\n\(last seen (.+ )?\d\d:\d\d.*\)"}[owner]
            self.assertRegex(text, f"^{expected}$")
            self.assertEqual(lines, 2 if owner == "last seen" else 1, f"lines in {text!r}")
        return page, (lambda offer="v1.11.0", auto=True, version="v1.10.0+12": page.js(
            f"window.offer = {json.dumps(offer)}; window.auto = {str(auto).lower()}; window.version = '{version}';"
            " renderVersion()")), watched

    def header_at(self, page, width):
        """The header in a window that wide: its height, and its rows top to bottom. A row is the visible items
        whose middles are level within 2 px (they are centred, so their tops differ by their heights): the title box,
        the status, the right-hand group and each thing in it, by id or class, each with its box [left, top, width,
        height]. Checks that none of them overlap and nothing scrolls sideways."""
        page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1,
                                                         "mobile": False})
        # the page's resize handlers (headerfit) run a frame later: under load a measurement could come first
        page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        height, rows, overlaps, scroll = page.js(
            "(() => { const h = document.querySelector('header'), rows = [], seen = [], overlaps = [];"
            " for (const e of h.querySelectorAll(':scope > *, .hright > *')) {"
            " const b = e.getBoundingClientRect(), mid = b.top + b.height / 2, name = e.id || e.className;"
            " if (!b.width) continue;"
            " if (!e.classList.contains('hright')) { for (const [other, o] of seen) if (b.left < o.right && o.left < b.right"
            " && b.top < o.bottom && o.top < b.bottom) overlaps.push(name + ' on ' + other); seen.push([name, b]); }"
            " const box = [b.left, b.top, b.width, b.height].map(Math.round), row = rows.find(r => Math.abs(r.mid - mid) <= 2);"
            " if (row) row.items[name] = box; else rows.push({mid, items: {[name]: box}}); }"
            " return [h.getBoundingClientRect().height, rows.sort((a, b) => a.mid - b.mid).map(r => r.items), overlaps,"
            " document.documentElement.scrollWidth - document.documentElement.clientWidth]; })()")
        self.assertEqual(overlaps, [], f"at {width} px")
        self.assertEqual(scroll, 0, f"sideways scroll at {width} px")
        return height, rows

    # the header's parts in page order: the title box, the status, Check now and the interval; then the right-hand
    # group (hright) and its parts: the buttons, the thin line and Power last
    FIRST = ["titlebox", "chip", "controls"]
    RIGHT = ["updBtn", "versionBtn", "coffeeBtn", "themepick", "bellBox", "gearBtn", "sep powsep", "powerBtn"]

    @staticmethod
    def room(page, classes=None):
        """The room the header's row has left: before the right-hand group's first part (they sit at its right end);
        Needs you, empty, has no width but takes its gap. classes: the header's for the moment of measuring."""
        return page.js("(h => { const had = h.className, g = h.querySelector('.hright');"
                       f" h.className = {json.dumps(classes)} ?? had;"
                       " const room = g.firstElementChild.getBoundingClientRect().left - g.getBoundingClientRect().left;"
                       " h.className = had; return room; })(document.querySelector('header'))")

    def two_rows(self, page):
        """At 700 px with the Update button shown the header wraps, even with every button's icon alone: the title box
        and the status, then the right-hand group last, from the header's left edge to its right. Check now and the
        interval (with "between checks" beside it) stay after the status, or lead the right-hand row, or take a row of
        their own between the two when the group is full (the Update button shown): two rows or three.
        Power is last, at the right edge; from Update to Settings the buttons sit the group's gap apart, packed at the
        right, but for their own margins (look A sets the version and the coffee apart); the thin line before Power is
        left out of those gaps and sits midway between Settings and Power. Returns the rows."""
        height, rows = self.header_at(page, 700)
        names = [list(row) for row in rows]
        self.assertIn(len(rows), (2, 3), names)
        self.assertEqual(sum(names, []), self.FIRST + ["hright"] + self.RIGHT, "every part, in page order")
        self.assertEqual(names[0][:2], ["titlebox", "chip"], names)
        self.assertIn("hright", names[-1], "the group whole on the last row")
        header = page.js("(b => [b.left, b.width].map(Math.round))(document.querySelector('header').getBoundingClientRect())")
        self.assertEqual(min(box[0] for box in rows[-1].values()), header[0], "the last row starts at the left edge")
        power = rows[-1]["powerBtn"]
        self.assertLessEqual(abs(power[0] + power[2] - (header[0] + header[1])), 1, "Power last, at the right edge")
        margins = page.js("Object.fromEntries([...document.querySelectorAll('header .hright > *')].map(e =>"
                          " [e.id || e.className, (s => [s.marginLeft, s.marginRight].map(parseFloat))(getComputedStyle(e))]))")
        # from Update: Needs you, empty, before it takes a gap of its own
        buttons = self.RIGHT[self.RIGHT.index("updBtn"):self.RIGHT.index("sep powsep")]
        gap = page.js("parseFloat(getComputedStyle(document.querySelector('header .hright')).columnGap)")
        gaps = [rows[-1][b][0] - rows[-1][a][0] - rows[-1][a][2] - margins[a][1] - margins[b][0]
                for a, b in zip(buttons, buttons[1:])]
        self.assertLessEqual(max(abs(g - gap) for g in gaps), 1, f"packed at the right, {gap} px apart: {gaps}")
        gear, line = rows[-1]["gearBtn"], rows[-1]["sep powsep"]
        before, after = line[0] - gear[0] - gear[2], power[0] - line[0] - line[2]
        self.assertLessEqual(abs(before - after), 1, f"the line midway between Settings and Power: {before}, {after}")
        return rows

    def test_words_come_back_only_with_room_to_spare_and_never_while_a_check_runs(self):
        """A change inside the header's row (the chip's words) takes Buy me a coffee's words the moment the row would
        break, gives them back only with 32 px to spare (the countdown's digits move nothing) and never while a check
        runs (Check now's short "checking now" moves nothing); words a check took wait for the next resize:
        ui/headerfit/. A status with no tail (as Manual's), so the words are the first to go."""
        page, show_update, watched = self.header_page()
        watched("nobody")
        show_update(None)
        page.js("$('chipNext').textContent = ''")
        self.header_at(page, 1240)                        # the page's widest
        room, base = self.room(page), page.js("$('chipText').getBoundingClientRect().width")   # with the words
        self.assertGreater(room, 80, "a wide window has room")
        self.assertEqual(page.js(self.WORDS)[0][0], True)

        def cup(wider, checking=False):                   # the chip's words that much wider; checking: a check runs
            return page.js(f"$('ring').classList.toggle('checking', {str(checking).lower()});"
                           f" $('chipText').style.minWidth = '{base + wider}px';"
                           " new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() =>"
                           " requestAnimationFrame(done)))).then(() => document.querySelector('header').classList.contains('cup'))")
        self.assertTrue(cup(room + 1), "a px past the room: the cup alone, on one row")
        self.assertEqual(len(self.header_at(page, 1240)[1]), 1)
        self.assertTrue(cup(room - 16), "the words would leave 16 px: they wait")
        self.assertFalse(cup(room - 48), "48 px left with them: the words come back")
        self.assertTrue(cup(room + 1))
        self.assertTrue(cup(0, checking=True), "a check runs: its short words give no room back")
        self.assertFalse(cup(1), "the check ended: the words come back")
        self.assertTrue(cup(room + 1, checking=True), "a check's longer words (Manual, GitHub down): the cup alone")
        self.assertTrue(cup(0), "the check ended: the cup stays, so Check now moves the header once, not twice")
        self.header_at(page, 1239)                        # the header a px narrower: measured afresh
        self.assertEqual(page.js(self.WORDS)[0][0], True, "a resize gives them back")
        self.assertEqual(page.errors(), [])

    def test_a_check_drops_its_status_tail_before_any_button_moves(self):
        """The maintainer (2026-10-09, a window about 1000 px wide, the buttons on a second row while a check ran):
        "header breaks again when checks are done". Where the idle header is one row with all its words, a check keeps
        it one row: "· again right after" goes, no right-hand button moves, and the whole idle status comes back; at
        the page's widest nothing goes. Where even the idle header with every part gone is two rows, a check's shorter
        words keep it two rows: the buttons never jump with each check. ui/headerfit/."""
        page, show_update, watched = self.header_page()
        watched("nobody")
        show_update(None)
        idle = ("$('ring').classList.remove('checking'); $('chipText').textContent = 'OK · 12 min ago';"
                " $('chipNext').textContent = 'next in 45 s'")
        again = ("$('ring').classList.add('checking'); $('chipNext').textContent = '';"   # as renderChip draws them
                 " $('chipText').innerHTML = 'checking now<span class=\"tail\"> · again right after</span>'")
        checking = "$('ring').classList.add('checking'); $('chipNext').textContent = ''; $('chipText').textContent = 'checking now'"
        right = lambda rows: {name: rows[0].get(name) for name in self.RIGHT}   # the right-hand buttons' boxes

        def look(chip, width):
            """The header in a window that wide once the chip says that: its rows, its classes, and each tail with
            its words and whether it shows"""
            page.js(chip)
            rows = self.header_at(page, width)[1]
            classes, tails = page.js("[document.querySelector('header').className, [...document.querySelectorAll('#chip .tail')]"
                                     ".filter(e => e.textContent).map(e => [e.textContent, e.getClientRects().length > 0])]")
            return rows, [len(rows), sorted(classes.split()), tails]

        whole = [["next in 45 s", True]]
        self.assertEqual(look(idle, 1240)[1], [1, [], whole], "the page's widest: all of it")
        self.assertEqual(look(again, 1240)[1], [1, [], [[" · again right after", True]]], "a check too")
        # the window where the idle row has about 14 px to spare (the maintainer's narrower header: about 1000 px):
        # more than the 8 the tail comes back with, less than the 22 "· again right after" adds
        page.js(idle)
        width = 1240 - int(self.room(page)) + 14
        rows, said = look(idle, width)
        self.assertEqual(said, [1, [], whole], f"{width} px: all of it, on one row")
        before = right(rows)
        rows, said = look(again, width)
        self.assertEqual(said, [1, ["short"], [[" · again right after", False]]],
                         "a check's longer words: its tail goes, the header stays one row")
        self.assertEqual(right(rows), before, "no right-hand button moves")
        rows, said = look(idle, width)
        self.assertEqual(said, [1, [], whole], "the check ended: all of it again")
        self.assertEqual(right(rows), before)
        # an idle status 50 px wider, and the window where its header with every part gone lacks about 6 px: two rows,
        # the whole status; there "checking now", over 50 px narrower, would fit one row with room to spare
        text = page.js("$('chipText').getBoundingClientRect().width")
        wide = idle + f"; $('chipText').style.minWidth = '{text + 50}px'"
        page.js(wide)
        width -= int(self.room(page, "short cup updicon")) + 6
        self.assertEqual(look(wide, width)[1], [2, ["cup", "updicon"], whole], f"{width} px: two rows")
        self.assertEqual(look(checking + "; $('chipText').style.minWidth = ''", width)[1][:2], [2, ["cup", "updicon"]],
                         "a check's shorter words: still two rows")
        self.assertEqual(look(wide, width)[1], [2, ["cup", "updicon"], whole], "the check ended: as before it")
        self.assertEqual(page.errors(), [])

    def accessible(self, page, selector):
        """What a screen reader says for an element: the name and then the description (None: no description)
        Chrome's accessibility tree gives it."""
        root = page.call("DOM.getDocument")["root"]["nodeId"]
        node = page.call("DOM.querySelector", {"nodeId": root, "selector": selector})["nodeId"]
        ax = page.call("Accessibility.getPartialAXTree", {"nodeId": node, "fetchRelatives": False})["nodes"][0]
        return ax["name"]["value"], ax.get("description", {}).get("value")

    # Buy me a coffee's and Update's words: [shown, shown], then whether the header would be one row (every part's
    # middle level) with all the words, and with Update's alone: ui/headerfit/'s classes off a moment, put back at once
    WORDS = ("(() => { const h = document.querySelector('header'), had = h.className,"
             " shown = id => (e => !!e && getComputedStyle(e).display !== 'none')(document.querySelector(`#${id} span`)),"
             " level = () => { const mids = [...h.querySelectorAll(':scope > *, .hright > *')].map(e => e.getBoundingClientRect())"
             ".filter(b => b.width).map(b => b.top + b.height / 2); return Math.max(...mids) - Math.min(...mids) <= 2; },"
             " words = [shown('coffeeBtn'), shown('updBtn')];"
             " h.classList.remove('cup', 'updicon'); const all = level(); h.classList.add('cup'); const update = level();"
             " h.className = had; return [words, [all, update]]; })()")

    def test_the_header_keeps_to_one_line_with_an_update_waiting(self):
        page, show_update, watched = self.header_page()
        # a sky theme; with the widest owner line and version one line from 1100 px up, 1240 with an update waiting
        # (measured 2026-10-26, since "between checks" sits beside the picker; the maintainer's own, narrower header fits)
        page.js("applyTheme('cosmic')")
        for owner in self.OWNERS:                         # the owner line makes the title box wider, or taller
            watched(owner)
            show_update(None)
            before = {}
            for width in (1100, 1239, 1240, 1440):
                before[width] = self.header_at(page, width)
                (coffee, _), (fits, _) = page.js(self.WORDS)
                with self.subTest(owner=owner, width=width):
                    self.assertEqual(len(before[width][1]), 1, "no update: one line")
                    self.assertEqual(coffee, fits, "Buy me a coffee's words whenever they fit on the one row")
                    if width >= 1239:                     # the page's widest: the header has room for them
                        self.assertTrue(coffee, "a wide window: the words")
            self.assertEqual(page.js("document.getElementById('updBtn').getClientRects().length"), 0)
            narrow = self.header_at(page, 700)[1][0]
            show_update()
            for width in (1240, 1440):
                height, rows = self.header_at(page, width)
                words, fits = page.js(self.WORDS)
                with self.subTest(owner=owner, width=width):
                    self.assertEqual([list(row) for row in rows], [self.FIRST + ["hright"] + self.RIGHT], "one line")
                    self.assertEqual(height, before[width][0], "as tall as without the Update button")
                    self.assertEqual(words, fits, "each button's words whenever they fit, Buy me a coffee's go first")
                    if width >= 1440:                     # room to spare: the countdown goes, the words stay
                        self.assertEqual(words, [True, True], "room for both: the words, also with an update waiting")
            with self.subTest(owner=owner, width=700):  # not one row even with the icons: the icons alone
                rows = self.two_rows(page)
                self.assertEqual(rows[0], {name: narrow[name] for name in rows[0]}, "the first row as it was")
                self.assertEqual(page.js(self.WORDS)[0], [False, False], "the cup and the arrow alone")
                self.assertEqual(self.accessible(page, "#updBtn"), ("Update", "A new version is available: v1.11.0"))
                self.assertEqual(self.accessible(page, "#coffeeBtn")[0], support_file()["label"])
                self.assertTrue(page.js("$('coffeeBtn').title").startswith(support_file()["label"]), "the hover keeps the label")
        theme, gear = page.js("['themeBtn', 'gearBtn'].map(id => (b => [b.width, b.height])(document.getElementById(id)"
                              ".getBoundingClientRect()))")
        self.assertLessEqual(abs(theme[0] - theme[1]), 0.5, f"the theme button is round: {theme}")
        self.assertLessEqual(abs(theme[1] - gear[1]), 1, f"as tall as Settings: {theme}, {gear}")
        self.assertLessEqual(abs(gear[0] - gear[1]), 0.5, f"the gear alone is round: {gear}")
        self.assertEqual(self.accessible(page, "#gearBtn"), ("Settings", "Settings: everything in config.json"))
        # short on screen, the whole sentence in the tooltip: a screen reader says the text, then the tooltip, once
        self.assertEqual(page.js("document.getElementById('updBtn').title"), "A new version is available: v1.11.0")
        self.assertEqual(self.accessible(page, "#updBtn"), ("Update", "A new version is available: v1.11.0"))
        name, tooltip = self.accessible(page, "#versionBtn")
        self.assertEqual(name, "v1.10.0+12")
        self.assertRegex(tooltip, r"^What's new in version v1.10.0\+12 \(commit abc1234\) from .+ · auto-update on$")
        self.assertEqual(page.js("document.getElementById('versionBtn').title"), tooltip)
        self.assertEqual(self.accessible(page, "#coffeeBtn")[0], support_file()["label"], "the cup alone keeps its name")
        show_update(version="v1.10.0")                    # a release: its tag alone, no commit
        self.assertEqual(self.accessible(page, "#versionBtn")[0], "v1.10.0")
        self.assertRegex(page.js("document.getElementById('versionBtn').title"), r"^What's new in version v1.10.0 from ")
        show_update(auto=False)                           # no dot and no "auto-update on" while it is off
        self.assertIsNone(page.js("document.querySelector('#versionBtn .auto')"))
        self.assertNotIn("auto-update", page.js("document.getElementById('versionBtn').title"))
        title = page.js("state.update.betas = ['v1.11.0']; window.offer = 'v1.11.0'; renderVersion();"   # Beta updates on
                        " document.getElementById('updBtn').title")
        self.assertEqual(title, "A new version is available: v1.11.0 beta")
        self.assertEqual(page.js("[whatsNew.named('v1.11.0', ['v1.11.0']), whatsNew.named('v1.10.0', ['v1.11.0']),"
                                 " whatsNew.named('v1.10.0')]"), ["v1.11.0 beta", "v1.10.0", "v1.10.0"])
        self.assertEqual(page.errors(), [])

    # the chip's longest everyday texts: 30m and 1h count down in minutes; Manual has its hand and "OK · 14 h ago";
    # "· again right after" is its tail, as renderChip draws it
    LONG_CHIPS = {"30m": ("OK · 12 min ago", "next in 18 min", ""),
                  "again": ('checking now<span class="tail"> · again right after</span>', "", ""),
                  "offline": ("Can't reach GitHub · VPN?", "", "")}
    MANUAL_CHIP = {"manual": ("OK · 14 h ago", "", " manual")}
    # the narrowest window where a status and an update offer fit one line, when not 1100 px: "Can't reach GitHub ·
    # VPN?" needs 1120, with the Update button 1170 (measured 2026-10-26, with "between checks" beside the picker)
    ONE_LINE_FROM = {("30m", "v1.11.0"): 1110, ("offline", None): 1120, ("offline", "v1.11.0"): 1170}

    def one_line_with(self, chips):
        """Next to the widest owner line and the widest version (v1.10.0+12), with and without an update waiting:
        each status keeps the header one line from 1100 px up, or from the width ONE_LINE_FROM names."""
        page, show_update, watched = self.header_page()
        page.js("applyTheme('cosmic')")
        watched("watched")
        for chip, (text, left, manual) in chips.items():
            page.js(f"$('chipText').innerHTML = {json.dumps(text)}; $('chipNext').textContent = '{left}';"
                    f" $('chip').className = 'chip green{manual}'")
            for offer in (None, "v1.11.0"):
                show_update(offer)
                for width in (self.ONE_LINE_FROM.get((chip, offer), 1100), 1240, 1440):
                    with self.subTest(chip=chip, update=offer, width=width):
                        self.assertEqual(len(self.header_at(page, width)[1]), 1, "one line")
        self.assertEqual(page.errors(), [])

    def test_the_header_keeps_to_one_line_with_the_longest_chips(self):
        self.one_line_with(self.LONG_CHIPS)

    def test_the_header_keeps_to_one_line_with_the_manual_status(self):
        """The maintainer, 2026-10-10: "press check now seems redundant, I mean look at this [OK · 52 s ago] this has
        just OK and a timer". Manual's status is the last check's result and age, as in every mode, so the header keeps
        one row (specs/manual-status-accepted.png)."""
        self.one_line_with(self.MANUAL_CHIP)

    def test_the_wrapped_header_works_in_every_theme(self):
        """At 700 px with an update waiting, in each theme and with each owner line: the same two rows (two_rows);
        Ocean Breeze's band grows under the second row, the title and the owner line white on it; Steampunk's trim
        stays on the header's bottom edge."""
        page, show_update, watched = self.header_page()
        show_update()
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            for owner in self.OWNERS:
                watched(owner)
                with self.subTest(theme=theme, owner=owner):
                    self.two_rows(page)
                    bottom = page.js("Math.floor(document.querySelector('header').getBoundingClientRect().bottom)")
                    if theme == "ocean":                  # the band's left colour down to the second row
                        seen = pixel(page, 2, bottom - 4)
                        self.assertLessEqual(max(abs(a - b) for a, b in zip(rgb(seen), rgb(band()[0]))), 16, seen)
                        self.assertEqual(page.js("['title', 'owner'].map(id => getComputedStyle(document.getElementById(id))"
                                                 ".color)"), ["rgb(255, 255, 255)"] * 2)
                    if theme == "steampunk":              # its 1 px line ends where the header ends
                        trim = page.js("(h => parseFloat(getComputedStyle(h, '::after').top) + 1 - h.getBoundingClientRect()"
                                       ".height)(document.querySelector('header'))")
                        self.assertLessEqual(abs(trim), 0.5, trim)
        self.assertEqual(page.errors(), [])

    def test_the_auto_update_dot_is_seen_in_every_theme(self):
        """The version shows its release and, while auto-update is on, a dot: in each theme it stands out 3:1 from
        what it sits on (the page, or Ocean Breeze's band), read from the screen."""
        page, show_update, _ = self.header_page()
        show_update()
        self.header_at(page, 1440)
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            x, y, top = page.js("(b => [b.left + b.width / 2, b.top + b.height / 2, b.top].map(Math.round))"
                                "(document.querySelector('#versionBtn .auto').getBoundingClientRect())")
            dot, under = pixel(page, x, y), pixel(page, x, top - 5)
            with self.subTest(theme=theme, dot=dot, on=under):
                self.assertGreaterEqual(contrast(dot, under), 3)
        self.assertEqual(page.errors(), [])

    # ---------- the controls row, and its links in the tabs row ----------

    LINKS = ["logsBtn", "checkUpd", "activityBtn", "sessionsBtn", "errorsBtn"]
    # what the Automatic review group can say: switched off (its hours stay, their state goes), then each state of
    # its hours; as [on, the hours' state]
    AUTO_STATES = {"off": "[false, '']", "all day": "[true, 'all day']", "active now": "[true, 'active now']",
                   "waits until 08:00": "[true, 'waits until 08:00']",
                   "waits until tomorrow 08:00": "[true, 'waits until tomorrow 08:00']"}

    def rows_at(self, page, width):
        """Check now with the picker, the tab bar and the links in a window that wide, each as its lines top to bottom: a line
        is the visible items whose middles are level within 2 px, by id, data-action or class, each with its [left,
        right]. Returns them and the links' right end. Checks nothing scrolls sideways."""
        page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1,
                                                         "mobile": False})
        page.js(f"new Promise(done => {{ const wait = () => innerWidth === {width}"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        rows, right, scroll = page.js(
            "(() => { const lines = selector => { const found = [];"
            " for (const e of document.querySelectorAll(selector)) { const b = e.getBoundingClientRect(), mid = b.top + b.height / 2;"
            " if (!b.width) continue;"
            " const line = found.find(l => Math.abs(l.mid - mid) <= 2), name = e.id || e.dataset.action || e.className;"
            " if (line) line.items[name] = [b.left, b.right].map(Math.round); else found.push({mid, items: {[name]: [b.left, b.right].map(Math.round)}}); }"
            " return found.sort((a, b) => a.mid - b.mid).map(l => l.items); };"
            " return [{controls: lines('.controls > *'), tabs: lines('.tabrow > nav, .tabrow .tab'), links: lines('.grid > .links > *')},"
            " Math.round(document.querySelector('.grid > .links').getBoundingClientRect().right),"
            " document.documentElement.scrollWidth - document.documentElement.clientWidth]; })()")
        self.assertEqual(scroll, 0, f"sideways scroll at {width} px")
        return rows, right

    def test_the_header_is_one_row_ending_with_power(self):
        """Look A (mockups/redesign-rows; the maintainer, 2026-10-08: "I'd go with A"): the header is one row, the
        title, the status after a thin line, Check now and the picker right after it, then the header's buttons and
        Power last at the far right, after a thin line (the maintainer earlier: "move the poweroff button to the
        right"). The status, the version and the icons have no box of their own. The picker is as wide as its value,
        its value alone at the left ("between checks" sits beside it) and a drawn chevron pinned at its right edge (never the ▾
        character). No switch is left there. On a phone Check now and the picker share one line under the status."""
        page = self.page()
        self.assertEqual(page.js("[$('controls').closest('header') !== null, $('powerBtn').closest('header .hright') !== null,"
                                 " $('controls').querySelector('#notifySw, #autoSw, [type=checkbox]:not(#everyMenu *)'),"
                                 " $('everyBtn').textContent.includes('▾'), [...$('controls').children].map(e => e.id)]"),
                         [True, True, None, False, ["runBtn", "everyPick"]], "in the header; no switch; a drawn chevron")
        row = ("(() => { const box = id => $(id).getBoundingClientRect(), mid = id => { const b = box(id); return b.top + b.height / 2; };"
               " const ids = ['chip', 'runBtn', 'everyBtn', 'versionBtn', 'gearBtn', 'powerBtn'], mids = ids.map(mid);"
               " const sep = document.querySelector('header .powsep').getBoundingClientRect();"
               " return [Math.round(Math.max(...mids) - Math.min(...mids)), ['title'].concat(ids).every((id, i, all) => !i"
               " || box(id).left >= box(all[i - 1]).right), Math.round(document.querySelector('header').getBoundingClientRect().right"
               " - box('powerBtn').right), sep.right <= box('powerBtn').left && sep.left >= box('gearBtn').right,"
               " Math.round(sep.height), getComputedStyle($('chip')).borderLeftWidth]; })()")
        self.assertEqual(page.js(row), [0, True, 0, True, 18, "1px"],
                         "one row, left to right, Power at the far right after its thin line; a thin line before the status")
        flat = "['chip', 'gearBtn'].map(id => getComputedStyle($(id)).backgroundColor).concat([getComputedStyle(document.querySelector('#versionBtn .sha')).backgroundColor])"
        self.assertEqual(page.js(flat), ["rgba(0, 0, 0, 0)"] * 3, "no box around the status, the icons or the version; Power keeps its soft red")
        chevron = ("(b => { const r = b.getBoundingClientRect(), c = b.querySelector('svg.pchev').getBoundingClientRect();"
                   " return [Math.round(r.width), Math.round(r.right - c.right), getComputedStyle(b).textAlign]; })($('everyBtn'))")
        self.assertEqual(page.js(chevron), [64, 11, "left"])
        page.js("state.watcher.interval = 3600; renderHeader(); 0")
        self.assertEqual(page.js(chevron)[:2], [60, 11], "the width of another interval's value, the same chevron")
        rows, _ = self.rows_at(page, 390)
        phone = ("(() => { const b = id => $(id).getBoundingClientRect();"
                 " return [Math.abs((b('runBtn').top + b('runBtn').bottom) / 2 - (b('everyBtn').top + b('everyBtn').bottom) / 2) <= 2,"
                 " b('runBtn').top >= b('chip').bottom]; })()")
        self.assertEqual((len(rows["controls"]), page.js(phone)), (1, [True, True]), "a phone: one line under the status")
        self.assertEqual(page.errors(), [])

    def test_the_tab_bar_fills_the_main_column_and_the_links_top_the_side_column(self):
        """The tab bar sits in the main column and fills its width (the tabs at their own width); the links (Logs,
        Check for updates, Activity, Sessions, Errors) are at the top of the side column, one line level with it from
        1240 px (narrower, they may take two). Check
        now and the picker keep to one line and their height in every state of Automatic review and with the watcher not
        loaded. Nine tabs wrap inside the main column; the links stay where they are. They still do what they did."""
        page = self.page()
        page.js("window.look = null; (plain => { renderHeader = function () { if (look) { const [[on, text], stopped, perDay] = look;"
                " state.autoReview.enabled = on; state.autoReview.hours = Object.assign({}, state.autoReview.hours,"
                " {on: true, text, active: !text.startsWith('waits')});"
                " Object.assign(state.autoReview, {maxPerDay: perDay, today: perDay});"
                " state.watcher.running = !stopped; } plain(); }; })(renderHeader)")
        self.assertEqual(page.js("document.querySelectorAll('.controls [data-action], .controls .linkbtn').length"), 0)
        fill = ("(() => { const t = $('tabs').getBoundingClientRect(), m = document.querySelector('.prsbox').getBoundingClientRect(),"
                " l = document.querySelector('.grid > .links').getBoundingClientRect(), s = document.querySelector('.side').getBoundingClientRect();"
                " return [Math.round(t.left - m.left), Math.round(m.right - t.right), Math.abs((l.top + l.bottom) / 2 - (t.top + t.bottom) / 2) <= 1,"
                " l.left >= s.left - 1 && l.right <= s.right + 1, l.bottom <= s.top]; })()")
        for width in (1000, 1240, 1440):
            heights = set()
            for name, auto in self.AUTO_STATES.items():
                for stopped in (False, True):
                    page.js(f"look = [{auto}, {str(stopped).lower()}, 10]; renderHeader()")
                    rows, right = self.rows_at(page, width)
                    with self.subTest(width=width, auto=name, stopped=stopped):
                        self.assertEqual(page.js("$('powerBtn').getAttribute('aria-label')"), "Power on" if stopped else "Shut down")
                        self.assertEqual(len(rows["controls"]), 1, f"one line: {rows['controls']}")
                        self.assertEqual(sum((list(line) for line in rows["links"]), []), self.LINKS, "in order")
                        if width >= 1240:                  # narrower, the five may take two lines, still over the side
                            self.assertEqual(len(rows["links"]), 1, "one line")
                        self.assertEqual(page.js(fill)[:2] + page.js(fill)[3:], [0, 0, True, True], "the tabs fill the main column; the links top the side")
                        if width >= 1240:
                            self.assertTrue(page.js(fill)[2], "the links level with the tab bar")
                    heights.add(page.js("Math.round(document.querySelector('.controls').getBoundingClientRect().height)"))
            self.assertEqual(len(heights), 1, f"as tall in every state at {width} px: {heights}")
        page.js("(plain => { renderTabs = function () { state.repos = state.repos.filter(r => !r.name.startsWith('service-'))"
                ".concat(Array.from({length: 7}, (_, i) => ({name: 'service-' + (i + 1), prs: []}))); plain(); }; })(renderTabs);"
                " renderTabs()")
        for width in (1240, 1440):                        # nine tabs: they wrap inside the main column
            rows, right = self.rows_at(page, width)
            with self.subTest(tabs=9, width=width):
                self.assertEqual([list(line) for line in rows["links"]], [self.LINKS], "the links stay on one line")
                self.assertEqual(page.js(fill)[:2], [0, 0])
        for button, name in (("logsBtn", "events"), ("activityBtn", "activity")):
            page.js(f"$('{button}').focus()")
            page.key("Enter", 13)
            self.assertEqual(page.wait("logSheet.shown() && logSheet.tab()"), name, "the Logs sheet, at that tab")
            page.key("Escape", 27)
            page.wait("!logSheet.shown()")
            self.assertEqual(page.js("document.activeElement.id"), button, "the focus goes back")
        page.js("window.asked = []; post = async path => { asked.push(path); return {ok: true, update: state.update}; }")
        page.click(".links #checkUpd")
        self.assertEqual(page.wait("asked.length && asked"), ["/api/update/check"], "Check for updates looks now")
        self.assertEqual(page.errors(), [])

    # ---------- the Logs sheet ----------

    def test_the_logs_sheet_groups_events_by_day_newest_on_top_and_takes_new_ones_on_top(self):
        """The maintainer: "events log needs a design overhaul btw, it shouldn't be a separate window, inconsistent
        with other logs". One sheet like Errors: the tabs Events, Activity and Errors (#logs/<tab>); an event a row in
        Activity's style (an icon per kind, the event in bold, under it the time, the age and the details), grouped
        by day under Today, Yesterday or the day in full; Repo and a text filter, kept while another tab shows. Then
        "in logs view everything should be newest on top", "consistency and predictibility": the days newest first,
        in a day the newest row first; a line written to the file appears on top by itself; while the view is
        scrolled down it holds still and a "1 new" line at the top takes you up; the last 1000 lines first, Show
        older at the list's bottom for the rest; the foot names the file and its lines, "newest first". The Errors
        tab: every error as it happened, by severity and source, its detail folded, newest on top too. The tab row
        links to the Errors sheet, the tracker."""
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server()
        noon = datetime.now().replace(hour=12, minute=5, second=0, microsecond=0)
        at = lambda days, minutes=0: (noon - timedelta(days=days, minutes=-minutes)).astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        with open(os.path.join(box.state, "events.log"), "w") as log:
            log.write(f"{at(3)} web PR 81 (120 lines): new PR by lena: Move the footer · review: notify only (off)\n"
                      f"{at(1)} api PR 209 (291 lines): new replies or reviews from james · review: auto\n"
                      f"{at(0)} web PR 80 (52 lines): pushed 0700000 -> 0800000 · review: auto\n")
        with open(os.path.join(box.state, "errors-history.log"), "w") as log:
            for minute, severity, source, message, detail in ((1, "warning", "updates", "The update check failed", None),
                                                              (2, "error", "watcher", "web watch failed: HTTP 502", "Traceback: the end")):
                log.write(json.dumps({"at": at(0, minute), "id": "e" + str(minute), "source": source, "severity": severity,
                                      "repo": "web" if source == "watcher" else None, "message": message, "detail": detail}) + "\n")
        page = self.page(f"{base}/?t={token}#logs/events", box=box,
                         ready="typeof logSheet === 'object' && document.querySelectorAll('#eventsList .item').length === 3")
        three = (noon - timedelta(days=3))
        full = f"{('Monday Tuesday Wednesday Thursday Friday Saturday Sunday').split()[three.weekday()]} {three.day} " \
               f"{'Jan Feb Mar Apr May Jun Jul Aug Sept Oct Nov Dec'.split()[three.month - 1]}"
        self.assertEqual(page.js("[...document.querySelectorAll('#eventsList .lday h3')].map(h => h.textContent)"),
                         ["Today", "Yesterday", full], "the days newest first")
        self.assertEqual(page.js("[...document.querySelectorAll('#eventsList .item .what')].map(w => w.textContent)"),
                         ["web #80: pushed 0700000 → 0800000", "api #209: new replies or reviews from james",
                          "web #81: new PR by lena · Move the footer"], "the newest on top")
        whens = page.js("[...document.querySelectorAll('#eventsList .item .when')].map(w => w.textContent)")
        self.assertRegex(whens[0], r"^12:05 · .+ · 52 lines · review: auto$")
        self.assertRegex(whens[2], r"^12:05 · [23] d ago · 120 lines · review: notify only \(off\)$")
        self.assertEqual(page.js("[...document.querySelectorAll('#eventsList .item .icon')].map(i => i.className)"),
                         ["icon me", "icon me", "icon me"], "Recent's icon per kind: new, reply, push")
        self.assertEqual(page.js("(a => [a.href, a.target])(document.querySelector('#eventsList a.item'))"),
                         ["https://github.com/acme/web/pull/80", "_blank"])
        self.assertEqual(page.js("[$('logsTitle').textContent, document.activeElement.id, !!$('eventsFollow'), $('eventsNew').hidden,"
                                 " $('eventsFoot').textContent, $('logsEventsCount').textContent, $('logsPath').textContent]"),
                         ["Logs", "logsTitle", False, True, "events.log · 3 lines · newest first", "3",
                          f"From events.log in {box.state}"], "no Follow new lines: no new line yet")
        self.assertEqual(page.js("getComputedStyle($('logsTitle')).outlineStyle"), "none", "no ring on the focused title")
        self.assertEqual(page.js("[...document.querySelectorAll('.ltabs [role=tab]')].map(t => [t.dataset.logtab, t.getAttribute('aria-selected')])"),
                         [["events", "true"], ["activity", "false"], ["errors", "false"]])
        page.js("$('eventsFilter').value = '209'; $('eventsFilter').dispatchEvent(new Event('input', {bubbles: true})); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#eventsList .item .what')].map(w => w.textContent)"),
                         ["api #209: new replies or reviews from james"])
        page.js("$('eventsFilter').value = ''; $('eventsFilter').dispatchEvent(new Event('input', {bubbles: true}));"
                " $('eventsRepo').value = 'web'; $('eventsRepo').dispatchEvent(new Event('change', {bubbles: true})); 0")
        self.assertEqual(page.js("dropdown.choices($('eventsRepo')).map(o => o.value)"), ["", "api", "web"])
        self.assertEqual(page.js("document.querySelectorAll('#eventsList .item').length"), 2)
        page.click('[data-logtab="activity"]')
        page.wait("location.hash === '#logs/activity' && !$('logs-activity').hidden && $('logs-events').hidden")
        self.assertIn("From actions.log, settings.log and the review marks in", page.wait("$('logsPath').textContent"))
        page.click('[data-logtab="events"]')
        self.assertEqual(page.js("[$('eventsRepo').value, document.querySelectorAll('#eventsList .item').length]"), ["web", 2],
                         "its filters kept")
        page.js("$('eventsRepo').value = ''; $('eventsRepo').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.click('[data-logtab="errors"]')
        page.wait("document.querySelectorAll('#errorsList .item').length === 2")
        self.assertEqual(page.js("[...document.querySelectorAll('#errorsList .item')].map(r => [r.querySelector('.icon').className,"
                                 " r.querySelector('.what').textContent, r.querySelector('.when').textContent.split(' · ').slice(2).join(' · '),"
                                 " !!r.querySelector('details')])"),
                         [["icon red", "web watch failed: HTTP 502", "error · watcher · web", True],
                          ["icon amber", "The update check failed", "warning · updates", False]], "the newest on top")
        self.assertEqual(page.js("[document.querySelector('#errorsList .lday h3').textContent, $('errorsFoot').textContent, $('logsPath').textContent]"),
                         ["Today", "errors-history.log · 2 lines · newest first", f"From errors-history.log in {box.state}"])
        page.js("$('errorsSeverity').value = 'error'; $('errorsSeverity').dispatchEvent(new Event('change', {bubbles: true})); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#errorsList .item .what')].map(w => w.textContent)"),
                         ["web watch failed: HTTP 502"])
        self.assertEqual(page.js("dropdown.choices($('errorsSource')).map(o => o.value)"), ["", "updates", "watcher"])
        self.assertRegex(page.js("$('logsErrorsLink').textContent"), r"^Errors · (none|\d+) open$")
        page.click("#logsErrorsLink")
        page.wait("errorsOpen() && !logSheet.shown()")
        page.js("closeErrors()")
        page.js("logSheet.open('events')")
        page.wait("logSheet.shown() && logSheet.tab() === 'events'")
        with open(os.path.join(box.state, "events.log"), "a") as log:   # enough to scroll, then one more, live
            log.writelines(f"{at(0, 3)} web PR {100 + i} (1 line): pushed a{i} -> b{i}\n" for i in range(60))
        page.wait("document.querySelectorAll('#eventsList .item').length === 63", timeout=10)
        first = "document.querySelector('#eventsList .item .what').textContent"
        self.assertEqual(page.js(f"[{first}, logSheet.views().events.atTop(), $('eventsNew').hidden]"),
                         ["web #159: pushed a59 → b59", True, True], "at the top: the new rows show there")
        self.assertEqual(page.js("$('eventsFoot').textContent"), "events.log · 63 lines · newest first")
        seen = ("(row => Math.round(row.getBoundingClientRect().top))([...document.querySelectorAll('#eventsList .item')]"
                ".find(r => r.querySelector('.what').textContent === 'web #130: pushed a30 → b30'))")
        page.js("$('eventsList').scrollTop = 900; $('eventsList').dispatchEvent(new Event('scroll')); 0")
        where = page.js(seen)
        with open(os.path.join(box.state, "events.log"), "a") as log:
            log.write(f"{at(0, 3)} web PR 99 (1 line): pushed c -> d\n")
        page.js("(v => Promise.all([v.follow(), v.follow(), v.showOlder()]))(logSheet.views().events) && 0")   # a slow answer while the next ask is due: once
        page.wait("document.querySelectorAll('#eventsList .item').length >= 64", timeout=10)
        self.assertEqual(page.js("new Promise(done => setTimeout(() => done([document.querySelectorAll('#eventsList .item').length,"
                                 " logSheet.views().events.total()]), 3500))"), [64, 64])
        self.assertEqual(page.js(f"[$('eventsNew').hidden, $('eventsNew').textContent, {first},"
                                 " $('eventsNew').parentElement.classList.contains('fresh')]"),
                         [False, "1 new", "web #99: pushed c → d", True], "scrolled down: \"1 new\" on top, the day headings under it")
        self.assertLessEqual(abs(page.js(seen) - where), 1, "the view holds still (a part of a pixel aside)")
        page.click("#eventsNew")
        self.assertEqual(page.js("[$('eventsList').scrollTop, $('eventsNew').hidden, logSheet.views().events.fresh(),"
                                 " document.activeElement.id]"), [0, True, 0, "eventsList"], "it takes you up; the keyboard stays")
        page.js("$('eventsList').scrollTop = 900; $('eventsList').dispatchEvent(new Event('scroll')); 0")
        with open(os.path.join(box.state, "events.log"), "a") as log:
            log.writelines(f"{at(0, 3)} web PR {97 - i} (1 line): pushed g -> h\n" for i in range(2))
        page.wait("document.querySelectorAll('#eventsList .item').length === 66", timeout=10)
        self.assertEqual(page.js("$('eventsNew').textContent"), "2 new")
        page.js("$('eventsList').scrollTop = 0; $('eventsList').dispatchEvent(new Event('scroll')); 0")
        self.assertTrue(page.js("$('eventsNew').hidden"), "up by hand: seen")
        with open(os.path.join(box.state, "events.log"), "a") as log:
            log.writelines(f"{at(0, 4)} api PR {300 + i} (1 line): pushed e -> f\n" for i in range(1000))
        page.open("about:blank")                          # a new load, not a change of the hash: the last 1000 first
        page.open(f"{base}/?t={token}#logs/events")
        page.wait("typeof logSheet === 'object' && document.querySelectorAll('#eventsList .item').length === 1000", timeout=20)
        self.assertEqual(page.js(f"[{first}, $('eventsFoot').textContent, $('eventsList').lastElementChild.id]"),
                         ["api #1299: pushed e → f", "events.log · 1066 lines · newest first", "eventsOlder"],
                         "the last 1000 first, the newest on top, Show older at the bottom")
        page.js("$('eventsList').scrollTop = $('eventsList').scrollHeight; 0")
        bottom = page.js("$('eventsList').scrollTop")
        page.js("logSheet.views().events.showOlder(); logSheet.views().events.showOlder(); 0")   # pressed twice while it loads: once
        page.wait("document.querySelectorAll('#eventsList .item').length === 1066 && !$('eventsOlder')")
        time.sleep(0.5)
        self.assertEqual(page.js("document.querySelectorAll('#eventsList .item').length"), 1066)
        self.assertEqual(page.js(f"[{first}, [...document.querySelectorAll('#eventsList .item .what')].pop().textContent,"
                                 " $('eventsList').scrollTop]"),
                         ["api #1299: pushed e → f", "web #81: new PR by lena · Move the footer", bottom],
                         "the older rows come under the others; the view stays")
        self.assertTrue(page.js("!$('eventsReveal').hidden"), "Show the file in Finder, on the Mac")
        page.click("#eventsReveal")
        page.wait("$('toastText').textContent === 'events.log shown in Finder'")
        page.key("Escape", 27)
        page.wait("!logSheet.shown() && location.hash === ''")
        self.assertEqual(page.errors(), [])

    def test_no_sheet_title_draws_a_focus_ring(self):
        """The maintainer: "what's up with that green outline on the title?". A sheet's title takes the focus when it
        opens (screen readers) but draws no ring; a control the keyboard reaches keeps its ring."""
        page = self.page()
        for opener, title in (("openErrors()", "errTitle"), ("logSheet.open('events')", "logsTitle"),
                              ("sessionSheet.open()", "sesTitle")):
            with self.subTest(title=title):
                page.js(f"{opener}; 0")
                page.wait(f"document.activeElement === $('{title}')")
                page.key("Tab", 9)                        # the keyboard was used: :focus-visible would show
                page.js(f"$('{title}').focus(); 0")
                self.assertEqual(page.js(f"getComputedStyle($('{title}')).outlineStyle"), "none")
                page.key("Escape", 27)
        page.js("logSheet.open('events'); 0")
        page.js("$('logsClose').focus(); 0")
        page.key("Tab", 9)
        self.assertNotEqual(page.js("getComputedStyle(document.activeElement).outlineStyle"), "none", "a control keeps its ring")
        self.assertEqual(page.errors(), [])

    # ---------- the update dialog and What's new ----------

    def test_check_for_updates_with_auto_update_on_installs_at_once(self):
        """The check says install: the dialog opens as "Installing v1.1.0…" and runs Update now's path at once. Not
        now: the toast says why, the Update button stays and its dialog says it too."""
        page = self.page()
        page.js("window.found = {version: 'v1.0.0', release: 'v1.0.0', newVersion: 'v1.1.0', behind: 1, ahead: 0, dirty: [],"
                " ref: 'origin/main', autoUpdate: true, changes: [], commits: [{sha: 'def5678', title: 'Release v1.1.0'}]};"
                " window.answer = {ok: true, install: true, notNow: null}; window.updated = []; load = () => {};"
                " post = async path => Object.assign({update: Object.assign({}, found)}, answer);"
                " window.plainFetch = fetch; fetch = (url, how) => url.startsWith('/api/update?')"
                " ? (updated.push(document.getElementById('dlgTitle').textContent), Promise.resolve(new Response(JSON.stringify({ok: true, updated: false, message: 'already up to date'}))))"
                " : plainFetch(url, how); 0")
        page.click(".links #checkUpd")
        self.assertEqual(page.wait("updated.length && updated"), ["Installing v1.1.0…"], "Update now's path, at once")
        self.assertEqual(page.wait("document.querySelector('#dlgBody .what') && [document.getElementById('dlgTitle').textContent,"
                                   " document.querySelector('#dlgBody .what').textContent]"),
                         ["Update available", "Nothing to update"])
        page.click("#dlgClose")
        page.js("answer = {ok: true, install: false, notNow: 'a review is running',"
                " message: 'v1.1.0 is available; not installed now: a review is running'}; 0")
        page.click(".links #checkUpd")
        self.assertEqual(page.wait("document.getElementById('toastText').textContent.includes('not installed')"
                                   " && document.getElementById('toastText').textContent"),
                         "v1.1.0 is available; not installed now: a review is running", "the server's line")
        self.assertEqual(page.js("[updated.length, document.getElementById('updBtn').classList.contains('show')]"), [1, True])
        page.click("#updBtn")
        self.assertEqual(page.wait("document.getElementById('dialog').classList.contains('open')"
                                   " && document.querySelector('#dlgBody .warnbox').textContent"),
                         "Not installed at once: a review is running.")
        self.assertEqual(page.errors(), [])

    ASK_JOBS = ("window.posts = []; load = () => {}; api.post = async (path, body) => { posts.push(body.jobs);"
                " return body.jobs === 'ask' ? {ok: false, message: 'v1.1.0 not installed yet', ask: {release: 'v1.1.0',"
                " from: 'v1.0.0', changes: ['review machinery (bin/, skills/)', 'app'], running: ['api #212 · step 4/6 Find']}}"
                " : body.jobs === 'wait' ? {ok: false, waits: true, message: 'v1.1.0 found · not installed now: it changes the"
                " review machinery while the review of api #212 runs · it installs when that ends, or press Update'}"
                " : {ok: true, updated: false, message: 'already up to date'}; }; 0")

    def test_update_asks_first_when_it_changes_what_a_running_review_uses(self):
        """Item: "unclear what will happen if I press update during that edge case". The release changes the review
        machinery and a review runs: Update asks first, labels in one column, finish checked, Cancel focused; finish
        or stop is what the second press sends; Cancel sends nothing."""
        page = self.page()
        page.js(self.ASK_JOBS)
        page.js("runUpdate(); 0")
        page.wait("$('dlgTitle').textContent === 'Update to v1.1.0?'")
        self.assertEqual(page.js("[[...document.querySelectorAll('.ujobs > *')].map(el => el.textContent.trim()),"
                                 " document.querySelector('input[name=ujobs]:checked').value, document.activeElement.textContent,"
                                 " [...$('dlgFoot').querySelectorAll('button')].map(b => [b.textContent, b.classList.contains('primary')])]"),
                         [["Changes", "review machinery (bin/, skills/) · app", "Running", "api #212 · step 4/6 Find",
                           "finish on v1.0.0", "the update installs now; the review ends on the old files, kept until then",
                           "stop", "the review stops as Stop on its card; Review now starts it again on v1.1.0"],
                          "finish", "Cancel", [["Cancel", False], ["Update", True]]])
        self.assertEqual(page.js("getComputedStyle(document.querySelector('.ujobs .k')).color"),
                         page.js("getComputedStyle(document.querySelector('.ujobs .meta')).color"), "the labels muted")
        page.click("#dlgB1")
        page.wait("posts.length === 2")
        page.js("runUpdate(); 0")
        page.wait("posts.length === 3 && $('dlgTitle').textContent === 'Update to v1.1.0?'")
        page.click("input[name=ujobs][value=stop]")
        page.click("#dlgB1")
        page.wait("posts.length === 4")
        page.js("runUpdate(); 0")
        page.wait("posts.length === 5 && $('dlgTitle').textContent === 'Update to v1.1.0?'")
        page.click("#dlgB0")
        self.assertEqual(page.js("[posts, $('dialog').classList.contains('open')]"),
                         [["ask", "finish", "ask", "stop", "ask"], False])
        page.js("installFound(); 0")                      # Check for updates: a release that waits is said, not asked
        self.assertEqual(page.wait("!$('dialog').classList.contains('open') && $('toastText').textContent"),
                         "v1.1.0 found · not installed now: it changes the review machinery while the review of api #212 runs"
                         " · it installs when that ends, or press Update")
        self.assertEqual(page.js("posts[5]"), "wait")
        self.assertEqual(page.errors(), [])

    def test_the_panels_update_asks_in_its_rows(self):
        page = self.panel()
        page.js(self.ASK_JOBS)
        page.js("runUpdate(); 0")
        page.wait("$('dlgTitle').textContent === 'Update to v1.1.0?'")
        self.assertEqual(page.js("[$('dlgSub').textContent, [...$('dlgFoot').children].map(b => [b.textContent, b.className]),"
                                 " document.activeElement.textContent]"),
                         ["api #212 · step 4/6 FindChanges: review machinery (bin/, skills/) · app",
                          [["Update, finish on v1.0.0↵", "mi"], ["Update and stop the review", "mi danger"], ["Cancelesc", "mi"]],
                          "Update, finish on v1.0.0↵"])
        page.click("#dlgB2")
        page.wait("posts.length === 2")
        self.assertEqual(page.js("posts"), ["ask", "stop"])
        self.assertEqual(page.errors(), [])

    def test_an_update_that_waits_for_a_running_review_says_so_on_the_button(self):
        page = self.page()
        page.js("(plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " version: 'v1.0.0', release: 'v1.0.0', newVersion: 'v1.1.0', behind: 1, ahead: 0, dirty: [],"
                " ref: 'origin/main', autoUpdate: true, autoResult: null, changes: [], error: null, commits: [],"
                " autoWait: {release: 'v1.1.0', why: 'it changes the review machinery', jobs: ['the review of api #212'],"
                " at: new Date().toISOString(), next: new Date().toISOString()}}); plain(); }; })(renderVersion); renderVersion()")
        self.assertEqual(page.js("document.getElementById('updBtn').title"),
                         "A new version is available: v1.1.0\nChanges the review machinery; installs by itself when the review "
                         "of api #212 ends, or press Update to install now (the running review finishes on the old version's files)")

    def test_an_update_whose_jobs_all_ended_installs_when_update_is_pressed(self):
        """Item: "closed channels, still get this message". The jobs it waits for are the ones that ran at the page's
        last read, never the list kept when it began; with none left the hover says so, and Update says "nothing runs
        now: installing" and installs on the safe path (wait), with no question."""
        page = self.page()
        page.js("window.posts = []; load = () => {}; api.post = (path, body) => { posts.push(body.jobs); return new Promise(() => {}); };"
                " (plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " version: 'v1.0.0', release: 'v1.0.0', newVersion: 'v1.1.0', behind: 1, ahead: 0, dirty: [],"
                " ref: 'origin/main', autoUpdate: true, autoResult: null, changes: [], error: null, commits: [],"
                " autoWait: {release: 'v1.1.0', why: 'nothing it waited for runs now', jobs: [],"
                " at: new Date().toISOString(), next: new Date().toISOString()}}); plain(); }; })(renderVersion); renderVersion()")
        self.assertEqual(page.js("document.getElementById('updBtn').title"), "A new version is available: v1.1.0\n"
                         "Nothing it waited for runs now: it installs by itself, or press Update")
        page.click("#updBtn")
        page.wait("posts.length === 1")
        self.assertEqual(page.js("[posts, $('dlgTitle').textContent, $('dlgSub').textContent]"),
                         [["wait"], "Installing v1.1.0…", "Nothing runs now: installing v1.0.0 → v1.1.0 · the newest release on "
                                                         "origin/main"])
        self.assertEqual(page.errors(), [])

    def test_an_automatic_update_that_waits_says_why_on_the_update_button(self):
        """Item: an automatic update that did not install said nothing. Its reason and the next try show in the
        Update button's hover and on top of the update dialog; nothing while it does not wait."""
        page = self.page()
        page.js("window.next = new Date(Date.now() + 300000).toISOString();"
                " (plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " version: 'v1.0.0', release: 'v1.0.0', newVersion: 'v1.1.0', behind: 1, ahead: 0, dirty: [],"
                " ref: 'origin/main', autoUpdate: true, autoResult: null, changes: [], error: null,"
                " commits: [{sha: 'def5678', title: 'Release v1.1.0'}], autoWait: window.wait === undefined"
                " ? {release: 'v1.1.0', why: 'a review is running', at: new Date().toISOString(),"
                " next: window.next} : window.wait}); plain(); }; })(renderVersion); renderVersion()")
        line = "Not installed by itself: a review is running · next try " + page.js("when(window.next)")
        self.assertRegex(line, r"next try " + NEAR + r"$")
        self.assertEqual(page.js("document.getElementById('updBtn').title"),
                         "A new version is available: v1.1.0\n" + line)
        page.click("#updBtn")
        self.assertEqual(page.wait("document.getElementById('dialog').classList.contains('open')"
                                   " && document.querySelector('#dlgBody .warnbox').textContent"), line)
        page.key("Escape", 27)
        page.js("window.wait = null; renderVersion()")
        self.assertEqual(page.js("document.getElementById('updBtn').title"), "A new version is available: v1.1.0")
        self.assertEqual(page.errors(), [])

    def test_the_update_dialog_shows_every_release_with_its_changes(self):
        """Two releases behind: the dialog goes from the version here to the newest release and shows both releases,
        each with its changes (the ### sections of CHANGELOG.md). What's new still shows a section from before
        releases (title, date, commit), the changes not released yet on a copy of main, and why the last look for
        updates failed."""
        page = self.page()
        page.js("(plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " version: 'v1.0.0', release: 'v1.0.0', localShort: 'abc1234', localDate: window.localDate || new Date().toISOString(),"
                " newVersion: 'v1.2.0', behind: 5, ahead: 0, dirty: [], ref: 'origin/main', autoResult: null,"
                " error: window.lookError || null,"
                " commits: [{sha: 'def5678', title: 'Release v1.2.0'}], changes: ["
                " {title: 'v1.2.0', version: 'v1.2.0', date: '2030-01-03', sha: null, lines: [], parts: ["
                " {title: 'Another change', lines: ['- **Added** One more `thing`.']},"
                " {title: 'A third change', lines: ['- **Fixed** And another.']}]},"
                " {title: 'v1.1.0', version: 'v1.1.0', date: '2030-01-02', sha: null, lines: [], parts: ["
                " {title: 'A test change', lines: ['- **Changed** A thing for the test.']}]}],"
                " current: window.current || {title: 'Before releases', version: null, date: '2029-12-31', sha: '1a2b3c4',"
                " parts: [], lines: ['- **Fixed** A change from before releases.']}}); plain(); }; })(renderVersion);"
                " renderVersion();")
        texts = "(selector => [...document.querySelectorAll(selector)].map(e => e.textContent.trim()))"
        opened = "document.getElementById('dialog').classList.contains('open')"
        page.click("#updBtn")
        page.wait(opened)
        self.assertEqual(page.js("document.getElementById('dlgSub').textContent"),
                         "v1.0.0 → v1.2.0 · the newest release on origin/main")
        self.assertEqual(page.js(f"{texts}('#dlgBody .etitle')"), ["v1.2.0", "v1.1.0"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .emeta')"), ["2030-01-03", "2030-01-02"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .ptitle')"), ["Another change", "A third change", "A test change"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .entry li .tag')"), ["Added", "Fixed", "Changed"])
        self.assertEqual(page.js("document.querySelector('#dlgBody .entry li code').textContent"), "thing")
        page.key("Escape", 27)
        page.click("#versionBtn")
        page.wait(opened)
        self.assertRegex(page.js("document.getElementById('dlgSub').textContent"), r"^Version v1\.0\.0 · \d\d:\d\d$",
                         "a copy of main: its commit's time, today the time alone")
        self.assertEqual(page.js(f"{texts}('#dlgBody .etitle')"), ["Before releases"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .emeta')"), ["2029-12-31 1a2b3c4"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .entry li')"), ["FixedA change from before releases."])
        page.key("Escape", 27)
        page.js("window.current = {title: 'Unreleased', version: null, date: null, sha: null, lines: [], parts: ["
                " {title: 'Not released yet', lines: ['- **Added** Something on main only.']}]}; renderVersion()")
        page.click("#versionBtn")
        page.wait(opened)
        self.assertEqual(page.js(f"{texts}('#dlgBody .etitle, #dlgBody .emeta, #dlgBody .ptitle')"),
                         ["Unreleased", "not in a release yet", "Not released yet"])
        self.assertEqual(page.js(f"{texts}('#dlgBody .warnbox')"), [])
        page.key("Escape", 27)
        page.js("window.localDate = '2026-09-28'; renderVersion()")   # an app install: its release's day, no made-up time
        page.click("#versionBtn")
        page.wait(opened)
        self.assertEqual(page.js("[document.getElementById('dlgSub').textContent, $('versionBtn').title]"),
                         ["Version v1.0.0 · 28 Sept 2026", "What's new in version v1.0.0 from 28 Sept 2026"])
        page.key("Escape", 27)
        page.js("window.lookError = 'fetch failed: could not resolve host'; renderVersion()")
        page.click("#versionBtn")
        page.wait(opened)
        self.assertEqual(page.js(f"{texts}('#dlgBody .warnbox')"),
                         ["The last look for updates failed: fetch failed: could not resolve host"])
        self.assertEqual(page.errors(), [])

    def test_the_apps_menu_opens_update_and_whats_new_in_an_open_page(self):
        """The desktop app's menu loads #update or #settings into the page it already shows: #update and #whatsnew
        open their dialogs then too, and the address loses the hash again. A watcher that runs another copy is named
        on top, with Run it from here. The setup page offers to import the settings of a copy that runs, and its
        Install step says it moves the watcher here."""
        page = self.page()
        page.js("(plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " version: 'v1.0.0', release: 'v1.0.0', newVersion: 'v1.1.0', behind: 1, ahead: 0, dirty: [],"
                " commits: [], ref: 'origin/main', changes: [{title: 'v1.1.0', version: 'v1.1.0', date: '2030-01-02',"
                " sha: null, lines: [], parts: [{title: 'A test change', lines: ['- **Added** A thing.']}]}]}); plain(); };"
                " })(renderVersion); renderVersion(); 0")
        shown = "document.getElementById('dialog').classList.contains('open') && document.getElementById('dlgTitle').textContent"
        for hash, title in (("#update", "Update available"), ("#whatsnew", "What's new"), ("#update", "Update available")):
            page.js(f"location.hash = '{hash}'; 0")
            self.assertEqual(page.wait(shown), title, hash)
            self.assertEqual(page.js("location.hash"), "", "the next one is a change again")
            page.key("Escape", 27)
            page.wait("!document.getElementById('dialog').classList.contains('open')")
        page.js("act = action => { window.acted = action; }; state.watcher.elsewhere = {where: '/Applications/PR Watch.app'};"
                " renderBanner(); 0")
        self.assertEqual(page.js("document.getElementById('banner').textContent"),
                         "The watcher runs /Applications/PR Watch.app, with its settings, not this copy. Run it from here")
        page.click("#takeWatcher")
        self.assertEqual(page.js("window.acted"), "take-watcher")
        banner = "(g => { state.watcher.elsewhere = null; state.github = Object.assign({repos: ['api', 'web'], detail: 'x'," \
                 " asOf: null}, g); renderBanner(); return [$('banner').textContent, $('banner').className]; })"
        self.assertEqual(page.js(banner + "({kind: 'offline', every: true, hosts: ['github.example.com'], since: '2026-09-25T01:38:00Z'})"),
                         ["Can't reach github.example.com from this Mac since " + page.js("when('2026-09-25T01:38:00Z')")
                          + " · check the VPN or the networkdetails", "banner show amber"])
        self.assertEqual(page.js(banner + "({kind: 'down', every: true})")[0], "GitHub down for every repodetails",
                         "every repo alike: one line, not their names")
        self.assertEqual(page.js(banner + "({kind: 'error', every: false})")[0], "GitHub error in api, webdetails")
        setup = self.page(f"{self.base}/setup?t={self.token}", ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        setup.js("S.importFrom = {where: '/Users/me/pr-watch'}; S.configured = false; step = 0; render();"
                 " post = async path => { window.posted = path; return {ok: true, message: 'imported'}; }; 0")
        self.assertEqual(setup.js("document.querySelector('.warnbox.good').textContent.trim().split('\\n')[0]"),
                         "PR watch already runs on this Mac, from /Users/me/pr-watch. Import its settings")
        setup.click("#importBtn")
        self.assertEqual(setup.wait("window.posted"), "/api/setup/import")
        found = setup.js("S.watcherElsewhere = {where: '/Users/me/pr-watch'}; step = 4; render();"
                         " [...document.querySelectorAll('#step .warnbox')].map(e => e.textContent)")
        self.assertIn("The watcher runs /Users/me/pr-watch now. Install moves it here: that copy stops checking.", found)
        self.assertEqual(page.errors() + setup.errors(), [])

    def test_the_desktop_app_updates_from_its_releases_and_the_setup_links_downloads(self):
        """The app's update: its release notes and no commits, "Installed" instead of a fast-forward, and a missing
        gh login sends you to the setup page. The setup page: a fix that is a download page has a Fix button that
        opens it; the app has no Desktop app to build."""
        login = "gh is not logged in to github.example.com, where the app's updates are: press Log in next to it on " \
                "the setup page"
        page = self.page()
        page.js("(plain => { renderVersion = function () { state.update = Object.assign({}, state.update, {"
                " app: true, version: 'v1.0.0', release: 'v1.0.0', local: 'v1.0.0', localShort: 'v1.0.0',"
                " newVersion: 'v1.1.0', remote: 'v1.1.0', behind: 1, ahead: 0, dirty: [], commits: [],"
                " ref: 'github.com/acme/pr-watch', error: window.lookError || null, releaseUrl: 'https://example.com/r',"
                " changes: [{title: 'v1.1.0', version: 'v1.1.0', date: '2030-01-02', sha: null, lines: [], parts: ["
                " {title: 'A test change', lines: ['- **Added** A thing for the test.']}]}]}); plain(); }; })(renderVersion);"
                " renderVersion();")
        texts = "(selector => [...document.querySelectorAll(selector)].map(e => e.textContent.trim()))"
        opened = "document.getElementById('dialog').classList.contains('open')"
        page.click("#updBtn")
        page.wait(opened)
        self.assertEqual(page.js(f"{texts}('#dlgBody .etitle, #dlgBody .ptitle')"), ["v1.1.0", "A test change"])
        self.assertEqual(page.js("document.querySelectorAll('#dlgBody details').length"), 0, "no commits to list")
        page.js("fetch = async () => ({json: async () => ({ok: true, updated: true, from: 'v1.0.0', to: 'v1.1.0',"
                " new: 'v1.1.0', steps: ['downloaded, SHA-256 and signature checked', 'PR Watch.app swapped']})});"
                " runUpdate(); 0")
        self.assertEqual(page.wait(f"{texts}('#dlgBody .steps li').length > 2 && {texts}('#dlgBody .steps li')")[:2],
                         ["Installed v1.0.0 → v1.1.0", "downloaded, SHA-256 and signature checked"])
        page.js(f"fetch = async () => ({{json: async () => ({{ok: false, message: {json.dumps('could not fetch the update: ' + login)}}})}});"
                " dialogBusy = false; showUpdate(); runUpdate(); 0")
        page.wait("!!document.querySelector('#dlgBody .warnbox a')")
        self.assertEqual(page.js("document.querySelector('#dlgBody .warnbox a').getAttribute('href')"),
                         f"/setup?t={self.token}")
        page = self.page()
        page.js(f"window.lookError = {json.dumps(login)}; renderVersion = (plain => function () {{ state.update ="
                " Object.assign({}, state.update, {app: true, error: window.lookError}); plain(); })(renderVersion);"
                " renderVersion(); showWhatsNew(); 0")
        page.wait(opened)
        self.assertEqual(page.js("document.querySelector('#dlgBody .warnbox a').textContent"), "Open the setup page")
        setup = self.page(f"{self.base}/setup?t={self.token}", ready="typeof S !== 'undefined' && S && document.getElementById('stepper').children.length")
        found = setup.js("S.app = true; S.checks = [{group: 'required', state: 'missing', text: 'GitHub CLI (gh)',"
                         " fix: 'https://cli.github.com', action: null, key: 'gh'}]; step = 0; render();"
                         " window.open = url => { window.opened = url; }; document.querySelector('[data-open]').click();"
                         " [document.querySelector('[data-open]').textContent, document.querySelector('[data-open]').className,"
                         " document.querySelector('.fix a').getAttribute('href'), window.opened]")
        self.assertEqual(found, ["Fix", "primary", "https://cli.github.com", "https://cli.github.com"])
        lead = setup.js("step = 4; render(); document.querySelector('#step .lead').textContent")
        self.assertNotIn("Desktop app", lead)
        self.assertEqual(page.errors() + setup.errors(), [])

    LINE = ("(() => { const ago = m => new Date(Date.now() - m * 60000).toISOString();"
            " const pr = (r, n) => state.repos.find(x => x.name === r).prs.find(p => p.number === n);"
            " pr('api', 209).background = {phase: 'reviewing', startedAt: ago(5)};"
            " pr('api', 209).lock = Object.assign({}, pr('api', 209).lock, {step: 3, of: 6});"
            " pr('api', 215).queued = {why: 'auto', at: ago(9), place: 2};"
            " pr('web', 81).queued = {why: 'auto', at: ago(2), place: 1, asked: true};"
            " pr('web', 80).queued = {why: 'auto', at: ago(1), quietUntil: new Date(Date.now() + 600000).toISOString()};"
            " state.myPrs[0].queued = {why: 'auto', at: ago(3), place: 1, private: true};"
            " state.background = Object.assign({}, state.background, {active: true, running: ['api#209']});"
            " state.autoReview = Object.assign({}, state.autoReview, {maxPerDay: 10, today: 4}); })()")

    FOLD = ("(() => { const pr = (r, n) => state.repos.find(x => x.name === r).prs.find(p => p.number === n);"
            " state.repos.forEach(r => r.prs.forEach(p => { delete p.queued; delete p.background; delete p.checksQueued; delete p.conflictQueued; }));"
            " delete state.myPrs[0].queued; state.background.running = []; %s; renderLine(); })()")
    FOLD_ROWS = ("[...document.querySelectorAll('#lineList .item')].filter(r => r.querySelector('.what')).map(r => [r.querySelector('.pos').textContent,"
                 " r.querySelector('.what').textContent.split(' · ')[0], [...r.querySelectorAll('.lnext')].map(e => e.textContent)])")

    def test_a_failing_check_pass_in_line_says_what_holds_its_window(self):
        """A short pass waits for its PR's window only while you have it open or it owes your session an answer; an
        idle window closes for it (bin/reviews/sessionend.py)."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); 0")
        why = lambda held: (page.js(self.FOLD % (  # noqa: E731
            "pr('web', 81).checksQueued = {why: 'auto', at: 'x', windowOpen: %s}" % held))
            or page.js("document.querySelector('#lineList .lwhy').textContent"))
        self.assertIn("waits: you have the review's window open", why("'open'"))
        self.assertIn("waits: the review owes your session an answer", why("'owes'"))
        self.assertIn("waits: your session wrote to the review's window", why("'asked'"))
        self.assertIn("waits for the review's window to close", why("true"))

    def test_a_job_waiting_behind_a_pr_is_a_next_line_under_its_row(self):
        """The maintainer, 2026-10-21, option B (Folded): "auth #262" showed twice, the review and its failing-checks
        investigation. One row per PR; the job behind it is a grey "Next:" line; the numbers count PRs."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); 0")
        # a running review and a queued failing-checks pass on it
        page.js(self.FOLD % ("pr('api', 209).background = {phase: 'reviewing', startedAt: new Date().toISOString()};"
                             " pr('api', 209).checksQueued = {why: 'auto', at: 'x', windowOpen: true};"
                             " state.background.running = ['api#209']"))
        self.assertEqual(page.js(self.FOLD_ROWS), [["", "api #209", ["Next: failing checks investigation, after this pass"]]])
        # a waiting review plus a queued conflict pass: one numbered row; the next PR is 2, not 3
        page.js(self.FOLD % ("pr('api', 215).queued = {why: 'auto', at: 'x', place: 1};"
                             " pr('api', 215).conflictQueued = {why: 'auto', at: 'x'};"
                             " pr('web', 81).queued = {why: 'auto', at: 'x', place: 2}"))
        self.assertEqual(page.js(self.FOLD_ROWS), [["1", "api #215", ["Next: conflict suggestions, after this pass"]], ["2", "web #81", []]])
        # two jobs behind one running row: both lines; a pass on a PR with no other row keeps its own row, numbered
        page.js(self.FOLD % ("pr('api', 209).background = {phase: 'reviewing', startedAt: new Date().toISOString()};"
                             " pr('api', 209).checksQueued = {why: 'auto', at: 'x'}; pr('api', 209).conflictQueued = {why: 'auto', at: 'x'};"
                             " pr('web', 81).checksQueued = {why: 'auto', at: 'x'}; state.background.running = ['api#209']"))
        self.assertEqual(page.js(self.FOLD_ROWS), [["", "api #209", ["Next: conflict suggestions, after this pass",
                                                                      "Next: failing checks investigation, after this pass"]], ["1", "web #81", []]])
        # the grey line: the theme's muted text colour, no move buttons of its own
        page.js(self.FOLD % ("pr('api', 209).background = {phase: 'reviewing', startedAt: new Date().toISOString()};"
                             " pr('api', 209).checksQueued = {why: 'auto', at: 'x'}; state.background.running = ['api#209']"))
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#lineList .lnext')).color"),
                         page.js("getComputedStyle(document.querySelector('#lineList .lines')).color"),
                         "the muted text colour")
        self.assertEqual(page.js("document.querySelectorAll('#lineList .lnext .lmove, #lineList .lnext button').length"), 0)
        self.assertEqual(page.errors(), [])

    def test_the_panels_queued_tile_has_one_row_per_pr_and_names_the_next_job_in_its_tooltip(self):
        page = self.panel()
        page.js(self.FOLD % ("pr('api', 215).queued = {why: 'auto', at: 'x', place: 1};"
                             " pr('api', 215).conflictQueued = {why: 'auto', at: 'x'};"
                             " pr('api', 209).background = {phase: 'reviewing', startedAt: new Date().toISOString()};"
                             " pr('api', 209).checksQueued = {why: 'auto', at: 'x'}; state.background.running = ['api#209']"))
        self.assertEqual(page.js("panelLists().queued.list.map(e => e.pr.number)"), [215], "one row for api #215")
        self.assertEqual(page.js("panelLists().queued.cap"), "Queued · 1")
        titles = lambda tile: page.js(f"panelPick = '{tile}'; renderPanel(); [...document.querySelectorAll('.plist .pr')].map(r => r.title)")
        self.assertEqual(titles("queued"), ["api #215: Fix a typo in the README\nNext: conflict suggestions, after this pass"])
        self.assertIn("api #209: Retry upload on timeout\nNext: failing checks investigation, after this pass", titles("reviewing"))
        self.assertEqual(page.errors(), [])

    def test_the_review_line_shows_the_pass_running_then_the_prs_in_the_order_they_start(self):
        """The maintainer: "I want to have a watch queue visible somewhere, cause I assume it is sequential not in
        parallel". A Review line panel above Repos: the pass running now first (its step, since when), then the PRs
        in place order, each with why it is there or what it waits for; a private one says private; a click goes to
        its card, on its own tab when this one does not show it; nothing in line says so; under it, the daily limit."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); 0")      # what the test sets stays
        side = ("[...document.querySelectorAll('.side > section > h2')]"   # a heading's name: not its count, not its switch
                ".map(h => (h.querySelector('span') || h).firstChild.textContent.trim())")
        self.assertEqual(page.js(side)[:2], ["Review queue", "Repos"], "above Repos")
        page.js(self.LINE + "; render(); 0")
        rows = "[...document.querySelectorAll('#lineList .item')].filter(r => r.querySelector('.what')).map(r => [r.querySelector('.pos').textContent, r.querySelector('.what').textContent, r.querySelector('.lwhy').textContent])"
        found = page.js(rows)
        self.assertEqual([row[1].split(" · ")[0] for row in found], ["api #209", "web #81", "api #215", "web #80", "api #199"],
                         "PR reviews: the running pass, then by place, then the one that waits for its author; then My PRs")
        self.assertEqual([row[0] for row in found], ["", "1", "2", "3", "1"])
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .lhead')].map(h => h.querySelector('.wtitle').textContent)"),
                         ["PR reviews", "My PRs"], "each queue with its workers")
        self.assertRegex(found[0][2], r"^Reviewing now · step 3 of 6 · since " + NEAR + r"$")
        self.assertEqual(found[1][2], "Review now")
        self.assertEqual(found[4][2], "new push · private")
        self.assertRegex(found[3][2], r"^waits for its author until " + NEAR + r"$")
        self.assertEqual(page.js("document.querySelectorAll('#lineList .now svg').length"), 1, "the running one: a spinner")
        # the numbers are the server's places, as on the cards (one not on the page leaves its gap); a pass that runs
        # with no card yet still shows, unlinked; a PR running and in line again is one row with a Next line
        page.js("(() => { const pr = (r, n) => state.repos.find(x => x.name === r).prs.find(p => p.number === n);"
                " pr('web', 81).queued.place = 2; pr('api', 215).queued.place = 3; state.myPrs[0].queued.place = 2;"
                " pr('api', 209).queued = {why: 'auto', at: 'x'}; state.background.running = ['api#209', 'web#99']; renderLine(); })()")
        found = page.js(rows)
        self.assertEqual([[row[0], row[1].split(" · ")[0]] for row in found],
                         [["", "api #209"], ["", "web #99"], ["2", "web #81"], ["3", "api #215"], ["4", "web #80"],
                          ["2", "api #199"]], "api #209 is one row: no second row, no gap in the numbers")
        self.assertEqual(found[1][2], "Reviewing now · starting")
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .item')].filter(r => r.querySelector('.what')"
                                 ".textContent.startsWith('api #209')).map(r => [...r.querySelectorAll('.lnext')].map(e => e.textContent))"),
                         [["Next: review again, after this pass"]])
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .item.now')].map(r => r.tagName)"), ["A", "DIV"])
        # a private review writes no steps: "starting" only until its self-start (begun), then "Reviewing now"
        mine = ("(() => { delete state.myPrs[0].queued; state.myPrs[0].background = {phase: 'reviewing', startedAt:"
                " new Date().toISOString()%s}; state.background.running = ['api#199']; renderLine();"
                " return [...document.querySelectorAll('#lineList .item.now')].filter(r => r.querySelector('.what').textContent"
                ".startsWith('api #199')).map(r => r.querySelector('.lwhy').textContent); })()")
        self.assertRegex(page.js(mine % "")[0], r"^Reviewing now · starting · since " + NEAR + r" · private$")
        self.assertRegex(page.js(mine % ", begun: new Date().toISOString()")[0], r"^Reviewing now · since " + NEAR + r" · private$")
        page.js("delete state.myPrs[0].background; 0")
        # outside the hours, as bin/background.py in_order(): smallest first, a retry after its time limit last
        page.js("(() => { const pr = (r, n) => state.repos.find(x => x.name === r).prs.find(p => p.number === n);"
                " state.repos.forEach(r => r.prs.forEach(p => { delete p.queued; delete p.background; })); delete state.myPrs[0].queued;"
                " state.background.running = []; pr('api', 215).queued = {why: 'hours', at: 'x', retried: true};"
                " pr('web', 81).queued = {why: 'hours', at: 'x'}; renderLine(); })()")
        self.assertEqual([row[1].split(" · ")[0] for row in page.js(rows)], ["web #81", "api #215"])
        for change, note in (("state.watcher.interval = 0", "Manual: the next one starts at a Check now"),
                             ("state.watcher.off = {since: 'x'}", "The watcher is off: nothing starts until Power on")):
            with self.subTest(note=note):
                page.js(f"window.was = JSON.stringify(state.watcher); {change}; renderLine(); 0")
                self.assertIn(note, page.js("[...document.querySelectorAll('#lineList .lfoot')].map(e => e.textContent)"))
                page.js("state.watcher = JSON.parse(was); 0")
        page.js(self.LINE + "; render(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .lfoot')].map(e => e.textContent)"), ["4 of 10 passes today"])
        # a click: its card, on this tab when it shows here, else on its own tab
        page.click('#lineList [data-line="1"]')
        self.assertEqual(page.wait("document.querySelector('#pr-web-81.lit') && tab"), "all", "All shows it: no tab change")
        page.js("chooseTab('web'); 0")
        page.click('#lineList [data-line="2"]')
        self.assertEqual(page.wait("document.querySelector('#pr-api-215.lit') && tab"), "api")
        page.click('#lineList [data-line="4"]')
        self.assertEqual(page.wait("document.querySelector('#mine-api-199.lit') && tab"), ":mine", "a private one: My PRs")
        self.assertEqual(page.js("location.hash"), "#my-prs")
        page.js("chooseTab('all'); 0")
        # the other reasons, in the card's words
        why = "(q => { state.repos.find(x => x.name === 'api').prs.find(p => p.number === 215).queued = q; renderLine(); return [...document.querySelectorAll('#lineList .item')].find(r => r.querySelector('.what').textContent.startsWith('api #215')).querySelector('.lwhy').textContent; })"
        self.assertEqual(page.js(why + "({why: 'hours', at: 'x'})"), "starts at " + page.js("state.autoReview.hours.from || 'the start of the hours'"))
        self.assertEqual(page.js(why + "({why: 'auto', at: 'x', place: 2, retried: true})"), "once more (stopped at its time limit)")
        self.assertEqual(page.js(why + "({why: 'auto', at: 'x', place: 2, asked: true, front: true})"), "you sent it to the front")
        self.assertRegex(page.js(why + "({why: 'auto', at: 'x', place: 2, waitingSince: new Date(Date.now() - 18 * 60000).toISOString()})"),
                         r"waited 18 min, goes first$")
        # widths and themes: nothing sticks out, the blue and the grey readable on the panel
        outside = """(c => [...c.querySelectorAll('*')].filter(e => { const r = e.getBoundingClientRect(), b = c.getBoundingClientRect();
            return r.width && (r.left < b.left - 0.5 || r.right > b.right + 0.5); }).map(e => e.className || e.tagName))(document.getElementById('lineList'))"""
        for width in (1240, 390):
            with self.subTest(width=width):
                page.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": 900, "deviceScaleFactor": 1, "mobile": width < 700})
                page.js("render(); 0")
                self.assertEqual(page.js(outside), [])
                self.assertEqual(page.js("document.documentElement.scrollWidth <= innerWidth"), True)
        for theme in THEMES:
            with self.subTest(theme=theme):
                page.js(f"applyTheme('{theme}')")
                panel = page.js("(e => { e.style.color = 'var(--panel)'; document.body.append(e); const c ="
                                " getComputedStyle(e).color; e.remove(); return c; })(document.createElement('i'))")
                for sel in ("#lineList .now .lwhy", "#lineList .item:not(.now) .lwhy", "#lineList .what", "#lineList .lines", "#lineList .lfoot",
                            "#lineList .lhead"):
                    colour = page.js(f"getComputedStyle(document.querySelector('{sel}')).color")
                    self.assertGreaterEqual(contrast(hexed(colour), hexed(panel)), 4.5, (sel, colour, panel))
        self.paused_row_and_busy_question(page)
        page.js("state.repos.forEach(r => r.prs.forEach(p => { delete p.queued; delete p.background; }));"
                " state.myPrs.forEach(p => { delete p.queued; }); state.background.running = []; state.autoReview.maxPerDay = null; renderLine(); 0")
        self.assertEqual(page.js("[...$('lineList').querySelectorAll('.lnone')].map(e => e.textContent).join(' / ')"), "Nothing queued / Nothing queued", "never hidden: each queue says so")
        self.assertEqual(page.errors(), [])
        mine = self.page(f"{self.url}#my-prs/api/199", ready="!!document.querySelector('.minecard')")
        self.assertEqual(mine.wait("document.querySelector('#mine-api-199.lit') && tab"), ":mine", "the panel's link to a private one")
        self.assertFalse(mine.js("mineState(state.myPrs.find(p => p.number === 199)).needs"), "one the rule folds")
        self.assertTrue(mine.js("document.getElementById('mine-api-199').classList.contains('open')"), "the link opens it, queued or not")
        self.assertEqual(mine.errors(), [])

    MAP = """({ok: true, pr: 'api#199', ticket: null, story: null, prs: ['api#199'], keptFrom: '2026-10-22T09:00:00Z', partial: false,
      done: [{table: 'pr', state: 'In review', label: 'In review', kind: 'session', first: '2026-10-22T09:00:00Z', last: '2026-10-22T09:00:00Z',
        count: 1, by: 'check', why: '1 finding'}],
      now: {state: 'Waits for GitHub', label: 'Waits for GitHub', since: '2026-10-22T09:10:00Z', words: 'an approval', running: false},
      toGo: [{state: 'Merging', label: 'Merging', who: 'you'}, {state: 'Merged', label: 'Merged', who: 'GitHub'}]})"""

    def test_map_link_and_deep_link_open_where_it_is(self):
        """Item: "A My PRs card's steps have a Map link that opens "Where it is"". "Map ›" on the opened card's steps opens
        the popup from GET /api/map; Esc shuts it; #my-prs/api/199/map opens it and the address drops "/map"; on a phone
        the sheet is the page's width and nothing scrolls sideways."""
        page = self.page(f"{self.url}#my-prs/api/199", ready="!!document.querySelector('#mine-api-199.open .mmap')")
        page.js("window.asked = []; const real = api.get.bind(api); api.get = async (path, params) => path === '/api/later'"   # a part of the map loads for real
                " ? real(path, params) : (asked.push([path, params]), " + self.MAP + "); 0")
        panel = "document.getElementById('stateMap')"
        shut = f"!{panel}.classList.contains('open')"
        self.assertTrue(page.js(shut), "shut at first")
        page.js("document.querySelector('.mmap').click(); 0")
        page.wait(f"{panel}.classList.contains('open') && {panel}.textContent.includes('Waits for GitHub')")   # the answer, not the frame
        self.assertEqual(page.js("asked.filter(read => read[0] === '/api/map')"), [["/api/map", {"repo": "api", "number": "199"}]])
        self.assertIn("Waits for GitHub", page.js(f"{panel}.textContent"))
        self.assertEqual(page.js("document.querySelector('.mmap').getAttribute('aria-expanded')"), "true")
        page.js("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape'})); 0")
        self.assertTrue(page.js(shut), "Esc shuts it")
        self.assertEqual(page.js("document.activeElement === document.querySelector('.mmap')"), True, "the focus goes back to the link")
        go = "(hash => { history.replaceState(null, '', hash); dispatchEvent(new HashChangeEvent('hashchange')); return 0; })"
        page.js(f"{go}('#my-prs/api/199/map')")
        page.wait(f"{panel}.classList.contains('open') && {panel}.textContent.includes('Stages')")
        self.assertEqual(page.js("location.hash"), "#my-prs/api/199", "the deep link opens it once, then the address is the card's")
        page.js("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape'})); 0")
        page.js("document.querySelector('.mmap').click(); 0")
        page.wait(f"{panel}.classList.contains('open') && {panel}.textContent.includes('Stages')")
        page.js("renderPrs(); 0")                          # a status read draws the cards again: the panel stays, on the new link
        self.assertEqual(page.js(f"[!({shut}), document.querySelector('.mmap').getAttribute('aria-expanded')]"), [True, "true"])
        page.js(f"{panel}.dispatchEvent(new MouseEvent('click', {{bubbles: true}})); 0")
        self.assertTrue(page.js(shut), "a click beside the sheet shuts it")
        page.js("window.realGet = api.get; api.get = async () => { throw new Error('offline'); }; document.querySelector('.mmap').click(); 0")
        page.wait(f"{panel}.textContent.includes('Could not read it')")
        page.js(f"{panel}.querySelector('.sm-close').click(); api.get = realGet; 0")
        self.assertTrue(page.js(f"{shut} && document.activeElement === document.querySelector('.mmap')"), "Close gives the focus back")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 400, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.js("document.querySelector('.mmap').click(); 0")
        page.wait(f"{panel}.classList.contains('open') && {panel}.textContent.includes('Stages')")
        box = page.js(f"(r => [Math.round(r.left), Math.round(r.width)])({panel}.querySelector('.sheet').getBoundingClientRect())")
        self.assertEqual(box, [16, 368], "a phone: the page's width less the frame's margin")
        self.assertTrue(page.js("document.documentElement.scrollWidth <= innerWidth"), "no sideways scroll")
        self.assertEqual(page.errors(), [])

    def test_a_notifications_link_opens_its_card_lit_and_a_pr_no_longer_open_says_so_with_its_github_link(self):
        """A PR notification's click opens the page at #api/215 (bin/core/pagelink.py): its repo's tab, the card
        scrolled to and lit, also through a redraw, a closed fold opened; one of yours goes to My PRs, a merged one
        lights its Merged line (yours on My PRs); one no longer listed gets one line with its GitHub link, once cards
        read after the click are drawn and no check runs, until you choose another tab (ui/cardfocus/)."""
        page = self.page(f"{self.url}#api/215")
        self.assertEqual(page.wait("document.querySelector('#pr-api-215.lit') && tab"), "api")
        self.assertIn("0px 0px 0px 1.5px inset", page.js("getComputedStyle(document.getElementById('pr-api-215')).boxShadow"),
                      "lit: a blue edge")
        self.assertEqual(page.js("[document.querySelectorAll('.cardgone').length, cardWanted]"), [0, None])
        page.js("window.plainLoad = load; load = async () => {}; render(); 0")   # a redraw; no read from here on
        self.assertTrue(page.js("document.getElementById('pr-api-215').classList.contains('lit')"), "lit through a redraw")
        self.assertTrue(page.wait("!document.getElementById('pr-api-215').classList.contains('lit')", timeout=10), "for a moment")
        go = "(hash => { history.replaceState(null, '', hash); dispatchEvent(new HashChangeEvent('hashchange')); return 0; })"
        in_view = "(r => r.top >= 0 && r.bottom <= innerHeight)(document.getElementById('pr-api-215').getBoundingClientRect())"
        page.js("document.body.style.paddingBottom = '4000px'; scrollTo(0, document.body.scrollHeight); 0")
        self.assertFalse(page.js(in_view), "scrolled away first")
        page.js(f"{go}('#api/215')")
        self.assertEqual(page.wait("document.querySelector('#pr-api-215.lit') && tab"), "api")
        self.assertTrue(page.js(in_view), "scrolled to")
        page.js("state.repos.find(r => r.name === 'api').prs.find(p => p.number === 215).turn = 'done'; bandFold.set('done', true);"
                f" {go}('#api/215')")
        self.assertTrue(page.wait("!!document.querySelector('.band.quiet:not(.shut) #pr-api-215.card, .band.quiet:not(.shut) #pr-api-215.row')"
                                  " && document.querySelector('#pr-api-215').classList.contains('lit')"), "its fold opens")
        self.assertFalse(page.js("state.repos.find(r => r.name === 'api').prs.some(p => p.number === 199)"), "not theirs")
        page.js(f"{go}('#api/199')")                       # one of yours, named as the review's notes name it
        self.assertEqual(page.wait("document.querySelector('#mine-api-199.lit') && tab"), ":mine", "on My PRs")
        self.assertEqual(page.js("location.hash"), "#my-prs")
        page.js("state.merged = {mine: [], prs: [mergedUi.fixture({number: 4100, url:"
                f" 'https://github.com/acme/api/pull/4100', mergedAt: new Date().toISOString()}})]}}; {go}('#api/4100')")
        self.assertEqual(page.wait("document.querySelector('#merged-api-8037.lit') && tab"), "api", "its Merged line")
        self.assertEqual(page.js("document.querySelectorAll('.cardgone').length"), 0)
        page.js("state.myPrs = state.myPrs.filter(p => p.number !== 199); state.merged.mine = [mergedUi.fixture({mine: true,"
                " author: 'me', number: 199, url: 'https://github.com/acme/api/pull/199', mergedAt: new Date().toISOString()})];"
                f" {go}('#api/199')")
        self.assertEqual(page.wait("document.querySelector('#merged-api-199.lit') && tab"), ":mine", "your merged one")
        page.js(f"{go}('#api/4242')")
        self.assertEqual(page.js("[document.querySelectorAll('.cardgone').length, tab, cardWanted && cardWanted.pr]"),
                         [0, "api", 4242], "no read since the click: the cards drawn may be older than it")
        page.js("load = plainLoad; load(); 0")             # a read after the click
        page.wait("drawnRead > cardWanted.made")
        self.assertEqual(page.js("state.watcher.checking = true; render(); document.querySelectorAll('.cardgone').length"), 0,
                         "a check runs: its cards may still bring it")
        page.js("state.watcher.checking = false; render(); 0")
        line = "(e => e && [e.textContent, e.querySelector('a') && e.querySelector('a').href])(document.querySelector('.cardgone'))"
        github = page.js("state.repos.find(r => r.name === 'api').url.replace(/\\/pulls$/, '/pull/4242')")
        self.assertTrue(github.endswith("/acme/api/pull/4242"), github)
        self.assertEqual(page.wait(line), ["api #4242 is no longer open. Open on GitHub ↗", github])
        self.assertEqual(page.js("document.querySelector('#prs').firstElementChild.classList.contains('cardgone') && tab"), "api",
                         "on top of its tab")
        page.js("render(); 0")
        self.assertEqual(page.js("document.querySelectorAll('.cardgone').length"), 1, "each draw: one line, until it shows")
        page.js("chooseTab('web'); 0")
        self.assertEqual(page.js("[document.querySelectorAll('.cardgone').length, cardWanted]"), [0, None], "another tab")
        page.js("chooseTab('api'); 0")
        self.assertEqual(page.js("document.querySelectorAll('.cardgone').length"), 0, "not again")
        self.assertEqual(page.errors(), [])

    def paused_row_and_busy_question(self, page):
        """Item: "Moving a PR to the front of a full queue pauses a running review and starts it" (bin/pausepass.py,
        specs/workers8-accepted.png column 4). Each running row of the Review queue has Pause; a paused one, after the
        ones that run, shows the pause mark and "paused at 19:12 · goes on next, in its own session", with Resume and
        Stop; every mark sits in one 18 px column. Its card says Paused · goes on next, with Go first (Resume). A press
        that sends a PR to the front of a busy queue gets the question: three answers, the first focused, and "Do
        this every time"; the answer goes back as review-busy. Part of the review line's test: no page of its own."""
        page.call("Emulation.clearDeviceMetricsOverride", {})
        page.js("applyTheme(themeChoice()); chooseTab('all'); 0")
        page.js("load = () => Promise.resolve(); window.sent = []; post = async (path, body) => { sent.push(body);"
                " return body.action === 'review-now' ? {ok: true, message: 'web #81 moved to the front', busy: {key: 'web#81',"
                " queue: 'prs', title: 'The PR-review worker is busy', sub: 'Start web #81 now?', pause: {repo: 'api', pr: 209,"
                " title: 'Pause api #209 and start it', text: 'api #209 started by itself at 19:02.'}, add: {title: 'Add another"
                " worker and start it', text: '2 reviews at the same time: more of your usage at once.'}, wait: {title:"
                " 'Wait at the front', text: 'It starts when a worker is free.'}}} : {ok: true, message: 'done'}; }; 0")
        page.js(self.LINE + "; render(); 0")
        acts = "[...document.querySelectorAll('#lineList .item.now .lpause button')].map(b => [b.textContent, b.dataset.bgAct])"
        self.assertEqual(page.js(acts), [["Pause", "review-pause"]], "the running row: Pause")
        page.click("#lineList .item.now .lpause button")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("[sent[0].action, sent[0].repo, sent[0].pr]"), ["review-pause", "api", 209])
        page.js("(() => { const pr = state.repos.find(x => x.name === 'api').prs.find(p => p.number === 209);"
                " pr.background = Object.assign({}, pr.background, {paused: new Date().toISOString(), attach: 'tmux attach'});"
                " pr.turn = 'reviewing'; state.background.running = []; })(); render(); 0")
        row = ("(r => [r.querySelector('.pos .pausemark') !== null, r.querySelector('.lwhy').textContent,"
               " [...r.querySelectorAll('.lpause button')].map(b => b.textContent),"
               " Math.round(r.querySelector('.pos').getBoundingClientRect().width)])(document.querySelector('#lineList .item.paused'))")
        found = page.js(row)
        self.assertEqual((found[0], found[2], found[3]), (True, ["Resume", "Stop"], 18))
        self.assertRegex(found[1], r"^paused at " + NEAR + r" · goes on next, in its own session$")
        card = "(c => [c.querySelector('.lockbox .what').textContent, c.querySelector('[data-bg-act=\"review-resume\"]').textContent])(document.getElementById('pr-api-209'))"
        page.wait("document.getElementById('pr-api-209') !== null")
        self.assertEqual(page.js(card), ["Paused · goes on next", "Go first"])
        page.js("act('review-now', null, {repo: 'web', pr: 81}); 0")
        page.wait("document.getElementById('dialog').classList.contains('open') && document.querySelectorAll('#dlgBody [data-how]').length === 3")
        self.assertEqual(page.js("[$('dlgTitle').textContent, $('dlgSub').textContent, [...document.querySelectorAll('#dlgBody [data-how] b')]"
                                 ".map(b => b.textContent), document.activeElement.dataset.how]"),
                         ["The PR-review worker is busy", "Start web #81 now?",
                          ["Pause api #209 and start it", "Add another worker and start it", "Wait at the front"], "pause"])
        page.js("$('busyAlways').checked = true; 0")
        page.click('#dlgBody [data-how="pause"]')
        page.wait("sent.length === 3")
        self.assertEqual(page.js("[sent[2].action, sent[2].repo, sent[2].pr, sent[2].how, sent[2].always]"),
                         ["review-busy", "web", 81, "pause", True])
        self.assertEqual(page.errors(), [])

    def test_each_queue_sets_its_workers_with_the_stepper_and_a_raise_asks_first(self):
        """The maintainer: "I want to choose how many agents work at the same time for given jobs, like PR reviews and
        My PRs", then "a big number and arrows up/down like OpenShift pod number configuration near the title of the
        queue (up/down) N workers" (column A of specs/workers-accepted.png), then look A (mockups/redesign-rows: "I'd go
        with A"). Each queue's head: − N + on a sunken well, "workers" (one: "worker") and "N busy". + asks
        first, as an action (the maintainer: "question should sound like 'Add an extra worker'"; Cancel keeps the old
        number, nothing saved), − saves at once without asking; + at 8 (the maintainer: "also why is max workers
        4?", then "want that" to 8) and − at 1 are greyed, their hover says why, and a press there sends nothing.
        Past 4 the question says what each review took on this Mac and that it asks every time
        (specs/workers8-accepted.png, 1 and 2)."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); window.sent = []; post = async (path, body) => { sent.push(body);"
                " if (body.n > atOnceOf(body.queue) && !body.ack) return {ok: false, ask: {title: 'Add another PR-review worker?',"
                " sub: `${body.n} reviews would run at the same time, each using your Claude usage.`, yes: 'Add a worker',"
                " always: body.n > 4, past: 4, least: 3, costs: body.n > 4 ? [{reviews: 'PR reviews', mb: 410, of: 10}] : [],"
                " quietUntil: new Date(Date.now() + 86400e3).toISOString()}};"
                " const s = JSON.parse(JSON.stringify(state)); s.background.atOnce = Object.assign({prs: 1, mine: 1},"
                " s.background.atOnce, {[body.queue]: body.n}); return {ok: true, message: 'saved', status: s}; }; 0")
        page.js(self.LINE + "; render(); 0")
        heads = ("[...document.querySelectorAll('#lineList .lhead')].map(h => [h.querySelector('.wtitle').textContent,"
                 " h.querySelector('.wstep b').textContent, h.querySelector('.wlab').textContent,"
                 " [...h.querySelectorAll('.wstep .wsb')].map(b => b.textContent).join(' ')])")
        greyed = ("[...document.querySelectorAll('#lineList [data-workers]')].map(b => [b.id, b.getAttribute('aria-disabled'),"
                  " b.getAttribute('aria-disabled') ? b.title : ''])")
        dialog = "document.getElementById('dialog').classList.contains('open')"
        page.js("state.background.atOnce = {prs: 1, mine: 1}; state.background.runs = {prs: ['api#209'], mine: []}; renderLine(); 0")
        self.assertEqual(page.js(heads), [["PR reviews", "1", "worker1 busy", "− +"], ["My PRs", "1", "worker0 busy", "− +"]],
                         "one worker: the singular, − and + around the number")
        self.assertEqual(page.js(greyed), [["wk-prs-down", "true", "1 at least"], ["wk-prs-up", None, ""],
                                           ["wk-mine-down", "true", "1 at least"], ["wk-mine-up", None, ""]], "− first, then +")
        page.click("#wk-prs-down")                        # greyed: nothing sent
        self.assertEqual(page.js("sent.length"), 0)
        page.click("#wk-prs-up")
        page.wait(dialog)
        self.assertEqual(page.js("[$('dlgTitle').textContent, $('dlgSub').textContent, $('dlgBody').textContent]"),
                         ["Add another PR-review worker?", "2 reviews would run at the same time, each using your Claude usage.", ""])
        self.assertRegex(page.js("document.querySelector('#dlgFoot .left').textContent"),
                         r"^A yes keeps this quiet until tomorrow \d\d:\d\d; a higher number asks again after that\.$")
        self.assertEqual(page.js("[document.activeElement.id, $('dlgB1').textContent, $('dlgB2').textContent]"),
                         ["dlgB1", "Cancel", "Add a worker"], "Cancel focused")
        self.assertEqual(page.js(heads)[0][1], "1", "not shown before the yes")
        page.click("#dlgB1")                              # Cancel
        page.wait(f"!{dialog}")
        self.assertEqual((page.js(heads)[0][1], page.js("sent")), ("1", [{"action": "at-once", "queue": "prs", "n": 2}]))
        page.click("#wk-prs-up")
        page.wait(dialog)
        page.click("#dlgB2")                              # Add a worker
        page.wait("sent.length === 3")
        self.assertEqual(page.js("sent[2]"), {"action": "at-once", "queue": "prs", "n": 2, "ack": True})
        page.wait("document.querySelector('#lineList .lhead .wstep b').textContent === '2' && !Object.keys(workersPending).length")
        self.assertEqual(page.js(heads)[0], ["PR reviews", "2", "workers1 busy", "− +"], "two: the plural, one busy")
        page.js("state.background.atOnce = {prs: 4, mine: 1}; state.background.runs.prs = ['a#1', 'a#2', 'a#3', 'a#4']; renderLine(); 0")
        self.assertEqual(page.js(heads)[0], ["PR reviews", "4", "workers4 busy", "− +"])
        self.assertEqual(page.js(greyed)[:2], [["wk-prs-down", None, ""], ["wk-prs-up", None, ""]], "4 is no end any more")
        page.click("#wk-prs-up")                          # past 4: always asks, with what each review took here
        page.wait(dialog)
        self.assertEqual(page.js("[$('dlgTitle').textContent, $('dlgSub').textContent, $('dlgBody').textContent]"),
                         ["Add another PR-review worker?", "5 reviews would run at the same time, each using your Claude usage.",
                          "Each review here used about 410 MB on this Mac.The average of the last 10 PR reviews."])
        self.assertEqual(page.js("[document.querySelector('#dlgBody .costline b').textContent,"
                                 " document.querySelector('#dlgFoot .left').textContent, document.activeElement.id]"),
                         ["410 MB", "Past 4 this asks every time.", "dlgB1"])
        page.click("#dlgB1")                              # Cancel
        page.wait(f"!{dialog}")
        self.assertEqual((page.js("sent[3]"), page.js(heads)[0][1]), ({"action": "at-once", "queue": "prs", "n": 5}, "4"))
        page.js("workerUi.raise({title: 'Add another PR-review worker?', sub: '', yes: 'Add a worker', always: true, past: 4,"
                " least: 3, costs: [{reviews: 'PR reviews', mb: null, of: null}]}, {ask, esc, when}); 0")
        page.wait(dialog)
        self.assertEqual(page.js("$('dlgBody').textContent"), "Each review here used: not known yet.Fewer than 3 PR reviews so far.")
        page.click("#dlgB1")
        page.wait(f"!{dialog}")
        page.js("state.background.atOnce = {prs: 8, mine: 1}; state.background.runs.prs = [1, 2, 3, 4, 5, 6, 7, 8].map(n => 'a#' + n);"
                " renderLine(); 0")
        self.assertEqual(page.js(heads)[0], ["PR reviews", "8", "workers8 busy", "− +"], "up to 8")
        self.assertEqual(page.js(greyed)[:2], [["wk-prs-down", None, ""], ["wk-prs-up", "true", "8 at most"]])
        page.click("#wk-prs-up")
        self.assertEqual((page.js("sent.length"), page.js(dialog)), (4, False), "greyed at 8: nothing sent, nothing asked")
        page.click("#wk-prs-down")                        # lower: no question, shown at once
        self.assertEqual(page.js("document.querySelector('#lineList .lhead .wstep b').textContent"), "7", "at once")
        page.wait("sent.length === 5 && !Object.keys(workersPending).length")
        self.assertEqual((page.js("sent[4]"), page.js(dialog)), ({"action": "at-once", "queue": "prs", "n": 7}, False))
        self.assertEqual(page.js(heads)[0], ["PR reviews", "7", "workers8 busy", "− +"], "a review that runs goes on")
        page.js("post = async (path, body) => { sent.push(body); return {ok: false, message: 'not saved: disk full'}; }; 0")
        page.click("#wk-prs-down")                        # not saved: the number goes back to what is saved
        page.wait("sent.length === 6 && !Object.keys(workersPending).length")
        self.assertEqual(page.js(heads)[0][1], "7", "a failed save shows the number as it was")
        page.js("window.answer = null; post = (path, body) => { sent.push(body); return new Promise(r => answer = r); }; 0")
        page.click("#wk-prs-down")
        page.click("#wk-prs-down")                        # a press while the first is out does nothing
        self.assertEqual((page.js("sent.length"), page.js(heads)[0][1]), (7, "6"))
        page.js("answer({ok: false}); 0")
        page.wait("!Object.keys(workersPending).length")
        self.assertEqual(page.js("document.querySelectorAll('#lineList select').length"), 0, "the dropdown went")
        self.assertEqual(page.js("FIELDS.filter(f => f[0].startsWith('auto_review.at_once')).map(f => [f[0], f[1], f[2], f[4]])"),
                         [["auto_review.at_once.prs", "PR review workers", "number", "reviews"],
                          ["auto_review.at_once.mine", "My PRs workers", "number", "reviews"]], "a number in Settings → Reviews")
        self.assertEqual(page.errors(), [])

    QROWS = "[...document.querySelectorAll('#lineList .item')].map(r => r.querySelector('.what').textContent.split(' · ')[0])"
    DRAG = ("((from, to, after, end) => {{ const row = k => document.querySelector(`#lineList [data-qkey='${{k}}']`);"
            " const grip = row(from).querySelector('.grip'), r = row(to).getBoundingClientRect(), y = after ? r.bottom - 2 : r.top + 2;"
            " const fire = (kind, y) => grip.dispatchEvent(new PointerEvent(kind, {{bubbles: true, pointerId: 1, button: 0, clientY: y}}));"
            " fire('pointerdown', grip.getBoundingClientRect().top + 2); fire('pointermove', y);"
            " const shown = [...document.querySelectorAll('.dropbefore, .dropafter')].map(e => e.dataset.qkey + ' ' + e.className.match(/drop\\w+/)[0]);"
            " if (end === 'escape') document.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}})); else fire('pointerup', y);"
            " return shown; }})({})")

    def test_the_review_queue_drags_into_your_own_order(self):
        """The maintainer: "I want to be able to drag items in the review line and reorder them as I wish". Each
        queued row has a handle (on hover) and Move up / Move down; the running pass has neither; a drop shows a line
        where it lands, moves the row at once and posts queue-order with every queued PR in the new order; a private
        review stays among yours; Escape cancels; Reset to automatic order shows once you placed one."""
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); window.sent = []; post = async (path, body) => { sent.push(body); return {ok: true, message: 'ok'}; }; 0")
        page.js(self.LINE + "; render(); 0")
        self.assertEqual(page.js(self.QROWS), ["api #209", "web #81", "api #215", "web #80", "api #199"])
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .item')].map(r => [!!r.querySelector('.grip'), r.querySelectorAll('.lmove button').length])"),
                         [[False, 0], [True, 2], [True, 2], [True, 2], [True, 2]], "the running pass cannot move")
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList [data-qmove]:disabled')].map(b => b.dataset.qmove)"),
                         ["web#81:-1", "web#80:1", "api#199:-1", "api#199:1"], "the ends of each group")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('#lineList [data-qkey] .lmove')).opacity"), "0", "until hover")
        self.assertFalse(page.js("!!document.getElementById('lineReset')"), "nothing placed: no Reset")
        # Move down by keyboard: the order is posted, the row moves at once, the focus stays on its button
        page.js("document.querySelector('#lineList [data-qkey=\"web#81\"]').focus(); 0")
        page.key("Tab", 9)                                # from the row: its Move up (off at the top), so Move down
        self.assertEqual(page.js("document.activeElement.dataset.qmove"), "web#81:1")
        page.key("Enter", 13)
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent.pop()"), {"action": "queue-order", "order": ["api#215", "web#81", "web#80", "api#199"]})
        self.assertEqual(page.js(self.QROWS), ["api #209", "api #215", "web #81", "web #80", "api #199"],
                         "your order, also the one that waits for its author")
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList .pos')].map(p => p.textContent)"), ["", "1", "2", "–", "1"],
                         "the numbers say what starts when in each queue, as on the cards")
        self.assertEqual(page.js("document.activeElement.dataset.qmove"), "web#81:1", "the focus stays on its button")
        self.assertEqual(page.js("document.getElementById('lineReset').textContent"), "Reset to automatic order")
        # a drag: a line where it lands, then the order; the one waiting for its author to the top of theirs
        self.assertEqual(page.js(self.DRAG.format("'web#80', 'api#215', false")), ["api#215 dropbefore"])
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent.pop()"), {"action": "queue-order", "order": ["web#80", "api#215", "web#81", "api#199"],
                                                 "moved": "web#80"}, "to the top: as Go first (a busy queue asks how)")
        self.assertEqual(page.js(self.QROWS), ["api #209", "web #80", "api #215", "web #81", "api #199"])
        self.assertEqual(page.js("document.querySelectorAll('.dragging, .dropbefore, .dropafter').length"), 0)
        self.assertEqual(page.js(self.DRAG.format("'api#215', 'web#81', true")), ["web#81 dropafter"])
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent.pop()")["order"], ["web#80", "web#81", "api#215", "api#199"], "below the last: last")
        # never into the other group, Escape cancels, a drop where it was posts nothing
        self.assertEqual(page.js(self.DRAG.format("'api#199', 'web#81', false")), [], "a private review stays among yours")
        self.assertEqual(page.js(self.DRAG.format("'web#81', 'web#80', false, 'escape'")), ["web#80 dropbefore"])
        self.assertEqual(page.js(self.DRAG.format("'web#81', 'web#81', false")), [])
        self.assertEqual(page.js("[sent.length, document.querySelectorAll('.dragging').length, queueDragging]"), [0, 0, False])
        # the handle opens no card; Reset posts reset
        page.js("location.hash = ''; document.querySelector('#lineList [data-qkey=\"web#81\"] .grip').click(); 0")
        self.assertEqual(page.js("[location.hash, cardWanted]"), ["", None], "the handle is not a link to its card")
        page.click("#lineReset")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent.pop()"), {"action": "queue-order", "reset": True})
        # quick presses: one request at a time, the last order goes next, nothing lost
        page.js(self.LINE + "; render(); post = (path, body) => { sent.push(body); return new Promise(go => setTimeout(() => go({ok: true, message: 'ok'}), 300)); };"
                " document.querySelector('[data-qmove=\"web#81:1\"]').click(); document.querySelector('[data-qmove=\"web#81:1\"]').click(); 0")
        page.wait("sent.length === 2 && !orderSending")
        self.assertEqual(page.js("sent.splice(0).map(b => b.order.join(' '))"),
                         ["api#215 web#81 web#80 api#199", "api#215 web#80 web#81 api#199"])
        self.assertEqual(page.js(self.QROWS)[1:4], ["api #215", "web #80", "web #81"])
        # Move up on the row that becomes first: its Move up is off, the keyboard goes to its Move down
        page.js("post = async (path, body) => { sent.push(body); return {ok: true, message: 'ok'}; };"
                " document.querySelector('#lineList [data-qkey=\"api#215\"]').focus(); 0")
        page.key("Tab", 9)
        while page.js("document.activeElement.dataset.qmove") == "api#215:-1" and page.js("queueKeys().theirs[0]") != "api#215":
            page.key("Enter", 13)
        self.assertEqual([page.js("queueKeys().theirs[0]"), page.js("document.activeElement.dataset.qmove")], ["api#215", "api#215:1"])
        # a phone: no hover, so the handle and Move up / down always show, and nothing sticks out
        page.call("Emulation.setDeviceMetricsOverride", {"width": 390, "height": 900, "deviceScaleFactor": 1, "mobile": True})
        page.call("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 1})
        self.assertTrue(page.js("matchMedia('(hover: none)').matches"))
        page.js("render(); 0")
        self.assertEqual(page.js("[getComputedStyle(document.querySelector('#lineList [data-qkey] .lmove')).opacity,"
                                 " getComputedStyle(document.querySelector('#lineList [data-qkey] .grip')).visibility]"), ["1", "visible"])
        self.assertEqual(page.js("[...document.querySelectorAll('#lineList *')].filter(e => { const r = e.getBoundingClientRect(),"
                                 " b = $('lineList').getBoundingClientRect(); return r.width && (r.left < b.left - 0.5 || r.right > b.right + 0.5); }).length"), 0)
        self.assertEqual(page.errors(), [])

    def test_the_panel_s_queued_rows_move_too(self):
        """The menu-bar panel's queued list: the same handle and Move up / down in each row's hover actions, and
        Reset to automatic order under it."""
        page = self.panel()
        page.js("load = () => Promise.resolve(); window.sent = []; post = async (path, body) => { sent.push(body); return {ok: true, message: 'ok'}; };"
                + self.LINE + "; panelPick = 'queued'; renderPanel(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr')].map(r => [r.dataset.qkey, !!r.querySelector('.grip'),"
                                 " [...r.querySelectorAll('[data-qmove]')].map(b => b.textContent + (b.disabled ? ' off' : ''))])"),
                         [["web#81", True, ["↑ off", "↓"]], ["api#215", True, ["↑", "↓"]], ["web#80", True, ["↑", "↓ off"]],
                          ["api#199", True, ["↑ off", "↓ off"]]], "PR reviews, then My PRs")
        page.js("window.opened = []; window.open = (...a) => { opened.push(a); return null; };"
                " document.querySelector('#panelBody [data-qmove=\"api#215:-1\"]').click(); 0")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("[sent.pop(), opened.length]"),
                         [{"action": "queue-order", "panel": True, "order": ["api#215", "web#81", "web#80", "api#199"],
                           "moved": "api#215"}, 0])
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr .pn')].map(n => n.textContent)"), ["starting", "2nd", "waits", "starting"],
                         "your order; one that waits for its author has no number; a free worker takes the first of each")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr')].map(r => r.dataset.qkey)").__len__(), 4)
        self.assertEqual(page.js("document.querySelector('#panelBody .pr').dataset.qkey"), "api#215")
        page.click("#panelReset")
        page.wait("sent.length === 1")
        self.assertEqual(page.js("sent.pop()"), {"action": "queue-order", "panel": True, "reset": True})
        self.assertEqual(page.errors(), [])

    # ---------- /panel: the menu-bar icon's panel ----------

    def panel(self, before=None):
        """/panel at the popover's width; the app's "closed" so no refresh replaces what a test sets in state."""
        page = self.page(f"{self.base}/panel?t={self.token}", before=before,
                         ready="document.querySelectorAll('#panelBody .ptile').length === 4 && document.querySelectorAll('#panelBody .pr').length > 0")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 300, "height": 700, "deviceScaleFactor": 1, "mobile": False})
        page.js("panelShown(false); 0")
        return page

    MENU_BAR_STOPS = ["Power.", "Time between checks.", "Check now.", "The state.", "Check steps.", "Your turn.", "Reviewing.", "Queued.", "My PRs.",
                      "Switches.", "The menu."]           # Update.: with a new release only; Quit.: in the app's panel only
    TOUR_ROWS = "[...document.querySelectorAll('#tourChapters [role=menuitem]')].map(b => b.textContent)"

    def panel_fits(self, page):
        """The view as tall as the panel's page, as the app sizes its panel (panelSize), and the tour placed again."""
        height = page.js("$('page').offsetHeight")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 300, "height": height, "deviceScaleFactor": 1, "mobile": False})
        page.js(f"new Promise(done => {{ const wait = () => innerHeight === {height}"
                " ? requestAnimationFrame(() => requestAnimationFrame(done)) : setTimeout(wait, 10); wait(); })")
        page.js("placeTour(); 0")

    def test_the_menu_bar_panel_has_its_own_short_tour(self):
        """Item: "The menu-bar panel has its own short tour." The maintainer (2026-10-09): "doesn't cover the whole
        app", then "go, queue them" to its own short walk, shown only in the desktop app. The panel walks only chapter 5,
        in its order: line 1's buttons, the state, each tile in order, picked while its stop shows and lit with its
        list, then the switches and the menu's rows. Its card stays inside the panel, which is as tall as its page,
        beside what it lights; the tile you had picked comes back after; closing the panel ends it. A tile with an
        empty list shows an example row there, inert, tagged Example after its repo. The panel's Errors view gives
        way to its tiles for the walk."""
        page = self.panel()
        page.js("panelPick = 'queued'; renderPanel(); panelErrors(true); startTour('panel'); 0")
        self.assertEqual(page.js("[panelErrOpen, document.body.classList.contains('perr')]"), [False, False], "its tiles back")
        n = len(self.MENU_BAR_STOPS)
        self.assertEqual(page.js("tourSteps.map(s => s.title)"), self.MENU_BAR_STOPS)
        before, tiles = None, []
        for at, title in enumerate(self.MENU_BAR_STOPS):
            page.js(f"tourAt = {at}; showTourStep(); 0")
            page.wait(self.TOUR_READY)
            self.panel_fits(page)
            with self.subTest(stop=title):
                self.assertEqual(page.js(self.TOUR_NOW)[1:3], [f"Menu-bar panel · {at + 1} of {n}", title])
                self.assertEqual(page.js(self.TOUR_LIT), [True, True, True], "lit, the card inside the panel and beside it")
                now = page.js(self.TOUR_PLACE)
                if before:
                    self.assertTrue(self.reads_after(before, now) or self.takes_its_place(before, now), (before, now))
                before = now
                tile = page.js("tourSteps[tourAt].tile || null")
                if tile:
                    tiles.append(tile)
                    self.assertEqual(page.js("[panelPick, document.querySelector('#panelBody [aria-selected=true]').dataset.tile]"), [tile, tile],
                                     "its tile picked")
                    self.assertTrue(page.js("tourTargets(tourSteps[tourAt]).some(e => e.matches('.plist'))"), "its list lit, or its example")
        self.assertEqual(tiles, ["me", "reviewing", "queued", "mine"], "the tiles in order")
        self.assertEqual(page.js(self.TOUR_NOW)[3:6], ["Done", "", False], "the panel's only chapter: no next one")
        page.click("#tourNext")
        self.assertEqual(page.js("[$('tour').hidden, panelPick, $('page').inert]"), [True, "queued", False], "Done: your tile back")

        page.js("startTour(); 0")                         # the menu of chapters, in the panel: its own only
        self.assertEqual(page.js(self.TOUR_ROWS), ["Menu-bar panel"])
        page.key("Escape", 27)
        page.js("startTour('main'); 0")
        self.assertTrue(page.js("$('tour').hidden"), "the page's chapters are never walked in the panel")
        page.js("startTour('panel'); panelShown(false); 0")
        self.assertTrue(page.js("$('tour').hidden"), "the panel closed: its tour ends")

        page.js("state.repos.forEach(r => r.prs.forEach(p => { if (p.turn === 'me' || p.turn === 'ready') p.turn = 'author'; }));"
                " renderPanel(); startTour('panel'); tourAt = tourSteps.findIndex(s => s.tile === 'me'); showTourStep(); 0")
        page.wait(self.TOUR_READY)
        self.assertEqual(page.js("[$('tourEx').textContent, document.querySelectorAll('.tourex').length,"
                                 " [...document.querySelectorAll('.tourex .extag')].map(t => t.textContent), document.querySelector('.tourex').inert,"
                                 " !!document.querySelector('.tourex .pr > .tag + .extag'), document.querySelectorAll('.tourex [data-url], .tourex [href]').length]"),
                         ["An example: nothing waits for you right now.", 1, ["Example"], True, True, 0], "Your turn empty: an example row")
        self.panel_fits(page)
        self.assertEqual(page.js(self.TOUR_LIT), [True, True, True])
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('tour').hidden, document.querySelectorAll('.tourex').length]"), [True, 0])
        self.assertEqual(page.errors(), [])

    def test_the_menu_bar_chapter_is_offered_in_the_apps_window_and_its_panel_walks_it_once_by_itself(self):
        """Item: "The menu-bar panel has its own short tour." A browser never offers it. The app's window offers it last
        in the menu of chapters, and Settings' last card says Next: Menu-bar panel; either posts "panel-tour" (the app
        opens its panel at #tour/panel) and the window's tour ends. The app's panel walks it once by itself at its
        first open, once its tiles show, never again; the first setup's way in (#tour/main) makes it walk it again."""
        page = self.page()
        page.js("startTour(); 0")
        self.assertNotIn("Menu-bar panel", page.js(self.TOUR_ROWS), "a browser: not offered")
        page.key("Escape", 27)
        page.js("window.told = []; window.webkit = {messageHandlers: {app: {postMessage: m => typeof m === 'string' && told.push(m)}}};"
                " startTour(); 0")
        self.assertEqual(page.js(self.TOUR_ROWS), ["Main page", "My PRs", "Panels and menus", "Settings", "Menu-bar panel"])
        page.click('#tourChapters [data-chapter="panel"]')
        self.assertEqual(page.js("[told, $('tour').hidden, $('page').inert]"), [["panel-tour"], True, False], "the app's panel walks it")
        page.js("told.length = 0; startTour('settings'); tourBegin(TOUR.findIndex(c => c.id === 'settings'), true); 0")
        page.wait("cfgDrawn !== ''")
        self.assertEqual(page.js(self.TOUR_NOW)[2:5], ["Save.", "Done", "Next: Menu-bar panel"])
        page.click("#tourNextChapter")
        self.assertEqual(page.js("[told, $('tour').hidden]"), [["panel-tour"], True])
        page.wait("!$('settings').classList.contains('open')")
        self.assertEqual(page.errors(), [])

        before = ("window.webkit = {messageHandlers: {panel: {postMessage: () => {}}}};"   # the app's panel, never walked
                  " try { localStorage.removeItem('prwatch.panelTour'); } catch (e) {}")
        panel = self.page(f"{self.base}/panel?t={self.token}", before=before, ready="!document.getElementById('tour').hidden")
        self.assertEqual(panel.js("[$('tourCount').textContent.split(' · ')[0], $('tourTitle').textContent, tourSteps.at(-1).title,"
                                  " localStorage.getItem('prwatch.panelTour')]"),
                         ["Menu-bar panel", "Power.", "Quit.", "1"], "its first open walks it, Quit too")
        panel.js("panelShown(false); panelShown(true); 0")
        self.assertIsNone(Sandbox.within(lambda: not panel.js("$('tour').hidden"), 1), "once: never again by itself")
        panel.js("history.replaceState(null, '', location.pathname + location.search + '#tour/main'); tourPlace.fromHash(); 0")
        self.assertIsNone(panel.js("localStorage.getItem('prwatch.panelTour')"), "the first setup's way in: walked again")
        panel.js("panelShown(false); panelShown(true); 0")
        panel.wait("!$('tour').hidden && $('tourTitle').textContent === 'Power.'")
        self.assertEqual(panel.errors(), [])

    def test_the_panels_check_now_says_checking_from_the_press_until_its_answer(self):
        """The panel's status line, as the dashboard's chip: "Checking" from the press of its Check now until the answer,
        also after a read in between; then the state the answer carries."""
        page = self.panel()
        page.js(self.PRESS)
        self.assertEqual(page.js("$('chipText').textContent"), "45 s ago")
        page.js("checkNow(); 0")
        self.assertEqual(page.js("$('chipText').textContent"), "Checking", "at once")
        page.js(self.BETWEEN)
        self.assertEqual(page.js("$('chipText').textContent"), "Checking", "after a read in between")
        page.js(self.ANSWER)
        self.assertEqual(page.js("$('chipText').textContent"), "just now")
        self.assertEqual(page.errors(), [])

    PANEL_ROWS = "[...document.querySelectorAll('#panelBody .pr')].map(r => [r.querySelector('.tag').textContent, r.querySelector('.pn').textContent])"

    def test_the_panel_is_compact_power_the_state_check_now_tiles_rows_and_menu_rows(self):
        """The maintainer: "this is too big for a tray app". 300 px, 12 px system type, no title. Line 1, buttons
        only: Power at the far left, at the right one joined shape, the picker then Check now at the far right edge (the
        maintainer: "and move the check button to the right"; Pause is gone); a line, then the state;
        four count tiles (your turn by default); one-line rows; native-menu rows (Automatic review, Notifications;
        Open the dashboard, Logs, Errors, Settings…); nothing of the dashboard's grid; nothing sticks out at 300 px."""
        page = self.panel()
        shown = "(e => !!(e && e.getClientRects().length))"
        self.assertEqual(page.js(f"['powerBtn', 'chip', 'everyPick', 'runBtn', 'panelStatus', 'panelBody', 'panelFoot', 'autoSw', 'notifySw']"
                                 f".filter(id => !{shown}($(id)))"), [])
        self.assertEqual(page.js(f"['title', 'bellBtn', 'tabs', 'prs', 'repoList', 'timeline', 'themeBtn', 'gearBtn', 'owner',"
                                 f" 'pauseNote', 'panelErrView'].filter(id => {shown}($(id)))"), [], "the dashboard's parts stay there")
        self.assertEqual(page.js("[...$('panelTool').children].map(e => e.id || e.className)"), ["powerBtn", "seg"])
        self.assertEqual(page.js("[...document.querySelector('#panelTool .seg').children].map(e => e.id)"), ["everyPick", "runBtn"],
                         "the picker, then Check now: one shape")
        self.assertEqual(page.js("[...$('panelStatus').children].map(e => e.id)"), ["chip", "needsYou"],
                         "the state on its own line, then what needs your call")
        self.assertEqual(page.js("$('needsYou').textContent"), "", "nothing waits: the state alone")
        left, right, gap = page.js("[$('powerBtn').getBoundingClientRect().left, innerWidth - $('runBtn').getBoundingClientRect().right,"
                                   " $('runBtn').getBoundingClientRect().left - $('everyBtn').getBoundingClientRect().right]")
        self.assertLessEqual(left, 12, "Power at the far left")
        self.assertLessEqual(right, 12, "Check now at the far right edge")
        self.assertLess(abs(gap), 2, "joined to the picker: no gap")
        seg = page.js("(s => { const c = getComputedStyle(s), a = $('everyBtn').getBoundingClientRect(), b = $('runBtn').getBoundingClientRect();"
                      " return [c.borderTopLeftRadius, c.overflow, Math.round(a.height), Math.round(b.height), Math.round(a.top) === Math.round(b.top)]; })"
                      "(document.querySelector('#panelTool .seg'))")
        self.assertEqual(seg, ["6px", "hidden", 24, 24, True], "one rounded outline, both 24 px high")
        self.assertEqual(page.js("['everyPick', 'runBtn'].every(id => Math.abs($(id).getBoundingClientRect().top"
                                 " - $('powerBtn').getBoundingClientRect().top) < 4)"), True, "one line")
        self.assertEqual(page.js("[$('runBtn').textContent, $('runBtn').classList.contains('primary'), $('everyBtn').textContent]"),
                         ["Check now", True, "1m between"])
        self.assertRegex(page.js("$('chipText').textContent"), r"^(Checking|just now|\d+ (s|min) ago)$")
        self.assertEqual(page.js("getComputedStyle(document.body).fontSize"), "12.5px")
        self.assertEqual(page.js("[...document.querySelectorAll('.ptile')].map(t => [t.querySelector('span').textContent, t.getAttribute('aria-selected')])"),
                         [["your turn", "true"], ["reviewing", "false"], ["queued", "false"], ["my PRs", "false"]])
        self.assertEqual(page.js("document.querySelector('[data-tile=me] b').textContent"), "2")
        self.assertEqual(page.js(self.PANEL_ROWS), [["api", "#215"], ["api", "#209"]], "Your turn, smallest first")
        self.assertEqual(page.js("document.querySelector('.pcap').textContent"), "Your turn · 2click a row: GitHub")
        self.assertLessEqual(page.js("Math.max(...[...document.querySelectorAll('.pr')].map(r => r.offsetHeight))"), 26, "one line a row")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelFoot .mi')].filter(e => e.getClientRects().length)"
                                 ".map(e => e.textContent.trim().replace(/\\s+/g, ' ').replace(/\\d+$/, ''))"),
                         ["Automatic review?", "Notifications?", "Auto-rebase?", "Private review?", "Open the dashboard⌘D", "Logs", "Errors", "Sessions", "Settings…⌘,"])
        self.assertTrue(page.js("$('panelQuitRow').hidden"), "a browser has no app to quit")
        self.assertEqual(page.js("[$('panelDash').getAttribute('href'), $('panelSettings').getAttribute('href')]"),
                         [f"/?t={self.token}", f"/?t={self.token}#settings"])
        self.assertLessEqual(page.js("document.documentElement.scrollWidth"), 300)
        page.js("window.fetched = 0; (real => { fetch = (...args) => { if (String(args[0]).startsWith('/api/status')) fetched++;"
                " return real(...args); }; })(fetch); 0")
        self.assertTrue(page.js("asleep()"), "closed: the timers ask nothing")
        page.js("panelShown(true); 0")
        self.assertEqual((page.wait("fetched"), page.js("asleep()")), (1, False), "opened: read at once")
        self.assertEqual(page.errors(), [])
        dashboard = self.page()                            # none of the panel's parts on the dashboard
        self.assertEqual(dashboard.js("['panelTool', 'panelBody', 'panelFoot', 'panelErrView'].concat([...document.querySelectorAll('.poffline')])"
                                      ".filter(e => (typeof e === 'string' ? $(e) : e).getClientRects().length)"), [])
        self.assertEqual(dashboard.js("[[...$('controls').children].map(e => e.id).filter(Boolean), !!$('powerBtn').closest('header .hright')]"),
                         [["runBtn", "everyPick"], True], "its controls where they were: Check now and the picker, Power at the header's right")

    def test_a_tile_picks_the_list_and_opens_nothing(self):
        """The maintainer: "it's unclear what happens when I click on the other cards". A tile picks what the list
        shows (outlined, a caption naming it), and never opens the dashboard: reviewing (its step), queued (in order,
        "next" first), my PRs (their private review's state). A list with no rows is not shown; past 5, "+N more"."""
        page = self.panel()
        page.js(self.LINE + "; renderPanel(); window.opened = []; window.open = (...a) => { opened.push(a); return null; }; 0")
        start = page.js("location.href")
        page.click('[data-tile="reviewing"]')
        self.assertEqual(page.js("[document.querySelector('[data-tile=reviewing]').getAttribute('aria-selected'),"
                                 " document.querySelector('[data-tile=me]').getAttribute('aria-selected'), document.querySelector('.pcap').textContent]"),
                         ["true", "false", "Reviewing now · 2Stop ends the pass"])
        self.assertEqual(page.js(self.PANEL_ROWS), [["api", "step 3/6"], ["api", "step 4/6"]], "this Mac's pass first, then the one by hand")
        page.click('[data-tile="queued"]')
        self.assertEqual(page.js(self.PANEL_ROWS), [["web", "starting"], ["api", "2nd"], ["web", "3rd"], ["api", "starting"]],
                         "each queue's own places: a free worker of each takes its first (ui/queuestart/)")
        page.js("state.background.runs = {prs: ['api#209'], mine: ['api#198']}; renderPanel(); 0")
        self.assertEqual(page.js(self.PANEL_ROWS), [["web", "next"], ["api", "2nd"], ["web", "3rd"], ["api", "next"]],
                         "every worker busy: your private review is next in its own")
        self.assertIn("4 of 10 passes today", page.js("document.querySelector('.pnote').textContent"))
        page.click('[data-tile="mine"]')
        self.assertEqual(page.js("document.querySelector('.pcap').textContent"),
                         f"My PRs · {page.js('state.myPrs.length')} · private reviewsnothing goes to GitHub")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr .pn')].map(n => n.textContent)"),
                         page.js("state.myPrs.map(p => ({p, s: mineState(p)})).sort((a, b) => a.s.rank - b.s.rank).slice(0, 5)"
                                 ".map(x => x.s.word.replace(/<[^>]+>/g, '').replace(/^./, c => c.toLowerCase()))"))
        self.assertEqual(page.js("[location.href, opened.length]"), [start, 0], "a tile opens nothing")
        page.js("state.background.running = []; state.repos.forEach(r => r.prs.forEach(p => { delete p.background; if (p.turn === 'reviewing') p.turn = 'author'; }));"
                " panelPick = 'reviewing'; renderPanel(); 0")
        self.assertEqual(page.js("[document.querySelector('[data-tile=reviewing]').classList.contains('zero'),"
                                 " document.querySelectorAll('#panelBody .pr, .pcap').length]"), [True, 0], "no rows: no list, no caption")
        page.js("(r => { const one = r.prs.find(p => p.number === 215);"
                " for (let i = 0; i < 5; i++) r.prs.push(Object.assign({}, one, {number: 900 + i, lines: 1000 + i})); })"
                "(state.repos.find(r => r.name === 'api')); panelPick = 'me'; renderPanel(); 0")
        self.assertEqual(page.js("[document.querySelectorAll('#panelBody .pr').length, document.querySelector('.pmore').textContent,"
                                 " document.querySelector('.pmore').getAttribute('href')]"), [5, "+2 more", f"/?t={self.token}"])
        self.assertEqual(page.errors(), [])

    # the last post, its press page (random per page) shown as its type
    PRESS_ASKED = "(([p, b]) => [p, Object.assign({}, b, {pressPage: typeof b.pressPage})])(asked.pop())"

    def test_the_panel_s_rows_act_in_place(self):
        """A row shows its card's actions on hover in place of its number, and GitHub ↗; they post what the card's
        do; a click on the row opens the PR on GitHub in the browser, not the dashboard."""
        page = self.panel()
        page.js("load = () => Promise.resolve(); 0")      # what the test sets stays
        page.js(self.LINE + "; state.background.running = []; delete state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209).background;"
                " state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209).queued = {why: 'auto', place: 5};"
                " window.asked = []; post = async (path, body) => { asked.push([path, body]); return {ok: false, message: 'not now'}; };"
                " window.opened = []; window.open = (...args) => { opened.push(args); return null; }; renderPanel(); 0")
        row = "(n => [...document.querySelectorAll('#panelBody .pr')].find(r => r.title.includes('#' + n + ':')))"
        self.assertEqual(page.js(f"(r => [getComputedStyle(r.querySelector('.pacts')).display, getComputedStyle(r.querySelector('.pn')).display])({row}(215))"),
                         ["none", "block"], "the number until hover")
        page.js(f"{row}(215).focus(); 0")
        self.assertEqual(page.js(f"(r => [getComputedStyle(r.querySelector('.pacts')).display, getComputedStyle(r.querySelector('.pn')).display,"
                                 f" [...r.querySelectorAll('.pacts > *')].map(b => b.textContent)])({row}(215))"),
                         ["flex", "none", ["Go first", "GitHub ↗"]])
        page.js(f"{row}(215).querySelector('[data-revnow]').click(); 0")
        page.wait("asked.length === 1")
        self.assertEqual(page.js(self.PRESS_ASKED), ["/api/action", {"action": "review-now", "panel": True, "repo": "api", "pr": 215,
                                                                     "pressPage": "string", "pressNumber": 1}],
                         "Go first: the card's Review now")
        page.js(f"{row}(215).querySelector('.ptitle').click(); 0")
        self.assertEqual(page.js("opened.pop()"), ["https://github.com/acme/api/pull/215", "_blank", "noopener"], "the row: GitHub")
        self.assertEqual(page.js(f"(a => [a.getAttribute('href'), a.target])({row}(215).querySelector('.pacts a'))"),
                         ["https://github.com/acme/api/pull/215", "_blank"])
        page.js("state.repos.forEach(r => r.prs.forEach(p => delete p.queued)); renderPanel(); 0")
        self.assertEqual(page.js(f"[...{row}(215).querySelectorAll('.pacts > *')].map(b => b.textContent)"), ["Review now", "GitHub ↗"])
        page.js(f"{row}(215).querySelector('[data-revnow]').click(); 0")
        page.wait("asked.length === 1")
        self.assertEqual(page.js(self.PRESS_ASKED), ["/api/action", {"action": "review-now", "panel": True, "repo": "api", "pr": 215,
                                                                     "pressPage": "string", "pressNumber": 2}],
                         "the second press: the next number")
        page.js("(p => { p.turn = 'ready'; p.head = 'abc1234'; })(state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209)); renderPanel(); 0")
        self.assertEqual(page.js(f"[{row}(209).querySelector('.pn').textContent, [...{row}(209).querySelectorAll('.pacts > *')].map(b => b.textContent)]"),
                         ["ready", ["Approve", "Review now", "GitHub ↗"]], "ready for your approval: Approve, and a full review")
        page.js(f"{row}(209).querySelector('[data-approve]').click(); 0")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("asked.pop()"), ["/api/approve", {"repo": "api", "pr": 209, "head": "abc1234"}], "Approve: the card's")
        page.js("state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209).background = {phase: 'open'}; renderPanel(); 0")
        self.assertEqual(page.js(f"[...{row}(209).querySelectorAll('.pacts > *')].map(b => [b.textContent, b.title])"),
                         [["Approve", page.js(f"{row}(209).querySelector('[data-approve]').title")],
                          ["Review now", page.js(f"{row}(209).querySelector('[data-revnow]').title")],
                          ["End session", "The review is done; this ends its session early. Nothing changes on GitHub."],
                          ["GitHub ↗", page.js(f"{row}(209).querySelector('.pacts a').title")]], "its review done, its session open")
        page.js(f"{row}(209).querySelector('[data-bg]').click(); 0")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("asked.pop()"), ["/api/action", {"action": "review-close", "panel": True, "repo": "api", "pr": 209}],
                         "End session asks nothing: the card's")
        page.js("(p => { p.turn = 'reviewing'; p.background = {phase: 'reviewing', startedAt: new Date().toISOString()}; })"
                "(state.repos.find(r => r.name === 'api').prs.find(p => p.number === 209)); state.background.running = ['api#209']; panelPick = 'reviewing'; renderPanel(); 0")
        page.js(f"{row}(209).querySelector('[data-bg]').click(); 0")
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js("$('dlgTitle').textContent"), "Stop the review of api #209?", "Stop asks first, as on the card")
        page.click("#dlgB1")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("asked.pop()"), ["/api/action", {"action": "review-stop", "panel": True, "repo": "api", "pr": 209}])
        page.js("Object.assign(state.myPrs[0], {current: true, review: {head: 'abc1234', reviewedAt: new Date().toISOString(),"
                " findings: [{id: 'f1', file: 'a.py', text: 'A finding'}]}}); panelPick = 'mine'; renderPanel(); 0")
        mine = page.js("(p => p.repo + '#' + p.number)(state.myPrs.find(p => p.review && p.current && (p.review.findings || []).some(f => !f.mark)))")
        self.assertIn("Copy prompt", page.js(f"[...document.querySelectorAll('#panelBody .pr')].find(r => r.querySelector('[data-copy=\"{mine}\"]')).textContent"))
        self.assertEqual(page.js(f"document.querySelector('#panelBody [data-copy=\"{mine}\"]').title"),
                         "The open findings as text, to paste into a session open in this repo", "says what is copied, as on the card")
        # the most buttons a row has: Copy prompt (behind main), Review now (pushed since its review), GitHub; inside 300 px
        page.js("(p => { delete p.queued; delete p.background; p.current = false; p.behindMain = {behind: 3};"
                " state.myPrs.forEach(o => { if (o !== p) o.review = null; }); })(state.myPrs[0]); renderPanel(); 0")
        page.js("document.querySelector('#panelBody .pr').focus(); 0")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr')[0].querySelectorAll('.pacts > *')].map(b => b.textContent)"),
                         ["Copy prompt", "Review now", "GitHub ↗"])
        self.assertEqual(page.js("document.querySelector('#panelBody .pr [data-rebase]').title"),
                         "The branch's state as text, to paste into a session open in this repo")
        self.assertEqual(page.js("[...document.querySelectorAll('#panelBody .pr .pacts > *')].filter(b => b.getClientRects().length"
                                 " && b.getBoundingClientRect().right > innerWidth).length + (document.documentElement.scrollWidth > 300)"), 0,
                         "a row's buttons stay inside the panel")
        page.js("document.querySelector('#panelBody [data-revmine]').click(); 0")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("asked.pop()"), ["/api/action", {"action": "review-mine", "panel": True, "repo": "api",
                                                                  "pr": page.js("state.myPrs[0].number")}], "a private review: the card's")
        page.js("(p => { p.background = {phase: 'reviewing', startedAt: new Date().toISOString(), progress: {step: 2, of: 4}}; })(state.myPrs[0]);"
                " state.background.running = ['api#' + state.myPrs[0].number]; panelPick = 'reviewing'; renderPanel(); 0")
        self.assertIn("step 2/4", page.js("document.querySelector('#panelBody [data-mine]').closest('.pr').querySelector('.pn').textContent"),
                      "a private pass: its own steps")
        page.js("document.querySelector('#panelBody [data-bg][data-mine]').click(); 0")
        page.wait("$('dialog').classList.contains('open')")
        self.assertNotIn("claim", page.js("$('dlgSub').textContent"), "a private review has no claim or lock")
        page.click("#dlgB0")
        page.js("state.myPrs[0].background = {phase: 'open'}; state.background.running = []; panelPick = 'mine'; renderPanel(); 0")
        self.assertEqual(page.js("(b => [b.textContent, b.title])(document.querySelector('#panelBody [data-bg-act=\"review-close\"]'))"),
                         ["End session", "The review is done; this ends its session early. Nothing changes on GitHub."], "a private review's open session: its row too")
        self.assertEqual(page.errors(), [])

    def test_the_switch_rows_the_menu_rows_and_the_shortcuts(self):
        """A click anywhere on a switch row flips it: Notifications and Automatic review post what the dashboard's
        switches do. ⌘D opens the dashboard, ⌘, Settings, ⌘Q quits (only in the app); Logs opens the dashboard at its
        Logs sheet's Events tab (#logs/events: the app opens its window there)."""
        page = self.panel()
        page.js("window.asked = []; post = async (path, body) => { asked.push(body); return {ok: true, message: 'ok'}; };"
                " window.opened = []; window.open = (...args) => { opened.push(args); return null; }; 0")
        page.click("#notifySw > span:last-child")
        page.click("#autoSw > span:last-child")
        page.wait("asked.length === 2")
        self.assertEqual(page.js("asked.map(b => b.action)"), ["notify-off", "auto-review-off"])
        page.js("['panelDash', 'panelSettings', 'panelQuit'].forEach(id => $(id).addEventListener('click', e => { e.preventDefault(); opened.push(id); })); 0")
        for key, code in ((",", 188), ("d", 68), ("q", 81)):
            page.call("Input.dispatchKeyEvent", {"type": "keyDown", "key": key, "code": "Key" + key.upper() if key != "," else "Comma",
                                                 "windowsVirtualKeyCode": code, "modifiers": 4})
        self.assertEqual(page.js("opened"), ["panelSettings", "panelDash"], "⌘Q: no app, no Quit")
        page.js("$('panelQuitRow').hidden = false; opened.length = 0; 0")
        page.call("Input.dispatchKeyEvent", {"type": "keyDown", "key": "q", "code": "KeyQ", "windowsVirtualKeyCode": 81, "modifiers": 4})
        self.assertEqual(page.js("opened"), ["panelQuit"])
        self.assertEqual(page.js("$('panelLogs').getAttribute('href')"), f"/?t={self.token}#logs/events")
        self.assertEqual(page.js("[$('panelLogs').tagName, $('panelLogs').hasAttribute('target')]"), ["A", False],
                         "a link of the page: the app takes it to its window, as Sessions")
        dashboard = self.page(f"{self.base}/?t={self.token}#logs/events", ready="typeof logSheet === 'object' && logSheet.shown()")
        self.assertEqual(dashboard.js("[logSheet.tab(), document.activeElement.id]"), ["events", "logsTitle"])
        self.assertEqual(dashboard.errors(), [])
        self.assertEqual(page.errors(), [])

    def test_manual_is_the_picker_s_and_the_panel_s_menu_has_the_dashboard_s_pieces(self):
        """The maintainer: "I like manual cause it implies something, that the user should press the button". Pause
        is gone: in Manual the picker reads "manual", the state the last check's age as in every mode ("2 min ago")
        and Check now stays green and works. The panel's picker menu has the dashboard's pieces ("seems like the menu panel is
        missing some stuff we added to the picker popup", the second example of specs/panel-menu2-accepted.png):
        280 px, right-aligned under the joined shape; Working hours with its switch and times on one row; "During
        hours" / "After hours" (hours off: "Check every"), each list on one line with the duration field last, nothing
        past the menu's edge. The dashboard's menu is the same one, a size up."""
        page = self.panel()
        page.js("window.asked = []; post = async (path, body) => { asked.push(body); return {ok: true, message: 'ok'}; }; 0")
        page.js("Object.assign(state.watcher, {interval: 0, running: true, checking: false, asked: false, afterHours: null,"
                " lastFinished: new Date(Date.now() - 120000).toISOString()}); state.health = {level: 'green', kind: 'ok', text: 'OK'};"
                " panelOpened = 0; render(); 0")
        self.assertEqual(page.js("[$('everyBtn').textContent, $('runBtn').getAttribute('aria-disabled'), $('runBtn').classList.contains('primary')]"),
                         ["manual", None, True])
        self.assertEqual(page.js("[$('chipText').textContent, !!$('chipText').querySelector('b')]"), ["2 min ago", False],
                         "the age alone, as in every mode: the picker says Manual")
        page.click("#runBtn")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("asked.pop().action"), "run", "Check now checks in Manual")
        rows = ("[...document.querySelectorAll('#everyMenu .pm > *')].filter(e => e.getClientRects().length).map(e => e.className === 'pm-list'"
                " ? [...e.querySelectorAll('button, .dur')].map(b => b.matches('.dur') ? 'duration' : b.textContent).join(' ')"
                " + (e.querySelector('.dur').getBoundingClientRect().top < e.querySelector('button').getBoundingClientRect().bottom ? '' : ' (wraps)')"
                " : e.className === 'pm-sep' ? e.className : e.textContent.trim())")
        past = ("(m => { const o = m.getBoundingClientRect(); return [...m.querySelectorAll('*:not(.pm-sep)')].filter(e => e.getClientRects().length"
                " && (e.getBoundingClientRect().right > o.right - 11 || e.getBoundingClientRect().left < o.left + 11)).map(e => e.className || e.tagName); })($('everyMenu'))")
        line = "manual 1m 5m 15m 30m 1h duration"
        for hours, want, lit in (
                ("{on: false, from: '08:00', to: '19:00'}", ["Working hours?", "off: the same at any hour", "pm-sep", "Time between checks", line], ["manual"]),
                ("{on: true, from: '08:00', to: '19:00', window: '08:00–19:00', active: true, afterEvery: 3600}",
                 ["Working hours?–", "pm-sep", "During hours", line, "After hours", line], ["manual", "1h"])):
            with self.subTest(hours=hours):
                page.js(f"state.autoReview.hours = {hours}; closeEveryMenu(false); render(); 0")
                page.click("#everyBtn")
                page.wait("!$('everyMenu').hidden")
                self.assertEqual(page.js(rows), want, "the rows in order, each list on one line")
                self.assertEqual(page.js(past), [], "nothing past the menu's edge (its padding)")
                box = page.js("(m => { const r = m.getBoundingClientRect(), s = document.querySelector('#panelTool .seg').getBoundingClientRect();"
                              " return [Math.round(r.width), Math.round(s.right - r.right), r.top >= s.bottom - 2]; })($('everyMenu'))")
                self.assertEqual(box[0], 280)
                self.assertLessEqual(abs(box[1]), 1, "right-aligned with the shape")
                self.assertTrue(box[2], "under the shape")
                self.assertEqual(page.js("[...document.querySelectorAll('#everyMenu .pm-list .sel')].map(b => b.textContent)"), lit,
                                 "the one in force lit")
        self.assertEqual(page.js("[$('pmFrom').value, $('pmTo').value, $('pmHoursOn').checked,"
                                 " $('pmFrom').getBoundingClientRect().top === $('pmHoursOn').closest('.switch').getBoundingClientRect().top || "
                                 " Math.abs($('pmFrom').getBoundingClientRect().top - $('pmHoursOn').closest('.switch').getBoundingClientRect().top) < 6]"),
                         ["08:00", "19:00", True, True], "the switch and the times on one row")
        page.click('#everyMenu [data-every="60"]')
        page.wait("asked.length === 1")
        self.assertEqual(page.js("[asked.pop(), $('everyBtn').textContent, state.watcher.asked]"),
                         [{"action": "interval", "seconds": 60, "panel": True}, "1m between", True], "out of Manual: a check at once")
        dashboard = self.page()
        dashboard.click("#everyBtn")
        dashboard.wait("!$('everyMenu').hidden")
        self.assertEqual(dashboard.js("[...document.querySelectorAll('#everyMenu .pm-list button')].map(b => b.textContent).slice(0, 6)"),
                         ["manual", "1m", "5m", "15m", "30m", "1h"], "the dashboard's menu is the same one")
        self.assertEqual(dashboard.js("getComputedStyle(document.querySelector('#everyMenu .pm-list button')).fontSize"), "13px", "a size up")
        self.assertEqual(page.errors() + dashboard.errors(), [])

    def test_the_panel_menu_s_times_and_duration_save(self):
        """The panel's menu: the times save as the dashboard's do (a wrong one goes back, Escape puts back the one in
        force); "– h –– m" saves on Enter, the picker says it ("every 2h") and the field shows it outlined; under its
        rule the rule shows in red and nothing is saved; leaving it or Escape saves nothing. Its own sandbox: it
        changes the config."""
        box = Sandbox()
        self.addCleanup(box.close)
        hour = datetime.now().hour                       # hours around now: the page stays inside them at any time of day
        start, end, typed_end = (f"{(hour + shift) % 24:02d}:00" for shift in (-1, 1, 2))
        box.edit_config(lambda c: c.update(working_hours={"on": True, "from": start, "to": end}, after_hours_interval=3600))
        proc, base, token = box.start_server()
        page = self.page(f"{base}/panel?t={token}", box=box, ready="document.querySelectorAll('#panelBody .ptile').length === 4")
        page.call("Emulation.setDeviceMetricsOverride", {"width": 300, "height": 700, "deviceScaleFactor": 1, "mobile": False})
        page.js("panelShown(false); load = async () => {}; state.autoReview.hours = {on: true, window: '%s–%s', from: '%s', to: '%s',"
                " active: true, afterEvery: 3600}; Object.assign(state.watcher, {interval: 60, afterHours: null}); render(); 0" % (start, end, start, end))

        def saved():
            with open(box.config) as source:
                config = json.load(source)
            return config["working_hours"], config["check_interval"], config.get("after_hours_interval")

        page.click("#everyBtn")
        page.wait("!$('everyMenu').hidden")
        typed = "(el => { el.focus(); el.value = '%s'; el.dispatchEvent(new Event('input', {bubbles: true})); })(%s); 0"
        page.js(typed % (typed_end, "$('pmTo')") + "; $('pmTo').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.wait(f"$('pmTo').value === '{typed_end}' && document.getElementById('toastText').textContent.includes('{typed_end}')")
        self.assertEqual(page.js("document.activeElement.id"), "pmTo", "the field drawn anew keeps the focus")
        self.assertEqual(page.js("document.querySelector('#pmAfter + .pm-list [data-every=\"0\"]').title"), "Manual: after hours only Check now checks")
        self.assertEqual(saved()[0]["to"], typed_end)
        page.js(typed % ("25:99", "$('pmFrom')") + "; $('pmFrom').dispatchEvent(new Event('change', {bubbles: true})); 0")
        page.wait(f"$('pmFrom').value === '{start}'")       # refused: back to the one in force
        self.assertEqual(saved()[0]["from"], start)
        page.js(typed % ("09:3", "$('pmFrom')"))
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('pmFrom').value, $('everyMenu').hidden]"), [start, True], "Escape: the one in force, closed")
        self.assertEqual(saved()[0]["from"], start)
        page.click("#everyBtn")
        page.wait("!$('everyMenu').hidden")
        during, after = "document.querySelectorAll('#everyMenu .dur')[0]", "document.querySelectorAll('#everyMenu .dur')[1]"
        page.js(typed % ("0.2", f"{during}.querySelector('input')"))
        page.wait(f"{during}.classList.contains('bad') && document.querySelector('#everyMenu .dur-err').textContent === 'at least 30 seconds, or Manual'")
        page.key("Enter", 13)
        self.assertEqual(page.js("[$('everyMenu').hidden, $('everyBtn').textContent]"), [False, "1m between"], "under its rule: nothing saved")
        page.js(typed % ("2", f"{during}.querySelector('input')"))
        page.wait(f"!{during}.classList.contains('bad') && !document.querySelector('#everyMenu .dur-err')")
        page.js("$('pmFrom').focus(); 0")
        self.assertEqual(saved()[1], 60, "leaving it saves nothing")
        page.js(f"{during}.querySelector('input').focus(); 0")
        page.key("Enter", 13)
        page.wait("$('everyMenu').hidden && $('everyBtn').textContent === '2h between'")
        page.wait("document.getElementById('toastText').textContent.startsWith('checking every 2 h')")
        self.assertEqual(saved()[1], 7200)
        page.click("#everyBtn")
        page.wait("!$('everyMenu').hidden")
        self.assertEqual(page.js(f"[{during}.classList.contains('lit'), [...{during}.querySelectorAll('input')].map(i => i.value),"
                                 " document.querySelectorAll('#everyMenu .pm-list .sel').length,"
                                 " document.querySelector('#pmDuring + .pm-list [tabindex=\"0\"]').textContent]"), [True, ["2", "00"], 1, "manual"],
                         "in force: outlined, no choice of its list lit, its first takes Tab")
        page.js(typed % ("45", f"{after}.querySelectorAll('input')[1]"))
        page.key("Escape", 27)
        self.assertTrue(page.js("$('everyMenu').hidden"))
        self.assertEqual(saved()[2], 3600, "Escape: nothing saved")
        page.click("#everyBtn")
        page.wait("!$('everyMenu').hidden")
        page.js(typed % ("90", f"{after}.querySelectorAll('input')[1]"))
        page.key("Enter", 13)
        page.wait("document.getElementById('toastText').textContent === 'after hours: checking every 90 min'")
        self.assertEqual(saved()[2], 5400)
        self.assertEqual(page.errors(), [])

    def test_a_wrapped_status_keeps_its_dot_on_the_first_line(self):
        """The maintainer: "the red dot is going places" (v1.55.4, "Can't reach github.example.com · check the VPN":
        the dot alone on a line, the words under it). The dot stays on the first line beside the first words; the
        wrapped words line up under the first word."""
        page = self.panel()
        page.js("load = async () => {}; panelOpened = 0; state.health = {level: 'amber', kind: 'offline', text: \"Can't reach"
                " github.example.com · check the VPN\", since: new Date().toISOString(), detail: ''}; render(); 0")
        dot, text, lines, indent = page.js("""(() => { const d = $('panelDot').getBoundingClientRect(), t = $('chipText'),
            rects = [...t.getClientRects()], first = rects[0], last = rects[rects.length - 1];
            return [d.top, first.top, new Set(rects.map(r => Math.round(r.top))).size, Math.round(last.left - first.left)]; })()""")
        self.assertGreater(lines, 1, "the long state wraps")
        self.assertLessEqual(dot - text, 6, "the dot on the first line")
        self.assertGreaterEqual(dot - text, 0)
        self.assertEqual(indent, 0, "the wrapped words line up under the first word")
        self.assertLess(page.js("$('panelDot').getBoundingClientRect().right"), page.js("$('chipText').getClientRects()[0].left"),
                        "the dot beside the words")
        self.assertEqual(page.errors(), [])

    SHOWN = "(e => !!(e && e.getClientRects().length))"

    def test_the_panel_s_questions_are_menu_rows_under_line_one(self):
        """The maintainer: "put a delimiter line under the state line as well, and the confirmation dialog in the menu
        panel is too bulky, doesn't follow the style of the menu panel". A second line under the state. A question
        opens under line 1, in place of the state and the tiles: the question in bold, a muted line, then menu rows
        (Cancel last, ↵ on the default, esc on Cancel, a destructive one in red); no dialog box, no scrim. ↵ picks
        the default, esc or a click outside answers Cancel, ↑ ↓ move between the rows."""
        page = self.panel()
        page.js("window.asked = []; post = async (path, body) => { asked.push(body); return {ok: true, message: 'ok'}; }; 0")
        shown = self.SHOWN
        self.assertEqual(page.js("(s => [getComputedStyle(s).borderBottomStyle, getComputedStyle(s).borderBottomWidth,"
                                 " document.querySelector('.ptiles').getBoundingClientRect().top >= s.getBoundingClientRect().bottom])($('panelStatus'))"),
                         ["solid", "1px", True], "a line under the state, over the tiles")
        ask = ("window.answer = 'none'; ask({title: 'Pick one?', sub: 'A muted line.', buttons: [{label: 'Cancel', value: 'cancel'},"
               " {label: 'One', value: 'one'}, {label: 'Two', value: 'two', primary: true}]}).then(v => answer = v); 0")
        page.js(ask)
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('dialog').className, document.querySelectorAll('.dialog').length, $('page').contains($('dialog')),"
                                 " getComputedStyle($('dialog')).position, getComputedStyle($('dialog').querySelector('.box')).boxShadow]"),
                         ["pask open", 0, True, "static", "none"], "in the page, not the dashboard's dialog")
        self.assertEqual(page.js(f"[{shown}($('panelTool')), {shown}($('panelStatus')), {shown}($('panelBody')), {shown}($('panelFoot'))]"),
                         [True, False, False, True], "in place of the state and the tiles")
        self.assertEqual(page.js("[$('dlgTitle').textContent, getComputedStyle($('dlgTitle')).fontSize, $('dlgSub').textContent,"
                                 " [...$('dlgFoot').children].map(b => [b.className, b.firstChild.textContent, (b.querySelector('kbd') || {}).textContent || ''])]"),
                         ["Pick one?", "12px", "A muted line.",
                          [["mi", "One", ""], ["mi", "Two", "↵"], ["mi", "Cancel", "esc"]]])
        self.assertGreaterEqual(page.js("$('dialog').getBoundingClientRect().top"), page.js("$('panelTool').getBoundingClientRect().bottom") - 1)
        self.assertLessEqual(page.js("$('dialog').getBoundingClientRect().right"), 300)
        self.assertEqual(page.js("document.activeElement.textContent"), "Two↵", "the default has the focus")
        page.key("ArrowDown", 40)
        self.assertEqual(page.js("document.activeElement.textContent"), "Cancelesc")
        page.key("ArrowUp", 38)
        page.key("Enter", 13)
        page.wait("answer !== 'none'")
        self.assertEqual([page.js("answer"), page.js("$('dialog').classList.contains('open')")], ["two", False], "↵: the default")
        self.assertEqual(page.js(f"[{shown}($('panelStatus')), {shown}($('panelBody'))]"), [True, True], "back after the answer")
        for close in ("esc", "outside"):
            page.js(ask)
            page.wait("$('dialog').classList.contains('open')")
            if close == "esc":
                page.key("Escape", 27)
            else:
                page.js("window.opened = 0; $('panelErrors').onclick = () => opened++; 0")
                page.click("#panelErrors")
                self.assertEqual(page.js("opened"), 0, "a click outside only answers Cancel")
            page.wait("answer !== 'none'")
            self.assertEqual(page.js("[$('dialog').classList.contains('open'), asked.length, ['one', 'two'].includes(answer)]"),
                             [False, 0, False], close)
        page.js("state.background = Object.assign(state.background || {}, {running: ['api#215']}); render(); 0")
        page.click("#powerBtn")
        page.wait("$('dialog').classList.contains('open')")
        running = "[...document.querySelectorAll('#dlgBody .offrows dt')].find(t => t.textContent === 'Running').nextElementSibling.textContent"
        self.assertEqual(page.js(f"[$('dlgTitle').textContent, {running},"
                                 " [...$('dlgFoot').children].map(b => [b.textContent, getComputedStyle(b).color === getComputedStyle($('panelQuit')).color])]"),
                         ["Shut down PR Watch?", "api #215",
                          [["Shut down, let it finish", True], ["Shut down and stop it", True], ["Cancelesc", False]]], "red rows, no radio buttons")
        self.assertEqual(page.js("document.activeElement.textContent"), "Cancelesc", "no primary: ↵ cancels, never shuts down")
        page.click("#dlgB2")
        page.wait("asked.length === 1")
        self.assertEqual(page.js("[asked[0].action, asked[0].review]"), ["shutdown", "stop"])
        page.js("asked.length = 0; state.watcher.off = null; state.watcher.running = true; render(); window.told = [];"
                " bridge = m => { if (typeof m === 'string') told.push(m); return true; }; $('panelQuitRow').hidden = false; $('panelQuit').onclick = panelQuit; 0")
        page.click("#panelQuit")
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js("[$('dlgTitle').textContent, $('dlgSub').textContent, [...$('dlgFoot').children].map(b => b.className)]"),
                         ["Quit PR Watch?", "api #215 is being reviewed: it stops now.", ["mi danger", "mi"]], "Quit with a running review: its red row")
        page.key("Enter", 13)
        self.assertEqual(page.js("[told, $('dialog').classList.contains('open')]"), [[], False], "↵ on Cancel")
        page.click("#panelQuit")
        page.wait("$('dialog').classList.contains('open')")
        page.click("#dlgB1")
        page.wait("told.includes('quit-asked')")
        page.js(ask)
        page.wait("$('dialog').classList.contains('open')")
        page.js("panelShown(false); 0")
        self.assertFalse(page.js("$('dialog').classList.contains('open')"), "the panel closed: the question is not left for its next open")
        page.js("state.background.running = []; told.length = 0; 0")
        page.click("#panelQuit")
        self.assertEqual(page.js("[told, $('dialog').classList.contains('open')]"), [["quit"], False], "none running: the app's Quit as before")
        self.assertEqual(page.errors(), [])

    def test_a_press_the_icon_shows_tells_the_app_after_the_answer(self):
        """The maintainer: "the menu button still shows paused after unpause". In the app's panel or window, Shut down,
        Power on, Check now, the interval and the hours post "state-changed" once the server
        answered, so the app reads the icon's state at once; a switch the icon does not show posts nothing."""
        fake = ("window.told = []; window.answered = false;"
                " post = async (path, body) => { await new Promise(r => setTimeout(r, 50)); answered = true;"
                " return {ok: true, message: 'ok'}; }; 0")
        for url, handler in ((f"{self.base}/panel?t={self.token}", "panel"), (None, "app")):
            page = self.panel() if url else self.page()
            page.js(fake + f"; window.webkit = {{messageHandlers: {{{handler}: {{postMessage: m =>"
                    " typeof m === 'string' && told.push([m, answered])}}}; 0")
            for action in ("shutdown", "power-on", "interval", "hours"):
                page.js(f"act('{action}'); 0")
                page.wait("told.length === 1")
                self.assertEqual(page.js("told.pop()"), ["state-changed", True], action)
            page.js("runBusy = false; $('runBtn').removeAttribute('aria-disabled'); checkNow(); 0")
            page.wait("told.length === 1")
            self.assertEqual(page.js("told.pop()"), ["state-changed", True], "Check now")
            page.js("act('notify-off').then(() => window.done = true); 0")
            page.wait("window.done === true")
            self.assertEqual(page.js("told"), [], "Notifications: not on the icon")
            self.assertEqual(page.errors(), [])

    def test_errors_open_inside_the_panel_and_back_returns(self):
        """The maintainer: "I want to avoid redirecting to the main app when possible". Errors opens a view inside the
        panel: Back, the open errors with their fix, Acknowledge and Copy details, and a link to all of them on the
        dashboard; Back (or Esc) returns."""
        page = self.panel()
        page.js("""window.acked = []; const row = {id: 'net1', severity: 'warning', source: 'github', message: "Can't reach github.example.com",
            count: 3, firstSeen: new Date().toISOString(), lastSeen: new Date().toISOString(), fixHint: 'Check the VPN', text: 'details'};
            const done = Object.assign({}, row, {id: 'old', message: 'Old one', acknowledged: true});
            (real => { fetch = (url, opts) => String(url).startsWith('/api/errors') ? Promise.resolve({json: () => Promise.resolve(
              {errors: [row, done], summary: {open: 1, worst: 'warning'}})}) : real(url, opts); })(fetch);
            post = async (path, body) => { acked.push([path, body]); return {ok: true, message: 'Acknowledged',
              errors: [Object.assign({}, row, {acknowledged: true}), done], summary: {open: 0}}; }; 0""")
        page.click("#panelErrors")
        page.wait("document.querySelectorAll('#panelErrList .perr1').length === 1")
        shown = "(e => !!(e && e.getClientRects().length))"
        self.assertEqual(page.js(f"[{shown}($('panelErrView')), {shown}($('panelTool')), {shown}($('panelStatus')), {shown}($('panelBody')), {shown}($('panelFoot'))]"),
                         [True, False, False, False, False], "in place of the panel's parts")
        self.assertEqual(page.js("[$('panelErrCount').textContent, document.querySelector('.perr1 .what').textContent,"
                                 " document.querySelector('.perr1 .fix').textContent.endsWith('github. Check the VPN'),"
                                 " [...document.querySelectorAll('.perr1 .pacts button')].map(b => b.textContent), $('panelErrAll').getAttribute('href')]"),
                         ["1 open", "Can't reach github.example.comwarning", True, ["Acknowledge", "Copy details"], f"/?t={self.token}#errors"])
        page.click("[data-perr-ack]")
        page.wait("acked.length === 1 && document.querySelectorAll('#panelErrList .perr1').length === 0")
        self.assertEqual(page.js("acked[0]"), ["/api/errors/acknowledge", {"ids": ["net1"]}])
        self.assertEqual(page.js("$('panelErrList').textContent"), "No open errors.")
        page.click("#panelErrBack")
        self.assertEqual(page.js(f"[{shown}($('panelErrView')), {shown}($('panelBody')), document.activeElement.id]"), [False, True, "panelErrors"])
        page.click("#panelErrors")
        page.key("Escape", 27)
        self.assertEqual(page.js(f"{shown}($('panelErrView'))"), False, "Esc: back")
        self.assertEqual(page.errors(), [])

    def test_shut_down_shows_the_status_line_and_the_menu_and_asks_inside_the_panel(self):
        """Power asks first, inside the panel (it grows to hold the question). Shut down: line 1 says "Shut down
        since …" with the green power button, one line under it, then only the menu rows."""
        page = self.panel()
        page.js("window.sized = []; bridge = message => { sized.push(message); return true; }; 0")
        page.click("#powerBtn")
        page.wait("$('dialog').classList.contains('open')")
        self.assertEqual(page.js("$('dlgTitle').textContent"), "Shut down PR Watch?")
        page.wait("sized.length && sized[sized.length - 1].height >= $('page').offsetHeight")   # the question is part of the page
        self.assertGreaterEqual(page.js("sized[sized.length - 1].height"), page.js("document.querySelector('#dialog .box').getBoundingClientRect().height"))
        page.click("#dlgB0")                                # Cancel
        self.assertFalse(page.js("$('dialog').classList.contains('open') || !!state.watcher.off"), "Cancel changes nothing")
        page.js("state.watcher.off = {since: new Date().toISOString()}; state.watcher.running = false;"
                " state.health = {level: 'grey', kind: 'off', text: 'Off', since: state.watcher.off.since}; render(); 0")
        shown = "(e => !!(e && e.getClientRects().length))"
        self.assertRegex(page.js("$('chipText').textContent"), r"^Shut down since " + NEAR + r"$")
        self.assertEqual(page.js(f"['powerBtn', 'chip', 'panelFoot', 'panelDash'].filter(id => !{shown}($(id)))"), [])
        self.assertEqual(page.js(f"['runBtn', 'everyPick', 'panelBody', 'panelSwitches'].filter(id => {shown}($(id)))"), [])
        self.assertEqual(page.js("[$('powerBtn').classList.contains('on'), $('powerBtn').getAttribute('aria-label'),"
                                 " document.querySelector('.poffline').textContent, $('panelDot').className]"),
                         [True, "Power on", "Nothing is checked, reviewed or updated until you power it on.", "pdot off"])
        self.assertEqual(page.errors(), [])

    def test_a_review_held_by_claudes_plan_limit_says_when_it_goes_on(self):
        """bin/planlimit.py: a pass that met Claude's plan limit waits in line for the reset. Its card's stage line,
        Review now's answer, its My PRs row and its Review queue row say so, with the time; over an author's wait or
        your pushes, which end sooner."""
        page = self.page()
        page.js("window.planAt = new Date(Date.now() + 3 * 3600000).toISOString(); 0")
        words = page.js("`waits: your plan's limit · goes on about ${when(planAt)}`")
        text = "(html => document.createRange().createContextualFragment(html).textContent)"
        got = page.js("(() => { const q = {why: 'auto', planUntil: planAt, quietUntil: planAt, pushes: true,"
                      " unanswered: 1, open: 2}, pr = {repo: 'web', number: 81, queued: q, lines: 12};"
                      " const author = {why: 'auto', planUntil: planAt, quietUntil: planAt, unanswered: 1, open: 2};"
                      " return [queueRow.planWait(q), queueLineText(q), stageProps(pr, 'prs').queueWords,"
                      f" {text}(queuedHtml(pr)), {text}(queueRow.row({{pr, running: false, n: 1}}, 0)),"
                      " queueRow.planWait({why: 'auto'}), stageProps({repo: 'web', number: 82, queued: author}, 'prs').queueWords,"
                      " mineSay.sentence({repo: 'api', number: 199, mine: true, queued: q}, {kind: 'queued', when: '#199'})]; })()")
        self.assertEqual(got[:4], [words, f"Queued · {words}", words, f"Review queued · {words}"])
        self.assertIn(words, got[4], "the Review queue's row")
        self.assertEqual(got[5], "", "no hold: no words")
        self.assertEqual(got[6], words, "over the wait for its author")
        self.assertEqual(got[7], page.js("`Its private review waits for your plan's limit, and goes on about ${when(planAt)}.`"),
                         "My PRs' sentence")
        self.assertEqual(page.errors(), [])

    def test_usage_chart_draws_week_and_day(self):
        """Settings › Usage's chart (ui/usagechart/, numbers from bin/planusage/chart.py): the week with its budget line,
        the use so far with its dot, the zig-zag, a ring where passes pause and the red line with its time where the week
        runs out; the dropdown's Day shows the hours and its words; two times that would touch go on two rows."""
        from planusage import chart, times
        now = datetime(2026, 10, 6, 10, 0, tzinfo=timezone.utc)
        series = [(times.stamp(now - timedelta(minutes=15 * n)), 2.0 * (4 - n / 4)) for n in range(16, 0, -1)]
        drawn = chart.build({"week": 20, "resume": False, "gap": None}, {"week_reset": "2026-10-08T08:00:00+00:00"}, series,
                            now, 8.0, 0.2, 12.0, 0.0, False)
        page = self.page()
        page.js(f"window.fixture = {json.dumps(drawn)}; (box => {{ box.id = 'chartBox'; document.body.append(box);"
                " usageChart.wire(box, fixture); })(document.createElement('div')); 0")
        count = lambda selector: page.js(f"document.querySelectorAll({json.dumps('#chartBox ' + selector)}).length")  # noqa: E731
        self.assertEqual(count("svg.uchart"), 1)
        self.assertEqual(page.js("document.querySelector('#chartBox .ddbox').textContent"), "Week")
        self.assertEqual(count('polyline[stroke="var(--amber)"]'), 1, "the budget line")
        self.assertEqual(count("circle[fill='var(--green)']"), 1, "the dot of now")
        self.assertEqual(count("circle[fill='none']") > 0, True, "a ring where passes pause")
        self.assertIn("budget", page.js("document.querySelector('#chartBox svg').textContent"))
        self.assertRegex(page.js("document.querySelector('#chartBox .small.out').textContent"), r"^runs out · .* at its usual pace, 2 % an hour")
        self.assertEqual(count('line[stroke="var(--red)"]'), 1, "the red line where the week runs out")
        page.js("(box => { box.value = 'day'; box.dispatchEvent(new Event('input', {bubbles: true})); })(document.querySelector('#chartBox .ddbox'))")
        self.assertEqual(page.js("[...document.querySelectorAll('#chartBox svg text')].map(t => t.textContent).filter(t => /^\\d\\d$/.test(t))"),
                         ["00", "03", "06", "09", "12", "15", "18", "21"], "the Day's hours")
        self.assertIn("next pass", page.js("document.getElementById('chartBox').textContent"))
        rows = page.js("(() => { const view = {name: 'Week', ymin: 0, ymax: 20, yticks: [0, 20], xticks: [], budget: [], used: [], resume: null,"
                       " zig: null, now: null, rings: [], out: {x: 50, time: 'Fri 12:50'}, catch: {x: 52, y: 5, time: 'Fri 13:10'}, texts: []};"
                       " const box = document.createElement('div'); box.innerHTML = usageChart.html({week: view, day: view});"
                       " return [...box.querySelectorAll('svg text')].filter(t => /^Fri/.test(t.textContent)).map(t => t.getAttribute('y')); })()")
        self.assertEqual(len(set(rows)), 2, "two times that touch: the later one a row up")
        self.assertEqual(page.errors(), [])

    def test_review_now_waits_for_the_usage_limit_with_copy_as_prompt(self):
        """bin/reviews/usagehold.py: a pass a Usage tab limit holds says which limit and until when, on its card's
        stage line, Review now's answer, its Review queue row and its My PRs sentence; the card and the row offer Copy
        as prompt (the review's skill line) and Open in my session (POST /api/usage/mine)."""
        page = self.page()
        page.js("window.heldAt = new Date(Date.now() + 3 * 3600000).toISOString(); 0")
        words = page.js("`Waits: week budget · ${when(heldAt)}`")
        text = "(html => document.createRange().createContextualFragment(html).textContent)"
        line = "Use the pr-review skill on web PR 81"
        got = page.js("(() => { const q = {why: 'auto', usageWait: {limit: 'week budget', until: heldAt, prompt: " + json.dumps(line) + "}},"
                      " pr = {repo: 'web', number: 81, queued: q, lines: 12};"
                      " return [queueRow.planWait(q), queueLineText(q), stageProps(pr, 'prs').queueWords,"
                      f" {text}(queuedHtml(pr)), {text}(queueRow.row({{pr, running: false, n: 1}}, 0)),"
                      " mineSay.sentence({repo: 'api', number: 199, mine: true, queued: q}, {kind: 'queued', when: '#199'}),"
                      " queuedHtml(pr), queueRow.row({pr, running: false, n: 1}, 0)]; })()")
        self.assertEqual(got[:4], [words, f"Queued · {words}", words, f"Review queued · {words}Copy as promptOpen in my session"])
        self.assertIn(words, got[4], "the Review queue's row")
        self.assertIn("Copy as prompt", got[4])
        self.assertEqual(got[5], page.js("`Its private review waits for its week budget, and goes on about ${when(heldAt)}.`"))
        for html in got[6:]:
            self.assertIn('data-heldmine="web#81"', html)
            self.assertIn(f'data-heldcopy="{line}"', html)
        page.js("window.copied = []; window.posted = []; copyText = (text, what) => copied.push([text, what]);"
                " api.post = (path, body) => { posted.push([path, body]); return Promise.resolve({ok: true, message: 'Your session on web #81 is open'}); }; 0")
        page.js("(() => { const box = document.createElement('div'); box.id = 'heldBox'; box.innerHTML = queuedHtml({repo: 'web', number: 81,"
                " queued: {why: 'auto', usageWait: {limit: 'week budget', until: heldAt, prompt: " + json.dumps(line) + "}}});"
                " document.body.append(box); bindButtons(box); 0; })()")
        page.click("#heldBox [data-heldcopy]")
        page.click("#heldBox [data-heldmine]")
        self.assertEqual(page.js("copied"), [[line, "the prompt"]])
        self.assertEqual(page.js("posted"), [["/api/usage/mine", {"key": "web#81"}]])
        self.assertEqual(page.errors(), [])

    # "line" for a PR waiting for a review; a line of text ("the line under it", "the line on GitHub") stays
    OLD_WORD = re.compile(r"\bin line\b|\breview line\b|\bthe line\b(?! (under|on GitHub|on the setup|on top|goes at))", re.I)

    def test_what_waits_for_a_review_is_the_queue_never_the_line(self):
        """The maintainer: "in line should be queued", then "gotta replace line with queue i think everywhere for
        consistency". The cards say Queued (its button too), the panel and the dashboard say Review queue and
        Nothing queued; no "in line", "Review line", "the line" or "first in line" on the pages, the tour or the docs."""
        read = ("[document.body.innerText, ...[...document.querySelectorAll('[title]')].map(e => e.title),"
                " ...TOUR.flatMap(c => c.stops).map(s => s.title + ' ' + s.text + ' ' + ((s.example || {}).say || ''))].join('\\n')")
        page = self.page(ready="document.querySelectorAll('.card').length > 0 && state.myPrs.length > 0")
        page.js("load = () => Promise.resolve(); 0")      # what the test sets stays
        page.js(self.LINE + "; (() => { const pr = (r, n) => state.repos.find(x => x.name === r).prs.find(p => p.number === n);"
                " pr('web', 81).turn = 'me'; })(); render(); 0")
        self.assertEqual(page.js("document.querySelector('#lineBox > h2').textContent"), "Review queue")
        self.assertEqual(page.js("document.querySelector('#pr-web-81 .revnow').textContent"), "Queued", "Review now's answer")
        self.assertIn("Queued for a background review", page.js("document.querySelector('#pr-web-81 .revnow').title"))
        self.assertEqual(page.js("state.autoReview.hours.from = '08:00', [queueLineText({place: 2}), queueLineText({}),"
                                 " queueLineText({why: 'hours'}),"
                                 " mineQuietText(new Date(Date.now() + 600000).toISOString()).split(' · ').slice(0, 2).join(' · ')]"),
                         ["Queued · 2nd", "Queued · starts next", "Queued · starts at 08:00",
                          "Queued · waits until you stop pushing"])
        page.js("state.repos.forEach(r => r.prs.forEach(p => { if (p.queued) p.queued.place = 2; })); renderPrs(); 0")
        self.assertIn("Review queued · 2nd · starts after", page.js("document.querySelector('#pr-web-81 .bgline.queued').textContent"))
        texts = [page.js(read)]
        page.js("chooseTab(MINE_TAB); 0")
        texts.append(page.wait("document.querySelector('.minecard') && " + read))
        self.assertEqual(page.errors(), [])
        panel = self.panel()
        panel.js(self.LINE + "; panelPick = 'queued'; renderPanel(); 0")
        texts.append(panel.js(read))
        self.assertEqual(panel.js("[document.querySelector('[data-tile=queued] span').textContent,"
                                  " document.querySelector('.pcap span').textContent]"), ["queued", "Queued · 4"])
        for text in texts:
            self.assertEqual([m.group(0) for m in self.OLD_WORD.finditer(text)], [], "the pages")
        docs = [os.path.join(REPO, "README.md")] + [os.path.join(folder, name) for folder, _, names in
                                                    os.walk(os.path.join(REPO, "docs")) for name in names if name.endswith(".md")]
        for path in docs:
            with open(path) as source:
                found = [m.group(0) for m in self.OLD_WORD.finditer(source.read())]
            self.assertEqual(found, [], os.path.relpath(path, REPO))

    def test_the_panel_s_chip_has_the_dashboard_s_interval_pill(self):
        """The panel's line 1 has the dashboard's pill ("1m between ▾"), not a row of presets, right of Power: its menu
        opens inside the 300 px popover (the app's panel grows to hold it), a pick saves at once and the pill says it;
        outside the working hours the pill has its moon, and the chip says its state, on one line."""
        page = self.panel()
        page.js("window.sized = []; bridge = message => { sized.push(message); return true; }; $('panelBody').style.display = $('panelFoot').style.display = 'none'; 0")   # a short panel
        self.assertEqual(page.js("[$('everyBtn').textContent, $('everyBtn').closest('#panelTool') !== null,"
                                 " $('everyBtn').getBoundingClientRect().left >= $('powerBtn').getBoundingClientRect().right]"),
                         ["1m between", True, True])
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(page.js("[...document.querySelectorAll('#everyMenu [role=menuitem]')].map(b => b.textContent)"),
                         ["manual", "1m", "5m", "15m", "30m", "1h"], "short: one line a list")
        box = page.js("(b => [b.left, b.right, b.bottom])($('everyMenu').getBoundingClientRect())")
        self.assertGreaterEqual(box[0], 0)
        self.assertLessEqual(box[1], 300, "inside the popover, never cut")
        tall = page.js("[sized[sized.length - 1].height, $('page').offsetHeight]")
        self.assertGreater(tall[0], tall[1], "the app's panel grows past the page")
        self.assertGreaterEqual(tall[0], box[2], "as tall as the open menu")
        page.key("Escape", 27)
        self.assertEqual(page.js("[$('everyMenu').hidden, sized[sized.length - 1].height === $('page').offsetHeight]"), [True, True],
                         "closed: back to the page's height")
        page.js("$('panelBody').style.display = $('panelFoot').style.display = ''; 0")
        self.pick(page, 900)
        self.assertEqual(page.js("[$('everyMenu').hidden, $('everyBtn').textContent]"), [True, "15m between"], "at once")
        page.wait("document.querySelector('#toast.show') && document.getElementById('toastText').textContent === 'checking every 15 min'")
        with open(self.box.config) as saved:
            self.assertEqual(json.load(saved)["check_interval"], 900)
        self.pick(page, 60)
        page.wait("document.getElementById('toastText').textContent === 'checking every 1 min'")
        page.js("state.health = {level: 'green', kind: 'ok', text: 'OK'}; state.autoReview.hours = {on: true, window: '08:00–19:00',"
                " from: '08:00', to: '19:00', active: false, text: 'waits until tomorrow 08:00', afterEvery: 3600}; Object.assign(state.watcher, {running: true, paused: null, interval: 60, checking: false, asked: false,"
                " lastFinished: new Date().toISOString(), afterHours: {every: 3600, next: null, from: '08:00'}});"
                " renderChip(); renderPresets(); 0")
        self.assertEqual(page.js("[$('everyBtn').textContent, !!$('everyBtn').querySelector('svg.moon'), $('chipText').textContent.startsWith('OK')]"),
                         ["1h between", True, False], "the picker's moon says after hours (its words: the hover)")
        self.assertTrue(page.js("$('everyBtn').title.startsWith('After hours')"))
        self.assertRegex(page.js("$('chipText').textContent"), r"^(just now|\d+ (s|min) ago)$", "the chip its state, short")
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(page.js("[...document.querySelectorAll('#everyMenu .pm-head')].map(e => e.textContent)"),
                         ["During hours", "After hours"], "the hours in the panel's menu too")
        self.assertEqual(page.js("[$('pmFrom').value, $('pmTo').value, $('pmFrom').getClientRects().length > 0]"), ["08:00", "19:00", True])
        self.assertLessEqual(page.js("$('everyMenu').getBoundingClientRect().right"), 300)
        self.assertEqual(page.js("(c => [...c.children].filter(e => e.getClientRects().length).filter(e => { const b = e.getBoundingClientRect(),"
                                 " o = c.getBoundingClientRect(); return b.left < o.left || b.right > o.right; }).length)($('chip'))"), 0,
                         "the state and its next check all inside the chip")
        self.assertLess(page.js("$('chip').offsetHeight"), 30, "one line")
        self.assertLessEqual(page.js("document.documentElement.scrollWidth"), 300)
        self.assertEqual(page.errors(), [])

    LINES = ("(() => { const t = $('panelTool'), r = t.getBoundingClientRect(), buttons = ['powerBtn', 'everyBtn', 'runBtn']"
             ".map(id => $(id)).filter(e => e.getClientRects().length), st = $('panelStatus');"
             " return {high: Math.round(r.height), tops: Math.max(...buttons.map(e => e.getBoundingClientRect().top))"
             " - Math.min(...buttons.map(e => e.getBoundingClientRect().top)),"
             " cutButtons: buttons.filter(e => e.scrollWidth > e.clientWidth + 0.5 || e.getBoundingClientRect().right > r.right + 0.5).map(e => e.id),"
             " cutText: ['chip', 'chipText', 'chipNext'].map(id => $(id)).filter(e => e.getClientRects().length && (e.scrollWidth > e.clientWidth + 0.5"
             " || e.getBoundingClientRect().right > st.getBoundingClientRect().right + 0.5)).map(e => e.id),"
             " line: getComputedStyle(st).borderTopWidth + ' ' + getComputedStyle(st).borderTopStyle, under: st.getBoundingClientRect().top >= r.bottom - 0.5,"
             " every: $('everyPick').hidden ? null : $('everyBtn').textContent, text: $('chipText').textContent, next: $('chipNext').textContent,"
             " title: $('chip').title, wide: document.documentElement.scrollWidth}; })()")
    M, H = 60000, 3600000
    STATES = [                                            # the panel-states sheet's: [caption, JS on state (S), its watcher (W), now (N)]
        ("OK", "S.health = {level: 'green', kind: 'ok', text: 'OK'}"),
        ("checking", "S.health = {level: 'green', kind: 'ok', text: 'OK'}; W.checking = true"),
        ("slow", "S.health = {level: 'amber', kind: 'slow', text: 'Checking… slow', detail: 'The check runs long'}; W.checking = true"),
        ("manual", "S.health = {level: 'green', kind: 'ok', text: 'OK'}; W.interval = 0; W.lastFinished = W.lastEnd = iso(N - 3 * H)"),
        ("after hours", "S.health = {level: 'green', kind: 'ok', text: 'OK'}; W.lastFinished = W.lastEnd = iso(N - 20 * M);"
                        " W.afterHours = {every: 3600, next: iso(N + 40 * M), from: '08:00'}"),
        ("shut down", "S.health = {level: 'grey', kind: 'off', text: 'Off', since: iso(N - 2 * H)}; W.off = {since: iso(N - 2 * H)}; W.running = false"),
        ("can't reach", "S.health = {level: 'red', kind: 'offline', text: \"Can't reach github.example.com · check the VPN\", since: iso(N - 25 * M)}"),
        ("GitHub down", "S.health = {level: 'red', kind: 'down', text: 'GitHub down', since: iso(N - 40 * M)}"),
        ("updating", "S.health = {level: 'green', kind: 'ok', text: 'OK'}; panelOpened = Date.now()"),
        ("old data", "S.health = {level: 'green', kind: 'ok', text: \"Can't reach github.example.com · check the VPN\"}; S.fetchedAt = iso(N - 3 * 86400000);"
                     " S.repos = S.repos.map(r => Object.assign({}, r, {error: 'HTTP 500'}));"   # the check read no repo
                     " W.interval = 0; W.lastFinished = W.lastEnd = iso(N - 3 * 86400000)"),
    ]

    def test_the_panel_s_buttons_take_line_one_and_the_state_its_own_line_never_cut(self):
        """The maintainer, on the panel's text cut in 8 of 13 states: "I like the separate line for the text, but
        needs a delimiter line under the top row with buttons". Line 1 holds only the buttons, one line, none cut; a
        line under it; then the state in full, on two lines when long, never cut, in every state; the pill says only
        the interval (the hours stay in its menu); all of the state is in the hover too."""
        page = self.panel()
        page.js("window.iso = ms => new Date(ms).toISOString(); window.__base = JSON.stringify(state); load = async () => {}; 0")
        page.js("state.autoReview.hours = {on: true, window: '08:00–23:59', from: '08:00', to: '23:59', active: true, afterEvery: 3600};"
                " renderChip(); renderPresets(); 0")
        self.assertEqual(page.js("$('everyBtn').textContent"), "1m between", "the pill: the interval alone")
        page.click("#everyBtn")
        page.wait("!document.getElementById('everyMenu').hidden")
        self.assertEqual(page.js("[$('pmFrom').value, $('pmTo').value]"), ["08:00", "23:59"], "the hours in its menu")
        menu = page.js("(m => [Math.round(m.left), Math.round(m.right), m.top >= $('panelTool').getBoundingClientRect().bottom - 3])"
                       "($('everyMenu').getBoundingClientRect())")
        self.assertEqual([menu[0] >= 0, menu[1] <= 300, menu[2]], [True, True, True], f"the menu under line 1, inside 300 px: {menu}")
        page.key("Escape", 27)
        for case, setup in self.STATES:
            page.js("(() => { state = JSON.parse(window.__base); const S = state, W = S.watcher, N = Date.now(), M = 60000, H = 3600000;"
                    " serverDown = false; panelOpened = 0; S.fetchedAt = iso(N); W.running = true; W.paused = null; W.off = null;"
                    " W.checking = false; W.asked = false; W.afterHours = null; W.interval = 60; W.lastFinished = W.lastEnd = iso(N - 20000);"
                    f" {setup}; renderHeader(); renderPanel(); }})(); 0")
            line = page.js(self.LINES)
            with self.subTest(case=case):
                self.assertLess(line["high"], 44, "line 1: one line (22 px buttons, its padding)")
                self.assertLess(line["tops"], 4)
                self.assertEqual(line["cutButtons"], [])
                self.assertEqual(line["cutText"], [], f"line 2 in full: {line['text']!r} {line['next']!r}")
                self.assertEqual([line["line"], line["under"]], ["1px solid", True], "a line between them")
                self.assertLessEqual(line["wide"], 300)
                self.assertTrue(line["title"].startswith(line["text"]), f"all of it in the hover ({line['title']!r})")
        self.assertEqual(page.js("[$('chipNext').textContent.startsWith('data from'), $('chip').title.includes(' · data from ')]"), [True, True])
        page.js("state.health = {level: 'red', kind: 'offline', text: \"Can't reach github.example.com · check the VPN and the proxy settings\"};"
                " state.fetchedAt = new Date(Date.now() - 3 * 86400000).toISOString(); renderHeader(); renderPanel(); 0")
        self.assertGreater(page.js("$('chipText').getBoundingClientRect().height"), 20, "long: on two lines")
        self.assertEqual(page.js(self.LINES)["cutText"], [])
        self.assertGreater(page.js("$('chipText').getBoundingClientRect().width"), 200, "one text across the line, not a narrow column")
        self.assertTrue(page.js("(n => { const t = [...$('chipText').getClientRects()].pop(); return n.top >= t.bottom - 1"
                                " || Math.abs(n.top - t.top) < 4 && n.left >= t.right; })($('chipNext').getBoundingClientRect())"),
                        "its \"data from\" after the words, whole")
        self.assertEqual(page.errors(), [])

    # the panel opened by a test: no event of the server's own (its read of GitHub makes the data fresh) and no read it
    # had asked for; its 3 s from now on, as a busy Mac takes longer between two steps (a test sets them out itself)
    PANEL_HELD = "listening.stop(); clearTimeout(rereading); panelOpened = Date.now() + 60000; 0"

    def test_opening_the_panel_says_updating_never_old_data(self):
        """Opening the panel: "Updating…" with the spinner until the read it starts comes back, never an old "data
        from"; then the fresh state. No answer within 3 s: the stale note as before. Old data: cards the last check
        could not read again (each repo failed), "data from" their time."""
        page = self.panel()
        page.js(f"state.fetchedAt = new Date(Date.now() - 3 * 86400000).toISOString();{READ_FAILED} renderChip(); 0")
        self.assertTrue(page.js("$('chipNext').textContent.startsWith('data from')"), "closed: its last data")
        # every read of the status waits for the test; reads counts them (the page's own timer may ask too)
        page.js("window.held = []; window.reads = 0; (real => { fetch = (...args) => String(args[0]).startsWith('/api/status')"
                " ? new Promise(go => { reads++; held.push(old => go(real(...args).then(r => r.json()).then(d => {"
                " if (old) Object.assign(d, {fetchedAt: new Date(Date.now() - 3 * 86400000).toISOString(),"
                " repos: d.repos.map(r => Object.assign(r, {error: 'HTTP 500'}))}); return new Response(JSON.stringify(d)); }))); })"
                " : real(...args); })(fetch); 0")
        page.js(f"panelShown(true); {self.PANEL_HELD}")
        self.assertEqual(page.js("[$('chipText').textContent, $('chipNext').textContent, $('ring').getAttribute('class'),"
                                 " getComputedStyle($('ring')).display !== 'none']"), ["Updating…", "", "ring checking", True])
        page.wait("held.length >= 1")
        page.js("window.reads = 0; held.shift()(true); 0")  # the server's old cache first: its read of GitHub runs
        page.wait("reads >= 1 && held.length >= 1")         # asked again
        self.assertEqual(page.js("[$('chipText').textContent, $('chipNext').textContent]"), ["Updating…", ""], "never the old data")
        page.js("held.splice(0).forEach(go => go(false)); 0")
        page.wait("$('chipText').textContent !== 'Updating…'")
        self.assertRegex(page.js("$('chipText').textContent"), r"^(Checking|just now|\d+ (s|min) ago|no check yet)$")
        self.assertEqual(page.js("$('chipNext').textContent"), "", "fresh: no stale note")
        page.js(f"panelShown(false); state.fetchedAt = new Date(Date.now() - 3 * 86400000).toISOString();{READ_FAILED}"
                f" panelShown(true); {self.PANEL_HELD}")
        page.wait("held.length >= 1")
        self.assertEqual(page.js("$('chipText').textContent"), "Updating…")
        page.js("panelOpened = Date.now() - 3001; renderChip(); 0")   # 3 s and no answer: the stale note, as before
        self.assertTrue(page.js("$('chipNext').textContent.startsWith('data from')"))
        self.assertNotEqual(page.js("$('chipText').textContent"), "Updating…")
        page.js("held.forEach(go => go()); 0")
        self.assertEqual(page.errors(), [])

    def test_the_panel_follows_the_theme_and_is_readable_in_each(self):
        """The theme picked on the dashboard (the same storage), and every text in the panel 4.5:1 on what it sits on."""
        page = self.panel(before="localStorage.setItem('prwatch.theme', 'steampunk')")
        self.assertEqual(page.js("document.documentElement.dataset.theme"), "steampunk")
        page.js("state.update = Object.assign({}, state.update, {behind: 1, newVersion: 'v9.9.0', changes: []});"
                " state.background = Object.assign({}, state.background, {active: true}); renderPrs(); 0")
        page.js(self.LINE + "; renderPanel(); 0")
        seen = ("[...document.querySelectorAll('.ptile b, .ptile span, .pcap span, .pr .tag, .pr .ptitle, .pr .pn, .pr .pn .pill, .pnote,"
                " .pupd span, #panelFoot .mi, #panelFoot .mi kbd, #panelFoot .switch span:last-child, #chipText, #everyBtn')]"
                ".filter(e => e.getClientRects().length).map(e => { let under = e;"
                " while (getComputedStyle(under).backgroundColor === 'rgba(0, 0, 0, 0)') under = under.parentElement;"
                " return [e.className || e.tagName, e.textContent.trim().slice(0, 30), getComputedStyle(e).color,"
                " getComputedStyle(under).backgroundColor]; })")
        tiles = ("[...document.querySelectorAll('.ptile')].map(t => { t.setAttribute('aria-selected', 'true'); const b = getComputedStyle(t).backgroundColor,"
                 " r = [...t.children].map(e => [t.dataset.tile, e.textContent, getComputedStyle(e).color, b]); t.setAttribute('aria-selected', 'false'); return r; }).flat()")
        for theme in THEMES:
            page.js(f"applyTheme('{theme}')")
            for pick in ("me", "queued", "mine"):
                page.js(f"panelPick = '{pick}'; renderPanel(); 0")
                found = page.js(seen) + page.js(tiles)
                self.assertGreater(len(found), 25)
                for name, text, colour, under in found:
                    with self.subTest(theme=theme, pick=pick, element=name, text=text):
                        self.assertGreaterEqual(contrast(hexed(colour), hexed(under)), 4.5, (colour, under))
        self.assertEqual(page.errors(), [])


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class Pictures(unittest.TestCase):
    def test_the_readme_pictures_are_taken_each_at_its_size(self):
        """docs/development/make-screenshots.sh and docs/development/make-theme-preview.sh, as bin/release.sh runs
        them: the dashboard's pictures (the whole dashboard, the menu-bar panel and each section of Settings as tall
        as they are, each part of the dashboard alone, the panel's states on one sheet, the others at their size; the
        script stops on a page not in Spring Night), and
        themes.png with its shots, each with
        v9.8.7 in its header (the setup page, the panel and the Settings sections have none: those change only with the
        page). A second run gives the same picture again."""
        out = tempfile.mkdtemp(prefix="pictures-")
        self.addCleanup(shutil.rmtree, out, True)
        shots, again = os.path.join(out, "shots"), os.path.join(out, "again")
        for script, args, headers in (("make-screenshots.sh", [out], 9),
                                      ("make-theme-preview.sh", [os.path.join(out, "themes.png"), shots], len(THEMES)),   # one shot each
                                      ("make-screenshots.sh", ["--themes", "dark", again], 1)):
            taken = subprocess.run([os.path.join(REPO, "docs", "development", script), "--version", "v9.8.7", *args],
                                   cwd=REPO, capture_output=True, text=True, timeout=900)   # a busy Mac: minutes
            self.assertEqual(taken.returncode, 0, taken.stdout + taken.stderr)
            self.assertEqual(taken.stdout.count(".png (header v9.8.7)\n"), headers, taken.stdout)
        with open(os.path.join(shots, "dark.png"), "rb") as first, open(os.path.join(again, "dark.png"), "rb") as second:
            self.assertTrue(first.read() == second.read(), "a second run: the same picture, byte for byte")

        def sizes(folder):
            found = {}
            for name in os.listdir(folder):
                if name.endswith(".png"):
                    with open(os.path.join(folder, name), "rb") as png:
                        found[name] = struct.unpack(">II", png.read(24)[16:24])   # the width and height in its IHDR
            return found
        taken = sizes(out)
        width, height = taken.pop("dashboard-all.png")
        self.assertEqual((width, height >= 1000), (1240, True), height)
        width, height = taken.pop("menu-bar-panel.png")  # the panel as tall as its rows, not the window's 1000
        self.assertEqual((width, 250 <= height <= 800), (300, True), height)
        width, height = taken.pop("menu-bar-panel-states.png")   # eight panels, three to a row
        self.assertEqual((width, height >= 1000), (1100, True), height)
        header, menu = taken.pop("header.png"), taken.pop("header-check-menu.png")
        self.assertEqual((header[0], menu[0], 60 <= header[1] < menu[1] <= 400), (1240, 1240, True), (header, menu))   # one row
        steps = taken.pop("header-check-steps.png")      # the status's panel open under the row
        self.assertEqual((steps[0], steps[1] > menu[1]), (1240, True), steps)
        for name in ("cards", "my-prs", "review-queue", "repos", "recent"):   # the part alone, as the page draws it
            width, height = taken.pop(f"{name}.png")
            self.assertEqual((300 <= width < 1240, height >= 80), (True, True), (name, width, height))
        with open(os.path.join(REPO, "dashboard", "ui", "settingssections", "settingssections.js")) as source:
            listed = source.read().split("const SECTIONS = [", 1)[1].split("];", 1)[0]
        sections = re.findall(r'^  \["\w+", "([^"]+)", "', listed, flags=re.M)
        self.assertEqual(len(sections), 14)
        for name in sections + ["new rule"]:            # each section of Settings, the whole of it: Reviews is long
            folder = re.sub(r"[^a-z0-9]+", "-", name.lower().replace("&", "and")).strip("-")
            width, height = taken.pop(f"settings-{folder}.png")
            self.assertEqual((width, height >= (1300 if folder == "reviews" else 900)), (1240, True), (folder, height))
        for name, wide in (("my-prs-tickets", 640), ("my-prs-map", 640), ("ticket-needed", 640), ("new-ticket", 340)):
            width, height = taken.pop(f"{name}.png")      # the ticket parts, as tall as they are
            self.assertEqual((width, height >= 150), (wide, True), (name, width, height))
        self.assertEqual(taken, {"dashboard-tab.png": (1240, 760),
                                 "dashboard-update.png": (1240, 1000), "setup-wizard.png": (1100, 760),
                                 "themes.png": (1240, 900), "tour.png": (1240, 900), "errors.png": (1240, 900),
                                 "activity.png": (1240, 900), "logs.png": (1240, 900), "phone.png": (390, 844),
                                 "updates-whats-new.png": (1240, 1000), "update-jobs.png": (600, 336)})
        self.assertEqual(sizes(shots), {f"{theme}.png": (1240, 900) for theme in THEMES})


if __name__ == "__main__":
    unittest.main()

