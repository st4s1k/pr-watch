"""My tickets' words (view.py) from a kept read: a heading per active sprint, two for two teams, the one that ends first
first; a closed sprint does not count; the Later fold for future sprints and the backlog; no sprint field, one list;
in a group a PR first, then Jira's rank; a row's status tone, points, priority and hover; what happens now; the line
under the title for each state, its time said right on another day. Plain data: no kit, no Chrome."""
import os
import sys
import time
import unittest
from datetime import datetime, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import view  # noqa: E402

NOW = datetime(2026, 10, 9, 12, 41, tzinfo=timezone.utc)
UTC = mock.patch.dict(os.environ, {"TZ": "UTC"})     # the words' local times: the tests' in UTC


def sprint(name, state, end=None, number=None):
    return {"id": number or int(name.split()[-1]), "name": name, "state": state, "end": end}


S42 = sprint("Sprint 42", "active", "2026-10-14T15:00:00.000Z")
S7 = sprint("Owls 7", "active", "2026-10-13T15:00:00.000Z")
S43 = sprint("Sprint 43", "future")


def row(key, sprint_of=None, status="To Do", points=None, priority="Medium", parent=None, kind="Story"):
    return {"key": key, "title": f"Ticket {key}", "url": f"https://acme.atlassian.net/browse/{key}", "status": status,
            "category": "new", "type": kind, "priority": priority, "parent": parent, "points": points,
            "sprint": sprint_of, "blockedBy": []}


def kept(*rows, sprints=True, points=True, **more):
    return dict({"at": "2026-10-09T12:41:00Z", "site": "https://acme.atlassian.net", "rows": list(rows),
                 "sprints": sprints, "points": points}, **more)


class View(unittest.TestCase):

    def setUp(self):
        self.addCleanup(time.tzset)                       # last: this Mac's zone back
        UTC.start()
        self.addCleanup(UTC.stop)
        time.tzset()

    def answer(self, read, on=None, login=True):
        return view.view(read, login, on or {}, NOW)

    def keys(self, group):
        return [one["key"] for one in group["rows"]]

    def test_a_heading_per_active_sprint_the_one_that_ends_first_first(self):
        found = self.answer(kept(row("A-1", S42), row("O-1", S7), row("A-2", S42)))
        self.assertEqual([(g["title"], g["note"], self.keys(g)) for g in found["groups"]],
                         [("Owls 7", "ends Tue 13 Oct · 1", ["O-1"]), ("Sprint 42", "ends Wed 14 Oct · 2", ["A-1", "A-2"])])
        self.assertEqual((found["later"], found["count"]), (None, 3))

    def test_later_holds_future_sprints_and_the_backlog_folded(self):
        found = self.answer(kept(row("A-1", S42), row("A-2", S43), row("A-3"), row("A-4", sprint("Sprint 44", "future"))))
        self.assertEqual(found["later"], {"note": "Sprint 43, Sprint 44 and backlog · 3", "rows": found["later"]["rows"]})
        self.assertEqual(self.keys(found["later"]), ["A-2", "A-3", "A-4"])
        only = self.answer(kept(row("A-2", S43)))
        self.assertEqual((only["groups"], only["later"]["note"]), ([], "Sprint 43 · 1"), "no active sprint: Later only")
        self.assertEqual(self.answer(kept(row("A-3")))["later"]["note"], "backlog · 1")

    def test_a_sprint_without_an_end_says_only_its_count(self):
        found = self.answer(kept(row("A-1", sprint("Sprint 42", "active"))))
        self.assertEqual(found["groups"][0]["note"], "1")

    def test_no_sprint_field_one_list_with_no_heading(self):
        found = self.answer(kept(row("A-2"), row("A-1"), sprints=False))
        self.assertEqual([(g["title"], self.keys(g)) for g in found["groups"]], [("", ["A-2", "A-1"])])
        self.assertIsNone(found["later"])

    def test_in_a_group_a_pr_first_then_jiras_rank(self):
        on = {"A-3": {"pr": {"repo": "api", "number": 194}}, "A-1": {"session": "a-1-fix"}}
        group = self.answer(kept(row("A-1", S42), row("A-2", S42), row("A-3", S42)), on)["groups"][0]
        self.assertEqual(self.keys(group), ["A-3", "A-1", "A-2"])
        self.assertEqual([one["now"] for one in group["rows"]],
                         [{"kind": "pr", "text": "PR #194 · on My PRs", "href": "#my-prs/api/194"},
                          {"kind": "session", "text": "Your session is on it", "title": "a-1-fix"}, None])

    def test_a_rows_words(self):
        parent = {"key": "A-100", "title": "Payouts"}
        rows = [row("A-1", S42, "In Progress", 8, "Highest", parent), row("A-2", S42, "In Review", 1, "High"),
                row("A-3", S42, "To Do", 2.5, "Low", kind="Bug"), row("A-4", S42, "Blocked", None, "")]
        lines = self.answer(kept(*rows))["groups"][0]["rows"]
        self.assertEqual([(one["tone"], one["points"], one["high"]) for one in lines],
                         [("prog", "8 pts", True), ("rev", "1 pt", True), ("todo", "2.5 pts", False), ("", "", False)])
        self.assertEqual([one["hover"] for one in lines], ["A-100: Payouts · Story", "Story", "Bug", "Story"])
        self.assertEqual(lines[0]["url"], "https://acme.atlassian.net/browse/A-1")

    def test_the_line_under_the_title(self):
        self.assertEqual(self.answer(kept(row("A-1")))["note"], "from Jira at 12:41")
        self.assertEqual(self.answer(kept())["note"], "No open ticket of yours, from Jira at 12:41")
        self.assertEqual(self.answer({})["note"], "Reading Jira…")
        self.assertEqual([self.answer(kept(row("A-1"), at=at))["note"] for at in ("2026-10-08T09:05:00Z", "2026-10-05T09:05:00Z",
                                                                                   "2026-09-26T09:05:00Z")],
                         ["from Jira yesterday 09:05", "from Jira on Mon 09:05", "from Jira on 26 Sept 09:05"])
        down = self.answer(kept(row("A-1"), failedAt="2026-10-09T12:46:00Z"))
        self.assertEqual((down["note"], down["stale"], down["count"]), ("Jira did not answer at 12:46", True, 1))
        refused = self.answer(kept(failedAt="2026-10-09T12:46:00Z", refused=True))
        self.assertEqual((refused["note"], refused["refused"], refused["stale"]), ("Jira refused your login at 12:46", True, False))
        none = self.answer(kept(row("A-1")), login=False)
        self.assertEqual((none["login"], none["note"], none["count"], none["groups"]),
                         (False, "Connect Jira to see your tickets.", 0, []))

    def test_no_points_field_says_so(self):
        self.assertFalse(self.answer(kept(row("A-1"), points=False))["points"])


if __name__ == "__main__":
    unittest.main()
