"""The text of CHANGELOG.md (notes.py): its sections, as What's new and the update dialog read them, and the release
cut (bin/release.sh). Plain functions. Seconds. That every bullet has its tag: tests/test_update.py ReleaseNotes."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import notes  # noqa: E402

HEADER = "# Changelog\n\nNewest first.\n\n"
OLD = ("## 2029-12-31 · 1a2b3c4 · Before releases\n- **Fixed** A change from before releases.\n\n"
       "## 2029-12-30 · The first change\n- **Added** The very first thing.\n")


class Sections(unittest.TestCase):

    def test_a_wrapped_bullet_is_one_line(self):
        entry = notes.sections(HEADER + "## v1.2.0 · 2030-01-03\n\n### A change\n"
                               "- **Added** A thing that wraps\n  over a second line\n  and a third.\n"
                               "- **Fixed** A short one.\n  - a nested bullet stays its own line\n")[0]
        self.assertEqual(entry["parts"][0]["lines"], ["- **Added** A thing that wraps over a second line and a third.",
                                                      "- **Fixed** A short one.",
                                                      "  - a nested bullet stays its own line"])

    def test_a_release_unreleased_and_a_section_from_before_releases(self):
        found = notes.sections(HEADER + "## Unreleased\n\n### Next\n- **Added** B.\n\n"
                               "## v1.0.0 · 2030-01-01\n\n### First\n- **Added** A.\n\n" + OLD)
        self.assertEqual([(entry["version"], entry["date"], entry["sha"], entry["title"]) for entry in found],
                         [(None, None, None, "Unreleased"), ("v1.0.0", "2030-01-01", None, "v1.0.0"),
                          (None, "2029-12-31", "1a2b3c4", "Before releases"),
                          (None, "2029-12-30", None, "The first change")])
        self.assertEqual((found[1]["parts"], found[2]["lines"]), ([{"title": "First", "lines": ["- **Added** A."]}],
                                                                  ["- **Fixed** A change from before releases."]))


class Cut(unittest.TestCase):

    def test_unreleased_becomes_the_release_and_says_its_notes(self):
        text, said = notes.cut(HEADER + "## Unreleased\n\n### Next\n- **Added** B.\n\n" + OLD, "v1.1.0", "2030-01-05")
        self.assertIn("## v1.1.0 · 2030-01-05\n\n### Next\n", text)
        self.assertEqual(said, "### Next\n- **Added** B.\n")

    def test_no_unreleased_or_an_empty_one_is_refused(self):
        for text, why in ((HEADER + OLD, "does not start with"), (HEADER + "## Unreleased\n\n" + OLD, "is empty")):
            with self.subTest(why=why), self.assertRaisesRegex(ValueError, why):
                notes.cut(text, "v1.1.0", "2030-01-05")


if __name__ == "__main__":
    unittest.main()
