"""ship.py --changelog (runner/ship.py, runner/writingcheck.py): the section a build session wrote goes under
"## Unreleased" only when each line is a tagged bullet and no sentence is over 25 words (the build's own
skills/writing-std/check.py); else ship.py writes nothing and names the lines. Past sections are not checked.
ship.py --remove (runner/queuefile.py): drops the item from the Bugs or the Queue and renumbers that list; a title in
neither list is refused with nothing written.
Everything runs in a temp folder that stands for ../pr-watch-dev, with a stand-in check.py that counts the words of
each sentence the way the real one does for plain words.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SHIP = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "ship.py")

CHECK = r'''import re, sys
path, long = sys.argv[1], []
for number, line in enumerate(open(path), 1):
    for sentence in re.split(r"[.!?](?:\s|$)", line):
        count = len(re.findall(r"\w+", sentence))
        if count > 25:
            long.append(f"{path}:{number}: {count} words, starting {' '.join(sentence.split()[:8])} …")
print("\n".join(long) or "no sentence over 25 words")
sys.exit(1 if long else 0)
'''
OLD = "## v1.2.3 · 2026-10-01\n\n### Old\n\n- **Fixed** " + " ".join(["old"] * 30) + ".\n"
CHANGELOG = "# Changelog\n\nThe intro.\n\n" + OLD


def section(words, tag="**Fixed**"):
    """A section whose bullet's second sentence has this many words."""
    return f"### A fix\n\n- {tag} Nothing changes for you, only a test. " + " ".join(["word"] * words) + ".\n"


class Worktree(unittest.TestCase):
    """A temp folder that stands for ../pr-watch-dev: CHANGELOG.md and the stand-in check.py."""
    def setUp(self):
        self.wt = tempfile.mkdtemp(prefix="ship-")
        self.addCleanup(shutil.rmtree, self.wt)
        os.makedirs(os.path.join(self.wt, "skills", "writing-std"))
        self.write("skills/writing-std/check.py", CHECK)
        self.write("CHANGELOG.md", CHANGELOG)

    def write(self, name, text):
        with open(os.path.join(self.wt, name), "w") as out:
            out.write(text)

    def read(self, name):
        with open(os.path.join(self.wt, name)) as source:
            return source.read()

    def run_ship(self, *args):
        return subprocess.run([sys.executable, SHIP, self.wt, *args], capture_output=True, text=True)


class ShipChangelog(Worktree):
    def changelog(self):
        return self.read("CHANGELOG.md")

    def ship(self, text):
        self.write("section.md", text)
        return self.run_ship("--changelog", os.path.join(self.wt, "section.md"))

    def test_a_25_word_sentence_passes_and_goes_under_unreleased(self):
        run = self.ship(section(25))
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("## Unreleased\n\n" + section(25), self.changelog())

    def test_a_26_word_sentence_is_refused_naming_its_line_and_nothing_is_written(self):
        run = self.ship(section(26))
        self.assertEqual(run.returncode, 1)
        self.assertIn("section.md:3: 26 words", run.stderr)
        self.assertIn("writing-std", run.stderr)
        self.assertEqual(self.changelog(), CHANGELOG)

    def test_an_untagged_bullet_is_still_refused(self):
        run = self.ship(section(5, tag="**Rules**"))
        self.assertEqual(run.returncode, 1)
        self.assertIn("These lines break it:\n  - **Rules** Nothing changes", run.stderr)
        self.assertNotIn("Split these sentences", run.stderr)
        self.assertEqual(self.changelog(), CHANGELOG)

    def test_an_untagged_bullet_and_a_long_sentence_are_named_together(self):
        run = self.ship(section(26, tag="**Rules**"))
        self.assertIn("These lines break it:", run.stderr)
        self.assertIn("section.md:3: 26 words", run.stderr)
        self.assertEqual(self.changelog(), CHANGELOG)

    def test_past_sections_are_not_checked(self):
        run = self.ship(section(3))
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn(OLD, self.changelog())

    def test_a_build_without_the_check_is_refused(self):
        os.remove(os.path.join(self.wt, "skills", "writing-std", "check.py"))
        run = self.ship(section(3))
        self.assertEqual(run.returncode, 1)
        self.assertIn("check.py is missing", run.stderr)
        self.assertEqual(self.changelog(), CHANGELOG)

    def test_a_crash_of_the_check_is_named_as_one_not_as_long_sentences(self):
        self.write("skills/writing-std/check.py", "raise RuntimeError('Boom')\n")
        run = self.ship(section(3))
        self.assertEqual(run.returncode, 1)
        self.assertIn("skills/writing-std/check.py failed (exit 1):", run.stderr)
        self.assertIn("RuntimeError: Boom", run.stderr)
        self.assertNotIn("Split these sentences", run.stderr)
        self.assertEqual(self.changelog(), CHANGELOG)


WORK = """# Work

## In progress

Building the first bug.

## Bugs (in order)

Worked by the bug runner.

1. **The first bug.** *(S · bug)* One.
2. **The second bug.** *(S · bug)* Two,
   on two lines.

## Queue (in order)

1. **A feature.** *(S · feature)* Stays.
2. **Another feature.** *(S · feature)* Stays too.

## Later (parked, not in the queue)

- later
"""


class ShipRemove(Worktree):
    def setUp(self):
        super().setUp()
        self.write("WORK.md", WORK)

    def test_a_title_in_the_bugs_is_dropped_and_the_bugs_renumbered(self):
        run = self.run_ship("--remove", "The first bug.", "--in-progress", "The second bug.")
        self.assertEqual(run.returncode, 0, run.stderr)
        expected = WORK.replace("1. **The first bug.** *(S · bug)* One.\n2. ", "1. ")
        self.assertEqual(self.read("WORK.md"), expected.replace("Building the first bug.", "The second bug."))

    def test_a_title_in_the_queue_is_dropped_and_the_queue_renumbered(self):
        run = self.run_ship("--remove", "A feature.")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.read("WORK.md"), WORK.replace("1. **A feature.** *(S · feature)* Stays.\n2. ", "1. "))

    def test_a_title_in_neither_list_fails_with_nothing_written(self):
        self.write("section.md", section(3))
        run = self.run_ship("--changelog", os.path.join(self.wt, "section.md"), "--remove", "A third bug.",
                            "--in-progress", "Nothing.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("ship.py --remove: not found: A third bug.", run.stderr)
        self.assertIn("nothing was written", run.stderr)
        self.assertEqual(self.read("WORK.md"), WORK)
        self.assertEqual(self.read("CHANGELOG.md"), CHANGELOG)

    def test_a_whole_title_drops_only_its_item_when_a_longer_title_starts_the_same(self):
        longer = "3. **Another feature. On the tools page.** *(S · feature)* Stays.\n"
        self.write("WORK.md", WORK.replace("\n\n## Later", "\n" + longer + "\n## Later"))
        run = self.run_ship("--remove", "Another feature.")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.read("WORK.md"), WORK.replace("2. **Another feature.** *(S · feature)* Stays too.\n",
                                                            longer.replace("3. ", "2. ")))

    def test_a_bug_that_names_a_mockup_still_needs_its_side_by_side_picture(self):
        self.write("WORK.md", WORK.replace("*(S · bug)* One.", "*(S · bug)* Look: specs/panel-picker-accepted.png."))
        run = self.run_ship("--remove", "The first bug.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("this item names a mockup (specs/panel-picker-accepted.png)", run.stderr)
        self.assertIn("**The first bug.**", self.read("WORK.md"))


if __name__ == "__main__":
    unittest.main()
