"""Who is on a ticket (who.py, view.py's WORDS, api.taken): the dashboard's facts with your claims and the branches on
origin; the first kind in the row's order; a subtask's story counts for its claim, session and WORK.md, never for its
PR or branches, and a story's epic is no story; each kind's words on the row, the story named when the fact is the
story's; taken() as Start will ask it. A temporary state folder and the test kit; seconds."""
import os
import shutil
import sys
import tempfile
import time
import unittest
from datetime import datetime, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, branches, claims, read, search, view, who  # noqa: E402

NOW = datetime(2026, 10, 9, 12, 41, tzinfo=timezone.utc)
T0 = datetime(2026, 10, 9, 11, 52, tzinfo=timezone.utc)
UTC = mock.patch.dict(os.environ, {"TZ": "UTC"})     # the words' local times: the tests' in UTC
PR = {"repo": "api", "number": 194}
TEAMMATE = {"repo": "api", "number": 201, "author": "Alex Doe"}
FOUND = [{"repo": "api", "branch": "ABC-7-void"}, {"repo": "web", "branch": "abc-7-ui"}]


def row(key, parent=None, subtask=False):
    return {"key": key, "title": key, "url": "u", "status": "To Do", "type": "Sub-task" if subtask else "Story",
            "subtask": subtask, "priority": "", "parent": {"key": parent, "title": "Its parent"} if parent else None,
            "points": None, "sprint": None}


