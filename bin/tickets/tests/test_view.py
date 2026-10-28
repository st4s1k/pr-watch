"""My tickets' words (view.py) from a kept read: a heading per active sprint, two for two teams, the one that ends first
first, its Done tickets in a fold under it; a closed sprint does not count; Started holds what began outside an
active sprint, never Backlog; a fold per future sprint, the soonest first; Backlog; a fold per past sprint for the
Done tickets, the newest first; Done with no sprint last; a Done row has no Start and no PR Watch session; no sprint field, one list
and the Done fold; in a group a PR first, then Jira's rank; a row's status tone, points, priority and hover; what
happens now; the line under the title for each state, its time said right on another day. A story's subtasks in its
line, drawn in its card; one someone else's grey with whose; Start on a story's row, never a
subtask's. Plain data: no kit, no Chrome."""
import os
import sys
import time
import unittest
from datetime import datetime, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import triage, view  # noqa: E402

NOW = datetime(2026, 10, 9, 12, 41, tzinfo=timezone.utc)
UTC = mock.patch.dict(os.environ, {"TZ": "UTC"})     # the words' local times: the tests' in UTC


def sprint(name, state, end=None, number=None, start=None):
    return {"id": number or int(name.split()[-1]), "name": name, "state": state, "start": start, "end": end}


S42 = sprint("Sprint 42", "active", "2026-10-14T15:00:00.000Z")
S7 = sprint("Owls 7", "active", "2026-10-13T15:00:00.000Z")
S43 = sprint("Sprint 43", "future")
S18 = sprint("Sprint 18", "closed", "2026-09-14T15:00:00.000Z")
S19 = sprint("Sprint 19", "closed", "2026-09-28T15:00:00.000Z")


def row(key, sprint_of=None, status="To Do", points=None, priority="Medium", parent=None, kind="Story",
        category="new", past=None):
    return {"key": key, "title": f"Ticket {key}", "url": f"https://acme.atlassian.net/browse/{key}", "status": status,
            "category": category, "type": kind, "priority": priority, "parent": parent, "points": points,
            "sprint": sprint_of, "past": past, "blockedBy": []}


def sub(key, story, sprint_of=None, **more):
    """A subtask of `story` ({key, title})."""
    return dict(row(key, sprint_of, kind="Sub-task", parent=story, **more), subtask=True)


