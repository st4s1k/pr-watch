"""The teammates' comments feature alone, on the test kit: the read after each check (only a PR whose updated time
moved; a thread by another login kept with its place and text, one by you left out, one resolved shown resolved, your
reply last "answered"; who asks for changes), the card's part with your marks, the status menu's address, and what your session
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
from teamcomments import api, fresh, post, read  # noqa: E402

NOW = "2026-10-07T16:00:00Z"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
READ = ("api", "graphql")
FRESH = READ + ("-f", "query=" + fresh.QUERY)          # one thread read again just before a post
WRITE = READ + ("-f", "query=" + post.REPLY)           # a post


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


def on_github(kit, *threads):
    """GitHub's answer to the read of one thread just before a post (fresh.py), for each of these threads."""
    for one in threads:
        kit.github.answers[FRESH + ("-f", f"thread={one['id']}")] = {"data": {"node": one}}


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

    def writes(self, kit):
        """The posts sent to GitHub: the call's words."""
        return [words for _, words, _ in kit.github.calls if words[:4] == WRITE]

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

    def test_a_thread_resolved_without_the_pr_moving_shows_resolved_within_10_min(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), resolved=True))
        kit.clock.move(minutes=9)
        self.check(kit)
        self.assertFalse(self.card(kit)["threads"][0]["resolved"], "GitHub's updated time does not count a resolve")
        kit.clock.move(minutes=1)
        self.check(kit)
        self.assertTrue(self.card(kit)["threads"][0]["resolved"])
        kit.clock.move(minutes=30)
        self.check(kit)
        self.assertEqual(len(self.reads(kit)), 2, "only resolved threads: nothing open, quiet again")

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

    # ---------- your session's word on a comment, the calls, Auto-push's view, Post ----------

    def said_by_session(self, kit, thread_id, state, why="because", reply="", head="h1", at=NOW):
        """Your session's word on a thread, having seen every comment of it the check read."""
        seen = api.newest(next(one for one in api.found(kit.state_dir)["api#12"]["threads"] if one["id"] == thread_id))
        api.say(kit.state_dir, "api#12", thread_id, state, why, reply, at, head=head, seen=seen)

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

    def test_post_sends_exactly_the_draft_once_and_nothing_without_it(self):
        """Each reply the session drafted shows under its comment with Post: one click posts it on GitHub in your
        name; nothing is posted without it, and a second click posts nothing."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        draft = "Moved the save inside the transaction:\n\n```\nwith tx(): save()\n```"
        self.said_by_session(kit, "T1", "fixed", reply=draft)
        self.said_by_session(kit, "T2", "not changed")
        self.assertEqual(self.writes(kit), [], "nothing posted by the word alone")
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["ok"]), (200, True), answer)
        self.assertEqual(self.writes(kit), [WRITE + ("-f", "thread=T1", "-f", "body=" + draft)],
                         "exactly the draft, in its thread")
        self.assertEqual([words[:6] for _, words, _ in kit.github.calls if words[:4] in (FRESH, WRITE)],
                         [FRESH + ("-f", "thread=T1"), WRITE + ("-f", "thread=T1")], "read again, then posted")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409, "once")
        self.assertEqual(len(self.writes(kit)), 1)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir)[0], 409, "no draft: nothing")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T9"}, kit.state_dir)[0], 404)
        self.assertEqual(handler({"repo": "api", "pr": 12}, kit.state_dir)[0], 400)
        [posted, _] = self.card(kit)["threads"]
        self.assertTrue(posted["answered"], "posted: answered at once, not counted, before the next read")
        self.assertEqual(posted["said"]["posted"], NOW)
        lena = dict(said(5, "lena", "No, the retry is still outside."), createdAt="2026-10-07T16:10:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), lena), thread("T2", said(2, "sam", "y")))
        self.cards(kit, updated="2026-10-07T16:15:00Z")
        self.check(kit)
        self.assertFalse(self.card(kit)["threads"][0]["answered"], "lena answered your post: open again")

    def test_a_post_that_may_have_landed_is_never_posted_twice_and_the_next_read_settles_it(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        self.said_by_session(kit, "T1", "not changed", reply="It stays: the retry wraps it.")
        kit.github.answers[WRITE] = RuntimeError("gh api: timed out after 30 s")
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"].split(".")[0]), (504, "Maybe posted: gh api: timed out after 30 s"))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409, "not posted again")
        del kit.github.answers[WRITE]
        kit.clock.move(minutes=5)
        self.cards(kit, updated="2026-10-07T16:04:00Z")
        self.check(kit)                                   # the next read: no reply of yours there, it did not land
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], "posted" in shown["said"]), (False, False), "open, and Post is back")
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 200)
        mine = dict(said(6, "me", "It stays: the retry wraps it."), createdAt="2026-10-07T16:06:00Z")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), mine))
        self.cards(kit, updated="2026-10-07T16:07:00Z")
        kit.clock.move(minutes=5)
        self.check(kit)
        self.assertTrue(self.card(kit)["threads"][0]["answered"], "there: answered, as GitHub says")

    def test_comments_told_in_the_older_words_are_told_once_more(self):
        """Before this item your session never heard the command that says what it did with a comment, and Auto-push
        waits for that word: an open comment told in the older words is told again, once."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        os.makedirs(os.path.join(kit.state_dir, api.FOLDER), exist_ok=True)
        with open(os.path.join(kit.state_dir, api.FOLDER, "told.json"), "w") as out:
            json.dump({"api#12": {"ids": [1]}}, out)        # as an older version wrote it
        [again] = api.take(kit.state_dir, "api", 12)
        self.assertEqual((again["id"], again["label"]), (1, "c1"))
        self.assertEqual(api.take(kit.state_dir, "api", 12), [], "once")

    def test_a_reply_of_yours_on_github_takes_the_draft_and_post_away(self):
        """Item: "a reply of yours in the thread marks the comment answered (its draft and Post go)": your session
        replied on GitHub its own way; the draft it gave pr-watch is not posted on top of it."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.assertFalse(self.card(kit)["threads"][0]["replied"], "no reply of yours yet: the draft keeps Post")
        kit.github.answers[READ] = pr(thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it, see 4a1b2c3.")))
        self.cards(kit, updated="2026-10-07T15:10:00Z")
        self.check(kit)
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["replied"], shown["answered"]), (True, True))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [])
        self.assertEqual([words for _, words, _ in kit.github.calls if words[:4] == FRESH], [], "the read says it")

    def test_a_resolved_thread_gets_no_post_and_pr_watch_never_resolves_one(self):
        """Item: "PR Watch itself still never resolves a thread": no resolve call anywhere in the feature, and
        nothing is posted to a thread resolved on GitHub."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"), resolved=True), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T2", said(2, "sam", "y")))
        self.said_by_session(kit, "T1", "not changed", reply="It stays.")
        self.said_by_session(kit, "T2", "not changed", reply="It stays too.")
        handler = kit.routes()[("POST", api.POST)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c1: it is resolved on GitHub"}))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir)[0], 200)
        resolves = [words for _, words, _ in kit.github.calls if any("resolveReviewThread" in one for one in words)]
        self.assertEqual(resolves, [], "pr-watch sends no resolve call")
        folder = os.path.join(REPO, "bin", "teamcomments")
        for name in sorted(os.listdir(folder)):
            if name.endswith(".py"):
                with open(os.path.join(folder, name)) as source:
                    self.assertNotIn("resolveReviewThread", source.read(), name)

    def test_a_post_github_refuses_can_be_posted_again(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        on_github(kit, thread("T1", said(1, "lena", "x")))
        self.said_by_session(kit, "T1", "your call", reply="Needs a decision from the team.")
        kit.github.answers[WRITE] = RuntimeError("HTTP 403: no right")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (502, "Not posted: HTTP 403: no right"))
        self.assertNotIn("posted", self.card(kit)["threads"][0]["said"], "the draft is there to post again")

    def test_a_reply_of_yours_since_the_last_read_is_not_posted_twice(self):
        """Item: post-replies trusted the last read, not GitHub: your session replied on GitHub after the check's
        read. Post reads the thread again first: nothing is posted, it says so, and the card shows it answered."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.assertFalse(self.card(kit)["threads"][0]["answered"], "the last read has no reply of yours")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it, see 4a1b2c3.")))
        handler = kit.routes()[("POST", api.POST)]
        status, answer = handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [], "not posted twice")
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["replied"], shown["answered"]), (True, True), "answered at once, as GitHub has it")
        self.assertNotIn("posted", shown["said"], "pr-watch did not post it")
        self.assertIn("api#12: your reply to lena's comment at src/db.py:42 not posted (your Post): a reply of yours "
                      "is there already", kit.lines)
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)[0], 409)
        self.assertEqual(len([words for _, words, _ in kit.github.calls if words[:4] == FRESH]), 1,
                         "a second click: refused from the read kept, no new read")

    def test_a_thread_resolved_or_gone_since_the_last_read_gets_no_post(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x")), thread("T2", said(2, "sam", "y"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        self.said_by_session(kit, "T2", "fixed", reply="Renamed it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), resolved=True))
        kit.github.answers[FRESH + ("-f", "thread=T2")] = RuntimeError(   # deleted on GitHub: gh fails with its words
            "GraphQL: Could not resolve to a node with the global id of 'T2'")
        handler = kit.routes()[("POST", api.POST)]
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c1: it is resolved on GitHub"}))
        self.assertEqual(handler({"repo": "api", "pr": 12, "id": "T2"}, kit.state_dir),
                         (409, {"ok": False, "message": "api#12: nothing to post on c2: it is no longer on GitHub"}))
        self.assertEqual(self.writes(kit), [])
        [resolved, gone] = self.card(kit)["threads"]
        self.assertEqual((resolved["resolved"], resolved["answered"]), (True, True), "resolved at once")
        self.assertEqual((gone["resolved"], gone["answered"]), (False, False), "the next check drops it")

    def test_your_reply_with_a_teammates_comment_after_it_is_not_posted_again(self):
        """Your session replied on GitHub, then lena answered it: your reply is not the last, but it is newer than the
        comments your session's word saw, so the draft is not posted on top of it."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it."), said(3, "lena", "Thanks, and?")))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: a reply of yours is there "
                                                             "already"))
        self.assertEqual(self.writes(kit), [])
        [shown] = self.card(kit)["threads"]
        self.assertEqual((shown["answered"], shown["said"], len(shown["comments"])), (False, None, 3),
                         "lena's new comment shows, open, and waits for a new word")

    def test_a_teammates_comment_after_your_sessions_word_holds_the_draft(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        on_github(kit, thread("T1", said(1, "lena", "x"), said(3, "lena", "Also the retry, please.")))
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (409, "api#12: nothing to post on c1: lena commented after your "
                                                             "session's word, so it waits for a new one"))
        self.assertEqual(self.writes(kit), [])
        self.assertIsNone(self.card(kit)["threads"][0]["said"], "the word no longer holds")

    def test_a_thread_kept_during_a_check_is_not_written_over_by_it(self):
        """A Post keeps the thread it read (read.keep()) while a check runs: the check's write takes the file's copy
        of each PR it did not read now, so the card does not go back to the older read."""
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        before = api.found(kit.state_dir)                 # what the check read at its start
        answered = read.thread(thread("T1", said(1, "lena", "x"), said(2, "me", "Moved it.")), "me")
        read.keep(kit.state_dir, "api#12", answered)      # a Post, meanwhile
        read.write(kit.state_dir, dict(before, **{"api#13": {"threads": []}}), {"api#13"})
        self.assertEqual(api.found(kit.state_dir)["api#12"]["threads"], [answered], "kept")
        self.assertEqual(api.found(kit.state_dir)["api#13"], {"threads": []}, "read now: as read")
        read.write(kit.state_dir, before, {"api#12"})
        self.assertEqual(api.found(kit.state_dir), before, "read now: the check's read wins, and #13 is gone")

    def test_a_thread_that_does_not_read_again_posts_nothing_and_keeps_the_draft(self):
        kit = self.kit(pr(thread("T1", said(1, "lena", "x"))))
        self.cards(kit)
        self.check(kit)
        self.said_by_session(kit, "T1", "fixed", reply="Moved it.")
        kit.github.answers[FRESH] = RuntimeError("gh api: timed out after 30 s")
        status, answer = kit.routes()[("POST", api.POST)]({"repo": "api", "pr": 12, "id": "T1"}, kit.state_dir)
        self.assertEqual((status, answer["message"]), (502, "Not posted: the thread was not read again on GitHub "
                                                             "first: gh api: timed out after 30 s"))
        self.assertEqual(self.writes(kit), [])
        self.assertNotIn("posted", self.card(kit)["threads"][0]["said"], "Post is there to try again")


if __name__ == "__main__":
    unittest.main()
