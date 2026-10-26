"""bin/core/home.py: the one place that names the config file and the state folder (~/.pr-watch), for an app's copy and a
checkout's; PR_WATCH_CONFIG only overrides it; an install not yet moved runs on its old places (core/movehome.py)."""
import json
import os
import plistlib
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import clone  # noqa: E402

FAKE_LAUNCHCTL = os.path.join(TESTS, "fake-gh", "launchctl")


class Home(unittest.TestCase):
    def setUp(self):
        self.home = os.path.realpath(tempfile.mkdtemp(prefix="pr-watch-home-"))
        self.addCleanup(shutil.rmtree, self.home, True)
        self.checkout = os.path.join(self.home, "checkout")
        self.app = os.path.join(self.home, "Apps", "PR Watch.app", "Contents", "Resources", "pr-watch")
        for target in (self.checkout, self.app):          # a checkout, and this code as an app's copy (by its path)
            os.makedirs(target)
            for part in ("bin", "skills"):
                clone.tree(os.path.join(REPO, part), os.path.join(target, part), ignore=shutil.ignore_patterns("__pycache__"))
        self.new = os.path.join(self.home, ".pr-watch")

    def prwatch(self, copy, *args, **env):
        environment = {"HOME": self.home, "PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1",
                       "PR_WATCH_LAUNCHCTL": FAKE_LAUNCHCTL, "FAKE_LAUNCHCTL_NO_RUN": "1", **env}
        done = subprocess.run(["/usr/bin/python3", "-B", os.path.join(copy, "bin", "prwatch.py"), *args], env=environment,
                              capture_output=True, text=True, timeout=60)
        return done.stdout.splitlines()

    def write(self, path, data):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            json.dump(data, out)

    def test_no_override_gives_the_home_folder_for_an_app_and_a_checkout(self):
        for copy in (self.checkout, self.app):
            self.assertEqual(self.prwatch(copy, "paths"), [os.path.join(self.new, "config.json"), self.new])

    def test_the_override_gives_its_file_and_its_folder(self):
        named = os.path.join(self.home, "b", "config.json")
        self.assertEqual(self.prwatch(self.checkout, "paths", PR_WATCH_CONFIG=named),
                         [named, os.path.join(self.home, "b")])

    def test_a_state_dir_in_the_config_is_ignored_and_the_next_save_drops_it(self):
        other = os.path.join(self.home, "x")
        self.write(os.path.join(self.new, "config.json"), {"state_dir": other, "title": "Mine"})
        self.assertEqual(self.prwatch(self.checkout, "paths")[1], self.new)
        self.assertEqual(self.prwatch(self.checkout, "get", "state_dir"), [self.new])
        script = ("import sys, prwatch; sys.argv = ['x']; prwatch.save_config({'state_dir': %r, 'title': 'Saved'})" % other)
        done = subprocess.run(["/usr/bin/python3", "-B", "-c", script], cwd=os.path.join(self.checkout, "bin"),
                              env={"HOME": self.home, "PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"},
                              capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(os.path.join(self.new, "config.json")) as source:
            self.assertEqual(json.load(source).get("title"), "Saved")
            source.seek(0)
            self.assertNotIn("state_dir", json.load(source))

    def test_an_install_not_yet_moved_runs_on_its_old_config_and_state(self):
        old = os.path.join(self.home, "old")
        support = os.path.join(self.home, "Library", "Application Support", "PR Watch", "config.json")
        self.write(support, {"state_dir": old})
        self.assertEqual(self.prwatch(self.app, "paths"), [support, old])
        self.write(os.path.join(self.new, "config.json"), {})     # once it is moved, the new place wins
        self.assertEqual(self.prwatch(self.app, "paths"), [os.path.join(self.new, "config.json"), self.new])

    def test_a_checkouts_old_state_dir_is_not_read_once_home_has_a_config(self):
        old = os.path.join(self.home, "tickets", ".pr-watch")
        self.write(os.path.join(self.checkout, "config.json"), {"state_dir": old})
        self.assertEqual(self.prwatch(self.checkout, "paths"), [os.path.join(self.checkout, "config.json"), old])
        self.write(os.path.join(self.new, "config.json"), {})
        self.assertEqual(self.prwatch(self.checkout, "paths"), [os.path.join(self.new, "config.json"), self.new])

    def test_the_loaded_watchers_config_is_the_old_one(self):
        old, label = os.path.join(self.home, "elsewhere"), "test.watcher"
        config = os.path.join(old, "cfg", "config.json")
        self.write(config, {"state_dir": os.path.join(old, "st")})
        agents = os.path.join(self.home, "Library", "LaunchAgents")
        os.makedirs(agents)
        os.makedirs(os.path.join(self.home, ".fake-gh"))
        plist = os.path.join(agents, label + ".plist")
        with open(plist, "wb") as out:
            plistlib.dump({"Label": label, "ProgramArguments": ["/usr/bin/python3", os.path.join(self.app, "bin", "pr-watchd.py")],
                           "EnvironmentVariables": {"PR_WATCH_CONFIG": config, "PATH": os.path.dirname(FAKE_LAUNCHCTL) + ":/usr/bin:/bin"}}, out)
        loading = subprocess.run([FAKE_LAUNCHCTL, "bootstrap", f"gui/{os.getuid()}", plist], capture_output=True,
                                 text=True, env={"HOME": self.home, "PATH": "/usr/bin:/bin", "FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(loading.returncode, 0, loading.stderr)
        self.assertEqual(self.prwatch(self.checkout, "paths"), [config, os.path.join(old, "st")])

    def test_a_save_keeps_the_old_state_folder_of_an_install_not_yet_moved(self):
        """Dropping state_dir there would send the watcher to another folder at the next read."""
        old = os.path.join(self.home, "old")
        support = os.path.join(self.home, "Library", "Application Support", "PR Watch", "config.json")
        self.write(support, {"state_dir": old, "title": "Mine"})
        script = "import prwatch; prwatch.save_config({'title': 'Saved'})"
        done = subprocess.run(["/usr/bin/python3", "-B", "-c", script], cwd=os.path.join(self.app, "bin"),
                              env={"HOME": self.home, "PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1"},
                              capture_output=True, text=True, timeout=60)
        self.assertEqual(done.returncode, 0, done.stderr)
        with open(support) as source:
            self.assertEqual(json.load(source), {"title": "Saved", "state_dir": old})
        self.assertEqual(self.prwatch(self.app, "paths"), [support, old])

    def load_watcher(self, script_in):
        """A loaded watcher (fake launchctl) that runs the code in `script_in` and names a config with a state_dir."""
        config = os.path.join(self.home, "watched", "config.json")
        self.write(config, {"state_dir": os.path.join(self.home, "watched", "st")})
        agents = os.path.join(self.home, "Library", "LaunchAgents")
        os.makedirs(agents, exist_ok=True)
        os.makedirs(os.path.join(self.home, ".fake-gh"), exist_ok=True)
        plist = os.path.join(agents, "test.watcher.plist")
        with open(plist, "wb") as out:
            plistlib.dump({"Label": "test.watcher", "ProgramArguments": ["/usr/bin/python3", os.path.join(script_in, "bin", "pr-watchd.py")],
                           "EnvironmentVariables": {"PR_WATCH_CONFIG": config, "PATH": os.path.dirname(FAKE_LAUNCHCTL) + ":/usr/bin:/bin"}}, out)
        subprocess.run([FAKE_LAUNCHCTL, "bootstrap", f"gui/{os.getuid()}", plist], capture_output=True,
                       env={"HOME": self.home, "PATH": "/usr/bin:/bin", "FAKE_LAUNCHCTL_NO_RUN": "1"})
        return config

    def test_the_app_reads_no_checkouts_watcher_but_its_own(self):
        config = self.load_watcher(self.checkout)
        self.assertEqual(self.prwatch(self.app, "paths"), [os.path.join(self.new, "config.json"), self.new])
        self.assertEqual(self.prwatch(self.checkout, "paths")[0], config, "a checkout reads its own watcher's")

    def test_an_override_is_made_absolute_and_a_plist_entry_is_escaped(self):
        made = subprocess.run(["/usr/bin/python3", "-B", os.path.join(self.checkout, "bin", "prwatch.py"), "paths"],
                              env={"HOME": self.home, "PATH": "/usr/bin:/bin", "PYTHONDONTWRITEBYTECODE": "1",
                                   "PR_WATCH_CONFIG": "b.json"}, cwd=self.home, capture_output=True, text=True, timeout=60)
        self.assertEqual(made.stdout.splitlines(), [os.path.join(self.home, "b.json"), self.home])
        self.assertEqual(self.prwatch(self.checkout, "plist-env"), [""])
        named = os.path.join(self.home, "a&b", "config.json")
        self.assertEqual(self.prwatch(self.checkout, "plist-env", PR_WATCH_CONFIG=named),
                         [f"<key>PR_WATCH_CONFIG</key><string>{self.home}/a&amp;b/config.json</string>"])


if __name__ == "__main__":
    unittest.main()