class Who(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-who-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.addCleanup(time.tzset)                       # last: this Mac's zone back
        UTC.start()
        self.addCleanup(UTC.stop)
        time.tzset()

    def test_the_dashboards_facts_with_your_claims_and_the_branches(self):
        claims.claim(self.state, "ABC-7", "a terminal", T0)
        files.write_json(branches.path(self.state), {"read": "x", "keys": {"ABC-7": FOUND, "ABC-9": FOUND[:1]}})
        found = who.facts(self.state, {"ABC-7": {"session": "abc-7-fix"}, "ABC-8": {"pr": PR}})
        self.assertEqual(found, {"ABC-7": {"claim": {"by": "a terminal", "at": "2026-10-09T11:52:00Z"}, "branch": FOUND,
                                           "session": "abc-7-fix"},
                                 "ABC-8": {"pr": PR}, "ABC-9": {"branch": FOUND[:1]}})

    def test_the_first_kind_in_the_rows_order(self):
        every = {"pr": PR, "session": "s", "claim": {}, "work": "ABC-7", "teammate": TEAMMATE, "branch": FOUND}
        for kind in who.KINDS:
            found = {"ABC-7": {name: every[name] for name in who.KINDS[who.KINDS.index(kind):]}}
            self.assertEqual(who.first(found, "ABC-7"), (kind, every[kind], None))
        self.assertIsNone(who.first({}, "ABC-7"), "nobody")

    def test_a_storys_claim_session_and_work_hold_its_subtasks_its_pr_and_branches_do_not(self):
        story = {"ABC-1": {"pr": PR, "branch": FOUND, "teammate": TEAMMATE}}
        self.assertIsNone(who.first(story, "ABC-7", "ABC-1"))
        for kind, what in (("work", "ABC-1"), ("session", "abc-1-payouts"), ("claim", {"by": "b"})):
            self.assertEqual(who.first({"ABC-1": {kind: what}}, "ABC-7", "ABC-1"), (kind, what, "ABC-1"), kind)
        self.assertEqual(who.first({"ABC-1": {"claim": {"by": "b"}}, "ABC-7": {"branch": FOUND}}, "ABC-7", "ABC-1"),
                         ("claim", {"by": "b"}, "ABC-1"), "a claim before a branch, the story's too")
        self.assertEqual(who.first({"ABC-7": {"work": "ABC-7"}, "ABC-1": {"session": "s"}}, "ABC-7", "ABC-1"),
                         ("session", "s", "ABC-1"), "the row's order across both")

    def test_only_a_subtask_has_a_story(self):
        self.assertEqual(search.story(row("ABC-7", "ABC-1", subtask=True)), "ABC-1")
        self.assertIsNone(search.story(row("ABC-1", "EPIC-1")), "a story's parent is its epic")
        self.assertIsNone(search.story(row("ABC-9", subtask=True)))
        issue = {"key": "ABC-7", "fields": {"summary": "s", "issuetype": {"name": "Subtask", "subtask": True},
                                            "parent": {"key": "ABC-1", "fields": {"summary": "Payouts"}}}}
        self.assertTrue(search.row(issue, "https://acme.atlassian.net", {})["subtask"], "read from Jira's issue type")
        files.write_json(read.path(self.state), {"rows": [row("ABC-7", "ABC-1", subtask=True), row("ABC-1", "EPIC-1")]})
        self.assertEqual([read.story_of(self.state, key) for key in ("ABC-7", "ABC-1", "ABC-5")], ["ABC-1", None, None])

    def test_each_kinds_words_on_the_row(self):
        self.assertEqual(set(view.WORDS), set(who.KINDS), "every kind has its words")
        claim = {"by": "API-205-export", "at": "2026-10-09T11:52:00Z"}
        said = {kind: view.now_line((kind, what, None), NOW) for kind, what in (
            ("pr", PR), ("session", "abc-7-fix"), ("claim", claim), ("work", "ABC-1"), ("teammate", TEAMMATE),
            ("branch", FOUND))}
        self.assertEqual(said, {
            "pr": {"kind": "pr", "text": "PR #194 · on My PRs", "href": "#my-prs/api/194"},
            "session": {"kind": "session", "text": "Your session is on it", "title": "abc-7-fix"},
            "claim": {"kind": "claim", "text": "You claimed it", "title": "Claimed at 11:52 by API-205-export"},
            "work": {"kind": "work", "text": "Your WORK.md for ABC-1", "title": "In your tickets folder"},
            "teammate": {"kind": "teammate", "text": "PR #201 by Alex Doe", "href": "#api/201"},
            "branch": {"kind": "branch", "text": "Branch ABC-7-void on origin", "title": "api: ABC-7-void · web: abc-7-ui"}})
        self.assertEqual(view.now_line(("claim", claim, "ABC-1"), NOW)["text"], "You claimed ABC-1", "the story's")
        self.assertEqual(view.now_line(("session", "s", "ABC-1"), NOW)["text"], "Your session is on ABC-1")
        yesterday = view.now_line(("claim", {"by": "a terminal", "at": "2026-10-08T09:05:00Z"}, None), NOW)
        self.assertEqual(yesterday["title"], "Claimed yesterday 09:05 by a terminal")
        self.assertIsNone(view.now_line(None, NOW))

    def test_a_subtask_row_says_its_storys_and_a_teammates_pr_comes_with_the_prs(self):
        kept = {"at": "2026-10-09T12:41:00Z", "rows": [row("ABC-5"), row("ABC-7", "ABC-1", subtask=True),
                                                       row("ABC-8"), row("ABC-2", "EPIC-1")]}
        on = {"ABC-1": {"work": "ABC-1"}, "ABC-8": {"teammate": TEAMMATE}, "EPIC-1": {"claim": {"by": "b", "at": T0}}}
        lines = [shown for one in view.view(kept, True, on, NOW)["groups"][0]["rows"]
                 for shown in [one, *one.get("subtasks", [])]]
        self.assertEqual([(one["key"], (one["now"] or {}).get("text")) for one in lines],
                         [("ABC-8", "PR #201 by Alex Doe"), ("ABC-5", None), ("ABC-1", None),
                          ("ABC-7", "Your WORK.md for ABC-1"), ("ABC-2", None)],
                         "an epic's claim is no story's; the subtask under its story")


class Taken(unittest.TestCase):

    def kit(self):
        kit = Kit().plug(api)
        self.addCleanup(kit.close)
        return kit

    def test_taken_says_who_as_the_row_does_or_none(self):
        kit = self.kit()
        nobody = lambda config: {}  # noqa: E731
        files.write_json(read.path(kit.state_dir), {"rows": [row("ABC-7", "ABC-1", subtask=True)]})
        self.assertIsNone(api.taken(kit, kit.state_dir, nobody, "ABC-7"))
        self.assertEqual(api.taken(kit, kit.state_dir, lambda config: {"ABC-1": {"work": "ABC-1"}}, "ABC-7")["text"],
                         "Your WORK.md for ABC-1", "its story from the kept read")
        api.claim(kit.state_dir, "ABC-1", "ticket-board", kit.clock())
        self.assertEqual(api.taken(kit, kit.state_dir, nobody, "ABC-7")["text"], "You claimed ABC-1")
        asked = []
        api.taken(kit, kit.state_dir, lambda config: asked.append(config["state_dir"]) or {}, "ABC-7")
        self.assertEqual(asked, [kit.state_dir], "on() gets the config with the state folder")


if __name__ == "__main__":
    unittest.main()
