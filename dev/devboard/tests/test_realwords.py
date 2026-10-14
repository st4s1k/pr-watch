"""A picture's words show no real names (pictures/realwords.py): a team's ticket key, a listed word, a login or name
from PR Watch's authors.json is found and named with its half; the built half's can be blurred, then the picture is
read again. Found 2026-10-13: redrawn tests/looks/ pictures kept a teammate's login and real data. The Swift tools are
made up here (wordskit.py); swifttool.py builds the real ones once, with a made-up swiftc.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_realwords.py'
"""
import os
import re
import shutil
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "pictures"))
import realwords  # noqa: E402
import swifttool  # noqa: E402
import wordskit  # noqa: E402

PAIRS = [("bsilva", "dora-ivy"), ("Bruno Silva", "Dora Ivy"), ("comet", "api"), ("jobs", "jobs")]


def matches(text, pairs=PAIRS):
    return [m.group(0) for m in re.finditer(realwords.pattern(pairs), text)]


class Pattern(unittest.TestCase):
    def test_a_teams_ticket_key_is_found_and_the_gallerys_own_keys_are_not(self):
        self.assertEqual(matches("[XYZ-4672] waits for QRS-023 · API-12, ABC-3, PAY-12, UTF-8, SHA-256, ADR-019"),
                         ["XYZ-4672", "QRS-023"])

    def test_a_real_word_is_found_in_any_case_and_only_whole(self):
        self.assertEqual(matches("by BSILVA · Bruno Silva · bruno silva · bsilvan · comets · comet #195"),
                         ["BSILVA", "Bruno Silva", "bruno silva", "comet"])

    def test_a_real_word_that_is_one_part_of_a_camelcase_name_is_found(self):     # found 2026-10-14
        pairs = [("billing", "ledger"), ("orders", "jobs")]
        self.assertEqual(matches("BillingGradingConfig.java · nxtBilling · borders", pairs),
                         ["Billing", "Billing"])
        self.assertEqual(matches("v2Billing · Billing2 · ORDERSService · Billings · nxtsettlement", pairs),
                         ["Billing", "Billing", "ORDERS"])

    def test_a_word_that_is_its_own_neutral_one_is_not_real(self):
        self.assertEqual(matches("jobs · api · dora-ivy · Dora Ivy"), [])

    def test_the_mockup_name_line_is_found_too(self):
        self.assertEqual(matches("Mockup · mock.png · 200 px wide", []), ["Mockup ·"])
        self.assertEqual(matches("Mockup • mock.png", []), ["Mockup •"])
        self.assertEqual(matches("Mockups · a Mockup", []), [])


class Check(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="realwords-")
        self.addCleanup(shutil.rmtree, self.dir)
        patched = mock.patch.dict(os.environ, wordskit.fake_tools(self.dir))
        patched.start()
        self.addCleanup(patched.stop)
        self.png = os.path.join(self.dir, "item.png")

    def test_each_word_is_named_once_with_its_half_from_the_top(self):
        wordskit.lines(self.dir, ("comet #195 by bsilva", 600, 90), ("XYZ-4672 waits", 100, 40),
                       ("XYZ-4672 waits", 100, 40), ("bsilva", 700, 40))   # a word read in two tiles
        self.assertEqual(realwords.check(self.png, PAIRS, edge=500),
                         [("XYZ-4672", realwords.BUILT), ("bsilva", realwords.MOCKUP), ("comet", realwords.MOCKUP)])

    def test_with_no_edge_the_mockup_name_line_says_where_its_half_starts(self):
        wordskit.lines(self.dir, ("Built · built.png", 48, 48), ("Mockup · mock.png · names made neutral", 612, 48),
                       ("Mockup · not the name line", 100, 300), ("XYZ-1", 100, 120), ("bsilva", 640, 120),
                       name_line=False)
        self.assertEqual(realwords.check(self.png, PAIRS),
                         [("XYZ-1", realwords.BUILT), ("bsilva", realwords.MOCKUP)])

    def test_a_picture_just_drawn_whose_mockup_name_line_does_not_read_was_not_read(self):
        wordskit.lines(self.dir, ("XYZ-1", 100, 120), name_line=False)
        with self.assertRaisesRegex(realwords.Failed, 'its name line "Mockup · …" did not read'):
            realwords.check(self.png, PAIRS, edge=480)

    def test_a_picture_with_no_mockup_name_line_is_one_part_read_whole(self):
        wordskit.lines(self.dir, ("XYZ-1", 100, 120), name_line=False)        # a shot from before the build
        self.assertEqual(realwords.check(self.png, PAIRS), [("XYZ-1", realwords.WHOLE)])

    def test_a_clean_picture_shows_nothing(self):
        wordskit.lines(self.dir, ("API-1 waits for dora-ivy · api #195", 100, 120))
        self.assertEqual(realwords.check(self.png, PAIRS), [])

    def test_blur_hides_the_built_halfs_words_cut_at_the_edge_and_reads_again(self):
        wordskit.lines(self.dir, ("XYZ-1", 100, 120), ("a comet", 420, 160), ("bsilva", 640, 120))
        self.assertEqual(realwords.check(self.png, PAIRS, edge=480, blur=True), [("bsilva", realwords.MOCKUP)])
        self.assertEqual(wordskit.logged(self.dir, "blurred"), [f"{self.png} 100,120,50,20 440,160,40,20"])
        self.assertEqual(len(wordskit.logged(self.dir, "read")), 2)

    def test_a_word_the_blur_cannot_hide_is_blurred_at_most_three_times_and_still_named(self):
        wordskit.lines(self.dir, ("XYZ-1", 100, 120))
        with mock.patch.dict(os.environ, {"FAKE_BLUR_KEEPS": "1"}):
            self.assertEqual(realwords.check(self.png, PAIRS, edge=480, blur=True), [("XYZ-1", realwords.BUILT)])
        self.assertEqual(len(wordskit.logged(self.dir, "blurred")), 3)
        self.assertEqual(len(wordskit.logged(self.dir, "read")), 4)

    def test_blur_with_nothing_in_the_built_half_reads_once(self):
        wordskit.lines(self.dir, ("bsilva", 640, 120))
        self.assertEqual(realwords.check(self.png, PAIRS, edge=480, blur=True), [("bsilva", realwords.MOCKUP)])
        self.assertEqual(wordskit.logged(self.dir, "blurred"), [])
        self.assertEqual(len(wordskit.logged(self.dir, "read")), 1)

    def test_a_reader_that_fails_says_why(self):
        with mock.patch.dict(os.environ, {"FAKE_READ_FAIL": "1"}):
            with self.assertRaisesRegex(realwords.Failed, "readwords: Vision is not there"):
                realwords.check(self.png, PAIRS)

    def test_the_refusal_names_the_picture_each_word_and_its_half(self):
        self.assertEqual(realwords.said([("XYZ-1", realwords.BUILT)], "tests/looks/a.png"),
                         "tests/looks/a.png still shows real words, and PR Watch's tracked files keep none:\n"
                         "  XYZ-1, in the built half")


