"""Plan by itself (autoplan.py): PR Watch starts its session on the To Do tickets of your active sprints that nobody is
on and nothing blocks, in the rows' order, while fewer than Sessions at once plan or build; the rest say "Queued · 1st"
with no Start. It starts a story, never its subtasks one by one: its one session takes them in order, and the story's
row says Queued. It leaves to you what its session worked on, a story's subtask while another of the story is yours to
Resume; a subtask of a story its session holds waits and takes no session; a start of its that failed holds it, and is
tried again at the next check; nothing outside the working hours or after a Jira read that failed. On the test kit, with
fake acts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from unittest import mock  # noqa: E402
from core import boot, checkround, files  # noqa: E402
from tickets import api, autoplan, claims, pick, read, start, starts, work  # noqa: E402
from datetime import datetime, timezone  # noqa: E402
from test_flow import LATER, inside, running  # noqa: E402
from tickets.tests.startfixtures import REPOS, SITE, Setup, row  # noqa: E402

STORY = {"key": "ABC-1", "title": "The story"}


def sub(key, **more):
    """A subtask of story ABC-1 in the active sprint."""
    return dict(inside(key), parent=STORY, subtask=True, **more)


class Plan(Setup):

    def setUp(self):
        self.kit_ = self.kit([inside("ABC-7"), inside("ABC-8")], repos=REPOS[:1])

    def rows(self, *rows):
        """The read's rows; the story ABC-1, yours, after them when a subtask of it is among them and it is not."""
        story = [dict(inside("ABC-1"), parent=None)] if any(one.get("parent") == STORY for one in rows) and \
            not any(one["key"] == "ABC-1" for one in rows) else []
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [*rows, *story]})

    def flow(self, at_once=1, plan_on=True):
        self.kit_.settings_now["tickets"] = {"auto_plan": plan_on, "at_once": at_once}

    def hold(self, records):
        files.write_json(starts.path(self.state), records)

    def plan(self, on=None, hours=True):
        autoplan.plan(self.kit_, self.state, lambda config: on or {}, self.acts, hours)

    def queued(self):
        return autoplan.queued(self.kit_.settings_now, self.state, read.kept(self.state), {})

    def test_off_or_outside_the_working_hours_it_starts_nothing(self):
        self.flow(plan_on=False)
        self.plan()
        self.flow()
        self.plan(hours=False)
        self.assertEqual((self.acts.launched, starts.kept(self.state)), ([], {}))

    def test_it_starts_the_first_to_do_ticket_of_the_active_sprints_in_the_rows_order(self):
        self.rows(dict(inside("ABC-5"), sprint={"id": 43, "name": "Sprint 43", "state": "future"}),
                  dict(row("ABC-6", parent=None), sprint=None), inside("ABC-7", end=LATER, sprint=44),
                  inside("ABC-8"), inside("ABC-9"))
        self.flow()
        self.plan()
        self.assertEqual(starts.kept(self.state), {"ABC-8": {
            "key": "ABC-8", "title": "ABC-8's title", "repo": "api", "why": pick.ONLY, "state": "starting",
            "at": "2026-10-06T10:00:00Z", "sprint": "Sprint 42", "auto": "plan", "full": False}},
            "the sprint that ends first, then Jira's rank; never a future sprint or the backlog")
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")])
        self.assertEqual(self.kit_.lines, [f"ABC-8: Plan by itself on My tickets: PR Watch starts its session in api "
                                           f"({pick.ONLY})"])

    def test_created_ticket_not_planned(self):
        """A ticket the New ticket chat created, even assigned to you, shows as new: Start is yours."""
        files.write_json(os.path.join(self.state, "newticket", "created.json"), {"keys": ["ABC-8"]})
        self.rows(inside("ABC-8"), inside("ABC-9"))
        self.flow(at_once=2)
        self.plan()
        self.assertEqual(sorted(starts.kept(self.state)), ["ABC-9"])

    def test_it_leaves_what_is_blocked_someone_s_not_to_do_or_worked_on_before(self):
        self.rows(inside("ABC-2", blockedBy=["ABC-1"]), inside("ABC-3"),
                  inside("ABC-4", status="In Progress", category="indeterminate"), inside("ABC-5"), inside("ABC-6"),
                  inside("ABC-7"), inside("ABC-9"), inside("ABC-8"))
        self.flow(at_once=4)
        claims.claim(self.state, "ABC-3", "a terminal", self.kit_.clock())
        self.hold({**running("ABC-5", state="ended", error="exited"), **running("ABC-10", story="ABC-90",
                                                                               waiting=["ABC-6"])})
        work.step(self.state, "ABC-9", "plan", self.kit_.clock())   # its folder: a session worked on it
        self.plan(on={"ABC-7": {"session": "abc-7 notes"}})
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")], "only the one nobody is on and nothing holds")

    def test_it_keeps_to_sessions_at_once(self):
        self.rows(inside("ABC-6"), inside("ABC-7"), inside("ABC-8"))
        self.flow(at_once=2)
        self.hold({**running("ABC-1"), **running("ABC-2"), **running("ABC-3")})
        for key, step in (("ABC-1", "planned"), ("ABC-2", "pr"), ("ABC-3", "build")):
            work.step(self.state, key, step, self.kit_.clock())
        work.stop(self.state, "ABC-3", "moved to Done", self.kit_.clock())
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-6")],
                         "one waits for Build it and counts; one at its draft PR or stopped does not")
        self.assertEqual(autoplan.busy(self.state), 2)
        self.plan()
        self.assertEqual(len(self.acts.launched), 1, "both sessions busy now")

    def test_a_failed_jira_read_starts_nothing(self):
        self.flow()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:00:00Z", "site": SITE, "rows": [inside("ABC-8")],
                                                 "failedAt": "2026-10-06T09:58:00Z", "error": "HTTP 502"})
        self.plan()
        self.assertEqual(self.acts.launched, [])

    def test_a_subtask_whose_story_its_session_holds_waits_and_takes_no_session(self):
        self.rows(sub("ABC-12"), inside("ABC-8"))
        self.flow()
        self.hold(running("ABC-11", story="ABC-1"))
        self.plan()
        self.assertEqual((starts.kept(self.state)["ABC-1"]["waiting"], starts.kept(self.state)["ABC-1"]["byPlan"]),
                         (["ABC-12"], ["ABC-12"]), "its start then says Plan made it")
        self.assertEqual(self.acts.launched, [], "the story's session is the one busy: ABC-8 stays queued")
        self.assertEqual(self.kit_.lines[-1], "ABC-12: Plan by itself on My tickets: it waits for ABC-11's PR; PR "
                                              "Watch's session on ABC-1 takes it next")

    def test_a_subtask_waits_while_the_story_s_ended_session_is_on_a_ticket_still_yours(self):
        self.rows(sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12"))
        self.flow()
        ended = running("ABC-11", story="ABC-1", state="ended", byYou=True, error="You stopped it")
        self.hold(ended)
        work.step(self.state, "ABC-11", "plan", self.kit_.clock())
        self.plan()
        self.assertEqual((self.acts.launched, starts.kept(self.state)), ([], ended), "ABC-11 keeps its Resume")
        self.rows(sub("ABC-12"))                          # ABC-11 is done
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])
        self.assertEqual(starts.kept(self.state)["ABC-1"]["after"], "ABC-11")

    def test_a_story_with_subtasks_is_planned_through_its_subtasks(self):
        self.rows(dict(inside("ABC-1")), sub("ABC-12"))
        self.flow()
        self.plan()
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_plan_starts_the_story_not_its_subtasks_one_session_takes_them_in_order(self):
        self.rows(dict(inside("ABC-1")), sub("ABC-12"), sub("ABC-13"), inside("ABC-8"))
        self.flow(at_once=1)
        self.plan()
        held = starts.kept(self.state)
        self.assertEqual((sorted(held), held["ABC-1"]["key"], held["ABC-1"]["waiting"], held["ABC-1"]["byPlan"],
                          held["ABC-1"]["auto"]), (["ABC-1"], "ABC-12", ["ABC-13"], ["ABC-13"], "plan"))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")], "one session for the story: ABC-8 waits")
        self.assertEqual(autoplan.busy(self.state), 1, "Sessions at once counts the story once")
        self.assertEqual({key: said["text"] for key, said in self.queued().items()}, {"ABC-8": "Queued · 1st"})

    def test_queued_shows_on_the_story_not_on_its_subtasks(self):
        self.rows(inside("ABC-6"), sub("ABC-12"), sub("ABC-13"))
        self.flow()
        self.hold(running("ABC-6"))
        self.assertEqual({key: said["text"] for key, said in self.queued().items()}, {"ABC-1": "Queued · 1st"})

    def test_a_subtask_blocked_by_another_of_its_story_goes_after_it(self):
        self.rows(sub("ABC-12", blockedBy=["ABC-13"]), sub("ABC-13"), sub("ABC-14", blockedBy=["ABC-99"]))
        self.flow()
        self.plan()
        held = starts.kept(self.state)["ABC-1"]
        self.assertEqual((held["key"], held["waiting"]), ("ABC-13", ["ABC-12"]),
                         "a blocker outside the story: left out")

    def test_a_failed_start_on_a_subtask_that_left_to_do_holds_the_story_no_more(self):
        self.rows(sub("ABC-11", status="In Progress", category="indeterminate"), sub("ABC-12"))
        self.flow()
        self.hold({"ABC-1": dict(running("ABC-11", story="ABC-1")["ABC-1"], state="failed", error="no clone")})
        self.plan()
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_a_done_ticket_in_the_read_counts_as_over(self):
        self.rows(sub("ABC-11", status="Done", category="done"), sub("ABC-12"))
        self.flow()
        self.hold(running("ABC-11", story="ABC-1", state="ended", byYou=True, error="You stopped it"))
        work.step(self.state, "ABC-11", "plan", self.kit_.clock())
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")], "the read holds Done tickets: ABC-11 is over")
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_a_story_whose_subtasks_of_yours_are_done_is_never_planned_as_itself(self):
        self.rows(dict(inside("ABC-1"), parent=None), sub("ABC-12", status="Done", category="done"))
        self.flow()
        self.plan()
        self.assertNotIn("ABC-1", starts.kept(self.state), "it has subtasks, none of them yours and open")

    def test_your_subtask_of_someone_else_s_story_is_never_planned(self):
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": [sub("ABC-12")],
                                                 "family": [dict(inside("ABC-1"), parent=None, assignee="Ana Lopes")]})
        self.flow()
        self.plan()
        self.assertEqual((starts.kept(self.state), self.acts.launched, self.queued()), ({}, [], {}))

    def test_a_start_of_its_that_failed_holds_it_and_is_tried_again_at_the_next_check(self):
        self.flow()
        failed = {"ABC-8": dict(running("ABC-8")["ABC-8"], state="failed", error="no clone of api here",
                                at="2026-10-06T09:30:00Z", auto="plan")}
        self.hold(failed)
        checkround.begin(self.state, "2026-10-06T09:29:00Z")
        self.plan()
        self.assertEqual(self.acts.launched, [], "the same cause would fail ABC-7 too")
        self.assertEqual(self.queued()["ABC-7"]["title"], "Plan waits: the session on ABC-8 could not start. It tries "
                                                          "again at the next check; Start tries now")
        checkround.begin(self.state, "2026-10-06T09:31:00Z")
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")], "the same ticket again")
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "starting")

    def test_your_start_on_it_keeps_the_hold_until_it_starts(self):
        self.flow()
        self.hold({"ABC-8": dict(running("ABC-8")["ABC-8"], state="failed", error="no clone of api here",
                                 at="2026-10-06T09:30:00Z", auto="plan")})
        self.assertEqual(start.start(self.kit_, self.state, lambda config: {}, self.acts, "ABC-8")[0], 200)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["auto"], "plan", "should it fail again, Plan still waits")
        self.assertEqual(self.kit_.lines[-1], f"ABC-8: Start on My tickets: PR Watch starts its session in api "
                                              f"({pick.ONLY})")

    def test_a_retry_someone_is_on_now_holds_plan_no_more(self):
        self.flow()
        self.hold({"ABC-8": dict(running("ABC-8")["ABC-8"], state="failed", error="no clone of api here",
                                 at="2026-10-06T08:30:00Z", auto="plan")})
        claims.claim(self.state, "ABC-8", "a terminal", self.kit_.clock())
        checkround.begin(self.state, "2026-10-06T09:00:00Z")   # a check since it failed: its retry is due
        self.plan()
        self.assertNotIn("auto", starts.kept(self.state)["ABC-8"])
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-7")])

    def test_a_session_that_ended_by_itself_is_resumed_once_not_twice(self):
        self.rows(inside("ABC-8"))
        self.flow()
        self.hold(running("ABC-8", state="ended", error="exited with status 1", crashed=True))
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")])
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["state"], kept["autoResumed"], kept["auto"]),
                         ("starting", "2026-10-06T10:00:00Z", "plan"))
        self.assertEqual(self.kit_.lines, [f"ABC-8: Resume by itself on My tickets: PR Watch starts its session in api "
                                           f"({pick.ONLY})"])
        self.hold({"ABC-8": dict(kept, state="ended", crashed=True, error="exited with status 1")})
        self.plan()
        self.assertEqual(len(self.acts.launched), 1, "a second end is yours to Resume")
        self.assertEqual(start.start(self.kit_, self.state, lambda config: {}, self.acts, "ABC-8")[0], 200)
        self.assertIn("autoResumed", starts.kept(self.state)["ABC-8"], "your Resume keeps the mark: still once")

    def test_a_session_a_restart_of_the_mac_ended_is_resumed_again_once_per_restart(self):
        self.rows(inside("ABC-8"))
        self.flow()
        old = running("ABC-8", state="started", at="2026-10-05T08:00:00Z", autoResumed="2026-10-05T08:30:00Z")
        self.hold(old)
        self.acts.gone = {"s-ABC-8": "its window is gone"}
        restart = datetime(2026, 10, 6, 7, 0, tzinfo=timezone.utc)
        with mock.patch.object(boot, "since", return_value=restart):
            start.sweep(self.kit_, self.state, self.acts)
            self.assertTrue(starts.kept(self.state)["ABC-8"]["bootEnded"])
            self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")], "ended by the restart: resumed again")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertNotIn("bootEnded", kept)
        self.hold({"ABC-8": dict(kept, state="ended", crashed=True, error="its window is gone")})
        with mock.patch.object(boot, "since", return_value=restart):
            start.sweep(self.kit_, self.state, self.acts)
            self.plan()
        self.assertEqual(len(self.acts.launched), 1, "a crash in the same boot keeps the once rule")

    def test_a_crash_with_no_restart_between_keeps_the_once_rule(self):
        self.rows(inside("ABC-8"))
        self.flow()
        self.hold(running("ABC-8", state="started", at="2026-10-06T09:00:00Z", autoResumed="2026-10-05T08:30:00Z"))
        self.acts.gone = {"s-ABC-8": "its window is gone"}
        with mock.patch.object(boot, "since", return_value=datetime(2026, 10, 6, 7, 0, tzinfo=timezone.utc)):
            start.sweep(self.kit_, self.state, self.acts)
            self.plan()
        self.assertEqual(self.acts.launched, [])

    def test_a_session_you_stopped_or_that_merged_is_not_resumed(self):
        self.rows(inside("ABC-7"), inside("ABC-8"))
        self.flow(at_once=4)
        self.hold({**running("ABC-7", state="ended", error="stopped", byYou=True, crashed=True),
                   **running("ABC-8", state="ended", error="its PR merged")})
        self.plan()
        self.assertEqual(self.acts.launched, [])

    def test_a_session_that_ended_waits_for_a_free_place_while_before_its_pr(self):
        self.rows(inside("ABC-7"), inside("ABC-8"))
        self.flow()
        self.hold({**running("ABC-7"), **running("ABC-8", state="ended", error="exited", crashed=True)})
        self.plan()
        self.assertEqual(self.acts.launched, [], "ABC-7 holds the one place")
        self.assertNotIn("autoResumed", starts.kept(self.state)["ABC-8"], "not marked: it is tried at the next check")
        work.step(self.state, "ABC-7", "pr", self.kit_.clock())
        self.plan()
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8")])

    def test_the_rows_say_queued_1st_with_no_start(self):
        self.rows(inside("ABC-6"), inside("ABC-7"), inside("ABC-8"))
        self.flow(at_once=2)
        self.hold(running("ABC-6"))
        found = self.queued()
        self.assertEqual({key: said["text"] for key, said in found.items()},
                         {"ABC-7": "Queued · 1st", "ABC-8": "Queued · 2nd"})
        self.assertEqual((found["ABC-8"]["tone"], found["ABC-8"]["title"]),
                         ("", "PR Watch plans it when a session is free (Sessions at once: 2)"))
        self.flow(plan_on=False)
        self.assertEqual(self.queued(), {})
        self.flow()
        shown = api.answer(self.kit_, self.state, lambda config: {}, self.acts)
        line = next(one for group in shown["groups"] for one in group["rows"] if one["key"] == "ABC-8")
        self.assertEqual((line["now"]["text"], line["button"]), ("Queued · 2nd", None))


if __name__ == "__main__":
    unittest.main()
