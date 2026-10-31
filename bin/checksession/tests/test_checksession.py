"""A required check still red after one rerun gets its own check session (bin/checksession/): the threads' turn
(due.py: the rerun, the claim), the start (start.run), the session's two words (staged.py), the call and the tidy-up
(api.py). The rerun is swapped at its module and the top is a fake Top (core/sessiontop.py); the state folder is a
temporary one."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from branchhold import api as branchhold  # noqa: E402
from checksession import api, due, record, staged, start, tools  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 29, 9, 0, tzinfo=timezone.utc)
MIN = timedelta(minutes=1)
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
URL = "https://github.com/acme/api/actions/runs/123/job/9"
RED = {"name": "test", "required": True, "url": URL, "at": "2026-10-29T08:50:00Z"}
PR = {"number": 230, "head": "a" * 40, "branch": "feature"}


class Push:
    """apppush's Top, as said: the PR as the last check read it, the folder the fix is kept in, no switch off."""

    def refusal(self, config, repo_name, number, session):
        return None

    def empty(self, diff):
        return ""

    def card_pr(self, config, repo_name, number):
        return PR

    def fix_place(self, config, repo_name, head, review, branch, diff, folder, here):
        return "/work/api-230-feature", ""

    def off(self, config, repo_name, number):
        return None


class Top:
    """core/sessiontop.Top, as said: what was launched and spawned is kept; `refuse` makes ready() refuse."""

    class Refused(Exception):
        pass

    def __init__(self, refuse=None):
        self.launched, self.spawned, self.refuse, self.skill, self.ruled = [], [], refuse, None, []
        self.host, self.push = mock.Mock(), Push()

    def spawn(self, job, state_dir, repo_name, number):
        self.spawned.append((job, state_dir, repo_name, number))

    def watched(self, config, repo_name):
        return API

    def branch_of(self, review):
        return review["branch"]

    def review(self, config, repo_name, number):
        return {"branch": "feature"}

    def ticket_key(self, config, repo_name, number, review):
        return "API-12"

    def rules(self, skill, words, bash, where, starts):
        self.ruled.append((skill, words, bash, where, starts))
        return ["--rules"]

    def ready(self, config, now, skill):
        self.skill = skill
        if self.refuse:
            raise self.Refused(self.refuse)

    def worktree(self, config, repo, number, branch):
        return f"/work/{repo['name']}-{number}-{branch}"

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), rules=None):
        self.launched.append({"window": window, "where": where, "name": name, "text": text, "limits": limits,
                              "rules": rules})


