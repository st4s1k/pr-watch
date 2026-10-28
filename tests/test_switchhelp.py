"""The "?" after each switch's name (bin/settings/switchhelp.py, dashboard/ui/switchhelp/): the page carries every
switch's words; a guard finds a switch of the dashboard or the panel with no circle, and Settings' switches keep their
help line instead. What the words say and their defaults: bin/settings/tests/test_switchhelp.py. The sources and the
page as served: no sandbox, no server, no browser (the circle's hover, focus and tap: test_components)."""
import json
import os
import re
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import pages  # noqa: E402
from settings import api as settings  # noqa: E402

SWITCH = re.compile(r'<label class=(?:"|\$\{")switch\b')   # a switch's label, as the markup writes it
CIRCLE = re.compile(r'\bCircle\}|switchHelp\.(?:circle|attrs)\(')   # the component, its markup for a string-built
# part, or the words on the switch's name (My PRs' flow)
SETTINGS = ('data-key="${key}"', 'id="phoneOn"', 'data-r="auto_review"', 'id="motionOn"', 'data-key="usage.resume"')
# Settings' own (Reduce animations and Usage's resume among them): a help line under each, no circle
SETUP_ONLY = set(pages.SETUP_UI_JS) - set(pages.UI_JS) - set(pages.ALL_LATER)   # the setup page's own parts
NAME_BEFORE = 200                                       # chars: a switch with no name of its own has it just before


def markup():
    """{path: source} of every part of the dashboard and the panel (not the setup page's own) that may draw a switch."""
    paths = ["dashboard/index.html"] + sorted(os.path.relpath(os.path.join(root, name), REPO)
                                              for root, _, names in os.walk(os.path.join(REPO, "dashboard", "ui"))
                                              for name in names if name.endswith(".js")
                                              and os.path.relpath(os.path.join(root, name), "dashboard") not in SETUP_ONLY)
    return {path: open(os.path.join(REPO, path), encoding="utf-8").read() for path in paths}


def switches_without_circle(text):
    """The switches in text with no "?": in the label, or, for a label with nothing after its track (its name sits
    before it, e.g. Working hours), in the name just before, after any switch before it. Settings' switches are left
    out."""
    missing = []
    for found in SWITCH.finditer(text):
        label = text[found.start():text.index("</label>", found.start())]
        if any(marker in label for marker in SETTINGS):
            continue
        nameless = label.rstrip().endswith('<span class="track"></span>')
        since = max(found.start() - NAME_BEFORE, text.rfind("</label>", 0, found.start()), 0)
        where = text[since:found.start()] if nameless else label
        if not CIRCLE.search(where):
            missing.append(label[:90])
    return missing


class Words(unittest.TestCase):
    def test_the_page_carries_the_words(self):
        for name in ("index.html", "gallery.html"):
            with self.subTest(page=name):
                served = pages.page(name, {}, "PR Watch")
                self.assertNotIn("{{SWITCH_HELP}}", served)
                self.assertIn(f"const WORDS = {json.dumps(settings.switch_words())};", served)


class Table(unittest.TestCase):
    def test_the_page_and_tour_read_the_table(self):
        served = pages.page("index.html", {}, "PR Watch")
        words = settings.switch_words()
        self.assertIn(f"const WORDS = {json.dumps(words)};", served)
        for switch_id, row in words.items():
            with self.subTest(switch=switch_id):
                self.assertEqual(sorted(row), ["default", "key", "name", "off", "on", "short", "step"])
        sources = {}
        for name in ("automation/automation.js", "toursettings/toursettings.js"):
            with open(os.path.join(REPO, "dashboard", "ui", name), encoding="utf-8") as source:
                sources[name] = source.read()
        listed = re.findall(r'"(\w+)"', re.search(r"const IDS = \[(.*?)\]", sources["automation/automation.js"], re.S).group(1))
        self.assertEqual(len(listed), 17)
        for switch_id in listed:
            for name, text in sources.items():
                with self.subTest(switch=switch_id, file=name):
                    self.assertNotIn(f'"{words[switch_id]["name"]}', text, "the name is the table's, not written here")
                    self.assertNotIn(words[switch_id]["short"], text)
        self.assertLess(served.index("/* ui/automation/automation.js */"), served.index("/* ui/toursettings/toursettings.js */"),
                        "the tour's Settings chapter builds at load from Automation's IDS")


class Circles(unittest.TestCase):
    def test_every_switch_of_the_dashboard_and_the_panel_has_its_circle(self):
        for path, text in markup().items():
            with self.subTest(path=path):
                self.assertEqual(switches_without_circle(text), [], "a switch with no ?: add switchHelp.Circle after "
                                 "its name, and its row in bin/settings/switchhelp.py")

    def test_settings_keeps_its_help_line_and_shows_no_circle(self):
        index = markup()["dashboard/index.html"]
        labels = [index[found.start():index.index("</label>", found.start())] for found in SWITCH.finditer(index)]
        settings_labels = [label for label in labels if any(marker in label for marker in SETTINGS)]
        self.assertEqual(len(settings_labels), 4,
                         "Settings' fields, its phone switch, a repo's Auto review and a preset's repo")
        self.assertFalse(any(CIRCLE.search(label) for label in settings_labels))

    def test_every_circle_asks_for_a_switch_of_the_table_and_every_row_is_shown(self):
        ids = list(settings.switch_words())                 # the table's rows (bin/settings/switchhelp.py)
        sources = "\n".join(text for path, text in markup().items() if "/switchhelp/" not in path)   # not its gallery
        asked = set(re.findall(r'switchHelp\.Circle\}\s+id="(\w+)"|switchHelp\.circle\("(\w+)"\)', sources))
        asked = {key for pair in asked for key in pair if key}
        self.assertLessEqual(asked, set(ids))
        for key in ids:
            with self.subTest(switch=key):
                self.assertIn(f'"{key}"', sources, "a row no switch shows")

    def test_the_guard_finds_a_switch_with_no_circle(self):
        planted = ('<label class="switch small"><input type="checkbox"/><span class="track"></span>Sound</label>'
                   '<span id="h">Hours</span><label class="switch small"><input type="checkbox"/><span class="track"></span></label>'
                   '<label class=${"switch small" + x}><input/><span class="track"></span>Dim</label>')
        self.assertEqual(len(switches_without_circle(planted)), 3)
        named = ('<span id="h">Hours<${switchHelp.Circle} id="working_hours"/></span><label class="switch small"><input/>'
                 '<span class="track"></span></label>')
        self.assertEqual(switches_without_circle(named), [], "a nameless switch: its circle in the name before it")
        after = ('<label class="switch small"><input/><span class="track"></span><span>Sound<${switchHelp.Circle}'
                 ' id="notifications"/></span></label><label class="switch small"><input/><span class="track"></span></label>')
        self.assertEqual(len(switches_without_circle(after)), 1, "the circle of the switch before it is not its own")


if __name__ == "__main__":
    unittest.main()
