"""What a release changes (releasefiles.py): its files in two groups, the job files and the app's, and two copies
compared by their files. Plain functions and temporary folders; git lists this repo's files. Seconds."""
import os
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
NOT_SHIPPED = ("dev/", "plugins/")                    # the dev tools and the ticket board: never in a release
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from updates import releasefiles  # noqa: E402


class Groups(unittest.TestCase):

    def test_every_tracked_file_is_in_exactly_one_group(self):
        tracked = subprocess.run(["git", "-C", REPO, "ls-files"], capture_output=True, text=True, check=True).stdout
        for path in (path for path in tracked.splitlines() if not path.startswith(NOT_SHIPPED)):
            with self.subTest(path=path):
                self.assertIn(releasefiles.group(path), ("jobs", "app"), "add it to JOB_PATHS or APP_PATHS")
        for path in ("VERSION", "UPSTREAM", "skills.sha256"):           # written into the app by bin/build-app.sh
            self.assertEqual(releasefiles.group(path), "app")

    def test_what_a_running_job_uses_is_a_job_file(self):
        paths = ("bin/watch-prs.py", "skills/pr-review/SKILL.md", "launchd/pr-watch.plist.template",
                 "dashboard/index.html", "bin/updates/api.py")
        self.assertEqual([releasefiles.group(path) for path in paths], ["jobs", "jobs", "jobs", "app", "jobs"])
        self.assertEqual(releasefiles.group("ARCHITECTURE.md"), "app", "a doc: no job reads it")
        self.assertEqual(releasefiles.groups(["dashboard/index.html", "CHANGELOG.md"]), ["app"])
        self.assertEqual(releasefiles.groups(["CHANGELOG.md", "bin/prwatch.py"]), ["jobs", "app"])
        self.assertEqual(releasefiles.groups(["somewhere/new.py"]), ["jobs"],
                         "a path no list names: a job's, to be safe")

    def test_what_ships(self):
        for path in ("dashboard/index.html", "bin/prwatch.py", "CHANGELOG.md", "docs/x.md"):
            self.assertTrue(releasefiles.shipped(path), path)
        for path in ("tests/test_x.py", "dev/runner/ts/x.ts", ".github/workflows/x.yml", "AGENTS.md", "DECISIONS.md",
                     "WORK.md", "CLAUDE.md", "ARCHITECTURE.md", "plugins/x", "somewhere/new.py"):
            self.assertFalse(releasefiles.shipped(path), path)

    def test_two_copies_compared_by_their_files(self):
        with tempfile.TemporaryDirectory() as folder:
            old, new = os.path.join(folder, "old"), os.path.join(folder, "new")
            for root in (old, new):
                for path in ("bin/a.py", "dashboard/x.html", "bin/__pycache__/a.pyc"):
                    os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
                    with open(os.path.join(root, path), "w") as out:
                        out.write(root if path.endswith(".pyc") else path)
            with open(os.path.join(new, "dashboard", "x.html"), "w") as out:
                out.write("changed")
            self.assertEqual(releasefiles.changed(old, new), ["dashboard/x.html"],
                             "the bytecode cache is never compared")
            os.remove(os.path.join(new, "bin", "a.py"))
            self.assertEqual(releasefiles.groups(releasefiles.changed(old, new)), ["jobs", "app"],
                             "a file gone is a change")


if __name__ == "__main__":
    unittest.main()
