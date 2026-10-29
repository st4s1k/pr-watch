"""The dashboard server's API in a sandbox: a temp HOME, a temp config, the fake gh (every change it would
make on GitHub is only recorded) and the fake launchctl. An error this process reports itself is announced to a
file in its own temp folder, never on the screen."""
import fcntl
import http.client
import json
import os
import plistlib
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import unittest
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import prwatch  # noqa: E402
from readonly import ReadOnly  # noqa: E402
import permrules  # noqa: E402
from sandbox import Sandbox, set_clock  # noqa: E402


PRESETS = [{"seconds": 0, "text": "manual"}, {"seconds": 60, "text": "1 min"}, {"seconds": 300, "text": "5 min"},
           {"seconds": 900, "text": "15 min"}, {"seconds": 1800, "text": "30 min"},
           {"seconds": 3600, "text": "1 h"}]               # /api/summary: the app's PR menu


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
            return data if code == 200 and (data.get("fetchedAt") or data.get("configProblem")) else None   # the cards
                                                  # a check read; with a config.json that does not parse, no check ran
        for _ in range(120):
            data = ready()
            if data:
                return data
            time.sleep(0.5)
        raise AssertionError("status never loaded")


STAMP = "%Y-%m-%dT%H:%M:%SZ"
KINDS = ("full", "recheck", "mine_first", "mine_recheck", "description", "conflict", "checks", "channel",
         "planning", "building")                       # Model per review
MODELS_BY_DEFAULT = {kind: {"model": "default", "effort": "default"} for kind in KINDS}   # Claude Code's own


def stamp(moment):
    return moment.strftime(STAMP)


def errors(box):
    """errors.log: {message: record}."""
    return {record["message"]: record for record in prwatch.read_errors(box.state)}


def utc(text):
    return datetime.strptime(text, STAMP).replace(tzinfo=timezone.utc)


def install_plist(box):
    """The LaunchAgent's plist, as the setup writes it (not loaded yet). Returns its path."""
    label = json.loads(box.read("config.json"))["label"]
    plist = os.path.join(box.home, "Library", "LaunchAgents", label + ".plist")
    os.makedirs(os.path.dirname(plist), exist_ok=True)
    with open(plist, "wb") as out:
        plistlib.dump({"Label": label, "StartInterval": 60}, out)
    return plist


def load_plist(box, plist):
    """The fake launchctl: loaded."""
    os.makedirs(os.path.join(box.fake, "launchd"), exist_ok=True)
    with open(os.path.join(box.fake, "launchd", os.path.basename(plist)[:-len(".plist")] + ".loaded"), "w") as out:
        out.write(plist)


def checks(box, finished, started=None, repos=None):
    """The watcher's marks: health.json and .pr-watchd.done (the last check that finished), .pr-watchd.last (the last
    one started)."""
    with open(os.path.join(box.state, "health.json"), "w") as out:
        json.dump({"finishedAt": stamp(finished), "repos": repos or {}}, out)
    for name, moment in ((".pr-watchd.done", finished), (".pr-watchd.last", started or finished)):
        with open(os.path.join(box.state, name), "w") as out:
            out.write(stamp(moment) + "\n")


def pr(status, name, number):
    return next(p for r in status["repos"] if r["name"] == name for p in r["prs"] if p["number"] == number)


class Dashboard(ReadOnly):
    """One sandbox for the checks that change nothing (tests/readonly.py holds each one to it); each check that
    changes something gets a fresh one (Changes)."""

    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)                # also when the server does not start
        cls.serve()
        cls.api = Client(cls.base, cls.token)
        cls.data = cls.api.status()

    def test_needs_the_token(self):
        code, _ = self.api.call("/api/status", token=False)
        self.assertEqual(code, 403)
        for path, body in (("/api/errors", None), ("/api/errors/acknowledge", {"all": True})):
            code, answer = self.api.call(path, body, token=False)
            self.assertEqual((code, answer), (403, {"error": "forbidden"}), path)

    def test_the_font_files_need_no_token_and_nothing_else_does(self):
        """The page's @font-face cannot add the token: the four font files (public, under open licences) answer
        without it, as font/woff2, under a policy that lets the page use them. Any other address, under /fonts/ too,
        and a POST to a font still need the token."""
        for name in ("ubuntu-sans-latin-variable.woff2", "ubuntu-sans-cyrillic-variable.woff2",
                     "noto-sans-latin-variable.woff2", "noto-sans-cyrillic-variable.woff2"):
            with self.subTest(font=name), urllib.request.urlopen(f"{self.api.base}/fonts/{name}", timeout=30) as answer:
                self.assertEqual((answer.status, answer.headers["Content-Type"]), (200, "font/woff2"))
                self.assertIn("font-src 'self'", answer.headers["Content-Security-Policy"])
                self.assertEqual(answer.read()[:4], b"wOF2")
        for path, body in (("/fonts/other.woff2", None), ("/fonts/", None), ("/fonts/../config.json", None),
                           ("/api/status", None), ("/fonts/noto-sans-latin-variable.woff2", b"{}")):
            with self.subTest(path=path, post=body is not None), self.assertRaises(urllib.error.HTTPError) as refused:
                urllib.request.urlopen(urllib.request.Request(f"{self.api.base}{path}", data=body), timeout=30)
            self.assertEqual(refused.exception.code, 403)

    def test_turns_reasons_and_ages(self):
        d = self.data
        self.assertEqual(pr(d, "api", 209)["turn"], "me")
        self.assertEqual(pr(d, "api", 209)["reason"], "James Okafor replied")
        self.assertIsNone(pr(d, "api", 209)["activeAt"], "its reply's line has the check's time: no time rather than a wrong one")
        self.assertEqual(pr(d, "api", 215)["turn"], "me")
        self.assertEqual(pr(d, "api", 214)["turn"], "reviewing")
        self.assertEqual((pr(d, "api", 214)["lock"]["step"], bool(pr(d, "api", 214)["lock"]["changedAt"])), (4, True))
        self.assertEqual(pr(d, "api", 203)["turn"], "done")
        self.assertEqual(pr(d, "api", 212)["turn"], "done")
        self.assertEqual(pr(d, "web", 77)["turn"], "author")
        self.assertEqual(pr(d, "web", 77)["reason"], "Nothing new since your last look",
                         "its CI ran on an old main: the repo's Stale main check says that, not pr-watch")
        self.assertEqual(pr(d, "web", 80)["reason"], "Author must fix: changes requested by anna",
                         "a hold the old guard left is no finding; a change request comes before Stale main")
        self.assertEqual((pr(d, "web", 80)["staleMain"]["state"], pr(d, "web", 80)["ci"]["failing"][0]["url"]),
                         ("red", "https://github.com/acme/web/actions/runs/80"), "its own CI run apart from the Stale main check")
        self.assertEqual(pr(d, "web", 81)["reason"], "Author must fix conflicts")
        self.assertFalse(any(p["number"] == 199 for r in d["repos"] for p in r["prs"]), "own PR shown")

    def test_each_card_names_its_author(self):
        """The author's GitHub display name for the card's title line, the login when they set none; the card's
        reason and the Recent rows about a PR use the same name."""
        d = self.data
        self.assertEqual([(pr(d, "web", 81)[k], pr(d, "api", 214)[k]) for k in ("author", "authorName")],
                         [("lena", "mia"), ("Lena Kim", "mia")])
        self.assertEqual(pr(d, "api", 209)["reason"], "James Okafor replied")
        new = next(item for item in d["timeline"] if item["kind"] == "new" and item["number"] == 81)
        self.assertEqual((new["short"], new["author"]), ("web #81: new PR by Lena Kim",
                                                         {"login": "lena", "name": "Lena Kim", "said": True}))
        reply = next(item for item in d["timeline"] if item["kind"] == "reply" and item["number"] == 209)
        self.assertEqual(reply["short"], "api #209: reply from James Okafor")
        held = next(item for item in d["timeline"] if "(old Stale-main guard)" in item["short"] and item["number"] == 80)
        self.assertEqual(held["author"], {"login": "james", "name": "James Okafor"})

    def test_links_need_no_new_calls(self):
        d = self.data
        self.assertEqual(pr(d, "web", 80)["ci"]["failing"][0]["url"], "https://github.com/acme/web/actions/runs/80")
        self.assertNotIn("url", pr(d, "web", 80)["staleMain"], "its run on main says nothing of the PR: the card links the PR")
        self.assertTrue(pr(d, "api", 214)["lock"]["url"].endswith("/pull/214#pullrequestreview-71401"))
        held = next(item for item in d["timeline"] if "(old Stale-main guard)" in item["short"])
        self.assertEqual((held["short"], held["url"]), ("web #80 held (old Stale-main guard)",
                                                        "https://github.com/acme/web/pull/80"))

    def test_no_guard_left_and_the_header(self):
        """The Stale-main guard left pr-watch: no switch, no hold facts, no Unblock."""
        d = self.data
        web = next(r for r in d["repos"] if r["name"] == "web")
        self.assertNotIn("blocker", web)
        self.assertFalse({"guardName", "held"} & set(d))
        self.assertFalse([key for p in web["prs"] for key in p if key.startswith(("rebase", "hold", "guard", "would"))])
        self.assertNotIn("blocker", d["watcher"])
        self.assertEqual(d["health"]["text"], "Not installed")
        code, _ = self.api.call("/api/unblock", {"repo": "web", "pr": 80, "preview": True})
        self.assertEqual(code, 404)
        code, answer = self.api.call("/api/action", {"action": "blocker-off"})
        self.assertEqual((code, answer.get("error")), (400, "unknown action"))
        code, answer = self.api.call("/api/setup/uninstall", {"preview": True})   # a page from before the update
        self.assertEqual((code, answer), (200, {"ok": True, "holds": [], "errors": []}), "a preview, never an uninstall")
        self.assertTrue(os.path.exists(self.box.config))
        self.assertEqual(self.box.mutations(), [])

    def test_reviewing_card_shows_the_claimer_and_the_header_the_watch_owner(self):
        session = "5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b"            # state-seed/claims and watch-owner.json
        card = pr(self.data, "api", 214)
        self.assertEqual((card["turn"], card["claim"]["session"]), ("reviewing", session))
        self.assertIsNone(pr(self.data, "api", 215)["claim"])
        self.assertEqual((self.data["watchOwner"]["session"], self.data["watchOwner"]["live"]), (session, True))
        code, page = self.api.call("/")
        self.assertEqual(code, 200)
        self.assertIn('id="owner"', page)
        self.assertIn("meta(`by session ${pr.claim.session.slice(0, 8)}`", page)   # ui/sessionline/: meta() escapes it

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

    def test_rules_and_groups_are_checked_like_every_field(self):
        _, saved = self.api.call("/api/config")
        self.assertEqual(saved["rowRules"]["group_empty"], {"rule": "group {}: add at least one login"},
                         "each row's rule comes with the config, as each field's does: the page checks a row as you type")
        self.assertEqual((saved["defaults"]["review_level"], saved["defaults"]["auto_approve"]), ("comments", {"on": False}))
        self.assertEqual([value for value, _ in saved["rules"]["review_level"]["choices"]], ["full", "comments", "none"])
        self.assertEqual([value for value, _ in saved["rules"]["auto_review.when_busy"]["choices"]],
                         ["ask", "pause", "add", "wait"], "a PR sent to the front of a full queue: Settings → Reviews")
        good = dict(saved["config"], review_level="comments", groups={"web team": ["mia", "james"]}, rules=[
            {"repo": "api", "group": "web team", "review_level": "none"}, {"author": "lena", "auto_approve": True}])
        code, answer = self.api.call("/api/config", {"config": good, "check": True})
        self.assertEqual((code, answer["ok"]), (200, True), answer)
        wrong = [({"review_level": "maybe"}, "review_level", "Full review, Comments only or Not reviewed"),
                 ({"rules": [{"group": "nobody", "review_level": "none"}]}, "rules.0", "rule 1: no group named nobody"),
                 ({"rules": [{"author": "lena"}]}, "rules.0", "rule 1: set what it changes (review level, approval or conflicts)"),
                 ({"rules": [{"review_level": "none"}]}, "rules.0", "rule 1: pick a repo, a login or a group (for everyone, use the settings above)"),
                 ({"groups": {"empty": []}}, "groups.empty", "group empty: add at least one login"),
                 ({"groups": {"web team": ["mia"], "empty": []}}, "groups.empty", "group empty: add at least one login"),   # its own row
                 ({"rules": [{"author": "lena", "review_level": "none"}, {"author": "b@d", "review_level": "none"}]},
                  "rules.1", "rule 1: not a GitHub login: b@d"),   # Settings shows the later of one kind on top
                 ({"auto_review": dict(good["auto_review"], when_busy="sometimes")}, "auto_review.when_busy",
                  "Ask each time, Pause, Add another worker or Wait at the front"),   # bin/busyfront.py
                 ({"rules": "every PR"}, "rules", "rules: a list")]   # a shape only a hand-written config.json has: the list's
        for change, field, said in wrong:
            with self.subTest(field=field, said=said):
                code, answer = self.api.call("/api/config", {"config": dict(good, **change), "check": True})
                self.assertEqual((code, answer["errors"].get(field)), (400, said), answer)
                self.assertNotIn("rules" if field.startswith("rules.") else "groups", answer["errors"],
                                 "one mistake marks its own row, never the whole list")

    def test_a_field_left_out_null_or_empty_takes_its_default(self):
        _, saved = self.api.call("/api/config")
        defaults = saved["defaults"]
        self.assertEqual((defaults["update_check_interval"], defaults["check_interval"], defaults["tickets_dir"]),
                         (21600, 60, "~/tickets"))
        keys = [key for key in defaults if key not in ("me", "repos")]
        for how, change in (("left out", lambda config, key: config.pop(key, None)),   # a config.json of an older version
                            ("null", lambda config, key: config.update({key: None})),   # an empty number field
                            ("empty", lambda config, key: config.update({key: ""})),
                            ("blank", lambda config, key: config.update({key: " "}))):   # only spaces
            with self.subTest(how):
                config = dict(saved["config"])
                for key in keys:
                    change(config, key)
                code, answer = self.api.call("/api/config", {"config": config, "check": True})
                self.assertEqual((code, answer["errors"]), (200, {}))
                self.assertEqual({key: answer["config"][key] for key in keys}, {key: defaults[key] for key in keys})
        nulls = dict(saved["config"], working_hours={"from": None, "to": " "}, after_hours_interval=" ",
                     auto_review={"on": None, "max_lines": None, "max_per_day": " ", "background": None,
                                                   "session_minutes": "", "stay_open_minutes": None,
                                                   "quiet_minutes": " ", "max_wait": None, "model": None, "effort": ""})
        code, answer = self.api.call("/api/config", {"config": nulls, "check": True})
        self.assertEqual(answer["config"]["auto_review"], {"on": True, "max_lines": None, "max_per_day": None,
                                                           "background": True,
                                                           "session_minutes": 30, "stay_open_minutes": 30,
                                                           "quiet_minutes": 5, "max_wait": 900, "model": "", "effort": "",
                                                           "at_once": {"prs": 1, "mine": 1}, "when_busy": "ask",
                                                           "mine": {"on": True}, "models": MODELS_BY_DEFAULT})
        self.assertEqual((answer["config"]["working_hours"], answer["config"]["after_hours_interval"]),
                         ({"on": False, "from": "08:00", "to": "19:00"}, 3600), "empty hours: the defaults, off")
        spelled = dict(saved["config"], check_interval="600", update_check_interval=3600.0,
                       auto_review=dict(nulls["auto_review"], session_minutes=" 45 "))
        code, answer = self.api.call("/api/config", {"config": spelled, "check": True})
        cleaned = answer["config"]
        self.assertEqual(json.dumps([cleaned["check_interval"], cleaned["update_check_interval"],
                                    cleaned["auto_review"]["session_minutes"]]), "[600, 3600, 45]", "saved as whole numbers")
        before = {key: value for key, value in saved["config"].items() if key != "working_hours"}   # a config from before
        wrong = dict(before, check_interval="soon", update_check_interval=100, label="a label", me="",
                     auto_review={"hours": {"from": "25:00", "to": "7:30"}, "session_minutes": 0, "stay_open_minutes": "x",
                                  "quiet_minutes": -1, "max_wait": 30, "model": "gpt", "effort": "extreme"},
                     repos=[dict(saved["config"]["repos"][0], folder=self.box.home)], errors={"still_failing_minutes": -5})
        code, answer = self.api.call("/api/config", {"config": wrong, "check": True})
        self.assertEqual(answer["errors"], {"check_interval": "at least 30 seconds, or Manual",
                                            "update_check_interval": "at least 5 min, or Off",
                                            "label": "letters, digits, dots, dashes only", "me": "required",
                                            "working_hours.from": "a time of day, 24 h (HH:MM, e.g. 08:00)",
                                            "auto_review.session_minutes": "a whole number of minutes, 1 or more",
                                            "auto_review.stay_open_minutes": "a whole number of minutes, 0 or more",
                                            "auto_review.quiet_minutes": "a whole number of minutes, 0 or more",
                                            "auto_review.max_wait": "at least 1 min, or Off",
                                            "repos.0": f"local folder: {self.box.home} is not a git folder",
                                            "errors.still_failing_minutes": "a whole number of minutes, 0 or more"})
        self.assertEqual(answer["config"]["working_hours"]["to"], "07:30",
                         "a right one is written as HH:MM, and the hours of a config from before move to working_hours")
        self.assertNotIn("hours", answer["config"]["auto_review"])
        self.assertEqual((answer["config"]["auto_review"]["model"], answer["config"]["auto_review"]["effort"]), ("", ""),
                         "the old single model and effort, which no field shows, are dropped when they are no choice")

    def test_settings_gets_the_rules_save_applies(self):
        """Settings checks each field as you type with the rules GET /api/config sends; Save applies the same ones:
        a value that breaks one is refused with its words, one at its edge is taken."""
        _, saved = self.api.call("/api/config")
        rules = saved["rules"]
        self.assertEqual(rules["update_check_interval"], {"least": 300, "off": True, "rule": "at least 5 min, or Off"})
        self.assertEqual(saved["errors"], {}, "nothing wrong in config.json now: nothing red when Settings opens")
        self.assertEqual(saved["defaults"]["auto_review"]["models"], MODELS_BY_DEFAULT,
                         "Model per review: Claude Code's own model and effort for every kind")
        self.assertEqual(rules["auto_review.models.mine_recheck.model"]["label"], "Your private recheck")

        def config(values):
            config = json.loads(json.dumps(saved["config"]))
            for key, value in values.items():
                *path, last = key.split(".")
                place = config
                for part in path:
                    place = place.setdefault(part, {})
                place[last] = value
            return config
        wrong = {"github_host": "git hub", "me": "", "label": "a label", "check_interval": 29,
                 "errors.still_failing_minutes": -1, "jira_site": "http://acme.atlassian.net", "auto_review.max_lines": -1,
                 "auto_review.max_per_day": 2.5, "working_hours.from": "24:00", "working_hours.to": "7pm",
                 "after_hours_interval": 59, "auto_review.max_wait": 59,
                 "auto_review.session_minutes": 0, "auto_review.stay_open_minutes": -1, "update_check_interval": 299,
                 "update_branch": "no branch", "auto_review.quiet_minutes": -1, "review_level": "maybe",
                 "auto_review.at_once.prs": 9,
                 "auto_review.at_once.mine": 0, "merged_keep": 59, "auto_review.when_busy": "sometimes",
                 "auto_merge.method": "fast-forward", "tickets.at_once": 5,
                 **{f"auto_review.models.{kind}.{field}": "gpt" for kind in KINDS for field in ("model", "effort")}}
        self.assertEqual(sorted(wrong), sorted(rules), "a wrong value for each rule")
        code, answer = self.api.call("/api/config", {"config": config(wrong), "check": True})
        self.assertEqual((code, answer["errors"]), (400, {key: rule["rule"] for key, rule in rules.items()}))
        for edge in ({"check_interval": 30, "update_check_interval": 300, "errors.still_failing_minutes": 0,
                      "auto_review.max_lines": 1, "auto_review.max_per_day": 0, "working_hours.from": "7:30",
                      "working_hours.to": "23:59", "after_hours_interval": 60, "auto_review.session_minutes": 1, "auto_review.stay_open_minutes": 0,
                      "merged_keep": 60,
                      "jira_site": "https://acme.atlassian.net", "label": "my.label-2", "update_branch": "",
                      "auto_review.quiet_minutes": 0, "auto_review.model": "sonnet", "auto_review.effort": "max",
                      "auto_review.at_once.prs": 8, "auto_review.at_once.mine": 1, "auto_review.when_busy": "pause",
                      "auto_review.models.full.model": "default", "auto_review.models.mine_recheck.model": "opus",
                      "auto_review.models.channel.effort": "max", "auto_review.models.conflict.effort": "default",
                      "auto_merge.method": "rebase", "tickets.at_once": 4},
                     {"check_interval": 0, "update_check_interval": 0, "auto_review.max_lines": 0, "after_hours_interval": 0,
                      "merged_keep": 0}):
            code, answer = self.api.call("/api/config", {"config": config(edge), "check": True})
            self.assertEqual((code, answer["errors"]), (200, {}), edge)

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
        self.assertNotIn('id="blocker"', html)
        self.assertNotRegex(html, r"/\*\{\{[A-Z_]+\}\}\*/", "every slot filled: tokens, style, script, components")
        self.assertIn("htmPreact", html, "the components' library, inlined")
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

    def test_the_health_command_prints_it(self):
        result = self.box.run(["bin/prwatch.py", "health"])
        self.assertEqual(result.returncode, 1, "a red line")
        self.assertEqual(result.stdout.splitlines()[:2], ["FAIL  Watcher: not installed: nothing is checked",
                                                          "      fix: ⚙ Settings → Re-run setup → Install."])
        self.assertIn("ok    gh on github.com: logged in as octo-reviewer", result.stdout.splitlines())

    def test_no_unknown_gh_calls(self):
        self.assertEqual(self.box.unhandled(), [])


class Reading(unittest.TestCase):
    """One reader of GitHub: the page draws the cards the watcher's check wrote (bin/cardread.py), with that check's
    time, and the dashboard never reads GitHub for them; a repo the check could not read keeps its last good cards,
    greyed "as of" their read."""

    def test_the_status_is_what_the_check_read_and_follows_only_the_next_check(self):
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server()
        api = Client(base, token)
        first = api.status()
        self.assertEqual(first["fetchedAt"], json.loads(box.state_file("dashboard-cards.json"))["fetchedAt"])
        self.assertFalse({"readAt", "reading", "readEvery", "firstRead", "error"} & set(first), "no read of its own")
        title = lambda data: pr(data, "web", 77)["title"]
        box.repo("acme/web", lambda r: next(p for p in r["prs"] if p["number"] == 77).update(title="Renamed on GitHub"))
        calls = len(box.calls())
        self.assertEqual(title(api.status()), "New checkout page", "GitHub changed, no check yet")
        self.assertEqual(box.calls()[calls:], [], "the status read no GitHub")
        box.read_cards()                                  # the next check
        self.assertEqual(title(api.status()), "Renamed on GitHub")

    def test_a_pr_merged_in_the_last_day_comes_from_the_check_and_remove_keeps_it_off_the_page(self):
        """Item: "Merged PRs stay on the page for a day". The watcher's check reads the merged PRs (bin/merged/), the
        status shows them apart from the open cards, and × (POST /api/merged/remove) takes one off, with nothing
        written on GitHub; one merged 2 days ago never shows."""
        box = Sandbox()
        self.addCleanup(box.close)
        ago = lambda **span: stamp(datetime.now(timezone.utc) - timedelta(**span))
        node = lambda number, merged: {"number": number, "title": f"PR {number}", "mergedAt": merged,
                                       "url": f"https://github.com/acme/web/pull/{number}", "author": {"login": "lena"},
                                       "mergedBy": {"login": "sam"}, "headRefName": f"f{number}", "headRefOid": "abc1234",
                                       "isCrossRepository": False, "headRef": None}
        box.repo("acme/web", lambda r: r.update(merged=[node(70, ago(hours=2)), node(60, ago(days=2))]))
        ran = box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")])
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        _, base, token = box.start_server()
        api = Client(base, token)
        shown = api.status()["merged"]
        self.assertEqual([(p["repo"], p["number"], p["branchState"]) for p in shown["prs"]], [("web", 70, "deleted")])
        self.assertEqual(shown["mine"], [])
        self.assertEqual(api.call("/api/merged/remove", {"repo": "web", "pr": 70})[0], 200)
        self.assertEqual(api.status()["merged"]["prs"], [], "removed")
        self.assertEqual(box.mutations(), [], "nothing on GitHub")
        self.assertEqual([r for r in errors(box).values() if r.get("source") == "merged PRs"], [])

    def test_a_repo_the_check_cannot_read_keeps_its_last_cards_greyed_and_a_new_repo_waits_for_the_next_check(self):
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server()
        api = Client(base, token)
        read = api.status()["fetchedAt"]
        box.repo("acme/web", lambda r: r.update(error="gh: Not Found (HTTP 404)"))
        box.read_cards()
        web = next(repo for repo in api.status()["repos"] if repo["name"] == "web")
        self.assertEqual((web["stale"], web["errorKind"], web["asOf"]), (True, "repo", read))
        self.assertEqual(sorted(p["number"] for p in web["prs"]), [77, 80, 81], "its last good cards")
        box.readable_repo("acme/docs")
        box.edit_config(lambda c: c["repos"].append({"repo": "acme/docs", "name": "docs"}))
        docs = next(repo for repo in api.status()["repos"] if repo["name"] == "docs")
        self.assertEqual((docs["waiting"], docs["prs"], docs.get("error")), (True, [], None), "its cards: next check")


