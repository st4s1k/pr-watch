"""A ticket's states (states.py, shadow.py, statepage.py): the tables of the story's session and each ticket's step, the
moves read from today's files and logged in state-machine.log ("would refuse" for a move the table has no row for,
nothing refused yet), and the docs page and its picture drawn from the tables. A temporary state folder; seconds."""
import os
import re
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, statecheck, statemachine  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, claims, finish, prs, prstates, read, shadow, statelayout, statepage, states, starts, work  # noqa: E402
from tickets.tests.startfixtures import FakeActs, row  # noqa: E402

T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)
PAGE = os.path.join(REPO, statepage.PAGE)
PICTURE = os.path.join(REPO, statepage.PICTURE)


class Moves(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-ticketstates-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.kit = Kit()
        self.addCleanup(self.kit.close)

    def log(self):
        try:
            with open(os.path.join(self.state, statemachine.LOG)) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def steps(self, *names):
        for number, name in enumerate(names):
            api.step(self.state, "ABC-11", name, T0 + timedelta(minutes=number))

    def test_a_ticket_moved_from_build_to_read_by_hand_is_logged_would_refuse(self):
        self.steps("read", "plan", "planned", "build")
        record = os.path.join(work.folder(self.state, "ABC-11"), work.RECORD)
        files.write_json(record, dict(files.read_json(record), step="read"))
        shadow.follow(self.kit, self.state)
        refused = [line for line in self.log() if "would refuse" in line]
        self.assertEqual(len(refused), 1, self.log())
        self.assertIn("step ABC-11: build → read by check", refused[0])
        self.assertTrue(refused[0].endswith("no row from build to read"), refused[0])

    def test_a_normal_start_to_pr_logs_no_would_refuse(self):
        story, was = "ABC-11", {"key": "ABC-11", "state": "starting"}
        starts.claim(self.state, story, was)
        starts.settle(self.state, story, was, dict(was, state="started", session="s-11"))
        self.steps("read", "plan", "planned", "build", "test", "pr")
        shadow.follow(self.kit, self.state)
        self.assertEqual([line for line in self.log() if "would refuse" in line], [])
        self.assertTrue(any("session ABC-11: starting → running by app" in line for line in self.log()), self.log())
        self.assertTrue(any("step ABC-11: test → pr by session" in line for line in self.log()), self.log())

    def test_a_claim_is_logged_as_left_and_let_go_as_back_on_it(self):
        self.steps("read", "plan")
        api.claim(self.state, "ABC-11", "me", T0)
        api.unclaim(self.state, "ABC-11")
        self.assertEqual([line for line in self.log() if "would refuse" in line], [])
        self.assertTrue(any("plan → left by you" in line for line in self.log()), self.log())
        self.assertTrue(any("left → plan by you" in line for line in self.log()), self.log())

    def refused(self):
        return [line for line in self.log() if "would refuse" in line]

    def test_a_sessions_done_from_pr_goes_through_finishing_and_is_not_refused(self):
        """Seen on API-4664: `step done` at pr was refused (no row), nothing kept, the ticket stayed in PR open."""
        self.steps("read", "plan", "planned", "build", "test", "pr", "done")
        kept = files.read_json(states.path(self.state))["step"]["ABC-11"]
        self.assertEqual(kept["state"], "done")
        self.assertEqual([(one["from"], one["to"]) for one in kept["moves"][-2:]], [("pr", "finishing"), ("finishing", "done")])
        self.assertEqual([line for line in self.log() if "refused" in line], [])

    def test_a_claim_of_the_story_leaves_a_done_subtask_done(self):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        files.write_json(finish.path(self.state), {"ABC-11": {"story": "ABC-11", "merged": {"number": 1}}})
        shadow.follow(self.kit, self.state)
        self.steps("done")
        api.claim(self.state, "ABC-11", "me", T0)
        api.unclaim(self.state, "ABC-11")
        self.assertEqual(self.refused(), [])
        self.assertFalse([line for line in self.log() if "→ left" in line])

    def test_a_session_that_goes_on_after_a_stop_is_back_on_it_not_refused(self):
        self.steps("read", "plan", "planned", "build", "test")
        work.stop(self.state, "ABC-11", "reassigned", T0)
        shadow.ticket(self.state, "ABC-11", "check")
        self.steps("pr")
        self.assertEqual(self.refused(), [])
        self.assertTrue(any("test → left by check" in line for line in self.log()), self.log())
        self.assertTrue(any("left → pr by session" in line for line in self.log()), self.log())

    def test_a_session_that_moved_to_another_repo_starts_over_without_a_refusal(self):
        self.steps("read", "plan", "planned", "build")
        shadow.after("session", self.state, "ABC-11", work.moved, self.state, "ABC-11")   # api.move_repo's door
        self.steps("read")
        self.assertEqual(self.refused(), [])

    def test_a_start_that_was_stopped_while_starting_is_ended_without_a_refusal(self):
        story, was = "ABC-11", {"key": "ABC-11", "state": "starting"}
        starts.claim(self.state, story, was)
        starts.settle(self.state, story, was, dict(was, state="ended"))
        self.assertEqual(self.refused(), [])

    def test_the_next_subtask_gets_its_own_session_entry_and_the_one_before_ends(self):
        first, second = {"key": "ABC-11", "state": "starting"}, {"key": "ABC-12", "state": "starting"}
        starts.claim(self.state, "ABC-1", first)
        running = dict(first, state="started")
        starts.settle(self.state, "ABC-1", first, running)
        starts.settle(self.state, "ABC-1", running, second)
        kept = files.read_json(states.path(self.state))["session"]
        self.assertEqual((kept["ABC-11"]["state"], kept["ABC-11"]["moves"][-1]["by"]), ("ended", "app"))
        self.assertEqual(kept["ABC-12"]["state"], "starting")
        self.assertNotIn("ABC-1", kept)
        self.assertEqual(self.refused(), [])

    def test_a_subtask_planning_when_the_storys_session_takes_a_sibling_waits_for_it(self):
        self.steps("read", "plan")
        first, second = {"key": "ABC-11", "state": "starting"}, {"key": "ABC-12", "state": "starting"}
        starts.claim(self.state, "ABC-1", first)
        running = dict(first, state="started")
        starts.settle(self.state, "ABC-1", first, running)
        starts.settle(self.state, "ABC-1", running, second)
        entry = states.step_entry(self.state, "ABC-11")
        self.assertEqual((entry["state"], entry["waitsFor"]), ("waits", "ABC-12"))
        self.assertEqual(statemachine.label(states.STEP, "waits"), "Waits for a subtask")
        self.assertEqual(states.STEP.limits["waits"], statemachine.LONG)
        shadow.follow(self.kit, self.state)
        self.assertEqual(states.step_entry(self.state, "ABC-11")["state"], "waits")
        self.assertEqual(self.refused(), [])

    def test_a_waiting_subtask_plans_again_once_the_siblings_pr_is_open(self):
        self.steps("read", "plan")
        states.seen(self.state, states.STEP, "ABC-11", "waits", states.BY_APP, extra={"waitsFor": "ABC-12"})
        files.write_json(finish.path(self.state), {"ABC-12": {"story": "ABC-1", "pr": 7}})
        shadow.follow(self.kit, self.state)
        self.assertEqual(states.step_entry(self.state, "ABC-11")["state"], "plan")
        self.assertEqual(self.refused(), [])

    def test_a_waiting_subtask_you_claim_is_not_yours(self):
        self.steps("read", "plan")
        states.seen(self.state, states.STEP, "ABC-11", "waits", states.BY_APP, extra={"waitsFor": "ABC-12"})
        api.claim(self.state, "ABC-11", "me", T0)
        self.assertEqual(states.step_entry(self.state, "ABC-11")["state"], "left")
        self.assertEqual(self.refused(), [])

    def test_follow_forgets_a_storys_entry_from_before_step_3(self):
        states.seen(self.state, states.SESSION, "ABC-1", "running", statemachine.CHECK)
        files.write_json(starts.path(self.state), {"ABC-1": {"key": "ABC-11", "state": "started"}})
        shadow.follow(self.kit, self.state)
        kept = files.read_json(states.path(self.state))["session"]
        self.assertNotIn("state", kept["ABC-1"])
        self.assertEqual(kept["ABC-11"]["state"], "running")

    def test_a_step_after_a_late_finish_is_not_refused(self):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        files.write_json(finish.path(self.state), {"ABC-11": {"story": "ABC-11", "over": True}})
        shadow.follow(self.kit, self.state)
        self.steps("done")
        self.assertEqual(self.refused(), [])

    def test_a_claim_of_a_story_leaves_a_finishing_or_closed_pr_as_it_is(self):
        self.steps("read", "plan", "planned", "build", "test", "pr")
        files.write_json(finish.path(self.state), {"ABC-11": {"story": "ABC-11", "merged": {"number": 1}}})
        shadow.follow(self.kit, self.state)
        api.claim(self.state, "ABC-11", "me", T0)
        files.write_json(finish.path(self.state), {"ABC-11": {"story": "ABC-11", "over": True}})
        shadow.follow(self.kit, self.state)
        api.unclaim(self.state, "ABC-11")
        self.assertEqual(self.refused(), [], self.log())
        self.assertFalse([line for line in self.log() if "→ left" in line])

    def test_the_door_keeps_the_result_and_the_error_of_the_call_it_follows(self):
        api.claim(self.state, "ABC-11", "me", T0)
        with self.assertRaises(claims.Claimed):
            api.step(self.state, "ABC-11", "read", T0)
        self.assertEqual(self.refused(), [])

    def test_a_failure_of_the_log_never_breaks_the_session(self):
        self.steps("read")
        shutil.rmtree(self.state)                       # the folder is gone: nothing raises
        shadow.ticket(self.state, "ABC-11", "check")


class Derived(unittest.TestCase):

    def test_derive_step(self):
        derive = states.derive_step
        self.assertIsNone(derive({}, {}, False))
        self.assertIsNone(derive({}, {}, True))
        self.assertEqual(derive({"step": "build"}, {}, False), "build")
        self.assertEqual(derive({"step": "build"}, {}, True), "left")
        self.assertEqual(derive({"step": "build", "stopped": "reassigned"}, {}, False), "left")
        self.assertEqual(derive({"step": "pr"}, {"merged": {"number": 1}}, False), "finishing")
        self.assertEqual(derive({"step": "pr"}, {"merged": {"number": 1}, "over": True}, False), "over")
        self.assertEqual(derive({"step": "pr"}, {"over": True}, False), "over")
        self.assertEqual(derive({"step": "done"}, {"merged": {"number": 1}, "over": True}, False), "done")
        self.assertEqual(derive({}, {"merged": {"number": 1}}, False), "finishing")
        self.assertEqual(derive({"step": "pr"}, {"merged": {"number": 1}}, True), "finishing")
        self.assertEqual(derive({"step": "pr"}, {"over": True}, True), "over")

    def test_a_done_ticket_stays_done_when_claimed_and_work_after_the_pr_ignores_its_entry(self):
        self.assertEqual(states.derive_step({"step": "done"}, {}, True), "done")
        self.assertEqual(states.derive_step({"step": "build"}, {"over": True}, False), "build")

    def test_a_session_record_maps_to_the_session_table(self):
        mapped = {name: states.session_state({"state": name}) for name in ("starting", "started", "failed", "ended")}
        self.assertEqual(mapped, {"starting": "starting", "started": "running", "failed": "stopped",
                                  "ended": "ended"})
        self.assertIsNone(states.session_state({}))


    def test_a_working_ticket_done_in_the_kept_read_is_left(self):
        derive = states.derive_step
        self.assertEqual(derive({"step": "build"}, {}, False, done=True), "left")
        self.assertEqual(derive({"step": "build"}, {}, False, done=False), "build")
        self.assertEqual(derive({"step": "pr"}, {}, False, done=True), "done", "Jira closed it: the check moves it on")
        self.assertEqual(derive({"step": "pr"}, {}, False, done=False), "pr")
        self.assertEqual(derive({"step": "pr"}, {"delivered": {"merged": [5]}}, False), "done")
        owed = {"merged": {"number": 5}, "delivered": {"merged": [5]}}
        self.assertEqual(derive({"step": "pr"}, owed, False), "finishing", "its session still finishes the delivery")
        self.assertEqual(derive({"step": "done"}, owed, False), "done")


class Delivered(unittest.TestCase):

    def test_a_story_with_every_subtask_done_and_every_entry_merged_or_over_is_done_with_its_numbers(self):
        """Seen on API-4664: one subtask left with its PR merged, one closed in Jira with no PR: the story stayed at pr."""
        kit = Kit(answers={("pr", "list"): []})
        self.addCleanup(kit.close)
        state, at = kit.state_dir, kit.clock()
        rows = [row("ABC-1", parent="EPIC-1"), *[row(key, "Closed", "done", subtask=True)
                                                   for key in ("ABC-11", "ABC-12", "ABC-13")]]
        files.write_json(read.path(state), {"at": "2026-10-09T13:00:00Z", "site": "https://acme.atlassian.net", "rows": rows})
        files.write_json(starts.path(state), {"ABC-1": {"key": "ABC-1", "repo": "api", "state": "started", "session": "s-1",
                                                         "subtasks": ["ABC-11", "ABC-12", "ABC-13"]}})
        work.step(state, "ABC-1", "pr", at)
        merged = {"number": 5, "sha": "", "at": "2026-10-09T13:00:00Z"}
        files.write_json(finish.path(state), {
            "ABC-11": {"story": "ABC-1", "repo": "api", "since": "", "merged": merged},
            "ABC-12": {"story": "ABC-1", "repo": "api", "since": "", "back": True, "over": True, "pr": 6},
            "ABC-13": {"story": "ABC-1", "repo": "api", "since": "", "over": True, "pr": 7, "closed": True}})
        finish.follow(kit, state, lambda config: {}, FakeActs(), prs.Reads(kit))
        shadow.follow(kit, state)
        kept = files.read_json(states.path(state))["step"]["ABC-1"]
        self.assertEqual((kept["state"], kept["delivered"]), ("done", {"merged": [5, 6], "closed": [7]}))
        self.assertEqual(states.step_entry(state, "ABC-1")["state"], "done")

    def test_delivered_is_kept_when_the_session_said_done_before_jira_did(self):
        kit = Kit()
        self.addCleanup(kit.close)
        state = kit.state_dir
        work.step(state, "ABC-1", "pr", kit.clock())
        files.write_json(finish.path(state), {"ABC-1": {"story": "ABC-1", "over": True}})
        work.step(state, "ABC-1", "done", kit.clock())
        shadow.ticket(state, "ABC-1", "check")
        self.assertNotIn("delivered", states.step_entry(state, "ABC-1"))
        files.write_json(finish.path(state), {"ABC-1": {"story": "ABC-1", "delivered": {"merged": [5], "closed": []}}})
        shadow.ticket(state, "ABC-1", "check")
        self.assertEqual(states.step_entry(state, "ABC-1")["delivered"], {"merged": [5], "closed": []})
        self.assertEqual(len(states.step_entry(state, "ABC-1")["moves"]), 1, "kept, not moved again")

    def test_a_subtask_its_session_said_done_with_no_entry_does_not_hold_the_story(self):
        kit = Kit(answers={("pr", "list"): []})
        self.addCleanup(kit.close)
        state = kit.state_dir
        rows = [row("ABC-1", parent="EPIC-1"), *[row(key, "Closed", "done", subtask=True) for key in ("ABC-11", "ABC-12")]]
        files.write_json(read.path(state), {"at": "2026-10-09T13:00:00Z", "site": "https://acme.atlassian.net", "rows": rows})
        files.write_json(starts.path(state), {"ABC-1": {"key": "ABC-1", "repo": "api", "state": "started",
                                                         "session": "s-1", "subtasks": ["ABC-11", "ABC-12"]}})
        files.write_json(finish.path(state), {"ABC-11": {"story": "ABC-1", "repo": "api", "since": "",
                                                          "merged": {"number": 5, "sha": "", "at": "2026-10-09T13:00:00Z"}}})
        work.step(state, "ABC-12", "done", kit.clock())
        finish.follow(kit, state, lambda config: {}, FakeActs(), prs.Reads(kit))
        self.assertEqual(finish.kept(state)["ABC-1"]["delivered"], {"merged": [5], "closed": []})


class Page(unittest.TestCase):

    def read(self, path):
        with open(path, encoding="utf-8") as source:
            return source.read()

    def test_the_committed_page_and_picture_are_the_ones_the_tables_draw(self):
        self.assertEqual(self.read(PAGE), statepage.page())
        self.assertEqual(self.read(PICTURE), statepage.picture())

    def test_the_page_links_back_shows_the_picture_and_says_what_is_logged(self):
        text = statepage.page()
        self.assertIn("[How it works](../README.md)", text.splitlines()[2])
        self.assertIn("[README](../../../README.md)", text.splitlines()[2])
        self.assertIn("](states.svg)", text)
        self.assertIn("state-machine.log", text)
        self.assertNotIn("mermaid", text)

    def test_the_owners_table_says_each_states_limit(self):
        text = statepage.page()
        self.assertIn("| PR | Pushing | app · one commit | 55 min |", text)
        self.assertIn("| Ticket's step | Finishing | build session · delivery | 2 h |", text)
        self.assertIn("| PR | Merged | ticket goes to Finishing | none |", text)

    def test_every_state_has_its_place_and_nothing_crosses_a_box(self):
        self.assertEqual(statecheck.check(statelayout.PARTS), [])

    def test_the_picture_has_an_arrow_for_every_move_and_a_move_for_every_arrow(self):
        text = statepage.picture()
        for name, table, _ in statelayout.PARTS:
            drawn = sorted(pair for part, moves in re.findall(r'data-part="([^"]+)" data-moves="([^"]*)"', text)
                           if part == name for pair in moves.replace("&gt;", ">").split(";"))
            wanted = sorted(f"{frm or ''}>{to}" for frm, to, _ in statemachine.moves(table))
            self.assertEqual(drawn, wanted, name)

    def test_every_state_of_each_table_is_a_box_of_the_picture(self):
        text = statepage.picture()
        for name, table, _ in statelayout.PARTS:
            for state in statemachine.states(table):
                self.assertIn(f'data-state="{name}:{state}"', text)

    def test_the_pr_table_is_drawn_inside_the_step_pr(self):
        self.assertTrue(statelayout.STEP.boxes["pr"].frame)
        for box in statelayout.PR.boxes.values():
            pr = statelayout.STEP.boxes["pr"]
            self.assertTrue(pr.x <= box.x and box.x + box.w <= pr.x + pr.w and pr.y <= box.y
                            and box.y + box.h <= pr.y + pr.h)
        self.assertIn("Merged", statemachine.states(prstates.PR))


if __name__ == "__main__":
    unittest.main()
