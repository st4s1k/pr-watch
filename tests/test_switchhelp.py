"""The "?" after each switch's name (bin/switchhelp.py, dashboard/ui/switchhelp/): every switch's words say what on
gives, what off means and its default, the default read from prwatch's; the page carries them; a guard finds a switch
of the dashboard or the panel with no circle, and Settings' switches keep their help line instead. Plain functions
and the sources: no sandbox, no server, no browser (the circle's hover, focus and tap: test_components)."""
import json
import os
import re
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import pages  # noqa: E402
import prwatch  # noqa: E402
import switchhelp  # noqa: E402

IDS = ["auto_review", "notifications", "working_hours", "auto_rebase", "mine_review", "auto_fix", "auto_push",
       "auto_merge", "repo_auto_review", "pr_auto_fix", "pr_auto_push"]    # Auto-rebase has no switch per repo
SWITCH = re.compile(r'<label class=(?:"|\$\{")switch\b')   # a switch's label, as the markup writes it
CIRCLE = re.compile(r'\bCircle\}|switchHelp\.(?:circle|attrs)\(')   # the component, its markup for a string-built
# part, or the words on the switch's name (My PRs' flow)
SETTINGS = ('data-key="${key}"', 'id="phoneOn"', 'data-r="auto_review"')   # Settings' own:
# a help line under each, no circle
NAME_BEFORE = 200                                       # chars: a switch with no name of its own has it just before


def markup():
    """{path: source} of every part of the dashboard and the panel that may draw a switch."""
    paths = ["dashboard/index.html"] + sorted(os.path.relpath(os.path.join(root, name), REPO)
                                              for root, _, names in os.walk(os.path.join(REPO, "dashboard", "ui"))
                                              for name in names if name.endswith(".js"))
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
    def test_every_switch_says_what_on_gives_what_off_means_and_its_default(self):
        words = switchhelp.words()
        self.assertEqual(list(words), IDS)
        for key, row in words.items():
            with self.subTest(switch=key):
                on, off, default = row["text"].split("\n")
                self.assertTrue(row["name"].strip())
                self.assertRegex(on, r"^On: [A-Z].{20,}\.$")
                self.assertRegex(off, r"^Off: [A-Z].{10,}\.$")
                self.assertIn(default, ("On by default.", "Off by default."))

    def test_the_default_is_prwatch_s_or_the_switch_s_own(self):
        defaults = {key: row["text"].rsplit("\n", 1)[1] for key, row in switchhelp.words().items()}
        self.assertEqual(defaults, {"auto_review": "On by default.", "notifications": "On by default.",
                                    "working_hours": "Off by default.", "auto_rebase": "Off by default.",
                                    "mine_review": "On by default.", "auto_fix": "Off by default.", "auto_push": "On by default.",
                                    "auto_merge": "Off by default.", "repo_auto_review": "On by default.",
                                    "pr_auto_fix": "Off by default.", "pr_auto_push": "On by default."})

    def test_a_changed_default_changes_the_words(self):
        with mock.patch.dict(prwatch.DEFAULTS, notifications=False), \
                mock.patch.dict(prwatch.AUTO_DEFAULTS, enabled=False):
            words = switchhelp.words()
        self.assertTrue(words["notifications"]["text"].endswith("\nOff by default."))
        self.assertTrue(words["auto_review"]["text"].endswith("\nOff by default."))

    def test_the_page_carries_the_words(self):
        for name in ("index.html", "gallery.html"):
            with self.subTest(page=name):
                served = pages.page(name, {}, "PR Watch")
                self.assertNotIn("{{SWITCH_HELP}}", served)
                self.assertIn(f"const WORDS = {json.dumps(switchhelp.words())};", served)


class Circles(unittest.TestCase):
    def test_every_switch_of_the_dashboard_and_the_panel_has_its_circle(self):
        for path, text in markup().items():
            with self.subTest(path=path):
                self.assertEqual(switches_without_circle(text), [], "a switch with no ?: add switchHelp.Circle after "
                                 "its name, and its row in bin/switchhelp.py")

    def test_settings_keeps_its_help_line_and_shows_no_circle(self):
        index = markup()["dashboard/index.html"]
        labels = [index[found.start():index.index("</label>", found.start())] for found in SWITCH.finditer(index)]
        settings = [label for label in labels if any(marker in label for marker in SETTINGS)]
        self.assertEqual(len(settings), 4, "Settings' fields, its phone switch, a repo's Auto review and a preset's repo")
        self.assertFalse(any(CIRCLE.search(label) for label in settings))

    def test_every_circle_asks_for_a_switch_of_the_table_and_every_row_is_shown(self):
        sources = "\n".join(text for path, text in markup().items() if "/switchhelp/" not in path)   # not its gallery
        asked = set(re.findall(r'switchHelp\.Circle\}\s+id="(\w+)"|switchHelp\.circle\("(\w+)"\)', sources))
        asked = {key for pair in asked for key in pair if key}
        self.assertLessEqual(asked, set(IDS))
        for key in IDS:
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
