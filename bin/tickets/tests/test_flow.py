"""My tickets' flow (flow.py, autobuild.py, buildwait.py, api.follow()): its switches are off by default and its
numbers kept in range; Build builds every ready plan, whatever its points, and says when its session did not get
it; a ready plan it takes has no Build it and says it waits, amber with one Errors record after 10 min inside the
hours, and none outside them (Ask for reviewers: test_reviewers.py); none of them outside the working hours,
and one step that breaks stops no other. The
tab's answer carries the three switches, and Settings › Tickets' numbers have their rules. Plan: test_autoplan.py. On the test kit, with fake acts and facts; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import files  # noqa: E402
from core.words import ordinal  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, autobuild, buildwait, claims, flow, jiramoves, move, own, pick, plan, read, starts, work  # noqa: E402
from tickets.tests.startfixtures import ISSUE, MOVES, REPOS, SITE, TO_DO, TRANSITIONS, Setup, row  # noqa: E402

SOON, LATER = "2026-10-14T15:00:00.000Z", "2026-10-21T15:00:00.000Z"


class FakeFacts:
    """flow.Facts as said: `hours` inside the working hours."""

    def __init__(self, hours=True):
        self.hours = hours

    def working(self, config):
        return self.hours


def inside(key, end=SOON, sprint=42, **more):
    """A To Do ticket of an active sprint, 3 points."""
    return dict(row(key, parent=None), sprint={"id": sprint, "name": f"Sprint {sprint}", "state": "active", "end": end},
                **more)


def running(key, story=None, **more):
    """{story: the record} of PR Watch's session on `key`, started (its step: work.step())."""
    return {story or key: dict({"key": key, "title": f"{key}'s title", "repo": "api", "why": pick.ONLY,
                                "state": "started", "session": f"s-{key}", "name": f"{story or key} · Implementing",
                                "tmux": f"pr-watch+dev-api-{story or key}", "where": "/w"}, **more)}


class Settings(unittest.TestCase):

    def test_every_switch_is_off_by_default_and_the_numbers_stay_in_range(self):
        for switch in (flow.PLAN, flow.BUILD):
            self.assertFalse(flow.on({}, switch))
            self.assertFalse(flow.on({"tickets": {switch: "yes"}}, switch), "on only when it says true")
            self.assertTrue(flow.on({"tickets": {switch: True}}, switch))
        self.assertEqual(flow.at_once({}), 1)
        self.assertEqual([flow.at_once({"tickets": {"at_once": n}}) for n in (0, 2, 9, "3", True)], [1, 2, 4, 1, 1])
        self.assertFalse(hasattr(flow, "max_points"), "Build has no points cap")

    def test_its_block_comes_with_its_defaults(self):
        kit = Kit()
        self.addCleanup(kit.close)
        api.register(kit)
        self.assertEqual(kit.settings()["tickets"], {"auto_plan": False, "auto_build": False, "auto_full": False,
                                                 "at_once": 1,
                                                 "testing_statuses": "", "ask_reviewers": True,
                                                 "finish_in_jira": True, "jira_moves": jiramoves.DEFAULT})

    def test_fully_automatic_is_off_by_default(self):
        self.assertIs(flow.switches({})["full"], False)
        self.assertIs(flow.switches({"tickets": {"auto_full": True}})["full"], True)

    def test_the_stepper_reads_its_three_switches_and_settings_checks_its_two_numbers(self):
        self.assertEqual(flow.switches({}), {"plan": False, "build": False, "full": False}, "all off by default")
        self.assertEqual(flow.switches({"tickets": {"auto_plan": True, "auto_ready": True, "auto_build": "yes"}}),
                         {"plan": True, "build": False, "full": False}, "an old config's auto_ready is read as nothing")
        self.assertEqual(api.RULES, {"tickets.at_once": {"least": 1, "most": 4, "rule": "a whole number from 1 to 4"}})

    def test_a_place_in_a_queue(self):
        self.assertEqual([ordinal(n) for n in (1, 2, 3, 4, 11, 12, 13, 21, 102, 111)],
                         ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "102nd", "111th"])


