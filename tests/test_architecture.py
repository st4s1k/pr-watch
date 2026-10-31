"""Guard tests for a clean code base (DECISIONS.md, "How we build"). Each count is a ratchet against
tests/architecture.json: it may stay or go down, never up. When a change brings one down, lower its baseline in the
same commit:

    python3 tests/test_architecture.py --lower      writes the lower counts (never a higher one) into the baseline

and hard limits for what is new: the components in dashboard/ui/ reach the server only through ui/api.js, use colour
tokens only, one component per file, no shadow DOM, htm's ${…} (never JSX's {…}); a source file not in the baseline
stays within 400 lines; third-party code is vendored and small, the terminal's xterm.js loads only with a terminal;
the tests write a clock file, flaky.json and the fixtures only through tests/sandbox.py (tests/inplace.py); every
script turns Python's cache off before it imports one of ours; shipped code, skills and docs name no repo language,
build tool or team ticket key outside the tables (tests/agnostic.py)."""
import ast
import glob
import gzip
import inspect
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
DASHBOARD = os.path.join(REPO, "dashboard")
UI = os.path.join(DASHBOARD, "ui")
BASELINE = os.path.join(TESTS, "architecture.json")
sys.path.insert(0, DASHBOARD)
sys.path.insert(0, TESTS)
import agnostic  # noqa: E402
import inplace  # noqa: E402
import rawlooks  # noqa: E402
import pages  # noqa: E402

MAX_LINES = 400                                          # a new source file: one job, a short read
SOURCES = ("bin/*.py", "bin/*/*.py", "bin/*/*/*.py", "bin/*.sh", "dashboard/*.py", "dashboard/*.html",
           "dashboard/*.js", "dashboard/*.css", "dashboard/ui/*.js", "dashboard/ui/*.css", "dashboard/ui/*/*.js",
           "dashboard/ui/*/*.css", "app/*.swift", "install.sh", "uninstall.sh")
