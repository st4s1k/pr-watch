"""My tickets' flow (flow.py, autobuild.py, buildwait.py, autoready.py, api.follow()): its switches are off by default and its
numbers kept in range; Build builds a ready plan of a ticket up to its points, and says when its session did not get
it; a ready plan it takes has no Build it and says it waits, amber with one Errors record after 10 min inside the
hours, and none outside them; Ready marks a draft PR ready once it is into main with its checks passed, its private review leaves nothing
open and every criterion is done, never on a ticket you stopped or claimed; none of them outside the working hours,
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
from tickets import api, autobuild, autoready, buildwait, claims, flow, own, pick, plan, read, starts, work  # noqa: E402
from test_start import ISSUE, MOVES, REPOS, SITE, TO_DO, TRANSITIONS, Setup, row  # noqa: E402

SOON, LATER = "2026-10-14T15:00:00.000Z", "2026-10-21T15:00:00.000Z"
READY = ("pr", "ready")                                # the fake GitHub's answer to gh pr ready
DONE = "- [done] A cancelled order is refunded its gifts\n  Test: VoidTest\n"
GREEN = {"repo": "api", "number": 201, "draft": True, "base": "main", "main": "main", "checks": "green"}


class FakeFacts:
    """flow.Facts as said: `hours` inside the working hours; `open` what each PR waits for, by "<repo>#<number>" (""
    or none: nothing). `asked` the PRs waits_for() was asked about."""

    def __init__(self, hours=True, open=None):
        self.hours, self.open, self.asked = hours, dict(open or {}), []

    def working(self, config):
        return self.hours

    def waits_for(self, config, pr):
        self.asked.append(f"{pr['repo']}#{pr['number']}")
        return self.open.get(f"{pr['repo']}#{pr['number']}", "")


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
        for switch in (flow.PLAN, flow.BUILD, flow.READY):
            self.assertFalse(flow.on({}, switch))
            self.assertFalse(flow.on({"tickets": {switch: "yes"}}, switch), "on only when it says true")
            self.assertTrue(flow.on({"tickets": {switch: True}}, switch))
        self.assertEqual((flow.at_once({}), flow.max_points({})), (1, 3))
        self.assertEqual([flow.at_once({"tickets": {"at_once": n}}) for n in (0, 2, 9, "3", True)], [1, 2, 4, 1, 1])
        self.assertEqual([flow.max_points({"tickets": {"build_max_points": n}}) for n in (5, 0, -1, "8")], [5, 0, 3, 3])

    def test_its_block_comes_with_its_defaults(self):
        kit = Kit()
        self.addCleanup(kit.close)
        api.register(kit)
        self.assertEqual(kit.settings()["tickets"], {"auto_plan": False, "auto_build": False, "auto_ready": False,
                                                     "build_max_points": 3, "at_once": 1, "in_progress_at_start": True,
                                                 "testing_statuses": ""})

    def test_in_progress_when_it_starts_is_on_unless_it_says_false(self):
        self.assertEqual([flow.moves({"tickets": block}) for block in ({}, {"in_progress_at_start": "no"},
                                                                       {"in_progress_at_start": False})],
                         [True, True, False])

    def test_the_stepper_reads_its_three_switches_and_settings_checks_its_two_numbers(self):
        self.assertEqual(flow.switches({}), {"plan": False, "build": False, "ready": False}, "all off by default")
        self.assertEqual(flow.switches({"tickets": {"auto_plan": True, "auto_ready": True, "auto_build": "yes"}}),
                         {"plan": True, "build": False, "ready": True})
        self.assertEqual(api.RULES, {"tickets.build_max_points": {"least": 0, "rule": "a whole number of 0 or more"},
                                     "tickets.at_once": {"least": 1, "most": 4, "rule": "a whole number from 1 to 4"}})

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

    def test_a_ready_plan_of_a_small_ticket_is_built_by_itself(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        kit.settings_now["tickets"] = {"auto_build": True}
        self.started(kit)
        self.build(kit)
        self.assertEqual(self.acts.messages, [("s-ABC-8", autobuild.TOLD.format(most="3 pts", points="2 pts").format(
            key="ABC-8"))])
        self.assertIn("up to 3 pts, and ABC-8 has 2 pts. Build it now by the pr-implement skill", self.acts.messages[0][1])
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["build"], "moved" in kept, self.jira.calls), ("2026-10-06T10:00:00Z", False, []))
        self.assertEqual(kit.lines[-1], "ABC-8: Build by itself on My tickets: its session was told")
        self.assertNotIn("In Progress", self.acts.messages[0][1], "the session is not told PR Watch moves it")
        self.build(kit)
        self.assertEqual(len(self.acts.messages), 1, "once")

    def test_more_points_no_points_off_or_outside_the_hours_wait_for_your_build_it(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        for points, switch, hours in ((5, True, True), (None, True, True), (2, False, True), (2, True, False)):
            kit.settings_now["tickets"] = {"auto_build": switch}
            self.started(kit, points)
            self.build(kit, hours)
            self.assertEqual(self.acts.messages, [], (points, switch, hours))
        kit.settings_now["tickets"] = {"auto_build": True, "build_max_points": 5}
        self.started(kit, 5)
        self.build(kit)
        self.assertEqual(len(self.acts.messages), 1, "up to its points")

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
        self.assertEqual((got["kind"], got["tone"], got["text"], got.get("button")),
                         ("waits", "", f"Builds by itself · waiting since {since}", None))
        self.assertEqual(got["card"]["say"], "Its plan is ready: 0 criteria. PR Watch builds it by itself.")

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
        self.assertEqual((got["kind"], got["tone"], got["text"], got.get("button")),
                         ("asks", "you", "Builds by itself · waiting 11 min, longer than usual", None))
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

    def test_with_the_switch_off_or_a_bigger_ticket_build_it_shows_as_before(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        for points, switch in ((2, False), (5, True)):
            kit.settings_now["tickets"] = {"auto_build": switch}
            self.started(kit, points)
            got = self.row_of(kit)
            self.assertEqual((got["text"], got["button"]), ("Plan ready · 0 criteria",
                                                            {"label": "Build it", "act": "build", "primary": True}))


class Ready(Setup):

    def at_pr(self, kit, ready_on=True, plan_text=DONE, **more):
        kit.settings_now["tickets"] = {"auto_ready": ready_on}
        files.write_json(starts.path(self.state), running("ABC-8", **more))
        work.step(self.state, "ABC-8", "pr", kit.clock())
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE), "Repo: api\n" + plan_text)

    def ready(self, kit, pr=None, facts=None, hours=True):
        pr = pr if pr is not None else GREEN
        self.facts = facts or FakeFacts()
        autoready.ready(kit, self.state, lambda config: {"ABC-8": {"pr": pr}} if pr else {}, self.facts, hours)

    def readied(self, kit):
        return [call[1] for call in kit.github.calls if call[1][:2] == READY]

    def test_a_draft_pr_its_review_left_clean_with_its_tests_run_is_marked_ready_once(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")])
        self.assertEqual(self.facts.asked, ["api#201"])
        self.assertEqual(starts.kept(self.state)["ABC-8"]["ready"], "2026-10-06T10:00:00Z")
        self.assertEqual(kit.lines, ["ABC-8: Ready by itself on My tickets: PR #201 in api is ready for review; it "
                                     "is into main, its checks passed and its private review left nothing open"])
        self.ready(kit)
        self.assertEqual(len(self.readied(kit)), 1, "once")

    def test_open_findings_criteria_not_done_no_draft_off_or_outside_the_hours_leave_it_a_draft(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit, facts=FakeFacts(open={"api#201": "waits for 2 open findings"}))
        self.ready(kit, pr=dict(GREEN, draft=False))
        self.ready(kit, pr=dict(GREEN, repo="web"))
        self.ready(kit, pr={})
        self.ready(kit, hours=False)
        for text in ("", DONE + "- [test written] A cancelled event\n"):
            self.at_pr(kit, plan_text=text)
            self.ready(kit)
        self.at_pr(kit, ready_on=False)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [])

    def test_a_stacked_draft_one_with_no_check_run_and_one_with_a_check_failed_or_running_stay_drafts(self):
        """Bug (2026-10-13): a PR stacked on another, its private review clear, was marked ready though its base was
        not main and the repo's CI, which runs only on PRs into main, had never run on it. Ready waits until its
        base is the default branch and its checks ran, all done and none failed (Merge's reading of checks)."""
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        for pr in (dict(GREEN, base="feature/ABC-7"), dict(GREEN, checks="none"), dict(GREEN, checks="red"),
                   dict(GREEN, checks="amber"), dict(GREEN, checks="running"), dict(GREEN, checks=None),
                   dict(GREEN, main=None)):
            self.ready(kit, pr=pr)
        self.assertEqual(self.readied(kit), [])
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")], "into main, every check passed")

    def test_tests_not_run_here_no_longer_hold_it_once_ci_passed_but_tests_ci_does_not_run_do(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit, plan_text="Tests not run here: no database\nNot run by CI: OrderIT needs Docker\n" + DONE)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [], "tests that ran nowhere wait for someone")
        self.at_pr(kit, plan_text="Tests not run here: no database\n" + DONE)
        self.ready(kit)
        self.assertEqual(self.readied(kit), [("pr", "ready", "201", "-R", "acme/api")], "CI ran them")

    def test_the_tab_s_row_says_what_ready_waits_for_only_while_ready_is_on(self):
        kit = self.kit([row("ABC-8")], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit)
        found = {"ABC-8": {"pr": dict(GREEN, checks="none")}}

        def now():
            return api.answer(kit, self.state, lambda config: found, self.acts)["groups"][0]["rows"][0]["now"]["text"]
        self.assertEqual(now(), "Draft PR #201 · private review · waits for CI to run")
        kit.settings_now["tickets"] = {}
        self.assertEqual(now(), "Draft PR #201 · private review", "Ready off")

    def test_never_on_a_ticket_you_stopped_or_claimed(self):
        kit = self.kit([row("ABC-8", subtask=True)], answers={READY: ""}, repos=REPOS[:1])
        self.at_pr(kit, state="ended", byYou=True, error="You stopped it")
        self.ready(kit)
        self.at_pr(kit)
        claims.claim(self.state, "ABC-1", "a terminal", kit.clock())
        self.ready(kit)
        self.assertEqual(self.readied(kit), [], "its story claimed counts too")

    def test_a_refusal_goes_to_errors_and_the_next_check_tries_again(self):
        kit = self.kit([row("ABC-8")], answers={READY: RuntimeError("gh pr ready: HTTP 403")}, repos=REPOS[:1])
        self.at_pr(kit)
        self.ready(kit)
        self.assertNotIn("ready", starts.kept(self.state)["ABC-8"])
        self.assertEqual([(kind, args[:2]) for kind, args, _ in kit.reported], [("report", ("My tickets", "warning"))])
        self.assertTrue(kit.reported[0][1][2].startswith("ABC-8: PR Watch could not mark its draft PR ready: gh pr "
                                                         "ready: HTTP 403"))
        kit.github.answers[READY] = ""
        self.ready(kit)
        self.assertIn("ready", starts.kept(self.state)["ABC-8"])
        self.assertEqual(kit.reported[-1][0], "recovered")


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
        self.assertEqual(starts.kept(self.state)["ABC-8"]["moved"], "Moved to In Progress")

    def test_a_step_that_breaks_stops_no_other(self):
        kit = self.kit([inside("ABC-7"), inside("ABC-8")], repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_plan": True, "auto_ready": True}
        files.write_json(starts.path(self.state), running("ABC-6", moved="Moved to In Progress"))
        work.step(self.state, "ABC-6", "pr", kit.clock())
        asked = []

        def on(config):                                   # Ready asks first, and breaks
            asked.append(config)
            if len(asked) == 1:
                raise OSError("cards.json: no space left on device")
            return {}
        api.follow(kit, self.state, on, self.acts, FakeFacts())
        self.assertEqual(self.acts.launched, [(self.state, "ABC-7")], "Plan still ran")
        self.assertEqual([args[2][:35] for kind, args, _ in kit.reported if kind == "report"],
                         ["My tickets' Ready by itself broke: "])

    def test_the_tab_s_answer_carries_the_stepper_s_switches_with_or_without_a_jira_login(self):
        kit = self.kit([inside("ABC-8")], repos=REPOS[:1])
        kit.settings_now["tickets"] = {"auto_plan": True, "auto_build": True}
        self.assertEqual(api.answer(kit, self.state, lambda config: {}, self.acts)["flow"],
                         {"plan": True, "build": True, "ready": False})
        kit.jira.signed = None
        kit.settings_now["tickets"] = {}
        self.assertEqual(api.answer(kit, self.state, lambda config: {}, self.acts)["flow"],
                         {"plan": False, "build": False, "ready": False})

    def test_no_jira_login_no_flow(self):
        kit = self.kit([inside("ABC-8")], repos=REPOS[:1])
        kit.jira.signed = None
        kit.settings_now["tickets"] = {"auto_plan": True}
        api.follow(kit, self.state, lambda config: {}, self.acts, FakeFacts())
        self.assertEqual(self.acts.launched, [])


if __name__ == "__main__":
    unittest.main()
