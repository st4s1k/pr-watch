"""A story's dev session that Auto-fix started gets a worktree of every PR it is told about, not only of the one it
started for (bin/devcheckouts.py): the message names the folder first, its guard is given the folder and the branch,
and both go with the PR's card. Bug (2026-10-09): the session Auto-fix started for a story's first PR, told the
findings of three more PRs of the story once the first merged, had a checkout of the first one's branch only and kept
reading that PR. The setup of tests/test_devstart.py: temporary folders, a fake session list, fake hands for git and
tmux, the clock given; Jira is never asked."""
import json
import os
import sys
import unittest
from datetime import timedelta
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_devstart as devstart_tests  # noqa: E402  (the module, not its classes: their tests run there only)
from core import checkround, clock  # noqa: E402
from guard import api as guard  # noqa: E402
import devcheckouts  # noqa: E402
import devhands  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
import threadcarry  # noqa: E402
import threadsender  # noqa: E402

T0, FakeHands, session = devstart_tests.T0, devstart_tests.FakeHands, devstart_tests.session
DB = "feature/ABC-122-db"                              # #200's branch, another subtask of the story ABC-120


class Hands(FakeHands):
    """FakeHands that make the worktree's folder and say which worktrees they made or moved on."""

    def __init__(self, **given):
        super().__init__(**given)
        self.made = []

    def worktree(self, config, repo, number, branch):
        where = super().worktree(config, repo, number, branch)
        os.makedirs(where, exist_ok=True)
        self.made.append((repo["name"], int(number), branch))
        return where