class Case(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="checksession-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [API]}
        self.top = Top()
        patcher = mock.patch.object(start.buildcommands, "of", return_value=["pytest"])
        patcher.start()
        self.addCleanup(patcher.stop)

    def red(self, **more):
        failingchecks.change(self.state, "api", 230, {"head": "abc1234", "mine": True, "failing": [dict(RED, **more)]})

    def claims(self, now, **options):
        """What due() claimed at `now`: [(repo, PR number, record key, check)]."""
        claimed = []
        take = lambda config, repo_name, pr, key, name, at: claimed.append((repo_name, pr, key, name))   # noqa: E731
        due.due(self.top, self.config, now, claim=take, **options)
        return claimed

    def run_start(self, key="abc1234@test"):
        record.put(self.state, "api", 230, {"key": key, "check": key.split("@")[1], "state": "starting",
                                            "at": "2026-10-29T09:00:00Z"})
        return start.run(self.top, self.config, "api", 230, T0)


class Turn(Case):
    def test_a_red_required_check_is_run_again_once_then_a_check_session_starts(self):
        self.red()
        reruns = []
        ran = lambda repo, run: (reruns.append(run), (True, ""))[1]   # noqa: E731
        self.assertEqual(self.claims(T0, rerun_it=ran), [], "rerun first, no session yet")
        self.assertEqual(reruns, ["123"])
        self.assertEqual(failingchecks.of(self.state, "api", 230)["reruns"]["test"],
                         {"head": "abc1234", "at": "2026-10-29T09:00:00Z", "run": "123", "ok": True, "why": ""})
        self.assertEqual(self.claims(T0 + MIN, rerun_it=ran), [], "the rerun has not reported: wait for it")
        self.red(at="2026-10-29T09:05:00Z")             # failed again after its rerun
        self.assertEqual(self.claims(T0 + 6 * MIN, rerun_it=ran), [("api", 230, "abc1234@test", "test")])
        self.assertEqual(reruns, ["123"], "once")
        self.assertEqual([m for m in thread.of(self.state, "api", 230).get("log") or [] if m["kind"] == thread.CHECK], [],
                         "no check is told to a session")

    def test_the_turn_hands_the_top_to_the_claim_which_has_it_spawn_the_run(self):
        self.red()
        failingchecks.change(self.state, "api", 230, {"reruns": {"test": {
            "head": "abc1234", "at": "2026-10-29T08:40:00Z", "run": "123", "ok": True, "why": ""}}})
        self.assertEqual(due.due(self.top, self.config, T0), [
            "api PR 230: test is still red after its rerun: it goes to a check session"])
        self.assertEqual(self.top.spawned, [("check", self.state, "api", 230)])
        self.assertEqual(record.of(self.state, "api", 230)["state"], "starting")

    def test_a_check_green_on_its_rerun_starts_none(self):
        self.red()
        ran = mock.Mock(return_value=(True, ""))
        self.claims(T0, rerun_it=ran)
        failingchecks.change(self.state, "api", 230, {"failing": []})     # green on the rerun: it left "failing"
        self.assertEqual(self.claims(T0 + 6 * MIN, rerun_it=ran), [])
        ran.assert_called_once()

    def test_a_check_not_required_or_with_check_pass_off_gets_nothing(self):
        ran = mock.Mock(return_value=(True, ""))
        self.red(required=False)
        self.assertEqual(self.claims(T0, rerun_it=ran), [])
        self.red()
        failingchecks.change(self.state, "api", 230, {"mine": False})      # another person's PR
        self.assertEqual(self.claims(T0, rerun_it=ran), [])
        failingchecks.change(self.state, "api", 230, {"mine": True})
        off = dict(self.config, investigate_checks={"on": False})
        self.config = off
        self.assertEqual(self.claims(T0, rerun_it=ran), [])
        ran.assert_not_called()

    def test_a_check_no_rerun_can_start_goes_to_its_session_at_once(self):
        self.red(url="https://ci.example/build/7")        # not an Actions run
        ran = mock.Mock()
        self.assertEqual(self.claims(T0, rerun_it=ran), [("api", 230, "abc1234@test", "test")])
        ran.assert_not_called()
        self.assertFalse(failingchecks.of(self.state, "api", 230)["reruns"]["test"]["ok"])
        self.red()
        refused = mock.Mock(return_value=(False, "gh run rerun: HTTP 403"))
        failingchecks.change(self.state, "api", 230, {"reruns": {}})
        record.put(self.state, "api", 230, None)
        self.assertEqual(self.claims(T0 + MIN, rerun_it=refused), [("api", 230, "abc1234@test", "test")])

    def test_one_session_per_pr_and_once_per_head_and_check(self):
        self.red()
        failingchecks.change(self.state, "api", 230, {"reruns": {"test": {
            "head": "abc1234", "at": "2026-10-29T08:40:00Z", "run": "123", "ok": True, "why": "", "session": True}}})
        record.put(self.state, "api", 230, {"key": "abc1234@test", "state": "started", "name": "check-API-12-api-230",
                                            "at": "2026-10-29T09:00:00Z"})
        with mock.patch.object(api.tmux, "alive", return_value=True):
            self.assertEqual(self.claims(T0), [], "one is on it")
        with mock.patch.object(api.tmux, "alive", return_value=False):
            self.assertEqual(self.claims(T0), [], "its window closed: not started again for this head and check")
            record.put(self.state, "api", 230, {"key": "abc1234@test", "state": "waits", "at": "2026-10-29T09:00:00Z"})
            self.assertEqual(len(self.claims(T0)), 1, "a start that waited for the branch tries again")
            branchhold.take(self.state, "api", 230, "fixes", T0)
            self.assertEqual(self.claims(T0), [], "the fixes job holds the branch")

    def test_two_red_checks_get_a_session_each_never_the_same_one_again(self):
        failingchecks.change(self.state, "api", 230, {"head": "abc1234", "mine": True, "failing": [
            dict(RED, name="a"), dict(RED, name="b")], "reruns": {name: {
                "head": "abc1234", "at": "2026-10-29T08:40:00Z", "run": "123", "ok": True, "why": ""} for name in "ab"}})
        claimed = []

        def take(config, repo_name, number, key, name, at):          # claim(): the record, as start.claim() keeps it
            claimed.append(name)
            record.put(self.state, repo_name, number, {"key": key, "check": name, "state": "starting", "at": "x"})
        for turn in range(4):
            due.due(self.top, self.config, T0 + turn * MIN, claim=take)
            record.change(self.state, "api", 230, {"state": "call"})   # each ends as a call (or is refused)
        self.assertEqual(claimed, ["a", "b"], "each check once for this head")

    def test_a_new_head_starts_it_all_again_even_after_a_session_for_the_old_one(self):
        self.red()
        failingchecks.change(self.state, "api", 230, {"reruns": {"test": {
            "head": "abc1234", "at": "2026-10-29T08:40:00Z", "run": "123", "ok": True, "why": "", "session": True}}})
        record.put(self.state, "api", 230, {"key": "abc1234@test", "check": "test", "state": "staged",
                                            "at": "2026-10-29T09:00:00Z"})
        self.assertEqual(self.claims(T0), [], "this head had its session")
        failingchecks.change(self.state, "api", 230, {"head": "def5678"})
        ran = mock.Mock(return_value=(True, ""))
        self.assertEqual(self.claims(T0 + MIN, rerun_it=ran), [], "a new head: its rerun first")
        ran.assert_called_once()
        failingchecks.change(self.state, "api", 230, {"failing": [dict(RED, at="2026-10-29T09:30:00Z")]})
        self.assertEqual(self.claims(T0 + 40 * MIN, rerun_it=ran), [("api", 230, "def5678@test", "test")])


class Starts(Case):
    def test_the_session_is_named_check_ticket_repo_pr(self):
        failingchecks.change(self.state, "api", 230, {"head": "abc1234", "found": {"test": {
            "verdict": "The PR: the query plan changed.", "details": "- Fix: add the index", "head": "abc1234"}},
            "failing": [RED]})
        ok, said = self.run_start()
        self.assertTrue(ok, said)
        [launched] = self.top.launched
        self.assertEqual((launched["name"], launched["window"], self.top.skill),
                         ("check-API-12-api-230", "check-API-12-api-230", "pr-check"))
        self.assertEqual(launched["where"], "/work/api-230-feature")
        self.assertIn("test", launched["text"])
        self.assertIn(URL, launched["text"])
        self.assertIn("the query plan changed", launched["text"])
        self.assertEqual(launched["limits"]["ctl_words"], list(tools.WORDS))
        kept = record.of(self.state, "api", 230)
        self.assertEqual((kept["state"], kept["name"], kept["where"]),
                         ("started", "check-API-12-api-230", "/work/api-230-feature"))
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "check")
        with mock.patch.object(api.tmux, "alive", return_value=True):
            on_it = api.owner(self.config, "api", 230)
        self.assertEqual((on_it["id"], on_it["who"]), ("check:test", "check-API-12-api-230"))
        self.assertEqual(self.top.ruled, [(tools.SKILL, tools.WORDS, tools.BASH, "/work/api-230-feature", ["pytest"])])
        with mock.patch.object(api.tmux, "alive", return_value=False):
            self.assertIsNone(api.owner(self.config, "api", 230), "its window is gone")

    def test_a_branch_held_by_fixes_waits_and_launches_nothing(self):
        branchhold.take(self.state, "api", 230, "fixes", T0)
        ok, said = self.run_start()
        self.assertFalse(ok)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "waits")
        self.assertEqual(self.top.launched, [])

    def test_claude_code_not_ready_is_a_call_and_the_branch_is_given_back(self):
        self.top.refuse = "Claude Code is not logged in"
        ok, said = self.run_start()
        self.assertFalse(ok)
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")
        [row] = api.call(self.config, "api", 230)
        self.assertEqual(row["text"], "The check session could not fix test: Claude Code is not logged in")


