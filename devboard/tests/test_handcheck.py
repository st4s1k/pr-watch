"""A plain control has the arrow, as in a Mac app (PR Watch's DECISIONS "PR Watch feels like a Mac app"). ship.py
refuses a build that adds `cursor: pointer` under dashboard/ (dashboard/vendor/ aside) and names its lines
(runner/handcheck.py, runner/builddiff.py); the build prompt's look step says to leave a mockup's `cursor: pointer`
out. Everything runs in temp folders: a git folder stands for ../pr-watch-dev.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_handcheck.py'
"""
import unittest

from test_lookmatch import PLAIN, PROMPT, Built, work

TITLE = "A fix with no look."
ROWS = ".row { display: flex; }\n.row .name { cursor: default; }\n"          # committed before the build


class ThePrompt(unittest.TestCase):
    def test_the_look_step_says_to_leave_a_mockups_hand_out(self):
        with open(PROMPT) as source:
            text = " ".join(source.read().split())
        self.assertIn("Leave out a mockup's `cursor: pointer`: a plain control has the arrow, as in a Mac app, and "
                      "ship.py refuses the hand under dashboard/", text)


class ShipHand(Built):
    def setUp(self):
        super().setUp()
        self.write("dashboard/ui/rows/rows.css", ROWS)
        self.write("dashboard/vendor/xterm.css", ".xterm { cursor: text; }\n")
        self.start(PLAIN)

    def assert_refused(self, run, *lines):
        self.assertEqual(run.returncode, 1)
        self.assertIn("this build sets the hand cursor (`cursor: pointer`)", run.stderr)
        self.assertIn("Take these lines out, a mockup's `cursor: pointer` too, then run ship.py again:\n  "
                      + "\n  ".join(lines), run.stderr)
        self.assertEqual(self.read("WORK.md"), work(PLAIN), "nothing was written")

    def test_a_changed_file_that_adds_the_hand_is_refused_with_its_line(self):
        self.write("dashboard/ui/rows/rows.css", ROWS + "button { color: red; }\nbutton:hover { cursor: pointer; }\n")
        self.assert_refused(self.ship(TITLE), "dashboard/ui/rows/rows.css:4: button:hover { cursor: pointer; }")

    def test_a_new_file_and_a_staged_one_are_named_together(self):
        self.write("dashboard/ui/pick/pick.js", "const css = `\n  .pick{cursor:pointer}\n`;\n")
        self.write("dashboard/index.html", "<style>\n.tile { CURSOR : Pointer; }\n</style>\n")
        self.git("add", "dashboard/index.html")
        self.assert_refused(self.ship(TITLE), "dashboard/index.html:2: .tile { CURSOR : Pointer; }",
                            "dashboard/ui/pick/pick.js:2: .pick{cursor:pointer}")

    def test_the_hand_and_a_bad_changelog_are_named_together(self):
        self.write("dashboard/native.css", "a { cursor: pointer; }\n")
        self.write("CHANGELOG.md", "# Changelog\n\nThe intro.\n\n## v1.0.0\n\n### Old\n\n- **Fixed** Old.\n")
        self.write("section.md", "### The rows\n\nA plain paragraph.\n")
        run = self.ship(TITLE, "--changelog", f"{self.dir}/section.md")
        self.assert_refused(run, "dashboard/native.css:1: a { cursor: pointer; }")
        self.assertIn("These lines break it:\n  A plain paragraph.", run.stderr)
        self.assertNotIn("Unreleased", self.read("CHANGELOG.md"))

    def test_a_build_without_the_hand_ships(self):
        self.write("dashboard/ui/rows/rows.css", ROWS + ".row .grip { cursor: grab; }\n")
        run = self.ship(TITLE)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertNotIn(TITLE, self.read("WORK.md"))

    def test_vendor_and_files_outside_dashboard_are_aside(self):
        self.write("dashboard/vendor/xterm.css", ".xterm .link { cursor: pointer; }\n")
        self.write("mockups/rows/extra.css", ".row { cursor: pointer; }\n")
        self.write("tests/test_native.py", 'HAND = "cursor: pointer"\n')
        self.assertEqual(self.ship(TITLE).returncode, 0)

    def committed_hand(self):
        """The item before set the hand: committed, built on while it is tested."""
        self.write("dashboard/ui/rows/rows.css", ROWS + ".row a { cursor: pointer; }\n")
        self.write("dashboard/ui/old/old.css", ".old { cursor: pointer; }\n")
        self.git("add", "-A")
        self.git("commit", "-qm", "the item before")

    def test_a_hand_the_item_before_committed_is_not_this_builds(self):
        self.committed_hand()
        self.assertEqual(self.ship(TITLE).returncode, 0)

    def test_taking_the_hand_out_ships(self):
        self.committed_hand()
        self.write("dashboard/ui/rows/rows.css", ROWS)
        self.git("rm", "-q", "dashboard/ui/old/old.css")
        run = self.ship(TITLE)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_odd_names_and_lines_are_named_as_they_are(self):
        self.write("dashboard/ui/my rows [2]/rows.css", ".a { color: red; }\n")
        self.write("dashboard/ui/pick/pick.js", "let i = 0;\n")
        self.git("add", "-A")
        self.git("commit", "-qm", "base two")
        self.write("dashboard/ui/my rows [2]/rows.css", ".a { color: red; }\n.b { cursor: pointer; }\n")
        self.write("dashboard/ui/pick/pick.js", "let i = 0;\n++i; tile.style = 'cursor: pointer';\n")
        self.write("dashboard/ui/new/new.css", ".c {}\f\n.d { cursor: pointer; }\n")    # a form feed is not a line end
        self.assert_refused(self.ship(TITLE), "dashboard/ui/my rows [2]/rows.css:2: .b { cursor: pointer; }",
                            "dashboard/ui/new/new.css:2: .d { cursor: pointer; }",
                            "dashboard/ui/pick/pick.js:2: ++i; tile.style = 'cursor: pointer';")

    def test_a_git_setting_that_changes_the_diffs_names_does_not_hide_the_hand(self):
        self.git("config", "diff.noprefix", "true")
        self.git("config", "diff.renames", "copies")
        self.write("dashboard/ui/rows/rows.css", ROWS + "button { cursor: pointer; }\n")
        self.write("dashboard/ui/copy/rows.css", ROWS + "a { cursor: pointer; }\n")
        self.git("add", "-A")
        self.assert_refused(self.ship(TITLE), "dashboard/ui/copy/rows.css:3: a { cursor: pointer; }",
                            "dashboard/ui/rows/rows.css:3: button { cursor: pointer; }")

    def test_a_font_under_dashboard_is_not_read_as_lines(self):
        self.write("dashboard/fonts/face.woff2", b"wOF2\0cursor: pointer\0")
        self.assertEqual(self.ship(TITLE).returncode, 0)


if __name__ == "__main__":
    unittest.main()
