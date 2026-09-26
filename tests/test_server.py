"""The dashboard server's API in a sandbox: a temp HOME, a temp config, the fake gh (every change it would
make on GitHub is only recorded) and the fake launchctl."""
import json
import os
import plistlib
import re
import sys
import time
import unittest
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import prwatch  # noqa: E402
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


STAMP = "%Y-%m-%dT%H:%M:%SZ"


def stamp(moment):
    return moment.strftime(STAMP)


def errors(box):
    """errors.log: {message: record}."""
    return {record["message"]: record for record in prwatch.read_errors(box.state)}


def utc(text):
    return datetime.strptime(text, STAMP).replace(tzinfo=timezone.utc)


def pr(status, name, number):
    return next(p for r in status["repos"] if r["name"] == name for p in r["prs"] if p["number"] == number)


class Dashboard(unittest.TestCase):
    """One sandbox for the read-only checks, a fresh one for each check that changes GitHub or config."""

    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)                # also when the server does not start
        proc, base, token = cls.box.start_server()
        cls.api = Client(base, token)
        cls.data = cls.api.status()

    def test_needs_the_token(self):
        code, _ = self.api.call("/api/status", token=False)
        self.assertEqual(code, 403)
        for path, body in (("/api/errors", None), ("/api/errors/acknowledge", {"all": True})):
            code, answer = self.api.call(path, body, token=False)
            self.assertEqual((code, answer), (403, {"error": "forbidden"}), path)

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

    def test_reviewing_card_shows_the_claimer_and_the_header_the_watch_owner(self):
        session = "5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b"            # state-seed/claims and watch-owner.json
        card = pr(self.data, "api", 214)
        self.assertEqual((card["turn"], card["claim"]["session"]), ("reviewing", session))
        self.assertIsNone(pr(self.data, "api", 215)["claim"])
        self.assertEqual((self.data["watchOwner"]["session"], self.data["watchOwner"]["live"]), (session, True))
        code, page = self.api.call("/")
        self.assertEqual(code, 200)
        self.assertIn('id="owner"', page)
        self.assertIn("by session ${esc(pr.claim.session.slice(0, 8))}", page)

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

    def test_a_field_left_out_null_or_empty_takes_its_default(self):
        _, saved = self.api.call("/api/config")
        defaults = saved["defaults"]
        self.assertEqual((defaults["update_check_interval"], defaults["check_interval"], defaults["tickets_dir"]),
                         (21600, 60, "~/tickets"))
        keys = [key for key in defaults if key not in ("me", "repos")]
        for how, change in (("left out", lambda config, key: config.pop(key)),   # a config.json of an older version
                            ("null", lambda config, key: config.update({key: None})),   # an empty number field
                            ("empty", lambda config, key: config.update({key: ""}))):
            with self.subTest(how):
                config = dict(saved["config"])
                for key in keys:
                    change(config, key)
                code, answer = self.api.call("/api/config", {"config": config, "check": True})
                self.assertEqual((code, answer["errors"]), (200, {}))
                self.assertEqual({key: answer["config"][key] for key in keys}, {key: defaults[key] for key in keys})
        nulls = dict(saved["config"], auto_review={"enabled": None, "max_lines": None, "max_per_day": None,
                                                   "hours": {"from": None, "to": ""}, "background": None,
                                                   "session_minutes": "", "stay_open_minutes": None})
        code, answer = self.api.call("/api/config", {"config": nulls, "check": True})
        self.assertEqual(answer["config"]["auto_review"], {"enabled": True, "max_lines": None, "max_per_day": None,
                                                           "hours": {"from": "08:00", "to": "19:00"}, "background": True,
                                                           "session_minutes": 30, "stay_open_minutes": 30})
        wrong = dict(saved["config"], check_interval="soon", update_check_interval=100, label="a label", me="",
                     auto_review={"hours": {"from": "25:00", "to": "7:30"}, "session_minutes": 0, "stay_open_minutes": "x"},
                     repos=[dict(saved["config"]["repos"][0], folder=self.box.home)])
        code, answer = self.api.call("/api/config", {"config": wrong, "check": True})
        self.assertEqual(answer["errors"], {"check_interval": "a number of seconds",
                                            "update_check_interval": "0 (off) or at least 300 seconds",
                                            "label": "letters, digits, dots, dashes only", "me": "required",
                                            "auto_review.hours.from": "a time of day, 24 h (HH:MM, e.g. 08:00)",
                                            "auto_review.session_minutes": "a whole number of minutes, 1 or more",
                                            "auto_review.stay_open_minutes": "a whole number of minutes, 0 or more",
                                            "repos.0": f"local folder: {self.box.home} is not a git folder"})
        self.assertEqual(answer["config"]["auto_review"]["hours"]["to"], "07:30", "a right one is written as HH:MM")

    def test_approval_skip_checks_are_names_one_per_line(self):
        _, saved = self.api.call("/api/config")
        for given, wanted in ((" Deploy \n\nLint", ["Deploy", "Lint"]), (["Deploy"], ["Deploy"]), ([], [])):
            code, answer = self.api.call("/api/config", {"config": dict(saved["config"], approval_skip_checks=given), "check": True})
            self.assertEqual((code, answer["config"]["approval_skip_checks"]), (200, wanted), answer)
        for wrong in (["Deploy", " "], [3], {"Deploy": True}):
            code, answer = self.api.call("/api/config", {"config": dict(saved["config"], approval_skip_checks=wrong), "check": True})
            self.assertEqual((code, answer["errors"]), (400, {"approval_skip_checks": "check names, one per line"}))

    def test_pages(self):
        code, html = self.api.call("/")
        self.assertEqual(code, 200)
        self.assertIn("Stale-main guard", html)
        self.assertNotIn("{{COMMON_CSS}}", html)
        self.assertNotIn("{{COMMON_JS}}", html)
        self.assertIn('data-theme', html, "the theme is set in the <head>, before the page paints")
        self.assertLess(html.index("function applyTheme"), html.index("<body>"))
        code, html = self.api.call("/setup")
        self.assertEqual(code, 200)
        self.assertIn("You and your repos", html)

    def test_support_details_come_from_support_json(self):
        with open(os.path.join(os.path.dirname(TESTS), "support.json")) as source:
            tracked = json.load(source)
        wanted = {key: tracked[key] for key in ("label", "method", "phone", "note")}
        self.assertEqual(self.data["support"], wanted)
        code, state = self.api.call("/api/setup/state")
        self.assertEqual(state["support"], wanted)
        code, html = self.api.call("/")
        self.assertIn('<button class="coffee" id="coffeeBtn" hidden>', html, "hidden until the status says otherwise")

    def test_setup_api(self):
        code, state = self.api.call("/api/setup/state")
        self.assertEqual(code, 200)
        self.assertEqual(state["hosts"], [{"host": "github.com", "login": "octo-reviewer"}])
        texts = [c["text"] for c in state["checks"]]
        self.assertIn("gh posts as octo-reviewer on github.com (matches \"me\")", texts)
        self.assertFalse(state["app"], "a git checkout, not the desktop app")
        claude = next(c for c in state["checks"] if c["key"] == "claude")   # the fake; without it: BackgroundSessions
        self.assertEqual((claude["state"], claude["text"]), ("ok", "Claude Code 2.9.0 (Claude Code, fake), logged in"))
        code, fixed = self.api.call("/api/setup/fix", {"action": "brew-claude"})
        self.assertEqual(code, 200, fixed)
        self.assertIn('["install", "--cask", "claude-code"]', self.box.read(".fake-gh", "brew.log"))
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
        self.addCleanup(self.box.close)                   # also when setUp fails half way
        proc, base, token = self.box.start_server()
        self.proc = proc
        self.api = Client(base, token)
        self.api.status()

    def restart(self):
        """A new server reads the cards afresh."""
        self.box.stop(self.proc)
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)
        return self.api.status()

    def test_a_card_marks_the_check_the_approval_does_not_wait_for(self):
        self.box.edit_config(lambda c: c.update(approval_skip_checks=["deploy"]))
        self.box.repo("acme/web", lambda r: r["runs"]["0770000000000000000000000000000000000077"].insert(0, {
            "name": "Deploy", "status": "in_progress", "conclusion": None, "html_url": "https://github.com/acme/web/actions/runs/78",
            "pull_requests": [{"base": {"sha": "c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0"}}]}))
        ci = pr(self.restart(), "web", 77)["ci"]
        self.assertEqual([(r["name"], r["state"], r["waited"]) for r in ci["runs"]],
                         [("Deploy", "running", False), ("test", "green", True)])

    def test_unblock_dismisses_only_the_hold(self):
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "ids": [8002, 8001]})
        self.assertEqual(code, 200, answer)
        dismissals = [m for m in self.box.mutations() if m["path"].endswith("/dismissals")]
        self.assertEqual([m["path"] for m in dismissals], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        self.assertIn("web#80", json.loads(self.box.state_file("unblocked.json")))
        self.assertIn("web PR 80: unblocked from the dashboard", self.box.state_file("actions.log"))

    def test_guard_off_with_release(self):
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))
        code, answer = self.api.call("/api/action", {"action": "repo-blocker-off", "repo": "web", "release": ["web#80"]})
        self.assertEqual(code, 200, answer)
        self.assertIn("released web #80", answer["message"])
        paths = [m["path"] for m in self.box.mutations()]
        self.assertEqual(paths, ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        with open(self.box.config) as saved:
            self.assertFalse(json.load(saved)["repos"][1]["blocker"])

    def hold_api_215(self):
        """A guard hold on api #215 (api's guard is on; web's is off but web #80 still has an old hold)."""
        self.box.repo("acme/api", lambda r: r.setdefault("reviews", {}).update({"215": [
            {"id": 21577, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
             "body": "Checks ran against main@c0c0c0c; main is now a0a0a0a. Rebase on main and push so they run again.",
             "submitted_at": "2026-01-01T10:00:00Z"}]}))
        self.box.stop(self.proc)                          # a new server reads the cards afresh
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)
        self.assertTrue(pr(self.api.status(), "api", 215)["rebaseBlock"])

    def test_top_switch_off_releases_only_what_the_dialog_listed(self):
        self.hold_api_215()
        code, answer = self.api.call("/api/action", {"action": "blocker-off", "release": ["api#215"]})
        self.assertEqual(code, 200, answer)
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/api/pulls/215/reviews/21577/dismissals"])
        self.assertNotIn("web #80", answer["message"])

    def test_release_true_keeps_to_the_repos_whose_switch_is_on(self):
        self.hold_api_215()
        self.api.call("/api/action", {"action": "blocker-off", "release": True})
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/api/pulls/215/reviews/21577/dismissals"])

    def test_unblock_and_release_check_the_login_first(self):
        self.box.hosts(lambda h: h["github.com"].update(login="someone-else"))
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "ids": [8002]})
        self.assertNotEqual(code, 200)
        self.assertIn("gh is logged in as someone-else, not octo-reviewer: nothing dismissed", answer["message"])
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "preview": True})
        self.assertNotEqual(code, 200)
        code, answer = self.api.call("/api/action", {"action": "repo-blocker-off", "repo": "web", "release": ["web#80"]})
        self.assertIn("not released: gh is logged in as someone-else", answer["message"])
        self.assertEqual(self.box.mutations(), [])

    def test_settings_save_that_turns_the_guard_on_lists_the_holds_first(self):
        _, saved = self.api.call("/api/config")
        config = saved["config"]
        config["repos"][1] = {"repo": "acme/web", "name": "web", "blocker": True}
        code, answer = self.api.call("/api/config", {"config": config})
        self.assertEqual(code, 400)
        self.assertTrue(answer["needsGuard"])
        self.assertEqual(answer["guard"]["repos"], ["web"])
        self.assertEqual([(h["repo"], h["number"], h["why"]) for h in answer["guard"]["holds"]],
                         [("web", 77, "CI on old main"), ("web", 81, "merge conflicts")])
        with open(self.box.config) as current:
            self.assertFalse(json.load(current)["repos"][1].get("blocker", False), "nothing saved yet")
        code, answer = self.api.call("/api/config", {"config": config, "guardConfirmed": ["web"]})
        self.assertEqual(code, 200, answer)
        with open(self.box.config) as current:
            self.assertTrue(json.load(current)["repos"][1]["blocker"])
        # Undo puts the guard off again: it asks about web #80's hold (Keep). Undo of that turns it on: preview first
        code, answer = self.api.call("/api/config/rollback", {})
        self.assertTrue(answer.get("needsRelease"), answer)
        code, answer = self.api.call("/api/config/rollback", {"releaseDecided": True, "release": []})
        self.assertEqual(code, 200, answer)
        code, answer = self.api.call("/api/config/rollback", {})
        self.assertTrue(answer.get("needsGuard"), answer)
        self.assertEqual(self.box.mutations(), [], "a preview posts nothing")

    def test_a_note_on_your_own_finding_is_no_block(self):
        """The maintainer: a stale PR my own change request blocks gets one plain comment, never a hold."""
        self.box.repo("acme/web", lambda r: r["reviews"].update({"77": [
            {"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
             "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."}]}))
        card = pr(self.restart(), "web", 77)
        self.assertEqual((card["guardAction"], card["wouldHold"], card["guardNoted"]), ("note", None, None))
        self.assertEqual(card["reason"], "Author must fix: changes requested by octo-reviewer")
        reads = (re.match(r"^repos/acme/(\w+)/issues/(\d+)/comments\?(?!since=)", arg)
                 for call in self.box.calls() for arg in call.get("args", []))
        self.assertEqual({f"{read.group(1)}#{read.group(2)}" for read in reads if read}, {"web#77"},
                         "comments are read only where a note is due")
        _, saved = self.api.call("/api/config")
        config = saved["config"]
        config["repos"][1] = {"repo": "acme/web", "name": "web", "blocker": True}
        code, answer = self.api.call("/api/config", {"config": config})
        self.assertEqual([(h["repo"], h["number"]) for h in answer["guard"]["holds"]], [("web", 81)],
                         "Will block now leaves #77 out")
        self.box.repo("acme/web", lambda r: r["issue_comments"].update({"77": [   # the watcher's note is there
            {"id": 5001, "user": {"login": "octo-reviewer"}, "created_at": "2026-01-01T10:00:00Z",
             "body": "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."
                     "\n\n<!-- pr-watch:stale-main 0770000000000000000000000000000000000077 -->"}]}))
        card = pr(self.restart(), "web", 77)
        self.assertEqual((card["guardAction"], card["guardNoted"]), ("skip", "stale main: noted in a comment"))
        self.assertTrue(card["changesRequested"])
        self.assertEqual(self.box.mutations(), [], "the dashboard posts nothing")

    def web_guard_on(self):
        """web's guard on in the saved config (web #80 carries its hold 8002, over a real finding 8001)."""
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))
        _, saved = self.api.call("/api/config")
        return saved["config"]

    def test_settings_save_that_turns_the_guard_off_asks_to_release(self):
        config = self.web_guard_on()
        config["repos"][1]["blocker"] = False
        code, answer = self.api.call("/api/config", {"config": config})
        self.assertEqual(code, 400)
        self.assertTrue(answer["needsRelease"], answer)
        self.assertEqual(answer["release"]["repos"], ["web"])
        self.assertEqual([(h["repo"], h["number"]) for h in answer["release"]["holds"]], [("web", 80)])
        with open(self.box.config) as current:
            self.assertTrue(json.load(current)["repos"][1]["blocker"], "nothing saved before the answer")
        code, answer = self.api.call("/api/config", {"config": config, "releaseDecided": True, "release": ["web#80"]})
        self.assertEqual(code, 200, answer)
        self.assertIn("released web #80", " · ".join(answer["applied"]))
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        with open(self.box.config) as current:
            self.assertFalse(json.load(current)["repos"][1]["blocker"])

    def test_keep_saves_and_releases_nothing(self):
        config = self.web_guard_on()
        config["repos"][1]["blocker"] = False
        code, answer = self.api.call("/api/config", {"config": config, "releaseDecided": True, "release": []})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.box.mutations(), [])

    def test_dropping_a_guarded_repo_asks_too(self):
        config = self.web_guard_on()
        config["repos"] = config["repos"][:1]
        code, answer = self.api.call("/api/config", {"config": config})
        self.assertTrue(answer.get("needsRelease"), answer)
        code, answer = self.api.call("/api/config", {"config": config, "releaseDecided": True, "release": ["web#80"]})
        self.assertEqual(code, 200, answer)
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])

    def test_undo_that_turns_the_guard_off_asks_to_release(self):
        _, saved = self.api.call("/api/config")
        config = saved["config"]
        config["repos"][1] = {"repo": "acme/web", "name": "web", "blocker": True}
        code, answer = self.api.call("/api/config", {"config": config, "guardConfirmed": ["web"]})
        self.assertEqual(code, 200, answer)
        code, answer = self.api.call("/api/config/rollback", {})
        self.assertTrue(answer.get("needsRelease"), answer)
        code, answer = self.api.call("/api/config/rollback", {"releaseDecided": True, "release": ["web#80"]})
        self.assertEqual(code, 200, answer)
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])

    def test_a_finding_that_starts_like_a_hold_is_never_dismissed(self):
        finding = "Checks ran against the old schema only. Please add a migration test."
        self.box.repo("acme/web", lambda r: r["reviews"].update({"81": [
            {"id": 8101, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED", "body": finding,
             "submitted_at": "2026-01-01T10:00:00Z"}]}))
        self.box.stop(self.proc)
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)
        card = pr(self.api.status(), "web", 81)
        self.assertFalse(card["rebaseBlock"])
        self.assertTrue(card["changesRequested"])
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 81, "preview": True})
        self.assertNotEqual(code, 200)
        self.assertEqual(answer["holds"], [])
        self.api.call("/api/action", {"action": "repo-blocker-off", "repo": "web", "release": ["web#81"]})
        self.assertEqual(self.box.mutations(), [])

    def own_finding_under_a_hold(self, hold_state="CHANGES_REQUESTED"):
        """web #81: my own finding 8101, and the guard's conflicts hold 8102 posted on top of it."""
        self.box.repo("acme/web", lambda r: r["reviews"].update({"81": [
            {"id": 8101, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
             "body": "The footer covers the last row on mobile. Please fix.", "submitted_at": "2026-01-01T09:00:00Z"},
            {"id": 8102, "user": {"login": "octo-reviewer"}, "state": hold_state, "submitted_at": "2026-01-01T13:00:00Z",
             "body": "The branch conflicts with main (now b0b0b0b), so no checks have run on 0810000. "
                     "Rebase on main and push so they run."}]}))
        return pr(self.restart(), "web", 81)

    def test_own_finding_under_a_hold_is_shown_and_never_lifted(self):
        """Item: a guard hold on top of my own finding hid it on the card, and Unblock or release lifted it."""
        card = self.own_finding_under_a_hold()
        self.assertTrue(card["changesRequested"])
        self.assertEqual(card["changesBy"], ["octo-reviewer"])
        self.assertTrue(card["changesUrl"].endswith("#pullrequestreview-8101"))
        self.assertEqual((card["rebaseBlock"], card["holdOverFinding"]), (True, True))
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 81, "preview": True})
        self.assertNotEqual(code, 200)
        self.assertIn("your own change request is under", answer["message"])
        code, answer = self.api.call("/api/unblock", {"repo": "web", "pr": 81, "ids": [8102]})
        self.assertNotEqual(code, 200)
        self.box.edit_config(lambda c: c["repos"][1].update(blocker=True))
        code, answer = self.api.call("/api/action", {"action": "repo-blocker-off", "repo": "web",
                                                      "release": ["web#80", "web#81"]})
        self.assertEqual(code, 200, answer)
        self.assertIn("released web #80", answer["message"])
        self.assertIn("kept web #81: your own change request is under the hold", answer["message"])
        self.assertEqual([m["path"] for m in self.box.mutations()], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
        code, answer = self.api.call("/api/setup/uninstall", {"preview": True})
        self.assertEqual([(h["repo"], h["number"]) for h in answer["holds"]], [], "not offered for release")

    def test_own_finding_stays_after_an_old_unblock(self):
        card = self.own_finding_under_a_hold(hold_state="DISMISSED")   # dismissed before this rule existed
        self.assertTrue(card["changesRequested"])
        self.assertEqual((card["rebaseBlock"], card["holdOverFinding"]), (False, False))

    def test_a_finding_with_the_word_reviewing_is_not_a_lock(self):
        """Item: "While reviewing the footer ..." put the PR under Reviewing now with a stuck lock."""
        self.box.repo("acme/web", lambda r: r["reviews"].update({"81": [
            {"id": 8103, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED", "submitted_at": "2026-01-01T09:00:00Z",
             "body": "While reviewing the footer I found it breaks on mobile. Please fix."}]}))
        card = pr(self.restart(), "web", 81)
        self.assertEqual((card["turn"], card["liveLock"], card["lock"]), ("author", False, None))
        self.assertTrue(card["changesRequested"])

    def test_a_missing_repo_is_not_github_down(self):
        """Item: "Could not resolve to a Repository" (a renamed or missing repo) showed as GitHub down."""
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        for full in ("acme/api", "acme/web"):
            self.box.repo(full, lambda r, full=full: r.update(
                error=f"GraphQL: Could not resolve to a Repository with the name '{full}'. (repository)"))
        self.box.run(["/usr/bin/python3", os.path.join(os.path.dirname(TESTS), "bin", "pr-watchd.py")])
        d = self.restart()
        self.assertEqual((d["health"]["level"], d["health"]["kind"]), ("amber", "plain"), d["health"])
        self.assertEqual(d["health"]["text"], "api, web: repo not found or no access")
        self.assertEqual(d["github"]["kind"], "repo")
        self.assertNotIn("down", {r.get("errorKind") for r in d["repos"]})

    def test_the_age_is_the_reply_not_the_later_hold(self):
        with open(os.path.join(self.box.state, "actions.log"), "a") as out:   # the guard holds api #209 now
            out.write(f"{stamp(datetime.now(timezone.utc))} api PR 209: request changes: "
                      "Checks ran against main@c0c0c0c; main is now a0a0a0a. Rebase on main and push so they run again.\n")
        card = pr(self.api.status(), "api", 209)
        self.assertEqual(card["reason"], "james replied")
        age = datetime.now(timezone.utc) - datetime.strptime(card["since"], STAMP).replace(tzinfo=timezone.utc)
        self.assertGreater(age.total_seconds(), 40 * 60, card["since"])   # the reply was logged 48 min ago
        held = pr(self.api.status(), "web", 80)
        self.assertEqual(held["since"], held["holdAt"])

    def test_top_switch_off_means_no_preview(self):
        self.api.call("/api/action", {"action": "blocker-off"})
        _, saved = self.api.call("/api/config")
        config = saved["config"]
        config["repos"][1] = {"repo": "acme/web", "name": "web", "blocker": True}
        code, answer = self.api.call("/api/config", {"config": config})
        self.assertEqual(code, 200, answer)

    def test_pause_until_resume_blocks_check_now(self):
        """... and keeps the watcher loaded: updates go on while paused (test_update.PausedOrManual)."""
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        code, answer = self.api.call("/api/action", {"action": "pause"})
        self.assertEqual(code, 200, answer)
        self.assertEqual([call for call in self.box.launchctl() if call[0] in ("bootout", "disable")], [])
        d = self.api.status()
        self.assertEqual((d["health"]["kind"], d["watcher"]["running"]), ("paused", True))
        self.assertEqual(d["health"]["detail"], "No PR checks, no holds, no PR notifications until you resume.",
                         "update_check_interval 0 here: no update look by itself either (test_decisions.Health)")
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
        finished = json.loads(self.box.state_file("health.json"))["finishedAt"]
        w = self.api.status()["watcher"]
        self.assertEqual((w["lastFinished"], w["checking"]), (finished, False), "the chip's age: the last finished check")

    def test_the_menu_bar_count_reads_no_github(self):
        """/api/summary, which the desktop app asks every 30 s: the PRs waiting for your pass at the last check,
        less the one under review (api #214, "Reviewing now": claimed here, and its lock on the cards): the
        dashboard's Your turn."""
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        marks = os.path.join(self.box.state, "review", "api.json")
        with open(marks) as source:
            state = json.load(source)
        del state["214"]                                  # never marked: waiting for its first pass, which runs now
        with open(marks, "w") as out:
            json.dump(state, out)
        self.assertEqual(self.api.call("/api/action", {"action": "run"})[0], 200)
        with open(os.path.join(self.box.state, "health.json")) as saved:
            waiting = {(name, number) for name, entry in json.load(saved)["repos"].items() for number in entry["waiting"]}
        status = self.api.status()
        turns = {(repo["name"], pr["number"]): pr["turn"] for repo in status["repos"] for pr in repo["prs"]}
        me = {key for key, turn in turns.items() if turn == "me"}
        self.assertEqual((turns[("api", 214)], waiting - me), ("reviewing", {("api", 214)}), waiting)
        offered = status["update"]["newVersion"] if status["update"].get("behind") else None   # this copy's tags
        calls = len(self.box.calls())
        code, summary = self.api.call("/api/summary")
        self.assertEqual((code, summary), (200, {"configured": True, "paused": False, "checking": False,
                                                 "yourTurn": len(me), "update": offered}))
        self.assertEqual(len(self.box.calls()), calls, "no gh call")
        claims = os.path.join(self.box.state, "claims")
        for name in os.listdir(claims):                   # a pass that runs elsewhere: only its lock on GitHub
            os.remove(os.path.join(claims, name))
        self.assertEqual(self.api.call("/api/summary")[1]["yourTurn"], len(me))
        self.api.call("/api/action", {"action": "pause"})
        self.assertTrue(self.api.call("/api/summary")[1]["paused"])

    def test_port_and_token_are_reused(self):
        port = self.api.base.rsplit(":", 1)[1]
        self.box.stop(self.proc)
        proc, base, token = self.box.start_server()
        self.assertEqual((base.rsplit(":", 1)[1], token), (port, self.api.token))
        mode = oct(os.stat(os.path.join(self.box.state, ".dashboard.json")).st_mode & 0o777)
        self.assertEqual(mode, "0o600")

    def test_chip_after_one_failed_cycle_and_recent_stays_clean(self):
        self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.box.repo("acme/api", lambda r: r.update(error="gh: Server Error (HTTP 500)"))
        self.box.repo("acme/web", lambda r: r.update(error="error connecting to api.github.com"))   # down
        self.box.run(["/usr/bin/python3", os.path.join(os.path.dirname(TESTS), "bin", "pr-watchd.py")])
        d = self.api.status()
        self.assertEqual(d["health"]["level"], "amber", d["health"])
        self.assertEqual(d["health"]["text"], "GitHub error in api, web")
        for item in d["timeline"]:
            self.assertRegex(item["at"], r"^\d{4}-\d\d-\d\dT")
        self.assertTrue(any(item["short"] == "api: watch failed" for item in d["timeline"]), d["timeline"][:3])

    def test_last_good_cards_survive_a_restart(self):
        self.box.stop(self.proc)
        self.box.hosts(lambda h: h["github.com"].update(state="down"))
        proc, base, token = self.box.start_server()
        d = Client(base, token).status()
        counts = {r["name"]: (len(r["prs"]), r["stale"], r["errorKind"]) for r in d["repos"]}
        self.assertEqual(counts, {"api": (5, True, "down"), "web": (3, True, "down")})
        self.assertEqual(d["github"]["kind"], "down")
        self.assertIsNotNone(d["github"]["asOf"])
        mode = oct(os.stat(os.path.join(self.box.state, "dashboard-cards.json")).st_mode & 0o777)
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
        [record] = [r for message, r in errors(self.box).items() if message.startswith("web: GitHub read failed: ")]
        self.assertEqual((record["source"], record["severity"], record["link"]), ("dashboard", "warning",
                                                                                  "https://www.githubstatus.com"))
        self.assertEqual(self.api.status()["errors"], {"open": 1, "worst": "warning"}, "the Errors button's badge")

    def test_errors_are_listed_newest_first_and_acknowledged(self):
        state = self.box.state
        prwatch.report("updates", "warning", "Update check failed: no network", state_dir=state, at="2026-09-26T10:00:00Z")
        prwatch.report("watcher", "critical", "web block failed: gh is logged in as someone", state_dir=state,
                       fix_hint="Set Your login.", at="2026-09-26T10:05:00Z")
        prwatch.report("settings", "error", "Settings save failed: disk full", state_dir=state, at="2026-09-26T10:02:00Z")
        code, answer = self.api.call("/api/errors")
        self.assertEqual(code, 200)
        self.assertEqual([r["source"] for r in answer["errors"]], ["watcher", "settings", "updates"], "newest first")
        self.assertEqual(answer["errors"][0]["text"], "[critical] watcher: web block failed: gh is logged in as someone\n"
                         "once, first seen 2026-09-26T10:05:00Z, last seen 2026-09-26T10:05:00Z\nFix: Set Your login.")
        self.assertEqual((answer["summary"], answer["path"]), ({"open": 3, "worst": "critical"},
                                                               os.path.join(state, "errors.log")))
        self.assertEqual(self.api.status()["errors"], {"open": 3, "worst": "critical"})
        code, answer = self.api.call("/api/errors/acknowledge", {"ids": [answer["errors"][0]["id"]]})
        self.assertEqual((code, answer["message"], answer["summary"]), (200, "Acknowledged 1 error", {"open": 2, "worst": "error"}))
        self.assertTrue(answer["errors"][0]["acknowledged"])
        code, answer = self.api.call("/api/errors/acknowledge", {"all": True})
        self.assertEqual((code, answer["message"], answer["summary"]), (200, "Acknowledged 2 errors", {"open": 0, "worst": None}))
        self.assertTrue(all(r["acknowledged"] and r["acknowledgedAt"] for r in prwatch.read_errors(state)))
        code, answer = self.api.call("/api/errors/acknowledge", {"all": True})
        self.assertEqual((code, answer["message"]), (200, "Nothing to acknowledge"))
        for wrong in ({}, {"ids": "abc"}, {"ids": [1]}):
            self.assertEqual(self.api.call("/api/errors/acknowledge", wrong)[0], 400, wrong)

    def test_a_settings_save_that_breaks_is_an_error(self):
        _, saved = self.api.call("/api/config")
        os.makedirs(self.box.config + ".bak.tmp")          # the backup cannot be written
        code, answer = self.api.call("/api/config", {"config": saved["config"]})
        self.assertEqual(code, 400)
        self.assertIn("Is a directory", answer["errors"]["_"])
        [record] = [r for message, r in errors(self.box).items() if message.startswith("Settings save failed: ")]
        self.assertEqual((record["source"], record["severity"]), ("settings", "error"))
        self.assertIn("Traceback", record["detail"])
        self.assertIn("Save again", record["fixHint"])


class Reload(unittest.TestCase):
    def test_a_new_interval_keeps_the_fake_gh_first_in_the_job(self):
        with Sandbox() as box:
            box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            proc, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            api = Client(base, token)
            _, saved = api.call("/api/config")
            code, answer = api.call("/api/config", {"config": dict(saved["config"], check_interval=90)})
            self.assertEqual(code, 200, answer)
            self.assertIn("watcher reloaded", " ".join(answer["applied"]))
            path = os.path.join(box.home, "Library", "LaunchAgents", f"test.pr-watch.{box.id}.plist")
            with open(path, "rb") as source:
                job = plistlib.load(source)
            self.assertEqual(job["StartInterval"], 90)
            self.assertTrue(job["EnvironmentVariables"]["PATH"].startswith(os.path.join(os.path.dirname(TESTS), "tests", "fake-gh") + ":"),
                            job["EnvironmentVariables"]["PATH"])


class IntervalPresets(unittest.TestCase):
    """The header's 1m 5m 15m 30m 1h: config.json, then the LaunchAgent rewritten and reloaded (fake launchctl)."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        installed = self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        proc, base, token = self.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.api = Client(base, token)
        self.plist = os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist")

    def job(self):
        with open(self.plist, "rb") as source:
            return plistlib.load(source)

    def saved(self):
        with open(self.box.config) as source:
            return json.load(source)["check_interval"]

    def reloads(self, since):
        return [call[0] for call in self.box.launchctl()[since:] if call[0] in ("bootout", "bootstrap")]

    def test_a_preset_rewrites_and_reloads_the_watcher(self):
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, "checking every 5 min"), answer)
        self.assertEqual(self.reloads(before), ["bootout", "bootstrap"])
        self.assertEqual((self.job()["StartInterval"], self.saved()), (300, 300))
        self.assertTrue(self.job()["EnvironmentVariables"]["PATH"].startswith(os.path.join(os.path.dirname(TESTS), "tests", "fake-gh") + ":"))
        self.assertEqual(answer["status"]["watcher"]["interval"], 300, "the countdown and the lit button follow")
        self.assertFalse(os.path.exists(self.box.config + ".bak"), "a preset is a switch: Undo keeps the last Settings save")
        before = len(self.box.launchctl())                # the same preset again: nothing to reload
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"], self.reloads(before)), (200, "checking every 5 min", []))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 3600})
        self.assertEqual((code, answer["message"], self.job()["StartInterval"]), (200, "checking every 1 h", 3600))

    def test_only_the_presets_are_taken(self):
        before = len(self.box.launchctl())
        for seconds in (120, 30, "300", True, None, "0", False, -60):
            code, answer = self.api.call("/api/action", {"action": "interval", "seconds": seconds})
            self.assertEqual(code, 400, (seconds, answer))
            self.assertIn("not a preset", answer["message"])
        self.assertEqual((self.saved(), self.job()["StartInterval"], self.reloads(before)), (60, 60, []))

    def test_manual_takes_the_schedule_away_and_a_preset_brings_it_back(self):
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 0})
        self.assertEqual((code, answer["message"]), (200, "manual checking"), answer)
        self.assertEqual(self.reloads(before), ["bootout", "bootstrap"])
        job = self.job()
        self.assertEqual((job["StartInterval"], job["RunAtLoad"], self.saved()), (300, False, 0),
                         "no check at load, and starts every 5 min that only look for updates: only Check now checks")
        w = answer["status"]["watcher"]
        self.assertEqual((w["interval"], w["running"]), (0, True), "loaded, the hand lit, no countdown")
        before = len(self.box.launchctl())                # Manual again: nothing to reload
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 0})
        self.assertEqual((code, answer["message"], self.reloads(before)), (200, "manual checking", []))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, "checking every 5 min"), answer)
        self.assertEqual((self.job()["StartInterval"], self.job()["RunAtLoad"]), (300, True))
        _, saved = self.api.call("/api/config")          # Settings: 0 is Manual, 10 is still too short
        for every, error in ((0, None), (10, "0 (manual) or at least 30 seconds")):
            code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=every), "check": True})
            self.assertEqual(answer["errors"].get("check_interval"), error, answer["errors"])
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=0)})
        self.assertEqual(code, 200, answer)
        self.assertIn(f"watcher reloaded (test.pr-watch.{self.box.id}, manual)", answer["applied"])
        self.assertEqual((self.reloads(before), self.job()["RunAtLoad"], self.saved()), (["bootout", "bootstrap"], False, 0))

    def test_paused_until_resume_reloads_at_once_and_checks_once_you_resume(self):
        """A paused watcher stays loaded (updates go on), so a new interval reloads it at once; the pause stays."""
        code, answer = self.api.call("/api/action", {"action": "pause"})
        self.assertEqual(code, 200, answer)
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 900})
        self.assertEqual((code, answer["message"]), (200, "checking every 15 min once you resume"), answer)
        self.assertEqual((self.job()["StartInterval"], self.reloads(before)), (900, ["bootout", "bootstrap"]))
        self.assertIsNotNone(self.api.status()["watcher"]["paused"])

    def test_a_pause_from_before_is_named_and_a_preset_loads_it_again(self):
        """The pause of an older version took the watcher out of launchd and disabled it, and an update by hand (git
        pull, a new app) leaves it so: nothing runs, not even an update. The chip and the setup say it is not loaded;
        a preset (or a Settings save) enables and loads it again, still paused."""
        self.assertEqual(self.api.call("/api/action", {"action": "pause"})[0], 200)
        for step in ("bootout", "disable"):
            self.box.run([self.box.env["PR_WATCH_LAUNCHCTL"], step, f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"])
        health = self.api.status()["health"]
        self.assertEqual((health["kind"], health["level"]), ("paused", "amber"))
        self.assertTrue(health["detail"].endswith("The watcher is not loaded, so no update runs either: press Resume."),
                        health)
        _, state = self.api.call("/api/setup/state")
        [watcher] = [entry for entry in state["checks"] if entry["key"] == "watcher"]
        self.assertEqual((watcher["state"], watcher["text"], watcher["action"]),
                         ("missing", f"watcher not loaded (test.pr-watch.{self.box.id}), paused", "install"))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 900})
        self.assertEqual((code, answer["message"]), (200, "checking every 15 min once you resume"), answer)
        w = answer["status"]["watcher"]
        self.assertEqual((w["running"], answer["status"]["health"]["level"]), (True, "grey"))
        self.assertIsNotNone(w["paused"])

    def test_a_watcher_that_does_not_load_is_a_critical_error(self):
        refused = os.path.join(self.box.fake, "launchd", f"test.pr-watch.{self.box.id}.refused")
        open(refused, "w").close()
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (400, "watcher not reloaded: launchctl bootstrap failed: Bootstrap "
                                                          "failed: 5: Input/output error"), answer)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["severity"], record["message"]),
                         ("background job", "critical", "The watcher is not loaded: launchctl bootstrap failed: "
                                                        "Bootstrap failed: 5: Input/output error"))
        self.assertIn("Resume", record["fixHint"])
        _, saved = self.api.call("/api/config")             # a Settings save that reloads it fails the same way
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=900)})
        self.assertEqual(code, 400, answer)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["count"]), ("background job", 2), "one record, not a second one")
        os.remove(refused)
        code, answer = self.api.call("/api/action", {"action": "resume"})   # launchd takes it again: Resume loads it
        self.assertEqual(code, 200, answer)
        self.assertEqual(answer["status"]["errors"], {"open": 1, "worst": "critical"}, "the badge stays until acknowledged")

    def test_check_now_and_resume_that_launchctl_refuses_are_errors(self):
        job = self.job()
        job["EnvironmentVariables"]["PATH"] = "/usr/bin:/bin"     # no fake gh on it: the fake launchctl refuses it
        with open(self.plist, "wb") as out:
            plistlib.dump(job, out)
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(code, 409, answer)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")),
                         "no flag left behind: in Manual the next start would check PRs by itself")
        self.assertEqual(self.api.call("/api/action", {"action": "pause"})[0], 200)
        self.box.run([self.box.env["PR_WATCH_LAUNCHCTL"], "bootout", f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"])
        code, answer = self.api.call("/api/action", {"action": "resume"})   # not loaded: Resume loads it, refused
        self.assertEqual(code, 500, answer)
        self.assertEqual(sorted((r["source"], r["message"].split(": fake launchctl: ")[0]) for r in errors(self.box).values()),
                         [("background job", "Check now failed: Could not start a check"),
                          ("background job", "Resume: Could not start the watcher")])

    def elsewhere(self):
        """The LaunchAgent as the desktop app next to this checkout wrote it. Returns that copy's folder."""
        other = os.path.join(self.box.home, "Applications", "PR Watch.app", "Contents", "Resources", "pr-watch")
        job = self.job()
        job["ProgramArguments"][-1] = os.path.join(other, "bin", "pr-watchd.py")
        with open(self.plist, "wb") as out:
            plistlib.dump(job, out)
        return other

    def test_a_watcher_installed_from_another_copy_is_named_and_brought_here(self):
        """The LaunchAgent runs another copy (here the desktop app's): the dashboard, the setup and install.sh say
        so; Run it from here (take-watcher) and install.sh rewrite it for this copy and reload it."""
        other = self.elsewhere()
        away = self.api.status()["watcher"]["elsewhere"]
        self.assertEqual((away["where"], away["repoDir"], away["config"]),
                         (os.path.join(self.box.home, "Applications", "PR Watch.app"), other, self.box.config))
        _, state = self.api.call("/api/setup/state")
        [watcher] = [entry for entry in state["checks"] if entry["key"] == "watcher"]
        self.assertEqual((state["watcherElsewhere"]["where"], watcher["state"], watcher["action"]),
                         (away["where"], "missing", "install"))
        self.assertEqual(watcher["text"], f"watcher runs {away['where']}, not this copy (test.pr-watch.{self.box.id})")
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "take-watcher"})
        self.assertEqual((code, answer["message"]), (200, f"the watcher runs this copy now: watcher reloaded "
                                                          f"(test.pr-watch.{self.box.id}, every 60 s)"), answer)
        self.assertEqual(self.reloads(before), ["bootout", "bootstrap"])
        self.assertEqual(self.job()["ProgramArguments"][-1], os.path.join(REPO, "bin", "pr-watchd.py"))
        self.assertIsNone(answer["status"]["watcher"]["elsewhere"])
        self.elsewhere()
        installed = self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertIn(f"the watcher runs {away['where']} now: this install moves it here, and that copy stops checking",
                      installed.stdout)
        self.assertEqual(self.job()["ProgramArguments"][-1], os.path.join(REPO, "bin", "pr-watchd.py"))

    def test_run_it_from_here_that_fails_is_in_the_errors_panel(self):
        """A LaunchAgents folder it cannot write: Run it from here says why, and the Errors panel has it with what to
        do (a watcher that does not load is the critical error of reload_agent instead, not a second record)."""
        self.elsewhere()
        agents = os.path.dirname(self.plist)
        os.chmod(agents, 0o555)
        self.addCleanup(os.chmod, agents, 0o755)
        code, answer = self.api.call("/api/action", {"action": "take-watcher"})
        self.assertEqual(code, 500, answer)
        self.assertTrue(answer["message"].startswith("watcher not moved: [Errno 13] Permission denied"), answer)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["severity"]), ("background job", "error"))
        self.assertTrue(record["message"].startswith("Run it from here failed: [Errno 13] Permission denied"), record)
        self.assertIn("Press Run it from here again", record["fixHint"])
        os.chmod(agents, 0o755)
        self.elsewhere()
        open(os.path.join(self.box.fake, "launchd", f"test.pr-watch.{self.box.id}.refused"), "w").close()
        code, answer = self.api.call("/api/action", {"action": "take-watcher"})
        self.assertEqual(code, 500, answer)
        self.assertEqual(sorted((r["source"], r["severity"]) for r in errors(self.box).values()),
                         [("background job", "critical"), ("background job", "error")])

    def test_a_watcher_of_another_copy_stays_there(self):
        """A preset or a Settings save here changes this copy's config.json, never the LaunchAgent that runs
        another copy: only Run it from here and install.sh move the watcher."""
        self.elsewhere()
        job, before = self.job(), len(self.box.launchctl())
        left = (f"watcher runs {os.path.join(self.box.home, 'Applications', 'PR Watch.app')}: left there; "
                "Run it from here moves it")
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, f"checking every 5 min saved here; {left}"), answer)
        _, saved = self.api.call("/api/config")
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=900)})
        self.assertEqual((code, answer["applied"][-1]), (200, left), answer)
        self.assertEqual((self.job(), self.reloads(before), self.saved()), (job, [], 900))

    def test_not_installed_only_saves_the_config(self):
        os.remove(self.plist)
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 1800})
        self.assertEqual((code, answer["message"]), (200, "checking every 30 min once the watcher is installed"), answer)
        self.assertEqual((self.saved(), self.reloads(before)), (1800, []))


