"""pr-watch-ctl.sh run from a checkout reads the config of the watcher that writes its state folder."""
import json
import os
import plistlib
import shutil
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import clone  # noqa: E402
from sandbox import Sandbox  # noqa: E402

APP_LABEL = "test.app-watcher"


class CtlFromACheckout(unittest.TestCase):
    def checkout(self, box, own_label="test.checkout-watcher"):
        """A copy of the code in the sandbox with a config.json of its own (another label, no auto_merge), and the
        'app' whose watcher is loaded: its config is the sandbox's, with auto_merge on, the same state folder."""
        folder = os.path.join(box.home, "checkout")
        os.makedirs(folder)
        for part in ("bin", "skills"):
            clone.tree(os.path.join(REPO, part), os.path.join(folder, part), ignore=shutil.ignore_patterns("__pycache__"))
        with open(box.config) as source:
            config = json.load(source)
        with open(os.path.join(folder, "config.json"), "w") as out:
            json.dump(dict(config, label=own_label), out)
        box.edit_config(lambda c: c.update(label=APP_LABEL, auto_merge={"on": True}))
        app = os.path.join(box.home, "PR Watch.app", "Contents", "Resources", "pr-watch")
        os.makedirs(os.path.join(app, "bin"))
        job = os.path.join(box.home, "Library", "LaunchAgents", APP_LABEL + ".plist")
        os.makedirs(os.path.dirname(job), exist_ok=True)
        with open(job, "wb") as out:
            plistlib.dump({"Label": APP_LABEL, "ProgramArguments": ["/usr/bin/python3", os.path.join(app, "bin", "pr-watchd.py")],
                           "StandardOutPath": os.path.join(box.state, "watcher.log"),
                           "EnvironmentVariables": {"PR_WATCH_CONFIG": box.config, "PATH": box.env["PATH"]}}, out)
        return os.path.join(folder, "bin", "pr-watch-ctl.sh"), job

    def ctl(self, box, script, *args):
        return box.run([script, *args], env={"PR_WATCH_CONFIG": ""}).stdout

    def load(self, box, job):
        box.run([os.path.join(TESTS, "fake-gh", "launchctl"), "bootstrap", f"gui/{os.getuid()}", job],
                env={"FAKE_LAUNCHCTL_NO_RUN": "1"})

    def test_status_reads_the_config_the_loaded_watcher_reads(self):
        with Sandbox() as box:
            script, job = self.checkout(box)
            self.load(box, job)
            status = self.ctl(box, script, "status")
            self.assertIn("Watcher: running", status)
            self.assertIn("PR Watch.app", status.split("Watcher: running")[1].splitlines()[0])
            self.assertIn("Auto-merge on", status)

    def test_with_no_watcher_loaded_the_copys_own_config_is_read(self):
        with Sandbox() as box:
            script, _ = self.checkout(box)
            status = self.ctl(box, script, "status")
            self.assertIn("Watcher: stopped", status)
            self.assertNotIn("Auto-merge on", status)

    def test_the_named_config_still_wins(self):
        with Sandbox() as box:
            script, job = self.checkout(box)
            self.load(box, job)
            box.edit_config(lambda c: c.update(auto_merge={"on": False}))
            self.assertNotIn("Auto-merge on", box.run([script, "status"]).stdout)


if __name__ == "__main__":
    unittest.main()
