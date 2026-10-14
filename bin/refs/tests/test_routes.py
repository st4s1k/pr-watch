"""Settings' reference repos on the test kit (routes.py through the routes point): the list as the last fetch left
it, Fetch now, a failed fetch told to the host and its recovery, and a Fetch now that breaks. A local bare "remote"
and a clone of it in the kit's folder: no network. The time is the kit's clock. Seconds: no install, no dashboard,
no Chrome."""
import os
import subprocess
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from refs import api  # noqa: E402

GIT = ("git", "-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false",
       "-c", "init.defaultBranch=main")


def git(folder, *args):
    return subprocess.run([*GIT, "-C", folder, *args], check=True, capture_output=True, text=True).stdout.strip()


class Routes(unittest.TestCase):

    def setUp(self):
        local = mock.patch.dict(os.environ, {"PR_WATCH_LOCAL_REMOTES_ONLY": "1"})
        local.start()
        self.addCleanup(local.stop)
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.remote = os.path.join(self.kit.folder, "remotes", "architecture.git")
        pusher = os.path.join(self.kit.folder, "pusher")
        self.folder = os.path.join(self.kit.folder, "code", "architecture")
        os.makedirs(self.remote)
        os.makedirs(pusher)
        git(self.remote, "init", "-q", "--bare", "-b", "main")
        git(pusher, "init", "-q", "-b", "main")
        self.commit(pusher, "first")
        git(pusher, "push", "-q", self.remote, "main")
        git(self.kit.folder, "clone", "-q", self.remote, self.folder)
        self.commit(pusher, "second")                   # upstream moves on: the folder has not fetched it yet
        git(pusher, "push", "-q", self.remote, "main")
        self.latest = git(pusher, "rev-parse", "HEAD")
        self.kit.settings_now["reference_repos"] = [self.folder]

    def commit(self, folder, words):
        with open(os.path.join(folder, "README.md"), "w") as out:
            out.write(words + "\n")
        git(folder, "add", "README.md")
        git(folder, "commit", "-q", "-m", words)

    def plug(self, settings=None):
        api.register(self.kit, settings or self.kit.config)
        routes = self.kit.routes()
        self.get = lambda: routes["GET", "/api/refs"]({}, self.kit.state_dir)
        self.post = lambda: routes["POST", "/api/refs/fetch"]({}, self.kit.state_dir)

    def test_settings_lists_them_then_fetch_now_fetches_the_latest_main_at_the_hosts_time(self):
        self.plug()
        code, said = self.get()
        self.assertEqual((code, [(r["name"], r["sha"], r["fetchedAt"]) for r in said["repos"]]),
                         (200, [("architecture", None, None)]))
        code, said = self.post()
        self.assertEqual((code, said["ok"], said["message"]), (200, True, "fetched 1 reference repo"))
        self.assertEqual((said["repos"][0]["sha"], said["repos"][0]["fetchedAt"]), (self.latest, self.kit.clock.stamp()))
        self.assertEqual(self.get()[1]["repos"][0]["sha"], self.latest)
        self.assertEqual(self.kit.files(), ["refs.json", "refs.json.lock"])

    def test_a_failed_fetch_is_told_to_the_host_and_so_is_its_recovery(self):
        self.plug()
        self.post()
        os.rename(self.remote, self.remote + ".moved")
        code, said = self.post()
        self.assertEqual((code, said["ok"]), (500, False))
        self.assertRegex(said["message"], r"^architecture: fetch failed: .*does not appear to be a git repository")
        self.assertEqual(said["repos"][0]["sha"], self.latest, "the last good fetch stays the one read")
        kind, args, fields = self.kit.reported[-1]
        self.assertEqual((kind, args[:2], fields["repo"], fields["recovers"], fields["state_dir"]),
                         ("report", ("reference repos", "warning"), "architecture", True, self.kit.state_dir))
        os.rename(self.remote + ".moved", self.remote)
        self.assertEqual(self.post()[0], 200)
        kind, args, fields = self.kit.reported[-1]
        self.assertEqual((kind, args[0], fields["repo"]), ("recovered", "reference repos", "architecture"))

    def test_a_fetch_now_that_breaks_says_so_and_reports_it(self):
        def broken():
            raise RuntimeError("config.json moved")
        self.plug(broken)
        self.assertEqual(self.post(), (500, {"ok": False, "message": "fetch failed: config.json moved"}))
        kind, args, fields = self.kit.reported[-1]
        self.assertEqual((kind, args[:3], fields), ("report", ("reference repos", "error",
                                                               "Fetch now failed: config.json moved"),
                                                    {"state_dir": self.kit.state_dir}))
        self.assertIn("RuntimeError", args[3], "the traceback, for the Errors panel's details")


if __name__ == "__main__":
    unittest.main()
