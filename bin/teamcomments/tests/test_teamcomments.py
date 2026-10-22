"""The teammates' comments feature alone, on the test kit: the read after each check (every PR of yours, ten to a
query; a thread by another login kept with its place and text, one by you left out, one resolved shown resolved, your
reply last "answered"; who asks for changes), the card's part with your marks, the status menu's address, and what your session
is told (each comment once); Post in test_posts.py. Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from teamcomments import api  # noqa: E402
from teamcomments.tests.fixtures import PAGE, READ, Fixture, pr, prs, said, thread  # noqa: E402


class TeamComments(Fixture, unittest.TestCase):

    def test_an_open_thread_by_another_login_shows_from_it_with_its_place_and_text(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "Wrap it in a transaction."))))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["by"], shown["path"], shown["line"], shown["answered"], shown["mark"]),
                         ("lena", "src/db.py", 42, False, None))
        self.assertEqual([(c["by"], c["text"], c["url"]) for c in shown["comments"]],
                         [("lena", "Wrap it in a transaction.", "https://github.com/acme/api/pull/12#discussion_r1")])
        self.assertIn("pr12: pullRequest(number: 12)", self.reads(kit)[0][3])

    def test_a_thread_keeps_its_authors_github_name(self):
        """The card says who in words ("6 comments from Lena"): the GitHub name, None when they set none."""
        kit = self.kit(pr(thread("T1", said(1, "lena-park", "Rename it.", name="Lena Park")),
                          thread("T2", said(2, "ana", "Why?"))))
        self.cards(kit)
        self.check(kit)
        self.assertEqual([(t["by"], t["name"]) for t in self.card(kit)["threads"]],
                         [("lena-park", "Lena Park"), ("ana", None)])
        self.assertIn("... on User { name }", self.reads(kit)[0][3])

    def test_one_you_opened_does_not_show_and_one_resolved_shows_resolved(self):
        """Item: "a resolved thread shows as resolved": muted (answered), not counted, told to nobody."""
        kit = self.kit(pr(thread("T1", said(1, "me", "Note to self")),
                          thread("T2", said(2, "lena", "x"), resolved=True),
                          thread("T3", said(3, "Lena", "Rename it."), outdated=True)))
        self.cards(kit)
        self.check(kit)
        self.assertEqual([(t["id"], t["resolved"], t["answered"], t["outdated"]) for t in self.card(kit)["threads"]],
                         [("T2", True, True, False), ("T3", False, False, True)])
        self.assertEqual([one["id"] for one in api.take(kit.state_dir, "api", 12)], [3],
                         "a resolved one is told nothing")
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c3"], "nothing waits on a resolved one")

    def test_a_thread_resolved_on_github_shows_resolved_once_the_pr_moved(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), resolved=True))
        self.cards(kit, updated="2026-10-07T15:30:00Z")
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["resolved"], shown["answered"]), (True, True), "on the card as resolved, not counted")

    def test_your_reply_last_is_answered_and_waits_for_them(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "Why?"), said(2, "me", "Because of the retry."))))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["replied"], shown["resolved"]), (True, True, False))
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "an answered thread is told nothing")

    def test_a_thread_resolved_without_the_pr_moving_shows_resolved_at_the_next_check(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), resolved=True))
        kit.clock.move(minutes=1)
        self.check(kit)
        self.assertTrue(self.card(kit)["threads"][0]["resolved"], "GitHub's updated time does not count a resolve")

    def test_every_pr_of_yours_is_read_at_every_check(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 2, "its updated time did not move: read all the same")

    def test_a_pr_whose_cards_moved_this_round_has_its_comments_read_this_round(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "And this?")))
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertEqual([one["id"] for one in self.card(kit)["threads"]], ["T1", "T2"])
        self.assertEqual(api.found(kit.state_dir)["api#12"]["updatedAt"], "2026-10-07T15:10:00Z")

    def test_eleven_prs_of_yours_take_two_queries(self):
        kit = self.kit(prs(range(1, 12), thread("T1", said(1, "lena", "x"))))
        self.cards(kit, mine=range(1, 12))
        self.check(kit)
        queries = [words[words.index("-f") + 1] for words in self.reads(kit)]
        self.assertEqual([[number for number in range(1, 12) if f"pr{number}: pullRequest(number: {number})" in query]
                          for query in queries], [list(range(1, 11)), [11]])
        self.assertEqual(sorted(api.found(kit.state_dir)), sorted(f"api#{number}" for number in range(1, 12)))

    def test_a_pr_with_more_than_100_threads_reads_the_rest_on_its_own(self):
        first = pr(*(thread(f"T{n}", said(n, "lena", "x")) for n in range(1, 101)))
        first["data"]["repository"]["pr12"]["reviewThreads"]["pageInfo"] = {"hasNextPage": True, "endCursor": "c100"}
        kit = self.kit(first)
        kit.github.answers[PAGE] = pr(thread("T101", said(101, "sam", "And this?")))
        self.cards(kit)
        self.check(kit)
        self.assertEqual(len(self.card(kit)["threads"]), 101)
        [rest] = [words for words in self.reads(kit) if "after=c100" in words]
        self.assertNotIn("reviews(", rest[3], "the next page reads its threads only")

    def test_a_page_that_fails_keeps_that_pr_as_read_and_the_others_read(self):
        kit = self.kit(prs([11, 12], thread("T1", said(1, "lena", "x"))))
        self.cards(kit, mine=[11, 12])
        self.check(kit)
        answer = prs([11, 12], thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y")))
        answer["data"]["repository"]["pr12"] = dict(answer["data"]["repository"]["pr12"], reviewThreads={
            "pageInfo": {"hasNextPage": True, "endCursor": "c100"}, "nodes": []})
        kit.github.answers[READ] = answer
        kit.github.answers[PAGE] = RuntimeError("gh api: HTTP 502")
        self.cards(kit, mine=[11, 12], updated="2026-10-07T15:10:00Z")
        self.check(kit)
        found = api.found(kit.state_dir)
        self.assertEqual(([one["id"] for one in found["api#11"]["threads"]], found["api#12"]["updatedAt"]),
                         (["T1", "T2"], "2026-10-07T15:00:00Z"))

    def test_a_repo_the_check_did_not_read_keeps_its_prs_and_a_closed_pr_goes(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.cards(kit, updated="2026-10-07T15:10:00Z", error="HTTP 502")
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1)
        self.assertIsNotNone(self.card(kit))
        self.cards(kit, mine=None)
        self.check(kit)
        self.assertIsNone(self.card(kit))

    def test_a_change_request_names_the_reviewer_until_they_approve_or_dismiss(self):
        kit = self.kit(pr(reviews=[("sam", "CHANGES_REQUESTED"), ("lena", "CHANGES_REQUESTED"), ("lena", "COMMENTED"),
                                   ("me", "CHANGES_REQUESTED")]))
        self.cards(kit)
        self.check(kit)
        self.assertEqual(self.card(kit), {"threads": [], "changesRequested": ["lena", "sam"]},
                         "a comment after a change request keeps it")
        kit.github.answers[READ] = pr(reviews=[("sam", "CHANGES_REQUESTED"), ("sam", "APPROVED"),
                                               ("lena", "CHANGES_REQUESTED"), ("lena", "DISMISSED")])
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertIsNone(self.card(kit))

    def test_a_review_lock_or_the_old_guards_hold_is_no_change_request(self):
        kit = self.kit(pr(reviews=[("sam", "CHANGES_REQUESTED")]))
        node = kit.github.answers[READ]["data"]["repository"]["pullRequest"]["reviews"]["nodes"][0]
        node["body"] = "### \U0001F7E1 reviewing: step 4 of 6, Find"
        self.cards(kit)
        self.check(kit)
        self.assertIsNone(self.card(kit))
        node["body"] = "Checks have not run on abc1234 against main@def5678 yet. Rebase it."
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertIsNone(self.card(kit))

    def test_a_read_that_fails_keeps_the_last_and_is_one_record(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = RuntimeError("HTTP 500: something broke")
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertIsNotNone(self.card(kit))
        self.assertEqual([args[1] for kind, args, _ in kit.reported if kind == "report"], ["warning"])
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 3, "read again at the next check")

    def test_the_status_menu_marks_it_here_only_and_a_new_comment_is_told_once(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        handler = kit.routes()[("POST", api.MARK)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2", "mark": "done"}, kit.state_dir)[0], 200)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T9", "mark": "done"}, kit.state_dir)[0], 404)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1", "mark": "fixed"}, kit.state_dir)[0], 400)
        self.assertEqual([t["mark"] for t in self.card(kit)["threads"]], [None, "done"])
        self.assertEqual(api.take(kit.state_dir, "api", 12, lambda: False), [], "nobody to take it: it waits")
        self.assertEqual([c["text"] for c in api.take(kit.state_dir, "api", 12)], ["x"], "not one you marked")
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "once")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), said(3, "lena", "And the retry?")))
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertEqual([(c["text"], c["opens"]) for c in api.take(kit.state_dir, "api", 12)],
                         [("And the retry?", False)])
        self.assertEqual([words[:2] for _, words, _ in kit.github.calls if words[:2] != READ], [], "nothing on GitHub")

    # ---------- your session's word on a comment, the calls, Auto-push's view ----------

    def test_your_sessions_word_shows_under_the_comment_and_its_label_names_it(self):
        """Item: "A teammate's comment goes through the same flow as a finding": the session reports per comment
        (fixed and staged, your call with why, not changed with why), shown under the comment."""
        kit = self.kit(pr(thread("T1", said(812, "lena", "x"), said(813, "lena", "y")), thread("T2", said(9, "sam", "z"))))
        self.cards(kit)
        self.check(kit)
        record = api.found(kit.state_dir)["api#12"]
        self.assertEqual([api.label(one) for one in record["threads"]], ["c812", "c9"])
        self.assertEqual(api.named(record, "c813")["id"], "T1", "a reply told to the session names its thread too")
        self.assertIsNone(api.named(record, "c7"))
        self.said_by_session(kit, "T1", "fixed", "the save runs in the transaction now", reply="Done, see the diff.")
        [fixed, other] = self.card(kit)["threads"]
        self.assertEqual((fixed["said"]["state"], fixed["said"]["why"], fixed["said"]["reply"]),
                         ("fixed", "the save runs in the transaction now", "Done, see the diff."))
        self.assertFalse(fixed["answered"], "a draft not posted answers nothing")
        self.assertIsNone(other["said"])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c9"])
        later = dict(said(814, "lena", "Still outside it."), createdAt="2026-10-07T16:30:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(812, "lena", "x"), said(813, "lena", "y"), later),
                                      thread("T2", said(9, "sam", "z")))
        self.cards(kit, updated="2026-10-07T15:05:00Z")
        self.check(kit)
        self.assertIsNone(self.card(kit)["threads"][0]["said"], "the teammate answered after the word: it no longer holds")
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1")["waiting"], ["c812", "c9"], "it waits for a new word")
        kit.github.answers[READ] = pr(thread("T2", said(9, "sam", "z")))
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertEqual(api.words(kit.state_dir), {}, "a thread gone from GitHub loses its word")

    def test_your_call_is_a_call_and_auto_push_waits_for_every_open_comment(self):
        """"your call" is amber "needs your call" like a finding's (bin/needsyou.py takes calls()); Auto-push waits
        for comments too: one with no word waits for your session, a fix said after the review's read waits for it."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y")),
                          thread("T3", said(3, "kim", "w"))))
        self.cards(kit)
        self.check(kit)
        flow = lambda: api.flow(kit.state_dir, "api", 12, "h1", "2026-10-07T16:30:00Z")  # noqa: E731
        self.assertEqual(flow(), {"calls": [], "waiting": ["c1", "c2", "c3"], "fixed": [], "unread": []})
        self.said_by_session(kit, "T1", "your call", "it asks for a new table")
        self.said_by_session(kit, "T2", "fixed", at="2026-10-07T17:00:00Z")
        self.said_by_session(kit, "T3", "not changed")
        self.assertEqual(flow(), {"calls": ["c1"], "waiting": [], "fixed": ["c2"], "unread": ["c2"]})
        self.assertEqual([(one["id"], one["text"]) for one in api.calls(kit.state_dir, "api", 12)],
                         [("c1", "c1 from lena: it asks for a new table")])
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h2", "2026-10-07T17:30:00Z")["fixed"], [],
                         "a fix said on another head is not this push's")
        kit.routes()[("POST", api.MARK)]({"repo": "api", "pr": 12, "id": "T1", "mark": "left as is"}, kit.state_dir)
        self.assertEqual(api.calls(kit.state_dir, "api", 12), [], "your mark settles it")
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1", "2026-10-07T17:30:00Z"),
                         {"calls": [], "waiting": [], "fixed": ["c2"], "unread": []}, "read since: it may go")
        self.assertEqual(api.fixes(kit.state_dir, "api", 12), {"c2": "sam at src/db.py:42: because"})
        api.pushed(kit.state_dir, "api", 12, ["f1", "c2"], "4a1b2c3d")
        self.assertEqual(self.card(kit)["threads"][1]["said"]["pushed"], "4a1b2c3d")
        self.assertEqual(api.flow(kit.state_dir, "api", 12, "h1", "2026-10-07T17:30:00Z")["fixed"], [],
                         "pushed: the next push does not name it")


if __name__ == "__main__":
    unittest.main()
