"""A story's session is woken by code only when a change in My PRs is its own job (bin/storywake.py): a PR of the story
merged or closed, a criterion missed or partly met, a PR stuck with nobody able to act; one line each, once. Temporary
folders; the story of a PR, the sessions, the tellings and GitHub are given."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import files  # noqa: E402
import storystatus  # noqa: E402
import storywake  # noqa: E402
from tickets import starts, work  # noqa: E402

SESSION = "story-session"
BUILD = {"name": "build", "required": True}


def card(number, state="green", failing=()):
    return {"number": number, "head": f"h{number}", "branch": f"b{number}", "base": "main",
            "ci": {"state": state, "failing": list(failing)}}


class Wake(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"),
                       "repos": [{"name": "api", "host": "h", "repo": "o/api"}]}
        os.makedirs(self.config["state_dir"])
        files.write_json(starts.path(self.config["state_dir"]),
                         {"ABC-1": {"key": "ABC-11", "state": "started", "session": SESSION, "name": "story"}})
        self.file = os.path.join(work.folder(self.config["state_dir"], "ABC-11"), storywake.FILE)
        self.started = []
        self.tellings, self.review, self.current, self.devstart = {}, {}, None, {}
        for target, name, value in (
                (storystatus, "story_of", lambda config, repo, pr: "ABC-1"),
                (storywake.devtell, "of", lambda config, repo, number: self.tellings),
                (storywake.selfreview, "read", lambda config, repo, number: self.review),
                (storywake.ticketsession, "current", lambda config, repo, number: self.current),
                (storywake.devstart, "of_ticket", lambda config, repo, number, review: self.devstart),
                (storywake.rebase, "results", lambda host, config, repo: {})):
            patch = mock.patch.object(target, name, value)
            patch.start()
            self.addCleanup(patch.stop)

    def check(self, mine):
        storywake.due(self.config, {"api": {"mine": mine}}, start=lambda *args: self.started.append(args))

    def lines(self):
        """The lines of the last start, [] when none."""
        return json.loads(self.started[-1][1])["lines"] if self.started else []

    def test_a_merge_sends_one_line_once(self):
        self.check([card(112), card(113)])
        self.assertEqual(self.started, [], "the first check only notes what is open")
        self.check([card(112)])
        self.assertEqual([(story, json.loads(payload)["gone"]) for story, payload in self.started],
                         [("ABC-1", [["api", 113]])])
        self.check([card(112)])
        self.assertEqual(len(self.started), 1, "and not again")
        sent = []
        read = lambda host, *args, **kw: {"state": "MERGED", "headRefName": "b113", "title": "t"}  # noqa: E731
        storywake.run(self.config, "ABC-1", self.started[0][1],
                      send=lambda config, record, text, once="": sent.append((text, once)) or ("sent", ""), read=read)
        self.assertIn("api #113 merged: start the next subtask if it waits on it.", sent[0][0])
        self.assertIn(sent[0][1], sent[0][0], "carrying the mark the send waits for")

    def test_a_pr_closed_without_a_merge_says_so(self):
        sent = []
        read = lambda host, *args, **kw: {"state": "CLOSED", "headRefName": "b113", "title": "t"}  # noqa: E731
        storywake.run(self.config, "ABC-1", json.dumps({"lines": [], "gone": [["api", 113]]}),
                      send=lambda config, record, text, once="": sent.append(text) or ("sent", ""), read=read)
        self.assertIn("api #113 was closed without a merge: check whether the story still needs it.", sent[0])

    def test_a_stuck_pr_sends_one_line_once(self):
        self.check([card(112, "red", [BUILD])])
        self.assertEqual(self.lines(), ["api #112 is stuck and nobody can act on it: the required check build fails "
                                        "and no session is on it. Tell your user in one line."])
        self.check([card(112, "red", [BUILD])])
        self.assertEqual(len(self.started), 1, "the same head says it once")

    def test_a_check_that_fails_on_a_new_head_is_a_new_state(self):
        self.check([card(112, "red", [BUILD])])
        self.check([dict(card(112, "red", [BUILD]), head="other")])
        self.assertEqual(len(self.started), 2)

    def test_a_message_that_did_not_go_to_another_session_is_stuck(self):
        self.tellings = {"told": {"status": "failed", "session": "someone", "at": "t1"}}
        self.check([card(112)])
        self.assertIn("a message to its session did not go", self.lines()[0])

    def test_a_new_finding_and_a_check_not_required_send_nothing(self):
        self.review = {"findings": [{"id": "f1", "mark": ""}]}
        self.check([card(112, "amber", [{"name": "lint", "required": False}])])
        self.check([card(112, "amber", [{"name": "lint", "required": False}])])
        self.assertEqual(self.started, [])

    def test_a_criterion_missed_sends_one_line(self):
        self.review = {"acs": [{"ac": "2", "verdict": "missed"}, {"ac": "3", "verdict": "partly"},
                               {"ac": "1", "verdict": "met"}]}
        self.check([card(112)])
        self.assertEqual(self.lines(), ["api #112: the review found AC 2 missed: update your plan.",
                                        "api #112: the review found AC 3 partly met: update your plan."])
        self.check([card(112)])
        self.assertEqual(len(self.started), 1)

    def test_a_state_that_stays_is_kept_once_in_the_file(self):
        self.review = {"acs": [{"ac": "2", "verdict": "missed"}]}
        for _ in range(3):
            self.check([card(112, "red", [BUILD])])
        told = files.read_json(self.file)["told"]["api#112"]
        self.assertEqual(sorted(told), sorted(set(told)))

    def test_a_criterion_that_is_met_again_and_fails_again_is_told_again(self):
        self.review = {"acs": [{"ac": "2", "verdict": "missed"}]}
        self.check([card(112)])
        self.review = {"acs": [{"ac": "2", "verdict": "met"}]}
        self.check([card(112)])
        self.review = {"acs": [{"ac": "2", "verdict": "missed"}]}
        self.check([card(112)])
        self.assertEqual(len(self.started), 2)

    def test_a_rebase_skip_that_is_the_authors_is_stuck(self):
        result = {"state": "skipped", "head": "h112", "why": "conflicts", "text": "conflicts with main"}
        with mock.patch.object(storywake.rebase, "results", lambda host, config, repo: {112: result}), \
                mock.patch.object(storywake.rebase, "session_line", lambda found, again: "not rebased: x, yours to do"):
            self.check([card(112)])
        self.assertIn("not rebased: x, yours to do. Tell your user", self.lines()[0])

    def test_a_pr_whose_fix_session_is_gone_is_stuck_unless_it_finished(self):
        self.devstart = {"fix": True, "state": "ended", "at": "t1", "done": {"why": "merged"}}
        self.check([card(112)])
        self.assertEqual(self.started, [])
        self.devstart = {"fix": True, "state": "ended", "at": "t1"}
        with mock.patch.object(storywake.devend, "left", lambda config, prs: True):
            self.check([card(112)])
        self.assertIn("its fix session is gone", self.lines()[0])

    def test_a_pr_whose_fix_session_is_gone_with_nothing_open_is_not_stuck(self):
        self.devstart = {"fix": True, "state": "ended", "at": "t1"}
        with mock.patch.object(storywake.devend, "left", lambda config, prs: False):
            self.check([card(112)])
        self.assertEqual(self.started, [])

    def test_a_pr_of_a_repo_no_longer_watched_is_still_told_as_gone(self):
        sent = []
        storywake.run(self.config, "ABC-1", json.dumps({"lines": ["x"], "gone": [["web", 5]]}),
                      send=lambda config, record, text, once="": sent.append(text) or ("sent", ""))
        self.assertIn("web #5 merged or closed", sent[0])

    def test_a_session_that_said_not_mine_or_was_stopped_gets_nothing(self):
        for tellings in ({"stopped": SESSION}, {"refused": {SESSION: {"why": "not mine"}}}):
            self.tellings = tellings
            self.check([card(112, "red", [BUILD])])
        self.assertEqual(self.started, [])

    def test_a_pr_told_through_its_own_thread_is_no_wake(self):
        self.current = {"session": SESSION}
        self.check([card(112, "red", [BUILD])])
        self.assertEqual(self.started, [])


if __name__ == "__main__":
    unittest.main()
