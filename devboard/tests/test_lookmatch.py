"""A build that changes the look matches its accepted mockup before it commits (the maintainer, 2026-10-08: "I like
the mockup style it's cleaner, more modern"). runner/prompt.md names the step; ship.py --remove refuses an item that
names a mockup when the build has no side-by-side picture in tests/looks/ (runner/lookcheck.py), unless the item says
"Nothing visible yet"; and pictures/side-by-side.py puts the two pictures in one, each at its real size, shot by a fake
Chrome here. Everything runs in temp folders: a git folder stands for ../pr-watch-dev.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_lookmatch.py'
"""
import importlib.util
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SHIP = os.path.join(ROOT, "runner", "ship.py")
SIDE = os.path.join(ROOT, "pictures", "side-by-side.py")
PROMPT = os.path.join(ROOT, "runner", "prompt.md")
GIT = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")

LOOK = """1. **The My PRs header takes the mockup's look.** *(S · polish)* Copy
   `~/Workspace/pr-watch-tools/mockups/mineheader/mineheader.png`, A.
"""
ACCEPTED = """1. **The picker takes its look.** *(S · polish)* Look: specs/panel-picker-accepted.png.
"""
EVENTS = """1. **The log rows take their look.** *(S · polish)* Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
"""
HIDDEN = """1. **PR Watch keeps a log of what moved.** *(M · feature)* The first part of the pulse page (the maintainer,
   2026-10-08: "B, I want main's CI" to ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B). Read through one
   function the page will use. Nothing
   visible yet. Tests: each kind is written once per move.
"""
SHOWN = HIDDEN.replace("Nothing\n   visible yet. ", "")
OTHER = HIDDEN.replace("Nothing\n   visible yet. ", "Nothing visible changes beyond the header. ")
PLAIN = """1. **A fix with no look.** *(S · bug)* The count is off by one.
"""
NEXT = """2. **The next item.** *(S · bug)* Stays.
"""


def work(first):
    return f"# Work\n\n## Queue (in order)\n\n{first}{NEXT}\n## Later (parked, not in the queue)\n\n- later\n"


def png(width, height, dpi=None):
    """A real PNG of that size, black; at that dpi when given (a pHYs chunk, as sips writes it)."""
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    per_metre = round(dpi / 0.0254) if dpi else 0
    rows = b"".join(b"\0" + b"\0\0\0" * width for _ in range(height))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + (chunk(b"pHYs", struct.pack(">IIB", per_metre, per_metre, 1)) if dpi else b"")
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