COLOUR = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(")
SIZE = re.compile(r"(?<![\w])(?:--[\w-]*size|font-size)\s*[:=]\s*[\"']?\s*\.?\d[\d.]*(?:px|em|rem|pt)?\b|(?<![-\w])font\s*:[^;{}\"`]*?\.?\d[\d.]*(?:px|em|rem|pt)\b|\bfontSize\s*:\s*\d", re.I)
TEXT = re.compile(r"(?<![-\w])color\s*:\s*(?:#[0-9a-f]{3,8}\b|(?:rgba?|hsla?)\(|(?:white|black|red|green|blue|gr[ae]y|orange|yellow|purple|pink|silver|navy|teal|cyan|magenta)\b)", re.I)
GH_RUN = re.compile(r"\[\s*\"gh\",")                   # a gh process started: ["gh", …]
CLOCK = re.compile(r"datetime\.now\(|time\.time\(\)")
THIRD_PARTY_KB, LIBRARY_KB = 15, 10                     # always-loaded third-party JS, gzip: all together, each
LOOSE = ("bin/*.py", "dashboard/*.py")                  # the files not yet in core or a plugin
PART = re.compile(r"^(?:the host|`bin/[a-z]+/`)$")      # a row's part: the host, core or a plugin's folder


def read(path):
    with open(os.path.join(REPO, path), encoding="utf-8") as source:
        return source.read()


def sources():
    return sorted({os.path.relpath(path, REPO) for pattern in SOURCES for path in glob.glob(os.path.join(REPO, pattern))})


def lines(path):
    return read(path).count("\n")


def python_files():
    return [path for path in sources() if path.endswith(".py")]


def app_code():
    """The Python the app runs: python_files() but a plugin's own tests (bin/<plugin>/tests/), left out as tests/ is.
    Their expected ["gh", …] words start no gh."""
    return [path for path in python_files() if "/tests/" not in path]


def styles():
    """{path: CSS text}: every style sheet and every page's <style>, but the tokens."""
    found = {}
    for path in sources():
        if path.endswith(".css") and path != "dashboard/ui/tokens.css":
            found[path] = read(path)
        elif path.endswith(".html"):
            found[path] = "\n".join(re.findall(r"<style>(.*?)</style>", read(path), re.S))
    return found


def colours(css):
    """The colour values written in CSS rules, but in a theme's own rules (:root[data-theme=…] …)."""
    text = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    count = 0
    for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
        names = [name.strip() for name in selectors.split(",")]
        if not all(name.startswith(":root[data-theme") for name in names):
            count += len(COLOUR.findall(body))
    return count


def measure():
    """Every ratcheted count, as the baseline keeps them."""
    big = {path: lines(path) for path in sources() if lines(path) > MAX_LINES}
    served = pages.page("index.html", {}, "PR Watch")   # all of it: markup a component takes over moves, never adds
    return {
        "lines": big,
        "gh_runs": sum(len(GH_RUN.findall(read(path))) for path in app_code()),
        "clock_reads": sum(len(CLOCK.findall(read(path))) for path in app_code()),
        "css_colours": sum(colours(css) for css in styles().values()),
        "dashboard_bytes": len(served.encode()),
        "raw_corners": counted(rawlooks.corners),
        "raw_tints": counted(rawlooks.tints),
        "raw_buttons": button_looks(),
        "raw_spacing": spacing(),
    }


def counted(count):
    """{path: count} of the page files outside ui/rowstate/ (the shared looks) that `count` finds something in."""
    found = {os.path.relpath(path, REPO): count(open(path, encoding="utf-8").read()) for path in page_files()
             if os.sep + "rowstate" + os.sep not in path}
    return {path: number for path, number in found.items() if number}


def button_looks():
    """{path: count} of the style sheets but ui/button/ (every button's look) that set a button's look."""
    found = {path: len(rawlooks.buttons(css)) for path, css in styles().items() if "/ui/button/" not in "/" + path}
    return {path: number for path, number in found.items() if number}


def spacing():
    """{path: count} of the style sheets (but the tokens) that write padding, margin or gap in raw px."""
    found = {path: len(rawlooks.spaces(css)) for path, css in styles().items()}
    return {path: number for path, number in found.items() if number}


def baseline():
    with open(BASELINE, encoding="utf-8") as source:
        return json.load(source)


def page_files():
    """The page's own css, html and js: not the vendored libraries, not the tokens themselves."""
    found = [path for ending in (".css", ".html", ".js") for path in glob.glob(os.path.join(DASHBOARD, "**", "*" + ending), recursive=True)
             if os.sep + "vendor" + os.sep not in path and not path.endswith(os.path.join("ui", "tokens.css"))]
    return sorted(found)


def ui_files(ending):
    return sorted(glob.glob(os.path.join(UI, "**", "*" + ending), recursive=True))


def placed():
    """{file: (part, move-out)}: the rows of ARCHITECTURE.md's "Where each file goes"."""
    section = read("ARCHITECTURE.md").split("\n## Where each file goes\n", 1)[-1].split("\n## ", 1)[0]
    rows = re.findall(r"^\| `([^`]+)` \| ([^|]+?) \| ([^|]+?) \|$", section, flags=re.M)
    return {path: (part, item) for path, part, item in rows}


TIMER_NAME = re.compile(r"AGAIN|RETRY")                 # a number under such a name is a wait in seconds
TIMERS_RULE = "- **The check's interval is the only timer for remote state.**"   # DECISIONS.md: its Kept list


def numeric(node):
    """True for a number or arithmetic on numbers only (600, 2 * 60)."""
    if isinstance(node, ast.Constant):
        return isinstance(node.value, (int, float)) and not isinstance(node.value, bool)
    if isinstance(node, ast.BinOp):
        return numeric(node.left) and numeric(node.right)
    return isinstance(node, ast.UnaryOp) and numeric(node.operand)


def timers(path, text):
    """["<path> <NAME>"]: the module-level timers of one source, a name bound to timedelta(...), or to a number
    whose name holds AGAIN or RETRY."""
    found = []
    for node in ast.parse(text).body:
        if not isinstance(node, ast.Assign):
            continue
        call = node.value.func if isinstance(node.value, ast.Call) else None
        span = getattr(call, "id", None) == "timedelta" or getattr(call, "attr", None) == "timedelta"
        found += [f"{path} {target.id}" for target in node.targets if isinstance(target, ast.Name)
                  and (span or numeric(node.value) and TIMER_NAME.search(target.id))]
    return found


def timers_kept():
    """The text of DECISIONS.md's rule on timers, from its title to the next rule."""
    text = read("DECISIONS.md")
    return text[text.index(TIMERS_RULE):].split("\n- **", 1)[0]


class Ratchet(unittest.TestCase):
    """The counts of the old way only go down."""

    def setUp(self):
        self.now, self.kept = measure(), baseline()

    def test_the_big_files_only_shrink_and_a_new_file_stays_small(self):
        for path, count in self.now["lines"].items():
            with self.subTest(path=path):
                self.assertIn(path, self.kept["lines"], f"{path} has {count} lines: a new file stays within "
                              f"{MAX_LINES}; split it by job")
                self.assertLessEqual(count, self.kept["lines"][path], f"{path} grew: move what you touch out of it")

    def test_gh_runs_only_from_the_github_module(self):
        self.assertLessEqual(self.now["gh_runs"], self.kept["gh_runs"],
                             "a new gh call: go through core/github.py's gh_run (the one place that starts gh)")

    def test_the_time_is_read_only_through_the_clock(self):
        self.assertLessEqual(self.now["clock_reads"], self.kept["clock_reads"],
                             "a new datetime.now() or time.time(): use core/clock.py's clock(), or the host's (tests set it)")

    def test_colours_live_in_the_tokens(self):
        self.assertLessEqual(self.now["css_colours"], self.kept["css_colours"],
                             "a colour value in CSS: add a token to ui/tokens.css (every theme) and use var(--…)")

    def test_the_dashboard_loads_no_more_code_than_before(self):
        self.assertLessEqual(self.now["dashboard_bytes"], self.kept["dashboard_bytes"],
                             "the page's always-loaded JS, CSS and markup grew: load the new part only when it is used, or move code "
                             "out")


    def test_corners_and_tints_come_from_the_tokens(self):
        for key, hint in (("raw_corners", "use var(--radius-l|m|s), or 50% / 999px for round"), ("raw_tints", "use a --tint- token")):
            for path, count in self.now[key].items():
                with self.subTest(key=key, path=path):
                    self.assertIn(path, self.kept[key], f"{path} writes its own {key[4:]}: {hint}")
                    self.assertLessEqual(count, self.kept[key][path], f"{path} writes more {key[4:]} than before: {hint}")


    def test_spacing_comes_from_the_tokens(self):
        for path, count in self.now["raw_spacing"].items():
            with self.subTest(path=path):
                self.assertLessEqual(count, self.kept["raw_spacing"].get(path, 0),
                                     f"{path} writes more raw spacing px than before ({'; '.join(rawlooks.spaces(styles()[path]))}): "
                                     "use var(--space-…) from ui/tokens.css")

    def test_buttons_are_styled_only_in_ui_button(self):
        for path, count in self.now["raw_buttons"].items():
            with self.subTest(path=path):
                self.assertIn(path, self.kept["raw_buttons"], f"{path} styles a button: pick a variant and size from "
                              "ui/button/, or add a variant there")
                self.assertLessEqual(count, self.kept["raw_buttons"][path], f"{path} styles more buttons than before: "
                                     "pick a variant and size from ui/button/, or add a variant there")


class Counted(unittest.TestCase):
    """The gh and clock counts leave a plugin's own tests out and keep its code (DECISIONS, "Guard tests")."""

    def test_a_plugin_s_tests_are_left_out_and_its_code_is_kept(self):
        self.assertIn("bin/guard/tests/test_shell.py", python_files())
        self.assertNotIn("bin/guard/tests/test_shell.py", app_code())
        self.assertIn("bin/guard/shell.py", app_code())
        self.assertIn("bin/core/github.py", app_code())


class Placed(unittest.TestCase):
    """Each loose file at the top of bin/ and dashboard/ has its row in ARCHITECTURE.md's "Where each file goes": its
    part (core, a plugin's folder or the host) and the move-out that takes it there. The maintainer (2026-10-13): "we
    have A LOT of .py in bin without packages", then "yes" to the map first."""

    def test_every_loose_file_has_a_row_and_every_row_a_file(self):
        loose = sorted(os.path.relpath(path, REPO) for pattern in LOOSE for path in glob.glob(os.path.join(REPO, pattern)))
        rows = placed()
        self.assertEqual([path for path in loose if path not in rows], [],
                         "a new loose file: put it in its plugin, or give it a row (its part and its move-out)")
        self.assertEqual([path for path in rows if path not in loose], [], "a file moved or gone: its row goes")

    def test_each_row_names_its_part_and_its_move_out(self):
        for path, (part, item) in placed().items():
            with self.subTest(path=path):
                self.assertRegex(part, PART, "the host, `bin/core/` or `bin/<plugin>/`")
                self.assertTrue(item.strip(), "the move-out that moves it, or none")


class Components(unittest.TestCase):
    """Hard limits for dashboard/ui/: what is new is built the new way."""

    def test_components_reach_the_server_only_through_the_api_module(self):
        for path in ui_files(".js"):
            if path.endswith(os.sep + "api.js"):
                continue
            with self.subTest(path=os.path.relpath(path, REPO)):
                code = open(path, encoding="utf-8").read()
                self.assertIsNone(re.search(r"\bfetch\(|[^.\w]post\(|XMLHttpRequest|EventSource", code),
                                  "use api.get / api.post (ui/api.js)")

    def test_components_use_colour_tokens_only(self):
        for path in ui_files(".css"):
            if path.endswith("tokens.css"):
                continue
            with self.subTest(path=os.path.relpath(path, REPO)):
                self.assertEqual(COLOUR.findall(open(path, encoding="utf-8").read()), [], "use var(--…) from tokens.css")

    def test_font_sizes_come_from_the_tokens(self):
        for path in page_files():
            with self.subTest(path=os.path.relpath(path, REPO)):
                self.assertEqual(SIZE.findall(open(path, encoding="utf-8").read()), [], "use var(--size-…) from ui/tokens.css")

    def test_text_colours_come_from_the_tokens(self):
        for path in page_files():
            with self.subTest(path=os.path.relpath(path, REPO)):
                self.assertEqual(TEXT.findall(open(path, encoding="utf-8").read()), [], "use var(--…) from ui/tokens.css")

    def test_every_size_token_is_defined_once_and_used(self):
        names = re.findall(r"(--size-[a-z]+)\s*:", read("dashboard/ui/tokens.css"))
        self.assertTrue(names)
        code = "".join(open(path, encoding="utf-8").read() for path in page_files())
        for name in names:
            with self.subTest(token=name):
                self.assertEqual(names.count(name), 1, "defined once")
                self.assertIn(name, code, "and used in the page")

    def test_one_component_per_file_in_its_own_folder_and_no_shadow_dom(self):
        for path in ui_files(".js"):
            code = open(path, encoding="utf-8").read()
            with self.subTest(path=os.path.relpath(path, REPO)):
                self.assertLessEqual(len(re.findall(r"^\s*function [A-Z]\w*\(", code, re.M)), 1, "one component per file")
                self.assertNotIn("attachShadow", code)
                if re.search(r"^\s*function [A-Z]\w*\(", code, re.M):
                    folder = os.path.basename(os.path.dirname(path))
                    self.assertEqual(os.path.basename(path), folder + ".js", "a component lives in ui/<part>/<part>.js")
                    self.assertTrue(os.path.isfile(os.path.join(os.path.dirname(path), folder + ".css")),
                                    "and its style beside it, ui/<part>/<part>.css")
                    self.assertRegex(code, r"\bpart\(\"", "and its states, for the gallery: part(name, {…, states})")

    def test_no_list_of_the_systems_is_left(self):
        """The maintainer, 2026-10-09: "how about we create a plugin or component whatever for the dropdown ... this way we
        have more control and don't rely on macos". Every select and type-ahead list of the dashboard is ours
        (ui/dropdown/): the page's, the time fields' (ui/timefield/) and the setup page's, which loads the component.
        One exception, asked for: the runs' pick of "What the review did" is the system's select on a phone (the
        maintainer, 2026-10-21: "on a phone a native select")."""
        found = {os.path.relpath(path, DASHBOARD) for path in glob.glob(os.path.join(DASHBOARD, "**", "*"), recursive=True)
                 if path.endswith((".js", ".html", ".py")) and os.sep + "vendor" + os.sep not in path
                 and not path.endswith(os.path.join("ui", "didpanel", "didpanel.js"))
                 and re.search(r"<(select|datalist)\b|\slist=\"", read(os.path.relpath(path, REPO)))}
        self.assertEqual(found, set(), "a choice opens ui/dropdown/'s list, never the system's")
        setup = pages.page("setup.html", {}, "PR Watch")
        for name in pages.SETUP_UI_JS + pages.SETUP_UI_CSS:
            self.assertIn(f"/* {name} */", setup, "the setup page loads the dropdown and the time field")

    def test_htm_templates_use_dollar_braces(self):
        for path in ui_files(".js"):
            for template in re.findall(r"html`(.*?)`", open(path, encoding="utf-8").read(), re.S):
                with self.subTest(path=os.path.relpath(path, REPO), template=template[:60]):
                    self.assertIsNone(re.search(r"[=>]\{", template), "htm takes ${x}, not JSX's {x}")

    def test_a_help_circle_is_built_only_by_the_shared_help(self):
        for path in ui_files(".js"):
            if os.path.basename(path) == "switchhelp.js":
                continue
            with open(path, encoding="utf-8") as handle:
                self.assertNotIn('class="swhelp"', handle.read(), f"{path} draws switchHelp.Circle, not its own circle")

    def test_every_component_is_served_and_every_ui_file_is_listed(self):
        listed = set(pages.UI_JS + pages.UI_CSS + pages.ALL_LATER + pages.SETUP_UI_JS + pages.SETUP_UI_CSS + (pages.BUTTON_CSS,)) - set(pages.VENDORED)
        on_disk = {os.path.relpath(path, DASHBOARD) for path in ui_files(".js") + ui_files(".css")}
        self.assertEqual(on_disk - {"ui/tokens.css"}, listed, "dashboard/pages.py lists every ui/ file, in order")

    def test_a_plugins_parts_load_only_when_they_show_and_the_gallery_has_them(self):
        """A plugin's parts (pages.py LATER: My tickets') are not in the page; GET /api/later gives them, and the
        gallery shows them with every other part."""
        served, gallery = pages.page("index.html", {}, "PR Watch"), pages.page("gallery.html", {}, "PR Watch")
        for name in pages.ALL_LATER:
            with self.subTest(part=name):
                code = pages.served(name)
                self.assertNotIn(code, served)
                self.assertIn(code, gallery)
                self.assertNotIn(name, pages.UI_JS + pages.UI_CSS)
        self.assertEqual(sorted(pages.later("mytickets")), ["css", "js"])
        self.assertIn("const myTickets", pages.later("mytickets")["js"])
        self.assertIn("@layer components", pages.later("mytickets")["css"])
        self.assertEqual(pages.later_route({"name": ["mytickets"]}, None), (200, pages.later("mytickets")))
        self.assertEqual(pages.later_route({"name": ["nothing"]}, None)[0], 404)

    def test_the_buttons_look_comes_before_every_page_s_own_css(self):
        """A page's own button rule (a panel row's, a stepper's) wins over ui/button/ by coming after it."""
        for name in ("index.html", "setup.html", "gallery.html"):
            with self.subTest(page=name):
                served = pages.page(name, {}, "PR Watch")
                self.assertIn("button.primary {", served)
                self.assertLess(served.index("button.primary {"), served.index("/* common.css */"))

    def test_component_style_sits_in_the_components_layer(self):
        for path in ui_files(".css"):
            if path.endswith("tokens.css"):
                continue
            with self.subTest(path=os.path.relpath(path, REPO)):
                text = re.sub(r"/\*.*?\*/", "", open(path, encoding="utf-8").read(), flags=re.S).strip()
                # the buttons sit in base, served before the pages' own CSS, so their button rules keep winning until
                # the button allow-list (raw_buttons) is empty
                layer = "base" if path.endswith("ui/button/button.css") else "components"
                self.assertTrue(text.startswith(f"@layer {layer} {{") and text.endswith("}"))


class Looks(unittest.TestCase):
    """A corner or tint is a token by role, and a row's state look is one shared style (DECISIONS, "Sizes, colours and
    spacing come only from shared tokens")."""

    def test_a_planted_raw_corner_and_tint_are_counted(self):
        self.assertEqual(rawlooks.corners(".a { border-radius: 6px } .b { border-radius: var(--row-corner) } "
                                       ".c { border-radius: 50% } .d { border-radius: 0 0 var(--x) var(--x) }"), 1)
        self.assertEqual(rawlooks.tints(".a { background: color-mix(in srgb, var(--blue) 8%, var(--panel)) }"), 1)

    def test_a_planted_raw_spacing_is_named(self):
        planted = ".a { margin: 7px } .b { padding: 0 var(--space-m) } .c { gap: 0; margin-top: 0px } " \
                  ".d { padding-inline: 2px 4px; row-gap: 1px } .e { max-width: 9px; margin: auto } /* margin: 5px */"
        self.assertEqual(rawlooks.spaces(planted), ["margin: 7px", "padding-inline: 2px 4px", "row-gap: 1px"])

    def test_a_planted_row_hover_is_named(self):
        planted = ".tkrow:hover { background: var(--tint-hover) } .tkey:hover { color: var(--text) } " \
                  ".minecard:not(.open, .lit) > .top { padding: 4px }"
        self.assertEqual(rawlooks.row_states(planted), [".tkrow:hover"])
        self.assertEqual(rawlooks.row_states(".tkrow:is(.x, :hover), .tkrow:where(:focus-visible, :hover), .s2.open { background: red }"),
                         [".tkrow.x:hover", ".tkrow:focus-visible:hover", ".s2.open"])
        self.assertEqual(rawlooks.corners(".a { border-top-left-radius: 7px } .b { border-radius: 0px }"), 1)

    def test_a_planted_fold_cut_is_named(self):
        planted = ".fold { mask-image: linear-gradient(black, transparent) } [data-fold].fold { max-height: 9em; overflow: hidden }"
        self.assertEqual(rawlooks.cuts(planted), [".fold"])

    def test_only_a_fold_box_is_cut_or_masked(self):
        self.assertEqual(rawlooks.cuts(read("dashboard/ui/fold/fold.css")), [], "key the cut and fade on [data-fold].fold")

    def test_a_planted_button_look_is_named(self):
        planted = ".x button.small { padding: 2px } .y button { margin: 0 } .z .linkbtn:hover { color: var(--blue) } " \
                  ".w .cht-btn { height: 3px }"
        self.assertEqual(rawlooks.buttons(planted), [".x button.small", ".z .linkbtn:hover", ".w .cht-btn"])

    def test_row_states_live_in_rowstate(self):
        for path, css in styles().items():
            if "/rowstate/" in path:
                continue
            with self.subTest(path=path):
                self.assertEqual(rawlooks.row_states(css), [], "a row's hover, picked, lit or open look goes in ui/rowstate/")


class ThirdParty(unittest.TestCase):
    """No npm, no build: vendored files, small, each one named in DECISIONS.md."""

    def test_the_always_loaded_libraries_are_small(self):
        total = 0
        for name in pages.VENDORED:
            size = len(gzip.compress(read("dashboard/" + name).encode())) / 1024
            total += size
            with self.subTest(library=name):
                self.assertLessEqual(size, LIBRARY_KB)
        self.assertLessEqual(total, THIRD_PARTY_KB)

    def test_the_terminal_loads_only_when_one_opens(self):
        served = pages.page("index.html", {}, "PR Watch")
        self.assertNotIn(read("dashboard/vendor/xterm.js")[:2000], served)
        self.assertNotIn("xterm.js", " ".join(pages.VENDORED))

    def test_every_library_is_named_in_the_decisions(self):
        decisions = read("DECISIONS.md")
        for path in glob.glob(os.path.join(DASHBOARD, "vendor", "*.js")):
            with self.subTest(library=os.path.basename(path)):
                self.assertTrue(os.path.basename(path) in decisions, "a new library needs a line in DECISIONS.md saying why")


def skill_scripts():
    return sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "skills", "**", "*.py"),
                                                                    recursive=True))