class AuthorNames(unittest.TestCase):
    """users/<login> is read once a week per login: the names live in <state_dir>/authors.json, so a new server
    reads none again; a week later each is read once more."""

    def test_a_name_is_read_once_a_week(self):
        box = Sandbox()
        self.addCleanup(box.close)
        clock = os.path.join(box.tmp, "now")
        reads = lambda login: len([c for c in box.calls() if c["args"][:2] == ["api", f"users/{login}"]])

        def serve(moment):
            set_clock(clock, moment)
            proc, base, token = box.start_server(env={"PR_WATCH_NOW": clock})
            data = Client(base, token).status()
            box.stop(proc)
            return data

        serve("2026-09-25T10:00:00Z")
        self.assertEqual((reads("lena"), reads("james"), reads("mia")), (1, 1, 1), "once per login, not per PR")
        data = serve("2026-10-01T10:00:00Z")               # six days on, a new server
        self.assertEqual((reads("lena"), reads("mia")), (1, 1))
        self.assertEqual((pr(data, "web", 77)["authorName"], pr(data, "api", 214)["authorName"]), ("Lena Kim", "mia"))
        box.hosts(lambda h: h["github.com"]["users"]["lena"].update(name="Lena Kim-Stone"))
        data = serve("2026-10-02T10:00:01Z")               # a week and a second on: read again
        self.assertEqual((reads("lena"), reads("mia")), (2, 2))
        self.assertEqual(pr(data, "web", 77)["authorName"], "Lena Kim-Stone")
        box.flaky({"match": "users/lena", "times": 5, "error": "gh: Server Error (HTTP 500)"})
        data = serve("2026-10-09T10:00:02Z")               # the next week's read fails: the name read before stays
        self.assertEqual(pr(data, "web", 77)["authorName"], "Lena Kim-Stone")
        self.assertEqual(pr(data, "web", 77)["reason"], "Nothing new since your last look")
        self.assertEqual([c for c in box.calls() if c["args"][:2] == ["api", "users/lena"] and c.get("flaky")][-1:],
                         [c for c in box.calls() if c["args"][:2] == ["api", "users/lena"]][-1:], "read, failed")

    def test_the_name_gh_pr_list_gives_needs_no_read(self):
        """gh pr list gives each author's name (empty when they set none): no users/<login> read then; a bot
        (app/dependabot) has no user to read; a name of spaces is no name."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.repo("acme/api", lambda r: [p.update(author=author) for p, author in zip(
            [p for p in r["prs"] if p["number"] in (214, 203, 212)],
            [{"login": "mia", "name": "Mia Chen"}, {"login": "app/dependabot", "is_bot": True}, {"login": "noor", "name": "  "}])])
        box.hosts(lambda h: h["github.com"]["users"].update(sam={"name": "   "}))
        box.repo("acme/web", lambda r: r["prs"].append(dict(next(p for p in r["prs"] if p["number"] == 81), number=82,
                                                            author={"login": "sam"})))
        proc, base, token = box.start_server()
        data = Client(base, token).status()
        names = {(r["name"], p["number"]): p["authorName"] for r in data["repos"] for p in r["prs"]}
        self.assertEqual((names[("api", 214)], names[("api", 203)], names[("api", 212)], names[("web", 82)]),
                         ("Mia Chen", "app/dependabot", "noor", "sam"))
        read = {c["args"][1] for c in box.calls() if c["args"][:1] == ["api"] and c["args"][1].startswith("users/")}
        self.assertEqual(read, {"users/lena", "users/james", "users/sam"}, "only the authors gh pr list gave no name for")

    def test_every_open_pr_shows_not_the_first_30(self):
        """gh pr list gives 30 without --limit: the oldest open PRs of a repo with more were never shown."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.repo("acme/api", lambda r: r["prs"].extend(
            {"number": n, "title": f"Change {n}", "author": {"login": "mia"}, "headRefOid": f"{n:040d}"}
            for n in range(300, 335)))
        proc, base, token = box.start_server()
        api = next(r for r in Client(base, token).status()["repos"] if r["name"] == "api")
        self.assertEqual(len(api["prs"]), 40, "35 new ones and the 5 oldest")
        self.assertIn(209, [p["number"] for p in api["prs"]])
        self.assertEqual([c["args"][c["args"].index("--limit") + 1] for c in box.calls() if c["args"][:2] == ["pr", "list"]][:1],
                         ["500"])


