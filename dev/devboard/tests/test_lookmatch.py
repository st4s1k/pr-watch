"""A build that changes the look matches its accepted mockup before it commits (the maintainer, 2026-10-08: "I like
the mockup style it's cleaner, more modern"). runner/prompt.md names the step; ship.py --remove refuses an item that
names a mockup when the build has no side-by-side picture in tests/looks/ (runner/lookcheck.py), unless the item says
"Nothing visible yet"; and pictures/side-by-side.py puts the two pictures in one, each at its real size, shot by a fake
Chrome here. Both refuse a picture that shows a real word, naming it and its half; its words come from a made-up reader
(wordskit.py). Everything runs in temp folders: a git folder stands for ../pr-watch-work/dev.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_lookmatch.py'
"""
import importlib.util
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import json
import unittest
import zlib

import wordskit

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
SHIP = os.path.join(ROOT, "runner", "ship.py")
SIDE = os.path.join(ROOT, "pictures", "side-by-side.py")
PROMPT = os.path.join(ROOT, "runner", "prompt.md")
GIT = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")

LOOK = """1. **The My PRs header takes the mockup's look.** *(S · polish)* Copy
   `dev/mockups/mineheader/mineheader.png`, A.
"""
ACCEPTED = """1. **The picker takes its look.** *(S · polish)* Look: specs/panel-picker-accepted.png.
"""
EVENTS = """1. **The log rows take their look.** *(S · polish)* Look: `dev/specs/logs-accepted-events.png`.
"""
HIDDEN = """1. **PR Watch keeps a log of what moved.** *(M · feature)* The first part of the pulse page (the maintainer,
   2026-10-08: "B, I want main's CI" to dev/mockups/pulse/pulse.png panel B). Read through one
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
                      "pictures/side-by-side.py <built.png> <mockup.png> --out ../pr-watch-work/dev/tests/looks/<item>.png",
                      "An accepted picture's CSS is in the mockups/ folder it was shot from",
                      "fix every difference", "ship.py refuses the item without one",
                      'An item that says "Nothing visible yet" has no part to shoot: it needs no picture',
                      "the built shot, the mockup's picture and the side-by-side picture",
                      "any difference it can see fails the review",
                      "Give it the whole accepted picture, not a crop",
                      "with neutral names, since tracked files keep no",
                      "--redraw <its built width> --out <that picture>",
                      "It refuses a picture that still shows a real word, naming the word and its half",
                      "or `--blur-built` blurs the built half's"):
            self.assertIn(words.lower(), text.lower())


class Built(Folder):
    """A git folder that stands for ../pr-watch-work/dev: WORK.md with this first item, committed; ship.py run on it,
    its real words from a config and a word list in another temp folder, with the made-up reader's."""
    def setUp(self):
        super().setUp()
        self.fakes = tempfile.mkdtemp(prefix="lookmatch-words-")
        self.addCleanup(shutil.rmtree, self.fakes)
        os.makedirs(os.path.join(self.fakes, "state"))
        with open(os.path.join(self.fakes, "state", "authors.json"), "w") as out:
            json.dump({"names": {"github.corp.com/bsilva": {"name": "Bruno Silva"}}}, out)
        with open(os.path.join(self.fakes, "config.json"), "w") as out:
            json.dump({"me": "jdoe", "state_dir": os.path.join(self.fakes, "state")}, out)
        with open(os.path.join(self.fakes, "words.txt"), "w") as out:
            out.write("Lindqvist = Lane\n")
        wordskit.lines(self.fakes)                                  # a clean picture: only its name lines
        self.env = dict(os.environ, NEUTRAL_CONFIG=os.path.join(self.fakes, "config.json"),
                        NEUTRAL_WORDS=os.path.join(self.fakes, "words.txt"), **wordskit.fake_tools(self.fakes))

    def git(self, *args):
        return subprocess.run(["git", "-C", self.dir, *args], env=GIT, capture_output=True, text=True, check=True)

    def start(self, first):
        self.git("init", "-q")
        self.write("WORK.md", work(first))
        self.git("add", "-A")
        self.git("commit", "-qm", "base")

    def ship(self, title, *more, **env):
        return subprocess.run([sys.executable, SHIP, self.dir, "--remove", title, *more], capture_output=True, text=True,
                              env=dict(self.env, **env))


