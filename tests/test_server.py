"""The dashboard server's API in a sandbox: a temp HOME, a temp config, the fake gh (every change it would
make on GitHub is only recorded) and the fake launchctl."""
import json
import os
import sys
import time
import unittest
import urllib.error
import urllib.request

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402


class Client:
    def __init__(self, base, token):
        self.base, self.token = base, token

    def call(self, path, body=None, token=True):
        url = f"{self.base}{path}{'&' if '?' in path else '?'}t={self.token if token else 'wrong'}"
        data = json.dumps(body).encode() if body is not None else None
        request = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"},
                                         method="POST" if body is not None else "GET")
        try:
            with urllib.request.urlopen(request, timeout=180) as answer:
                raw = answer.read()
                return answer.status, (json.loads(raw) if answer.headers.get("Content-Type", "").startswith("application/json") else raw.decode())
        except urllib.error.HTTPError as failure:
            raw = failure.read()
            try:
                return failure.code, json.loads(raw)
            except ValueError:
                return failure.code, raw.decode()

    def status(self):
        def ready():
            code, data = self.call("/api/status")
            return data if code == 200 and not data.get("loading") else None
        for _ in range(120):
            data = ready()
            if data:
                return data
            time.sleep(0.5)
        raise AssertionError("status never loaded")


def pr(status, name, number):
    return next(p for r in status["repos"] if r["name"] == name for p in r["prs"] if p["number"] == number)


class Dashboard(unittest.TestCase):
    """One sandbox for the read-only checks, a fresh one for each check that changes GitHub or config."""

    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        proc, base, token = cls.box.start_server()
        cls.api = Client(base, token)
        cls.data = cls.api.status()

    @classmethod
    def tearDownClass(cls):
        cls.box.close()

    def test_needs_the_token(self):
        code, _ = self.api.call("/api/status", token=False)
        self.assertEqual(code, 403)

    def test_turns_reasons_and_ages(self):
        d = self.data
        self.assertEqual(pr(d, "api", 209)["turn"], "me")
        self.assertEqual(pr(d, "api", 209)["reason"], "james replied")
        self.assertIsNotNone(pr(d, "api", 209)["since"])
        self.assertEqual(pr(d, "api", 215)["turn"], "me")
        self.assertEqual(pr(d, "api", 214)["turn"], "reviewing")
        self.assertEqual((pr(d, "api", 214)["lock"]["step"], pr(d, "api", 214)["lock"]["state"]), (4, "ok"))
        self.assertEqual(pr(d, "api", 203)["turn"], "done")
        self.assertEqual(pr(d, "api", 212)["turn"], "done")
        self.assertEqual(pr(d, "web", 77)["turn"], "author")
        self.assertEqual(pr(d, "web", 77)["wouldHold"], "CI on old main")
        self.assertEqual(pr(d, "web", 80)["reason"], "Author must rebase: CI ran on old main")
        self.assertEqual(pr(d, "web", 81)["reason"], "Author must fix conflicts")
        self.assertFalse(any(p["number"] == 199 for r in d["repos"] for p in r["prs"]), "own PR shown")

    def test_links_need_no_new_calls(self):
        d = self.data
        self.assertEqual(pr(d, "web", 80)["ci"]["url"], "https://github.com/acme/web/actions/runs/80")
        self.assertTrue(pr(d, "web", 80)["rebaseUrl"].endswith("/pull/80#pullrequestreview-8002"))
        self.assertTrue(pr(d, "api", 214)["lock"]["url"].endswith("/pull/214#pullrequestreview-71401"))
        held = next(item for item in d["timeline"] if item["kind"] == "held")
        self.assertEqual((held["short"], held["url"]), ("web #80 held: checks ran on old main",
                                                        "https://github.com/acme/web/pull/80"))

    def test_config_aliases_and_header(self):
        d = self.data
        web = next(r for r in d["repos"] if r["name"] == "web")
        self.assertFalse(web["blocker"], "stale_main_guard: false is read as the guard switch")
        self.assertEqual(d["guardName"], "Stale-main guard")
        self.assertEqual(d["health"]["text"], "Not installed")

    def test_unblock_preview_lists_only_the_guard_hold(self):
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "preview": True})
        self.assertEqual(code, 200)
        self.assertEqual([h["id"] for h in answer["holds"]], [8002])
        self.assertTrue(answer["holds"][0]["line"].startswith("Checks ran against main@c0c0c0c"))
        self.assertEqual(self.box.mutations(), [])

    def test_unblock_refused_while_a_review_runs(self):
        code, answer = self.api.call("/api/unblock", {"repo": "api", "pr": 214, "ids": [71401]})
        self.assertNotEqual(code, 200)
        self.assertIn("review is running", answer["message"])
        self.assertEqual(self.box.mutations(), [])

    def test_unblock_never_dismisses_a_real_finding(self):
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "ids": [8001]})
        self.assertNotEqual(code, 200)
        self.assertEqual(self.box.mutations(), [])

    def test_wrong_login_is_refused_on_check_and_save(self):
        _, saved = self.api.call("/api/config")
        wrong = dict(saved["config"], me="someone-else")
        for check in (True, False):
            code, answer = self.api.call("/api/config", {"config": wrong, "check": check})
            self.assertEqual(code, 400)
            self.assertEqual(answer["errors"]["me"], "gh is logged in as octo-reviewer, not someone-else")
        code, answer = self.api.call("/api/config", {"config": saved["config"], "check": True})
        self.assertEqual((code, answer["ok"]), (200, True), answer)
        bad_repo = dict(saved["config"], repos=saved["config"]["repos"] + [{"repo": "acme/nope"}])
        code, answer = self.api.call("/api/config", {"config": bad_repo, "check": True})
        self.assertIn("not readable", answer["errors"]["repos.2"])

    def test_pages(self):
        code, html = self.api.call("/")
        self.assertEqual(code, 200)
        self.assertIn("Stale-main guard", html)
        self.assertNotIn("{{COMMON_CSS}}", html)
        code, html = self.api.call("/setup")
        self.assertEqual(code, 200)
        self.assertIn("You and your repos", html)

    def test_setup_api(self):
        code, state = self.api.call("/api/setup/state")
        self.assertEqual(code, 200)
        self.assertEqual(state["hosts"], [{"host": "github.com", "login": "octo-reviewer"}])
        texts = [c["text"] for c in state["checks"]]
        self.assertIn("gh posts as octo-reviewer on github.com (matches \"me\")", texts)
        code, found = self.api.call("/api/setup/repos?host=github.com")
        self.assertEqual(sorted(found["owners"]), ["acme", "octo-reviewer"])
        code, found = self.api.call("/api/setup/readable", {"host": "github.com", "repos": ["acme/api", "acme/nope"]})
        self.assertIsNone(found["results"]["acme/api"])
        self.assertIn("Not Found", found["results"]["acme/nope"])
        self.assertEqual(found["login"], "octo-reviewer")

    def test_no_unknown_gh_calls(self):
        self.assertEqual(self.box.unhandled(), [])


