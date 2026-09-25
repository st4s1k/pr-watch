"""Automatic updates in a sandbox: a copy of this repo is "installed" from a local bare remote, the remote gets a
new commit, and the installed copy's watcher cycle decides. No network: only local folders are fetched."""
import json
import os
import shutil
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

GIT = ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main",
       "-c", "commit.gpgsign=false"]


class AutoUpdate(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox()
        home = self.box.home
        self.src, self.remote, self.installed = (os.path.join(home, name) for name in ("src", "remote.git", "installed"))
        shutil.copytree(REPO, self.src, ignore=shutil.ignore_patterns(".git", "__pycache__", "config.json", "*.png"))
        self.git(self.src, "init", "-q")
        self.git(self.src, "add", "-A")
        self.git(self.src, "commit", "-q", "-m", "v1")
        self.git(home, "clone", "-q", "--bare", self.src, self.remote)
        self.git(home, "clone", "-q", self.remote, self.installed)
        self.git(self.src, "remote", "add", "origin", self.remote)
        with open(os.path.join(self.src, "CHANGELOG.md")) as source:
            text = source.read()
        head, _, rest = text.partition("\n## ")
        with open(os.path.join(self.src, "CHANGELOG.md"), "w") as out:
            out.write(head + "\n## 2030-01-01 · A test change\n- **Added** A thing for the test.\n\n## " + rest)
        self.git(self.src, "commit", "-q", "-am", "v2")
        self.git(self.src, "push", "-q", "origin", "main")
        self.v2 = self.git(self.src, "rev-parse", "HEAD")
        self.v1 = self.git(self.installed, "rev-parse", "HEAD")
        self.box.edit_config(lambda c: c.update(update_check_interval=300))

    def tearDown(self):
        self.box.close()

    def git(self, where, *args):
        return subprocess.run(GIT + ["-C", where, *args], check=True, capture_output=True, text=True).stdout.strip()

    def cycle(self):
        return self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "pr-watchd.py")],
                            env={"PR_WATCH_APPLY_DRY": "1"}, cwd=self.installed, timeout=180)

    def auto(self):
        out = self.box.run(["/usr/bin/python3", os.path.join(self.installed, "bin", "update.py"), "auto"],
                           env={"PR_WATCH_APPLY_DRY": "1"}, cwd=self.installed).stdout
        return json.loads(out.strip().splitlines()[-1])

    def texts(self):
        return [n[n.index("-message") + 1] for n in self.box.notifications() if "-message" in n]

    def test_off_only_offers_the_button(self):
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        self.assertIn("pr-watch update available (1 change)", self.box.state_file("events.log"))
        self.assertIn("Update available (1 change)", self.texts())

    def test_on_updates_by_itself(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        result = self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v2, result.stdout + result.stderr)
        self.assertIn(f"PR watch updated to {self.v2[:7]}: A thing for the test.", self.texts())
        self.assertIn("pr-watch auto-updated", self.box.state_file("actions.log"))

    def test_local_changes_are_refused_once(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), self.v1)
        refused = [t for t in self.texts() if t.startswith("Update not installed")]
        self.assertEqual(len(refused), 1)
        self.assertIn("local changes", refused[0])
        again = self.auto()
        self.assertEqual(again["action"], "none")
        self.assertIn("already tried", again["message"])
        self.assertEqual(len([t for t in self.texts() if t.startswith("Update not installed")]), 1, "no loop")

    def test_a_refusal_is_not_retried_by_later_checks(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "README.md"), "a") as out:
            out.write("\nlocal edit\n")
        state = os.path.join(self.box.state, "update.json")
        for _ in range(3):
            self.cycle()
            with open(state) as saved:                     # the next cycle's check is due again
                info = json.load(saved)
            info["checkedAt"] = "2020-01-01T00:00:00Z"
            with open(state, "w") as out:
                json.dump(info, out)
        self.assertEqual(len([t for t in self.texts() if t.startswith("Update not installed")]), 1, self.texts())
        refused = [line for line in self.box.state_file("actions.log").splitlines() if "auto-update refused" in line]
        self.assertEqual(len(refused), 1, refused)

    def test_diverged_is_refused(self):
        self.box.edit_config(lambda c: c.update(auto_update=True))
        with open(os.path.join(self.installed, "NOTES.txt"), "w") as out:
            out.write("local\n")
        self.git(self.installed, "add", "NOTES.txt")
        self.git(self.installed, "commit", "-q", "-m", "local")
        local = self.git(self.installed, "rev-parse", "HEAD")
        self.cycle()
        self.assertEqual(self.git(self.installed, "rev-parse", "HEAD"), local)
        self.assertTrue(any("diverged" in t for t in self.texts()), self.texts())


if __name__ == "__main__":
    unittest.main()