class ShipLook(Built):
    def test_a_look_item_without_its_side_by_side_picture_is_refused_and_nothing_is_written(self):
        self.start(LOOK)
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("this item names a mockup (mockups/mineheader)", run.stderr)
        self.assertIn(f"side-by-side.py <built.png> <mockup.png> --out {self.dir}/tests/looks/<item>.png", run.stderr)
        self.assertIn("it draws the mockup again from its page with neutral names", run.stderr)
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
        self.assertIn("(dev/specs/logs-accepted-events.png)", run.stderr)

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

    def test_a_picture_that_shows_a_real_word_is_refused_naming_it_and_its_half(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", png(4, 2))
        wordskit.lines(self.fakes, ("Built · built.png", 48, 48), ("XYZ-4672 by bsilva", 100, 120),
                       ("Lindqvist, Bruno Silva", 700, 120))
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("ship.py: tests/looks/mineheader.png still shows real words, and PR Watch's tracked files keep "
                      "none:\n  XYZ-4672, in the built half\n  bsilva, in the built half\n  Lindqvist, in the mockup half"
                      "\n  Bruno Silva, in the mockup half", run.stderr)
        self.assertIn("--blur-built blurs the built half's words", run.stderr)
        self.assertEqual(self.read("WORK.md"), work(LOOK))

    def test_a_clean_picture_ships(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", png(4, 2))
        wordskit.lines(self.fakes, ("API-4672 by dora-ivy", 100, 120))
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(wordskit.logged(self.fakes, "read"), [os.path.join(self.dir, "tests/looks/mineheader.png")])

    def test_only_the_builds_own_pictures_are_read(self):
        self.start(PLAIN)
        self.write("tests/looks/rules.png", png(4, 2))            # in git before the build
        self.git("add", "-A")
        self.git("commit", "-qm", "the item before")
        wordskit.lines(self.fakes, ("XYZ-1", 100, 120))
        self.assertEqual(self.ship("A fix with no look.").returncode, 0)
        self.assertEqual(wordskit.logged(self.fakes, "read"), [])

    def test_a_picture_whose_words_cannot_be_read_is_refused(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", png(4, 2))
        run = self.ship("The My PRs header takes the mockup's look.", FAKE_READ_FAIL="1")
        self.assertEqual(run.returncode, 1)
        self.assertIn("the words of tests/looks/mineheader.png could not be read, so real names cannot be ruled out: "
                      "readwords: Vision is not there", run.stderr)
        self.assertEqual(self.read("WORK.md"), work(LOOK))

    def test_a_shot_from_before_the_build_is_read_whole(self):
        self.start(LOOK)
        self.write("tests/looks/mineheader.png", png(4, 2))
        self.write("tests/looks/mineheader-before.png", png(4, 2))
        wordskit.lines(self.fakes, ("waits for XYZ-1", 100, 120), name_line=False)
        run = self.ship("The My PRs header takes the mockup's look.")
        self.assertEqual(run.returncode, 1)
        self.assertIn("tests/looks/mineheader-before.png still shows real words, and PR Watch's tracked files keep "
                      "none:\n  XYZ-1, in the picture", run.stderr)
        wordskit.lines(self.fakes, ("waits for API-1", 100, 120), name_line=False)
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


FAKE_CHROME = """#!/usr/bin/python3
import os, shutil, struct, sys, zlib
arg = {a.split("=", 1)[0]: a.split("=", 1)[-1] for a in sys.argv[1:]}
here, page = os.environ["FAKE_DIR"], next(a[7:] for a in sys.argv[1:] if a.startswith("file://"))
if os.environ.get("FAKE_FAIL") == os.path.basename(page):
    sys.exit(1)                                    # Chrome stops with nothing written
width, height = (2 * int(n) for n in arg["--window-size"].split(","))   # a 2x shot of the window, black
os.makedirs(os.path.join(here, "pages"), exist_ok=True)
for copy in ("page.html", os.path.join("pages", os.path.basename(page))):
    shutil.copy(page, os.path.join(here, copy))
with open(os.path.join(here, "size"), "w") as out:
    out.write(arg["--window-size"])
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
rows = (b"\\0" + b"\\0\\0\\0" * width) * height
with open(arg["--screenshot"], "wb") as out:
    out.write(b"\\x89PNG\\r\\n\\x1a\\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
              + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
"""
PAGE = """<html><head><style>.comet { color: red }</style></head><body><b class="comet">comet</b> #195 ·
[XYZ-4672] waits for XYZ-3937-comet · Bruno: why? · by jdoe · API-12 <img src="today.png"></body></html>"""


class SideBySide(Folder):
    def setUp(self):
        super().setUp()
        wordskit.lines(self.dir)                                    # a clean picture: only its name lines

    def side(self, built, mockup, *more, fail="", **more_env):
        chrome = self.write("chrome", FAKE_CHROME)
        os.chmod(chrome, 0o755)
        config = self.write("config.json", json.dumps({"me": "jdoe", "state_dir": os.path.join(self.dir, "state"),
                                                       "repos": [{"repo": "Corp/svc-comet", "name": "comet"}]}))
        words = self.write("words.txt", "Bruno = Lena\n")             # this Mac's real words (neutral-words.local.txt)
        env = dict(os.environ, CHROME=chrome, FAKE_DIR=self.dir, FAKE_FAIL=fail, NEUTRAL_WORDS=words,
                   **wordskit.fake_tools(self.dir), **more_env)
        out = os.path.join(self.dir, "repo", "tests", "looks", "item.png")
        return subprocess.run([sys.executable, SIDE, os.path.join(self.dir, built), os.path.join(self.dir, mockup),
                               "--out", out, "--config", config, *more], env=env, capture_output=True, text=True)

    def looks(self):
        return os.listdir(os.path.join(self.dir, "repo", "tests", "looks"))

    def test_both_pictures_go_side_by_side_at_their_real_size_each_named(self):
        self.write("built.png", png(200, 100))                    # shoot.py: 1x, no dpi
        self.write("mock.png", png(400, 160, dpi=144))            # mock.py: 2x at 144 dpi
        run = self.side("built.png", "mock.png", "--as-drawn")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertLess(page.index("Built · built.png · 200 px wide"), page.index("Mockup · mock.png · 200 px wide"))
        self.assertIn('style="width:200px;height:100px"', page)
        self.assertIn('style="width:200px;height:80px"', page)
        self.assertEqual(self.read("size").strip(), "576,176")    # names of 31 letters: 24 + 248 + 32 + 248 + 24; 24 + 28 + 100 + 24
        self.assertEqual(self.looks(), ["item.png"])

    def test_a_part_narrower_than_its_name_keeps_its_name_on_one_line_and_stays_in_the_picture(self):
        self.write("built.png", png(40, 20))
        self.write("mock.png", png(40, 20))
        self.assertEqual(self.side("built.png", "mock.png", "--as-drawn").returncode, 0)
        page = self.read("page.html")
        self.assertIn("figcaption { white-space: nowrap; }", page)
        self.assertIn('<figure style="width:240px"><figcaption>Built · built.png · 40 px wide', page)
        self.assertEqual(self.read("size").strip(), "560,96")     # names of 30 letters: 24 + 240 + 32 + 240 + 24; 24 + 28 + 20 + 24

    def test_a_2x_shot_with_no_dpi_takes_its_scale_from_the_option(self):
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160))                     # an older mockup: 2x, no dpi
        self.assertEqual(self.side("built.png", "mock.png", "--mockup-scale", "2", "--as-drawn").returncode, 0)
        self.assertIn("Mockup · mock.png · 200 px wide", self.read("page.html"))

    def test_a_file_that_is_not_a_png_is_named_and_nothing_is_written(self):
        self.write("built.png", "text")
        self.write("mock.png", png(4, 2))
        run = self.side("built.png", "mock.png")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("built.png: not a PNG", run.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dir, "repo")))

    def test_a_mockup_with_no_page_beside_it_is_refused_and_nothing_is_written(self):
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160, dpi=144))
        run = self.side("built.png", "mock.png")
        self.assertEqual(run.returncode, 1)
        self.assertIn("mock.png has no page beside it (mock.html), so its names cannot be made neutral", run.stderr)
        for words in ("--mockup-page", "--as-drawn"):
            self.assertIn(words, run.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dir, "repo")))

    def test_the_mockup_is_drawn_again_from_its_page_with_neutral_names(self):
        self.write("built.png", png(200, 100))
        self.write("mocks/mock.png", png(400, 160, dpi=144))
        self.write("mocks/mock.html", PAGE)
        run = self.side("built.png", "mocks/mock.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        copy = self.read("pages/.item.png.mockup.png.html")
        for words in ('<b class="comet">api</b> #195', "[API-4672] waits for API-3937-api", "Lena: why? · by you",
                      "API-12", ".comet { color: red }", "filter: blur(5px)",
                      f'<head><base href="file://{os.path.join(self.dir, "mocks")}/">'):
            self.assertIn(words, copy)
        for real in ("XYZ", "Bruno", "jdoe", ">comet<"):
            self.assertNotIn(real, copy)
        self.assertIn("Mockup · mock.png · 200 px wide · names made neutral", self.read("page.html"))
        self.assertIn('style="width:200px;height:80px"', self.read("page.html"))   # the copy, at the mockup's size
        self.assertEqual(self.looks(), ["item.png"])

    def test_a_page_given_elsewhere_is_used_and_a_missing_one_is_refused(self):
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mockups/rival/rival.html", PAGE)
        run = self.side("built.png", "mock.png", "--mockup-page", os.path.join(self.dir, "mockups/rival/rival.html"))
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("[API-4672]", self.read("pages/.item.png.mockup.png.html"))
        run = self.side("built.png", "mock.png", "--mockup-page", os.path.join(self.dir, "none.html"))
        self.assertEqual(run.returncode, 1)
        self.assertIn("--mockup-page", run.stderr)

    def test_a_clip_shows_a_part_of_the_mockup_and_one_outside_it_is_refused(self):
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)
        run = self.side("built.png", "mock.png", "--mockup-clip", "20,10,150,60")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertIn("Mockup · mock.png · 150 px wide", page)
        self.assertIn('<div style="width:150px;height:60px;overflow:hidden"><img src=', page)
        self.assertIn('style="width:200px;height:80px;margin:-10px 0 0 -20px">', page)
        for clip in ("100,10,150,60", "0,0,10", "a,b,c,d"):
            with self.subTest(clip=clip):
                self.assertEqual(self.side("built.png", "mock.png", "--mockup-clip", clip).returncode, 1)

    def test_a_redraw_keeps_the_built_half_of_the_earlier_picture_in_its_place(self):
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)
        self.write("repo/tests/looks/item.png", png(1200, 400, dpi=144))    # an earlier picture: 600 x 200 px
        run = self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "300")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertNotIn("Built ·", page)                          # its name line is in the kept half
        self.assertIn('<figure style="width:300px"><div style="width:300px;height:152px;overflow:hidden">', page)
        self.assertIn('style="width:600px;height:200px;margin:-24px 0 0 -24px">', page)
        self.assertIn("names made neutral", page)
        self.assertEqual(self.read("size").strip(), "796,200")    # 24 + 300 + 32 + 416 (52 letters) + 24; 24 + 152 + 24
        self.assertEqual(self.looks(), ["item.png"])
        self.assertEqual(self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "800").returncode, 1)

    def test_a_redraw_keeps_the_built_name_line_whole_when_it_is_wider_than_the_shot(self):
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)
        self.write("repo/tests/looks/item.png", png(1200, 400, dpi=144))
        run = self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "100",
                        "--built-name", "statuspill-menu-built.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertIn('<figure style="width:376px"><div style="width:376px;height:152px', page)   # its name: 47 letters

    def test_a_failed_shot_keeps_the_earlier_picture_and_leaves_no_files(self):
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)
        before = png(1200, 400, dpi=144)
        self.write("repo/tests/looks/item.png", before)
        for fail in (".item.png.html", ".item.png.mockup.png.html"):    # the picture's shot, the mockup's copy
            with self.subTest(fail=fail):
                run = self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "300", fail=fail)
                self.assertEqual(run.returncode, 1)
                self.assertIn("no screenshot written", run.stderr)
                with open(os.path.join(self.dir, "repo", "tests", "looks", "item.png"), "rb") as kept:
                    self.assertEqual(kept.read(), before)
                self.assertEqual(self.looks(), ["item.png"])

    def pair(self):
        """A built shot and a mockup with its page: the picture is 744 CSS px wide, its halves meet at 576 device px."""
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)

    def test_a_built_half_with_a_teams_key_is_refused_naming_it_and_its_half(self):
        self.pair()
        wordskit.lines(self.dir, ("Built · built.png", 48, 48), ("waits for XYZ-1", 100, 160),
                       ("API-1 by dora-ivy", 640, 160))
        run = self.side("built.png", "mock.png")
        self.assertEqual(run.returncode, 1)
        self.assertIn("The picture still shows real words, and PR Watch's tracked files keep none:\n"
                      "  XYZ-1, in the built half\nA word in the built half", run.stderr)
        self.assertIn("--blur-built blurs it", run.stderr)
        self.assertEqual(self.looks(), [])
        self.assertEqual(wordskit.logged(self.dir, "read"), [os.path.join(self.dir, "repo/tests/looks/.item.png.png")])

    def test_blur_built_blurs_the_built_halfs_words_so_they_no_longer_read(self):
        self.pair()
        wordskit.lines(self.dir, ("waits for XYZ-1", 100, 160), ("API-1 by dora-ivy", 640, 160))
        run = self.side("built.png", "mock.png", "--blur-built")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(wordskit.logged(self.dir, "blurred"),
                         [os.path.join(self.dir, "repo/tests/looks/.item.png.png") + " 200,160,50,20"])
        self.assertEqual(len(wordskit.logged(self.dir, "read")), 2)          # read again after the blur
        self.assertEqual(self.looks(), ["item.png"])

    def test_a_real_word_in_the_mockup_half_is_refused_and_never_blurred(self):
        self.pair()
        wordskit.lines(self.dir, ("Bruno: why?", 640, 160))
        run = self.side("built.png", "mock.png", "--blur-built")
        self.assertEqual(run.returncode, 1)
        self.assertIn("  Bruno, in the mockup half", run.stderr)
        self.assertIn("put it in pictures/neutral-words.local.txt", run.stderr)
        self.assertEqual(wordskit.logged(self.dir, "blurred"), [])
        self.assertEqual(self.looks(), [])

    def test_a_clean_pair_passes(self):
        self.pair()
        wordskit.lines(self.dir, ("Built · built.png", 48, 48), ("API-1 waits for dora-ivy · api", 100, 160),
                       ("API-1 waits for dora-ivy · api", 640, 160))
        run = self.side("built.png", "mock.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.looks(), ["item.png"])

    def test_a_picture_whose_words_cannot_be_read_is_refused(self):
        self.pair()
        run = self.side("built.png", "mock.png", FAKE_READ_FAIL="1")
        self.assertEqual(run.returncode, 1)
        self.assertIn("the picture's words could not be read, so real names cannot be ruled out", run.stderr)
        self.assertEqual(self.looks(), [])

    def test_the_name_lines_show_the_files_with_neutral_names(self):
        self.write("Bruno-card.png", png(200, 100))
        self.write("XYZ-12-mock.png", png(400, 160, dpi=144))
        self.write("XYZ-12-mock.html", PAGE)
        run = self.side("Bruno-card.png", "XYZ-12-mock.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        page = self.read("page.html")
        self.assertIn("Built · Lena-card.png · 200 px wide", page)
        self.assertIn("Mockup · API-12-mock.png · 200 px wide", page)
        self.assertNotIn("Bruno", page)

    def test_a_redraw_whose_kept_built_half_shows_a_real_word_is_refused_or_blurred_at_its_width(self):
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE)
        before = png(1200, 400, dpi=144)
        self.write("repo/tests/looks/item.png", before)              # its halves meet at 680 device px
        wordskit.lines(self.dir, ("XYZ-123456", 600, 160))
        run = self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "300")
        self.assertEqual(run.returncode, 1)
        self.assertIn("  XYZ-123456, in the built half", run.stderr)
        with open(os.path.join(self.dir, "repo", "tests", "looks", "item.png"), "rb") as kept:
            self.assertEqual(kept.read(), before)
        run = self.side("repo/tests/looks/item.png", "mock.png", "--redraw", "300", "--blur-built")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(wordskit.logged(self.dir, "blurred"),
                         [os.path.join(self.dir, "repo/tests/looks/.item.png.png") + " 600,160,80,20"])

    def test_a_mockup_with_a_login_from_authors_json_comes_out_with_a_gallery_login(self):
        self.write("state/authors.json", json.dumps({"names": {"github.corp.com/kwong": {"name": "Kim Wong"}}}))
        self.write("built.png", png(200, 100))
        self.write("mock.png", png(400, 160, dpi=144))
        self.write("mock.html", PAGE.replace("</body>", "opened by kwong (Kim Wong)</body>"))
        run = self.side("built.png", "mock.png")
        self.assertEqual(run.returncode, 0, run.stderr)
        copy = self.read("pages/.item.png.mockup.png.html")
        self.assertIn("opened by dora-ivy (Dora Ivy)", copy)
        for real in ("kwong", "Kim Wong"):
            self.assertNotIn(real, copy)

    def test_the_scale_comes_from_the_dpi(self):
        spec = importlib.util.spec_from_file_location("side_by_side", SIDE)
        side = importlib.util.module_from_spec(spec)
        sys.path.insert(0, os.path.dirname(SIDE))
        self.addCleanup(sys.path.remove, os.path.dirname(SIDE))
        spec.loader.exec_module(side)
        for dpi, expected in ((None, (60, 30)), (72, (60, 30)), (144, (30, 15)), (216, (20, 10))):
            with self.subTest(dpi=dpi):
                self.assertEqual(side.size(self.write("p.png", png(60, 30, dpi=dpi))), expected)

    def test_set_dpi_writes_144_dpi_once(self):
        """chrome.shoot() sets the dpi itself (sips is on the Mac only): one pHYs chunk, 144 dpi, the rest kept."""
        pictures = os.path.join(ROOT, "pictures")
        sys.path.insert(0, pictures)
        self.addCleanup(sys.path.remove, pictures)
        import chrome
        spec = importlib.util.spec_from_file_location("side_by_side", SIDE)
        side = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(side)
        path = self.write("p.png", png(4, 2, dpi=72))
        chrome.set_dpi(path)
        with open(path, "rb") as f:
            data = f.read()
        self.assertEqual(data.count(b"pHYs"), 1)
        self.assertEqual(data.index(b"pHYs"), 8 + 25 + 4)               # right after the signature and IHDR
        self.assertEqual(side.size(path), (2, 1))
        self.assertEqual(data.count(b"IDAT"), 1)
        self.assertTrue(data.endswith(png(4, 2)[-12:]))                  # IEND kept


if __name__ == "__main__":
    unittest.main()