class Changes(unittest.TestCase):
    """Each test here gets its own sandbox: they change GitHub (the fake) or the config. Each one starts a dashboard,
    which the suite's budget counts (DECISIONS "The suite has a budget"): a check that needs no sandbox of its
    own goes in Dashboard."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)                   # also when setUp fails half way
        proc, base, token = self.box.start_server()
        self.proc = proc
        self.api = Client(base, token)
        self.api.status()

    def plist(self):
        return os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist")

    def restart(self):
        """A new server reads the cards afresh."""
        self.box.stop(self.proc)
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)
        return self.api.status()

    def test_an_error_acknowledged_in_a_terminal_is_acknowledged_on_the_panel(self):
        """pr-watch-ctl.sh errors-ack leaves the record in errors.log as the Errors panel's Acknowledge does. It counts
        the open errors before and after."""
        record = prwatch.report("updates", "warning", "Update check failed: no network", state_dir=self.box.state,
                                at="2026-09-26T10:00:00Z")
        before = self.api.call("/api/errors")[1]["summary"]["open"]
        done = self.box.run(["bin/pr-watch-ctl.sh", "errors-ack", record["id"], "not-there"])
        self.assertEqual((done.returncode, done.stdout), (0, "1\n"))
        code, answer = self.api.call("/api/errors")
        shown = next(found for found in answer["errors"] if found["id"] == record["id"])
        self.assertEqual((code, shown["acknowledged"], answer["summary"]["open"]), (200, True, before - 1))

    def test_setup_api(self):
        code, state = self.api.call("/api/setup/state")
        self.assertEqual(code, 200)
        self.assertEqual(state["hosts"], [{"host": "github.com", "login": "octo-reviewer"}])
        texts = [c["text"] for c in state["checks"]]
        self.assertIn("gh posts as octo-reviewer on github.com (matches \"me\")", texts)
        self.assertFalse(state["app"], "a git checkout, not the desktop app")
        claude = next(c for c in state["checks"] if c["key"] == "claude")   # the fake; without it: BackgroundSessions
        self.assertEqual((claude["state"], claude["text"]), ("ok", "Claude Code 2.9.0 (Claude Code, fake), logged in"))
        said = {c["key"]: c["text"] for c in state["checks"]}             # an optional line says what it adds
        self.assertEqual((said["jira"], said["skill:jira-ticket"]),
                         ("Jira token (Claude reads the ticket behind a PR)",
                          "skill jira-ticket not installed (Claude reads the ticket behind a PR)"))
        code, fixed = self.api.call("/api/setup/fix", {"action": "brew-claude"})
        self.assertEqual(code, 200, fixed)
        self.assertIn('["install", "--cask", "claude-code"]', self.box.read(".fake-gh", "brew.log"))
        code, found = self.api.call("/api/setup/repos?host=github.com")
        self.assertEqual(sorted(found["owners"]), ["acme", "octo-reviewer"])
        code, found = self.api.call("/api/setup/readable", {"host": "github.com", "repos": ["acme/api", "acme/nope"]})
        self.assertIsNone(found["results"]["acme/api"])
        self.assertIn("Not Found", found["results"]["acme/nope"])
        self.assertEqual(found["login"], "octo-reviewer")

    def test_the_session_list_switch_in_settings_adds_and_removes_the_one_hook(self):
        settings = os.path.join(self.box.home, ".claude", "settings.json")
        os.makedirs(os.path.dirname(settings))
        with open(settings, "w") as out:
            json.dump({"model": "yours"}, out)
        _, saved = self.api.call("/api/config")
        self.assertEqual(saved["defaults"]["session_list"], False)
        self.assertIn(f'"Bash({REPO}/bin/pr-watch-ctl.sh:*)"', saved["permissionRules"])
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], session_list=True)})
        self.assertEqual(code, 200, answer)
        self.assertIn("session hook added to ~/.claude/settings.json", " ".join(answer["applied"]))
        with open(settings) as source:
            hooks = json.load(source)["hooks"]["SessionStart"]
        self.assertIn(REPO + "/bin/session-start.sh", hooks[0]["hooks"][0]["command"])
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], session_list=False)})
        self.assertIn("session hook removed from ~/.claude/settings.json", " ".join(answer["applied"]))
        with open(settings) as source:
            self.assertEqual(json.load(source), {"model": "yours"})
        self.assertFalse(os.path.exists(os.path.join(self.box.home, "code")), "nothing in a repo folder")

    def test_every_failing_check_is_named_and_only_a_required_one_is_ci_red(self):
        """The maintainer: "CI red should ignore PR size labeler, its non blocking", then "we can display all the checks
        that fail, even those non required, but with another color, not red". The checks come from GitHub's own list
        under the PR, each with whether GitHub requires it; only a required one that fails makes Author must fix."""
        head = "0770000000000000000000000000000000000077"
        run = lambda name, conclusion, required, n: {
            "__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": conclusion,
            "detailsUrl": f"https://github.com/acme/web/actions/runs/9{n}/job/{n}", "isRequired": required,
            "completedAt": "2026-01-01T09:0%d:00Z" % n}
        labeler, test = run("PR Size Labeler", "FAILURE", False, 1), run("test", "FAILURE", True, 2)
        self.box.repo("acme/web", lambda r: r.update(checks={head: [labeler]}))
        self.assertEqual(pr(self.restart(), "web", 77)["reason"], "Nothing new since your last look", "no CI red")
        self.box.repo("acme/api", lambda r: r.update(checks={"2090000000000000000000000000000000000209": [
            labeler, run("build", "SUCCESS", True, 3)]}))
        card = pr(self.restart(), "api", 209)
        self.assertEqual((card["turn"], card["reason"]), ("me", "James Okafor replied"),
                         "a check GitHub does not require leaves the PR where it was")
        self.assertEqual((card["ci"]["state"], card["ci"]["failing"]),
                         ("amber", [{"name": "PR Size Labeler", "required": False, "at": "2026-01-01T09:01:00Z",
                                     "url": "https://github.com/acme/web/actions/runs/91/job/1"}]))
        self.box.repo("acme/web", lambda r: r.update(checks={head: [labeler, test]}))
        card = pr(self.restart(), "web", 77)
        self.assertEqual((card["turn"], card["reason"], card["ci"]["state"]), ("author", "Author must fix: test red", "red"))
        self.assertEqual([(c["name"], c["required"]) for c in card["ci"]["failing"]],
                         [("test", True), ("PR Size Labeler", False)], "required first")
        self.assertEqual(card["activeAt"], "2026-01-01T09:02:00Z", "when the required check went red")
        self.assertEqual([c["args"][:2] for c in self.box.calls() if "actions/runs?" in " ".join(c["args"])], [],
                         "no workflow runs read: the checks query replaces it")

    def test_a_finding_that_starts_like_a_hold_is_a_finding(self):
        finding = "Checks ran against the old schema only. Please add a migration test."
        self.box.repo("acme/web", lambda r: r["reviews"].update({"81": [
            {"id": 8101, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED", "body": finding,
             "submitted_at": "2026-01-01T10:00:00Z"}]}))
        self.box.stop(self.proc)
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)
        card = pr(self.api.status(), "web", 81)
        self.assertTrue(card["changesRequested"])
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

    def test_own_finding_under_a_hold_is_shown(self):
        """Item: a guard hold on top of my own finding hid it on the card (holds the old guard left stay until the
        sweep after the update, which keeps this one)."""
        for state in ("CHANGES_REQUESTED", "DISMISSED"):
            card = self.own_finding_under_a_hold(state)
            self.assertTrue(card["changesRequested"], state)
            self.assertEqual(card["changesBy"], ["octo-reviewer"])
            self.assertTrue(card["changesUrl"].endswith("#pullrequestreview-8101"))
            self.assertEqual(card["reason"], "Author must fix conflicts")
        self.assertEqual(self.box.mutations(), [])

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
        self.box.install()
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
        replied = stamp(datetime.now(timezone.utc) - timedelta(minutes=48))
        self.box.repo("acme/api", lambda r: next(p for p in r["prs"] if p["number"] == 209).update(updatedAt=replied))
        with open(os.path.join(self.box.state, "actions.log"), "a") as out:   # the guard holds api #209 now
            out.write(f"{stamp(datetime.now(timezone.utc))} api PR 209: request changes: "
                      "Checks ran against main@c0c0c0c; main is now a0a0a0a. Rebase on main and push so they run again.\n")
        card = pr(self.restart(), "api", 209)
        self.assertEqual((card["reason"], card["activeAt"]), ("James Okafor replied", replied),
                         "actions.log is not the PR's activity")
        red = {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "createdAt": "2026-01-01T09:00:00Z"}
        self.box.repo("acme/web", lambda r: r["prs"][0].update(statusCheckRollup=[red]))
        stale = pr(self.restart(), "web", 77)
        self.assertEqual((stale["reason"], stale["activeAt"]), ("Author must update the branch", red["createdAt"]),
                         "the time the Stale main check went red")

    def test_each_card_carries_when_its_pr_last_moved(self):
        """The maintainer: "sort pr cards by recency, newest on top, not by tab order". A card's activeAt (its band's
        order, its age) is GitHub's updatedAt, read with the cards, or a resolve the watcher saw since (events.log),
        never the time a check logged a push; a PR of yours has it too."""
        now = datetime.now(timezone.utc)
        moved, mine, resolved = (stamp(now - timedelta(minutes=minutes)) for minutes in (120, 60, 10))

        def updated(data):
            for one in data["prs"]:
                if one["number"] in (215, 199):
                    one["updatedAt"] = moved if one["number"] == 215 else mine
        self.box.repo("acme/api", updated)
        data = self.restart()
        self.assertEqual(pr(data, "api", 215)["activeAt"], moved, "GitHub's updatedAt")
        self.assertEqual(next(p for p in data["myPrs"] if p["number"] == 199)["activeAt"], mine, "a PR of yours")
        with open(os.path.join(self.box.state, "events.log"), "a") as out:   # a check's line: its own time, not the push's
            out.write(f"{stamp(now)} api PR 215 (2 lines): pushed 2150000 -> 2150001 · review: auto\n")
        self.assertEqual(pr(self.api.status(), "api", 215)["activeAt"], moved, "GitHub's time of the push, not the check's")
        with open(os.path.join(self.box.state, "events.log"), "a") as out:   # GitHub's updatedAt does not count a resolve
            out.write(f"{resolved} api PR 215 (2 lines): lena resolved your comment on src/app.py · review: auto\n")
        self.assertEqual(pr(self.api.status(), "api", 215)["activeAt"], resolved, "a resolve the watcher saw")
        self.box.repo("acme/api", lambda r: next(p for p in r["prs"] if p["number"] == 215).update(updatedAt=stamp(now)))
        self.assertEqual(pr(self.restart(), "api", 215)["activeAt"], stamp(now), "a push moves it to the top of its band")

    def test_pause_is_gone_and_check_now_checks_in_manual(self):
        """The maintainer: "I like manual cause it implies something, that the user should press the button, but pause
        doesn't do this". Manual is the one way to stop the automatic checks: no pause or resume action is left, and
        Check now still checks in Manual."""
        self.box.install()
        for action in ("pause", "resume"):
            code, answer = self.api.call("/api/action", {"action": action})
            self.assertEqual((code, answer), (400, {"error": "unknown action"}), action)
        self.assertNotIn("paused", self.api.status()["watcher"])
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 0})
        self.assertEqual((code, answer["message"]), (200, "manual checking"), answer)
        last = self.api.status()["watcher"]["lastEnd"]
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(code, 200, answer)
        self.assertNotEqual(self.api.status()["watcher"]["lastEnd"], last, "Check now checked")

    def test_an_interval_picked_in_manual_checks_at_once(self):
        """Out of Manual by the picker: a check at once, as Check now does, not an interval after the last one."""
        self.box.edit_config(lambda c: c.update(check_interval=0))
        self.box.install()
        self.assertEqual(self.api.call("/api/action", {"action": "run"})[0], 200)   # a check that just ended
        last = self.api.status()["watcher"]["lastEnd"]
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, "checking every 5 min, checking now"), answer)
        w = answer["status"]["watcher"]
        self.assertTrue(w["asked"] or w["checking"] or w["lastEnd"] != last, w)
        self.assertTrue(self.box.wait_for(lambda: self.api.status()["watcher"]["lastEnd"] != last),
                        "no check: the next would have come an interval after the last one")
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 60})
        self.assertEqual((code, answer["message"]), (200, "checking every 1 min"), "from an interval: no extra check")

    def test_shut_down_stops_everything_and_power_on_checks_at_once(self):
        """Shut down: the job disabled and booted out, so it stays off after a login or a restart (the marker in the
        state folder, not config.json); Check now waits for Power on; off by choice is no error.
        Power on: enabled, loaded again, and a check at once."""
        self.box.install()
        os.remove(os.path.join(self.box.state, ".pr-watchd.check-now"))     # install's own first check
        target = f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "shutdown"})
        self.assertEqual(code, 200, answer)
        self.assertEqual([call for call in self.box.launchctl()[before:] if call[0] != "print"],
                         [["disable", target], ["bootout", target]])
        w, health = answer["status"]["watcher"], answer["status"]["health"]
        self.assertEqual((w["running"], (health["level"], health["kind"]), health["since"]),
                         (False, ("grey", "off"), w["off"]["since"]), "the answer carries the state after it")
        with open(self.box.config) as saved:
            self.assertNotIn("off", json.dumps(json.load(saved)).lower().replace("offline", ""))
        d = self.restart()
        self.assertEqual((bool(d["watcher"]["off"]), d["watcher"]["running"]), (True, False), "off after a restart")
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual((code, answer["message"]), (409, "The watcher is off: Power on first"))
        summary = self.api.call("/api/summary")[1]
        self.assertEqual((summary["off"], summary["since"]), (True, prwatch.when(w["off"]["since"])),
                         "the icon's tooltip: shut down since …")
        self.assertEqual([r for r in errors(self.box).values() if r["severity"] == "critical"], [])
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "power-on"})
        self.assertEqual((code, answer["message"]), (200, "Watcher on, checking now"), answer)
        self.assertEqual([call for call in self.box.launchctl()[before:] if call[0] != "print"],
                         [["enable", target], ["bootstrap", f"gui/{os.getuid()}", self.plist()]])
        w = answer["status"]["watcher"]
        self.assertEqual((w["off"], w["running"], w["asked"]), (None, True, True), "a check at once")
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.off")))

    def test_power_on_in_manual_starts_no_check(self):
        self.box.edit_config(lambda c: c.update(check_interval=0))
        self.box.install()
        self.assertEqual(self.api.call("/api/action", {"action": "shutdown"})[0], 200)
        code, answer = self.api.call("/api/action", {"action": "power-on"})
        self.assertEqual((code, answer["message"]), (200, "Watcher on, manual: checks only when you press Check now"))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")))

    def test_shut_down_posts_nothing_on_github(self):
        """The Stale-main guard left pr-watch: Shut down has no holds to ask about; an old page's "release" does nothing."""
        self.box.install()
        code, answer = self.api.call("/api/action", {"action": "shutdown", "release": ["web#80"]})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.box.mutations(), [])

    def test_a_power_on_that_fails_stays_off_and_install_or_uninstall_clear_it(self):
        """launchd refuses the job: Power on says so and leaves it off (since as before, disabled again). Install
        powers it on; Uninstall leaves no disabled job and no marker behind."""
        self.box.install()
        self.assertEqual(self.api.call("/api/action", {"action": "shutdown"})[0], 200)
        marker = os.path.join(self.box.state, ".pr-watchd.off")
        label = f"test.pr-watch.{self.box.id}"
        since = self.box.state_file(".pr-watchd.off")
        open(os.path.join(self.box.fake, "launchd", label + ".refused"), "w").close()
        code, answer = self.api.call("/api/action", {"action": "power-on"})
        self.assertEqual(code, 500, answer)
        self.assertRegex(answer["message"], r"^Could not start the watcher: ")
        self.assertEqual((self.box.state_file(".pr-watchd.off"), [c for c in self.box.launchctl() if c[0] != "print"][-1][0]),
                         (since, "disable"))
        self.assertEqual(answer["status"]["health"]["kind"], "off")
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")))
        os.remove(os.path.join(self.box.fake, "launchd", label + ".refused"))
        self.box.install()
        self.assertFalse(os.path.exists(marker), "Install powers it on")
        self.assertTrue(self.api.status()["watcher"]["running"])
        self.assertEqual(self.api.call("/api/action", {"action": "shutdown"})[0], 200)
        removed = self.box.run(["./uninstall.sh"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(removed.returncode, 0, removed.stdout + removed.stderr)
        self.assertFalse(os.path.exists(marker))
        self.assertFalse(os.path.exists(os.path.join(self.box.fake, "launchd", label + ".disabled")))

    def test_a_settings_change_while_off_keeps_it_off(self):
        """A new interval (Manual on: the plist changes) or an update's reapply rewrites the plist, and loads nothing."""
        self.box.install()
        self.assertEqual(self.api.call("/api/action", {"action": "shutdown"})[0], 200)
        with open(self.plist()) as written:
            old = written.read()
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 0})
        self.assertEqual(code, 200, answer)
        self.assertIn("once you power the watcher on", answer["message"])
        self.assertNotIn("bootstrap", [call[0] for call in self.box.launchctl()[before:]])
        self.assertTrue(answer["status"]["watcher"]["off"])
        with open(self.plist()) as written:
            self.assertNotEqual(written.read(), old, "the plist is the new one")

    def test_check_now_says_what_it_did(self):
        self.box.install()
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(code, 200, answer)
        self.assertIn("new PR by", answer["message"])
        self.assertNotIn("held", answer["message"], "no hold any more")
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(answer["message"], "nothing new")
        w = self.api.status()["watcher"]
        self.assertEqual((w["lastFinished"], w["checking"], w["asked"]),
                         (self.box.state_file(".pr-watchd.done").strip(), False, False),
                         "the chip's age and its countdown: the end of the last check")

    def test_the_menu_bar_count_reads_no_github(self):
        """/api/summary, which the desktop app asks at each event: the PRs waiting for your pass at the last check,
        less the one under review (api #214, "Reviewing now": claimed here, and its lock on the cards): the
        dashboard's Your turn."""
        self.box.install()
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
        summary.pop("critical")                           # other tests of this sandbox report errors
        self.assertEqual((code, summary), (200, {"configured": True, "off": False, "paused": False, "manual": False,
                                                 "since": None, "checking": False, "yourTurn": len(me), "running": [],
                                                 "needsYou": 0,
                                                 "update": offered, "interval": 60, "presets": PRESETS}))
        self.assertEqual(len(self.box.calls()), calls, "no gh call")
        claims = os.path.join(self.box.state, "claims")
        for name in os.listdir(claims):                   # a pass that runs elsewhere: only its lock on GitHub
            os.remove(os.path.join(claims, name))
        self.assertEqual(self.api.call("/api/summary")[1]["yourTurn"], len(me))
        repo, number = sorted(me)[0]                      # a background pass just started: no claim, no lock yet
        name = f"review-{repo}-{number}"
        os.makedirs(os.path.join(self.box.state, "background", name), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:
            json.dump({name: {"name": name, "repo": repo, "pr": number, "session": "s1", "limit": 30, "stay": 30,
                              "startedAt": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")}}, out)
        with open(os.path.join(self.box.state, "background", name, "status"), "w") as out:
            out.write("2 reading the ticket\n")
        calls = len(self.box.calls())
        self.assertEqual(self.api.call("/api/summary")[1]["yourTurn"], len(me) - 1)
        self.assertEqual(len(self.box.calls()), calls, "no gh call")
        self.assertFalse(self.api.call("/api/summary")[1]["paused"], "Pause is gone: always false, for an app from before")

    def test_the_menu_bar_panel_needs_the_token_and_the_icon_says_manual_and_critical(self):
        """/panel is the dashboard page in the menu-bar icon's panel, with the token only. /api/summary says what the
        icon shows beyond its count: grey in Manual, a red dot while a critical error is open (not a lesser one, not
        one acknowledged)."""
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server()
        api = Client(base, token)
        self.assertEqual(api.call("/panel", token=False), (403, {"error": "forbidden"}))
        code, html = api.call("/panel")
        self.assertEqual(code, 200)
        for part in ('const PANEL = location.pathname === "/panel"', 'id="panelBody"', 'id="panelFoot"'):
            self.assertIn(part, html)
        marks = lambda: (lambda s: (s["manual"], s["critical"]))(api.call("/api/summary")[1])
        self.assertEqual(marks(), (False, False))
        prwatch.report("updates", "warning", "Update check failed: no network", state_dir=box.state)
        self.assertEqual(marks(), (False, False), "a warning: no dot")
        prwatch.report("watcher", "critical", "web block failed: gh is logged in as someone else", state_dir=box.state)
        self.assertEqual(marks(), (False, True))
        api.call("/api/errors/acknowledge", {"all": True})
        self.assertEqual(marks(), (False, False))
        box.edit_config(lambda config: config.update(check_interval=0))
        self.assertEqual(marks(), (True, False))

    def test_port_and_token_are_reused(self):
        port = self.api.base.rsplit(":", 1)[1]
        self.box.stop(self.proc)
        proc, base, token = self.box.start_server()
        self.assertEqual((base.rsplit(":", 1)[1], token), (port, self.api.token))
        mode = oct(os.stat(os.path.join(self.box.state, ".dashboard.json")).st_mode & 0o777)
        self.assertEqual(mode, "0o600")

    def test_chip_after_one_failed_cycle_and_recent_stays_clean(self):
        self.box.install()
        self.box.repo("acme/api", lambda r: r.update(error="gh: Server Error (HTTP 500)"))
        self.box.repo("acme/web", lambda r: r.update(error="gh: Bad Gateway (HTTP 502)"))   # down (no network: a pause)
        self.box.run(["/usr/bin/python3", os.path.join(os.path.dirname(TESTS), "bin", "pr-watchd.py")])
        d = self.api.status()
        self.assertEqual(d["health"]["level"], "amber", d["health"])
        self.assertEqual(d["health"]["text"], "GitHub error in every repo", "one line, not every repo's name")
        for item in d["timeline"]:
            self.assertRegex(item["at"], r"^\d{4}-\d\d-\d\dT")
        self.assertTrue(any(item["short"] == "api: watch failed" for item in d["timeline"]), d["timeline"][:3])

    def test_last_good_cards_survive_a_restart(self):
        self.box.stop(self.proc)
        self.box.hosts(lambda h: h["github.com"].update(state="down"))
        proc, base, token = self.box.start_server()
        d = Client(base, token).status()
        counts = {r["name"]: (len(r["prs"]), r["stale"], r["errorKind"]) for r in d["repos"]}
        self.assertEqual(counts, {"api": (5, True, "offline"), "web": (3, True, "offline")})
        self.assertEqual((d["github"]["kind"], d["github"]["every"], d["github"]["hosts"]), ("offline", True, ["github.com"]))
        self.assertIsNotNone(d["github"]["since"])
        self.assertIsNotNone(d["github"]["asOf"])
        mode = oct(os.stat(os.path.join(self.box.state, "dashboard-cards.json")).st_mode & 0o777)
        self.assertEqual(mode, "0o600")

    def backdate_the_pause(self):
        """A drop under a minute shows nothing (netpause.pause.unseen): the pause the cycle began is made a few minutes
        old, as one that went on."""
        found = json.loads(self.box.state_file("paused.json"))
        found["since"] = (datetime.now(timezone.utc) - timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M:%SZ")
        self.box.put_state("paused.json", found)

    def test_the_page_learns_the_paused_starts_red_answer_to_retry(self):
        """Item: Retry on the "Can't reach GitHub" cover showed nothing. The paused start's health check writes its
        time (paused.json triedAt); the status gives it with the cards' failure, where the cover reads it."""
        cycle = ["/usr/bin/python3", os.path.join(os.path.dirname(TESTS), "bin", "pr-watchd.py")]
        self.box.repo("acme/api", lambda r: r.update(error="error connecting to api.github.com"))
        self.box.repo("acme/web", lambda r: r.update(error="error connecting to api.github.com"))
        self.box.run(cycle)
        self.backdate_the_pause()
        found = json.loads(self.box.state_file("paused.json"))
        found["triedAt"] = "2026-10-21T14:19:00Z"
        self.box.put_state("paused.json", found)
        self.assertEqual(self.api.status()["github"]["triedAt"], "2026-10-21T14:19:00Z")

    def test_repo_down_keeps_its_last_good_cards(self):
        """The check that cannot read a repo keeps its last good cards and says why; the next one that can, brings
        them back and closes the record."""
        cycle = ["/usr/bin/python3", os.path.join(os.path.dirname(TESTS), "bin", "pr-watchd.py")]
        self.box.repo("acme/web", lambda r: r.update(error="error connecting to api.github.com"))
        self.box.run(cycle)
        self.backdate_the_pause()
        d = self.api.status()
        web = next(r for r in d["repos"] if r["name"] == "web")
        self.assertTrue(web["stale"])
        self.assertEqual(len(web["prs"]), 3, "the last good PRs stay")
        self.assertEqual(d["github"]["repos"], ["web"])
        self.assertEqual((d["github"]["kind"], d["github"]["every"]), ("offline", False))
        self.box.run(cycle)                               # the pause is over a minute old: its held record is written
        [record] = [r for message, r in errors(self.box).items() if message.startswith("Can't reach github.com")]
        self.assertEqual((record["source"], record["severity"], record["link"], record["message"]),
                         ("network", "info", None, "Can't reach github.com from this Mac · check the VPN or the network (web)"))
        self.assertEqual(self.api.status()["errors"], {"open": 0, "worst": None},
                         "that check went on and closed it; the drop it met again is under a minute: nothing shown")
        self.box.repo("acme/web", lambda r: r.pop("error"))
        self.box.run(cycle)
        self.assertFalse(next(r for r in self.api.status()["repos"] if r["name"] == "web").get("stale"))
        self.assertTrue(errors(self.box)[record["message"]]["recoveredAt"], "the check's read works again")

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

    def test_a_page_that_could_not_start_leaves_one_record(self):
        """POST /api/page-error (dashboard/startguard.js): one record in Errors per distinct message, the page named."""
        for _ in range(2):
            code, answer = self.api.call("/api/page-error", {"message": "whileShown is not defined", "stack": "at load",
                                                             "page": "dashboard"})
            self.assertEqual((code, answer), (200, {"ok": True}))
        self.api.call("/api/page-error", {"message": "no data 10 s after opening", "page": "panel"})
        found = errors(self.box)
        record = found["The page could not start: whileShown is not defined"]
        self.assertEqual((record["source"], record["severity"], record["count"], record["detail"]),
                         ("dashboard", "error", 2, "at load"))
        self.assertIn("Reload", record["fixHint"])
        self.assertIn("The menu-bar panel could not start: no data 10 s after opening", found)

    def test_a_page_error_after_the_start_leaves_one_record_that_counts_up(self):
        """The same guard reports an error after the first data ("late"): one record per message, not "could not start"."""
        for _ in range(2):
            self.api.call("/api/page-error", {"message": "card broke", "late": True, "page": "dashboard"})
        record = errors(self.box)["The page hit an error: card broke"]
        self.assertEqual((record["count"], record["severity"]), (2, "error"))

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


class Health(unittest.TestCase):
    """The health self-check: /api/health (the Errors panel's Health section) and `prwatch.py health`; what it finds
    goes to errors.log, and a critical one is a notification."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        proc, base, token = self.box.start_server()
        self.api = Client(base, token)

    def lines(self, fresh=False):
        code, answer = self.api.call("/api/health" + ("?fresh=1" if fresh else ""))
        self.assertEqual(code, 200, answer)
        return {line["id"]: (line["level"], line["text"]) for line in answer["checks"]}

    def notified(self, text):
        return [n for n in self.box.notifications() if n[n.index("-message") + 1] == text]

    def test_each_part_says_how_it_stands_and_a_problem_is_reported(self):
        box = self.box
        lines = self.lines()
        self.assertEqual(list(lines), ["watcher", "repo:api", "repo:web", "login:github.com", "state", "config", "updates"])
        self.assertEqual([lines[part] for part in lines], [
            ("red", "not installed: nothing is checked"), ("amber", "not checked yet"), ("amber", "not checked yet"),
            ("green", "logged in as octo-reviewer"), ("green", f"{box.state} is writable"), ("green", "config.json is valid"),
            ("green", "no look yet · no look by itself (Look for updates every: Off)")])
        self.assertEqual(errors(box), {}, "nothing to report: a watcher not installed is your choice")
        plist = install_plist(box)
        self.assertEqual(self.lines()["watcher"], ("red", "not loaded: nothing is checked"))
        self.assertEqual((errors(box)["Watcher: not loaded"]["severity"], len(self.notified("Watcher: not loaded"))),
                         ("critical", 1))
        load_plist(box, plist)
        now = datetime.now(timezone.utc)
        checks(box, finished=now - timedelta(minutes=10), started=now - timedelta(seconds=5))
        self.assertEqual(self.lines()["watcher"], ("red", "last check 10 min ago, with 1 min between checks"),
                         "checks start but none ends (a crash at the end of each): counted from the last finished one")
        self.assertTrue(errors(box)["Watcher: not loaded"]["recoveredAt"], "it fails another way now")
        with open(os.path.join(box.state, ".pr-watchd.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)                # a check that runs now, slowly (GitHub is slow)
            self.assertEqual(self.lines()["watcher"], ("amber", "checking now, slowly: last check 10 min ago"))
            self.assertTrue(errors(box)["Watcher: no check for 3 intervals"]["recoveredAt"], "no stop")
            checks(box, finished=datetime.now(timezone.utc))
            self.assertRegex(" ".join(self.lines()["watcher"]), r"^green checking now · last check \d s ago \(1 min between checks\)$")
        self.assertRegex(" ".join(self.lines()["watcher"]), r"^green running · last check \d s ago \(1 min between checks\)$")
        self.assertEqual(self.notified("Fixed: Watcher: no check for 3 intervals"), [],
                         "said once it stays fixed 10 min (test_errors)")

        box.hosts(lambda h: h["github.com"].update(state="logged-out"))
        self.assertEqual(self.lines()["login:github.com"][0], "green", "gh's answer is kept 5 min: it is slow")
        level, text = self.lines(fresh=True)["login:github.com"]
        self.assertEqual(level, "red")
        self.assertTrue(text.startswith("not logged in: To get started with GitHub CLI, please run: gh auth login"), text)
        record = errors(box)["gh on github.com: not logged in"]
        self.assertEqual((record["source"], record["severity"]), ("health", "critical"))
        self.assertTrue(record["fixHint"].startswith("Log gh in to github.com"), record["fixHint"])
        self.assertEqual([n[n.index("-subtitle") + 1] for n in self.notified("gh on github.com: not logged in")],
                         ["Critical · health"])
        self.assertIn("gh on github.com: not logged in", [n["text"] for n in self.api.call("/api/status")[1]["notices"]],
                      "the page toasts it too")
        box.hosts(lambda h: h["github.com"].update(state="ok"))
        self.assertEqual(self.lines(fresh=True)["login:github.com"][0], "green")
        self.assertTrue(errors(box)["gh on github.com: not logged in"]["recoveredAt"])

        box.edit_config(lambda c: c.update(check_interval=10, errors={"still_failing_minutes": -1}))
        self.assertEqual(self.lines()["config"], ("red", "check_interval: at least 30 seconds, or Manual (+1 more)"))
        self.assertEqual(errors(box)["Config: check_interval: at least 30 seconds, or Manual (+1 more)"]["severity"], "error")
        box.edit_config(lambda c: c.update(check_interval=60, errors={}))
        self.assertEqual(self.lines()["config"], ("green", "config.json is valid"))
        self.assertTrue(all(r["recoveredAt"] for message, r in errors(box).items() if message.startswith("Config:")))

    def test_the_chip_counts_from_the_end_of_the_last_check(self):
        """The countdown runs from the end of the last check (.pr-watchd.done), as the watcher counts: an hour between
        two checks is not late, a watcher that stopped starting them is, a check longer than the interval that just
        ended is not; a check that runs is not late either, and Check now pressed during it waits for its end (asked).
        The age ("OK · 12 s ago") stays that of the last check that finished its work (health.json), and a version
        from before the mark counted from that too."""
        box = self.box
        load_plist(box, install_plist(box))
        box.edit_config(lambda c: c.update(check_interval=3600))
        now = datetime.now(timezone.utc)
        good = {"api": {"ok": True}, "web": {"ok": True}}

        def chip(ended, started):
            checks(box, finished=now - timedelta(minutes=ended), started=now - timedelta(minutes=started), repos=good)
            answer = self.api.status()
            return answer["health"]["level"], answer["health"]["text"], answer["watcher"]
        level, text, w = chip(50, 51)
        self.assertEqual((level, text, w["lastFinished"], w["interval"]), ("green", "OK", stamp(now - timedelta(minutes=50)), 3600))
        self.assertEqual(chip(70, 71)[:2], ("red", "Stopped"), "no start 10 min after the next one was due")
        with open(os.path.join(box.state, ".pr-watchd.lock"), "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)                # a check started 30 s ago and runs
            open(os.path.join(box.state, prwatch.CHECK_NOW_FILE), "w").close()
            level, text, w = chip(70, 0.5)
            self.assertEqual((level, w["checking"], w["asked"]), ("green", True, True))
        os.remove(os.path.join(box.state, prwatch.CHECK_NOW_FILE))
        box.edit_config(lambda c: c.update(check_interval=60))
        self.assertEqual(chip(0.5, 7)[:2], ("green", "OK"), "a 7 min check at 1 min, ended 30 s ago")
        with open(os.path.join(box.state, prwatch.DONE_FILE), "w") as out:
            out.write(stamp(now) + "\n")                  # a check that broke: it ended, health.json stayed
        w = self.api.status()["watcher"]
        self.assertEqual((w["lastEnd"], w["lastFinished"]), (stamp(now), stamp(now - timedelta(seconds=30))))
        os.remove(os.path.join(box.state, prwatch.DONE_FILE))   # a version from before the mark
        w = self.api.status()["watcher"]
        self.assertEqual((w["lastEnd"], w["lastFinished"]), (stamp(now - timedelta(seconds=30)),) * 2)
        self.assertIn("Last check: ended ", box.run(["bin/pr-watch-ctl.sh", "status"]).stdout)

    def test_an_interval_that_is_not_a_number_keeps_the_page_up(self):
        """Finding: check_interval "1m", written by hand, made /api/status fail: the page said "Dashboard server
        stopped", and Settings, where the field shows red, could not be reached. The page counts it as its default;
        the watcher checks nothing (test_watcher.Schedule), and the Config line says why."""
        box = self.box
        load_plist(box, install_plist(box))
        box.edit_config(lambda c: c.update(check_interval="1m"))
        checks(box, finished=datetime.now(timezone.utc) - timedelta(minutes=10))
        self.assertEqual(self.api.status()["watcher"]["interval"], 60)
        lines = self.lines()
        self.assertEqual((lines["config"][0], lines["watcher"]),
                         ("red", ("red", "last check 10 min ago: each check stops at its start, as its check_interval "
                                         "is not a number")))
        self.assertEqual([message for message in errors(box) if message.startswith("Watcher")], [],
                         "no critical of its own: the Config line names the cause")

    def test_each_line_that_is_not_green_says_why(self):
        box = self.box
        load_plist(box, install_plist(box))
        now = datetime.now(timezone.utc)
        checks(box, finished=now - timedelta(minutes=10), repos={
            "api": {"ok": True, "lastGoodAt": stamp(now - timedelta(minutes=10))},
            "web": {"ok": False, "step": "watch", "error": "gh: Server Error (HTTP 500)",
                    "since": stamp(now - timedelta(hours=1)), "lastGoodAt": stamp(now - timedelta(hours=2))}})
        with open(os.path.join(box.state, "update.json"), "w") as out:
            json.dump({"checkedAt": stamp(now), "error": "git fetch: could not read from remote"}, out)
        box.hosts(lambda h: h["github.com"].update(login="other-user"))
        lines = self.lines(fresh=True)
        since = prwatch.when(stamp(now - timedelta(hours=1)))   # "yesterday 23:30" just after midnight
        self.assertEqual({part: lines[part] for part in ("repo:api", "repo:web", "login:github.com", "updates")}, {
            "repo:api": ("amber", "last good check 10 min ago"),
            "repo:web": ("red", f"watch failing since {since} (last good check 2 h ago): gh: Server Error (HTTP 500)"),
            "login:github.com": ("red", "logged in as other-user, not octo-reviewer: nothing is posted"),
            "updates": ("amber", "the last look failed: git fetch: could not read from remote")})
        record = errors(box)["gh on github.com: logged in as someone else"]
        self.assertEqual((record["severity"], record["source"]), ("critical", "health"))
        self.assertEqual(sorted(errors(box)), ["Watcher: no check for 3 intervals",
                                               "gh on github.com: logged in as someone else"],
                         "a failing repo and a failed look for updates report themselves")

    def test_github_out_of_reach_is_no_login_problem(self):
        """Finding: with the network or the VPN down, gh auth status says "the token is invalid", and the health check
        sent a critical "not logged in" every 30 min. It asks as the watcher does (gh api user)."""
        box = self.box
        box.hosts(lambda h: h["github.com"].update(state="down"))
        level, text = self.lines(fresh=True)["login:github.com"]
        self.assertEqual((level, text), ("amber", "Can't reach github.com from this Mac: error connecting to api.github.com check "
                                                  "your internet connection or https://githubstatus.com"))
        self.assertEqual([message for message in errors(box) if message.startswith("gh on")], [])
        self.assertEqual(self.notified("gh on github.com: not logged in"), [])
        result = box.run([os.path.join(os.path.dirname(TESTS), "tests", "fake-gh", "gh"), "auth", "status"])
        self.assertEqual(result.returncode, 1, "the fake answers as real gh does")
        self.assertIn("X Failed to log in to github.com account octo-reviewer", result.stderr)

    def test_manual_is_a_choice_not_a_problem(self):
        box = self.box
        plist = install_plist(box)
        load_plist(box, plist)
        ten = datetime.now(timezone.utc) - timedelta(minutes=10)
        checks(box, finished=ten, repos={"api": {"ok": True, "lastGoodAt": stamp(ten)},
                                         "web": {"ok": True, "lastGoodAt": stamp(ten)}})
        box.edit_config(lambda c: c.update(check_interval=0))
        self.assertEqual(self.lines()["watcher"],
                         ("green", "manual: checks only when you press Check now · last check 10 min ago"),
                         "its start every 5 min only looks for updates: no check, and no stop either")
        self.assertEqual(errors(box), {})

    def test_off_is_a_choice_not_a_problem(self):
        """Shut down: the job is not loaded, and that is no critical "not loaded" (no error at all), and no repo is
        late."""
        box = self.box
        install_plist(box)
        old = datetime.now(timezone.utc) - timedelta(hours=5)
        checks(box, finished=old, repos={"api": {"ok": True, "lastGoodAt": stamp(old)},
                                         "web": {"ok": True, "lastGoodAt": stamp(old)}})
        with open(os.path.join(box.state, prwatch.OFF_FILE), "w") as out:
            json.dump({"since": stamp(old)}, out)
        lines = self.lines()
        self.assertEqual((lines["watcher"], lines["repo:api"][0]),
                         (("amber", f"off since {prwatch.when(stamp(old))}: no PR checks, no reviews, no updates"),
                          "green"))
        self.assertEqual(errors(box), {})

    def test_its_times_name_their_day_as_the_pages_do(self):
        """On a fixed clock in Tokyo (Monday 28 Sept, 12:00; no summer time there): shut down since Saturday, a repo
        failing since yesterday, background reviews none started since Friday. `health` says the red line alone: the
        others stay on the Errors panel's Health section."""
        box = self.box
        load_plist(box, install_plist(box))
        box.background_on()
        checks(box, finished=utc("2026-09-28T02:50:00Z"), repos={
            "api": {"ok": True, "lastGoodAt": "2026-09-28T02:50:00Z"},
            "web": {"ok": False, "step": "watch", "error": "gh: Server Error (HTTP 500)", "since": "2026-09-27T05:41:00Z",
                    "lastGoodAt": "2026-09-27T05:30:00Z"}})
        with open(os.path.join(box.state, prwatch.OFF_FILE), "w") as out:
            json.dump({"since": "2026-09-25T18:11:00Z", "by": "shut down"}, out)
        os.makedirs(os.path.join(box.state, "background"), exist_ok=True)
        with open(os.path.join(box.state, "background", "failing.json"), "w") as out:
            json.dump({"": {"why": "Claude Code is not logged in (claude auth login)", "since": "2026-09-25T00:30:00Z"}}, out)
        result = box.run(["bin/prwatch.py", "health"], env={"PR_WATCH_NOW": "2026-09-28T03:00:00Z", "TZ": "Asia/Tokyo"})
        self.assertEqual(result.stdout.splitlines()[0], "Background reviews: none started since Fri 09:30: Claude Code is "
                         "not logged in (claude auth login) · app · background", result.stdout)

    def test_in_manual_only_a_check_now_that_started_no_check_is_late(self):
        box = self.box
        load_plist(box, install_plist(box))
        checks(box, finished=datetime.now(timezone.utc) - timedelta(hours=5))
        box.edit_config(lambda c: c.update(check_interval=0))
        self.assertEqual(self.lines()["watcher"], ("green", "manual: checks only when you press Check now · last check 5 h ago"))
        flag = os.path.join(box.state, prwatch.CHECK_NOW_FILE)
        open(flag, "w").close()                             # Check now, just pressed: the start it asks for takes it
        self.assertEqual(self.lines()["watcher"][0], "green")
        old = time.time() - 6 * 60
        os.utime(flag, (old, old))                          # still there after the next update tick, which takes it too
        self.assertEqual(self.lines()["watcher"], ("red", "Check now 6 min ago started no check (last check 5 h ago)"))
        self.assertEqual(errors(box)["Watcher: Check now started no check"]["severity"], "critical")
        os.remove(flag)                                     # taken: the check ran
        checks(box, finished=datetime.now(timezone.utc))
        self.assertRegex(" ".join(self.lines()["watcher"]), r"^green manual: checks only when you press Check now · "
                                                            r"last check \d s ago$")
        self.assertTrue(errors(box)["Watcher: Check now started no check"]["recoveredAt"])

    def test_background_reviews_say_whether_one_can_start(self):
        box = self.box
        self.assertNotIn("background", self.lines(), "no line while background reviews are off")
        box.background_on()
        self.assertEqual(self.lines()["background"], ("green", "tmux and Claude Code ready · none running"))
        folder, now = os.path.join(box.state, "background"), datetime.now(timezone.utc)
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"review-api-215": {"name": "review-api-215", "repo": "api", "pr": 215, "session": "5e55a0b1",
                                            "startedAt": stamp(now), "limit": 30, "stay": 30}}, out)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 220, "lines": 5, "why": "auto", "at": stamp(now)}], out)
        self.assertEqual(self.lines()["background"], ("green", "tmux and Claude Code ready · reviewing api #215 · 1 waiting"))
        hour = now - timedelta(hours=1)
        with open(os.path.join(folder, "failing.json"), "w") as out:
            json.dump({"": {"why": "Claude Code is not logged in (claude auth login)", "since": stamp(hour)}}, out)
        code, answer = self.api.call("/api/health")
        [line] = [line for line in answer["checks"] if line["id"] == "background"]
        self.assertEqual((line["level"], line["text"]), ("red", f"none started since {prwatch.when(stamp(hour))}: "
                                                                "Claude Code is not logged in (claude auth login)"))
        self.assertTrue(line["fix"].startswith("Log Claude Code in: claude auth login"), line["fix"])
        with open(os.path.join(folder, "failing.json"), "w") as out:   # one PR's own start: it waits, the others start
            json.dump({"api#220": {"why": "tmux: command too long", "since": stamp(hour)}}, out)
        code, answer = self.api.call("/api/health")
        [line] = [line for line in answer["checks"] if line["id"] == "background"]
        self.assertEqual((line["level"], line["text"]), ("amber", f"api #220 not started since {prwatch.when(stamp(hour))}: "
                                                                  "tmux: command too long · reviewing api #215 · 1 waiting"))
        self.assertTrue(line["fix"].endswith("This PR waits and is tried again at each check; the others start."),
                        line["fix"])
        with open(os.path.join(folder, "failing.json"), "w") as out:   # two: each its own reason
            json.dump({"api#220": {"why": "tmux: command too long", "since": stamp(hour)},
                       "web#81": {"why": "tmux: no space left", "since": stamp(now)}}, out)
        self.assertEqual(self.lines()["background"],
                         ("amber", f"api #220 not started since {prwatch.when(stamp(hour))}: tmux: command too long; "
                                   f"web #81 not started since {prwatch.when(stamp(now))}: tmux: no space left · "
                                   "reviewing api #215 · 1 waiting"))
        os.remove(os.path.join(box.home, ".claude", "skills", "pr-review", "SKILL.md"))
        self.assertEqual(self.lines()["background"], ("amber", "none can start: the pr-review skill is not installed"))
        self.assertEqual([message for message, record in errors(box).items() if record["source"] == "health"], [],
                         "bin/background.py reports these itself, at each check")
        box.edit_config(lambda c: c["auto_review"].update(background=False))
        self.assertNotIn("background", self.lines())

    def test_a_state_folder_it_cannot_write_to_is_a_notification(self):
        """Finding: errors.log lives in that folder, so the critical record could not be written and nothing was
        announced."""
        os.chmod(self.box.state, 0o500)
        self.addCleanup(os.chmod, self.box.state, 0o755)
        level, text = self.lines()["state"]
        self.assertEqual((level, text.startswith(f"cannot write to {self.box.state}: ")), ("red", True), text)
        self.lines()
        self.assertEqual([n[n.index("-subtitle") + 1] for n in self.notified("State folder: cannot write to it")],
                         ["Critical · health"], "once: the dashboard keeps what it said")
        self.assertEqual(errors(self.box), {})
        os.chmod(self.box.state, 0o755)
        self.assertEqual(self.lines()["state"][0], "green")

    def test_a_config_that_does_not_parse_is_its_own_line(self):
        """Finding: the other lines then used the defaults (another label and state folder), the command crashed and
        /api/activity dropped the connection. Finding: the watcher, which stops at each start, also sent a critical
        "no check for 3 intervals" with a fix that does not help, and the Config fix sent you to Settings, which
        cannot open."""
        box = self.box
        plist = install_plist(box)
        with open(box.config, "a") as out:
            out.write("{")
        lines = self.lines()
        self.assertEqual(lines["config"][0], "red")
        self.assertTrue(lines["config"][1].startswith("config.json does not parse: line "), lines["config"])
        self.assertEqual((lines["watcher"], lines["state"]), (("red", "not loaded: nothing is checked"),
                                                              ("green", f"{box.state} is writable")),
                         "checked with the dashboard's own label and state folder")
        [record] = [record for message, record in errors(box).items()
                    if message.startswith("Config: config.json does not parse: ")]
        self.assertEqual((record["severity"], record["fixHint"]), ("critical", f"Fix {box.config} by hand."))
        load_plist(box, plist)
        checks(box, finished=datetime.now(timezone.utc) - timedelta(minutes=10))
        self.assertEqual(self.lines()["watcher"], ("red", "last check 10 min ago: each check stops at its start, as "
                                                          "config.json cannot be read"))
        self.assertEqual([message for message in errors(box) if message.startswith("Watcher")], ["Watcher: not loaded"],
                         "no critical of its own: the Config line names the cause")
        self.assertEqual(self.api.call("/api/activity")[0], 200)
        result = box.run(["/usr/bin/python3", "bin/prwatch.py", "health"])
        self.assertEqual((result.returncode, result.stderr), (1, ""))
        self.assertTrue(result.stdout.startswith("Config: config.json does not parse: "), result.stdout)
        self.assertTrue(result.stdout.endswith(" · app · config\n"), result.stdout)

