"""The conflict pass, a kind of short pass (bin/shortpasses/) built with the host and the top's Top it is given
(conflictpass.py): its decision as an event goes to that Top, its commands and its check before a start read the
record through that host; its words, prompt and allowed list are what the frame reads of a kind. On the test kit with
a Top of the test's own: no install, no gh, no Claude. Seconds. The whole pass, with the fake claude:
tests/test_conflicts.py."""
import contextlib
import copy
import io
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import github  # noqa: E402
from kit import Kit  # noqa: E402
from rebase import api, conflictrecord, conflicts  # noqa: E402
from settings import api as settings  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
OUTSIDE = "notify only (outside 08:00–19:00)"
CONFLICT = {"head": "h1", "files": ["a.py"]}


class Top:
    """The top as the short passes take it (bin/shortpasses/top.py): what it was asked, in `calls`."""

    def __init__(self, decision=(True, "auto")):
        self.decision, self.calls = decision, []

    def review_decision(self, config, repo, lines, author):
        self.calls.append(("decision", repo["name"], lines, author))
        return self.decision

    def waits_for_hours(self, decision):
        return decision == OUTSIDE

    def count_auto(self, config):
        self.calls.append(("counted",))

    def put_in_line(self, config, settings, repo, number, lines, why, private, short_pass):
        self.calls.append(("in line", number))

    def own(self, config, repo_name, number):
        return os.path.join(config["state_dir"], f"{repo_name}-{number}")

    def begun(self, config, session):
        self.calls.append(("begun", session))

    def ended(self, config, session):
        self.calls.append(("ended", session))


