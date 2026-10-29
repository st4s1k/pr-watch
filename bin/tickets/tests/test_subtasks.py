"""A story's subtasks, one at a time (subtasks.py, order.py, prs.py, api.follow()): the waiting ones in order, blockers
first, then Jira's rank; the story's next subtask starts once the PR before it is open, merged or closed, or the
ticket left you, in a new session after the one before ends; while that PR is open its start names its branch, the
base when Jira links them; one that may not start any more drops out with why; no PR yet (its session still builds)
or GitHub down keep them waiting; nothing without a Jira login. On the test kit, with fake acts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, claims, finish, order, pick, prs, read, starts, states, work  # noqa: E402
from test_flow import FakeFacts  # noqa: E402
from tickets.tests.startfixtures import REPOS, SITE, FakeActs, refs, row  # noqa: E402

HELD = {"key": "ABC-11", "title": "ABC-11's title", "repo": "api", "why": pick.ONLY, "state": "started",
        "at": "2026-10-06T09:00:00Z", "session": "s-11", "tmux": "pr-watch+dev-api-ABC-1", "build": "x",
        "moved": "Moved to In Progress", "waiting": ["ABC-13", "ABC-12"]}
S42 = {"id": 42, "name": "Sprint 42", "state": "active", "end": "2026-10-14T15:00:00Z"}
STORY = row("ABC-1", parent="EPIC-1")                  # the story, yours
LIST = ("pr", "list")                                  # the fake GitHub's answer to the merge look
ENDED = "ABC-11: PR #201 merged: PR Watch's session on it ended"   # mergedend.py, once nothing of yours comes next


def sub(key, blocked=(), status="To Do", category="new", depends=()):
    return dict(row(key, status, category, parent="ABC-1", subtask=True), blockedBy=list(blocked),
                dependsOn=list(depends))


def pr(number, state, branch):
    return {"number": number, "state": state, "headRefName": branch}


class Order(unittest.TestCase):

    def test_blockers_first_then_jira_s_rank(self):
        rows = [sub("ABC-11"), sub("ABC-12", blocked=["ABC-14"]), sub("ABC-13"), sub("ABC-14")]
        self.assertEqual(order.ordered(["ABC-13", "ABC-12", "ABC-14"], rows), ["ABC-13", "ABC-14", "ABC-12"])
        self.assertEqual(order.ordered(["ABC-12", "ABC-13"], rows), ["ABC-12", "ABC-13"], "a blocker that does not wait")

    def test_one_it_depends_on_goes_first_as_a_blocker_does(self):
        rows = [sub("ABC-12", depends=["ABC-13"]), sub("ABC-13")]
        self.assertEqual(order.ordered(["ABC-12", "ABC-13"], rows), ["ABC-13", "ABC-12"])

    def test_a_loop_of_blocks_goes_by_rank_and_an_unknown_key_last(self):
        rows = [sub("ABC-12", blocked=["ABC-13"]), sub("ABC-13", blocked=["ABC-12"])]
        self.assertEqual(order.ordered(["ABC-9", "ABC-13", "ABC-12", "ABC-13"], rows), ["ABC-12", "ABC-13", "ABC-9"])


class MergeLook(unittest.TestCase):

    def look(self, answer):
        kit = Kit(answers={LIST: answer})
        self.addCleanup(kit.close)
        return prs.over(prs.newest(kit, REPOS[0], "ABC-11")), kit

    def test_the_newest_pr_whose_branch_names_the_key(self):
        found, kit = self.look([pr(7, "MERGED", "abc-11-void"), pr(9, "CLOSED", "feature/ABC-11-again"),
                                pr(12, "MERGED", "ABC-110-other"), pr(13, "OPEN", "main")])
        self.assertEqual(found, {"number": 9, "state": "closed"})
        self.assertEqual(kit.github.calls[0][1][:4], ("pr", "list", "-R", "acme/api"))
        self.assertIn("@me", kit.github.calls[0][1], "your PRs only")

    def test_the_newest_one_open_is_found_with_its_branch(self):
        kit = Kit(answers={LIST: [pr(7, "MERGED", "abc-11-a"), pr(8, "OPEN", "feature/ABC-11-b")]})
        self.addCleanup(kit.close)
        self.assertEqual(prs.newest(kit, REPOS[0], "ABC-11"), {"number": 8, "state": "open",
                                                               "branch": "feature/ABC-11-b"})

    def test_open_none_or_github_down_say_nothing_yet(self):
        self.assertIsNone(self.look([pr(7, "MERGED", "abc-11-a"), pr(8, "OPEN", "abc-11-b")])[0], "the newest is open")
        self.assertIsNone(self.look([pr(7, "MERGED", "abc-12")])[0], "none names the key")
        self.assertIsNone(self.look(RuntimeError("gh pr list: HTTP 502"))[0])


    def test_a_pr_opened_before_its_step_pr_is_an_old_one(self):
        kit = Kit(answers={LIST: [dict(pr(150, "MERGED", "abc-11-void"), createdAt="2026-09-20T09:00:00Z")]})
        self.addCleanup(kit.close)
        self.assertIsNone(prs.newest(kit, REPOS[0], "ABC-11", "2026-10-06T10:00:00Z"), "a reopened ticket's old PR")
        self.assertEqual(prs.over(prs.newest(kit, REPOS[0], "ABC-11", "2026-09-20T09:30:00Z")),
                         {"number": 150, "state": "merged"}, "within the hour the Mac's clock may be off")
        self.assertIn("createdAt", kit.github.calls[0][1][-3])


NO_MOVES = {point: {"status": "—"} for point in ("start", "pr", "merge", "story")}   # these tests are not Jira moves


class Next(unittest.TestCase):

    def kit(self, answer, rows=None, held=None, finish=False):
        """finish: Finish in Jira on (finish.py); off here, so a merged ticket's session is not kept for its delivery."""
        rows = [STORY, *(rows or [sub("ABC-11"), sub("ABC-12"), sub("ABC-13")])]
        kit = Kit(config={"jira_site": SITE, "repos": REPOS[:1], "tickets": {"finish_in_jira": finish, "jira_moves": NO_MOVES}},
                  answers={LIST: answer, ("api", "graphql"): refs()})
        self.addCleanup(kit.close)
        self.state, self.acts = kit.state_dir, FakeActs()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": rows})
        files.write_json(starts.path(self.state), {"ABC-1": held or HELD})
        work.step(self.state, "ABC-11", "pr", kit.clock())
        return kit

    def follow(self, kit, on=None, hours=True):
        api.follow(kit, self.state, lambda config: on or {}, self.acts, FakeFacts(hours))

    def test_once_its_pr_merged_the_next_in_order_starts_in_a_new_session(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")])
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual(kept, {"key": "ABC-12", "title": "ABC-12's title", "repo": "api", "why": pick.ONLY,
                                "state": "starting", "at": "2026-10-06T10:00:00Z", "after": "ABC-11",
                                "waiting": ["ABC-13"]}, "Jira's rank: ABC-12 first; nothing of ABC-11's build")
        self.assertEqual(self.acts.closed, [("s-11", "ABC-11: its PR #201 merged; ABC-12 is next")])
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])
        self.assertEqual(kit.lines[-1], "ABC-12: ABC-11: its PR #201 merged, so PR Watch's session on ABC-1 takes it, "
                                        f"in api ({pick.ONLY})")

    def test_the_next_subtask_keeps_the_storys_fully_automatic_and_its_prs(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], held=dict(HELD, full=True, prs=["api#201"]))
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["full"], kept["prs"]), ("ABC-12", True, ["api#201"]))

    def test_the_next_subtask_waits_for_done_after_the_merge(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], finish=True)
        files.write_json(finish.path(self.state), {"ABC-11": {"story": "ABC-1", "repo": "api", "since": "",
                                                                "merged": {"number": 201, "sha": "", "at": "x"},
                                                                "told": "2026-10-06T10:00:00Z"}})
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"], HELD, "its session finishes the delivery first")
        self.assertEqual(self.acts.closed, [])
        work.step(self.state, "ABC-11", work.DONE, kit.clock())
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")

    def test_one_my_tickets_plan_put_in_line_says_so_when_it_starts(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], held=dict(HELD, byPlan=["ABC-12", "ABC-13"]))
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["auto"], kept["waiting"], kept["byPlan"]),
                         ("ABC-12", "plan", ["ABC-13"], ["ABC-13"]))

    def test_a_closed_pr_or_a_ticket_that_left_you_lets_the_next_go_too(self):
        kit = self.kit([pr(201, "CLOSED", "abc-11-void")])
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")
        kit = self.kit([], held=dict(HELD, state="ended"))
        work.stop(self.state, "ABC-11", "moved to Done", kit.clock())
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-12")
        self.assertEqual(self.acts.closed, [], "its session had ended: nothing to close")
        self.assertEqual([call[1][:2] for call in kit.github.calls if call[1][:2] == LIST], [LIST],
                         "the next goes without a look; the one look is finish.py's read back of the ticket that left")

    def test_with_its_pr_open_the_next_starts_based_on_its_branch_when_it_depends_on_it(self):
        kit = self.kit([pr(201, "OPEN", "abc-11-void")],
                       rows=[sub("ABC-11"), sub("ABC-12", depends=["ABC-11"]), sub("ABC-13")])
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["after"], kept["afterPr"], kept["waiting"]),
                         ("ABC-12", "ABC-11", {"number": 201, "branch": "abc-11-void", "linked": True}, ["ABC-13"]))
        self.assertEqual(self.acts.closed, [("s-11", "ABC-11: its PR #201 is open; ABC-12 is next")],
                         "one session at a time per story")
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])
        self.assertEqual(kit.lines[-1], "ABC-12: ABC-11: its PR #201 is open, so PR Watch's session on ABC-1 takes "
                                        f"it, in api ({pick.ONLY})")

    def test_with_its_pr_open_one_jira_does_not_link_to_it_is_left_to_its_session_s_base(self):
        kit = self.kit([pr(201, "OPEN", "abc-11-void")], rows=[sub("ABC-11"), sub("ABC-12"), sub("ABC-13")],
                       held=dict(HELD, waiting=["ABC-13"]))
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["afterPr"]), ("ABC-13", {"number": 201, "branch": "abc-11-void",
                                                                     "linked": False}))

    def test_a_pr_still_open_is_asked_again_at_each_check_while_nothing_may_start(self):
        kit = self.kit([pr(201, "OPEN", "abc-11-void")], rows=[sub("ABC-11"), dict(sub("ABC-12"), sprint=S42)],
                       held={name: value for name, value in HELD.items() if name != "waiting"})
        claims.claim(self.state, "ABC-12", "a terminal", kit.clock())
        self.follow(kit)
        self.follow(kit)
        self.assertEqual(self.acts.launched, [], "you claimed it")
        self.assertNotIn("over", starts.kept(self.state)["ABC-1"], "it may merge meanwhile")
        self.assertEqual(len([call for call in kit.github.calls if call[1][:2] == LIST]), 2)
        kit.github.answers[LIST] = [pr(201, "MERGED", "abc-11-void")]
        claims.unclaim(self.state, "ABC-12")
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], "afterPr" in kept), ("ABC-12", False), "merged since: its base is main")

    def test_no_pr_yet_or_github_down_keep_them_waiting(self):
        for answer in ([], RuntimeError("gh pr list: HTTP 502")):
            kit = self.kit(answer)
            self.follow(kit)
            self.assertEqual(starts.kept(self.state)["ABC-1"], HELD, answer)
        kit = self.kit([pr(201, "MERGED", "abc-11-void")])
        work.step(self.state, "ABC-11", "test", kit.clock())
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"], HELD, "its session still builds, no draft PR yet: no look")
        self.assertEqual(self.acts.launched, [])

    def test_one_that_may_not_start_drops_out_with_why(self):
        rows = [sub("ABC-11"), sub("ABC-12", status="In Review", category="indeterminate"), sub("ABC-14"),
                sub("ABC-15")]
        merged = dict(pr(201, "MERGED", "abc-11-void"), mergedAt="2026-10-06T09:55:00Z")   # its stay-open time runs
        kit = self.kit([merged], rows, held=dict(HELD, waiting=["ABC-12", "ABC-13", "ABC-14", "ABC-15"]))
        claims.claim(self.state, "ABC-14", "a terminal", kit.clock())
        self.follow(kit, on={"ABC-15": {"session": "abc-15 notes"}})
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual(kept, {name: value for name, value in HELD.items() if name != "waiting"},
                         "none could start: the story keeps its ticket, nothing waits")
        self.assertEqual(self.acts.launched, [])
        self.assertEqual(sorted(kit.lines), [
            "ABC-12: no longer waits for PR Watch's session on ABC-1: not in To Do: it is In Review",
            "ABC-13: no longer waits for PR Watch's session on ABC-1: no longer among your open tickets",
            "ABC-14: no longer waits for PR Watch's session on ABC-1: You claimed it",
            "ABC-15: no longer waits for PR Watch's session on ABC-1: Your session is on it"])

    def test_your_session_on_the_next_keeps_it_off_and_the_one_after_starts(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")])
        self.follow(kit, on={"ABC-12": {"session": "abc-12 notes"}})
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], "waiting" in kept), ("ABC-13", False))
        self.assertEqual(kit.lines[0], "ABC-12: no longer waits for PR Watch's session on ABC-1: Your session is on it")

    def left_at_plan(self, answer, needed=None, claimed=False):
        """ABC-12 left at its plan with no session (the story's session took ABC-11 first), needing ABC-11."""
        alone = {name: value for name, value in HELD.items() if name != "waiting"}
        rows = [needed or sub("ABC-11"), sub("ABC-12", status="In Progress", category="indeterminate", depends=["ABC-11"])]
        kit = self.kit(answer, rows=rows, held=alone)
        states.seen(self.state, states.STEP, "ABC-12", "plan", states.BY_SESSION)
        if claimed:
            claims.claim(self.state, "ABC-12", "a terminal", kit.clock())
        return kit

    def test_a_subtask_left_at_plan_starts_once_the_one_it_needs_is_merged(self):
        kit = self.left_at_plan([pr(201, "MERGED", "abc-11-void")], needed=sub("ABC-11", "Done", "done"))
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["after"]), ("ABC-12", "ABC-11"))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])

    def test_a_subtask_left_at_plan_waits_while_the_one_it_needs_is_open(self):
        kit = self.left_at_plan([pr(201, "OPEN", "abc-11-void")])
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-11")
        self.assertEqual((self.acts.launched, kit.lines), ([], []))

    def test_a_subtask_left_at_plan_you_claimed_gets_nothing(self):
        kit = self.left_at_plan([pr(201, "MERGED", "abc-11-void")], needed=sub("ABC-11", "Done", "done"), claimed=True)
        self.follow(kit)
        self.assertEqual(self.acts.launched, [])

    def test_one_assigned_to_you_since_is_taken_after_yours(self):
        kit = self.kit([], held={name: value for name, value in HELD.items() if name != "waiting"})
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["key"], "ABC-11", "no PR yet: yours goes on")
        work.step(self.state, "ABC-11", "pr", kit.clock())
        kit.github.answers[LIST] = [pr(201, "MERGED", "abc-11-void")]
        files.write_json(read.path(self.state), dict(read.kept(self.state), rows=[STORY, sub("ABC-11"),
                                                                                  dict(sub("ABC-12"), sprint=S42)]))
        before = starts.kept(self.state)["ABC-1"]
        self.follow(kit, hours=False)
        self.assertEqual((starts.kept(self.state)["ABC-1"], self.acts.launched), (before, []),
                         "outside the working hours it waits")
        self.follow(kit)                                  # ABC-12 was a teammate's: now yours
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], kept["after"], "waiting" in kept), ("ABC-12", "ABC-11", False))
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])

    def test_one_assigned_to_you_since_waits_for_its_sprint_and_github_is_asked_once(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], rows=[sub("ABC-11"), sub("ABC-12")],
                       held={name: value for name, value in HELD.items() if name != "waiting"})
        self.follow(kit)
        self.follow(kit)
        self.assertEqual((self.acts.launched, self.acts.closed), ([], []), "in the backlog: no sprint yet, it waits")
        files.write_json(read.path(self.state), dict(read.kept(self.state), rows=[STORY, sub("ABC-11"),
                                                                                  dict(sub("ABC-12"), sprint=S42)]))
        claims.claim(self.state, "ABC-12", "a terminal", kit.clock())
        self.follow(kit)
        self.follow(kit)
        self.assertEqual(self.acts.launched, [], "you claimed it")
        self.assertEqual(len([call for call in kit.github.calls if call[1][:2] == LIST]), 2,
                         "a backlog one asked GitHub nothing; ABC-11's merge, once found, is kept: by finish.py, "
                         "whatever its switch (Jira moves follow it), and by subtasks.py")
        claims.unclaim(self.state, "ABC-12")
        self.follow(kit)
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])
        self.assertEqual(len([call for call in kit.github.calls if call[1][:2] == LIST]), 2,
                         "its PR merged: kept, never asked again")

    def test_when_none_that_waited_may_start_its_session_ends_and_github_is_asked_once(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], rows=[sub("ABC-11"),
                       sub("ABC-12", status="In Review", category="indeterminate")])
        self.follow(kit)
        self.assertEqual(starts.kept(self.state)["ABC-1"]["state"], "ended")
        self.assertEqual(self.acts.closed, [("s-11", "its PR #201 merged")])
        self.assertEqual(kit.lines[-1], ENDED)
        self.assertEqual(len([call for call in kit.github.calls if call[1][:2] == LIST]), 1,
                         "subtasks.py's look is the one mergedend.py reads")

    def test_a_story_not_read_yet_keeps_its_session_only_while_one_of_yours_may_come(self):
        alone = {name: value for name, value in HELD.items() if name != "waiting"}
        for rows, ends in (([sub("ABC-11"), sub("ABC-12")], False),
                           ([sub("ABC-11", "In Review", "indeterminate")], True)):
            kit = self.kit([pr(201, "MERGED", "abc-11-void")], held=alone)
            files.write_json(read.path(self.state), dict(read.kept(self.state), rows=rows))   # no story: a stub
            self.follow(kit)
            self.assertEqual(starts.kept(self.state)["ABC-1"]["state"] == "ended", ends, rows)

    def test_a_ticket_whose_subtasks_were_not_read_ends(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], rows=[],
                       held={name: value for name, value in HELD.items() if name != "waiting"})
        files.write_json(read.path(self.state), dict(read.kept(self.state), rows=[STORY], familyUnread=["ABC-1"]))
        self.follow(kit)
        self.assertEqual(kit.lines, [ENDED], "none of yours can come from a family read")

    def test_a_teammate_s_or_nobody_s_subtask_is_never_taken(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")], rows=[sub("ABC-11")],
                       held={name: value for name, value in HELD.items() if name != "waiting"})
        files.write_json(read.path(self.state), dict(read.kept(self.state), family=[
            dict(sub("ABC-12"), assignee="Ana Lopes"), dict(sub("ABC-13"), assignee="")]))
        self.follow(kit)
        self.assertEqual((self.acts.launched, kit.lines), ([], [ENDED]), "nothing of yours comes next: it ends")

    def test_a_story_reassigned_while_a_subtask_runs_lets_it_go_on_and_starts_no_next(self):
        kit = self.kit([], rows=[sub("ABC-11"), sub("ABC-12"), sub("ABC-13")])
        files.write_json(read.path(self.state), dict(read.kept(self.state), rows=[sub("ABC-11"), sub("ABC-12"),
                         sub("ABC-13")], family=[dict(STORY, assignee="Ana Lopes")]))
        work.step(self.state, "ABC-11", "build", kit.clock())
        unmoved = {name: value for name, value in HELD.items() if name != "moved"}
        files.write_json(starts.path(self.state), {"ABC-1": unmoved})
        self.follow(kit)
        self.assertEqual((starts.kept(self.state)["ABC-1"], self.acts.closed), (unmoved, []),
                         "its session goes on, and is not moved to In Progress under their story")
        self.assertEqual(kit.jira.calls, [], "nothing written to Jira")
        files.write_json(starts.path(self.state), {"ABC-1": HELD})
        work.step(self.state, "ABC-11", "pr", kit.clock())
        kit.github.answers[LIST] = [pr(201, "MERGED", "abc-11-void")]
        self.follow(kit)
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["key"], "waiting" in kept, self.acts.launched), ("ABC-11", False, []))
        self.assertEqual(sorted(kit.lines), [ENDED,
            "ABC-12: no longer waits for PR Watch's session on ABC-1: story is Ana Lopes's",
            "ABC-13: no longer waits for PR Watch's session on ABC-1: story is Ana Lopes's"])

    def test_no_jira_login_follows_nothing(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")])
        kit.jira.signed = None
        self.follow(kit)
        self.assertEqual((starts.kept(self.state)["ABC-1"], self.acts.launched), (HELD, []))

    def test_what_breaks_goes_to_the_errors_panel_and_the_check_goes_on(self):
        kit = self.kit([pr(201, "MERGED", "abc-11-void")])

        def broken(config, record, why):
            raise OSError("disk full")
        self.acts.close = broken
        self.follow(kit)
        [said] = [args for kind, args, _ in kit.reported if kind == "report"]   # the flow's steps after it still ran
        self.assertEqual(said[:2], ("My tickets", "warning"))
        self.assertIn("disk full", said[2])


if __name__ == "__main__":
    unittest.main()