def done(key, sprint_of=None, past=None):
    return row(key, sprint_of, "Done", category="done", past=past)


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

    def shown(self, found):
        """[(title, note, fold, keys)] of the answer's groups, top to bottom."""
        return [(g["title"], g["note"], g["fold"], self.keys(g)) for g in found["groups"]]

    def test_a_heading_per_active_sprint_the_one_that_ends_first_first(self):
        found = self.answer(kept(row("A-1", S42), row("O-1", S7), row("A-2", S42)))
        self.assertEqual([(g["title"], g["note"], self.keys(g)) for g in found["groups"]],
                         [("Owls 7", "ends Tue 13 Oct · 1", ["O-1"]), ("Sprint 42", "ends Wed 14 Oct · 2", ["A-1", "A-2"])])
        self.assertEqual((len(found["groups"]), found["count"]), (2, 3))

    def test_every_group_top_to_bottom_the_open_ones_first(self):
        found = self.answer(kept(done("D-1", past=S19), row("B-1"), row("F-1", S43), done("A-2", S42),
                                 row("S-1", status="In Progress", category="indeterminate"), row("A-1", S42), done("D-2")))
        self.assertEqual(self.shown(found), [("Sprint 42", "ends Wed 14 Oct · 1", False, ["A-1"]),
                                             ("Done", "1", True, ["A-2"]),
                                             ("Started, outside this sprint", "1", False, ["S-1"]),
                                             ("Sprint 43", "1", True, ["F-1"]),
                                             ("Backlog", "1", True, ["B-1"]),
                                             ("Sprint 19", "ended Mon 28 Sept · 1", True, ["D-1"]),
                                             ("Done, no sprint", "1", True, ["D-2"])])
        self.assertEqual([g["id"] for g in found["groups"]],
                         ["active:42", "done:42", "started", "future:43", "backlog", "past:19", "done"])
        self.assertEqual(found["count"], 4, "the tickets not done")

    def test_a_started_ticket_with_no_sprint_goes_to_started_not_backlog(self):
        found = self.answer(kept(row("A-1", status="In Review", category="indeterminate", past=S19), row("A-2")))
        self.assertEqual(self.shown(found), [("Started, outside this sprint", "1", False, ["A-1"]), ("Backlog", "1", True, ["A-2"])])
        future = self.answer(kept(row("A-3", S43, "In Progress", category="indeterminate")))
        self.assertEqual(self.shown(future), [("Started, outside this sprint", "1", False, ["A-3"])], "never in a closed fold")

    def test_an_open_ticket_with_your_work_on_it_goes_to_started(self):
        on = {"A-1": {"session": "a-1-fix"}, "A-2": {"work": "A-2"}, "A-3": {"pr": {"repo": "api", "number": 194}},
              "A-4": {"teammate": {"repo": "api", "number": 195, "author": "mia"}},
              "A-5": {"branch": [{"repo": "api", "branch": "a-5"}]}}
        found = self.answer(kept(*(row(f"A-{n}") for n in range(1, 6))), on)
        self.assertEqual(self.shown(found), [("Started, outside this sprint", "3", False, ["A-3", "A-1", "A-2"]),
                                             ("Backlog", "2", True, ["A-4", "A-5"])])
        mine = view.view(kept(row("A-6")), True, {}, NOW, {"A-6": {"kind": "running", "text": "Planning · the plan"}})
        self.assertEqual(self.shown(mine), [("Started, outside this sprint", "1", False, ["A-6"])], "PR Watch's session on it")

    def test_two_future_sprints_two_folds_the_soonest_first(self):
        s44 = sprint("Sprint 44", "future", start="2026-10-19T08:00:00.000Z")
        s45 = sprint("Sprint 45", "future", start="2026-10-26T08:00:00.000Z")
        found = self.answer(kept(row("A-1", s45), row("A-2", S43), row("A-3", s44), row("A-4", s45)))
        self.assertEqual(self.shown(found), [("Sprint 44", "starts Mon 19 Oct · 1", True, ["A-3"]),
                                             ("Sprint 45", "starts Mon 26 Oct · 2", True, ["A-1", "A-4"]),
                                             ("Sprint 43", "1", True, ["A-2"])], "no start: after the dated ones")

    def test_a_to_do_ticket_of_a_future_sprint_says_when_plan_would_take_it(self):
        later = sprint("Sprint 44", "future", start="2026-10-19T08:00:00.000Z")
        said = "Starts by itself when Sprint 44 begins, Mon 19 Oct."
        self.assertEqual(view.line(row("A-1", later), None, NOW)["later"], said)
        self.assertNotIn("later", view.line(row("A-2", S42), None, NOW), "an active sprint: nothing")
        self.assertNotIn("later", view.line(row("A-3", later, status="In Progress", category="indeterminate"), None, NOW))
        self.assertEqual(view.line(row("A-4", S43), None, NOW)["later"], "Starts by itself when Sprint 43 begins.")

    def test_a_done_ticket_shows_only_under_its_last_sprint_the_newest_first(self):
        found = self.answer(kept(done("A-1", past=S18), done("A-2", past=S19), row("A-3", past=S19)))
        self.assertEqual(self.shown(found), [("Backlog", "1", True, ["A-3"]),
                                             ("Sprint 19", "ended Mon 28 Sept · 1", True, ["A-2"]),
                                             ("Sprint 18", "ended Mon 14 Sept · 1", True, ["A-1"])])
        self.assertEqual((found["lastRead"], found["note"]), ("read from Jira 12:41", ""))
        only = self.answer(kept(done("A-1", past=S18)))
        self.assertEqual((only["count"], only["lastRead"], only["note"]), (0, "", "No open ticket of yours, from Jira at 12:41"))
        future = self.answer(kept(done("A-4", S43)))
        self.assertEqual(self.shown(future), [("Done, no sprint", "1", True, ["A-4"])], "in no closed sprint")

    def test_the_active_sprint_s_done_fold_under_its_rows(self):
        found = self.answer(kept(done("A-1", S42, past=S19), row("A-2", S42), done("A-3", S42)))
        self.assertEqual(self.shown(found), [("Sprint 42", "ends Wed 14 Oct · 1", False, ["A-2"]),
                                             ("Done", "2", True, ["A-1", "A-3"])])
        alldone = self.answer(kept(done("A-1", S42)))
        self.assertEqual(self.shown(alldone), [("Sprint 42", "ends Wed 14 Oct · 0", False, []), ("Done", "1", True, ["A-1"])])

    def test_no_start_and_no_session_of_pr_watch_s_on_a_done_row(self):
        mine = {key: {"kind": "stopped", "text": "Its session ended", "button": {"label": "Resume", "act": "start"},
                      "card": {"steps": []}} for key in ("A-1", "A-3")}
        on = {"A-1": {"pr": {"repo": "api", "number": 194}}}
        found = view.view(kept(done("A-1", S42), row("A-2", S42), done("A-3", S42)), True, on, NOW, mine)
        lines = {one["key"]: one for g in found["groups"] for one in g["rows"]}
        self.assertEqual((lines["A-1"]["button"], lines["A-1"]["card"], lines["A-1"]["now"]), (None, None, None),
                         "its work is over: no line, nothing to press, even with your PR on it")
        self.assertEqual((lines["A-3"]["button"], lines["A-3"]["card"], lines["A-3"]["now"]), (None, None, None))
        self.assertEqual(lines["A-2"]["button"]["label"], "Start")

    def test_a_delivered_ticket_sits_in_the_done_fold_with_its_status_and_no_menu(self):
        """2026-10-23: API-4664 was delivered but sat among the open rows, with a menu offering Start in my session."""
        mine = {"A-2": {"kind": "waits", "text": "the delivery is done.", "delivered": True}}
        rows = kept(row("A-1", S42), row("A-2", S42, "Ready to Test", category="indeterminate"))
        found = view.view(rows, True, {}, NOW, mine, {"A-2": [{"label": "Start in my session", "act": "mine"}]})
        self.assertEqual(self.shown(found), [("Sprint 42", "ends Wed 14 Oct · 1", False, ["A-1"]),
                                             ("Done", "1", True, ["A-2"])])
        shown = found["groups"][1]["rows"][0]
        self.assertEqual((shown["status"], shown["menu"]), ("Ready to Test", []))

    def test_the_done_fold_counts_the_rows_it_shows_not_the_subtasks_inside_them(self):
        story = {"key": "A-1", "title": "The story"}
        rows = kept(done("A-1", S42), *[sub(f"A-{n}", story, S42, category="done", status="Done") for n in (2, 3, 4)],
                    done("B-1", S42))
        self.assertEqual(self.shown(self.answer(rows))[1], ("Done", "2", True, ["A-1", "B-1"]))

    def test_a_sprint_without_an_end_says_only_its_count(self):
        found = self.answer(kept(row("A-1", sprint("Sprint 42", "active"))))
        self.assertEqual(found["groups"][0]["note"], "1")

    def test_no_sprint_field_one_list_with_no_heading_then_the_done_fold(self):
        found = self.answer(kept(row("A-2"), done("A-3"), row("A-1"), sprints=False))
        self.assertEqual(self.shown(found), [("", "", False, ["A-2", "A-1"]), ("Done", "1", True, ["A-3"])])

    def test_in_a_group_a_pr_first_then_jiras_rank(self):
        on = {"A-3": {"pr": {"repo": "api", "number": 194}}, "A-1": {"session": "a-1-fix"}}
        group = self.answer(kept(row("A-1", S42), row("A-2", S42), row("A-3", S42)), on)["groups"][0]
        self.assertEqual(self.keys(group), ["A-3", "A-1", "A-2"])
        self.assertEqual([one["now"] for one in group["rows"]],
                         [{"kind": "pr", "text": "PR #194 · on My PRs", "href": "#my-prs/api/194"},
                          {"kind": "session", "text": "Your session is on it", "title": "a-1-fix"}, None])

    def test_a_rows_words(self):
        parent = {"key": "A-100", "title": "Payouts"}
        rows = [row("A-1", S42, "In Progress", 8, "Highest", parent, category="indeterminate"),
                row("A-2", S42, "In Review", 1, "High", category="indeterminate"),
                row("A-3", S42, "To Do", 2.5, "Low", kind="Bug"), row("A-4", S42, "Blocked", None, "", category="")]
        lines = self.answer(kept(*rows))["groups"][0]["rows"]
        self.assertEqual([(one["tone"], one["points"], one["priority"], one["ptone"]) for one in lines],
                         [("prog", "8 pts", "⇈ Highest", "highest"), ("rev", "1 pt", "↑ High", "high"),
                          ("todo", "2.5 pts", "↓ Low", ""), ("", "", "", "")])
        self.assertEqual([one["hover"] for one in lines], ["A-100: Payouts · Story", "Story", "Bug", "Story"])
        self.assertEqual(lines[0]["url"], "https://acme.atlassian.net/browse/A-1")

    def test_a_row_carries_what_its_jira_moves_say_or_none(self):
        said = {"A-1": {"text": "its PR opened. Move it to Pending?", "ask": {"point": "pr"}}}
        found = view.view(kept(row("A-1", S42), row("A-2", S42)), True, {}, NOW, jira=said)
        self.assertEqual([one["jira"] for one in found["groups"][0]["rows"]], [said["A-1"], None])

    def test_a_status_s_tone_goes_by_jiras_category_so_any_team_s_names_work(self):
        """Mockup C (mockups/ticket-colors): To Do grey, started blue, a started name with "review" purple and one
        with "block" red, Done green whatever its name; a status with no category has no tone (muted)."""
        found = {(status, category): view.tone(row("A-1", status=status, category=category))
                 for status, category in (("To Do", "new"), ("Open", "new"), ("In Progress", "indeterminate"),
                                          ("Verified on Dev", "indeterminate"), ("In Review", "indeterminate"),
                                          ("Code review", "indeterminate"), ("Blocked", "indeterminate"),
                                          ("Closed", "done"), ("Verified", "done"), ("Done", "done"),
                                          ("Review closed", "done"), ("Unblocked later", "new"), ("Odd", ""))}
        self.assertEqual(found, {("To Do", "new"): "todo", ("Open", "new"): "todo",
                                 ("In Progress", "indeterminate"): "prog", ("Verified on Dev", "indeterminate"): "prog",
                                 ("In Review", "indeterminate"): "rev", ("Code review", "indeterminate"): "rev",
                                 ("Blocked", "indeterminate"): "block", ("Closed", "done"): "done",
                                 ("Verified", "done"): "done", ("Done", "done"): "done",
                                 ("Review closed", "done"): "done", ("Unblocked later", "new"): "todo",
                                 ("Odd", ""): ""}, "a name's word counts only while the work is started")

    def test_a_done_ticket_of_any_name_is_drawn_green(self):
        found = self.answer(kept(row("A-1", S42, "Closed", category="done"),
                                 row("A-2", S42, "Verified", category="done")))
        self.assertEqual([one["tone"] for group in found["groups"] for one in group["rows"]], ["done", "done"])

    def test_each_priority_as_jira_shows_it_with_its_arrow_and_tone(self):
        self.assertEqual([view.priority(name) for name in ("Highest", "High", "Medium", "Low", "Lowest", "P1", "")],
                         [{"priority": "⇈ Highest", "ptone": "highest"}, {"priority": "↑ High", "ptone": "high"},
                          {"priority": "= Medium", "ptone": "medium"}, {"priority": "↓ Low", "ptone": ""},
                          {"priority": "⇊ Lowest", "ptone": ""}, {"priority": "P1", "ptone": ""},
                          {"priority": "", "ptone": ""}])
        self.assertEqual(view.priority("high"), {"priority": "↑ high", "ptone": "high"}, "Jira's name kept as it is")

    def test_the_read_time_on_the_title_line_and_the_line_under_it_only_with_a_button_or_the_answer(self):
        said = lambda answer: (answer["lastRead"], answer["note"])
        self.assertEqual(said(self.answer(kept(row("A-1")))), ("read from Jira 12:41", ""))
        self.assertEqual(said(self.answer(kept())), ("", "No open ticket of yours, from Jira at 12:41"))
        self.assertEqual(said(self.answer({})), ("Reading Jira…", ""))
        self.assertEqual([self.answer(kept(row("A-1"), at=at))["lastRead"] for at in ("2026-10-08T09:05:00Z", "2026-10-05T09:05:00Z",
                                                                                       "2026-09-26T09:05:00Z")],
                         ["read from Jira yesterday 09:05", "read from Jira Mon 09:05", "read from Jira 26 Sept 09:05"])
        down = self.answer(kept(row("A-1"), failedAt="2026-10-09T12:46:00Z"))
        self.assertEqual((*said(down), down["stale"], down["count"]), ("Jira did not answer 12:46", "", True, 1))
        refused = self.answer(kept(failedAt="2026-10-09T12:46:00Z", refused=True))
        self.assertEqual((*said(refused), refused["refused"], refused["stale"]),
                         ("", "Jira refused your login at 12:46", True, False))
        none = self.answer(kept(row("A-1")), login=False)
        self.assertEqual((none["login"], *said(none), none["count"], none["groups"]),
                         (False, "", "Connect Jira to see your tickets.", 0, []))

    def test_three_subtasks_of_one_story_draw_one_story_row_with_three_under_it(self):
        story = {"key": "A-1", "title": "The story"}
        rows = [row("A-1", S42), sub("A-2", story, S42), sub("A-3", story, S42), row("B-1", S42),
                sub("A-4", story, S42)]
        group = self.answer(kept(*rows))["groups"][0]
        self.assertEqual(self.keys(group), ["A-1", "B-1"], "the story in its place, then the other ticket")
        head = group["rows"][0]
        self.assertEqual([one["key"] for one in head["subtasks"]], ["A-2", "A-3", "A-4"])
        self.assertNotIn("open", head, "its subtasks show in its card, never under it")
        self.assertEqual(group["note"], "ends Wed 14 Oct · 5", "the count counts your tickets")
        backlog = self.answer(kept(row("A-1"), sub("A-2", story)))["groups"][0]
        self.assertEqual(backlog["title"], "Backlog")
        self.assertNotIn("open", backlog["rows"][0])

    def test_a_subtask_whose_story_is_someone_else_s_sits_under_it_grey_and_their_subtasks_after_yours(self):
        story = {"key": "A-1", "title": "The story"}
        family = [dict(row("A-1", S42, "In Progress", category="indeterminate"), assignee="Ana Lopes"),
                  dict(sub("A-5", story, S42), assignee="Ana Lopes"), dict(sub("A-6", story, S42), assignee="")]
        found = self.answer(kept(sub("A-2", story, S42), sub("A-3", story, S42), family=family))
        head = found["groups"][0]["rows"][0]
        self.assertEqual((head["key"], head["theirs"], head["now"]["text"], head["now"]["kind"], head["button"]),
                         ("A-1", True, "Ana Lopes", "theirs", None))
        self.assertEqual([(one["key"], one.get("theirs", False), (one["now"] or {}).get("text"), one["button"])
                          for one in head["subtasks"]],
                         [("A-2", False, "Story is Ana Lopes's", None), ("A-3", False, "Story is Ana Lopes's", None),
                          ("A-5", True, "Ana Lopes", None), ("A-6", True, "Nobody", None)],
                         "yours first, saying whose the story is; theirs grey and skipped")
        self.assertEqual((found["count"], found["groups"][0]["note"]), (2, "ends Wed 14 Oct · 2"),
                         "theirs not counted")

    def test_a_story_of_yours_lists_every_subtask_with_its_assignee_and_status(self):
        story = {"key": "A-1", "title": "The story"}
        family = [dict(sub("A-5", story, S42, status="In Progress"), category="indeterminate", assignee="Ana Lopes"),
                  dict(sub("A-6", story, S42), assignee="")]
        head = self.answer(kept(row("A-1", S42), sub("A-2", story, S42), family=family))["groups"][0]["rows"][0]
        self.assertEqual([(one["key"], one.get("theirs", False), (one["now"] or {}).get("text"), one["status"])
                          for one in head["subtasks"]],
                         [("A-2", False, None, "To Do"), ("A-5", True, "Ana Lopes", "In Progress"),
                          ("A-6", True, "Nobody", "To Do")])

    def test_a_ticket_s_subtasks_none_of_them_yours_show_under_it_and_its_row_says_no_subtask_of_yours(self):
        story = {"key": "A-1", "title": "The story"}
        family = [dict(sub("A-5", story, S42), assignee="Ana Lopes"), dict(sub("A-6", story, S42), assignee="")]
        head = self.answer(kept(row("A-1", S42), family=family))["groups"][0]["rows"][0]
        self.assertEqual((head["now"]["text"], head["button"], [one["key"] for one in head["subtasks"]]),
                         ("No subtask of yours", None, ["A-5", "A-6"]))
        lone = self.answer(kept(row("A-8", S42)))["groups"][0]["rows"][0]
        self.assertEqual((lone["now"], lone["button"]["label"]), (None, "Start"), "no subtasks: as itself")

    def test_a_subtask_nobody_has_says_what_sorting_found_and_its_story_says_sorting(self):
        story = {"key": "A-1", "title": "The story"}
        family = [dict(sub("A-5", story, S42), assignee=""), dict(sub("A-6", story, S42), assignee="")]
        read = kept(row("A-1", S42), family=family)
        shown = view.view(read, True, {}, NOW, sorting={"A-5": triage.SORTING, "A-6": "For devops"})
        head = shown["groups"][0]["rows"][0]
        self.assertEqual((head["now"]["text"], [one["now"]["text"] for one in head["subtasks"]]),
                         (triage.SORTING, [triage.SORTING, "For devops"]))
        left = view.view(read, True, {}, NOW, sorting={"A-5": "For devops", "A-6": "For devops"})
        self.assertEqual(left["groups"][0]["rows"][0]["now"]["text"], "No subtask of yours")

    def test_no_start_on_a_subtask_s_row_the_story_s_row_has_it(self):
        story = {"key": "A-1", "title": "The story"}
        start = {"label": "Start", "act": "start", "primary": False}
        mine = {"A-3": {"kind": "stopped", "text": "Its session ended", "button": {"label": "Resume", "act": "start"}},
                "A-4": {"kind": "asks", "text": "Plan ready · 2 criteria",
                        "button": {"label": "Build it", "act": "build"}}}
        rows = [row("A-1", S42), sub("A-2", story, S42), sub("A-3", story, S42), sub("A-4", story, S42)]
        head = view.view(kept(*rows), True, {}, NOW, mine, None, {"A-1": start})["groups"][0]["rows"][0]
        self.assertEqual(head["button"], start, "Start or Resume: the story's")
        self.assertEqual([(one["key"], (one["button"] or {}).get("label")) for one in head["subtasks"]],
                         [("A-3", None), ("A-4", "Build it"), ("A-2", None)], "Build it stays; Resume and Start: none")
        nothing = view.view(kept(*rows), True, {}, NOW, None, None, {"A-1": None})["groups"][0]["rows"][0]
        self.assertIsNone(nothing["button"], "every subtask held or waiting: no Start")
        alone = self.answer(kept(row("A-1", S42), done("A-2", S42) | {"subtask": True, "parent": story}))
        self.assertEqual((alone["groups"][0]["rows"][0]["button"], alone["groups"][0]["rows"][0]["now"]["text"]),
                         (None, "No subtask of yours"), "no subtask open: nothing starts")

    def test_a_done_subtask_whose_story_was_not_read_sits_under_a_row_made_from_its_parent(self):
        story = {"key": "A-1", "title": "The story"}
        found = self.answer(kept(dict(done("A-2", past=S19), subtask=True, parent=story)))
        head = found["groups"][0]["rows"][0]
        self.assertEqual((found["groups"][0]["title"], head["key"], head["title"], head["url"], head["theirs"],
                          head["now"], [one["key"] for one in head["subtasks"]]),
                         ("Sprint 19", "A-1", "The story", "https://acme.atlassian.net/browse/A-1", True, None,
                          ["A-2"]))

    def test_a_story_not_read_goes_by_its_first_subtask_not_done_and_a_kept_family_never_draws_one_twice(self):
        story = {"key": "A-1", "title": "The story"}
        rows = [dict(done("A-2", past=S19), subtask=True, parent=story), sub("A-3", story, S42)]
        found = self.answer(kept(*rows, family=[dict(sub("A-3", story, S42), assignee="Ana Lopes")]))
        group = found["groups"][0]
        self.assertEqual((group["title"], group["note"], self.keys(group)),
                         ("Sprint 42", "ends Wed 14 Oct · 1", ["A-1"]),
                         "its open subtask is in the active sprint, not the past one's fold")
        self.assertEqual([(one["key"], one.get("theirs", False)) for one in group["rows"][0]["subtasks"]],
                         [("A-2", False), ("A-3", False)], "A-3 is yours now: once, as yours")

    def test_a_story_counts_as_started_when_a_subtask_of_it_did(self):
        story = {"key": "A-1", "title": "The story"}
        found = self.answer(kept(row("A-1"), sub("A-2", story), sub("A-3", story, status="In Progress",
                                                                     category="indeterminate")))
        self.assertEqual(self.shown(found), [("Started, outside this sprint", "3", False, ["A-1"])])
        theirs = [dict(row("A-1", status="In Progress", category="indeterminate"), assignee="Ana Lopes")]
        self.assertEqual(self.shown(self.answer(kept(sub("A-2", story), family=theirs))),
                         [("Backlog", "1", True, ["A-1"])], "a story someone else began: not your work")

    def test_no_points_field_says_so(self):
        self.assertFalse(self.answer(kept(row("A-1"), points=False))["points"])

    def test_the_side_column_names_your_own_row_by_your_jira_name_never_you(self):
        self.assertEqual(view.side(dict(row("A-1"), me="Sam Ortiz"))["assignee"], "Sam Ortiz")
        self.assertEqual(view.side(row("A-1"))["assignee"], "", "a name Jira did not give: empty, never You")
        self.assertEqual(view.side(dict(row("A-2"), assignee="Ana Lopes"))["assignee"], "Ana Lopes")
        self.assertEqual(view.side(dict(row("A-3"), assignee=""))["assignee"], "Nobody")


if __name__ == "__main__":
    unittest.main()