class Kind(unittest.TestCase):
    """The pass on api, with the settings' defaults: Suggest how to resolve conflicts on."""

    def setUp(self):
        defaults = {key: value for key, value in copy.deepcopy(settings.DEFAULTS).items() if key != "state_dir"}
        self.kit = Kit(config=dict(defaults, repos=[API])).plug(api)
        self.addCleanup(self.kit.close)
        self.top, self.config, self.queued = Top(), self.kit.config(), []
        self.kind = api.conflict_pass(self.kit, self.top)

    def decider(self):
        """What the kind's look hands the conflict check (conflicts.py: pass_), checked to come with its host."""
        seen = {}

        def look(host, config, repo, prs, background_on, pass_, posts, forget, log):
            seen.update(host=host, pass_=pass_)
            return ["api PR 230: conflicts with main: a.py: conflict pass"]

        with mock.patch.object(conflicts, "look", side_effect=look):
            said = self.kind.look(self.config, API, [], True, queue=lambda *args: self.queued.append(args))
        self.assertEqual((said, seen["host"]), (["api PR 230: conflicts with main: a.py: conflict pass"], self.kit))
        return seen["pass_"]

    def test_it_is_a_kind_the_frame_can_run(self):
        """What bin/shortpasses/ reads of a kind's module (shortpass.py): its words, its look and its commands."""
        for name in ("NOUN", "GONE", "AGAIN", "SETTING", "SOURCE", "FAILED", "READS"):
            self.assertIsInstance(getattr(self.kind, name), str, name)
        for name in ("look", "still_due", "prompt", "allowed_tools", "command"):
            self.assertTrue(callable(getattr(self.kind, name)), name)
        self.assertEqual((self.kind.NOUN, self.kind.SETTING, self.kind.READS),
                         ("conflict pass", "suggest_conflicts", "prs"))
        self.assertTrue(callable(getattr(self.kind, "denied_tools")), "git's options that run a command stay refused")

    def test_a_conflict_is_decided_by_the_top_it_was_given_and_goes_in_line(self):
        decided, pr = self.decider(), {"number": 230, "lines": 2, "author": "mia", "mine": False}
        self.assertTrue(decided.wanted(pr))
        self.assertEqual(decided.decide(pr, CONFLICT), "conflict pass")
        self.assertEqual(self.top.calls, [("decision", "api", 2, "mia"), ("counted",)])
        self.assertEqual(self.queued, [(API, 230, 2, "auto", CONFLICT, False)])

    def test_outside_the_working_hours_it_waits_for_their_start(self):
        self.top.decision = (False, OUTSIDE)
        decided, pr = self.decider(), {"number": 230, "lines": 2, "author": "mia", "mine": False}
        self.assertEqual(decided.decide(pr, CONFLICT), f"conflict pass {OUTSIDE}")
        self.assertEqual(self.queued, [(API, 230, 2, "hours", CONFLICT, False)], "nothing counted")

    def test_your_own_pr_gets_no_suggestion_pass(self):
        """Its conflict is the conflict session's (bin/conflictsession/): the trial merge still notes it, free."""
        self.config["suggest_conflicts"] = False
        decided, pr = self.decider(), {"number": 230, "lines": 2, "author": "lena", "mine": True}
        self.assertTrue(decided.wanted(pr), "the check still looks: the card names the files")
        self.assertIsNone(decided.decide(pr, CONFLICT))
        self.assertEqual((self.top.calls, self.queued), ([], []))

    def test_a_not_reviewed_pr_of_another_gets_nothing_and_the_top_is_not_asked(self):
        self.config["review_level"] = "none"
        decided, pr = self.decider(), {"number": 230, "lines": 2, "author": "mia", "mine": False}
        self.assertFalse(decided.wanted(pr))
        self.assertIsNone(decided.decide(pr, CONFLICT))
        self.assertEqual((self.top.calls, self.queued), ([], []))

    def test_one_gone_takes_its_pass_off_the_line(self):
        self.decider().drop({"number": 230, "mine": True})
        self.assertEqual(self.queued, [(API, 230, None, None, True, True)])

    def test_conflict_start_reads_the_record_through_the_host_given(self):
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            said = self.kind.command(self.config, "conflict-start", ["api", "230", "s1"], API, 230, "s1",
                                     os.path.join(self.kit.folder, "own"))
        self.assertEqual(said, (3, ""), "nothing conflicts in its record now")
        self.assertIn("stop with conflict-end --none", printed.getvalue())

    def test_conflict_end_on_your_own_pr_keeps_it_for_the_card_and_nothing_goes_to_github(self):
        conflictrecord.update(self.kit, self.config, "api", 230, files=["a.py"], head="h1", main="m1", author="lena")
        own = os.path.join(self.kit.folder, "own")
        os.makedirs(own)
        with open(os.path.join(own, "conflicts.md"), "w") as out:
            out.write("## a.py\nPR: x\nmain: y\nSuggested resolution:\n```\nboth\n```")
        with mock.patch.object(github, "login_problem", return_value=None):
            said = self.kind.command(self.config, "conflict-end", ["api", "230", "s1"], API, 230, "s1", own)
        self.assertEqual(said, (0, "suggestions kept on the My PRs card, the whole file; nothing went to GitHub"))
        self.assertEqual(self.kit.github.calls, [])

    def test_a_pass_in_line_is_still_due_only_while_its_conflict_and_its_switch_hold(self):
        conflictrecord.update(self.kit, self.config, "api", 230, files=["a.py"], head="h1", main="m1", author="mia")
        entry = {"pr": 230, "conflict": CONFLICT}
        self.assertEqual(self.kind.still_due(self.config, API, entry), "")
        self.assertIsNone(self.kind.still_due(self.config, API, dict(entry, conflict=dict(CONFLICT, head="h0"))),
                          "the PR moved on")
        self.assertIsNone(self.kind.still_due(self.config, API, dict(entry, conflict=dict(CONFLICT, files=["b.py"]))),
                          "another conflict replaced it")
        self.assertIsNone(self.kind.still_due(self.config, API, dict(entry, private=True)),
                          "one queued for your own PR before the update")
        self.config["suggest_conflicts"] = False
        self.assertIsNone(self.kind.still_due(self.config, API, entry), "its switch is off now")

    def test_the_prompt_names_the_pr_s_page_and_the_file_in_its_own_folder(self):
        text = self.kind.prompt(self.config, API, 230, "s1", "review-api-230", "/own", False, 10, 5, "/bin")
        self.assertIn("PR 230 of acme/api (https://github.com/acme/api/pull/230)", text)
        self.assertIn("Write /own/conflicts.md with the Write tool", text)


if __name__ == "__main__":
    unittest.main()