class Planned(Setup):
    """ABC-8 with PR Watch's session on it at `step`, and Build by itself's turn."""

    def started(self, kit, points=2, step="planned", **more):
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [dict(row("ABC-8"), points=points)]})
        files.write_json(starts.path(self.state), running("ABC-8", **more))
        work.step(self.state, "ABC-8", step, kit.clock())

    def build(self, kit, hours=True):
        autobuild.build(kit, self.state, self.acts, hours)


class Build(Planned):

    def test_a_ready_plan_is_built_by_itself(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        self.build(kit)
        self.assertEqual(self.acts.messages, [("s-ABC-8", autobuild.TOLD.format(key="ABC-8"))])
        self.assertIn("says yes to the plan of ABC-8. Build it now by the pr-implement skill", self.acts.messages[0][1])
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["build"], "moved" in kept, self.jira.calls), ("2026-10-06T10:00:00Z", False, []))
        self.assertEqual(kit.lines[-1], "ABC-8: Build by itself on My tickets: its session was told")
        self.assertNotIn("In Progress", self.acts.messages[0][1], "the session is not told PR Watch moves it")
        self.build(kit)
        self.assertEqual(len(self.acts.messages), 1, "once")

    def test_a_ticket_with_no_points_or_8_points_is_built_too(self):
        for points in (None, 8):
            kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
            kit.settings_now["tickets"] = {"auto_build": True, "build_max_points": 3}   # a config from before: no cap
            self.started(kit, points)
            self.build(kit)
            self.assertEqual(len(self.acts.messages), 1, points)

    def test_off_or_outside_the_hours_wait_for_your_build_it(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        for points, switch, hours in ((None, False, True), (8, False, True), (2, False, True), (2, True, False)):
            kit.settings_now["tickets"] = {"auto_build": switch}
            self.started(kit, points)
            self.build(kit, hours)
            self.assertEqual(self.acts.messages, [], (points, switch, hours))

    def test_only_a_plan_that_waits_for_build_it(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        for step, more in (("plan", {}), ("planned", {"build": "2026-10-06T09:00:00Z"}),
                           ("planned", {"state": "ended", "error": "exited"})):
            self.started(kit, 2, step, **more)
            self.build(kit)
        self.started(kit)
        work.ask(self.state, "ABC-8", "Which states count as void?", kit.clock())
        self.build(kit)
        self.assertEqual(self.acts.messages, [], "still planning, told before, ended, or it asks you")

    def test_never_on_a_ticket_you_claimed(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        claims.claim(self.state, "ABC-8", "a terminal", kit.clock())
        self.build(kit)
        self.assertEqual((self.acts.messages, self.jira.calls), ([], []), "no Build it, no Jira move")

    def test_a_build_its_session_did_not_get_goes_to_errors_and_is_tried_again(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        self.acts.told = ("failed", "its socket refused the message")
        self.build(kit)
        self.assertNotIn("build", starts.kept(self.state)["ABC-8"], "Build it given back")
        [(kind, args, _)] = kit.reported
        self.assertEqual((kind, args[:2]), ("report", ("My tickets", "warning")))
        self.assertEqual(args[2], "ABC-8: Build by itself did not reach PR Watch's session: Its session did not get "
                                  "Build it: its socket refused the message")
        self.acts.told = ("sent", "")
        self.build(kit)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["build"], "2026-10-06T10:00:00Z", "the next check builds")
        self.assertEqual(kit.reported[-1][0], "recovered")

    def test_a_limit_of_the_usage_tab_holds_the_build_with_no_error_and_it_goes_on_once_lifted(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        held = [{"limit": "week budget", "until": "2026-10-06T20:00:00Z"}]
        kit.on("pass.start", lambda config, kind, now: held[0] if kind == "building" else None)
        self.build(kit)
        self.assertEqual((self.acts.messages, kit.reported), ([], []), "told nothing, and no error either")
        held[0] = None
        self.build(kit)
        self.assertEqual(len(self.acts.messages), 1, "the next check builds")


class Waits(Planned):
    """With Build by itself on, a ready plan it takes has no Build it and says it waits; 10 min inside the hours make
    it amber with one Errors record, which goes when the build starts."""

    def row_of(self, kit):
        config = dict(kit.config(), state_dir=self.state)
        return own.lines(self.state, {}, builds=buildwait.taken(config, self.state, read.kept(self.state)),
                         now=kit.clock())["ABC-8"]

    def waits(self, kit):
        return [call for call in kit.reported if call[0] == "report" and call[2].get("group") == "build waits ABC-8"]

    def test_with_the_switch_on_a_ready_plan_has_no_build_it_and_says_since_when_it_waits(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        got = self.row_of(kit)
        since = buildwait.local("2026-10-06T10:00:00Z")
        self.assertEqual((got["kind"], got["tone"], got["label"], got["text"], got.get("button")),
                         ("waits", "", "Nothing for you now:", "its plan is ready, 0 criteria; PR Watch builds it.", None))
        self.assertEqual(got["title"], f"Builds by itself · waiting since {since} · "
                         "Build by itself is on: PR Watch says Build it for you")
        self.assertEqual(got["card"]["say"], "its plan is ready, 0 criteria; PR Watch builds it.")

    def test_eleven_minutes_inside_the_hours_turn_it_amber_with_one_record_that_goes_when_it_builds(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        self.acts.told = ("failed", "its socket refused the message")
        self.build(kit)
        self.assertEqual((self.row_of(kit)["kind"], self.waits(kit)), ("waits", []), "not yet")
        kit.clock.move(minutes=11)
        self.build(kit)
        got = self.row_of(kit)
        self.assertEqual((got["kind"], got["tone"], got["label"], got["text"], got.get("button")),
                         ("asks", "you", "You:", "Build by itself has waited 11 min, longer than usual.", None))
        self.assertIn("its socket refused the message", got["title"])
        [(_, args, fields)] = self.waits(kit)
        self.assertEqual(args[:3], ("My tickets", "warning", "ABC-8: Build by itself waits 11 min, longer than "
                                    "usual: Its session did not get Build it: its socket refused the message"))
        self.assertTrue(fields["recovers"])
        self.acts.told = ("sent", "")
        self.build(kit)
        self.assertIn(("recovered", ("My tickets", ""), {"state_dir": self.state, "group": "build waits ABC-8"}),
                      kit.reported, "the record goes when the build starts")

    def test_outside_the_hours_it_never_turns_amber_and_its_count_starts_again(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        self.acts.told = ("failed", "its socket refused the message")
        self.build(kit)
        self.build(kit, hours=False)
        self.assertNotIn(buildwait.FROM, starts.kept(self.state)["ABC-8"], "outside the hours: no count")
        kit.clock.move(minutes=30)
        self.build(kit, hours=False)
        self.assertEqual((self.row_of(kit)["kind"], self.waits(kit)), ("waits", []), "30 min outside: no amber")
        self.build(kit)
        self.assertEqual((self.row_of(kit)["kind"], self.waits(kit)), ("waits", []), "the hours start it again")

    def test_with_the_switch_off_build_it_shows_as_before_and_on_a_ticket_of_any_points_waits(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        for points, switch, words in ((2, False, "its plan is ready, 0 criteria. Build it"),
                                      (None, True, "its plan is ready, 0 criteria; PR Watch builds it"),
                                      (8, True, "its plan is ready, 0 criteria; PR Watch builds it")):
            kit.settings_now["tickets"] = {"auto_build": switch}
            self.started(kit, points)
            got = self.row_of(kit)
            self.assertEqual((got["text"].startswith(words), got.get("button")), (True, None), (points, switch))


class Follow(Setup):

    def test_after_a_check_the_flow_builds_and_plan_waits_for_a_free_session_none_outside_the_hours(self):
        kit = self.kit([inside("ABC-7"), inside("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS},
                       repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_plan": True, "auto_build": True, "at_once": 1}
        files.write_json(starts.path(self.state), running("ABC-8"))
        work.step(self.state, "ABC-8", "planned", kit.clock())
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts(hours=False))
        self.assertEqual((self.acts.messages, self.acts.launched), ([], []), "outside the working hours")
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        self.assertEqual([text[:24] for _, text in self.acts.messages], ["PR Watch: Build it. Your"])
        self.assertEqual(self.acts.launched, [], "ABC-8 builds: its session is still busy, so ABC-7 waits")

    def test_after_a_check_a_started_session_moves_its_ticket_also_outside_the_hours(self):
        kit = self.kit([inside("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS}, repos=REPOS[:1])
        files.write_json(starts.path(self.state), running("ABC-8"))
        work.step(self.state, "ABC-8", "plan", kit.clock())
        api.answer(kit, self.state, lambda config: {}, self.acts)
        self.assertEqual(self.jira.calls, [], "the tab drawn asks Jira nothing")
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts(hours=False))
        self.assertEqual(move.kept(self.state)["ABC-8:start"]["said"], "Moved to In Progress")

    def test_a_step_that_breaks_stops_no_other(self):
        kit = self.kit([inside("ABC-7"), inside("ABC-8")], repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_plan": True, "jira_moves": {"pr": {"status": "—"}}}
        files.write_json(starts.path(self.state), running("ABC-6", moved="Moved to In Progress"))
        work.step(self.state, "ABC-6", "pr", kit.clock())
        asked = []

        def on(config):                                   # Ask for reviewers asks first, and breaks
            asked.append(config)
            if len(asked) == 1:
                raise OSError("cards.json: no space left on device")
            return {}
        api.follow(kit, self.state, on, self.acts, FakeFacts())
        self.assertEqual(self.acts.launched, [(self.state, "ABC-7")], "Plan still ran")
        self.assertEqual([args[2][:35] for kind, args, _ in kit.reported if kind == "report"],
                         ["My tickets' Ask for reviewers by it"])

    def test_the_tab_s_answer_carries_the_stepper_s_switches_with_or_without_a_jira_login(self):
        kit = self.kit([inside("ABC-8")], repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_plan": True, "auto_build": True}
        self.assertEqual(api.answer(kit, self.state, lambda config: {}, self.acts)["flow"],
                         {"plan": True, "build": True, "full": False})
        kit.jira.signed = None
        kit.settings_now["tickets"] = {}
        self.assertEqual(api.answer(kit, self.state, lambda config: {}, self.acts)["flow"],
                         {"plan": False, "build": False, "full": False})

    def test_an_old_config_with_ready_on_marks_no_draft_ready_at_the_pr_step(self):
        kit = self.kit([inside("ABC-8")], repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_ready": True}
        files.write_json(starts.path(self.state), running("ABC-8", moved="Moved to In Progress"))
        work.step(self.state, "ABC-8", "pr", kit.clock())
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE),
                         "Repo: api\n- [done] A cancelled order is refunded its gifts\n  Test: VoidTest\n")
        draft = {"ABC-8": {"pr": {"repo": "api", "number": 201, "draft": True, "base": "main", "main": "main",
                                  "checks": "green"}}}
        api.follow(kit, self.state, lambda config: draft, self.acts, FakeFacts())
        self.assertEqual([call for call in kit.github.calls if call[1][:2] == ("pr", "ready")], [])
        self.assertNotIn("ready", starts.kept(self.state)["ABC-8"])

    def test_no_jira_login_no_flow(self):
        kit = self.kit([inside("ABC-8")], repos=REPOS[:1])
        kit.jira.signed = None
        kit.settings_now["tickets"] = {"auto_plan": True}
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        self.assertEqual(self.acts.launched, [])


if __name__ == "__main__":
    unittest.main()