def cache_left_on():
    """[path:line]: each script's first import of a pr-watch module (bin/, dashboard/, or a skill's module beside the
    script) when no `sys.dont_write_bytecode = True` at the top level comes before it: that import saves a __pycache__
    inside the app."""
    app = {os.path.splitext(os.path.basename(path))[0] for path in python_files() if path.count("/") == 1} \
        | {path.split("/")[1] for path in python_files()
           if path.startswith("bin/") and path.count("/") == 2 and path.endswith("/__init__.py")}   # core, features
    skills = skill_scripts()
    found = []
    for path in python_files() + skills:
        ours = app | {os.path.splitext(os.path.basename(other))[0] for other in skills
                      if os.path.dirname(other) == os.path.dirname(path)}            # a skill's helpers, beside it
        tree = ast.parse(read(path))
        guard = min((node.lineno for node in tree.body if isinstance(node, ast.Assign)   # one in a def runs too late
                     and any(getattr(target, "attr", "") == "dont_write_bytecode" for target in node.targets)),
                    default=None)
        first = None
        for node in ast.walk(tree):
            names = ([alias.name for alias in node.names] if isinstance(node, ast.Import)
                     else [node.module or ""] if isinstance(node, ast.ImportFrom) else [])
            if any(name.split(".")[0] in ours for name in names):
                first = min(first or node.lineno, node.lineno)
        if first and not (guard and guard < first):
            found.append(f"{path}:{first}")
    return found