class BrokenConfig(unittest.TestCase):
    """From the error audit: one typo in config.json and the page loaded nothing, a restarted server died at start
    ("Traceback…" in the app's alert). Now the server starts with the last good version, the page says what is wrong
    with Undo last save, and the problem is one critical record, closed once config.json reads again."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        good = self.box.read("config.json")
        with open(self.box.config + ".bak", "w") as out:     # the version before the last save
            out.write(good)
        with open(self.box.config, "w") as out:              # a stray comma, by hand
            out.write(good.replace('"repos"', '"repos",', 1))
        self.good = json.loads(good)

    def test_the_server_starts_and_the_page_says_what_is_wrong(self):
        box = self.box
        proc, base, token = box.start_server()             # it used to die here, before its URL
        api = Client(base, token)
        data = api.status()
        problem = data["configProblem"]
        self.assertTrue(problem["text"].startswith("config.json does not parse: line "), problem)
        self.assertEqual((problem["path"], problem["hasBackup"]), (box.config, True))
        self.assertEqual(sorted(repo["name"] for repo in data["repos"]), ["api", "web"], "the last good settings")
        [record] = [record for message, record in errors(box).items() if message.startswith("Config: config.json")]
        self.assertEqual(record["severity"], "critical")
        self.assertIn("Undo last save", record["fixHint"])
        self.assertEqual(record["count"], 1, "said once, not at every read")
        code, answer = api.call("/api/summary")
        self.assertEqual((code, answer["critical"]), (200, True), "the menu-bar icon's red dot")
        code, answer = api.call("/api/config")
        self.assertEqual((code, answer["config"]), (200, None))
        self.assertEqual(answer["broken"], problem["text"])
        code, answer = api.call("/api/config", {"config": self.good})
        self.assertEqual(code, 400, "Settings showed no form of it: a Save would write over it")
        self.assertIn("Undo last save", answer["errors"]["_"])
        code, said = api.call("/api/config/undo")             # Undo last save's list: the file that does not read
        self.assertEqual((code, said["changes"], said["broken"]), (200, [], problem["text"]))
        code, answer = api.call("/api/config/rollback", {"mark": said["mark"]})
        self.assertEqual((code, answer["ok"]), (200, True), answer)
        self.assertEqual(json.loads(box.read("config.json"))["repos"], self.good["repos"])
        self.assertIn('"repos",', open(box.config + ".broken").read(), "the hand edit is kept apart")
        self.assertEqual(json.load(open(box.config + ".bak"))["repos"], self.good["repos"],
                         "the backup stays the last good version: a second Undo never brings the typo back")
        self.assertTrue(box.wait_for(lambda: api.call("/api/status")[1].get("configProblem", "?") is None),
                        "it reads again (no check ran yet: no cards to wait for)")
        [record] = [record for message, record in errors(box).items() if message.startswith("Config: config.json")]
        self.assertTrue(record["recoveredAt"], "closed once it reads again")
        code, said = api.call("/api/config/undo")
        self.assertEqual((said["changes"], said["why"]), ([], "The last save changed nothing that is still different."))
        with open(box.config + ".bak", "w") as out:          # Undo last save applies exactly what its list says
            json.dump(dict(json.loads(box.read("config.json")), title="Before", errors={"still_failing_minutes": 47}), out)
        code, said = api.call("/api/config/undo")
        self.assertEqual([change["key"] for change in said["changes"]], ["errors.still_failing_minutes", "title"])
        code, answer = api.call("/api/config/rollback", {"mark": "an older list"})
        self.assertEqual((code, answer["ok"]), (400, False), "config.json moved since the list: nothing restored")
        code, answer = api.call("/api/config/rollback", {"mark": said["mark"]})
        self.assertEqual((code, answer["ok"]), (200, True), answer)
        saved = json.loads(box.read("config.json"))
        self.assertEqual((saved["title"], saved["errors"]["still_failing_minutes"]), ("Before", 47))
        logged = [line for line in box.read("state/settings.log").splitlines() if " config changed: " in line][-1]
        self.assertEqual(re.findall(r"(?:changed: |, )([\w.]+): ", logged), ["errors.still_failing_minutes", "title"],
                         "settings.log names the same keys, and nothing else")

    def test_without_a_backup_the_defaults_and_fix_by_hand(self):
        box = self.box
        os.remove(box.config + ".bak")
        proc, base, token = box.start_server()
        api = Client(base, token)
        self.assertFalse(api.status()["configProblem"]["hasBackup"])
        [line] = [line for line in api.call("/api/health")[1]["checks"] if line["id"] == "config"]
        self.assertEqual((line["level"], line["fix"]), ("red", f"Fix {box.config} by hand."))
        code, answer = api.call("/api/update", {})
        self.assertEqual((code, answer["ok"]), (409, False), "its setup step after the swap would die on it")
        self.assertIn("Undo last save first", answer["message"])
        code, answer = api.call("/api/setup/state")
        self.assertEqual((code, answer["configured"]), (200, True), "Re-run setup, not a first setup")
        fixed = box.read("config.json").replace('"repos",', '"repos"', 1)
        with open(box.config, "w") as out:                   # fixed by hand
            out.write(fixed)
        self.assertTrue(box.wait_for(lambda: api.call("/api/status")[1].get("configProblem", "?") is None),
                        "it reads again (no check ran yet: no cards to wait for)")
        self.assertEqual([line["level"] for line in api.call("/api/health")[1]["checks"] if line["id"] == "config"],
                         ["green"])


class HealthLoop(unittest.TestCase):
    def test_the_dashboard_runs_the_check_by_itself(self):
        """With nobody on the page, a watcher that is not loaded reaches Errors (every 5 min; here every 0.3 s)."""
        with Sandbox() as box:
            install_plist(box)
            box.start_server(env={"PR_WATCH_HEALTH_EVERY": "0.3"})
            self.assertTrue(box.wait_for(lambda: "Watcher: not loaded" in errors(box), timeout=30),
                            "no /api/health call: the loop did it")


class Activity(unittest.TestCase):
    def test_everything_done_under_your_name_newest_first_filtered_and_paged(self):
        with Sandbox() as box:
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, answer = api.call("/api/activity")
            self.assertEqual(code, 200)
            self.assertEqual([(item["kind"], item["text"]) for item in answer["items"]], [
                ("review", "api #214 review pass running (session 5e55a0b1)"),
                ("review", "api #214 review pass done at 2140000"),
                ("guard", "web #80 held: checks ran on old main"),
                ("review", "web #77 review pass done at 0770000"),
                ("review", "api #203 review pass done at 2030000"),
                ("review", "api #209 review pass done at 2090000"),
                ("review", "web #80 review pass done at 0800000"),
                ("review", "web #81 review pass done at 0810000"),
                ("guard", "api #205 released: checks now on latest main"),
                ("guard", "api #205 held: checks ran on old main"),
                ("guard", "web #74 released: checks now on latest main"),
                ("guard", "web #74 held: conflicts with main")],
                "the seeded actions.log (the old Stale-main guard's lines: one kind), the review marks and a claim")
            self.assertEqual(answer["items"][2]["url"], "https://github.com/acme/web/pull/80")
            self.assertEqual((answer["kinds"], answer["repos"], answer["page"], answer["pages"], answer["total"]),
                             ({"guard": 5, "review": 7, "update": 0, "config": 0}, ["api", "web"], 1, 1, 12))
            _, held = api.call("/api/activity?kind=guard&repo=web")
            self.assertEqual([item["text"] for item in held["items"]], ["web #80 held: checks ran on old main",
                                                                        "web #74 released: checks now on latest main",
                                                                        "web #74 held: conflicts with main"])
            _, saved = api.call("/api/config")
            self.assertEqual(api.call("/api/config", {"config": dict(saved["config"], title="Other title")})[0], 200)
            _, changed = api.call("/api/activity?kind=config")
            self.assertEqual([(item["text"], item["url"], item["repo"]) for item in changed["items"]],
                             [("Settings changed: title: Test PR watch → Other title (dashboard: Settings)", None, None)])
            start = datetime.now(timezone.utc)
            posted = "https://github.com/acme/web/pull/81#pullrequestreview-9"
            with open(os.path.join(box.state, "actions.log"), "a") as log:
                log.write(f"{stamp(start - timedelta(seconds=1))} web PR 81: request changes: Checks ran against "
                          f"main@a1a1a1a; main is now b2b2b2b. Rebase on main and push so they run again. · {posted}\n")
                for i in range(30):
                    log.write(f"{stamp(start + timedelta(seconds=i))} api PR {300 + i}: unblocked from the dashboard\n")
            _, first = api.call("/api/activity")
            self.assertEqual((first["pages"], first["total"], len(first["items"]), first["items"][0]["text"]),
                             (3, 44, 20, "api #329 unblocked by you"))
            _, held = api.call("/api/activity?kind=guard&repo=web")
            self.assertEqual((held["items"][0]["text"], held["items"][0]["url"]), ("web #81 held: checks ran on old main", posted),
                             "the hold itself, as the line names it")
            _, last = api.call("/api/activity?page=9")
            self.assertEqual((last["page"], len(last["items"]), last["items"][-1]["text"]),
                             (3, 4, "web #74 held: conflicts with main"), "past the end: the last page")



class Logs(unittest.TestCase):
    def test_a_log_read_for_the_logs_sheet_paged_and_followed(self):
        """/api/logs: the entries of events.log or errors-history.log, oldest first. An event comes with its repo, PR,
        link, kind (its icon) and its words as the Logs sheet's row shows them: the event, then its lines and the
        review decision as details. after= the lines since the last answer (whole lines only), before= the ones
        before (Show older); a line with no time is skipped; a log not written yet has none; a wrong token or name
        is refused (actions.log is the Activity tab's, through /api/activity). /logs, the Logs window's address of
        before, leads to the sheet."""
        with Sandbox() as box:
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, events = api.call("/api/logs?name=events")
            self.assertEqual(code, 200)
            self.assertEqual([(l["repo"], l["number"], l["kind"], l["text"], l["details"]) for l in events["lines"]], [
                ("web", 81, "new", "new PR by lena · Move the footer", ["120 lines", "review: notify only (off)"]),
                ("web", 80, "push", "pushed 0700000 → 0800000", ["52 lines", "review: auto"]),
                ("api", 209, "reply", "new replies or reviews from james", ["291 lines", "review: auto"])])
            self.assertEqual((events["file"], events["total"], events["older"], events["path"]),
                             ("events.log", 3, False, os.path.join(box.state, "events.log")))
            self.assertEqual(events["lines"][0]["url"], "https://github.com/acme/web/pull/81")
            start = datetime.now(timezone.utc)
            with open(os.path.join(box.state, "events.log"), "a") as log:
                log.write(f"{stamp(start)} api PR 205 (10 lines): pushed 2050000 -> 2050001 · review: auto\n"
                          "  a second line of an older multi-line error\n"
                          f"{stamp(start)} pr-watch update available v9.9.9\n"
                          f"{stamp(start)} web PR 90 (3 lines): new PR by mia: Fix")   # being written: not yet
            _, new = api.call(f"/api/logs?name=events&after={events['end']}")
            self.assertEqual([(l["repo"], l["number"], l["kind"], l["text"], l["url"]) for l in new["lines"]], [
                ("api", 205, "push", "pushed 2050000 → 2050001", "https://github.com/acme/api/pull/205"),
                (None, None, "update", "pr-watch update available v9.9.9", None)])
            self.assertNotIn("total", new)
            _, one = api.call(f"/api/logs?name=events&after={events['end']}&limit=1")
            _, two = api.call(f"/api/logs?name=events&after={one['end']}&limit=1")
            self.assertEqual([[l["number"] for l in answer["lines"]] for answer in (one, two)], [[205], [None]],
                             "over the limit: the rest at the next ask")
            with open(os.path.join(box.state, "events.log"), "a") as log:
                log.write(" the footer\n")
            _, rest = api.call(f"/api/logs?name=events&after={new['end']}")
            self.assertEqual([(l["number"], l["text"]) for l in rest["lines"]], [(90, "new PR by mia · Fix the footer")])
            _, again = api.call(f"/api/logs?name=events&after={rest['end']}")
            self.assertEqual((again["lines"], again["end"]), ([], rest["end"]), "nothing new")
            _, last = api.call("/api/logs?name=events&limit=2")
            self.assertEqual(([l["number"] for l in last["lines"]], last["older"], last["total"]), ([None, 90], True, 6))
            _, before = api.call(f"/api/logs?name=events&limit=2&before={last['lines'][0]['n']}")
            self.assertEqual(([l["number"] for l in before["lines"]], before["older"]), ([209, 205], True))
            _, first = api.call(f"/api/logs?name=events&limit=5&before={before['lines'][0]['n']}")
            self.assertEqual(([l["number"] for l in first["lines"]], first["older"]), ([81, 80], False))
            os.replace(os.path.join(box.state, "events.log"), os.path.join(box.state, "events.old"))
            _, missing = api.call("/api/logs?name=events")
            self.assertEqual((missing["lines"], missing["total"]), ([], 0))
            with open(os.path.join(box.state, "events.log"), "w") as log:
                log.write(f"{stamp(start)} web PR 91 (1 line): pushed a -> b\n")
            _, reset = api.call(f"/api/logs?name=events&after={rest['end']}")
            self.assertEqual((reset.get("reset"), [l["number"] for l in reset["lines"]]), (True, [91]),
                             "a log started again: all of it")
            with open(os.path.join(box.state, "errors-history.log"), "w") as log:
                log.write(json.dumps({"at": stamp(start), "id": "abc123", "source": "watcher", "severity": "error",
                                      "repo": "web", "message": "web watch failed: HTTP 502", "detail": "Traceback"})
                          + "\n{half\n")
            _, errors = api.call("/api/logs?name=errors")
            self.assertEqual([(l["at"], l["source"], l["severity"], l["repo"], l["message"], l["detail"])
                              for l in errors["lines"]],
                             [(stamp(start), "watcher", "error", "web", "web watch failed: HTTP 502", "Traceback")],
                             "every error as it happened; a line that is no JSON: skipped")
            self.assertEqual((errors["file"], errors["path"]),
                             ("errors-history.log", os.path.join(box.state, "errors-history.log")))
            for query in ("name=actions", "name=x", "name=events&after=x", "name=events&after=1&before=2",
                          "name=events&before=-1"):
                self.assertEqual(api.call("/api/logs?" + query)[0], 400, query)
            self.assertEqual(api.call("/api/logs?name=events", token=False)[0], 403)
            where = urllib.parse.urlparse(base)           # /logs, the Logs window's address: the sheet's Events tab
            connection = http.client.HTTPConnection(where.hostname, where.port, timeout=30)
            self.addCleanup(connection.close)
            connection.request("GET", f"/logs?t={token}")
            answer = connection.getresponse()
            self.assertEqual((answer.status, answer.getheader("Location")), (302, f"/?t={token}#logs/events"))
            self.assertEqual(api.call("/logs", token=False)[0], 403)

    def test_show_the_file_in_finder(self):
        """reveal-log shows the Events or Errors tab's log in Finder (open -R); one not written yet opens its
        folder. Any other name is refused, and the old open-events and open-log actions are gone."""
        with Sandbox() as box:
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, answer = api.call("/api/action", {"action": "reveal-log", "name": "events"})
            self.assertEqual((code, answer["message"]), (200, "events.log shown in Finder"))
            self.assertEqual(box.lines("open.log")[-1][-2:], ["-R", os.path.join(box.state, "events.log")])
            if os.path.exists(os.path.join(box.state, "errors-history.log")):
                os.remove(os.path.join(box.state, "errors-history.log"))
            code, answer = api.call("/api/action", {"action": "reveal-log", "name": "errors"})
            self.assertEqual((code, answer["message"]), (200, "errors-history.log is not written yet: its folder is open"))
            self.assertEqual(box.lines("open.log")[-1][-1], box.state)
            for body in ({"action": "reveal-log", "name": "../config"}, {"action": "reveal-log", "name": "actions"},
                         {"action": "open-events"}, {"action": "open-log"}):
                self.assertEqual(api.call("/api/action", body)[0], 400, body)

    def test_logs_folder_and_support_bundle(self):
        """The Errors panel's Logs folder opens the state folder in Finder; Support bundle makes a zip of the logs
        and state in <state_dir>/support and shows it in Finder."""
        with Sandbox() as box:
            proc, base, token = box.start_server()
            api = Client(base, token)
            code, answer = api.call("/api/action", {"action": "reveal-logs"})
            self.assertEqual((code, answer["message"]), (200, f"Logs folder open in Finder: {box.state}"))
            self.assertEqual(box.lines("open.log")[-1], [box.state])
            code, answer = api.call("/api/action", {"action": "support-bundle"})
            self.assertEqual(code, 200, answer)
            self.assertIn("Support bundle saved on the Mac: pr-watch-support-", answer["message"])
            [made] = os.listdir(os.path.join(box.state, "support"))
            self.assertEqual(box.lines("open.log")[-1], ["-R", os.path.join(box.state, "support", made)])
            with zipfile.ZipFile(os.path.join(box.state, "support", made)) as bundle:
                self.assertIn("events.log", bundle.namelist())
                self.assertIn("version", json.loads(bundle.read("about.json")))


class Reload(unittest.TestCase):
    def test_a_new_interval_needs_no_reload_and_a_new_label_keeps_the_fake_gh_first_in_the_job(self):
        """The watcher reads check_interval at each start (every 10 s): a Settings save of it alone reloads nothing."""
        with Sandbox() as box:
            box.install()
            proc, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            api = Client(base, token)
            _, saved = api.call("/api/config")
            before = len(box.launchctl())
            code, answer = api.call("/api/config", {"config": dict(saved["config"], check_interval=90)})
            self.assertEqual(code, 200, answer)
            self.assertIn("checking every 90 s, no reload needed", answer["applied"])
            self.assertEqual([call for call in box.launchctl()[before:] if call[0] in ("bootout", "bootstrap")], [])
            self.assertEqual(api.status()["watcher"]["interval"], 90, "the countdown follows")
            code, answer = api.call("/api/config", {"config": dict(saved["config"], check_interval=90, label="test.pr-watch.other")})
            self.assertEqual(code, 200, answer)
            self.assertIn("watcher reloaded (test.pr-watch.other, every 90 s)", answer["applied"])
            path = os.path.join(box.home, "Library", "LaunchAgents", "test.pr-watch.other.plist")
            with open(path, "rb") as source:
                job = plistlib.load(source)
            self.assertEqual((job["StartInterval"], job["RunAtLoad"], job["EnvironmentVariables"]["PR_WATCH_TICK"]),
                             (10, True, "1"), "a start every 10 s, which checks only when a check is due")
            self.assertTrue(job["EnvironmentVariables"]["PATH"].startswith(os.path.join(os.path.dirname(TESTS), "tests", "fake-gh") + ":"),
                            job["EnvironmentVariables"]["PATH"])


class UiKept(unittest.TestCase):
    """The maintainer: "when I restarted my theme was back to dark". The theme lived in the page's storage, which
    belongs to its port, and a restart often took a new one. pr-watch keeps it now, and a start takes its port back."""

    def test_the_theme_is_kept_by_pr_watch_and_given_to_each_page_of_a_server_on_another_port(self):
        with Sandbox() as box:
            box.install()
            env = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
            proc, base, token = box.start_server(env=env)
            api, ui = Client(base, token), os.path.join(box.state, "ui.json")
            self.assertIn("const UI_SAVED = {};", api.call("/")[1], "none kept yet: the page's own copy, else Auto")
            for wrong in ({}, {"theme": "cosmic</script>"}, {"theme": 3}, {"other": "x"}):
                code, answer = api.call("/api/ui", wrong)
                self.assertEqual((code, answer["ok"]), (400, False), wrong)
            self.assertFalse(os.path.exists(ui))
            self.assertEqual(api.call("/api/ui", {"theme": "cosmic"}), (200, {"ok": True, "ui": {"theme": "cosmic"}}))
            self.assertEqual(os.stat(ui).st_mode & 0o777, 0o600)
            self.assertEqual(api.status()["ui"], {"theme": "cosmic"}, "open pages follow at their next read")
            box.stop(proc)
            port = int(base.rsplit(":", 1)[1])
            hold = socket.socket()
            hold.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            hold.bind(("127.0.0.1", port))
            hold.listen()
            try:                                          # its port stays taken: a new one, after a short wait
                proc, other, token = box.start_server(env=dict(env, PR_WATCH_PORT_WAIT="0.5"))
            finally:
                hold.close()
            self.assertNotEqual(other, base)
            for path in ("/", "/panel", "/setup"):
                code, html = Client(other, token).call(path)
                self.assertIn('const UI_SAVED = {"theme": "cosmic"};', html, path)
                self.assertLess(html.index("UI_SAVED"), html.index("<body"), "before the page paints")

    def test_reduce_animations_is_kept_in_ui_json_beside_the_theme(self):
        with Sandbox() as box:
            box.install()
            proc, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
            api = Client(base, token)
            code, answer = api.call("/api/ui", {"motion": "fast"})
            self.assertEqual((code, answer["ok"]), (400, False))
            self.assertEqual(api.call("/api/ui", {"theme": "cosmic"})[0], 200)
            self.assertEqual(api.call("/api/ui", {"motion": "full"}),
                             (200, {"ok": True, "ui": {"theme": "cosmic", "motion": "full"}}))
            for path in ("/", "/panel", "/setup"):
                self.assertIn('"motion": "full"', api.call(path)[1], path)

    def test_a_start_takes_its_saved_port_back_once_it_frees_up(self):
        with Sandbox() as box:
            box.install()
            env = {"FAKE_LAUNCHCTL_NO_RUN": "1"}
            proc, base, _ = box.start_server(env=env)
            box.stop(proc)
            hold = socket.socket()
            hold.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            hold.bind(("127.0.0.1", int(base.rsplit(":", 1)[1])))
            hold.listen()
            threading.Timer(1.0, hold.close).start()      # the old one still closing, for a second
            proc, again, _ = box.start_server(env=env)
            self.assertEqual(again, base)


class IntervalPresets(unittest.TestCase):
    """The header's 1m 5m 15m 30m 1h: config.json, which the watcher reads at its next start; Manual or back also
    rewrites and reloads the LaunchAgent (fake launchctl)."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        installed = self.box.install()
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        self.proc, base, token = self.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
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

    def test_a_preset_saves_the_interval_and_reloads_nothing(self):
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, "checking every 5 min"), answer)
        self.assertEqual(self.reloads(before), [], "the watcher reads it at its next start")
        self.assertEqual((self.job()["StartInterval"], self.saved()), (10, 300))
        self.assertEqual(answer["status"]["watcher"]["interval"], 300, "the countdown and the lit button follow")
        self.assertFalse(os.path.exists(self.box.config + ".bak"), "a preset is a switch: Undo keeps the last Settings save")
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"], self.reloads(before)), (200, "checking every 5 min", []))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 3600})
        self.assertEqual((code, answer["message"], self.saved(), self.reloads(before)), (200, "checking every 1 h", 3600, []))

    def test_whats_new_after_updates_is_a_switch_in_config_json(self):
        """What's new's "Don't show this after updates" and its way back: update_show_whats_new, one settings.log line."""
        code, answer = self.api.call("/api/action", {"action": "whats-new", "on": "no"})
        self.assertEqual((code, answer["message"]), (400, "on: true or false"))
        self.assertNotIn("update_show_whats_new", self.box.read("config.json"))
        self.assertIs(answer["status"]["update"]["showWhatsNew"], True, "missing means on")
        code, answer = self.api.call("/api/action", {"action": "whats-new", "on": False})
        self.assertEqual((code, answer["message"]), (200, "after an update: a short note, not What's new"))
        with open(self.box.config) as source:
            self.assertIs(json.load(source)["update_show_whats_new"], False)
        self.assertIs(answer["status"]["update"]["showWhatsNew"], False)
        self.assertIn("update_show_whats_new: true → false (dashboard: What's new)", self.box.state_file("settings.log"))
        code, answer = self.api.call("/api/action", {"action": "whats-new", "on": True})
        self.assertEqual((code, answer["status"]["update"]["showWhatsNew"]), (200, True))

    def test_a_plist_of_an_older_version_is_rewritten_by_a_new_interval(self):
        """Finding: the plists the old and the new settings make were compared, not the file: a checkout pulled by hand
        kept its older plist, a full check every 60 s, while the page counted down an hour."""
        job = self.job()
        job["StartInterval"] = 60
        del job["EnvironmentVariables"]["PR_WATCH_TICK"]
        with open(self.plist, "wb") as out:
            plistlib.dump(job, out)
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 3600})
        self.assertEqual((code, answer["message"], self.reloads(before)), (200, "checking every 1 h", ["bootout", "bootstrap"]))
        self.assertEqual((self.job()["StartInterval"], self.job()["EnvironmentVariables"]["PR_WATCH_TICK"]), (10, "1"))

    def test_a_preset_mends_an_interval_that_is_not_a_number(self):
        self.box.edit_config(lambda c: c.update(check_interval="1m"))
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 60})
        self.assertEqual((code, answer["message"], self.saved(), self.reloads(before)), (200, "checking every 1 min", 60, []))

    def test_a_duration_is_taken_only_within_settings_rule(self):
        before = len(self.box.launchctl())
        for seconds in (20, "300", True, None, "0", False, -60):
            code, answer = self.api.call("/api/action", {"action": "interval", "seconds": seconds})
            self.assertEqual((code, answer["message"]), (400, "at least 30 seconds, or Manual"), seconds)
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 30, "after": True})
        self.assertEqual((code, answer["message"]), (400, "at least 1 min, or Manual"))
        self.assertEqual((self.saved(), self.job()["StartInterval"], self.reloads(before)), (60, 10, []))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 7200})
        self.assertEqual((code, answer["message"], self.saved()), (200, "checking every 2 h", 7200))
        self.assertEqual(answer["status"]["watcher"]["interval"], 7200)
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 5400, "after": True})
        self.assertEqual((code, answer["message"]), (200, "after hours: checking every 90 min"))
        self.assertEqual(json.load(open(self.box.config))["after_hours_interval"], 5400)
        self.assertEqual(answer["status"]["watcher"]["intervalRules"]["after"]["least"], 60)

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
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 300})
        self.assertEqual((code, answer["message"]), (200, "checking every 5 min, checking now"), answer)  # out of Manual: a check at once
        self.assertEqual(self.reloads(before), ["bootout", "bootstrap"])
        self.assertEqual((self.job()["StartInterval"], self.job()["RunAtLoad"]), (10, True))
        _, saved = self.api.call("/api/config")          # Settings: 0 is Manual, 10 is still too short
        for every, error in ((0, None), (10, "at least 30 seconds, or Manual")):
            code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=every), "check": True})
            self.assertEqual(answer["errors"].get("check_interval"), error, answer["errors"])
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=0)})
        self.assertEqual(code, 200, answer)
        self.assertIn(f"watcher reloaded (test.pr-watch.{self.box.id}, manual)", answer["applied"])
        self.assertEqual((self.reloads(before), self.job()["RunAtLoad"], self.saved()), (["bootout", "bootstrap"], False, 0))

    def test_a_pause_from_before_is_manual_at_the_start_and_said_once(self):
        """Pause is gone. A pause an older version left (it took the watcher out of launchd and disabled it) is
        Manual when the dashboard starts: check_interval 0, Manual's plist loaded again, and the page's one note
        ("Pause is now Manual"), with the interval it had, until it is closed."""
        with open(os.path.join(self.box.state, prwatch.PAUSE_FILE), "w") as out:
            json.dump({"since": "2030-01-01T10:00:00Z", "until": None}, out)
        for step in ("bootout", "disable"):
            self.box.run([self.box.env["PR_WATCH_LAUNCHCTL"], step, f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"])
        self.box.stop(self.proc)
        self.proc, base, token = self.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.api = Client(base, token)
        w = self.api.status()["watcher"]
        self.assertEqual((self.saved(), self.job()["RunAtLoad"], w["running"], w["interval"], w["pauseNote"]["interval"]),
                         (0, False, True, 0, 60))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, prwatch.PAUSE_FILE)))
        code, answer = self.api.call("/api/action", {"action": "pause-note-seen"})
        self.assertEqual((code, answer["status"]["watcher"]["pauseNote"]), (200, None))

    def test_a_watcher_that_does_not_load_is_a_critical_error(self):
        refused = os.path.join(self.box.fake, "launchd", f"test.pr-watch.{self.box.id}.refused")
        open(refused, "w").close()
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 0})   # Manual: a new plist
        self.assertEqual((code, answer["message"]), (400, "watcher not reloaded: launchctl bootstrap failed: Bootstrap "
                                                          "failed: 5: Input/output error"), answer)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["severity"], record["message"]),
                         ("background job", "critical", "The watcher is not loaded: launchctl bootstrap failed: "
                                                        "Bootstrap failed: 5: Input/output error"))
        self.assertIn("Power on", record["fixHint"])
        _, saved = self.api.call("/api/config")             # a Settings save that reloads it fails the same way
        code, answer = self.api.call("/api/config", {"config": dict(saved["config"], check_interval=900)})
        self.assertEqual(code, 400, answer)
        [record] = errors(self.box).values()
        self.assertEqual((record["source"], record["count"]), ("background job", 2), "one record, not a second one")
        os.remove(refused)
        code, answer = self.api.call("/api/action", {"action": "power-on"})   # launchd takes it again: Power on loads it
        self.assertEqual(code, 200, answer)
        self.assertEqual(answer["status"]["errors"], {"open": 1, "worst": "critical"}, "the badge stays until acknowledged")

    def test_check_now_and_power_on_that_launchctl_refuses_are_errors(self):
        job = self.job()
        job["EnvironmentVariables"]["PATH"] = "/usr/bin:/bin"     # no fake gh on it: the fake launchctl refuses it
        with open(self.plist, "wb") as out:
            plistlib.dump(job, out)
        code, answer = self.api.call("/api/action", {"action": "run"})
        self.assertEqual(code, 409, answer)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")),
                         "no flag left behind: in Manual the next start would check PRs by itself")
        self.box.run([self.box.env["PR_WATCH_LAUNCHCTL"], "bootout", f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"])
        self.assertEqual(self.api.status()["health"]["detail"], "The watcher is not loaded. Press Power on.")
        code, answer = self.api.call("/api/action", {"action": "power-on"})   # not loaded: Power on loads it, refused
        self.assertEqual(code, 500, answer)
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")),
                         "no flag left behind by a Power on that failed")
        self.assertEqual(sorted((r["source"], r["message"].split(": fake launchctl: ")[0]) for r in errors(self.box).values()),
                         [("background job", "Check now failed: Could not start a check"),
                          ("background job", "Power on: Could not start the watcher")])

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

        def health():
            [line] = [line for line in self.api.call("/api/health")[1]["checks"] if line["id"] == "watcher"]
            return line["level"], line["text"], line["fix"]
        self.assertEqual(health(), ("amber", f"runs {away['where']}, with its settings, not this copy",
                                    "Press Run it from here, on top of the dashboard."),
                         "that copy checks with its own settings: no stop of this one's")
        self.assertEqual([r["message"] for r in errors(self.box).values() if r["source"] == "health"], [])
        before = len(self.box.launchctl())
        code, answer = self.api.call("/api/action", {"action": "take-watcher"})
        self.assertEqual((code, answer["message"]), (200, f"the watcher runs this copy now: watcher reloaded "
                                                          f"(test.pr-watch.{self.box.id}, every 60 s)"), answer)
        self.assertEqual(self.reloads(before), ["bootout", "bootstrap"])
        self.assertEqual(self.job()["ProgramArguments"][-1], os.path.join(REPO, "bin", "pr-watchd.py"))
        self.assertIsNone(answer["status"]["watcher"]["elsewhere"])
        self.assertFalse(health()[1].startswith("runs "))
        self.assertEqual([item["text"] for item in self.api.call("/api/activity?kind=config")[1]["items"]],
                         [f"Watcher moved here from {away['where']}"], "in the Activity panel")
        self.elsewhere()
        installed = self.box.install()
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
    def test_only_check_now_checks(self):
        """Manual (check_interval 0): the install loads the watcher and starts no check; Check now does one."""
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(check_interval=0))
            installed = box.run(["./install.sh", "--no-app"])
            self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
            proc, base, token = box.start_server()
            api = Client(base, token)
            w = api.status()["watcher"]
            self.assertEqual((w["interval"], w["running"], w["lastCheck"], box.jobs()), (0, True, None, []))
            code, answer = api.call("/api/action", {"action": "run"})
            self.assertEqual(code, 200, answer)
            self.assertNotIn("held", answer["message"], "no hold any more")
            self.assertEqual(len(box.jobs()), 1)
            self.assertEqual([call for call in box.launchctl() if call[0] == "kickstart"],
                             [["kickstart", f"gui/{os.getuid()}/test.pr-watch.{box.id}"]],
                             "no -k: a start that runs goes on, and checks again at its end (test_watcher.Schedule)")
            self.assertEqual(box.mutations(), [])