class Folder(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="lookmatch-")
        self.addCleanup(shutil.rmtree, self.dir)

    def write(self, name, data):
        path = os.path.join(self.dir, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb" if isinstance(data, bytes) else "w") as out:
            out.write(data)
        return path

    def read(self, name):
        with open(os.path.join(self.dir, name)) as source:
            return source.read()


class ThePrompt(unittest.TestCase):
    def test_the_build_prompt_names_the_side_by_side_step_and_the_review_gets_the_pictures(self):
        with open(PROMPT) as source:
            text = " ".join(source.read().split())
        for words in ("copy that mockup's CSS values as they are, from its extra.css",
                      "Use a theme token only where the token has the same value",
                      "shoot the built part at the mockup's width",
                      "pictures/side-by-side.py <built.png> <mockup.png> --out ../pr-watch-dev/tests/looks/<item>.png",
                      "An accepted picture's CSS is in the mockups/ folder it was shot from",
                      "fix every difference", "ship.py refuses the item without one",
                      'An item that says "Nothing visible yet" has no part to shoot: it needs no picture',
                      "the built shot, the mockup's picture and the side-by-side picture",
                      "any difference it can see fails the review"):
            self.assertIn(words.lower(), text.lower())


class Built(Folder):
    """A git folder that stands for ../pr-watch-dev: WORK.md with this first item, committed; ship.py run on it."""
    def git(self, *args):
        return subprocess.run(["git", "-C", self.dir, *args], env=GIT, capture_output=True, text=True, check=True)

    def start(self, first):
        self.git("init", "-q")
        self.write("WORK.md", work(first))
        self.git("add", "-A")
        self.git("commit", "-qm", "base")

    def ship(self, title, *more):
        return subprocess.run([sys.executable, SHIP, self.dir, "--remove", title, *more], capture_output=True, text=True)


class ShipLook(Built):
    def test_a_look_item_without_its_side_by_side_picture_is_refused_and_nothing_is_written(self):
        self.start(LOOK)
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("this item names a mockup (mockups/mineheader)", run.stderr)
        self.assertIn(f"side-by-side.py <built.png> <mockup.png> --out {self.dir}/tests/looks/<item>.png", run.stderr)
        self.assertEqual(self.read("WORK.md"), work(LOOK))

    def test_a_new_side_by_side_picture_lets_it_ship(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", png(4, 2))
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertNotIn("My PRs header", self.read("WORK.md"))
        self.assertIn("1. **The next item.**", self.read("WORK.md"))

    def test_an_accepted_picture_counts_as_a_mockup(self):
        self.start(ACCEPTED)
        run = self.ship("The picker takes its look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("(specs/panel-picker-accepted.png)", run.stderr)

    def test_an_accepted_picture_with_more_after_its_name_counts_too(self):
        self.start(EVENTS)
        run = self.ship("The log rows take their look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("(~/Workspace/pr-watch-tools/specs/logs-accepted-events.png)", run.stderr)

    def test_an_item_with_no_mockup_needs_no_picture(self):
        self.start(PLAIN)
        run = self.ship("A fix with no look.")
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_an_item_that_says_nothing_is_visible_ships_with_no_picture(self):
        self.start(HIDDEN)
        run = self.ship("PR Watch keeps a log of what moved.")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertNotIn("keeps a log", self.read("WORK.md"))

    def test_the_same_item_that_shows_a_part_is_still_refused(self):
        self.assertNotIn("visible", SHOWN)
        self.start(SHOWN)
        run = self.ship("PR Watch keeps a log of what moved.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("this item names a mockup (mockups/pulse)", run.stderr)
        self.assertEqual(self.read("WORK.md"), work(SHOWN))

    def test_nothing_visible_changing_but_one_part_is_still_refused(self):
        self.start(OTHER)
        self.assertEqual(self.ship("PR Watch keeps a log of what moved.").returncode, 1)

    def test_a_file_that_is_not_a_png_does_not_count(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", "not a picture")
        self.write("docs/using/my-prs/my-prs.png", png(4, 2))
        self.assertEqual(self.ship("The My PRs header takes the mockup's look.").returncode, 1)

    def test_a_staged_picture_counts_and_one_the_item_before_committed_does_not(self):
        self.start(LOOK)
        self.write("tests/looks/rules.png", png(4, 2))            # the item before, built on while it is tested
        self.git("add", "-A")
        self.git("commit", "-qm", "the item before")
        self.assertEqual(self.ship("The My PRs header takes the mockup's look.").returncode, 1)
        self.write("tests/looks/mineheader.png", png(4, 2))
        self.git("add", "-A")
        self.assertEqual(self.ship("The My PRs header takes the mockup's look.").returncode, 0)

    def test_the_missing_picture_and_a_bad_changelog_are_named_together(self):
        self.start(LOOK)
        self.write("CHANGELOG.md", "# Changelog\n\nThe intro.\n\n## v1.0.0\n\n### Old\n\n- **Fixed** Old.\n")
        self.write("section.md", "### The header\n\nA plain paragraph.\n")
        run = self.ship("The My PRs header takes the mockup's look.", "--changelog", os.path.join(self.dir, "section.md"))
        self.assertEqual(run.returncode, 1)
        self.assertIn("this item names a mockup", run.stderr)
        self.assertIn("These lines break it:\n  A plain paragraph.", run.stderr)
        self.assertNotIn("Unreleased", self.read("CHANGELOG.md"))
        self.assertEqual(self.read("WORK.md"), work(LOOK))


FAKE_CHROME = """#!/bin/bash
for arg in "$@"; do
  case "$arg" in
    --window-size=*) echo "${arg#--window-size=}" > "$FAKE_DIR/size" ;;
    --screenshot=*) shot=${arg#--screenshot=} ;;
    file://*) cp "${arg#file://}" "$FAKE_DIR/page.html" ;;
  esac
done
cp "$FAKE_DIR/shot.png" "$shot"
"""


class SideBySide(Folder):
    def side(self, built, mockup, *more):
        chrome = self.write("chrome", FAKE_CHROME)
        os.chmod(chrome, 0o755)
        self.write("shot.png", png(8, 4))
        env = dict(os.environ, CHROME=chrome, FAKE_DIR=self.dir)
        return subprocess.run([sys.executable, SIDE, os.path.join(self.dir, built), os.path.join(self.dir, mockup),
                               "--out", os.path.join(self.dir, "repo", "tests", "looks", "item.png"), *more],
                              env=env, capture_output=True, text=True)

    def test_both_pictures_go_side_by_side_at_their_real_size_each_named(self):
        self.write("built.png", png(200, 100))                    # shoot.py: 1x, no dpi
        self.write("mock.png", png(400, 160, dpi=144))            # mock.py: 2x at 144 dpi
        run = self.side("built.png", "mock.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertLess(page.index("Built · built.png · 200 px wide"), page.index("Mockup · mock.png · 200 px wide"))
        self.assertIn('style="width:200px;height:100px"', page)
        self.assertIn('style="width:200px;height:80px"', page)
        self.assertEqual(self.read("size").strip(), "576,176")    # names of 31 letters: 24 + 248 + 32 + 248 + 24; 24 + 28 + 100 + 24
        self.assertEqual(os.listdir(os.path.join(self.dir, "repo", "tests", "looks")), ["item.png"])

    def test_a_part_narrower_than_its_name_keeps_its_name_on_one_line_and_stays_in_the_picture(self):
        self.write("built.png", png(40, 20))
        self.write("mock.png", png(40, 20))
        self.assertEqual(self.side("built.png", "mock.png").returncode, 0)
        page = self.read("page.html")
        self.assertIn("figcaption { white-space: nowrap; }", page)
        self.assertIn('<figure style="width:240px"><figcaption>Built · built.png · 40 px wide', page)
        self.assertEqual(self.read("size").strip(), "560,96")     # names of 30 letters: 24 + 240 + 32 + 240 + 24; 24 + 28 + 20 + 24

    def test_a_2x_shot_with_no_dpi_takes_its_scale_from_the_option(self):
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160))                     # an older mockup: 2x, no dpi
        self.assertEqual(self.side("built.png", "mock.png", "--mockup-scale", "2").returncode, 0)
        self.assertIn("Mockup · mock.png · 200 px wide", self.read("page.html"))

    def test_a_file_that_is_not_a_png_is_named_and_nothing_is_written(self):
        self.write("built.png", "text")
        self.write("mock.png", png(4, 2))
        run = self.side("built.png", "mock.png")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("built.png: not a PNG", run.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dir, "repo")))

    def test_the_scale_comes_from_the_dpi(self):
        spec = importlib.util.spec_from_file_location("side_by_side", SIDE)
        side = importlib.util.module_from_spec(spec)
        sys.path.insert(0, os.path.dirname(SIDE))
        self.addCleanup(sys.path.remove, os.path.dirname(SIDE))
        spec.loader.exec_module(side)
        for dpi, expected in ((None, (60, 30)), (72, (60, 30)), (144, (30, 15)), (216, (20, 10))):
            with self.subTest(dpi=dpi):
                self.assertEqual(side.size(self.write("p.png", png(60, 30, dpi=dpi))), expected)


if __name__ == "__main__":
    unittest.main()
