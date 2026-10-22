"""pr-watch-ctl.sh run from a checkout reads the config the app reads: ~/.pr-watch/config.json (core/home.py), and
`paths` says where the config and the state are."""
import json
import os
import shutil
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import clone  # noqa: E402
from sandbox import Sandbox  # noqa: E402


class CtlFromACheckout(unittest.TestCase):
    def checkout(self, box):
        """A copy of the code in the sandbox, and ~/.pr-watch/config.json with Auto-merge on (no PR_WATCH_CONFIG)."""
        folder = os.path.join(box.home, "checkout")
        os.makedirs(folder)
        for part in ("bin", "skills"):
            clone.tree(os.path.join(REPO, part), os.path.join(folder, part), ignore=shutil.ignore_patterns("__pycache__"))
        with open(box.config) as source:
            config = json.load(source)
        self.home = os.path.join(box.home, ".pr-watch")
        os.makedirs(self.home)
        with open(os.path.join(self.home, "config.json"), "w") as out:
            json.dump(dict(config, auto_merge={"on": True}, repos=[{"repo": "acme/api", "name": "homeonly"}]), out)
        return os.path.join(folder, "bin", "pr-watch-ctl.sh")

    def ctl(self, box, script, *args):
        return box.run([script, *args], env={"PR_WATCH_CONFIG": ""}).stdout

    def test_status_reads_the_home_folders_config(self):
        with Sandbox() as box:
            script = self.checkout(box)
            status = self.ctl(box, script, "status")
            self.assertIn("Watcher: stopped", status)
            self.assertIn("Auto-merge on", status)

    def test_switches_read_the_home_folders_config(self):
        with Sandbox() as box:
            script = self.checkout(box)
            said = self.ctl(box, script, "switches", "homeonly", "1")     # a repo only that config names
            self.assertIn("homeonly #1", said)

    def test_paths_say_the_config_and_the_state_folder(self):
        with Sandbox() as box:
            script = self.checkout(box)
            self.assertEqual(self.ctl(box, script, "paths").splitlines(), [os.path.join(self.home, "config.json"), self.home])

    def test_the_named_config_still_wins(self):
        with Sandbox() as box:
            script = self.checkout(box)
            box.edit_config(lambda c: c.update(auto_merge={"on": False}))
            self.assertNotIn("Auto-merge on", box.run([script, "status"]).stdout)
            self.assertEqual(box.run([script, "paths"]).stdout.splitlines(), [box.config, box.state])


if __name__ == "__main__":
    unittest.main()