class SwitchOnChecks(unittest.TestCase):
    """Item: "switching Auto review on checks at once" (DECISIONS "Turning automatic review on checks at once"): the
    maintainer toggled Auto review and nothing moved until the next check. Automatic review, a repo's Auto review
    and My PRs' Auto review switched on start a check, as Check now does (pr-watch-ctl.sh check_soon), from the page
    and the panel alike; off starts none, and in Manual only Check now checks."""

    def test_a_switch_turned_on_starts_a_check_and_off_none(self):
        with Sandbox() as box:
            box.install()
            flag = os.path.join(box.state, prwatch.CHECK_NOW_FILE)
            if os.path.exists(flag):
                os.remove(flag)                           # the install's own first check
            _, base, token = box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1"})   # a kickstart runs nothing
            api = Client(base, token)
            kicks = lambda: [call for call in box.launchctl() if call[0] == "kickstart"]  # noqa: E731
            flips = [("repo-auto-review", {"repo": "web"}), ("auto-review", {}), ("mine-review", {"panel": True})]
            for switch, more in flips:
                with self.subTest(switch=switch):
                    before = len(kicks())
                    code, answer = api.call("/api/action", dict(more, action=f"{switch}-off"))
                    self.assertEqual(code, 200, answer)
                    self.assertEqual((len(kicks()), os.path.exists(flag)), (before, False), "off starts nothing")
                    code, answer = api.call("/api/action", dict(more, action=f"{switch}-on"))
                    self.assertEqual(code, 200, answer)
                    self.assertEqual(len(kicks()), before + 1, "on: a check at once")
                    self.assertEqual(kicks()[-1], ["kickstart", f"gui/{os.getuid()}/test.pr-watch.{box.id}"],
                                     "no -k: a check that runs goes on and checks again right after it")
                    self.assertTrue(answer["status"]["watcher"]["asked"], "the answer says it: the cards' Next check")
                    os.remove(flag)
            box.edit_config(lambda c: c.update(check_interval=0))
            api.call("/api/action", {"action": "repo-auto-review-off", "repo": "web"})
            before = len(kicks())
            self.assertEqual(api.call("/api/action", {"action": "repo-auto-review-on", "repo": "web"})[0], 200)
            self.assertEqual((len(kicks()), os.path.exists(flag)), (before, False), "Manual: only Check now checks")


class WorkingHours(unittest.TestCase):
    """The working hours in the status and the fields next to the Automatic review switch (action "hours"), on a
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
        set_clock(self.clock, moment)

    def saved(self):
        with open(self.box.config) as source:
            return json.load(source)["auto_review"]

    def hours(self):
        with open(self.box.config) as source:
            return json.load(source)["working_hours"]

    def test_the_status_says_active_or_paused_and_each_card_why(self):
        data = self.api.status()
        self.assertEqual(data["autoReview"]["hours"], {"on": True, "from": "08:00", "to": "19:00", "window": "08:00–19:00",
                                                       "active": False, "text": "waits until tomorrow 08:00",
                                                       "afterEvery": 3600})
        self.assertEqual(pr(data, "api", 215)["review"], {"auto": False, "text": "notify only (outside 08:00–19:00)"})
        self.now("2026-09-25T22:59:00Z")                  # 07:59 the next day
        data = self.api.call("/api/status")[1]
        self.assertEqual(data["autoReview"]["hours"]["text"], "waits until 08:00")
        self.now("2026-09-25T23:00:00Z")
        data = self.api.call("/api/status")[1]
        self.assertEqual(data["autoReview"]["hours"]["text"], "active now")
        self.assertEqual(pr(data, "api", 215)["review"], {"auto": True, "text": "auto"})

    def test_a_pr_from_a_repos_first_look_waits_for_its_next_push(self):
        """The maintainer, on a repo just added: "why it is not starting, if higher overrides?". The first look reviews
        nothing by itself: while it is the PR's last event, its card says the review starts at the next push, not
        "review: auto"; rules that keep it from review say so as before; a push gives the rules' words back."""
        log = os.path.join(self.box.state, "events.log")
        with open(log, "a") as out:
            out.write("2026-09-25T12:00:00Z api PR 215 (2 lines): new · review: notify only (first look)\n")
        self.assertEqual(pr(self.api.status(), "api", 215)["review"],
                         {"auto": False, "text": "notify only (outside 08:00–19:00)"}, "21:30: the rules' words")
        self.now("2026-09-25T23:00:00Z")                  # 08:00 in Tokyo: in the hours
        self.assertEqual(pr(self.api.call("/api/status")[1], "api", 215)["review"],
                         {"auto": True, "text": "from the next push (repo just added)"})
        with open(log, "a") as out:
            out.write("2026-09-25T23:00:00Z api PR 215 (2 lines): pushed 2150000 -> 2150001 · review: auto\n")
        self.assertEqual(pr(self.api.call("/api/status")[1], "api", 215)["review"], {"auto": True, "text": "auto"},
                         "a push: what the rules say")

    def test_outside_the_hours_the_chip_gets_the_next_slow_check(self):
        checks(self.box, finished=utc("2026-09-25T12:00:00Z"))   # 21:00 in Tokyo
        self.assertEqual(self.api.status()["watcher"]["afterHours"],
                         {"every": 3600, "next": "2026-09-25T13:00:00Z", "from": "08:00"}, "an hour after the last check")
        self.box.edit_config(lambda c: c.update(after_hours_interval=0))
        self.assertEqual(self.api.call("/api/status")[1]["watcher"]["afterHours"]["next"], "2026-09-25T23:00:00Z",
                         "Off: the start of the hours, 08:00 in Tokyo")
        self.now("2026-09-25T23:00:00Z")
        self.assertIsNone(self.api.call("/api/status")[1]["watcher"]["afterHours"], "in the hours: the normal countdown")
        self.box.edit_config(lambda c: c.update(check_interval=0))
        self.now("2026-09-25T12:30:00Z")
        self.assertIsNone(self.api.call("/api/status")[1]["watcher"]["afterHours"], "Manual keeps its rule, day and night")

    def test_the_fields_next_to_the_switch_save_and_refuse_a_wrong_time(self):
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "20:00", "to": "7:00"})
        self.assertEqual((code, answer["message"]), (200, "Working hours: 20:00–07:00 (active now)"), answer)
        self.assertEqual(self.saved(), {"enabled": True, "max_lines": 400, "max_per_day": None, "background": False},
                         "the rest of auto_review is kept; its hours of before move to working_hours")
        self.assertEqual(self.hours(), {"from": "20:00", "to": "07:00"}, "no switch sent: none written (hours saved are on)")
        self.assertEqual(answer["status"]["autoReview"]["hours"]["text"], "active now", "the page shows it at once")
        self.assertFalse(os.path.exists(self.box.config + ".bak"), "like a switch: Undo keeps the last Settings save")
        for start, end in (("25:00", "19:00"), ("08:00", "7pm"), ("8", "19:00"), (None, 800)):
            code, answer = self.api.call("/api/action", {"action": "hours", "from": start, "to": end})
            self.assertEqual(code, 400, answer)
            self.assertRegex(answer["message"], r"^Not saved: \S+ is not a time of day, 24 h \(HH:MM, e\.g\. 08:00\)$")
        self.assertEqual(self.hours(), {"from": "20:00", "to": "07:00"}, "nothing written")
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "", "to": " "})
        self.assertEqual((code, answer["message"]), (200, "Working hours: 08:00–19:00 (waits until tomorrow 08:00)"),
                         "an empty field takes its default, as in Settings")
        self.assertEqual(self.hours(), {"from": "08:00", "to": "19:00"})

    def test_the_switch_turns_them_off_and_on_and_keeps_the_times(self):
        """Off: always working, at any hour (03:00 here: the pass decision is auto, no slow check); the times stay
        for when they go on again."""
        self.now("2026-09-25T18:00:00Z")                  # 03:00 in Tokyo
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "09:00", "to": "17:00", "on": False})
        self.assertEqual((code, answer["message"]), (200, "Working hours: off, always working"), answer)
        self.assertEqual(self.hours(), {"on": False, "from": "09:00", "to": "17:00"})
        data = answer["status"]
        self.assertEqual({key: data["autoReview"]["hours"][key] for key in ("on", "active", "text", "window")},
                         {"on": False, "active": True, "text": "always", "window": "always"}, "the page shows it at once")
        self.assertIsNone(data["watcher"]["afterHours"], "no after-hours check: the normal countdown")
        self.assertEqual(pr(self.api.status(), "api", 215)["review"], {"auto": True, "text": "auto"},
                         "a pass starts at 03:00")
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "09:00", "to": "17:00"})
        self.assertEqual((code, self.hours()["on"]), (200, False), "the fields alone keep the switch as it is")
        code, answer = self.api.call("/api/action", {"action": "hours", "from": "09:00", "to": "17:00", "on": True})
        self.assertEqual((code, answer["message"]), (200, "Working hours: 09:00–17:00 (waits until 09:00)"), answer)
        self.assertEqual(self.hours(), {"on": True, "from": "09:00", "to": "17:00"}, "the times came back")
        self.assertEqual(answer["status"]["watcher"]["afterHours"]["every"], 3600)

    def test_the_pills_after_hours_part_sets_after_hours_interval(self):
        """The pill's after-hours part writes after_hours_interval (a preset or a duration within Settings' rule;
        0: Manual after hours),
        never check_interval; nothing is reloaded."""
        checks(self.box, finished=utc("2026-09-25T12:00:00Z"))   # 21:00 in Tokyo: after hours
        with open(self.box.config) as source:
            interval = json.load(source)["check_interval"]
        for seconds, said in ((60, "after hours: checking every 1 min"), (0, "after hours: manual, only Check now checks")):
            code, answer = self.api.call("/api/action", {"action": "interval", "seconds": seconds, "after": True})
            self.assertEqual((code, answer["message"]), (200, said), answer)
            self.assertEqual(answer["status"]["watcher"]["afterHours"]["every"], seconds)
            with open(self.box.config) as source:
                saved = json.load(source)
            self.assertEqual((saved["after_hours_interval"], saved["check_interval"]), (seconds, interval))
        code, answer = self.api.call("/api/action", {"action": "interval", "seconds": 45, "after": True})
        self.assertEqual((code, answer["message"]), (400, "at least 1 min, or Manual"), "Settings' rule")


