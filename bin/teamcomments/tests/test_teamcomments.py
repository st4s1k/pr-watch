"""The teammates' comments feature alone, on the test kit: the read after each check (only a PR whose updated time
moved; an open thread by another login kept with its place and text, one by you or resolved left out, your reply last
"answered"; who asks for changes), the card's part with your marks, the status menu's address, and what your session
is told (each comment once). Seconds: no install, no dashboard, no Chrome."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from teamcomments import api  # noqa: E402

NOW = "2026-10-07T16:00:00Z"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
READ = ("api", "graphql")


def said(number, by, text):
    return {"databaseId": number, "url": f"https://github.com/acme/api/pull/12#discussion_r{number}",
            "createdAt": "2026-10-07T14:05:00Z", "body": text, "author": {"login": by}}


def thread(id_, *comments, resolved=False, outdated=False, path="src/db.py", line=42):
    return {"id": id_, "isResolved": resolved, "isOutdated": outdated, "path": path, "line": line,
            "originalLine": line, "comments": {"nodes": list(comments)}}


def pr(*threads, reviews=()):
    return {"data": {"repository": {"pullRequest": {
        "reviews": {"nodes": [{"state": state, "author": {"login": by}} for by, state in reviews]},
        "reviewThreads": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": list(threads)}}}}}


class TeamComments(unittest.TestCase):

    def kit(self, answer):
        kit = Kit(at=NOW, config={"repos": REPOS, "me": "me"}, answers={READ: answer}).plug(api)
        self.addCleanup(kit.close)
        return kit

    def cards(self, kit, updated="2026-10-07T15:00:00Z", error=None, mine=12):
        """The cards the check read: one PR of yours, #12, with its updated time."""
        with open(os.path.join(kit.state_dir, "dashboard-cards.json"), "w") as out:
            json.dump({"repos": {"api": {"name": "api", "error": error, "stale": False,
                                         "mine": [{"number": mine, "updatedAt": updated}] if mine else []}}}, out)

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())

    def reads(self, kit):
        return [words for _, words, _ in kit.github.calls if words[:2] == READ]

    def card(self, kit):
        return api.card(kit.state_dir, "api", 12)

    def test_an_open_thread_by_another_login_shows_from_it_with_its_place_and_text(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "Wrap it in a transaction."))))
        self.cards(kit)
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["by"], shown["path"], shown["line"], shown["answered"], shown["mark"]),
                         ("lena", "src/db.py", 42, False, None))
        self.assertEqual([(c["by"], c["text"], c["url"]) for c in shown["comments"]],
                         [("lena", "Wrap it in a transaction.", "https://github.com/acme/api/pull/12#discussion_r1")])
        self.assertIn("number=12", self.reads(kit)[0])

    def test_one_you_opened_or_one_resolved_does_not_show(self):
        kit = self.kit(pr(thread("T1", said(1, "me", "Note to self")),
                          thread("T2", said(2, "lena", "x"), resolved=True),
                          thread("T3", said(3, "Lena", "Rename it."), outdated=True)))
        self.cards(kit)
        self.check(kit)
        self.assertEqual([(t["id"], t["outdated"]) for t in self.card(kit)["threads"]], [("T3", True)])

    def test_a_thread_resolved_on_github_leaves_the_card_once_the_pr_moved(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), resolved=True))
        self.cards(kit, updated="2026-10-07T15:30:00Z")
        self.check(kit)
        self.assertIsNone(self.card(kit))

    def test_your_reply_last_is_answered_and_waits_for_them(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "Why?"), said(2, "me", "Because of the retry."))))
        self.cards(kit)
        self.check(kit)
        self.assertTrue(self.card(kit)["threads"][0]["answered"])
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "an answered thread is told nothing")

    def test_a_thread_resolved_without_the_pr_moving_leaves_within_10_min(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), resolved=True))
        kit.clock.move(minutes=9)
        self.check(kit)
        self.assertIsNotNone(self.card(kit), "GitHub's updated time does not count a resolve")
        kit.clock.move(minutes=1)
        self.check(kit)
        self.assertIsNone(self.card(kit))
        kit.clock.move(minutes=30)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 2, "nothing open: quiet again")

    def test_a_quiet_pr_is_not_read_again(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 1, "its updated time did not move")
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 2)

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


if __name__ == "__main__":
    unittest.main()