SWIFTC = """#!/bin/bash
echo "$@" >> "$FAKE_SWIFTC_LOG"
[ -n "$FAKE_SWIFTC_FAIL" ] && { echo "error: cannot find Vision" >&2; exit 1; }
out=${@: -1}
printf '#!/bin/bash\\necho built "$@"\\n' > "$out" && chmod +x "$out"
"""


class Build(unittest.TestCase):
    """swifttool.py builds a Swift tool once into its cache, named by the source's hash, with a made-up swiftc."""
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="swifttool-")
        self.addCleanup(shutil.rmtree, self.dir)
        os.makedirs(os.path.join(self.dir, "bin"))
        with open(os.path.join(self.dir, "bin", "swiftc"), "w") as out:
            out.write(SWIFTC)
        os.chmod(os.path.join(self.dir, "bin", "swiftc"), 0o755)
        self.log = os.path.join(self.dir, "swiftc.log")
        env = {"PATH": os.path.join(self.dir, "bin") + ":" + os.environ["PATH"], "FAKE_SWIFTC_LOG": self.log}
        for patched in (mock.patch.dict(os.environ, env), mock.patch.object(swifttool, "HERE", self.dir),
                        mock.patch.object(swifttool, "CACHE", os.path.join(self.dir, "cache"))):
            patched.start()
            self.addCleanup(patched.stop)
        os.environ.pop("SWIFT_TOOLS", None)
        self.source("let a = 1\n")

    def source(self, code):
        with open(os.path.join(self.dir, "tool.swift"), "w") as out:
            out.write(code)

    def builds(self):
        with open(self.log) as source:
            return len(source.read().splitlines())

    def test_a_tool_is_built_once_and_again_when_its_source_changes(self):
        self.assertEqual(swifttool.run("tool", "a.png", given="XYZ"), "built a.png\n")
        self.assertEqual(swifttool.run("tool", "b.png"), "built b.png\n")
        self.assertEqual(self.builds(), 1)
        self.source("let a = 2\n")
        swifttool.run("tool", "c.png")
        self.assertEqual(self.builds(), 2)
        self.assertEqual(len([name for name in os.listdir(os.path.join(self.dir, "cache"))
                              if name.startswith("tool-")]), 2)

    def test_a_tool_that_does_not_build_says_why(self):
        with mock.patch.dict(os.environ, {"FAKE_SWIFTC_FAIL": "1"}):
            with self.assertRaisesRegex(swifttool.Failed, "tool.swift does not build: error: cannot find Vision"):
                swifttool.run("tool", "a.png")
        self.assertEqual(os.listdir(os.path.join(self.dir, "cache")), [])


if __name__ == "__main__":
    unittest.main()