class TakenOut(unittest.TestCase):
    """A part taken out leaves no word of it behind: only DECISIONS.md and CHANGELOG.md keep why and when, and WORK.md
    may name it in an item. The second-screen page went on 2026-10-12 (the maintainer, 2026-10-09: "drop, seems useless").
    The app's words only: the dev tools (dev/) and the plugins beside the app (plugins/) keep their own history."""
    WORDS = ("pul" + "se",)                            # in two parts: this file is no hit itself

    def test_no_word_of_a_part_taken_out_is_left(self):
        for word in self.WORDS:
            found = subprocess.run(["git", "-C", REPO, "grep", "-l", "-i", word, "--", ".", ":!DECISIONS.md",
                                    ":!CHANGELOG.md", ":!WORK.md", ":!dev", ":!plugins"], capture_output=True, text=True)
            self.assertIn(found.returncode, (0, 1), found.stderr)   # 1: none found
            self.assertEqual(found.stdout.split(), [], word)


class Agnostic(unittest.TestCase):
    """DECISIONS, "PR Watch knows only the tools it runs on": a paragraph names a repo's tool only beside one of
    another language, and no team's ticket key; bin/guard/buildcommands.py and its siblings are the tables."""

    def test_shipped_files_name_no_repo_language_build_tool_or_team_key(self):
        self.assertEqual(agnostic.found(REPO), [], "reword, or name tools of more than one language; tables in "
                                                   "bin/guard/buildcommands.py")

    def test_a_planted_one_language_paragraph_is_named(self):
        text = "First paragraph.\n\nkeep the surefire line\nand more\n\n`./mvnw`, `npm test`, `go test`\n\nsrc/limits.ts\n"
        self.assertEqual(agnostic.named(text, "x.md"), ["x.md:3: surefire"])
        team = re.compile(r"\bABC-\d+\b")
        self.assertEqual(agnostic.named("see ABC-123", "y.md", team=team), ["y.md:1: ABC-123"])

    def test_the_team_keys_come_from_the_presets_and_are_none_without_them(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertIsNone(agnostic.team_keys(folder))
            os.mkdir(os.path.join(folder, "presets"))
            with open(os.path.join(folder, agnostic.PRESETS), "w", encoding="utf-8") as out:
                json.dump({"presets": [{"jira_team": "XY.Z-Team"}, {"title": "no team"}]}, out)
            keys = agnostic.team_keys(folder)
            self.assertEqual([hit.group() for hit in keys.finditer("xy.z-12 XYQZ-1 see XY.Z-7")], ["xy.z-12", "XY.Z-7"])


OLD_PLACES = re.compile(r"Workspace/tickets/\.pr-watch|Application Support/PR Watch|\"Application Support\", \"PR Watch\"|\bAPP_SUPPORT\b")
CONFIG_READ = re.compile(r"environ\.get\(\s*[\"']PR_WATCH_CONFIG[\"']|environ\[\s*[\"']PR_WATCH_CONFIG[\"']\s*\]|getenv\(\s*[\"']PR_WATCH_CONFIG[\"']")
HOME_MODULE, MOVE_MODULE = "bin/core/home.py", "bin/core/movehome.py"
NOT_SHIPPED = ("dev/", "tests/", "CHANGELOG.md", "DECISIONS.md", "WORK.md")


def shipped_files():
    """The tracked files that ship (and are text): everything but dev/, the tests, the changelog and the decisions."""
    listed = subprocess.run(["git", "ls-files"], cwd=REPO, capture_output=True, text=True, check=True).stdout.split("\n")
    return [path for path in listed if path and not path.startswith(NOT_SHIPPED) and "/tests/" not in path
            and not path.endswith((".png", ".icns", ".dmg", ".woff2", ".ttf", ".otf", ".zip", ".gz"))]


def one_home_breaks(path, text):
    """What `text` of the shipped file `path` does against "one folder, one resolver": names an old place outside
    bin/core/movehome.py, or reads PR_WATCH_CONFIG from the environment outside bin/core/home.py."""
    found = []
    if path != MOVE_MODULE and OLD_PLACES.search(text):
        found.append(f"{path}: names an old place of the config or the state: {OLD_PLACES.search(text).group()}")
    if path != HOME_MODULE and CONFIG_READ.search(text):
        found.append(f"{path}: reads PR_WATCH_CONFIG itself")
    return found


class OneHome(unittest.TestCase):
    """DECISIONS, "PR Watch keeps its settings and its state in ~/.pr-watch": bin/core/home.py names them, and
    bin/core/movehome.py is the only file that names where they were before."""

    def test_a_planted_old_place_and_a_planted_read_are_named(self):
        self.assertEqual(one_home_breaks("bin/x.py", "base = '~/Library/Application Support/PR Watch/state'"),
                         ["bin/x.py: names an old place of the config or the state: Application Support/PR Watch"])
        self.assertEqual(one_home_breaks("bin/x.py", 'name = os.environ.get("PR_WATCH_CONFIG")'),
                         ["bin/x.py: reads PR_WATCH_CONFIG itself"])
        self.assertEqual(one_home_breaks(HOME_MODULE, 'os.environ.get("PR_WATCH_CONFIG")'), [])
        self.assertEqual(one_home_breaks(MOVE_MODULE, "APP_SUPPORT = 'Application Support/PR Watch'"), [])

    def test_no_shipped_file_names_an_old_place_or_reads_the_config_variable_but_the_two_modules(self):
        breaks = [one for path in shipped_files() for one in one_home_breaks(path, read(path))]
        self.assertEqual(breaks, [], "ask core/home.py (config_path, state_dir, override); old places: core/movehome.py")


class OneProcessCheck(unittest.TestCase):
    """DECISIONS, "A session is live while its process runs, is the one its file names, and is not on its way out":
    bin/core/alive.py is the one place that asks whether a pid runs; the files of bin/ ask it."""
    CHECK = re.compile(r"os\.kill\([^,]+,\s*0\)")

    def test_a_process_is_checked_only_in_core(self):
        found = [path for path in app_code() if not path.startswith("bin/core/") and self.CHECK.search(read(path))]
        self.assertEqual(found, [], "ask core/alive.py (alive_pid, alive_pids, alive) whether a process runs")


class OneLivenessWord(unittest.TestCase):
    """A kept "started" is only what was true at the start: a reader of a fix session's start (devstarts.json) or of a
    chat asks health.live() (core/alive.py underneath), never `state == "started"`. What may still compare the word
    is named here, each with why; a line marked `# word:` and its reason is allowed too."""
    STARTED = re.compile(r"(?:state\"\)|\[\"state\"\]|\bstate)\s*[!=]=\s*\"started\"")
    KEPT_WORD = {
        "bin/tickets/": "a ticket's start (starts.json): its state machine's word, moved by state machine step 4",
        "bin/storywake.py": "a ticket's start (starts.json)",
        "bin/ticketstart.py": "a ticket's start (starts.json)",
        "bin/fixsession.py": "a ticket's start (starts.json)",
        "bin/ticketchat/spec.py": "a ticket's start (starts.json)",
        "bin/chat/session.py": "the chat's own life: it writes the record, ends it and sends its unsent messages",
        "bin/chat/addresses.py": "Stop on a chat that has a session: it ends the record and its window",
        "bin/devend.py": "the ender: it finds the started records whose window is gone",
        "bin/health/running.py": "the one place that reads the word and asks the process",
    }

    def breaks(self, path, text):
        if path.startswith("bin/core/") or any(path.startswith(kept) for kept in self.KEPT_WORD):
            return []
        return [f"{path}:{number}" for number, line in enumerate(text.split("\n"), 1)
                if self.STARTED.search(line) and "# word:" not in line]

    def test_a_planted_state_check_is_named_with_its_file_and_line(self):
        self.assertEqual(self.breaks("bin/x.py", 'a = 1\nif kept.get("state") == "started":\n    pass'), ["bin/x.py:2"])
        self.assertEqual(self.breaks("bin/x.py", 'if state != "started":'), ["bin/x.py:1"])
        self.assertEqual(self.breaks("bin/x.py", 'if health.live(kept) is not False:'), [])
        self.assertEqual(self.breaks("bin/tickets/x.py", 'if state == "started":'), [])
        self.assertEqual(self.breaks("bin/x.py", 'if state == "started":   # word: the ender'), [], "a marked line")

    def test_no_reader_decides_running_by_the_kept_word(self):
        found = [one for path in app_code() if "/tests/" not in path for one in self.breaks(path, read(path))]
        self.assertEqual(found, [], "ask health.live(record): True, False or None (unknown), bin/health/running.py")


class NoCacheInTheApp(unittest.TestCase):
    """macOS refuses an app that changes itself: every script turns Python's cache off before it imports one of ours
    (test_app.Unbuilt runs them all; this names the file and line in a second)."""

    def test_every_script_turns_the_cache_off_before_it_imports_ours(self):
        self.assertEqual(cache_left_on(), [], "put `sys.dont_write_bytecode = True` before the import, as bin/ does")


class InPlaceWrites(unittest.TestCase):
    """Tests never write a file a running app reads in place (DECISIONS, "A flaky test is a bug"): a clock file, the
    fake gh's flaky.json and its fixtures go through sandbox.set_clock(), box.flaky() and box.change_fixture()."""

    def test_the_tests_write_clocks_flaky_json_and_fixtures_only_through_the_sandbox(self):
        self.assertEqual(inplace.found(TESTS), [], "write them with sandbox.set_clock(), box.flaky(), "
                                                   "box.change_fixture(), box.repo() or box.hosts()")

    def test_a_planted_in_place_write_is_named_with_its_file_and_line(self):
        planted = """import json, os, pathlib, shutil
FLAKY = os.path.join("home", ".fake-gh", "fixtures", "flaky.json")


class Planted:
    def setUp(self):
        self.clock = os.path.join(self.box.tmp, "now")
        self.log = os.path.join(self.box.tmp, "said.log")

    def test(self):
        clock = os.path.join(self.box.tmp, "now")
        with open(clock, "w") as out:
            out.write("2026-09-25T10:00:00Z")
        open(self.clock, mode="w").write("2026-09-25T10:00:00Z")
        json.dump([], open(FLAKY, "w"))
        pathlib.Path(self.box.fake, "fixtures", "hosts.json").write_text("{}")
        shutil.copy("saved.json", os.path.join(self.box.fake, "fixtures", "repos", "acme__api.json"))
        os.remove(FLAKY)
        folder = os.path.join(self.box.fake, "fixtures", "releases")
        with open(os.path.join(folder, "acme__pr-watch.json"), "w") as out:
            json.dump([], out)
        with open(self.log, "a") as out:
            out.write("fine: a log of the test's own")
        with open(clock) as source:
            source.read()
        set_clock(clock, "2026-09-25T10:01:00Z")
        self.box.flaky({"match": "pr view 215", "times": 1})

    def other(self):
        with open(self.log, "w") as out:
            out.write("fine: self.clock is another name")
"""
        self.assertEqual(inplace.writes(planted, "tests/test_planted.py"), [
            'tests/test_planted.py:12: with open(clock, "w") as out:',
            'tests/test_planted.py:14: open(self.clock, mode="w").write("2026-09-25T10:00:00Z")',
            'tests/test_planted.py:15: json.dump([], open(FLAKY, "w"))',
            'tests/test_planted.py:16: pathlib.Path(self.box.fake, "fixtures", "hosts.json").write_text("{}")',
            'tests/test_planted.py:17: shutil.copy("saved.json", os.path.join(self.box.fake, "fixtures", "repos", '
            '"acme__api.json"))',
            'tests/test_planted.py:18: os.remove(FLAKY)',
            'tests/test_planted.py:20: with open(os.path.join(folder, "acme__pr-watch.json"), "w") as out:'])


def lower():
    """The baseline with every count at most what it is now (never a higher one)."""
    kept, now = baseline(), measure()
    for key, value in now.items():
        if isinstance(value, dict):
            kept[key] = {path: min(count, kept.get(key, {}).get(path, count)) for path, count in value.items()
                         if path in kept.get(key, {})}
        else:
            kept[key] = min(value, kept[key])
    with open(BASELINE, "w", encoding="utf-8") as out:
        json.dump(kept, out, indent=2, sort_keys=True)
        out.write("\n")
    print(json.dumps(kept, indent=2, sort_keys=True))


class NoHiddenTimers(unittest.TestCase):
    """No timer of its own holds back a read of GitHub or Jira, or a retry: the check's interval is the only one. A
    timer that is no such read stays, named with its why in the rule's Kept list. The maintainer (2026-10-20): "I
    assume every remote state is updated using this check, I don't want hidden timers"."""

    def test_a_planted_timer_is_named(self):
        planted = "from datetime import timedelta\nAGAIN = timedelta(minutes=5)\nRETRY = 600\nAGAIN_TEXT = 'words'\n" \
                  "LIMIT = 30\n"
        self.assertEqual(timers("bin/x.py", planted), ["bin/x.py AGAIN", "bin/x.py RETRY"])

    def test_every_timer_is_in_the_rule_s_kept_list(self):
        kept = timers_kept()
        for path in app_code():
            for found in timers(path, read(path)):
                name = found.rsplit(" ", 1)[1]
                with self.subTest(timer=found):
                    self.assertRegex(kept, rf"`{re.escape(path)}` [^\n]*\b{name}\b",
                                     "a timer on a GitHub or Jira read: read at every check, or add it to the rule's "
                                     "Kept list with why")


class NeverRaised(unittest.TestCase):
    """The counts only go down: nothing raises one (DECISIONS, "The architecture check is never raised.")."""

    def test_lower_takes_no_count_to_raise(self):
        self.assertEqual(dict(inspect.signature(lower).parameters), {})

    def test_no_file_offers_to_raise_a_count(self):
        word = "--" + "raise"
        for path in app_code() + glob.glob(os.path.join(REPO, "tests", "*.py")) + \
                glob.glob(os.path.join(REPO, "docs", "**", "*.md"), recursive=True):
            with self.subTest(path=path):
                self.assertNotIn(word, read(path))


if __name__ == "__main__":
    if sys.argv[1:] == ["--lower"]:
        lower()
    else:
        unittest.main()
