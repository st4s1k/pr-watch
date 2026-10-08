"""pictures/mock.py draws a part as the page does: its styles are the page's own, put together as the server does
(pictures/pagecss.py), common.css inside the page's @layer base, so a part's rules beat its `a` and `button` rules.
On 2026-10-08 a mockup of the Merged list had blue titles, rows 40 px tall instead of 32 and a taller Clear all.
A made-up dashboard in a temp folder for the filling; for the look, PR Watch's own dashboard and headless browser
(tests/browser.py), skipped when either is missing.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_mock.py'
"""
import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PICTURES = os.path.join(os.path.dirname(os.path.dirname(HERE)), "pictures")
MOCK = os.path.join(PICTURES, "mock.py")
PRWATCH = os.path.expanduser("~/Workspace/pr-watch")


def load(name, folder):
    spec = importlib.util.spec_from_file_location(name, os.path.join(folder, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


pagecss = load("pagecss", PICTURES)

INDEX = """<html><head><style>
/*{{TOKENS_CSS}}*/
@layer base {
/*{{COMMON_CSS}}*/
.chip { color: red; }
}
/*{{UI_CSS}}*/
</style></head></html>
"""
PAGES = """import os
HERE = os.path.dirname(os.path.abspath(__file__))
UI_CSS = ("ui/second/second.css",   # the page's order, not the alphabet's
          "ui/first/first.css")
COMMON_CSS = ("common.css", "native.css")              # every page
"""
FILES = {"ui/tokens.css": "@layer base, components, themes;\n:root { --text: #eee; }",
         "common.css": "a { color: blue; }", "native.css": "body { cursor: default; }",
         "ui/second/second.css": "@layer components { .two { color: green; } }",
         "ui/first/first.css": "@layer components { .one { color: green; } }"}


class Folder(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)

    def write(self, name, text):
        path = os.path.join(self.dir, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text)
        return path


class PageStyle(Folder):
    def dashboard(self, pages=PAGES):
        for name, text in dict(FILES, **{"index.html": INDEX, "pages.py": pages}).items():
            self.write(name, text)
        return self.dir

    def test_common_css_goes_inside_the_page_layer_and_each_file_where_the_page_puts_it(self):
        css = pagecss.style(self.dashboard())
        order = [":root { --text: #eee; }", "@layer base {", "/* common.css */\na { color: blue; }",
                 "/* native.css */\nbody { cursor: default; }", ".chip { color: red; }\n}",
                 "/* ui/second/second.css */", "/* ui/first/first.css */"]
        places = [css.index(part) for part in order]
        self.assertEqual(places, sorted(places))
        self.assertNotIn("{{", css)

    def test_a_mark_with_no_list_in_pages_py_stops_with_why(self):
        with self.assertRaises(SystemExit) as stop:
            pagecss.style(self.dashboard(pages=PAGES.replace("COMMON_CSS", "OTHER_CSS")))
        self.assertIn("has no COMMON_CSS", str(stop.exception))


# The Merged list (ui/mergedlist/), as the page draws it: a heading with Clear all, two lines
LIST = ('<div style="width:900px"><div class="band mergedlist"><div class="mhead"><h2>Merged today <span class="n">2</span>'
        '</h2><span class="mheadacts"><button class="mclear">Clear all</button></span></div>'
        '<div class="mrow merged"><span class="mrepo">billing</span><a class="title" href="#">Send the batch again</a>'
        '<span class="mmeta">#90 · you · 17:15</span><span class="acts"><button class="linkbtn mx">×</button></span></div>'
        '<div class="mrow merged"><span class="mrepo">trading</span><a class="title" href="#">Publish after the tombstone</a>'
        '<span class="mmeta">#190 · you · 11:02</span><span class="acts"><button class="linkbtn mx">×</button></span></div>'
        '</div></div>')
MEASURE = """(() => {
  const probe = document.createElement("span"); probe.style.color = "var(--text)"; document.body.append(probe);
  const row = document.querySelector(".mrow.merged");
  return {text: getComputedStyle(probe).color, title: getComputedStyle(row.querySelector(".title")).color,
          row: row.getBoundingClientRect().height, clear: document.querySelector(".mclear").getBoundingClientRect().height};
})()"""
SERVED = """import sys
sys.path.insert(0, sys.argv[1])
import pages
html = pages.page("index.html", {}, "t")
print(html[html.index("<style>") + 7:html.index("</style>")], end="")
"""


class Box:                                            # browser.py closes its page with the box it is given
    def on_close(self, close):
        pass


def browser():
    """PR Watch's headless browser (tests/browser.py), or None when it or a Chrome is missing."""
    tests = os.path.join(PRWATCH, "tests")
    if not os.path.exists(os.path.join(tests, "browser.py")) or not os.access(load("chrome", PICTURES).CHROME, os.X_OK):
        return None
    sys.path.insert(0, tests)                         # its budget.py beside it
    try:
        module = load("browser", tests)
    finally:
        sys.path.remove(tests)
    return module if module.available() else None


class LooksLikeThePage(Folder):
    @classmethod
    def setUpClass(cls):
        cls.browser = browser() if os.path.exists(os.path.join(PRWATCH, "dashboard", "pages.py")) else None
        if cls.browser is None:
            raise unittest.SkipTest("no PR Watch dashboard or no headless Chrome here")

    def measure(self, html_path):
        with self.browser.Browser(Box(), width=1000, height=600) as page:
            page.open("file://" + html_path)
            return page.js(MEASURE)

    def test_a_mock_of_the_merged_list_has_the_page_title_colour_and_line_height(self):
        dash = os.path.join(PRWATCH, "dashboard")
        page_run = subprocess.run(["/usr/bin/python3", "-c", SERVED, dash], capture_output=True, text=True)
        self.assertEqual(page_run.returncode, 0, page_run.stderr)
        served = page_run.stdout
        self.write("page.html", '<!doctype html><html data-theme="springnight"><head><meta charset="utf-8">'
                                f"<style>{served}</style></head><body>{LIST}</body></html>")
        self.write("list/body.html", LIST)
        run = subprocess.run(["/usr/bin/python3", MOCK, os.path.join(self.dir, "list"), "--repo", PRWATCH, "--no-open",
                              "--width", "1000", "--height", "400"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr)
        mock_path = os.path.join(self.dir, "list", "list.html")
        page, mock = self.measure(os.path.join(self.dir, "page.html")), self.measure(mock_path)
        self.assertEqual(mock["title"], mock["text"])
        self.assertEqual((mock["row"], mock["clear"]), (page["row"], page["clear"]))
        with open(mock_path) as written:
            self.assertTrue(served in written.read(), "mock.py's style is not the page's as pages.page() serves it")


if __name__ == "__main__":
    unittest.main()
