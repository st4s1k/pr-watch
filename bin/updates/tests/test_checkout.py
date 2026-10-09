"""A git checkout's releases (checkout.py): the version of a commit, its release tags, the release sections an update
brings, the upstream branch, the release cut, and the checkout's own changes. A temporary git repo stands in for
this copy (checkout.REPO_DIR); no remote is reached. Seconds."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import checkout  # noqa: E402

HEADER = "# Changelog\n\nNewest first.\n\n"


class Checkout(unittest.TestCase):
    """A repo with v1.0.0, v1.1.0 (with skills/a) and one commit after it, its changelog's Unreleased says Next."""

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.mkdtemp()
        cls.addClassCleanup(shutil.rmtree, cls.folder, True)
        cls.git("init", "-q", "-b", "main")
        cls.commit({"CHANGELOG.md": HEADER + "## v1.0.0 · 2030-01-01\n\n### First\n- **Added** One.\n"}, "v1.0.0")
        cls.git("tag", "v1.0.0")
        cls.commit({"CHANGELOG.md": HEADER + "## v1.1.0 · 2030-01-02\n\n### Second\n- **Added** Two.\n\n"
                    "## v1.0.0 · 2030-01-01\n\n### First\n- **Added** One.\n", "skills/a/SKILL.md": "a\n",
                    "app/x.swift": "x\n"}, "v1.1.0")
        cls.git("tag", "v1.1.0")
        cls.git("tag", "v1.2")                             # no release: not vX.Y.Z
        cls.commit({"CHANGELOG.md": HEADER + "## Unreleased\n\n### Next\n- **Added** Three.\n\n"
                    "## v1.1.0 · 2030-01-02\n\n### Second\n- **Added** Two.\n\n"
                    "## v1.0.0 · 2030-01-01\n\n### First\n- **Added** One.\n"}, "next")
        cls.git("remote", "add", "origin", "/nowhere/pr-watch.git")

    @classmethod
    def git(cls, *args):
        return subprocess.run(["git", "-C", cls.folder, "-c", "user.name=Test", "-c", "user.email=test@example.com",
                               "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", "-c", "core.hooksPath=/dev/null",
                               *args], capture_output=True, text=True, check=True).stdout.strip()

    @classmethod
    def commit(cls, files, message):
        for name, text in files.items():
            os.makedirs(os.path.dirname(os.path.join(cls.folder, name)), exist_ok=True)
            with open(os.path.join(cls.folder, name), "w") as out:
                out.write(text)
        cls.git("add", "-A")
        cls.git("commit", "-q", "-m", message)

    def setUp(self):
        patch = mock.patch.object(checkout, "REPO_DIR", self.folder)
        patch.start()
        self.addCleanup(patch.stop)

    def test_the_version_of_a_commit_and_its_release_tags(self):
        self.assertEqual(checkout.releases(), ["v1.1.0", "v1.0.0"], "newest first; v1.2 is no release")
        self.assertEqual(checkout.version("HEAD"), ("v1.1.0+1", "v1.1.0"))
        self.assertEqual(checkout.version("v1.0.0"), ("v1.0.0", "v1.0.0"))
        self.assertEqual(checkout.releases("v1.0.0"), ["v1.0.0"], "in that commit's history")
        self.assertEqual(checkout.release_key("v1.10.0"), (1, 10, 0))
        with self.assertRaises(ValueError):
            checkout.release_key("v1.2")

    def test_the_sections_an_update_brings_and_the_changelog_of_a_commit(self):
        self.assertEqual([entry["version"] for entry in checkout.new_entries("v1.1.0", "v1.0.0")], ["v1.1.0"])
        self.assertEqual([entry["version"] for entry in checkout.new_entries("v1.1.0", None)], ["v1.1.0", "v1.0.0"])
        self.assertEqual(checkout.changelog("HEAD")[0]["title"], "Unreleased")
        self.assertEqual(checkout.changelog("v1.0.0")[0]["parts"], [{"title": "First", "lines": ["- **Added** One."]}])

    def test_the_upstream_branch_and_a_ref_never_fetched(self):
        self.assertEqual(checkout.upstream({"update_branch": "main"}), ("origin", "main", "origin/main"))
        self.assertEqual(checkout.upstream({"update_branch": "origin/main"}), ("origin", "main", "origin/main"))
        with self.assertRaisesRegex(RuntimeError, "no upstream; set update_branch"):
            checkout.upstream({})
        with self.assertRaisesRegex(RuntimeError, "git rev-parse"):
            checkout.fetched_ref({"update_branch": "main"})

    def test_the_release_cut_checks_the_version_and_says_the_notes(self):
        self.assertEqual(checkout.cut_release("v1.2.0", write=False), "### Next\n- **Added** Three.\n")
        for release, why in (("1.2.0", "a release is named like v1.2.0"), ("v1.1.0", "exists already"),
                             ("v1.0.5", "is not newer than v1.1.0")):
            with self.subTest(release=release), self.assertRaisesRegex(ValueError, why):
                checkout.cut_release(release, write=False)
        with open(os.path.join(self.folder, "CHANGELOG.md")) as source:
            self.assertIn("## Unreleased", source.read(), "--dry-run writes nothing")

    def test_what_changed_between_two_commits_and_in_the_checkout(self):
        self.assertTrue(checkout.changed("v1.0.0", "v1.1.0", "app"))
        self.assertFalse(checkout.changed("v1.1.0", "HEAD", "app"))
        self.assertEqual((checkout.skill_names("v1.1.0"), checkout.skill_names("v1.0.0")), ({"a"}, set()))
        self.assertEqual(checkout.changed_files(), [])
        path = os.path.join(self.folder, "skills", "a", "SKILL.md")
        with open(path, "w") as out:
            out.write("edited\n")
        self.addCleanup(self.git, "checkout", "--", "skills")
        self.assertEqual((checkout.changed_files(), checkout.changed_files("app")), (["skills/a/SKILL.md"], []))


if __name__ == "__main__":
    unittest.main()