class ReviewSettings(unittest.TestCase):
    """Settings per repo and author on the cards: Not reviewed folded, never hidden; Comments only said on the card;
    a pass that left the approval to you (Approve by itself off) puts its card under Ready for your approval, and
    Approve posts your approval only at the head it reviewed."""
    HEAD = "2150000000000000000000000000000000000215"

    def test_levels_on_the_cards_and_approve_at_the_reviewed_head_only(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(groups={"frontend": ["mia"]}, rules=[
                {"author": "james", "review_level": "none"}, {"repo": "api", "group": "frontend", "review_level": "comments"}]))
            marks = json.loads(box.state_file("review/api.json"))
            marks["215"] = {"at": stamp(datetime.now(timezone.utc) - timedelta(minutes=5)), "head": self.HEAD,
                            "main": "a0" * 20, "ready": True}
            with open(os.path.join(box.state, "review", "api.json"), "w") as out:
                json.dump(marks, out)
            proc, base, token = box.start_server()
            api = Client(base, token)
            d = api.status()
            self.assertEqual((pr(d, "api", 209)["turn"], pr(d, "api", 209)["level"]), ("skipped", "none"),
                             "a Not reviewed PR: no Your turn, folded")
            self.assertEqual(pr(d, "api", 209)["reason"], "Not reviewed (james)")
            self.assertEqual((pr(d, "api", 214)["level"], pr(d, "api", 214)["levelWhy"]), ("comments", "api · frontend"))
            self.assertEqual(pr(d, "api", 215)["turn"], "ready")
            self.assertEqual(pr(d, "api", 215)["reason"], "Reviewed at 2150000: nothing outstanding, ready for your approval")
            self.assertIsNone(pr(d, "api", 215)["approvalDropped"], "nothing outstanding: no Approve again")

            code, answer = api.call("/api/approve", {"repo": "api", "pr": 209, "head": "2090000"})
            self.assertEqual((code, answer["ok"]), (409, False), "no pass left it ready")
            code, answer = api.call("/api/approve", {"repo": "api", "pr": 215, "head": "2150000"})
            self.assertEqual((code, answer["message"]), (200, "api #215 approved at 2150000"), answer)
            [approval] = [m for m in box.mutations() if m["method"] == "POST"]
            self.assertEqual((approval["path"], approval["fields"]["event"], approval["fields"]["commit_id"],
                              approval["fields"]["body"]),
                             ("repos/acme/api/pulls/215/reviews", "APPROVE", self.HEAD, "Approved: reviewed at 2150000."))
            self.assertNotIn("ready", json.loads(box.state_file("review/api.json"))["215"])
            calls = len(box.calls())
            self.assertEqual(pr(answer["status"], "api", 215)["turn"], "done",
                             "approved here: the card says so before the next check reads it on GitHub")
            self.assertEqual(box.calls()[calls:], [], "the answer reads no GitHub")

    def test_a_pass_running_on_a_not_reviewed_pr_keeps_its_card_under_not_reviewed(self):
        """Item: Review now on a Not reviewed PR runs Comments only; its card stays folded under Not reviewed and says
        what runs. api #214 holds a live lock."""
        with Sandbox() as box:
            box.edit_config(lambda c: c.update(groups={"frontend": ["mia"]}, rules=[{"group": "frontend", "review_level": "none"}]))
            proc, base, token = box.start_server()
            card = pr(Client(base, token).status(), "api", 214)
            self.assertTrue(card["liveLock"])
            self.assertEqual((card["turn"], card["level"]), ("skipped", "none"))
            self.assertTrue(card["reason"].startswith("Reviewing"), card["reason"])

    def test_approve_never_lifts_a_change_request_of_yours(self):
        """GitHub counts only your latest review: an approval over your change request (or a guard hold) would lift it."""
        with Sandbox() as box:
            marks = json.loads(box.state_file("review/api.json"))
            marks["215"] = {"at": stamp(datetime.now(timezone.utc)), "head": self.HEAD, "main": "a0" * 20, "ready": True}
            with open(os.path.join(box.state, "review", "api.json"), "w") as out:
                json.dump(marks, out)
            box.repo("acme/api", lambda data: data["reviews"].update({"215": [
                {"id": 21501, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                 "submitted_at": "{{now-1m}}", "body": "Please rename the flag."}]}))
            proc, base, token = box.start_server()
            api = Client(base, token)
            self.assertNotEqual(pr(api.status(), "api", 215)["turn"], "ready")
            code, answer = api.call("/api/approve", {"repo": "api", "pr": 215, "head": "2150000"})
            self.assertEqual(code, 409)
            self.assertIn("your change request stands on it; an approval would lift it", answer["message"])
            self.assertFalse([m for m in box.mutations() if m["method"] == "POST"], "nothing posted")

    def test_approve_may_lift_a_hold_the_old_guard_left(self):
        """The Stale-main guard left pr-watch: its hold says nothing about the code, so an approval may go over it."""
        with Sandbox() as box:
            marks = json.loads(box.state_file("review/api.json"))
            marks["215"] = {"at": stamp(datetime.now(timezone.utc)), "head": self.HEAD, "main": "a0" * 20, "ready": True}
            with open(os.path.join(box.state, "review", "api.json"), "w") as out:
                json.dump(marks, out)
            box.repo("acme/api", lambda data: data["reviews"].update({"215": [
                {"id": 21502, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED", "submitted_at": "{{now-1m}}",
                 "body": "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."}]}))
            proc, base, token = box.start_server()
            code, answer = Client(base, token).call("/api/approve", {"repo": "api", "pr": 215, "head": "2150000"})
            self.assertEqual(code, 200, answer)
            self.assertEqual([m["path"] for m in box.mutations() if m["method"] == "POST"], ["repos/acme/api/pulls/215/reviews"])

    def test_a_new_push_takes_approve_away(self):
        with Sandbox() as box:
            marks = json.loads(box.state_file("review/api.json"))
            marks["215"] = {"at": stamp(datetime.now(timezone.utc)), "head": self.HEAD, "main": "a0" * 20, "ready": True}
            with open(os.path.join(box.state, "review", "api.json"), "w") as out:
                json.dump(marks, out)
            box.repo("acme/api", lambda data: next(p for p in data["prs"] if p["number"] == 215).update(
                headRefOid="2151111111111111111111111111111111111215"))
            proc, base, token = box.start_server()
            api = Client(base, token)
            self.assertEqual(pr(api.status(), "api", 215)["turn"], "me", "the push: its card goes back to its band")
            code, answer = api.call("/api/approve", {"repo": "api", "pr": 215, "head": "2150000"})
            self.assertEqual(code, 409)
            self.assertIn("a new push (2151111) since the review at 2150000: not approved", answer["message"])
            self.assertFalse([m for m in box.mutations() if m["method"] == "POST"], "nothing posted")

    def dropped_mark(self, box):
        """The mark a pass leaves whose findings stand and whose lock took your approval at its head out of the
        count (bin/watch-prs.py end-pass --verdict request)."""
        marks = json.loads(box.state_file("review/api.json"))
        marks["215"] = {"at": stamp(datetime.now(timezone.utc)), "head": self.HEAD, "main": "a0" * 20,
                        "dropped": self.HEAD}
        with open(os.path.join(box.state, "review", "api.json"), "w") as out:
            json.dump(marks, out)

    def test_approve_again_after_a_review_whose_findings_stand_posts_only_on_the_press(self):
        """The maintainer (2026-10-13): your approval the lock dropped stays gone while the findings stand (putting it
        back would be a false "approved"); the card says so and Approve again posts it at that head."""
        with Sandbox() as box:
            self.dropped_mark(box)
            proc, base, token = box.start_server()
            api = Client(base, token)
            card = pr(api.status(), "api", 215)
            self.assertEqual((card["approvalDropped"], card["readyAt"]), ("2150000", None))
            self.assertNotEqual(card["turn"], "ready", "the findings stand: not Ready for your approval")
            self.assertFalse([m for m in box.mutations() if m["method"] == "POST"], "nothing approved by itself")
            code, answer = api.call("/api/approve", {"repo": "api", "pr": 215, "head": "2150000"})
            self.assertEqual((code, answer["message"]), (200, "api #215 approved at 2150000"), answer)
            [approval] = [m for m in box.mutations() if m["method"] == "POST"]
            self.assertEqual((approval["path"], approval["fields"]["event"], approval["fields"]["commit_id"]),
                             ("repos/acme/api/pulls/215/reviews", "APPROVE", self.HEAD))
            mark = json.loads(box.state_file("review/api.json"))["215"]
            self.assertEqual((mark.get("dropped"), mark["approved"]), (None, self.HEAD))
            self.assertIsNone(pr(answer["status"], "api", 215)["approvalDropped"], "approved: the line and button go")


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
            code, answer = api.call("/api/presets/preview", {"title": "Rockets", "config": {"repos": [], "check_interval": float("inf")}})
            self.assertEqual((code, answer["ok"]), (400, False), answer)
            self.assertTrue(answer["message"].startswith("preset not applied: "), answer["message"])
            [record] = errors(box).values()
            self.assertEqual((record["source"], record["severity"]), ("team presets", "error"))
            self.assertTrue(record["message"].startswith("Preset preview failed: "), record["message"])
            self.assertIn("Traceback", record["detail"])
            self.assertIn("Nothing was saved", record["fixHint"])

    def test_the_preview_writes_nothing_and_the_save_takes_no_guard_switch(self):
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
            self.assertEqual(changes["changed"][0]["what"], ["automatic review on → off"], "a preset's blocker is ignored")
            self.assertEqual([s["what"] for s in changes["settings"]], ["Working hours", "Check PRs every", "Jira team"])
            self.assertEqual(box.read("config.json"), before, "a preview writes nothing")
            code, saved = api.call("/api/config", {"config": answer["config"]})
            self.assertEqual(code, 200, saved)
            with open(box.config) as current:
                config = json.load(current)
            self.assertEqual(config["repos"], [{"repo": "acme/api", "name": "api"},
                                               {"repo": "acme/web", "name": "web", "auto_review": False},
                                               {"repo": "acme/jobs", "name": "jobs"}])
            self.assertEqual((config["check_interval"], config["working_hours"], config["jira_team"]),
                             (300, {"on": True, "from": "09:00", "to": "17:00"}, "ACME-Rockets"))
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
                {"repo": "acme/api", "name": "api", "auto_review": False, "evidence": ""},
                {"repo": "corp/one", "name": "one", "host": "ghe.example.com", "auto_review": True,
                 "evidence": "The team's own list"}]}, "the form's blocker (an older page) is dropped")
            with open(os.path.join(box.state, "presets.json")) as saved:
                self.assertEqual([preset["title"] for preset in json.load(saved)["presets"]], ["Suns"])
            before = box.state_file("presets.json")          # wrong: said per field, and nothing is written
            wrong = dict(self.SUNS, title="moons", hours={"from": "25:00", "to": "17:00"}, check_interval="10",
                         repos=[dict(self.SUNS["repos"][0], repo="api")])
            code, answer = api.call("/api/presets/save", {"title": "", "preset": wrong})
            self.assertEqual((code, answer["ok"], answer["errors"]), (400, False, {
                "title": "a built-in preset has this title", "repos.0": "not owner/name",
                "hours": "from and to, a time of day, 24 h (HH:MM, e.g. 08:00)",
                "check_interval": "at least 30 seconds, or Manual"}))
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
                {"what": "Check PRs every", "from": "1 min", "to": "5 min"}, {"what": "Jira team", "from": "none", "to": "ACME-Stars"}]))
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
            self.assertEqual([line.split(" ", 1)[1] for line in box.state_file("settings.log").splitlines()],
                             ["team preset hidden: Moons", "team presets shown again: Moons", "team preset saved: Moons"],
                             "the Activity panel's lines; none for a change that changed nothing or was refused")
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
            json.dump({"review-api-209": dict(record, name="review-api-209", repo="api", pr=209),
                       "review-web-77": dict(record, name="review-web-77", repo="web", pr=77, session="s-77",
                                               passEndedAt=self.ended)}, out)
        with open(os.path.join(folder, "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "lines": 2, "why": "hours", "at": self.started}], out)
        with open(os.path.join(self.box.state, "claims", "api.209.2090000.json"), "w") as out:
            json.dump({"session": record["session"], "repo": "api", "pr": 209, "head": "2" * 40, "at": self.started}, out)
        self.proc, base, token = self.box.start_server()
        self.api = Client(base, token)

    def test_the_cards_show_each_session_and_what_waits(self):
        data = self.api.status()
        self.assertEqual(data["background"], {"active": True, "why": None, "failing": None, "held": {}, "wanted": True,
                                              "running": ["api#209"], "runs": {"prs": ["api#209"], "mine": []},
                                              "atOnce": {"prs": 1, "mine": 1}, "atOnceMost": 8, "raiseQuiet": None})
        running = pr(data, "api", 209)
        self.assertEqual((running["turn"], running["reason"]), ("reviewing", "Starting in the background"),
                         "no lock posted yet")
        self.assertEqual(running["background"], {"name": "review-api-209", "phase": "reviewing", "startedAt": self.started,
                                                 "endedAt": None, "endsAt": stamp(utc(self.started) + timedelta(minutes=30)),
                                                 "closesAt": None, "asking": None, "attach": "tmux -L pr-watch attach -t review-api-209",
                                                 "session": "b1b2b3b4-0000-4000-8000-000000000209", "queuedAt": None,
                                                 "progress": None})
        done = pr(data, "web", 77)
        self.assertEqual((done["turn"], done["background"]["phase"], done["background"]["closesAt"]),
                         ("author", "open", stamp(utc(self.ended) + timedelta(minutes=30))))
        self.assertEqual(pr(data, "api", 215)["queued"], {"why": "hours", "at": self.started})
        path = os.path.join(self.box.state, "background", "sessions.json")
        with open(path) as source:
            sessions = json.load(source)
        sessions["review-api-209"]["asking"] = self.ended                # no claim 3 min after its start
        with open(path, "w") as out:
            json.dump(sessions, out)
        running = pr(self.api.status(), "api", 209)
        self.assertEqual((running["reason"], running["background"]["asking"]), ("May be waiting for your answer", self.ended))
        with open(os.path.join(self.box.state, "background", "failing.json"), "w") as out:   # e.g. Claude Code logged out
            json.dump({"": {"why": "Claude Code is not logged in (claude auth login)", "since": self.ended}}, out)
        self.assertEqual(self.api.call("/api/status")[1]["background"]["failing"],
                         {"why": "Claude Code is not logged in (claude auth login)", "since": self.ended,
                          "setupFixes": True})
        too_long = {"why": "tmux: command too long", "since": self.ended}   # one PR's own start: the others start
        with open(os.path.join(self.box.state, "background", "failing.json"), "w") as out:
            json.dump({"api#220": too_long, "api": {"why": "git fetch failed", "since": self.ended}}, out)
        background = self.api.call("/api/status")[1]["background"]
        self.assertEqual((background["failing"], background["held"]), (None, {"api#220": too_long}), "not a repo's")
        os.remove(os.path.join(self.box.home, ".claude", "skills", "pr-review", "SKILL.md"))
        self.assertEqual(self.api.call("/api/status")[1]["background"],
                         {"active": False, "why": "the pr-review skill is not installed", "failing": None, "held": {}, "wanted": True,
                          "running": ["api#209"], "runs": {"prs": ["api#209"], "mine": []},
                          "atOnce": {"prs": 1, "mine": 1}, "atOnceMost": 8, "raiseQuiet": None})
        self.box.edit_config(lambda c: c["auto_review"].update(enabled=False))
        self.assertEqual(self.api.call("/api/status")[1]["background"],
                         {"active": False, "why": "automatic review is off", "failing": None, "held": {}, "wanted": False,
                          "running": ["api#209"], "runs": {"prs": ["api#209"], "mine": []},
                          "atOnce": {"prs": 1, "mine": 1}, "atOnceMost": 8, "raiseQuiet": None})

    def test_a_pass_that_ended_after_the_read_leaves_reviewing_now(self):
        """Seen live: the pass ran steps 3 to 6 in under 2 minutes; the cards, read at its step 2, still said
        "Reviewing · 2/6" next to "review done". api #214's lock on GitHub is at step 4 of 6."""
        first = self.api.status()
        self.assertEqual((pr(first, "api", 214)["turn"], pr(first, "api", 214)["lock"]["step"]), ("reviewing", 4))
        path = os.path.join(self.box.state, "background", "sessions.json")
        with open(path) as source:
            sessions = json.load(source)
        record = dict(sessions["review-web-77"], name="review-api-214", repo="api", pr=214, session="s-214")
        read = next(repo for repo in first["repos"] if repo["name"] == "api")["readFrom"]

        def cards(ended):
            with open(path, "w") as out:
                json.dump(dict(sessions, **{"review-api-214": dict(record, passEndedAt=ended) if ended else
                                            {key: value for key, value in record.items() if key != "passEndedAt"}}), out)
            return self.api.call("/api/status")[1]

        running = pr(cards(None), "api", 214)                    # still in its pass: reviewing, as today
        self.assertEqual((running["turn"], running["lock"]["step"], running["background"]["phase"]),
                         ("reviewing", 4, "reviewing"))
        before = pr(cards(stamp(utc(read) - timedelta(minutes=1))), "api", 214)   # the read is newer: GitHub's wins
        self.assertEqual((before["turn"], before["lock"]["step"]), ("reviewing", 4))
        self.assertFalse(self.box.within(        # the stamps are to the second: a read asked for would show by now
            lambda: self.api.call("/api/status")[1]["fetchedAt"] != first["fetchedAt"], 2.5, 0.25), "no read asked for")
        ended = stamp(datetime.now(timezone.utc))               # now: after the read began
        data = cards(ended)
        done = pr(data, "api", 214)
        self.assertEqual((done["turn"], done["lock"], done["liveLock"], done["background"]["phase"]),
                         ("author", None, False, "open"), done["reason"])
        self.assertNotIn("Reviewing", done["reason"])
        self.assertEqual(done["background"]["endedAt"], ended)
        # its GitHub facts follow with the next check: the dashboard never reads GitHub for the cards itself
        self.assertEqual(self.api.call("/api/status")[1]["fetchedAt"], first["fetchedAt"], "no read by the dashboard")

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
                         [["kill-session", "-t", "=review-api-209"], ["kill-session", "-t", "=review-web-77"]])
        self.assertEqual(json.loads(self.box.state_file("background/sessions.json")), {})
        code, answer = self.api.call("/api/action", {"action": "review-close", "repo": "web", "pr": 77})
        self.assertEqual((code, answer["message"]), (400, "web #77: no background session"))
        self.assertEqual(self.api.call("/api/action", {"action": "review-stop", "repo": "web"})[1]["message"], "which PR?")

    def test_queue_order_saves_your_order_and_answers_with_the_state_after_it(self):
        """The Review queue's drag and Move up / down: POST queue-order with the keys in order; Reset: reset true."""
        with open(os.path.join(self.box.state, "background", "queue.json"), "w") as out:
            json.dump([{"repo": "api", "pr": 215, "lines": 2, "why": "hours", "at": self.started},
                       {"repo": "web", "pr": 81, "lines": 9, "why": "hours", "at": self.started}], out)
        code, answer = self.api.call("/api/action", {"action": "queue-order", "order": ["web#81", "api#215"]})
        self.assertEqual((code, answer["message"]), (200, "Queue reordered by you: web #81, api #215"))
        self.assertEqual([pr(self.api.status(), repo, number)["queued"].get("placed") for repo, number in
                          (("web", 81), ("api", 215))], [True, True])
        self.assertIn("queue reordered by you: web #81, api #215 (from the dashboard)", self.box.state_file("actions.log"))
        for bad in ({}, {"order": []}, {"order": ["web 81"]}, {"order": "web#81"}, {"reset": "yes"}):
            with self.subTest(bad=bad):
                code, answer = self.api.call("/api/action", dict(bad, action="queue-order"))
                self.assertEqual((code, answer["message"]), (400, "which order?"))
        code, answer = self.api.call("/api/action", {"action": "queue-order", "reset": True, "panel": True})
        self.assertEqual((code, answer["message"]), (200, "Queue back to the automatic order"))
        self.assertNotIn("placed", pr(self.api.status(), "web", 81)["queued"])
        self.assertIn("queue back to the automatic order (from the panel)", self.box.state_file("actions.log"))

    def test_shut_down_lets_the_running_review_finish_or_stops_it(self):
        """The Shut down dialog: Let it finish leaves api #209's session running; Stop it ends it as Stop does (claim
        released, lock dismissed); a finished pass's open window (web #77) is left alone. Review now waits for Power on."""
        self.assertEqual(pr(self.api.status(), "api", 209)["turn"], "reviewing")
        code, answer = self.api.call("/api/action", {"action": "shutdown", "review": "finish"})
        self.assertEqual(code, 200, answer)
        self.assertEqual([args for args in self.box.tmux() if args[0] == "kill-session"], [])
        self.assertEqual(pr(self.api.status(), "api", 209)["turn"], "reviewing")
        self.box.repo("acme/web", lambda data: [pr.update(headRefOid="8" * 40) for pr in data["prs"] if pr["number"] == 81])
        code, answer = self.api.call("/api/action", {"action": "review-now", "repo": "web", "pr": 81})
        self.assertEqual((code, answer["message"]),
                         (200, "web #81 is queued: its review starts at the first check after you power the watcher on"))
        os.remove(os.path.join(self.box.state, ".pr-watchd.off"))
        code, answer = self.api.call("/api/action", {"action": "shutdown", "review": "stop"})
        self.assertEqual(code, 200, answer)
        self.assertIn("api #209: review stopped", answer["message"])
        self.assertEqual([args for args in self.box.tmux() if args[0] == "kill-session"],
                         [["kill-session", "-t", "=review-api-209"]])
        self.assertEqual(os.listdir(os.path.join(self.box.state, "claims")), ["api.214.2140000.json"], "its claim released")
        self.assertIn("api PR 209: background review stopped from Shut down", self.box.state_file("actions.log"))
        self.assertEqual(list(json.loads(self.box.state_file("background/sessions.json"))), ["review-web-77"])

    def quit(self):
        """The app's Quit: pr-watch-ctl.sh quit. Returns the launchctl calls it made (no print)."""
        before = len(self.box.launchctl())
        done = self.box.run([os.path.join(REPO, "bin", "pr-watch-ctl.sh"), "quit"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("Everything stopped: the watcher starts again when you open the app", done.stdout)
        return [call for call in self.box.launchctl()[before:] if call[0] != "print"]

    def reopen(self):
        before = len(self.box.launchctl())
        done = self.box.run([os.path.join(REPO, "bin", "pr-watch-ctl.sh"), "reopen"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        return done.returncode, done.stdout.strip(), [call for call in self.box.launchctl()[before:] if call[0] != "print"]

    def test_quit_stops_everything_and_opening_the_app_powers_it_on(self):
        """The app's Quit: the watcher off as Shut down, marked "quit"; api #209's pass stopped as its Stop, web #77's
        window closed, the timer too; the dashboard stopped. Nothing of PR Watch runs after it (the uninstall's
        check). The app's next start (reopen) powers it on and checks at once, once."""
        self.box.install()
        self.assertEqual(self.api.call("/api/summary")[1]["running"], ["api #209"], "the app names it before it quits")
        target = f"gui/{os.getuid()}/test.pr-watch.{self.box.id}"
        self.assertEqual(self.quit(), [["disable", target], ["bootout", target]])
        self.assertEqual(json.loads(self.box.state_file(".pr-watchd.off"))["by"], "quit")
        self.assertEqual([args for args in self.box.tmux() if args[0] == "kill-session"],
                         [["kill-session", "-t", "=review-api-209"], ["kill-session", "-t", "=review-web-77"],
                          ["kill-session", "-t", "=pr-watch-timer"]])
        self.assertEqual(os.listdir(os.path.join(self.box.state, "claims")), ["api.214.2140000.json"], "its claim released")
        self.assertIn("api PR 209: background review stopped from Quit", self.box.state_file("actions.log"))
        self.assertTrue(self.box.wait_for(lambda: self.proc.poll() is not None, timeout=10), "the dashboard stopped")
        left = self.box.run([os.path.join(REPO, "bin", "prwatch.py"), "still-running", "--leave-app"])
        self.assertEqual((left.returncode, left.stdout.strip()), (0, "Nothing of PR Watch is running any more."))
        code, said, calls = self.reopen()
        self.assertEqual((code, said), (0, "Watcher on, checking now"))
        self.assertEqual(calls, [["enable", target], ["bootstrap", f"gui/{os.getuid()}",
                                  os.path.join(self.box.home, "Library", "LaunchAgents", f"test.pr-watch.{self.box.id}.plist")]])
        self.assertFalse(os.path.exists(os.path.join(self.box.state, ".pr-watchd.off")))
        self.assertTrue(os.path.exists(os.path.join(self.box.state, ".pr-watchd.check-now")))
        self.assertEqual(self.reopen()[1:], ("Nothing to do", []), "on: a second start changes nothing")

    def test_a_power_on_at_start_that_fails_stays_a_quit(self):
        """launchd refuses the job at the app's start: still off, and still "quit", so the next start tries again. A
        step of Quit that fails never keeps the next from running."""
        self.box.install()
        label = f"test.pr-watch.{self.box.id}"
        with open(os.path.join(self.box.fake, "launchd", label + ".stuck"), "w"):
            pass
        done = self.box.run([os.path.join(REPO, "bin", "pr-watch-ctl.sh"), "quit"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertIn("Watcher off, but launchd still lists it", done.stdout)
        self.assertIn(["kill-session", "-t", "=review-api-209"], self.box.tmux(), "the sessions end all the same")
        self.assertTrue(self.box.wait_for(lambda: self.proc.poll() is not None, timeout=10), "the dashboard stopped")
        os.remove(os.path.join(self.box.fake, "launchd", label + ".stuck"))
        self.box.run(["launchctl", "bootout", f"gui/{os.getuid()}/{label}"])
        marker = self.box.state_file(".pr-watchd.off")
        self.assertEqual(json.loads(marker)["by"], "quit")
        with open(os.path.join(self.box.fake, "launchd", label + ".refused"), "w"):
            pass
        code, said, calls = self.reopen()
        self.assertEqual(code, 1, said)
        self.assertEqual(self.box.state_file(".pr-watchd.off"), marker, "still off, still a quit")
        self.assertEqual(calls[-1], ["disable", f"gui/{os.getuid()}/{label}"])

    def test_a_shut_down_of_yours_stays_off_through_quit_and_reopen(self):
        """Shut down, then Quit, then the app's start: still off until Power on (the marker keeps its "shut down"
        and its time); the sessions and the dashboard stop all the same. A marker of a version before Quit (no
        "by") is a Shut down too."""
        self.box.install()
        self.assertEqual(self.api.call("/api/action", {"action": "shutdown"})[0], 200)
        marker = self.box.state_file(".pr-watchd.off")
        self.assertEqual(json.loads(marker)["by"], "shut down")
        self.assertEqual(self.quit(), [], "off already: launchd is left as it is")
        self.assertEqual(self.box.state_file(".pr-watchd.off"), marker)
        self.assertIn(["kill-session", "-t", "=review-api-209"], self.box.tmux())
        self.assertTrue(self.box.wait_for(lambda: self.proc.poll() is not None, timeout=10), "the dashboard stopped")
        self.assertEqual(self.reopen(), (0, "Nothing to do", []))
        self.assertEqual(self.box.state_file(".pr-watchd.off"), marker)
        with open(os.path.join(self.box.state, ".pr-watchd.off"), "w") as out:
            json.dump({"since": json.loads(marker)["since"]}, out)
        self.assertEqual(self.reopen(), (0, "Nothing to do", []))
        out = self.box.run([os.path.join(REPO, "bin", "prwatch.py"), "off-state"]).stdout.strip()
        self.assertEqual(out, f"since {json.loads(marker)['since']} by shut down")

    def test_my_prs_lists_your_own_prs_with_their_private_review_and_marks(self):
        """My PRs: your own open PRs (api #199) with their private review; Review now there puts one in line as a
        private pass (nothing on GitHub); a finding's mark is kept in its record."""
        mine = lambda status: next(p for p in status["myPrs"] if (p["repo"], p["number"]) == ("api", 199))
        self.assertEqual([(p["repo"], p["number"]) for p in self.api.status()["myPrs"]], [("api", 199)])
        self.assertEqual(mine(self.api.status())["review"], None)
        code, answer = self.api.call("/api/action", {"action": "review-mine", "repo": "web", "pr": 80})
        self.assertEqual((code, answer["message"]), (400, "web #80 is not yours: no private review"))
        code, answer = self.api.call("/api/action", {"action": "review-mine", "repo": "api", "pr": 199})
        self.assertEqual((code, answer["message"]),
                         (200, "api #199: review starting in the background"), "its own queue: free")
        self.assertEqual({key: mine(answer["status"])["queued"].get(key) for key in ("asked", "private", "place")},
                         {"asked": True, "private": True, "place": 1})
        self.assertIn("api PR 199: private review asked for from the dashboard", self.box.state_file("actions.log"))
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "findings": [
            {"id": "f1", "file": "a.py", "line": 2, "problem": "One.", "fix": "", "since": "new", "mark": ""}], "fixed": []}
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        code, answer = self.api.call("/api/action", {"action": "mark-finding", "repo": "api", "pr": 199, "id": "f1",
                                                     "mark": "done"})
        self.assertEqual((code, answer["message"]), (200, "api #199: f1 marked done"))
        self.assertEqual((mine(answer["status"])["review"]["findings"][0]["mark"], mine(answer["status"])["current"]),
                         ("done", True))
        for wrong, said in (({"id": "f9", "mark": "done"}, "api #199: no finding f9"),
                            ({"id": "f1", "mark": "fixed"}, "not a mark: 'fixed'")):
            code, answer = self.api.call("/api/action", dict({"action": "mark-finding", "repo": "api", "pr": 199}, **wrong))
            self.assertEqual((code, answer["message"]), (400, said))
        self.assertEqual([m for m in self.box.mutations() if "/199" in m["path"]], [], "nothing on GitHub")

    def test_send_to_my_session_tells_the_session_on_the_branch_and_the_thread_shows_under_each_finding(self):
        """Send to my session on a My PRs finding (dashboard/minethread.py): owed to the Claude session on the PR's
        branch (none here: owed, then dropped, and the toast says so); with the PR's Auto-fix on, a finding told by
        itself that waits for its answer is not sent again. What your session and the review said shows under each
        finding (dashboard/threadcard.py), and no channel file is ever written."""
        mine = lambda status: next(p for p in status["myPrs"] if (p["repo"], p["number"]) == ("api", 199))
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "branch": "feature/x",
                  "findings": [{"id": "f1", "file": "a.py", "line": 2, "problem": "One.", "fix": "", "mark": ""},
                               {"id": "f2", "file": "b.py", "line": 5, "problem": "Two.", "fix": "", "mark": ""}],
                  "fixed": []}
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        self.api.status()
        send = lambda **more: self.api.call("/api/action", dict({"action": "thread-send", "repo": "api", "pr": 199}, **more))
        self.assertEqual(send(id="f9")[1]["message"], "api #199: no open finding f9")
        code, answer = send(id="f1")
        self.assertEqual((code, answer["message"]), (200, "api #199: f1 to your session; no Claude session on feature/x "
                                                          "to tell"))
        tell = os.path.join(self.box.state, "tell.json")
        owed = lambda: json.load(open(tell))["api#199"].get("findings")
        self.assertTrue(self.box.wait_for(lambda: not owed(), timeout=20, step=0.2), "owed, then dropped: nobody there")
        self.box.edit_config(lambda c: c.update(auto_fix={"on": True}))
        with open(os.path.join(self.box.state, "autofix.json"), "w") as out:
            json.dump({"api#199": True}, out)
        said = {"ids": ["f1"], "kind": "reply", "at": "2026-10-06T10:01:00Z"}
        with open(os.path.join(self.box.state, "talk.json"), "w") as out:   # given both ways: nothing left to carry
            json.dump({"api#199": {"told": {"f2": "2026-10-06T10:00:00Z"}, "given": {"review": 2, "you": 2}, "log": [
                dict(said, **{"from": "you", "to": "review", "who": "API-12", "text": "why is this a problem?"}),
                dict(said, **{"from": "review", "to": "you", "who": "review", "text": "the call has no timeout"})]}}, out)
        code, answer = send(id="f2")
        self.assertEqual(code, 200)
        self.assertTrue(answer["message"].startswith("Already with your session since "), answer["message"])
        shown = mine(answer["status"])["thread"]
        self.assertEqual([(one["who"], one["parts"]) for one in shown["threads"]["f1"]],
                         [("API-12", [{"kind": "text", "text": "why is this a problem?"}]),
                          ("review", [{"kind": "text", "text": "the call has no timeout"}])])
        self.assertEqual((shown["told"], shown["waiting"], shown["tell"]),
                         ({"f2": "2026-10-06T10:00:00Z"}, {}, {"state": "none", "number": 199, "branch": "feature/x",
                                                               "ticket": None, "waits": 2, "others": []}))
        code, answer = self.api.call("/api/action", {"action": "thread-tell", "repo": "api", "pr": 199, "do": "stop",
                                                     "session": "id-API-12", "name": "API-12"})
        self.assertEqual((code, answer["message"]), (200, "Stopped telling API-12: nothing more about this PR goes to it"))
        self.assertEqual(json.load(open(tell))["api#199"]["stopped"], "id-API-12")
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "channels")), "no channel file")
        self.assertEqual([m for m in self.box.mutations() if "/199" in m["path"]], [], "nothing on GitHub")

    def test_a_cards_own_auto_fix_shows_with_enable_auto_fix_and_sends_its_open_findings_when_turned_on(self):
        """Item: "Auto-fix per PR". Each My PRs card has its own Auto-fix, shown only while Enable Auto-fix is on, off
        by default; turned on, its open findings are owed to the session on the branch at once; off again, nothing
        more by itself. Each flip is a settings.log line, the state kept in the state
        folder."""
        mine = lambda status: next(p for p in status["myPrs"] if (p["repo"], p["number"]) == ("api", 199))
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "branch": "feature/x",
                  "findings": [{"id": "f1", "file": "a.py", "line": 2, "problem": "One.", "fix": "", "mark": ""},
                               {"id": "f2", "file": "b.py", "line": 5, "problem": "Two.", "fix": "", "mark": "done"}],
                  "fixed": []}
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        self.box.edit_config(lambda c: c.update(auto_fix={"on": False}))    # on unless turned off (autofix.enabled)
        self.assertIsNone(mine(self.api.status())["autoFix"], "Enable Auto-fix off: no switch on the card")

        def flip(on, number=199):
            return self.api.call("/api/action", {"action": "thread-autofix", "repo": "api", "pr": number, "on": on})
        self.assertEqual(flip(True)[1]["message"], "api #199: Fix is off, in My PRs' flow under its title")
        self.box.edit_config(lambda c: c.update(auto_fix={"on": True}))
        self.assertEqual(mine(self.api.status())["autoFix"], {"on": False}, "off until you turn it on")
        code, answer = flip(True)
        self.assertEqual((code, answer["message"]), (200, "api #199: Auto-fix on: f1 goes to its Claude session now, then "
                                                          "each new finding; no Claude session on feature/x to tell"))
        self.assertEqual(mine(answer["status"])["autoFix"], {"on": True})
        self.assertTrue(json.load(open(os.path.join(self.box.state, "autofix.json")))["api#199"])
        self.assertIn("config changed: auto_fix of api #199: false → true (dashboard: its My PRs card)",
                      self.box.state_file("settings.log"))
        code, answer = flip(False)
        self.assertEqual((code, answer["message"]), (200, "api #199: Auto-fix off: nothing goes to its Claude session "
                                                          "by itself"))
        self.assertEqual(mine(answer["status"])["autoFix"], {"on": False})
        self.assertIn("auto_fix of api #199: true → false", self.box.state_file("settings.log"))
        code, answer = flip(True, 9999)
        self.assertEqual((code, answer["message"]), (400, "api #9999 is not one of your open PRs"))
        self.assertEqual([m for m in self.box.mutations() if "/199" in m["path"]], [], "nothing on GitHub")

    def test_enable_auto_push_hides_each_card_s_auto_push_and_keeps_each_one_s_state(self):
        """Item: "Push by itself is Auto-push, with Enable Auto-push next to the My PRs title." On by default; turned
        off from the title (one settings.log line), no card has its Auto-push and a card's flip is refused with where
        to turn it on, each PR's own state kept (fixpush.json untouched); on again, each is as you left it."""
        mine = lambda status: next(p for p in status["myPrs"] if (p["repo"], p["number"]) == ("api", 199))
        record = {"repo": "api", "pr": 199, "head": "1990000000000000000000000000000000000199", "branch": "feature/x",
                  "findings": [{"id": "f1", "file": "a.py", "line": 2, "problem": "One.", "fix": "", "mark": ""}],
                  "fixed": []}
        os.makedirs(os.path.join(self.box.state, "self-review", "api"), exist_ok=True)
        with open(os.path.join(self.box.state, "self-review", "api", "199.json"), "w") as out:
            json.dump(record, out)
        self.box.edit_config(lambda c: c.update(auto_fix={"on": True}))
        with open(os.path.join(self.box.state, "autofix.json"), "w") as out:
            json.dump({"api#199": True}, out)
        status = self.api.status()
        self.assertEqual((status["autoPush"], mine(status)["fixPush"]["on"]), ({"on": True}, True), "on by default")

        def flip(on):
            return self.api.call("/api/action", {"action": "thread-autopush", "repo": "api", "pr": 199, "on": on})
        code, answer = flip(False)
        self.assertEqual((code, answer["message"]), (200, "api #199: Auto-push off: the settled fixes stay staged for "
                                                          "your push"))
        pushes = os.path.join(self.box.state, "fixpush.json")
        kept = open(pushes).read()
        code, answer = self.api.call("/api/action", {"action": "auto-push-off"})
        self.assertEqual(code, 200, answer)
        self.assertEqual((answer["status"]["autoPush"], mine(answer["status"])["fixPush"]["on"]), ({"on": False}, None),
                         "off: no Auto-push on the card")
        self.assertIn("auto_push.on: true → false (dashboard: Auto-push switch)", self.box.state_file("settings.log"))
        self.assertEqual(flip(True)[1]["message"], "api #199: Push is off, in My PRs' flow under its title")
        self.assertEqual(open(pushes).read(), kept, "each PR's own kept")
        code, answer = self.api.call("/api/action", {"action": "auto-push-on"})
        self.assertEqual((code, mine(answer["status"])["fixPush"]["on"]), (200, False), "on again: as you left it")
        self.assertEqual([m for m in self.box.mutations() if "/199" in m["path"]], [], "nothing on GitHub")

    def test_review_now_puts_a_card_first_in_line_and_starts_it(self):
        """Seen live: a PR whose pass was stopped had no way back from the dashboard; only a new event queued it."""
        def review_now(repo, number):
            code, answer = self.api.call("/api/action", {"action": "review-now", "repo": repo, "pr": number})
            return code, answer["message"]
        self.assertEqual(review_now("api", 209), (400, "api #209: its review runs already"))
        with open(os.path.join(self.box.state, "events.log"), "a") as out:   # web found when its repo was just added: its
            out.write(f"{self.started} web PR 81 (12 lines): new · review: {prwatch.FIRST_LOOK}\n")   # Review now as ever
        self.box.repo("acme/web", lambda data: [pr.update(headRefOid="8" * 40) for pr in data["prs"] if pr["number"] == 81])
        self.assertEqual(review_now("web", 81),
                         (200, "web #81 is first in the queue: it starts at the first check after the review that runs now"))
        self.assertEqual(pr(self.api.status(), "web", 81)["queued"]["why"], "auto")
        code, answer = self.api.call("/api/action", {"action": "review-now", "repo": "web", "pr": 81})
        self.assertEqual((pr(answer["status"], "web", 81)["queued"], answer["status"]["background"]["running"]),
                         ({"why": "auto", "at": pr(answer["status"], "web", 81)["queued"]["at"], "asked": True,
                           "place": 1}, ["api#209"]), "the answer says where it stands: its card shows it at once")
        busy = answer["busy"]                             # its worker busy: the question (bin/busyfront.py)
        self.assertEqual((busy["key"], busy["title"], busy["sub"], busy["pause"]["title"], busy["wait"]["title"]),
                         ("web#81", "The PR-review worker is busy", "Start web #81 now?", "Pause api #209 and start it",
                          "Wait at the front"))
        self.assertRegex(busy["pause"]["text"], r"^api #209 started by itself at \d\d:\d\d\. It keeps its work")
        for bad, said in (({"how": "maybe"}, "pause, add or wait?"), ({"how": "wait", "pr": "81"}, "which PR?")):
            code, refused = self.api.call("/api/action", dict({"action": "review-busy", "repo": "web", "pr": 81}, **bad))
            self.assertEqual((code, refused["message"]), (400, said))
        code, answer = self.api.call("/api/action", {"action": "review-busy", "repo": "web", "pr": 81, "how": "wait",
                                                     "always": True})
        self.assertEqual((code, answer["message"]),
                         (200, "web #81 waits at the front: it starts when a worker is free; done so every time from now "
                               "(⚙ Settings → Reviews changes it)"))
        self.assertEqual(json.loads(self.box.read("config.json"))["auto_review"]["when_busy"], "wait", "Do this every time")
        self.assertEqual([args for args in self.box.tmux() if args[:1] == ["send-keys"]], [], "nothing paused")
        code, answer = self.api.call("/api/action", {"action": "review-now", "repo": "web", "pr": 81})
        self.assertNotIn("busy", answer, "the answer kept: no question")
        self.assertNotIn("place", pr(self.api.status(), "api", 215)["queued"], "it waits for the working hours")
        code, _ = self.api.call("/api/action", {"action": "repo-auto-review-off", "repo": "web"})
        self.assertEqual(code, 200)
        self.assertEqual(pr(self.api.status(), "web", 81)["queued"]["place"], 1,
                         "its repo off: asked for with Review now, it still starts")
        self.assertIn("config changed: repos.web.auto_review: true → false (dashboard: Repos switch)",
                      self.box.state_file("settings.log"))
        self.api.call("/api/action", {"action": "repo-auto-review-on", "repo": "web", "panel": True})
        self.assertIn("config changed: repos.web.auto_review: false → true (panel: Repos switch)",
                      self.box.state_file("settings.log"), "the menu-bar panel's switch")
        self.box.edit_config(lambda c: [repo.update(auto_review=True) for repo in c["repos"] if repo["name"] == "web"])
        self.assertIn("web PR 81: background review asked for from the dashboard", self.box.state_file("actions.log"))
        self.api.call("/api/action", {"action": "review-stop", "repo": "api", "pr": 209})    # stopped: nothing runs
        self.assertEqual(review_now("api", 209), (200, "api #209 is 2nd in the queue: it starts at the first check after "
                                                       "web #81"))
        started = lambda: [args[args.index("-s") + 1] for args in self.box.tmux()   # noqa: E731
                           if args[0] == "new-session" and "pr-watch-timer" not in args]
        self.assertEqual(self.box.wait_for(started), ["review-web-81"], "at once, in press order: web #81 was first")
        waiting = lambda: sorted(entry["pr"] for entry in json.loads(self.box.state_file("background/queue.json")))  # noqa
        self.assertTrue(self.box.wait_for(lambda: waiting() == [209, 215]), waiting())
        self.assertEqual(review_now("api", 215), (200, "api #215 is 2nd in the queue: it starts at the first check after "
                                                       "api #209"), "its event waited for the hours: the press does not")
        self.assertEqual(pr(self.api.status(), "api", 215)["queued"]["place"], 2)
        self.box.repo("acme/web", lambda data: [pr.update(headRefOid="7" * 40) for pr in data["prs"] if pr["number"] == 77])
        self.box.edit_config(lambda c: c["auto_review"].update(max_lines=100))
        self.assertEqual(review_now("web", 77), (400, "web #77: no review: it has 320 lines, over automatic review's "
                                                      "limit of 100 (⚙ Settings)"))
        self.assertEqual(review_now("web", "x"), (400, "which PR?"))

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
                         {"active": False, "why": "tmux is not installed", "failing": None, "held": {}, "wanted": True,
                          "running": ["api#209"], "runs": {"prs": ["api#209"], "mine": []},
                          "atOnce": {"prs": 1, "mine": 1}, "atOnceMost": 8, "raiseQuiet": None})
        code, answer = api.call("/api/setup/fix", {"action": "brew-tmux"})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.box.lines("brew.log"), [["install", "tmux"]])


