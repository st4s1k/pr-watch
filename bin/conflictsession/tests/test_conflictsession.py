"""A conflict with main gets its own session (bin/conflictsession/): the start (start.run), the session's two words
(solved.py), the call and the tidy-up (api.py). The rebase, the host's clone and Claude Code's window are swapped at
their modules (the rebase itself: bin/rebase/tests/test_conflictrebase.py); the state folder is a temporary one."""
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
import devhands  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from conflictsession import api, record, solved, start, tools  # noqa: E402

T0 = datetime(2026, 10, 28, 9, 0, tzinfo=timezone.utc)
KEY = "9f8e7d6@a1b2c3d4e5"
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
REBASED = {"state": "rebased", "newHead": "f" * 40, "text": "rebased on main"}


class Hands:
    """devhands.Hands' steps, as said: what was launched is kept; `refuse` makes ready() refuse."""

    def __init__(self, refuse=None):
        self.launched, self.refuse, self.skill = [], refuse, None

    def ready(self, config, now, skill=devhands.SKILL):
        self.skill = skill
        if self.refuse:
            raise devhands.Refused(self.refuse)

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), rules=None):
        self.launched.append({"window": window, "where": where, "name": name, "text": text, "limits": limits,
                              "rules": rules})


class Case(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="conflictsession-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [API]}
        self.hands = Hands()
        record.put(self.state, "api", 230, {"key": KEY, "state": "starting", "at": "2026-10-28T09:00:00Z"})
        self.rebase = mock.Mock(conflict_start=mock.Mock(return_value=(["src/a.py"], None)),
                                conflict_solved=mock.Mock(), conflict_drop=mock.Mock(),
                                conflict_folder=lambda config, repo_name, number: f"/work/{repo_name}-{number}",
                                default_branch=lambda host, repo: "main")
        for target, name, value in ((start, "rebase", self.rebase), (solved, "rebase", self.rebase),
                                    (api, "rebase", self.rebase)):
            patcher = mock.patch.object(target, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        for name, value in (("read", {"branch": "feature"}),):
            patcher = mock.patch.object(start.selfreview, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        for target, name, value in ((start.devhands, "watched", API),
                                    (start.ticketsession, "of_pr", {"key": "api#230", "ticket": "API-12"}),
                                    (start.buildcommands, "of", ["pytest"]),
                                    (start.tools, "rules", ["--rules"])):
            patcher = mock.patch.object(target, name, return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def run_start(self):
        return start.run(self.config, "api", 230, T0, self.hands)


class Starts(Case):
    def test_the_session_is_named_conflict_ticket_repo_pr(self):
        ok, said = self.run_start()
        self.assertTrue(ok, said)
        [launched] = self.hands.launched
        self.assertEqual((launched["name"], launched["window"], self.hands.skill),
                         ("conflict-API-12-api-230", "conflict-API-12-api-230", "pr-conflict"))
        self.assertEqual(launched["where"], "/work/api-230")
        self.assertIn("src/a.py", launched["text"])
        self.assertEqual(launched["limits"]["ctl_words"], list(tools.WORDS))
        kept = record.of(self.state, "api", 230)
        self.assertEqual((kept["state"], kept["name"], kept["branch"]), ("started", "conflict-API-12-api-230", "feature"))
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "conflict", "kept until it says solved")
        self.assertEqual(api.card(kept)["who"], "conflict-API-12-api-230")

    def test_a_resolution_replayed_needs_no_session_and_gives_the_branch_back(self):
        self.rebase.conflict_start.return_value = ([], REBASED)
        ok, said = self.run_start()
        self.assertEqual((ok, said, self.hands.launched), (True, "replayed", []))
        self.assertEqual(record.of(self.state, "api", 230)["state"], "solved")
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")

    def test_a_rebase_skipped_without_a_session_is_a_call_not_solved(self):
        self.rebase.conflict_start.return_value = ([], {"state": "skipped", "why": "check", "text": "not rebased: the check failed"})
        ok, said = self.run_start()
        self.assertFalse(ok)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "call")
        self.assertIn("the check failed", api.call(self.config, "api", 230)[0]["text"])

    def test_the_branch_from_the_card_needs_no_private_review(self):
        record.put(self.state, "api", 230, {"key": KEY, "state": "starting", "at": "2026-10-28T09:00:00Z",
                                            "branch": "from-the-card"})
        with mock.patch.object(start.selfreview, "read", return_value=None):
            self.run_start()
        self.assertEqual(self.rebase.conflict_start.call_args[0][3]["branch"], "from-the-card")

    def test_a_branch_held_by_fixes_waits(self):
        branchhold.take(self.state, "api", 230, "fixes", T0)
        ok, said = self.run_start()
        self.assertFalse(ok)
        kept = record.of(self.state, "api", 230)
        self.assertEqual((kept["state"], kept["why"]), ("waits", "waits: the fixes job holds the branch"))
        self.rebase.conflict_start.assert_not_called()

    def test_claude_code_not_ready_is_a_call_and_the_branch_is_given_back(self):
        self.hands.refuse = "Claude Code is not logged in"
        ok, said = self.run_start()
        self.assertFalse(ok)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "call")
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")
        [row] = api.call(self.config, "api", 230)
        self.assertIn("Claude Code is not logged in", row["text"])
        self.assertEqual(self.hands.launched, [])


class Words(Case):
    def setUp(self):
        super().setUp()
        self.run_start()
        self.session = None
        self.record = record.of(self.state, "api", 230)

    def solved(self, session="x"):
        return solved.solved(self.config, API, 230, self.record["session"] if session == "x" else session, T0)

    def test_solved_pushes_and_gives_the_branch_back(self):
        self.rebase.conflict_solved.return_value = ([], REBASED)
        self.assertEqual(self.solved(), (0, "pushed fffffff: your job is done"))
        kept = record.of(self.state, "api", 230)
        self.assertEqual((kept["state"], kept["why"]), ("solved", "pushed fffffff"))
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")
        pr = self.rebase.conflict_solved.call_args[0][3]
        self.assertEqual(pr, {"number": 230, "head": "a1b2c3d4e5", "branch": "feature"})

    def test_the_next_commit_conflicting_is_told_with_its_files(self):
        self.rebase.conflict_solved.return_value = (["src/b.py"], None)
        code, said = self.solved()
        self.assertEqual(code, 1)
        self.assertIn("conflicts in src/b.py: solve and stage them, then run conflicts-solved again", said)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "started")

    def test_a_push_refused_is_a_call_never_an_overwrite(self):
        self.rebase.conflict_solved.return_value = ([], {"state": "skipped", "why": "lease",
                                                         "text": "not rebased: pushed meanwhile"})
        code, said = self.solved()
        self.assertEqual(code, 0)
        self.assertEqual(record.of(self.state, "api", 230)["state"], "call")
        self.assertIn("pushed meanwhile", api.call(self.config, "api", 230)[0]["text"])

    def test_only_the_conflict_session_may_say_it(self):
        self.assertEqual(self.solved("another")[0], 1)
        self.assertEqual(self.solved(None)[0], 1)
        self.rebase.conflict_solved.assert_not_called()

    def test_call_abandons_the_rebase_and_asks(self):
        code, said = solved.give_up(self.config, API, 230, self.record["session"], "which side wins?", T0)
        self.assertEqual(code, 0)
        self.rebase.conflict_drop.assert_called_once_with(self.config, "api", 230)
        self.assertEqual(record.of(self.state, "api", 230)["why"], "which side wins?")
        self.assertEqual(branchhold.holder(self.state, "api", 230, T0), "")
        self.assertIn("which side wins?", api.call(self.config, "api", 230)[0]["text"])


class Tidy(Case):
    def test_a_done_session_is_closed_a_minute_after_and_a_closed_pr_forgotten(self):
        self.run_start()
        record.change(self.state, "api", 230, {"state": "solved", "at": "2026-10-28T09:00:00Z"})
        with mock.patch.object(api.tmux, "kill") as kill:
            api.tidy(self.config, "api", [230], T0 + timedelta(seconds=30))
            kill.assert_not_called()
            api.tidy(self.config, "api", [230], T0 + timedelta(minutes=2))
            kill.assert_called_once_with("conflict-API-12-api-230")
            api.tidy(self.config, "api", [230], T0 + timedelta(minutes=3))
            kill.assert_called_once()                    # once
            self.assertEqual(record.of(self.state, "api", 230)["state"], "solved", "the record stays")
            api.tidy(self.config, "api", [], T0 + timedelta(minutes=4))
        self.assertEqual(record.of(self.state, "api", 230), {})
        self.rebase.conflict_drop.assert_called()


if __name__ == "__main__":
    unittest.main()