class Manual(unittest.TestCase):
    def test_only_check_now_checks_and_pause_still_stops_it(self):
        """Manual (check_interval 0): the install loads the watcher and starts no check; Check now does one, with
        the Stale-main guard in it; Pause refuses Check now as it does on a schedule; Resume starts no check."""
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(check_interval=0, repos=[{"repo": "acme/api", "name": "api", "blocker": True},
                                                                          {"repo": "acme/web", "name": "web", "blocker": True}]))
            installed = box.run(["./install.sh", "--no-app"])
            self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
            proc, base, token = box.start_server()
            api = Client(base, token)
            w = api.status()["watcher"]
            self.assertEqual((w["interval"], w["running"], w["lastCheck"], box.jobs()), (0, True, None, []))
            code, answer = api.call("/api/action", {"action": "run"})
            self.assertEqual(code, 200, answer)
            self.assertIn("web #77 held: checks ran on old main", answer["message"])
            self.assertEqual(len(box.jobs()), 1)
            held = answer["status"]["held"]
            self.assertGreater(held, 0)
            self.assertEqual(api.call("/api/setup/state")[1]["held"], held, "the setup page warns about the same holds")
            self.assertEqual(api.call("/api/action", {"action": "pause"})[0], 200)
            code, answer = api.call("/api/action", {"action": "run"})
            self.assertEqual((code, answer["message"]), (409, "Resume first"))
            code, answer = api.call("/api/action", {"action": "resume"})
            self.assertEqual((code, answer["message"]), (200, "Watcher on, manual: checks only when you press Check now"))
            self.assertEqual(len(box.jobs()), 1, "Resume started no check")
            self.assertEqual(answer["status"]["health"]["level"], "green", answer["status"]["health"])