class Words(Case):
    def setUp(self):
        super().setUp()
        self.red()
        self.run_start()
        self.record = record.of(self.state, "api", 230)

    def test_check_staged_leads_to_the_push(self):
        code, said = staged.staged(self.top, self.config, API, 230, self.record["session"], "", T0)
        self.assertEqual(code, 0, said)
        self.assertEqual(fixpush.of(self.state, "api", 230)["staged"]["folder"], self.record["where"])
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "push")
        kept = record.of(self.state, "api", 230)
        self.assertEqual((kept["state"], kept["why"]), ("staged", "fix staged"))
        self.assertTrue([m for m in thread.of(self.state, "api", 230)["log"] if m["to"] == thread.REVIEW])

    def test_only_the_check_session_may_say_it(self):
        self.assertEqual(staged.staged(self.top, self.config, API, 230, "another", "", T0)[0], 1)
        self.assertEqual(staged.staged(self.top, self.config, API, 230, None, "", T0)[0], 1)
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "check")

    def test_check_call_is_a_call(self):
        code, said = staged.give_up(self.config, API, 230, self.record["session"], "it needs a secret", T0)
        self.assertEqual(code, 0)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "call")
        self.assertEqual(len(api.call(self.config, "api", 230)), 1)
        self.assertIn("it needs a secret", api.call(self.config, "api", 230)[0]["text"])
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")


class Tidy(Case):
    def test_a_done_session_is_closed_a_minute_after_and_a_closed_pr_forgotten(self):
        self.red()
        self.run_start()
        record.change(self.state, "api", 230, {"state": "staged", "at": "2026-10-29T09:00:00Z"})
        with mock.patch.object(api.tmux, "kill") as kill:
            api.tidy(self.config, "api", [230], T0 + timedelta(seconds=30))
            kill.assert_not_called()
            api.tidy(self.config, "api", [230], T0 + 2 * MIN)
            kill.assert_called_once_with("check-API-12-api-230")
            api.tidy(self.config, "api", [230], T0 + 3 * MIN)
            kill.assert_called_once()
            api.tidy(self.config, "api", [], T0 + 4 * MIN)
        self.assertEqual(record.of(self.state, "api", 230), {})


if __name__ == "__main__":
    unittest.main()
