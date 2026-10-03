"""Guard tests for a clean code base (DECISIONS.md, "How we build"). Each count is a ratchet against
tests/architecture.json: it may stay or go down, never up. When a change brings one down, lower its baseline in the
same commit:

    python3 tests/test_architecture.py --lower      writes the lower counts (never a higher one) into the baseline
    python3 tests/test_architecture.py --raise <count>   one count (gh_runs, dashboard_bytes, …) as it is now: only
                                                    with a line in DECISIONS.md saying why it got worse

and hard limits for what is new: the components in dashboard/ui/ reach the server only through ui/api.js, use colour
tokens only, one component per file, no shadow DOM, htm's ${…} (never JSX's {…}); a source file not in the baseline
stays within 400 lines; third-party code is vendored and small, the terminal's xterm.js loads only with a terminal."""
import glob
import gzip
import json
import os
import re
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
DASHBOARD = os.path.join(REPO, "dashboard")
UI = os.path.join(DASHBOARD, "ui")
BASELINE = os.path.join(TESTS, "architecture.json")
sys.path.insert(0, DASHBOARD)
import pages  # noqa: E402

MAX_LINES = 400                                          # a new source file: one job, a short read
SOURCES = ("bin/*.py", "bin/*.sh", "dashboard/*.py", "dashboard/*.html", "dashboard/*.js", "dashboard/*.css",
           "dashboard/ui/*.js", "dashboard/ui/*.css", "dashboard/ui/*/*.js", "dashboard/ui/*/*.css", "app/*.swift",
           "install.sh", "uninstall.sh")
COLOUR = re.compile(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(")
GH_RUN = re.compile(r"\[\s*\"gh\",")                   # a gh process started: ["gh", …]
CLOCK = re.compile(r"datetime\.now\(|time\.time\(\)")
THIRD_PARTY_KB, LIBRARY_KB = 15, 10                     # always-loaded third-party JS, gzip: all together, each


def read(path):
    with open(os.path.join(REPO, path), encoding="utf-8") as source:
        return source.read()


def sources():
    return sorted({os.path.relpath(path, REPO) for pattern in SOURCES for path in glob.glob(os.path.join(REPO, pattern))})


def lines(path):
    return read(path).count("\n")


def python_files():
    return [path for path in sources() if path.endswith(".py")]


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
    served = pages.page("index.html", {}, "PR Watch")
    always = sum(len(part.encode()) for part in re.findall(r"<(?:script|style)>(.*?)</(?:script|style)>", served, re.S))
    return {
        "lines": big,
        "gh_runs": sum(len(GH_RUN.findall(read(path))) for path in python_files()),
        "clock_reads": sum(len(CLOCK.findall(read(path))) for path in python_files()),
        "css_colours": sum(colours(css) for css in styles().values()),
        "dashboard_bytes": always,
    }


def baseline():
    with open(BASELINE, encoding="utf-8") as source:
        return json.load(source)


def ui_files(ending):
    return sorted(glob.glob(os.path.join(UI, "**", "*" + ending), recursive=True))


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
                             "a new gh call: go through prwatch.gh_run (the one place that starts gh)")

    def test_the_time_is_read_only_through_the_clock(self):
        self.assertLessEqual(self.now["clock_reads"], self.kept["clock_reads"],
                             "a new datetime.now() or time.time(): use prwatch.clock() (tests can set it)")

    def test_colours_live_in_the_tokens(self):
        self.assertLessEqual(self.now["css_colours"], self.kept["css_colours"],
                             "a colour value in CSS: add a token to ui/tokens.css (every theme) and use var(--…)")

    def test_the_dashboard_loads_no_more_code_than_before(self):
        self.assertLessEqual(self.now["dashboard_bytes"], self.kept["dashboard_bytes"],
                             "the page's always-loaded JS and CSS grew: load the new part only when it is used, or say why in "
                             "DECISIONS.md and --raise dashboard_bytes")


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

    def test_htm_templates_use_dollar_braces(self):
        for path in ui_files(".js"):
            for template in re.findall(r"html`(.*?)`", open(path, encoding="utf-8").read(), re.S):
                with self.subTest(path=os.path.relpath(path, REPO), template=template[:60]):
                    self.assertIsNone(re.search(r"[=>]\{", template), "htm takes ${x}, not JSX's {x}")

    def test_every_component_is_served_and_every_ui_file_is_listed(self):
        listed = set(pages.UI_JS + pages.UI_CSS)
        on_disk = {os.path.relpath(path, DASHBOARD) for path in ui_files(".js") + ui_files(".css")}
        self.assertEqual(on_disk - {"ui/tokens.css"}, listed, "dashboard/pages.py lists every ui/ file, in order")

    def test_component_style_sits_in_the_components_layer(self):
        for path in ui_files(".css"):
            if path.endswith("tokens.css"):
                continue
            with self.subTest(path=os.path.relpath(path, REPO)):
                text = re.sub(r"/\*.*?\*/", "", open(path, encoding="utf-8").read(), flags=re.S).strip()
                self.assertTrue(text.startswith("@layer components {") and text.endswith("}"))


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


def lower(raised=None):
    """The baseline with every count at most what it is now (never a higher one), but the count `raised`, which
    takes its value of now."""
    kept, now = baseline(), measure()
    for key, value in now.items():
        if key == "lines":
            kept["lines"] = {path: min(count, kept["lines"].get(path, count)) for path, count in value.items()
                             if path in kept["lines"]}
        else:
            kept[key] = value if key == raised else min(value, kept[key])
    with open(BASELINE, "w", encoding="utf-8") as out:
        json.dump(kept, out, indent=2, sort_keys=True)
        out.write("\n")
    print(json.dumps(kept, indent=2, sort_keys=True))


if __name__ == "__main__":
    if sys.argv[1:] == ["--lower"]:
        lower()
    elif sys.argv[1:2] == ["--raise"] and len(sys.argv) == 3 and sys.argv[2] in measure() and sys.argv[2] != "lines":
        lower(raised=sys.argv[2])
    else:
        unittest.main()
