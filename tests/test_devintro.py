"""PR Watch's first message to a session about a PR says why the PR is its own, and to fix it in a worktree when its
checkout is on another branch (bin/devintro.py, bin/devtell.py, bin/threadcarry.py). Bug (2026-10-12): a session of
the maintainer's on a story, its checkout on another subtask's branch, was told a PR of the story by its number and
branch alone, and said it was not its PR. The setup of tests/test_ticketsession.py: temporary folders, a fake session
list, a fake send and the clock given; Jira is never asked."""
import os
import sys
import unittest
from datetime import timedelta

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import test_ticketsession as ticket_tests  # noqa: E402  (the module, not its classes: their tests run there only)
import devintro  # noqa: E402
from devsession import devsession  # noqa: E402
import devtell  # noqa: E402
import tellcard  # noqa: E402
import ticketsession  # noqa: E402
from thread import api as thread  # noqa: E402

T0, RETRY, DB, session = ticket_tests.T0, ticket_tests.RETRY, ticket_tests.DB, ticket_tests.session
STORY = "#199 is ABC-121, part of ABC-120 (UPL-018), the story you are on in api: "
WORKTREE = f"Your checkout is on {DB}: fix this PR in a worktree of {RETRY} and leave your checkout as it is."


class FirstMessage(ticket_tests.Fixture, unittest.TestCase):

    def setUp(self):
        super().setUp()
        with open(os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-120", "WORK.md"), "w") as out:
            out.write("# ABC-120 — UPL-018: Retry the upload\n")   # the story's label
        self.texts = []

    def send(self, config, target, text):
        self.texts.append((target["name"], text))
        return super().send(config, target, text)

    def look(self, folder):
        return {"/work/api-typo": ("api", "fix/typo"), "/work/web": ("web", "main"),
                "/work/api-story": ("api", "feature/ABC-120-story"), "/work/api-x": ("api", "feature/ABC-125-x")
                }.get(folder) or super().look(folder)

    def lines(self, at=0):
        """The lines of the message sent `at`-th, the head line first."""
        return self.texts[at][1].split("\n")

    def test_a_session_given_the_pr_on_its_card_reads_the_story_and_where_to_fix_it(self):
        ok, _ = ticketsession.switch(self.config, "api", 199, "id-API-7", "API-7", found=self.found, now=T0)
        self.assertTrue(ok)
        self.run_once(199)
        self.assertEqual(self.texts[0][0], "API-7", "on #200's branch, given #199 on the card")
        lines = self.lines()
        self.assertTrue(lines[0].startswith(f"pr-watch, api #199 ({RETRY}): 1 open finding of the private review"))
        self.assertEqual(lines[1:4], [STORY + "you were given it on its card.", WORKTREE, ""],
                         "the PR's key, its story and label, how it got it, then where to fix it")

    def test_a_session_that_claimed_the_pr_reads_that_it_claimed_it(self):
        api_7 = next(one for one in self.found if one["name"] == "API-7")
        self.assertTrue(ticketsession.take(self.config, "api", 199, devsession.row(api_7), T0)[0])
        self.run_once(199)
        self.assertEqual(self.lines()[1:3], [STORY + "you claimed it.", WORKTREE])

    def test_a_session_picked_on_the_prs_branch_reads_the_pick_and_no_worktree_line(self):
        self.run_once(199)
        self.assertEqual(self.texts[0][0], "API-12", "on #199's branch: PR Watch's pick")
        self.assertEqual(self.lines()[1:3], [STORY + "PR Watch picked you as the first session on it.", ""],
                         "its checkout is on the PR's branch: nothing about a worktree")

    def test_only_the_first_message_to_a_session_says_it_also_when_it_carries_the_threads(self):
        self.save(199, RETRY, findings=[])                # nothing open: the review's answer is the first message
        thread.say(self.config["state_dir"], "api", 199, thread.REVIEW, thread.YOU, ["f1"], "Fixed, thanks.", T0)
        self.run_once(199)
        self.assertTrue(self.lines(0)[0].endswith("1 new message for you."))
        self.assertEqual(self.lines(0)[1], STORY + "PR Watch picked you as the first session on it.")
        thread.say(self.config["state_dir"], "api", 199, thread.REVIEW, thread.YOU, ["f1"], "One more.",
                   T0 + timedelta(minutes=1))
        self.run_once(199, T0 + timedelta(minutes=1))
        self.assertEqual(self.lines(1)[1], "", "told before: the next message has no such lines")
        self.assertTrue(ticketsession.switch(self.config, "api", 199, "id-API-7", "API-7", found=self.found, now=T0)[0])
        thread.say(self.config["state_dir"], "api", 199, thread.REVIEW, thread.YOU, ["f1"], "And another.",
                   T0 + timedelta(minutes=2))
        self.run_once(199, T0 + timedelta(minutes=2))
        self.assertEqual((self.texts[2][0], self.lines(2)[1:3]), ("API-7", [STORY + "you were given it on its card.",
                                                                          WORKTREE]),
                         "the ticket's session changed: the new one reads them")

    def test_a_send_after_a_first_message_that_did_not_reach_the_session_says_them_again(self):
        self.run_once(199)
        told = devtell.of(self.config, "api", 199)["told"]
        devtell.change(self.config, "api", 199, {"told": dict(told, status="not delivered")})   # as settle() says
        tellcard.owe(self.config, "api", 199, ["f1"])
        self.run_once(199, T0 + timedelta(minutes=3))
        self.assertIn("sent from its My PRs card, 1 finding", self.lines(1)[0])
        self.assertEqual(self.lines(1)[1], STORY + "PR Watch picked you as the first session on it.",
                         "the first message never reached it: the Send says why the PR is its own")

    def test_a_pr_of_the_story_itself_and_one_whose_story_is_not_known_yet(self):
        self.save(202, "feature/ABC-120-story")
        self.found = [session("story", "/work/api-story")]
        self.run_once(202)
        self.assertEqual(self.lines(0)[1], "#202 is ABC-120 (UPL-018), the story you are on in api: PR Watch picked "
                                           "you as the first session on it.")
        self.save(203, "feature/ABC-125-x", title="X")     # nothing filed, no Jira: its own key stands in
        self.found = [session("x", "/work/api-x")]
        self.run_once(203)
        self.assertEqual(self.lines(1)[1], "#203 is ABC-125 in api: PR Watch picked you as the first session on it.",
                         "not called a story while nobody knows its story")

    def test_a_checkout_on_no_branch_is_told_to_fix_the_pr_in_a_worktree(self):
        self.assertEqual(devintro.where("api", RETRY, {"repo": "api", "branch": ""}),
                         f"Your checkout is on no branch: fix this PR in a worktree of {RETRY} and leave your checkout "
                         "as it is.")
        self.assertEqual(devintro.where("api", RETRY, {"repo": "api"}), "", "a row with no branch read: no line")

    def test_a_pr_with_no_ticket_says_so_and_why_the_session_has_it(self):
        self.save(201, "fix/typo", title="Typo")
        self.found = [session("typo", "/work/api-typo")]
        self.run_once(201)
        self.assertEqual(self.lines()[1:3], ["#201 names no ticket, so it is a story of its own: PR Watch picked you "
                                             "as the first session on it.", ""])

    def test_a_session_in_another_repos_folder_is_told_to_fix_it_in_a_worktree_of_the_prs_repo(self):
        self.found = [session("UPL-018", "/work/web")]    # named for the story, in a clone of web
        self.run_once(199)
        self.assertEqual(self.lines()[1:3], [STORY + "PR Watch picked you as the first session on it.",
                                             f"Your folder is not a checkout of api: fix this PR in a worktree of "
                                             f"api's {RETRY} and leave your folder as it is."])


if __name__ == "__main__":
    unittest.main()