class AtOnceWarning(unittest.TestCase):
    """The maintainer: "need a pop-up warning as well, that increasing the number may increase session usage, after
    the number is set and user acknowledged, need a backoff timer that won't show this warning again, but only for
    increasing". The Review queue's dropdowns (action at-once) and a Settings save ask before a higher number; an OK
    keeps it quiet 1 day, then 1 week, then 4 weeks (the state folder: the app, the browser and the phone agree)."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.clock = os.path.join(self.box.tmp, "now")
        self.moment = datetime(2026, 10, 2, 10, 0, tzinfo=timezone.utc)
        self.move(0)
        self.proc, base, token = self.box.start_server(env={"PR_WATCH_NOW": self.clock})
        self.api = Client(base, token)

    def move(self, days):
        self.moment += timedelta(days=days)
        set_clock(self.clock, self.moment)

    def numbers(self):
        with open(self.box.config) as source:
            return json.load(source)["auto_review"].get("at_once")

    def quiet_until(self):
        return json.loads(self.box.state_file("at-once.json") or "{}").get("quietUntil")

    def set(self, queue, n, **extra):
        return self.api.call("/api/action", dict({"action": "at-once", "queue": queue, "n": n}, **extra))

    def test_a_raise_asks_ok_saves_and_the_quiet_time_grows(self):
        code, answer = self.set("prs", 2)
        self.assertEqual((code, answer["ok"]), (200, False))
        self.assertEqual({key: answer["ask"][key] for key in ("title", "sub", "yes", "always", "costs")},
                         {"title": "Add another PR-review worker?", "yes": "Add a worker", "always": False, "costs": [],
                          "sub": "2 reviews would run at the same time, each using your Claude usage."},
                         "an action (the maintainer: \"question should sound like 'Add an extra worker'\")")
        self.assertEqual(answer["ask"]["quietUntil"], stamp(self.moment + timedelta(days=1)), "said in its small line")
        self.assertEqual((self.numbers(), self.quiet_until()), (None, None), "Cancel: nothing saved")
        code, answer = self.set("prs", 2, ack=True)
        self.assertEqual((code, answer["message"]), (200, "PR reviews: 2 workers"), answer)
        self.assertEqual(answer["status"]["background"]["atOnce"], {"prs": 2, "mine": 1}, "the panel shows it at once")
        self.assertEqual(answer["status"]["background"]["raiseQuiet"], stamp(self.moment + timedelta(days=1)))
        self.assertEqual((self.numbers(), self.quiet_until()), ({"prs": 2}, stamp(self.moment + timedelta(days=1))))
        self.assertIn("auto_review.at_once", self.box.state_file("settings.log"))
        code, answer = self.set("mine", 3)                # quiet: saved at once
        self.assertEqual((code, answer["message"], self.numbers()), (200, "My PRs: 3 workers", {"prs": 2, "mine": 3}))
        for days, quiet in ((2, 7), (8, 28), (29, 28)):   # past the quiet time it asks again; each OK keeps it longer
            self.set("mine", 1)
            self.move(days)
            code, answer = self.set("mine", 2)
            self.assertIn("ask", answer, days)
            self.set("mine", 2, ack=True)
            self.assertEqual(self.quiet_until(), stamp(self.moment + timedelta(days=quiet)), days)

    def test_a_lower_number_never_asks(self):
        self.box.edit_config(lambda config: config["auto_review"].update(at_once={"prs": 4, "mine": 2}))
        for queue, n, said in (("prs", 1, "PR reviews: 1 worker; a review that runs goes on"),
                               ("mine", 1, "My PRs: 1 worker; a review that runs goes on")):
            code, answer = self.set(queue, n)
            self.assertEqual((code, answer["message"]), (200, said), answer)
        self.assertEqual((self.numbers(), self.quiet_until()), ({"prs": 1, "mine": 1}, None))
        for bad in ({"queue": "all", "n": 2}, {"queue": "prs", "n": 9}, {"queue": "prs", "n": 0},
                    {"queue": "prs", "n": "2"}, {"queue": "prs", "n": True}):
            with self.subTest(bad=bad):
                code, answer = self.api.call("/api/action", dict(bad, action="at-once"))
                self.assertEqual((code, answer["message"]), (400, "which queue and number (1 to 8)?"))

    def test_a_settings_save_that_raises_asks_first_and_checks_1_to_8(self):
        _, saved = self.api.call("/api/config")
        self.assertEqual(saved["defaults"]["auto_review"]["at_once"], {"prs": 1, "mine": 1}, "missing: 1 each")
        self.assertEqual(saved["rules"]["auto_review.at_once.prs"]["most"], 8)
        raised = dict(saved["config"], auto_review=dict(saved["config"]["auto_review"], at_once={"prs": 1, "mine": 2}))
        code, answer = self.api.call("/api/config", {"config": raised})
        self.assertEqual((code, answer["ok"], bool(answer.get("ask"))), (400, False, True))
        self.assertIsNone(self.numbers(), "nothing saved")
        code, answer = self.api.call("/api/config", {"config": raised, "ack": True})
        self.assertEqual((code, answer["ok"]), (200, True), answer)
        self.assertEqual((self.numbers(), self.quiet_until()),
                         ({"prs": 1, "mine": 2}, stamp(self.moment + timedelta(days=1))))
        for value, error in ((9, "a whole number from 1 to 8"), (0, "a whole number from 1 to 8"), (8, None),
                             ("", None)):
            wrong = dict(saved["config"], auto_review=dict(saved["config"]["auto_review"], at_once={"prs": value}))
            code, answer = self.api.call("/api/config", {"config": wrong, "check": True})
            self.assertEqual(answer["errors"].get("auto_review.at_once.prs"), error, value)
        empty = dict(saved["config"], auto_review=dict(saved["config"]["auto_review"], at_once={"prs": ""}))
        self.assertEqual(self.api.call("/api/config", {"config": empty, "check": True})[1]["config"]["auto_review"]
                         ["at_once"], {"prs": 1, "mine": 1}, "empty: its default")
        both = dict(saved["config"], auto_review=dict(saved["config"]["auto_review"], at_once={"prs": 2, "mine": 5}))
        code, answer = self.api.call("/api/config", {"config": both})   # in the quiet time, but My PRs goes past 4
        self.assertEqual((code, answer["ask"]["title"], answer["ask"]["yes"], answer["ask"]["always"]),
                         (400, "Add more workers?", "Add workers", True))
        self.assertEqual(answer["ask"]["sub"], "7 reviews would run at the same time, each using your Claude usage.")
        self.assertEqual(answer["ask"]["costs"], [{"reviews": "private reviews of your PRs", "mb": None, "of": None}])
        self.assertEqual(self.numbers(), {"prs": 1, "mine": 2}, "nothing saved")

    def passes(self, *peaks):
        """sessions.log: a finished review of someone else's PR per peak (MB), as the watcher writes it."""
        first, self.ran = getattr(self, "ran", 0) + 1, getattr(self, "ran", 0) + len(peaks)
        with open(os.path.join(self.box.state, "sessions.log"), "a") as log:
            for n, peak in enumerate(peaks, first):
                at = stamp(self.moment - timedelta(hours=1))
                log.write(json.dumps({"at": at, "event": "start", "tmux": f"review-api-{n}", "session": f"s-{n}",
                                      "repo": "api", "pr": n, "kind": "full"}) + "\n")
                log.write(json.dumps({"at": at, "event": "end", "tmux": f"review-api-{n}", "why": "finished",
                                      "peakMB": peak}) + "\n")

    def test_past_4_it_asks_every_time_and_says_what_each_review_took_here_up_to_8(self):
        """The maintainer: "also why is max workers 4?", then "want that" to up to 8, and above 4 the question says
        roughly what each extra worker costs (specs/workers8-accepted.png, 2): the average peak memory of the
        queue's last 10 reviews on this Mac, "not known yet" with fewer than 3; inside the quiet time too."""
        self.set("prs", 2, ack=True)                      # a yes: quiet for a day
        for n in (3, 4):
            code, answer = self.set("prs", n)
            self.assertEqual((code, answer["message"]), (200, f"PR reviews: {n} workers"), "up to 4: quiet")
        code, answer = self.set("prs", 5)
        self.assertEqual((code, answer["ok"], self.numbers()), (200, False, {"prs": 4}), "past 4: asks, saves nothing")
        self.assertEqual({key: answer["ask"][key] for key in ("title", "sub", "yes", "always", "past", "least")},
                         {"title": "Add another PR-review worker?", "yes": "Add a worker", "always": True, "past": 4,
                          "least": 3, "sub": "5 reviews would run at the same time, each using your Claude usage."})
        self.assertEqual(answer["ask"]["costs"], [{"reviews": "PR reviews", "mb": None, "of": None}], "not known yet")
        self.passes(380, 400)
        self.assertEqual(self.set("prs", 5)[1]["ask"]["costs"][0]["mb"], None, "2 reviews: not known yet")
        self.passes(420)
        self.assertEqual(self.set("prs", 5)[1]["ask"]["costs"], [{"reviews": "PR reviews", "mb": 400, "of": 3}])
        code, answer = self.set("prs", 5, ack=True)
        self.assertEqual((code, answer["message"], self.numbers()), (200, "PR reviews: 5 workers", {"prs": 5}))
        code, answer = self.set("prs", 8)
        self.assertEqual((answer["ask"]["title"], answer["ask"]["yes"]), ("Add 3 more PR-review workers?", "Add workers"))
        code, answer = self.set("prs", 8, ack=True)
        self.assertEqual((code, answer["message"], self.numbers()), (200, "PR reviews: 8 workers", {"prs": 8}))
        self.assertEqual((answer["status"]["background"]["atOnce"]["prs"], answer["status"]["background"]["atOnceMost"]),
                         (8, 8), "the page greys ▲ at 8")
        code, answer = self.set("prs", 9, ack=True)
        self.assertEqual((code, answer["message"], self.numbers()), (400, "which queue and number (1 to 8)?", {"prs": 8}))
        code, answer = self.set("mine", 5)
        self.assertEqual((answer["ask"]["title"], answer["ask"]["costs"]),
                         ("Add 4 more My PRs workers?", [{"reviews": "private reviews of your PRs", "mb": None, "of": None}]),
                         "My PRs: its own reviews, none so far")