class DevCheckouts(devstart_tests.Setup):

    def setUp(self):
        super().setUp()
        story = os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-120")
        open(os.path.join(story, "ABC-122.xml"), "w").close()
        self.save(200, DB)
        self.other, self.sent = devhands.worktree_path(self.config, "api", 200), []
        self.due()
        self.hands = Hands(alive=self.alive)
        devstart.run(self.config, "api", 199, T0, self.hands)
        self.hands.made.clear()                                      # its own, at its start
        self.sid = self.hands.launched[0]["session"]
        self.found = [session("ABC-120 · Auto-fix", self.where, sid=self.sid)]

    def look(self, folder):
        return {self.other: ("api", DB)}.get(folder) or super().look(folder)

    def tell_about(self, number, hands=None):
        """A run of the PR's threads; what went, [(the session, the text)]."""
        send = lambda config, target, text: self.sent.append((target["session"], text)) or ("sent", "")  # noqa: E731
        with mock.patch.object(devhands, "Hands", return_value=hands or self.hands):
            threadcarry.run(self.config, "api", number, T0 + timedelta(minutes=1), send=send, found=self.found,
                            look=self.look, review=False)
        return self.sent

    def grants(self):
        try:
            with open(devhands.grants_path(self.config, self.sid)) as source:
                return json.load(source)
        except OSError:
            return None

    def test_told_about_another_pr_of_its_story_it_gets_that_prs_worktree_and_the_message_names_it_first(self):
        sent = self.tell_about(200)
        self.assertEqual([who for who, _ in sent], [self.sid], "the story's dev session is told")
        self.assertEqual(self.hands.made, [("api", 200, DB)], "a worktree of #200's branch, made before the message")
        first = sent[0][1].split("\n\n")[0]
        self.assertEqual(first, f"Work on api #200 only in {self.other}, a worktree of its branch {DB} made for you.")
        self.assertIn("pr-watch, api #200", sent[0][1], "the message as before, after it")
        self.assertEqual(self.grants(), {"api#200": {"folder": self.other, "branch": DB}})

    def test_a_claim_gives_the_claiming_session_the_prs_worktree_at_once(self):
        """2026-10-27: a session that claimed #121 was refused `git fetch` in the PR's worktree by its guard."""
        ticket = {"key": "ABC-130", "repo": "api", "state": "started", "session": "tk1", "where": "/w/api-ABC-130"}
        with mock.patch.object(devcheckouts.tickets, "started", return_value={"ABC-13": ticket}):
            for target in ({"session": "tk1", "name": "ABC-130 build"}, self.found[0]):
                grants = devhands.grants_path(self.config, target["session"])
                self.assertFalse(os.path.exists(grants))
                devcheckouts.grant(self.config, "api", 200, target, T0, self.hands)
                with open(grants) as source:
                    self.assertEqual(json.load(source), {"api#200": {"folder": self.other, "branch": DB}})
        devcheckouts.grant(self.config, "api", 200, {"session": "mine"}, T0, self.hands)      # a session of yours
        self.assertFalse(os.path.exists(devhands.grants_path(self.config, "mine")))

    def test_its_message_has_no_line_on_why_the_pr_is_its_own_after_the_one_naming_its_folder(self):
        sent = self.tell_about(200)
        head = sent[0][1].split("\n\n")[1]
        self.assertTrue(head.startswith(f"pr-watch, api #200 ({DB}): "), head)
        self.assertNotIn("\n", head, "PR Watch's own session: its first line names its folder, nothing more")

    def test_its_guard_lets_it_write_and_push_there_once_given(self):
        limits = self.hands.launched[0]["limits"]
        self.assertEqual(limits["more"], devhands.grants_path(self.config, self.sid), "its guard reads what it gets")
        self.assertNotIn(self.other, guard.grown(limits)["folders"], "before: not its folder")
        push = {"tool_name": "Bash", "cwd": self.other,
                "tool_input": {"command": f"git push --force-with-lease={DB}:{'1' * 40} origin HEAD:{DB}"}}
        self.assertTrue(guard.check(push, guard.grown(limits)), "nor its branch")
        self.tell_about(200)
        grown = guard.grown(limits)
        self.assertIn(self.other, grown["folders"], "given: it writes there")
        self.assertEqual(guard.check(push, grown), "", "and pushes to #200's branch")
        rules, dev = self.hands.launched[0]["rules"], os.path.dirname(self.where)
        self.assertEqual(rules[rules.index("--add-dir") + 1], dev, "PR Watch's dev worktrees are folders of its own")
        self.assertIn(f"Edit(/{dev}/**)", rules, "Claude Code takes its edits there without asking")

    def test_its_own_pr_names_the_folder_it_started_in_and_makes_nothing(self):
        self.save(199)                                              # a new review result for #199: f1, f2 again
        devtell.change(self.config, "api", 199, {"told": None})
        sent = self.tell_about(199, Hands(fail="worktree"))
        self.assertTrue(sent[0][1].startswith(f"Work on api #199 only in {self.where}, a worktree of its branch "
                                              f"{devstart_tests.RETRY} made for you."), sent[0][1])
        self.assertIsNone(self.grants(), "its launch gave it that folder")

    def test_a_worktree_is_made_or_moved_on_once_per_session_and_one_not_made_is_tried_again_at_the_next_check(self):
        def tell(at, hands, target=None):
            return devcheckouts.with_folder(self.config, "api", 200, target or self.found[0], "the message", at, hands)
        os.makedirs(os.path.join(self.other, ".git"))                # one an earlier session left, at an old head
        self.assertTrue(tell(T0, self.hands).startswith(f"Work on api #200 only in {self.other}"))
        self.assertEqual(self.hands.made, [("api", 200, DB)], "moved to origin's branch: a push since is in it")
        tell(T0, self.hands)
        self.assertEqual(len(self.hands.made), 1, "given: the next messages make nothing")
        devcheckouts.drop(self.config, ["api#200"])
        gone = f"the branch {DB} is gone from GitHub"
        self.assertEqual(tell(T0, Hands(fail="worktree", why=gone)),
                         f"pr-watch could not make a worktree of {DB} for you: {gone}. Change nothing of api #200 "
                         "from another PR's folder.\n\nthe message")
        self.assertIn(f"api #200: no worktree of it for ABC-120 · Auto-fix: {gone}", self.actions())
        later = Hands()
        self.assertTrue(tell(T0 + timedelta(minutes=5), later).startswith("pr-watch could not make"), "not yet")
        self.assertEqual(later.made, [], "not tried again at each message")
        checkround.begin(self.config["state_dir"], (T0 + timedelta(minutes=6)).strftime(clock.STAMP))
        self.assertTrue(tell(T0 + timedelta(minutes=6), later).startswith(f"Work on api #200 only in {self.other}"))
        self.assertEqual(later.made, [("api", 200, DB)], "tried again at the next check")

    def test_after_a_clear_its_new_id_in_its_window_is_still_pr_watchs_own(self):
        cleared = session("ABC-120 · Auto-fix", self.where, sid="id-after-clear", tmux=self.hands.launched[0]["window"])
        text = devcheckouts.with_folder(self.config, "api", 200, cleared, "the message", T0, self.hands)
        self.assertTrue(text.startswith(f"Work on api #200 only in {self.other}"), text)
        self.assertEqual(self.grants(), {"api#200": {"folder": self.other, "branch": DB}},
                         "given under the id its guard was launched with")

    def test_a_session_of_yours_is_told_as_before(self):
        self.found = [session("API-12", "/work/api")]
        never = mock.Mock(side_effect=AssertionError("a worktree for a session of yours"))
        self.assertEqual(devcheckouts.with_folder(self.config, "api", 200, self.found[0], "the message", T0, never),
                         "the message")
        self.assertIsNone(devcheckouts.own(self.config, self.found[0]))

    def test_stop_tellings_line_names_no_folder_and_makes_none(self):
        devtell.change(self.config, "api", 200, {"stopped": self.sid, "owed": "stop"})
        sent = self.tell_about(200)
        self.assertEqual(len(sent), 1)
        self.assertTrue(sent[0][1].startswith("pr-watch, api #200"), sent[0][1])
        self.assertIn("pr-watch stops telling you about this PR", sent[0][1])
        self.assertEqual((self.hands.made, self.grants()), ([], None), "nothing to work on: nothing given")

    def test_the_reviews_answer_going_back_to_it_names_the_folder_too(self):
        row = dict(self.found[0], messaging=True)
        answer = {"kind": "answer", "for": self.sid, "who": "review", "text": "Fixed?"}
        with mock.patch.object(devhands, "Hands", return_value=self.hands):
            threadsender.give(self.config, "api", 200, [(row, [answer])], lambda answers, row: "review: Fixed?", None,
                              send=lambda config, target, text: self.sent.append(text) or ("sent", ""))
        self.assertEqual([text.split("\n\n(message ")[0] for text in self.sent],
                         [f"Work on api #200 only in {self.other}, a worktree of its branch {DB} made for "
                          "you.\n\nreview: Fixed?"], "the door adds the message's mark")

    def test_its_first_prompt_and_its_skill_say_to_work_in_the_folder_a_message_names(self):
        self.assertIn("a message about another PR of it names a worktree made for that PR: work on it there",
                      self.hands.launched[0]["text"])
        with open(os.path.join(devstart_tests.REPO, "skills", devhands.SKILL, "SKILL.md")) as source:
            text = source.read()
        self.assertIn("in the folder the message names", text)
        self.assertNotIn("A message about another PR of the ticket: answer `$CTL not-mine", text,
                         "the story's dev session works on each PR of it")

    def test_a_merged_pr_takes_its_grant_and_worktree_and_an_ended_session_its_file(self):
        self.tell_about(200)
        self.assertTrue(os.path.isdir(self.other))
        threadcarry.forget(self.config, [{"name": "api", "mine": [{"number": 199}]}])   # #200 merged
        self.assertEqual(self.grants(), {}, "what was given for #200 goes")
        self.assertFalse(os.path.exists(self.other), "its worktree goes with its card")
        self.alive.clear()                                           # the session ends
        devstart.due(self.config, T0 + timedelta(hours=1), lambda: None)
        self.assertIsNone(self.grants(), "an ended session's file goes")


if __name__ == "__main__":
    unittest.main()