class Changes(unittest.TestCase):
    """Each test here gets its own sandbox: they change GitHub (the fake) or the config."""

    def setUp(self):
        self.box = Sandbox()
        proc, base, token = self.box.start_server()
        self.proc = proc
        self.api = Client(base, token)
        self.api.status()

    def tearDown(self):
        self.box.close()

    def test_unblock_dismisses_only_the_hold(self):
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "ids": [8002, 8001]})
        self.assertEqual(code, 200, answer)
        dismissals = [m for m in self.box.mutations() if m["path"].endswith("/dismissals")]
        self.assertEqual([m["path"] for m in dismissals], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        self.assertIn("web#80", json.loads(self.box.state_file("unblocked.json")))
        self.assertIn("web PR 80: unblocked from the dashboard", self.box.state_file("actions.log"))

    def test_guard_off_with_release(self):
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))
        code, answer = self.api.call("/api/action", {"action": "repo-blocker-off", "repo": "web", "release": True})
        self.assertEqual(code, 200, answer)
        self.assertIn("released web #80", answer["message"])
        paths = [m["path"] for m in self.box.mutations()]
        self.assertEqual(paths, ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        with open(self.box.config) as saved:
            self.assertFalse(json.load(saved)["repos"][1]["blocker"])

    def test_pause_until_resume_blocks_check_now(self):
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        code, answer = self.api.call("/api/action", {"action": "pause"})
        self.assertEqual(code, 200, answer)
        self.assertIn(["disable", f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"], self.box.launchctl())
        d = self.api.status()
        self.assertEqual(d["health"]["kind"], "paused")
        self.assertIsNone(d["watcher"]["paused"]["until"])
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual((code, answer["message"]), (409, "Resume first"))
        code, answer = self.api.call("/api/action", {"action": "resume"})
        self.assertEqual(code, 200, answer)
        self.assertIsNone(self.api.status()["watcher"]["paused"])

    def test_timed_pause(self):
        code, answer = self.api.call("/api/action", {"action": "pause", "seconds": 3600})
        self.assertEqual(code, 200, answer)
        self.assertIsNotNone(self.api.status()["watcher"]["paused"]["until"])

    def test_check_now_says_what_it_did(self):
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(code, 200, answer)
        self.assertIn("web #77 held: checks ran on old main", answer["message"])
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(answer["message"], "nothing new")

    def test_port_and_token_are_reused(self):
        port = self.api.base.rsplit(":", 1)[1]
        self.box.stop(self.proc)
        proc, base, token = self.box.start_server()
        self.assertEqual((base.rsplit(":", 1)[1], token), (port, self.api.token))
        mode = oct(os.stat(os.path.join(self.box.state, ".dashboard.json")).st_mode & 0o777)
        self.assertEqual(mode, "0o600")

    def test_repo_down_keeps_its_last_good_cards(self):
        self.box.repo("acme/web", lambda r: r.update(error="error connecting to api.github.com"))
        deadline = time.time() + 60
        while time.time() < deadline:
            d = self.api.status()
            web = next(r for r in d["repos"] if r["name"] == "web")
            if web.get("stale"):
                break
            time.sleep(2)
        self.assertTrue(web["stale"])
        self.assertEqual(len(web["prs"]), 3, "the last good PRs stay")
        self.assertEqual(d["github"]["repos"], ["web"])
        self.assertEqual(d["github"]["kind"], "down")


class Wizard(unittest.TestCase):
    def test_install_from_the_wizard(self):
        with Sandbox(config=False, seed=False) as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            code, page = api.call("/")
            self.assertIn("Set up", page, "no config: / shows the wizard")
            code, state = api.call("/api/setup/state")
            self.assertFalse(state["configured"])
            config = dict(state["defaults"], github_host="github.com", me="octo-reviewer", title="Wizard PR watch",
                          state_dir=box.state, label=f"test.pr-watch.{box.id}", tickets_dir=os.path.join(box.home, "t"),
                          update_check_interval=0,
                          repos=[{"repo": "acme/api", "name": "api", "blocker": True},
                                 {"repo": "acme/web", "name": "web", "blocker": True}])
            hook_dir = os.path.join(box.home, "code", "api")
            os.makedirs(hook_dir)
            code, answer = api.call("/api/setup/install", {"config": config, "skills": True, "hooks": [hook_dir],
                                                          "jira": {"email": "me@example.com", "token": "t0k3n"}})
            self.assertEqual(code, 200, answer)
            job = box.wait_for(lambda: (lambda d: d if d["done"] else None)(api.call("/api/setup/progress")[1]), 120, 1)
            text = "\n".join(job["lines"])
            self.assertTrue(job["ok"], text)
            self.assertIn("first check OK: 2 repos, 8 open PRs", text)
            self.assertIn("test notification sent", text)
            self.assertIn("hook: added to", text)
            self.assertTrue(os.path.exists(os.path.join(box.home, "Library", "LaunchAgents", f"test.pr-watch.{box.id}.plist")))
            self.assertEqual(oct(os.stat(os.path.join(box.home, ".config", "jira", "credentials")).st_mode & 0o777), "0o600")
            holds = [m for m in box.mutations() if m["method"] == "POST"]
            self.assertEqual(sorted(m["path"] for m in holds), ["repos/acme/web/pulls/77/reviews",
                                                                "repos/acme/web/pulls/81/reviews"])
            self.assertTrue(any("-open" in n for n in box.notifications()), box.notifications())

    def test_gh_login_shows_the_code(self):
        with Sandbox(config=False, seed=False) as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            code, answer = api.call("/api/setup/fix", {"action": "login:ghe.example.test"})
            self.assertEqual(answer["login"]["code"], "FAKE-1234")
            self.assertEqual(answer["login"]["link"], "https://ghe.example.test/login/device")
            state = box.wait_for(lambda: (lambda s: s if s.get("login") else None)(
                api.call("/api/setup/login?host=ghe.example.test")[1]), 30, 0.5)
            self.assertEqual(state["login"], "octo-reviewer")


if __name__ == "__main__":
    unittest.main()