class WorkingHours(unittest.TestCase):
    """auto_review.hours in the status and the fields next to the Automatic review switch (action "hours"), on a
    clock the test moves (PR_WATCH_NOW, a file the server reads) in one time zone (TZ)."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.edit_config(lambda c: c["auto_review"].update(hours={"from": "08:00", "to": "19:00"}))
        self.clock = os.path.join(self.box.tmp, "now")
        self.now("2026-09-25T12:30:00Z")                  # 21:30 in Tokyo
        proc, base, token = self.box.start_server(env={"PR_WATCH_NOW": self.clock, "TZ": "Asia/Tokyo"})
        self.api = Client(base, token)

    def now(self, moment):
        with open(self.clock, "w") as out:
            out.write(moment)

    def saved(self):
        with open(self.box.config) as source:
            return json.load(source)["auto_review"]

    def test_the_status_says_active_or_paused_and_each_card_why(self):
        data = self.api.status()
        self.assertEqual(data["autoReview"]["hours"], {"from": "08:00", "to": "19:00", "window": "08:00–19:00",
                                                       "active": False, "text": "paused until 08:00 tomorrow"})
        self.assertEqual(pr(data, "api", 215)["review"], {"auto": False, "text": "notify only (outside 08:00–19:00)"})
        self.now("2026-09-25T22:59:00Z")                  # 07:59 the next day
        data = self.api.call("/api/status")[1]
        self.assertEqual(data["autoReview"]["hours"]["text"], "paused until 08:00")
        self.now("2026-09-25T23:00:00Z")
        data = self.api.call("/api/status")[1]
        self.assertEqual(data["autoReview"]["hours"]["text"], "active now")
        self.assertEqual(pr(data, "api", 215)["review"], {"auto": True, "text": "auto"})

    def test_the_fields_next_to_the_switch_save_and_refuse_a_wrong_time(self):
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "20:00", "to": "7:00"})
        self.assertEqual((code, answer["message"]), (200, "Automatic review hours: 20:00–07:00 (active now)"), answer)
        self.assertEqual(self.saved(), {"enabled": True, "max_lines": 400, "max_per_day": None, "background": False,
                                        "hours": {"from": "20:00", "to": "07:00"}}, "the rest of auto_review is kept")
        self.assertEqual(answer["status"]["autoReview"]["hours"]["text"], "active now", "the page shows it at once")
        self.assertFalse(os.path.exists(self.box.config + ".bak"), "like a switch: Undo keeps the last Settings save")
        for start, end in (("25:00", "19:00"), ("08:00", "7pm"), ("8", "19:00"), (None, 800)):
            code, answer = self.api.call("/api/action", {"action": "hours", "from": start, "to": end})
            self.assertEqual(code, 400, answer)
            self.assertRegex(answer["message"], r"^Not saved: \S+ is not a time of day, 24 h \(HH:MM, e\.g\. 08:00\)$")
        self.assertEqual(self.saved()["hours"], {"from": "20:00", "to": "07:00"}, "nothing written")
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "", "to": " "})
        self.assertEqual((code, answer["message"]), (200, "Automatic review hours: 08:00–19:00 (paused until 08:00 tomorrow)"),
                         "an empty field takes its default, as in Settings")
        self.assertEqual(self.saved()["hours"], {"from": "08:00", "to": "19:00"})
        self.assertEqual(self.api.call("/api/action", {"action": "auto-review-off"})[0], 200)
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "08:00", "to": "22:00"})
        self.assertEqual((code, answer["message"]), (200, "Automatic review hours: 08:00–22:00 (automatic review is off)"),
                         "not 'active now' while nothing runs")


class TeamPresets(unittest.TestCase):
    """GET /api/presets and the preview that Apply shows first, with the test presets (tests/fixtures/presets.json),
    never the built-in file. The merged config is then saved the normal way."""

    def test_no_file_no_presets(self):
        with Sandbox() as box:
            proc, base, token = box.start_server()
            api = Client(base, token)
            self.assertEqual(api.call("/api/presets"), (200, {
                "host": None, "org": None, "presets": [], "hidden": [], "error": None,
                "local": {"path": os.path.join(box.state, "presets.json"), "error": None}}))
            self.assertEqual(api.call("/api/presets", token=False)[0], 403)
            self.assertEqual(errors(box), {}, "no file is not an error")
            code, answer = api.call("/api/presets/preview", {"title": "Rockets"})
            self.assertEqual((code, answer["message"]), (400, "no team preset called Rockets"))
            [record] = errors(box).values()                 # a failing preview is in the Errors panel too
            self.assertEqual((record["source"], record["severity"], record["message"]),
                             ("team presets", "warning", "Preset preview failed: no team preset called Rockets"))
            self.assertIn("Reload the page", record["fixHint"])

    def test_a_preview_that_breaks_is_an_error(self):
        with Sandbox() as box:
            box.presets()
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, answer = api.call("/api/presets/preview", {"title": "Rockets", "config": {"repos": [], "auto_review": "x"}})
            self.assertEqual((code, answer["ok"]), (400, False), answer)
            self.assertTrue(answer["message"].startswith("preset not applied: "), answer["message"])
            [record] = errors(box).values()
            self.assertEqual((record["source"], record["severity"]), ("team presets", "error"))
            self.assertTrue(record["message"].startswith("Preset preview failed: "), record["message"])
            self.assertIn("Traceback", record["detail"])
            self.assertIn("Nothing was saved", record["fixHint"])

    def test_the_preview_writes_nothing_and_the_save_lists_the_holds_first(self):
        with Sandbox() as box:
            box.presets()
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, found = api.call("/api/presets")
            self.assertEqual((code, found["host"], [p["title"] for p in found["presets"]]), (200, "github.com", ["Rockets", "Moons"]))
            self.assertEqual(found["presets"][0]["repos"][2]["evidence"], "CODEOWNERS: * @acme/rockets")
            before = box.read("config.json")
            code, answer = api.call("/api/presets/preview", {"title": "rockets"})   # no config sent: the saved one
            self.assertEqual(code, 200, answer)
            changes = answer["changes"]
            self.assertEqual(([e["name"] for e in changes["added"]], changes["same"], changes["kept"]), (["jobs"], ["api"], []))
            self.assertEqual(changes["changed"][0]["what"], ["Stale-main guard off → on", "automatic review on → off"])
            self.assertEqual([s["what"] for s in changes["settings"]], ["Automatic review hours", "Check every", "Jira team"])
            self.assertEqual(box.read("config.json"), before, "a preview writes nothing")
            code, saved = api.call("/api/config", {"config": answer["config"]})
            self.assertEqual((code, saved.get("needsGuard"), saved["guard"]["repos"]), (400, True, ["web", "jobs"]))
            self.assertEqual(box.read("config.json"), before, "nothing saved before the guard's list is confirmed")
            code, saved = api.call("/api/config", {"config": answer["config"], "guardConfirmed": ["web", "jobs"]})
            self.assertEqual(code, 200, saved)
            with open(box.config) as current:
                config = json.load(current)
            self.assertEqual([(r["name"], r["blocker"], r.get("auto_review", True)) for r in config["repos"]],
                             [("api", True, True), ("web", True, False), ("jobs", True, True)])
            self.assertEqual((config["check_interval"], config["auto_review"]["hours"], config["jira_team"]),
                             (300, {"from": "09:00", "to": "17:00"}, "ACME-Rockets"))
            self.assertEqual(box.mutations(), [], "nothing posted on GitHub")

    def test_a_wrong_file_says_why(self):
        with Sandbox() as box:
            with open(box.env["PR_WATCH_PRESETS"], "w") as out:
                json.dump({"host": "github.com", "presets": [{"title": "Rockets", "repos": [
                    {"repo": "acme/api", "name": "api", "blocker": True, "auto_review": True, "evidence": ""}]}]}, out)
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, found = api.call("/api/presets")
            self.assertEqual((found["presets"], found["error"]), ([], "presets.json: Rockets: acme/api: no evidence"))
            [record] = errors(box).values()                 # the page says why, and so does the Errors panel
            self.assertEqual((record["source"], record["severity"], record["message"]),
                             ("team presets", "warning", "Team presets not shown: presets.json: Rockets: acme/api: no evidence"))
            self.assertIn(box.env["PR_WATCH_PRESETS"], record["fixHint"])
            code, answer = api.call("/api/presets/preview", {"title": "Rockets"})
            self.assertEqual((code, answer["message"]), (400, "presets.json: Rockets: acme/api: no evidence"))
            [record] = errors(box).values()
            self.assertEqual(record["count"], 2, "the same error counted, not a second one")
            with open(box.env["PR_WATCH_PRESETS"], "w") as out:
                out.write("{not json")
            code, found = api.call("/api/presets")
            self.assertTrue(found["error"].startswith("presets.json: not readable ("), found["error"])
            self.assertIn("Team presets not shown: " + found["error"], errors(box))


class PresetManager(unittest.TestCase):
    """Settings' Team presets…: your own presets in <state_dir>/presets.json (new, edit, delete), the built-in ones
    only hidden and restored there; the built-in file (tests/fixtures/presets.json, copied) never changes."""
    SUNS = {"title": "Suns", "host": "", "jira_team": "ACME-Suns", "hours": {"from": "", "to": ""}, "check_interval": "",
            "repos": [{"repo": "acme/api", "name": "", "host": "", "blocker": True, "auto_review": False, "evidence": ""},
                      {"repo": "corp/one", "name": "one", "host": "ghe.example.com", "blocker": False, "auto_review": True,
                       "evidence": "The team's own list"}]}

    def start(self, box):
        box.presets()
        with open(box.env["PR_WATCH_PRESETS"], "rb") as source:
            self.built_in = source.read()
        proc, base, token = box.start_server()
        return Client(base, token)

    def untouched(self, box):
        with open(box.env["PR_WATCH_PRESETS"], "rb") as source:
            self.assertEqual(source.read(), self.built_in, "the built-in file is never written")

    def titles(self, answer):
        return [(preset["title"], preset["builtIn"]) for preset in answer["presets"]]

    def test_yours_are_made_changed_and_deleted_through_the_api(self):
        with Sandbox() as box:
            api = self.start(box)
            for path in ("/api/presets/save", "/api/presets/delete", "/api/presets/restore"):
                self.assertEqual(api.call(path, {"title": "Moons"}, token=False)[0], 403, path)
            code, found = api.call("/api/presets")
            self.assertEqual((code, self.titles(found)), (200, [("Rockets", True), ("Moons", True)]))
            code, answer = api.call("/api/presets/save", {"title": "", "preset": self.SUNS})
            self.assertEqual((code, answer["message"]), (200, "Saved Suns"), answer)
            self.assertEqual(self.titles(answer), [("Suns", False), ("Rockets", True), ("Moons", True)], "yours first")
            self.assertEqual(answer["presets"][0], {"title": "Suns", "host": "github.com", "jira_team": "ACME-Suns",
                                                    "builtIn": False, "repos": [
                {"repo": "acme/api", "name": "api", "blocker": True, "auto_review": False, "evidence": ""},
                {"repo": "corp/one", "name": "one", "host": "ghe.example.com", "blocker": False, "auto_review": True,
                 "evidence": "The team's own list"}]})
            with open(os.path.join(box.state, "presets.json")) as saved:
                self.assertEqual([preset["title"] for preset in json.load(saved)["presets"]], ["Suns"])
            before = box.state_file("presets.json")          # wrong: said per field, and nothing is written
            wrong = dict(self.SUNS, title="moons", hours={"from": "25:00", "to": "17:00"}, check_interval="10",
                         repos=[dict(self.SUNS["repos"][0], repo="api")])
            code, answer = api.call("/api/presets/save", {"title": "", "preset": wrong})
            self.assertEqual((code, answer["ok"], answer["errors"]), (400, False, {
                "title": "a built-in preset has this title", "repos.0": "not owner/name",
                "hours": "from and to, a time of day, 24 h (HH:MM, e.g. 08:00)",
                "check_interval": "0 (manual) or at least 30 seconds"}))
            self.assertEqual(box.state_file("presets.json"), before)
            rockets = found["presets"][0]                     # Duplicate: a built-in one saved as one of yours
            code, answer = api.call("/api/presets/save", {"title": "", "preset": dict(rockets, title="Rockets copy")})
            self.assertEqual(code, 200, answer)
            self.assertEqual([entry["evidence"] for entry in answer["presets"][1]["repos"]],
                             [entry["evidence"] for entry in rockets["repos"]])
            self.assertEqual(answer["presets"][1]["hours"], {"from": "09:00", "to": "17:00"})
            suns = answer["presets"][0]                       # as a page loaded it
            code, answer = api.call("/api/presets/save", {"title": "suns", "base": suns,
                                                          "preset": dict(self.SUNS, title="Stars", check_interval=300)})
            self.assertEqual((code, self.titles(answer)[:2]), (200, [("Stars", False), ("Rockets copy", False)]),
                             "renamed in its place")
            stars = answer["presets"][0]                      # two tabs open it; one saves, then the other
            code, answer = api.call("/api/presets/save", {"title": "Stars", "base": stars,
                                                          "preset": dict(stars, check_interval=600)})
            self.assertEqual(code, 200, answer)
            before = box.state_file("presets.json")
            mine = dict(stars, jira_team="ACME-Stars")
            code, answer = api.call("/api/presets/save", {"title": "Stars", "base": stars, "preset": mine})
            self.assertEqual((code, answer["conflict"], answer["message"]),
                             (409, "changed", "Stars changed in another tab since you opened it"))
            self.assertEqual(box.state_file("presets.json"), before, "the other tab's change is not lost unasked")
            code, answer = api.call("/api/presets/save", {"title": "Stars", "preset": mine})   # Save mine over it
            self.assertEqual((code, answer["presets"][0]["jira_team"], answer["presets"][0]["check_interval"]),
                             (200, "ACME-Stars", 300))
            code, answer = api.call("/api/presets/save", {"title": "Stars", "preset": dict(self.SUNS, title="rockets COPY")})
            self.assertEqual((code, answer["errors"]), (400, {"title": "another preset of yours has this title"}))
            code, answer = api.call("/api/presets/preview", {"title": "stars"})   # applying one of yours
            self.assertEqual(code, 200, answer)
            changes = answer["changes"]
            self.assertEqual([(entry["name"], entry["host"]) for entry in changes["added"]], [("one", "ghe.example.com")])
            self.assertEqual([(entry["name"], entry["what"]) for entry in changes["changed"]],
                             [("api", ["automatic review on → off"])])
            self.assertEqual((changes["kept"], changes["settings"]), (["web"], [
                {"what": "Check every", "from": "1 min", "to": "5 min"}, {"what": "Jira team", "from": "none", "to": "ACME-Stars"}]))
            code, answer = api.call("/api/presets/delete", {"title": "Rockets copy"})
            self.assertEqual((code, answer["message"], self.titles(answer)),
                             (200, "Deleted Rockets copy", [("Stars", False), ("Rockets", True), ("Moons", True)]))
            self.assertEqual(errors(box), {}, "nothing failed so far")
            code, answer = api.call("/api/presets/delete", {"title": "Rockets copy"})   # gone meanwhile (another tab)
            self.assertEqual((code, answer["message"]), (400, "no team preset called Rockets copy"))
            self.assertEqual(list(errors(box)), ["Preset not deleted: no team preset called Rockets copy"])
            before = box.state_file("presets.json")          # saved from a tab that still has it: Save as new then
            code, answer = api.call("/api/presets/save", {"title": "Rockets copy", "preset": self.SUNS})
            self.assertEqual((code, answer["conflict"], answer["message"]),
                             (409, "gone", "no team preset called Rockets copy"))
            self.assertEqual(box.state_file("presets.json"), before)
            self.assertEqual(errors(box)["Preset not saved: no team preset called Rockets copy"]["severity"], "warning")
            self.assertEqual(len(errors(box)), 2)
            self.assertNotIn("presets.json.tmp", os.listdir(box.state), "written whole, then put in place")
            self.untouched(box)
            self.assertEqual(box.mutations(), [], "nothing posted on GitHub")

    def test_a_built_in_one_is_hidden_and_restored(self):
        with Sandbox() as box:
            api = self.start(box)
            code, answer = api.call("/api/presets/delete", {"title": "moons"})
            self.assertEqual((code, answer["message"], self.titles(answer), answer["hidden"]),
                             (200, "Hid Moons: Restore built-ins brings it back", [("Rockets", True)], ["Moons"]))
            with open(os.path.join(box.state, "presets.json")) as saved:
                self.assertEqual(json.load(saved)["hidden"], ["Moons"])
            code, answer = api.call("/api/presets/preview", {"title": "Moons"})
            self.assertEqual((code, answer["message"]), (400, "no team preset called Moons"), "not offered while hidden")
            code, answer = api.call("/api/presets/restore", {})
            self.assertEqual((code, answer["message"], self.titles(answer), answer["hidden"]),
                             (200, "Back: Moons", [("Rockets", True), ("Moons", True)], []))
            self.assertEqual(api.call("/api/presets/restore", {})[1]["message"], "No built-in preset was hidden")
            with open(os.path.join(box.state, "presets.json"), "w") as out:   # a release brings a built-in one
                json.dump({"presets": [{"title": "Moons", "host": "github.com", "repos": [   # with the title of yours
                    {"repo": "acme/web", "name": "web", "blocker": True, "auto_review": True}]}], "hidden": []}, out)
            code, found = api.call("/api/presets")
            self.assertEqual(self.titles(found), [("Moons", False), ("Rockets", True)], "yours wins")
            code, answer = api.call("/api/presets/save", {"title": "Moons", "base": found["presets"][0],
                                                          "preset": dict(found["presets"][0], check_interval=300)})
            self.assertEqual((code, answer["message"]), (200, "Saved Moons"), "still yours to change")
            code, answer = api.call("/api/presets/save", {"title": "", "preset": dict(found["presets"][0], title="Rockets")})
            self.assertEqual((code, answer["errors"]), (400, {"title": "a built-in preset has this title"}))
            self.untouched(box)

    def test_a_broken_file_of_yours_is_kept_aside_by_the_next_change(self):
        with Sandbox() as box:
            api = self.start(box)
            path = os.path.join(box.state, "presets.json")
            with open(path, "w") as out:
                json.dump({"presets": [{"title": "X", "repos": []}]}, out)
            code, found = api.call("/api/presets")
            self.assertEqual((self.titles(found), found["local"]["error"]), ([("Rockets", True), ("Moons", True)],
                             "presets.json: X: host: a host name, e.g. github.com; X: no repos"), "the built-in ones still work")
            with open(path, "w") as out:
                out.write("{not json")
            code, found = api.call("/api/presets")
            self.assertTrue(found["local"]["error"].startswith("presets.json: not readable ("), found["local"])
            record = errors(box)["Your team presets not shown: " + found["local"]["error"]]
            self.assertEqual((record["source"], record["severity"]), ("team presets", "warning"))
            self.assertIn("presets.json.broken", record["fixHint"])
            code, answer = api.call("/api/presets/save", {"title": "", "preset": self.SUNS})
            self.assertEqual((code, answer["message"]),
                             (200, "Saved Suns. presets.json could not be read: kept as presets.json.broken"))
            self.assertEqual((box.state_file("presets.json.broken"), answer["local"]["error"]), ("{not json", None))
            self.assertEqual(self.titles(answer)[0], ("Suns", False))
            self.untouched(box)

    def test_two_changes_at_once_both_stay_and_a_failed_write_is_reported(self):
        with Sandbox() as box:
            api = self.start(box)
            titles = [f"Team {n}" for n in range(8)]
            with ThreadPoolExecutor(max_workers=8) as pool:   # each reads the file and writes it back, under the lock
                answers = list(pool.map(lambda title: api.call("/api/presets/save", {
                    "title": "", "preset": dict(self.SUNS, title=title)}), titles))
            self.assertEqual([code for code, _ in answers], [200] * 8)
            code, found = api.call("/api/presets")
            self.assertEqual(sorted(title for title, mine in self.titles(found) if not mine), titles)
            before = box.state_file("presets.json")
            os.makedirs(os.path.join(box.state, "presets.json.tmp"))   # the new file cannot be written
            code, answer = api.call("/api/presets/delete", {"title": "Team 0"})
            self.assertEqual((code, answer["ok"]), (400, False))
            self.assertTrue(answer["message"].startswith("not changed: "), answer["message"])
            [record] = errors(box).values()
            self.assertEqual((record["source"], record["severity"]), ("team presets", "error"))
            self.assertTrue(record["message"].startswith("Team presets not changed: "), record["message"])
            self.assertIn("Nothing was changed", record["fixHint"])
            self.assertEqual(box.state_file("presets.json"), before)
            self.untouched(box)


class BackgroundSessions(unittest.TestCase):
    """The review sessions the watcher started (bin/background.py) on the cards, and Stop and Close (fake tmux): api #209
    is in its pass, web #77's pass is over and its window open for questions, api #215 waits for the working hours."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        now = datetime.now(timezone.utc).replace(microsecond=0)
        self.started, self.ended = stamp(now - timedelta(minutes=2)), stamp(now - timedelta(minutes=1))
        record = {"session": "b1b2b3b4-0000-4000-8000-000000000209", "limit": 30, "stay": 30, "startedAt": self.started}
        folder = os.path.join(self.box.state, "background")
        os.makedirs(folder)
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-209": dict(record, name="pr-watch-api-209", repo="api", pr=209),
                       "pr-watch-web-77": dict(record, name="pr-watch-web-77", repo="web", pr=77, session="s-77",
                                               passEndedAt=self.ended)}, out)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "lines": 2, "why": "hours", "at": self.started}], out)
        with open(os.path.join(self.box.state, "claims", "api.209.2090000.json"), "w") as out:
            json.dump({"session": record["session"], "repo": "api", "pr": 209, "head": "2" * 40, "at": self.started}, out)
        proc, base, token = self.box.start_server()
        self.api = Client(base, token)

    def test_the_cards_show_each_session_and_what_waits(self):
        data = self.api.status()
        self.assertEqual(data["background"], {"active": True, "why": None, "failing": None, "wanted": True})
        running = pr(data, "api", 209)
        self.assertEqual((running["turn"], running["reason"], running["since"]),
                         ("reviewing", "Starting in the background", self.started), "no lock posted yet")
        self.assertEqual(running["background"], {"name": "pr-watch-api-209", "phase": "reviewing", "startedAt": self.started,
                                                 "endsAt": stamp(utc(self.started) + timedelta(minutes=30)),
                                                 "closesAt": None, "asking": None, "attach": "tmux attach -t pr-watch-api-209"})
        done = pr(data, "web", 77)
        self.assertEqual((done["turn"], done["background"]["phase"], done["background"]["closesAt"]),
                         ("author", "open", stamp(utc(self.ended) + timedelta(minutes=30))))
        self.assertEqual(pr(data, "api", 215)["queued"], {"why": "hours", "at": self.started})
        path = os.path.join(self.box.state, "background", "sessions.json")
        with open(path) as source:
            sessions = json.load(source)
        sessions["pr-watch-api-209"]["asking"] = self.ended                # no claim 3 min after its start
        with open(path, "w") as out:
            json.dump(sessions, out)
        running = pr(self.api.status(), "api", 209)
        self.assertEqual((running["reason"], running["background"]["asking"]), ("May be waiting for your answer", self.ended))
        with open(os.path.join(self.box.state, "background", "failing.json"), "w") as out:   # e.g. Claude Code logged out
            json.dump({"": {"why": "Claude Code is not logged in (claude auth login)", "since": self.ended}}, out)
        self.assertEqual(self.api.call("/api/status")[1]["background"]["failing"],
                         {"why": "Claude Code is not logged in (claude auth login)", "since": self.ended})
        os.remove(os.path.join(self.box.home, ".claude", "skills", "pr-review", "SKILL.md"))
        self.assertEqual(self.api.call("/api/status")[1]["background"],
                         {"active": False, "why": "the pr-review skill is not installed", "failing": None, "wanted": True})
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        self.assertEqual(self.api.call("/api/status")[1]["background"],
                         {"active": False, "why": "automatic review is off", "failing": None, "wanted": False})

    def test_stop_ends_the_pass_and_close_the_window(self):
        self.assertEqual(pr(self.api.status(), "api", 209)["turn"], "reviewing")
        code, answer = self.api.call("/api/action", {"action": "review-stop", "repo": "api", "pr": 209})
        self.assertEqual((code, answer["message"]), (200, "api #209: review stopped"), answer)
        self.assertEqual(os.listdir(os.path.join(self.box.state, "claims")), ["api.214.2140000.json"], "its claim released")
        self.assertIn("api PR 209: background review stopped from the dashboard", self.box.state_file("actions.log"))
        self.assertEqual(pr(answer["status"], "api", 209)["turn"], "me", "it waits for a review again")
        code, answer = self.api.call("/api/action", {"action": "review-close", "repo": "web", "pr": 77})
        self.assertEqual((code, answer["message"]), (200, "web #77: session closed"))
        self.assertEqual([args for args in self.box.tmux() if args[0] == "kill-session"],
                         [["kill-session", "-t", "=pr-watch-api-209"], ["kill-session", "-t", "=pr-watch-web-77"]])
        self.assertEqual(json.loads(self.box.state_file("background/sessions.json")), {})
        code, answer = self.api.call("/api/action", {"action": "review-close", "repo": "web", "pr": 77})
        self.assertEqual((code, answer["message"]), (400, "web #77: no background session"))
        self.assertEqual(self.api.call("/api/action", {"action": "review-stop", "repo": "web"})[1]["message"], "which PR?")

    def test_the_setup_checks_tmux_and_claude_code_and_installs_them_with_brew(self):
        missing = {"PR_WATCH_TMUX": os.path.join(self.box.home, "no-tmux"),
                   "PR_WATCH_CLAUDE": os.path.join(self.box.home, "no-claude")}
        self.box.stop(self.box.processes[-1])
        proc, base, token = self.box.start_server(env=missing)
        api = Client(base, token)
        checks = {entry["key"]: entry for entry in api.call("/api/setup/state")[1]["checks"]}
        self.assertEqual([(checks[key]["state"], checks[key]["fix"], checks[key]["action"]) for key in ("tmux", "claude")],
                         [("optional", "brew install tmux", "brew-tmux"),     # Homebrew (the fake) is there
                          ("optional", "brew install --cask claude-code", "brew-claude")])
        self.assertEqual(api.call("/api/status")[1]["background"],
                         {"active": False, "why": "tmux is not installed", "failing": None, "wanted": True})
        code, answer = api.call("/api/setup/fix", {"action": "brew-tmux"})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.box.lines("brew.log"), [["install", "tmux"]])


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
            request = {"config": config, "skills": True, "hooks": [hook_dir],
                       "jira": {"email": "me@example.com", "token": "t0k3n"}}
            code, answer = api.call("/api/setup/install", request)
            self.assertEqual(code, 400, "the guard lists what it would hold before anything is installed")
            self.assertEqual([(h["repo"], h["number"]) for h in answer["guard"]["holds"]], [("web", 77), ("web", 81)])
            self.assertFalse(os.path.exists(box.config), "nothing saved yet")
            code, answer = api.call("/api/setup/install", dict(request, guardConfirmed=answer["guard"]["repos"]))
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
            events = box.state_file("events.log").splitlines()
            self.assertEqual(len(events), 7)
            self.assertTrue(all(line.endswith("review: notify only (first look)") for line in events), events)
            self.assertEqual(box.state_file("review-count.json"), "", "the first look uses up no automatic review")

    def test_a_hook_folder_typo_stops_before_anything_is_installed(self):
        with Sandbox(config=False, seed=False) as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            _, state = api.call("/api/setup/state")
            config = dict(state["defaults"], github_host="github.com", me="octo-reviewer", state_dir=box.state,
                          label=f"test.pr-watch.{box.id}", tickets_dir=os.path.join(box.home, "t"), update_check_interval=0,
                          repos=[{"repo": "acme/api", "name": "api", "blocker": False}])
            typo = os.path.join(box.home, "code", "api-typo")
            code, answer = api.call("/api/setup/hook-preview", {"dir": typo})
            self.assertEqual((code, answer["ok"]), (400, False))
            self.assertIn("no folder", answer["status"])
            code, answer = api.call("/api/setup/install", {"config": config, "hooks": [typo]})
            self.assertEqual(code, 400)
            self.assertIn("no folder", answer["errors"]["hooks.0"])
            self.assertFalse(os.path.exists(box.config), "nothing saved")
            self.assertEqual(api.call("/api/setup/progress")[1].get("idle"), True, "install.sh never ran")

    def test_rerun_with_the_guard_off_asks_to_release(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            _, saved = api.call("/api/config")
            config = saved["config"]
            for repo in config["repos"]:
                repo["blocker"] = False
            code, answer = api.call("/api/setup/install", {"config": config})
            self.assertEqual(code, 400)
            self.assertEqual([(h["repo"], h["number"]) for h in answer["release"]["holds"]], [("web", 80)])
            code, answer = api.call("/api/setup/install", {"config": config, "releaseDecided": True, "release": ["web#80"]})
            self.assertEqual(code, 200, answer)
            job = box.wait_for(lambda: (lambda d: d if d["done"] else None)(api.call("/api/setup/progress")[1]), 120, 1)
            self.assertEqual(job["lines"][0], "released web #80")
            self.assertEqual([m["path"] for m in box.mutations() if m["method"] != "AUTH"],
                             ["repos/acme/web/pulls/80/reviews/8002/dismissals"])

    def test_uninstall_offers_to_release(self):
        with Sandbox() as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            code, answer = api.call("/api/setup/uninstall", {"preview": True})
            self.assertEqual(code, 200, answer)
            self.assertEqual([(h["repo"], h["number"]) for h in answer["holds"]], [("web", 80)])
            self.assertEqual(box.mutations(), [])
            code, answer = api.call("/api/setup/uninstall", {"release": ["web#80"]})
            self.assertEqual(code, 200, answer)
            self.assertIn("released web #80", answer["lines"])
            self.assertEqual([m["path"] for m in box.mutations()], ["repos/acme/web/pulls/80/reviews/8002/dismissals"])
            self.assertIn("web PR 80: released from the dashboard (watcher removed)", box.state_file("actions.log"))

    def test_a_failed_uninstall_is_in_the_errors_panel(self):
        with Sandbox() as box:
            agents = os.path.join(box.home, "Library", "LaunchAgents")
            plist = os.path.join(agents, f"test.pr-watch.{box.id}.plist")
            os.makedirs(agents)
            open(plist, "w").close()
            os.chmod(agents, 0o500)                          # uninstall.sh cannot remove the plist
            try:
                proc, base, token = box.start_server("--setup")
                code, answer = Client(base, token).call("/api/setup/uninstall", {"release": []})
            finally:
                os.chmod(agents, 0o700)
            self.assertEqual((code, answer["ok"]), (400, False))
            self.assertEqual(answer["lines"][-1], f"rm: {plist}: Permission denied")
            [record] = [record for record in errors(box).values() if record["source"] == "setup"]
            self.assertEqual((record["severity"], record["message"]),
                             ("error", f"Uninstall failed: rm: {plist}: Permission denied"))
            self.assertEqual(record["detail"], "\n".join(answer["lines"]))

    def test_install_with_the_guard_off_holds_nothing(self):
        with Sandbox(config=False, seed=False) as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            _, state = api.call("/api/setup/state")
            config = dict(state["defaults"], github_host="github.com", me="octo-reviewer", state_dir=box.state,
                          label=f"test.pr-watch.{box.id}", tickets_dir=os.path.join(box.home, "t"), update_check_interval=0,
                          repos=[{"repo": "acme/api", "name": "api", "blocker": False},
                                 {"repo": "acme/web", "name": "web", "blocker": False}])
            code, answer = api.call("/api/setup/install", {"config": config})
            self.assertEqual(code, 200, answer)
            job = box.wait_for(lambda: (lambda d: d if d["done"] else None)(api.call("/api/setup/progress")[1]), 120, 1)
            self.assertIn("first check OK", "\n".join(job["lines"]))
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [])

    def test_a_failed_install_is_a_setup_error(self):
        with Sandbox(config=False, seed=False) as box:
            os.makedirs(os.path.join(box.home, "Library"), exist_ok=True)
            with open(os.path.join(box.home, "Library", "LaunchAgents"), "w") as out:
                out.write("a file where the LaunchAgents folder goes: install.sh stops there\n")
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            _, state = api.call("/api/setup/state")
            config = dict(state["defaults"], github_host="github.com", me="octo-reviewer", state_dir=box.state,
                          label=f"test.pr-watch.{box.id}", tickets_dir=os.path.join(box.home, "t"), update_check_interval=0,
                          repos=[{"repo": "acme/api", "name": "api", "blocker": False}])
            code, answer = api.call("/api/setup/install", {"config": config})
            self.assertEqual(code, 200, answer)
            job = box.wait_for(lambda: (lambda d: d if d["done"] else None)(api.call("/api/setup/progress")[1]), 120, 1)
            self.assertFalse(job["ok"], job["lines"])
            [record] = errors(box).values()
            self.assertEqual((record["source"], record["severity"], record["message"]),
                             ("setup", "error", "Install failed: " + job["lines"][-1]))
            self.assertIn("LaunchAgents", record["message"])
            self.assertIn("press Install again", record["fixHint"])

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