class Terminal(unittest.TestCase):
    """Open terminal on a card (bin/terminal/terminal.py): the PR's background session through `tmux attach` on a
    pseudo-terminal of the server, streamed to the page; the fake tmux's attach says its size and what was typed."""

    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        self.box.background_on()
        started = stamp(datetime.now(timezone.utc).replace(microsecond=0) - timedelta(minutes=2))
        record = {"session": "s-209", "limit": 30, "stay": 30, "startedAt": started}
        folder = os.path.join(self.box.state, "background")
        os.makedirs(folder)
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({"review-api-209": dict(record, name="review-api-209", repo="api", pr=209),
                       "review-web-77": dict(record, name="review-web-77", repo="web", pr=77)}, out)
        done = self.box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", "review-api-209", "-c", self.box.home,
                             "sleep", "300"])
        self.assertEqual(done.returncode, 0, done.stderr)   # web #77's session is gone: only its record is left
        proc, self.base, self.token = self.box.start_server()
        self.port = urllib.parse.urlparse(self.base).port
        self.origin = f"http://127.0.0.1:{self.port}"

    def request(self, path, body, headers=None, token=None):
        """(connection, response) of one POST; headers replace the page's own (Host and Origin this server)."""
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=10)
        sent = {"Content-Type": "application/json", "Origin": self.origin}
        sent.update(headers or {})
        conn.request("POST", f"{path}?t={token or self.token}", json.dumps(body), {k: v for k, v in sent.items() if v})
        return conn, conn.getresponse()

    def call(self, path, body, **kwargs):
        conn, answer = self.request(path, body, **kwargs)
        try:
            raw = answer.read()
            return answer.status, (json.loads(raw) if raw.startswith(b"{") else raw.decode())
        finally:
            conn.close()

    def until(self, answer, text, seen):
        """Reads the stream until `text` came; returns all read so far."""
        end = time.time() + 10
        while text not in seen and time.time() < end:
            chunk = answer.read1(4096)
            if not chunk:
                break
            seen += chunk.decode("utf-8", "replace")
        self.assertIn(text, seen)
        return seen

    def attached(self):
        """The pids of the fake tmux attach clients that still run."""
        try:
            with open(os.path.join(self.box.home, ".fake-gh", "tmux", "attached")) as source:
                pids = [int(line) for line in source if line.strip()]
        except OSError:
            return []
        running = []
        for pid in pids:
            state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
            if state and not state.startswith("Z"):
                running.append(pid)
        return running

    def test_the_session_opens_in_the_page_takes_keys_and_its_size_and_close_leaves_it_running(self):
        conn, answer = self.request("/api/terminal/open", {"repo": "api", "pr": 209, "cols": 100, "rows": 30})
        self.assertEqual((answer.status, answer.getheader("X-Terminal-Session")), (200, "review-api-209"))
        term = answer.getheader("X-Terminal-Id")
        seen = self.until(answer, "[fake tmux] attached to review-api-209 (100x30)", "")
        self.assertEqual(self.call("/api/terminal/input", {"id": term, "data": "héllo\r"}), (200, {"ok": True}))
        seen = self.until(answer, "got: héllo", seen)
        self.assertEqual(self.call("/api/terminal/resize", {"id": term, "cols": 120, "rows": 40}), (200, {"ok": True}))
        self.until(answer, "size 120x40", seen)
        self.assertIn(["-u", "attach-session", "-t", "=review-api-209"], self.box.tmux())
        self.assertEqual(len(self.attached()), 1)
        self.assertEqual(self.call("/api/terminal/close", {"id": term}), (200, {"ok": True}))
        self.assertTrue(self.box.wait_for(lambda: not self.attached(), timeout=10), "the tmux client is gone")
        self.assertEqual(answer.read(), b"", "the stream ends")
        conn.close()
        self.assertEqual(self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=review-api-209"]).returncode, 0,
                         "the session goes on")
        self.assertEqual(self.call("/api/terminal/input", {"id": term, "data": "x"})[0], 404)

    def test_a_session_an_older_version_started_on_the_default_tmux_server_opens_too(self):
        done = self.box.run(["tmux", "new-session", "-d", "-s", "review-web-77", "-c", self.box.home, "sleep", "300"])
        self.assertEqual(done.returncode, 0, done.stderr)   # before pr-watch had its own tmux server (-L pr-watch)
        conn, answer = self.request("/api/terminal/open", {"repo": "web", "pr": 77})
        self.assertEqual(answer.status, 200)
        self.until(answer, "[fake tmux] attached to review-web-77", "")
        self.assertIn({"args": ["-u", "attach-session", "-t", "=review-web-77"], "server": "default"},
                      [{key: entry[key] for key in ("args", "server")} for entry in self.box.lines("tmux.log")])
        conn.close()

    def test_eight_terminals_at_most_and_a_server_that_stops_detaches_them(self):
        opened = [self.request("/api/terminal/open", {"repo": "api", "pr": 209}) for _ in range(8)]
        for conn, answer in opened:
            self.until(answer, "attached to review-api-209", "")
        self.assertEqual(self.call("/api/terminal/open", {"repo": "api", "pr": 209}),
                         (409, {"ok": False, "message": "8 terminals are open already: close one first"}))
        self.assertNotIn('"terminal"', self.box.state_file("errors.log"), "a limit, not an error")
        term = opened[0][1].getheader("X-Terminal-Id")
        code, answer = self.call("/api/terminal/input", {"id": term, "data": "x" * 65537})
        self.assertEqual((code, answer["message"]), (400, "data: the keys, as text"))
        self.assertEqual(len(self.attached()), 8)
        self.box.stop(self.box.processes[-1])            # the server stops (idle, an update's restart)
        self.assertTrue(self.box.wait_for(lambda: not self.attached(), timeout=15), "no tmux client left running")
        for conn, answer in opened:
            conn.close()

    def test_the_page_going_away_detaches_and_the_session_ending_ends_the_stream(self):
        conn, answer = self.request("/api/terminal/open", {"repo": "api", "pr": 209, "cols": 80, "rows": 24})
        self.until(answer, "attached to review-api-209 (80x24)", "")
        answer.fp.raw._sock.shutdown(2)                   # the page closed or the panel aborted its read
        answer.close()
        self.assertTrue(self.box.wait_for(lambda: not self.attached(), timeout=10), "the tmux client is gone")
        conn, answer = self.request("/api/terminal/open", {"repo": "api", "pr": 209})
        self.until(answer, "(80x24)", "")                 # no size given: 80x24
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-209"])
        self.until(answer, "session ended", "")
        self.assertEqual(answer.read(), b"")
        conn.close()
        self.assertEqual(self.call("/api/terminal/open", {"repo": "api", "pr": 209}),
                         (404, {"ok": False, "message": "api #209: nothing to reopen: no review session of this PR was "
                                                        "recorded"}), "never a dead terminal")

    def closed(self, transcript=True, head="a" * 40):
        """api #209's pass over and its window closed: only its record in past.json (and its log, unless not)."""
        self.box.run(["tmux", "-L", "pr-watch", "kill-session", "-t", "=review-api-209"])
        folder = os.path.join(self.box.state, "background")
        with open(os.path.join(folder, "sessions.json"), "w") as out:
            json.dump({}, out)
        started = stamp(datetime.now(timezone.utc).replace(microsecond=0) - timedelta(hours=2))
        with open(os.path.join(folder, "past.json"), "w") as out:
            json.dump({"api#209": [{"session": "s-old", "name": "review-api-209", "repo": "api", "pr": 209,
                                    "where": self.box.home, "head": head, "startedAt": started,
                                    "passEndedAt": started}]}, out)
        with open(os.path.join(self.box.state, "events.log"), "a") as out:
            for minutes in (90, 30):                      # two pushes since that pass, one before it
                out.write(f"{stamp(datetime.now(timezone.utc) - timedelta(minutes=minutes))} api PR 209 (291 lines): "
                          f"pushed {head[:7]} -> 2090000 · review: auto\n")
            out.write(f"{stamp(datetime.now(timezone.utc) - timedelta(hours=3))} api PR 209 (291 lines): pushed "
                      f"1111111 -> {head[:7]} · review: auto\n")
        if transcript:
            log = os.path.join(self.box.home, ".claude", "projects", "-x", "s-old.jsonl")
            os.makedirs(os.path.dirname(log), exist_ok=True)
            with open(log, "w") as out:
                out.write(json.dumps({"type": "user", "timestamp": started,
                                      "message": {"role": "user", "content": "Review PR 209 of acme/api"}}) + "\n")
                out.write(json.dumps({"type": "assistant", "timestamp": started, "message": {
                    "role": "assistant", "content": [{"type": "text", "text": "Approved: nothing outstanding."}]}}) + "\n")

    def test_a_closed_session_reopens_with_its_memory_and_says_the_pr_moved(self):
        """The maintainer: "resume any session that had a terminal just by clicking open terminal, and if it was
        closed, resume it". Its window closed: Open terminal starts `claude --resume <id>` in its folder."""
        self.closed()
        cards = self.box.wait_for(lambda: [pr for repo in json.loads(urllib.request.urlopen(
            f"{self.base}/api/status?t={self.token}", timeout=10).read())["repos"] for pr in repo["prs"]
            if pr["number"] == 209 and repo["name"] == "api"], timeout=20, step=0.2)
        self.assertEqual({key: cards[0]["past"][key] for key in ("head", "open", "why", "session")},
                         {"head": "aaaaaaa", "open": False, "why": None, "session": "s-old"})
        conn, answer = self.request("/api/terminal/open", {"repo": "api", "pr": 209, "cols": 100, "rows": 30})
        self.assertEqual((answer.status, answer.getheader("X-Terminal-Session"), answer.getheader("X-Terminal-Reopened"),
                          answer.getheader("X-Terminal-Claude")), (200, "review-api-209-2", "1", "s-old"))
        self.assertEqual(urllib.parse.unquote(answer.getheader("X-Terminal-Note")),
                         "Review of aaaaaaa · the PR is now at 2090000 (2 pushes since)")
        self.until(answer, "attached to review-api-209-2 (100x30)", "")
        [started] = [entry for entry in self.box.lines("tmux.log") if entry["args"][0] == "new-session"
                     and "review-api-209-2" in entry["args"]]
        args = started["args"]
        self.assertEqual(args[args.index("-c") + 1], self.box.home, "in its own folder: Claude Code finds it there")
        self.assertEqual(args[args.index("--resume") + 1], "s-old")
        self.assertIn("Edit", permrules.settings(args)["hooks"]["PreToolUse"][0]["matcher"])
        self.assertEqual(started["server"], "pr-watch")
        conn.close()
        reopened = json.loads(self.box.state_file("background/reopened.json"))
        self.assertEqual(reopened["review-api-209-2"]["session"], "s-old")
        again, answer = self.request("/api/terminal/open", {"repo": "api", "pr": 209})
        self.until(answer, "attached to review-api-209-2", "")
        again.close()
        self.assertEqual(len([entry for entry in self.box.tmux() if entry[0] == "new-session"
                              and "review-api-209-2" in entry]), 1, "one already open is used as it is")
        code, saved = self.call("/api/terminal/export", {"repo": "api", "pr": 209, "session": "s-old"})
        self.assertEqual(code, 200, saved)
        self.assertTrue(saved["message"].startswith("Saved api-209-aaaaaaa-"), saved)
        with open(saved["path"]) as source:
            text = source.read()
        self.assertTrue(text.startswith("# Review session: api #209\n"), text)
        self.assertIn("Approved: nothing outstanding.", text)
        self.assertEqual(os.path.dirname(saved["path"]), os.path.join(self.box.state, "exports"))

    def test_nothing_to_reopen_says_why_and_opens_no_dead_terminal(self):
        self.closed(transcript=False)
        self.assertEqual(self.call("/api/terminal/open", {"repo": "api", "pr": 209}),
                         (404, {"ok": False, "message": "api #209: nothing to reopen: Claude Code no longer has its "
                                                        "session"}))
        self.assertEqual(self.call("/api/terminal/export", {"repo": "api", "pr": 209}),
                         (404, {"ok": False, "message": "api #209: nothing to export: Claude Code no longer has its "
                                                        "session"}))
        self.assertFalse([entry for entry in self.box.tmux() if entry[0] == "new-session"
                          and "review-api-209-2" in entry])

    def test_only_the_page_on_this_mac_opens_it(self):
        body = {"repo": "api", "pr": 209}
        for headers in ({"Origin": None}, {"Origin": "http://evil.example"}, {"Origin": "http://127.0.0.1:1"},
                        {"Origin": f"http://localhost:{self.port}"}, {"Sec-Fetch-Site": "cross-site"}):
            code, answer = self.call("/api/terminal/open", body, headers=headers)
            self.assertEqual((code, answer.get("message")),
                             (403, "The terminal opens only from PR Watch's own page on this Mac."), headers)
        self.assertEqual(self.call("/api/terminal/open", body, token="wrong")[0], 403)
        self.assertEqual(self.call("/api/terminal/open", {"repo": "web", "pr": 77}),
                         (404, {"ok": False, "message": "web #77: nothing to reopen: no review session of this PR was "
                                                        "recorded"}), "its tmux session is gone")
        self.assertEqual(self.call("/api/terminal/open", {"repo": "api", "pr": 1}),
                         (404, {"ok": False, "message": "api #1: nothing to reopen: no review session of this PR was "
                                                        "recorded"}), "a PR without one")
        self.assertEqual(self.call("/api/terminal/open", {"repo": "api", "pr": "x"}),
                         (400, {"ok": False, "message": "which PR?"}))
        conn, answer = self.request("/api/terminal/open", body)
        term = answer.getheader("X-Terminal-Id")
        self.until(answer, "attached to review-api-209", "")
        for what, sent in (("input", {"id": term, "data": "rm -rf ~\r"}), ("resize", {"id": term, "cols": 9, "rows": 9}),
                           ("close", {"id": term})):
            self.assertEqual(self.call(f"/api/terminal/{what}", sent, headers={"Origin": "http://evil.example"})[0], 403,
                             what)
        self.assertEqual(self.call("/api/terminal/close", {"id": term}), (200, {"ok": True}))
        self.assertNotIn("got:", answer.read().decode(), "nothing typed from another page")
        conn.close()
        self.assertTrue(self.box.wait_for(lambda: not self.attached(), timeout=10))
        self.assertEqual(self.call("/api/terminal/input", {"id": "made-up", "data": "rm -rf ~\r"}),
                         (404, {"ok": False, "message": "This terminal is closed: open it again from the card."}))
        self.assertEqual(self.attached(), [], "no tmux client started")
        for name in ("xterm.js", "addon-fit.js", "xterm.css"):   # the page's copy of xterm.js
            with urllib.request.urlopen(f"{self.base}/vendor/{name}?t={self.token}", timeout=10) as vendored:
                self.assertEqual(vendored.status, 200)
        with self.assertRaises(urllib.error.HTTPError):
            urllib.request.urlopen(f"{self.base}/vendor/LICENSE-xterm?t={self.token}", timeout=10)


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
                          update_check_interval=0, session_list=True,
                          working_hours={"from": "00:00", "to": "00:00"},   # all day: its PRs notify at any hour
                          repos=[{"repo": "acme/api", "name": "api", "blocker": True},   # an old key: dropped
                                 {"repo": "acme/web", "name": "web"}])
            hook_dir = os.path.join(box.home, "code", "api")
            os.makedirs(os.path.join(hook_dir, ".git"))
            request = {"config": config, "skills": True,
                       "jira": {"email": "me@example.com", "token": "t0k3n"}}
            code, answer = api.call("/api/setup/install", request)
            self.assertEqual(code, 200, answer)
            job = box.wait_for(lambda: (lambda d: d if d["done"] else None)(api.call("/api/setup/progress")[1]), 120, 1)
            text = "\n".join(job["lines"])
            self.assertTrue(job["ok"], text)
            self.assertIn("first check OK: 2 repos, 8 open PRs", text)
            self.assertIn("test notification sent", text)
            self.assertIn(f"session hook: added ({box.home}/.claude/settings.json)", text)
            self.assertEqual(os.listdir(hook_dir), [".git"], "nothing written in the repo")
            self.assertTrue(os.path.exists(os.path.join(box.home, "Library", "LaunchAgents", f"test.pr-watch.{box.id}.plist")))
            self.assertEqual(oct(os.stat(os.path.join(box.home, ".config", "jira", "credentials")).st_mode & 0o777), "0o600")
            self.assertEqual([m["path"] for m in box.mutations() if m["method"] == "POST" and m["path"] != "graphql"], [],
                             "no hold")
            self.assertEqual([m["path"] for m in box.mutations() if m["method"] == "PUT"],
                             ["repos/acme/web/pulls/80/reviews/8002/dismissals"],
                             "the first check releases the hold the old Stale-main guard left, once")
            with open(box.config) as saved:
                self.assertEqual(json.load(saved)["repos"], [{"repo": "acme/api", "name": "api"},
                                                             {"repo": "acme/web", "name": "web"}])
            self.assertTrue(any("-open" in n for n in box.notifications()), box.notifications())
            events = box.state_file("events.log").splitlines()
            self.assertEqual(len(events), 7)
            self.assertTrue(all(line.endswith("review: notify only (first look)") for line in events), events)
            self.assertEqual(box.state_file("review-count.json"), "", "the first look uses up no automatic review")

    def test_a_broken_claude_settings_file_stops_the_session_list_before_anything_is_installed(self):
        with Sandbox(config=False, seed=False) as box:
            os.makedirs(os.path.join(box.home, ".claude"))
            with open(os.path.join(box.home, ".claude", "settings.json"), "w") as out:
                out.write("{ not json")
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            _, state = api.call("/api/setup/state")
            config = dict(state["defaults"], github_host="github.com", me="octo-reviewer", state_dir=box.state,
                          label=f"test.pr-watch.{box.id}", tickets_dir=os.path.join(box.home, "t"), update_check_interval=0,
                          repos=[{"repo": "acme/api", "name": "api"}])
            self.assertEqual(api.call("/api/setup/hook-preview", {"dir": box.home})[0], 404, "no per-repo hook any more")
            code, answer = api.call("/api/setup/install", {"config": dict(config, session_list=True)})
            self.assertEqual(code, 400)
            self.assertIn("is not valid JSON", answer["errors"]["session_list"])
            self.assertFalse(os.path.exists(box.config), "nothing saved")
            self.assertEqual(api.call("/api/setup/progress")[1].get("idle"), True, "install.sh never ran")

    def test_add_them_for_me_merges_the_rules_into_the_claude_settings_after_a_backup(self):
        with Sandbox() as box:
            proc, base, token = box.start_server("--setup")
            api = Client(base, token)
            settings = os.path.join(box.home, ".claude", "settings.json")
            # Edit rules are paths as Claude Code reads them: "~/..." under the home folder, "//..." elsewhere
            base_rules = ["Bash(launchctl:*)", "Bash(plutil:*)", f"Edit(~/Library/LaunchAgents/test.pr-watch.{box.id}.plist)",
                          f"Bash({REPO}/install.sh:*)", f"Bash({REPO}/bin/pr-watch-ctl.sh:*)"]

            folder = os.path.join(box.state, "backups")         # never next to the file

            def backups():
                return sorted(os.listdir(folder)) if os.path.isdir(folder) else []

            def saved(path=settings):
                with open(path, encoding="utf-8") as source:
                    return json.load(source)
            self.assertEqual(api.call("/api/setup/rules", {}, token=False)[0], 403)
            self.assertFalse(os.path.exists(settings))
            code, answer = api.call("/api/setup/rules", {})   # no file yet: made, with no backup
            self.assertEqual((code, answer["status"], answer["added"], answer["present"], answer["path"], answer["backup"]),
                             (200, "added", base_rules, [], "~/.claude/settings.json", None))
            self.assertEqual(saved(), {"permissions": {"allow": base_rules}})
            self.assertEqual(backups(), [])
            code, answer = api.call("/api/setup/rules", {})   # the second press changes nothing
            self.assertEqual((code, answer["status"], answer["added"], answer["present"], answer["backup"]),
                             (200, "present", [], base_rules, None))
            self.assertEqual(backups(), [])
            mine = {"model": "opus", "env": {"TOKEN": "x", "NAME": "é"}, "statusLine": {"command": "echo → ✓ 😀"},
                    "permissions": {"deny": ["Bash(rm:*)"]}}   # no allow key
            for kept, allow in ((mine, []), ({"permissions": {"allow": ["Read(**)", "Bash(plutil:*)", "Read(**)"]}},
                                              ["Read(**)", "Bash(plutil:*)", "Read(**)"])):
                shutil.rmtree(os.path.dirname(settings))
                os.makedirs(os.path.dirname(settings))
                with open(settings, "w", encoding="utf-8") as out:
                    json.dump(kept, out, ensure_ascii=False)
                os.chmod(settings, 0o600)
                before = box.read(".claude", "settings.json")
                had = backups()
                code, answer = api.call("/api/setup/rules", {})
                wanted = base_rules
                self.assertEqual(code, 200, answer)
                self.assertEqual(answer["added"], [rule for rule in wanted if rule not in allow], "each rule once")
                self.assertEqual(answer["present"], [rule for rule in wanted if rule in allow])
                expected = json.loads(json.dumps(kept))
                expected.setdefault("permissions", {})["allow"] = allow + answer["added"]
                self.assertEqual(saved(), expected, "the rest of the file as it was")
                if kept is mine:                          # your own text as you wrote it, not \u escapes
                    with open(settings, encoding="utf-8") as source:
                        self.assertIn('"command": "echo → ✓ 😀"', source.read())
                [backup] = [name for name in backups() if name not in had]
                self.assertEqual(answer["backup"], f"~/state/backups/{backup}")
                self.assertRegex(backup, r"^settings\.json\.\d{14}(-\d+)?$")
                self.assertEqual(box.read("state", "backups", backup), before)
                self.assertEqual(os.listdir(os.path.dirname(settings)), ["settings.json"], "no backup next to it")
                self.assertEqual(oct(os.stat(settings).st_mode & 0o777), "0o600", "as private as it was")
            dotfiles = os.path.join(box.home, "dotfiles", "claude-settings.json")   # a linked settings file stays a link
            os.makedirs(os.path.dirname(dotfiles))
            with open(dotfiles, "w") as out:
                out.write('{"model": "opus"}')
            os.remove(settings)
            os.symlink(dotfiles, settings)
            had = backups()
            code, answer = api.call("/api/setup/rules", {})
            self.assertEqual((code, answer["status"], answer["added"]), (200, "added", base_rules), answer)
            self.assertTrue(os.path.islink(settings), "still a link")
            self.assertEqual(os.readlink(settings), dotfiles)
            self.assertEqual(saved(dotfiles), {"model": "opus", "permissions": {"allow": base_rules}}, "its file has the rules")
            [backup] = [name for name in backups() if name not in had]
            self.assertFalse(os.path.islink(os.path.join(folder, backup)))
            self.assertEqual(box.read("state", "backups", backup), '{"model": "opus"}')
            self.assertEqual(os.listdir(os.path.dirname(dotfiles)), ["claude-settings.json"], "nothing left next to it")
            self.assertEqual(errors(box), {})
            for broken, why in (("{ not json", "is not valid JSON"), ("[]", "has no settings object with a permissions.allow list"),
                                ('{"permissions": {"allow": "Bash(ls)"}}', "has no settings object")):
                with open(settings, "w") as out:
                    out.write(broken)
                had = backups()
                code, answer = api.call("/api/setup/rules", {})
                self.assertEqual((code, answer["ok"]), (400, False), broken)
                self.assertTrue(answer["message"].startswith(f"Not added: {settings} {why}"), answer["message"])
                self.assertEqual(box.read(".claude", "settings.json"), broken, "refused: left as it is")
                self.assertEqual(backups(), had)
            record = errors(box)[f"Permission rules not added: {settings} is not valid JSON "
                                 "(Expecting property name enclosed in double quotes: line 1 column 3 (char 2))"]
            self.assertEqual((record["source"], record["severity"]), ("setup", "error"))
            self.assertIn("press Add them for me again", record["fixHint"])

    def test_add_them_for_me_in_a_dry_run_says_what_it_would_add_and_writes_nothing(self):
        with Sandbox() as box:
            proc, base, token = box.start_server("--setup", env={"DRY_RUN": "1"})
            api = Client(base, token)
            folder = os.path.join(box.home, ".claude")
            os.makedirs(folder, exist_ok=True)
            with open(os.path.join(folder, "settings.json"), "w") as out:
                out.write('{"model": "opus"}')
            had = sorted(os.listdir(folder))
            code, answer = api.call("/api/setup/rules", {})
            self.assertEqual((code, answer["ok"], answer["status"], len(answer["added"]), answer["added"][-1], answer["backup"]),
                             (200, True, "would add", 5, f"Bash({REPO}/bin/pr-watch-ctl.sh:*)", None))
            self.assertEqual(box.read(".claude", "settings.json"), '{"model": "opus"}', "unchanged")
            self.assertEqual(sorted(os.listdir(folder)), had, "no backup")
            self.assertEqual(errors(box), {})

    def test_uninstall_stops_every_dashboard_of_this_install_and_says_nothing_runs(self):
        """Item: nothing of pr-watch keeps running. The uninstall stops every dashboard of this install (an older one
        too), never another install's; the one that ran it stops once it answered; the last line says so."""
        with Sandbox() as box:
            box.install()
            proc, base, token = box.start_server()
            pids = os.path.join(box.state, ".dashboard-pids")
            self.assertTrue(os.path.exists(os.path.join(pids, str(proc.pid))), "each dashboard writes its pid")
            older, other = (subprocess.Popen(["/usr/bin/python3", "-c", "import time; time.sleep(120)", "dashboard/server.py"],
                                             start_new_session=True) for _ in range(2))
            for extra in (older, other):
                self.addCleanup(lambda p=extra: (p.kill(), p.wait()))
            open(os.path.join(pids, str(older.pid)), "w").close()   # an older dashboard of this install
            code, answer = Client(base, token).call("/api/setup/uninstall", {"keep": True})
            self.assertEqual((code, answer["ok"], answer["left"], answer["nothingLeft"]), (200, True, [], True), answer)
            self.assertIn(f"stopped the dashboard (pid {older.pid})", answer["lines"])
            self.assertEqual(answer["lines"][-2:], ["Nothing of PR Watch is running any more.",
                                                    "Removed the LaunchAgent, the Desktop app, the skill links and the session hook."])
            self.assertIsNotNone(older.wait(timeout=10))
            self.assertIsNone(other.poll(), "another install's dashboard stays")
            self.assertIsNotNone(proc.wait(timeout=10), "the dashboard that ran it stops by itself")
            self.assertFalse(os.path.exists(os.path.join(box.fake, "launchd", f"test.pr-watch.{box.id}.loaded")))
            self.assertEqual(os.listdir(pids), [], "a dashboard that stops takes its pid out")
            self.assertTrue(os.path.exists(box.config), "Keep my settings: config.json and the state folder stay")

    def test_uninstall_without_keep_my_settings_removes_what_it_wrote(self):
        with Sandbox() as box:
            box.install()
            with open(box.config) as source:
                logs = os.path.join(box.home, "Library", "Logs", json.load(source)["title"])
            os.makedirs(logs)
            open(os.path.join(logs, "dashboard.log"), "w").close()
            proc, base, token = box.start_server()
            code, answer = Client(base, token).call("/api/setup/uninstall", {"keep": False})
            self.assertEqual((code, answer["nothingLeft"]), (200, True), answer)
            self.assertIn("Removed the LaunchAgent, the Desktop app, the skill links and the session hook, your settings, "
                          "the state folder and the logs.", answer["lines"])
            proc.wait(timeout=10)
            self.assertEqual([os.path.exists(path) for path in (box.config, box.state, logs)], [False, False, False])

    def test_uninstall_says_what_still_runs(self):
        """A job launchd will not let go of: the uninstall goes on, and its last check names it and why."""
        with Sandbox() as box:
            box.install()
            label = f"test.pr-watch.{box.id}"
            open(os.path.join(box.fake, "launchd", label + ".stuck"), "w").close()
            result = box.run(["./uninstall.sh"])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn(f"Still running:\n  The watcher's job {label}: launchd did not remove it "
                          f"(launchctl bootout gui/{os.getuid()}/{label})\n", result.stdout)
            self.assertIn("Removed the LaunchAgent", result.stdout)

    def test_a_failed_uninstall_is_in_the_errors_panel(self):
        with Sandbox() as box:
            agents = os.path.join(box.home, "Library", "LaunchAgents")
            plist = os.path.join(agents, f"test.pr-watch.{box.id}.plist")
            os.makedirs(agents)
            open(plist, "w").close()
            os.chmod(agents, 0o500)                          # uninstall.sh cannot remove the plist
            try:
                proc, base, token = box.start_server("--setup")
                code, answer = Client(base, token).call("/api/setup/uninstall", {})
            finally:
                os.chmod(agents, 0o700)
            self.assertEqual((code, answer["ok"]), (400, False))
            self.assertEqual(answer["lines"][-1], f"rm: {plist}: Permission denied")
            [record] = [record for record in errors(box).values() if record["source"] == "setup"]
            self.assertEqual((record["severity"], record["message"]),
                             ("error", f"Uninstall failed: rm: {plist}: Permission denied"))
            self.assertEqual(record["detail"], "\n".join(answer["lines"]))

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
                          repos=[{"repo": "acme/api", "name": "api"}])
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
