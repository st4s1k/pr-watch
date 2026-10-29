"""The queue, the starts and the sessions' turn (bin/reviews/: queue.py, queueorder.py, startpick.py, startstep.py,
launch.py, folders.py, passend.py, turn.py, ready.py) take what they need of the rest of PR Watch through the Top they
are given (top.py, its QueueTop parts), never by an import: the settings and the watcher's check, Review now's full
review, the switches, your private reviews, a pass's stop, the failed starts, the reopened sessions. A test's own Top
answers here, on the test kit's state folder. Seconds. Their behaviour with the app's Top (bin/reviewstop.py):
tests/test_sessions.py, test_rules.py, test_planlimit.py, test_netpause_top.py, test_clonetidy.py, … ."""
import os
import sys
import unittest
from datetime import datetime, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from reviews import api, held, heldcard, ready, startstep, usagehold  # noqa: E402
from core import statemachine  # noqa: E402
from kit import Kit  # noqa: E402
from reviews.tests.test_sessionfiles import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

NOW = datetime(2026, 10, 15, 9, 0, tzinfo=timezone.utc)
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "octo-reviewer"}
EVENT = "api PR 7 (12 lines): pushed 1111111 -> 2222222"


class QueueAndStarts(unittest.TestCase):

    def setUp(self):
        kit = Kit()
        self.addCleanup(kit.close)
        self.config, self.folder = dict(kit.config(), repos=[API], auto_review={"enabled": True}), kit.folder
        tmux = mock.patch.dict(os.environ, {"PR_WATCH_TMUX": os.path.join(kit.folder, "no-tmux")})   # none here:
        tmux.start()                                                                               # no turn of windows
        self.addCleanup(tmux.stop)

    def top(self, **answers):
        none = os.path.join(self.folder, "none.json")      # no private review's start, no mark
        return Top(**dict({"clock": NOW, "quiet_minutes": 0, "start_path": none, "review_state_file": none,
                           "live_claims": {}}, **answers))

    def line(self):
        return api.load(api.home(self.config, "queue.json"), [])

    def test_an_event_puts_its_pr_in_line_a_newer_one_replaces_it_and_notify_only_takes_it_off(self):
        top = self.top()
        self.assertEqual(api.put_in_line(top, self.config, API, 7, 12, "auto", event=EVENT), [])
        self.assertEqual([(entry["pr"], entry["head"], entry["at"]) for entry in self.line()],
                         [(7, "2222222", "2026-10-15T09:00:00Z")], "the event line's push names its head")
        api.put_in_line(top, self.config, API, 7, 14, "auto")
        self.assertEqual([(entry["pr"], entry["lines"]) for entry in self.line()], [(7, 14)])
        api.put_in_line(top, self.config, API, 7, None, None)
        self.assertEqual(self.line(), [])
        self.assertIn("clock", [name for name, _, _ in top.calls], "its time is the top's: a test's clock reaches it")

    def test_the_order_is_review_now_then_your_order_then_the_overdue_then_the_smallest(self):
        entries = [{"repo": "api", "pr": 1, "lines": 90, "at": "a"}, {"repo": "api", "pr": 2, "lines": 5, "at": "b"},
                   {"repo": "api", "pr": 3, "lines": 50, "at": "c", "placed": 0},
                   {"repo": "api", "pr": 4, "lines": 70, "at": "d", "asked": True},
                   {"repo": "api", "pr": 5, "lines": 1, "at": "e", "private": True}]
        top = self.top(overdue=lambda config, entry, now: NOW if entry["pr"] == 1 else None)
        self.assertEqual([entry["pr"] for entry in api.in_order(top, entries, self.config, NOW)], [4, 3, 1, 2, 5])

    def test_the_next_pass_is_the_first_that_may_start_and_a_switch_off_leaves_the_line(self):
        files.write_json(api.home(self.config, "queue.json"), [
            {"repo": "api", "pr": 7, "lines": 3, "why": "auto", "at": "2026-10-15T08:00:00Z"},
            {"repo": "api", "pr": 8, "lines": 9, "why": "auto", "at": "2026-10-15T08:00:00Z"}])
        top = self.top(live_claims={}, switch_off=lambda config, repo, entry: entry["pr"] == 7,
                       switch_reason="Auto review is off for api", working_hours={"active": True})
        said = []
        with mock.patch.object(ready, "active", return_value=(True, None)):
            picked = api.take_next(top, self.config, {}, NOW, said=said)
        self.assertEqual(picked, (API, self.line()[0]))
        self.assertEqual([entry["pr"] for entry in self.line()], [8])
        self.assertEqual(said, [("api PR 7: background review not started: Auto review is off for api", None)])

    def test_a_held_short_pass_whose_work_is_done_leaves_the_line_at_the_next_check(self):
        due = {"value": ""}
        stub = mock.Mock(NOUN="stub pass", GONE="nothing left to do", still_due=lambda config, repo, entry: due["value"])
        shortpasses.register_kind("stubpass", "stubQueued", "stub", lambda: stub)
        self.addCleanup(shortpasses.TABLE.pop, "stubpass", None)
        files.write_json(api.home(self.config, "queue.json"), [
            {"repo": "api", "pr": 7, "lines": 3, "why": "auto", "at": "2026-10-15T08:00:00Z", "stubpass": {"head": "a"}}])
        files.write_json(api.home(self.config, "sessions.json"), {"review-api-7": {}})   # a review's window is open
        top = self.top(live_claims={}, working_hours={"active": True})
        with mock.patch.object(ready, "active", return_value=(True, True)):
            self.assertIsNone(api.take_next(top, self.config, {}, NOW, said=[]))
            self.assertEqual(len(self.line()), 1, "still due: held")
            due["value"] = None
            said = []
            self.assertIsNone(api.take_next(top, self.config, {}, NOW, said=said))
        self.assertEqual(self.line(), [], "its work is done: off the line")
        self.assertEqual(said, [("api PR 7: stub pass not started: nothing left to do", None)])

    def test_a_short_pass_logs_queued_waits_running(self):
        due = {"value": "line"}
        stub = mock.Mock(NOUN="stub pass", GONE="nothing left to do", still_due=lambda config, repo, entry: due["value"])
        shortpasses.register_kind("stubpass", "stubQueued", "stub", lambda: stub)
        self.addCleanup(shortpasses.TABLE.pop, "stubpass", None)
        top = self.top(live_claims={}, working_hours={"active": True}, queue_of="prs", at_once=2,
                       pr_key=lambda name, number: f"{name}#{number}", reread_repo=lambda config, repo: (config, repo),
                       start_round=lambda *given: mock.Mock(end=lambda: []))

        def lines():
            with open(os.path.join(self.config["state_dir"], statemachine.LOG)) as source:
                return [line.split(" ", 1)[1] for line in source.read().splitlines() if " pass api#7:" in line]

        api.put_in_line(top, self.config, API, 7, 3, "auto", short_pass={"stubpass": {"head": "a"}})
        api.put_in_line(top, self.config, API, 7, 3, "auto", short_pass={"stubpass": {"head": "a"}})
        self.assertEqual(lines(), ["pass api#7:stubpass: none → queued by app v1 · auto"], "queued once")
        files.write_json(api.home(self.config, "sessions.json"), {"review-api-7": {}})   # a review's window is open
        with mock.patch.object(ready, "active", return_value=(True, True)):
            self.assertIsNone(api.take_next(top, self.config, {}, NOW, said=[]))
        self.assertEqual(lines()[1:], ["pass api#7:stubpass: queued → waits by app v2"])
        files.write_json(api.home(self.config, "sessions.json"), {})
        with mock.patch.object(ready, "active", return_value=(True, True)), \
                mock.patch.object(startstep.folders, "checkout", return_value="/work"), \
                mock.patch.object(startstep.folders, "sweep_copies"), \
                mock.patch.object(startstep.folders, "own_copy", return_value="/copy"), \
                mock.patch.object(startstep.startpick, "switched_off", return_value=""), \
                mock.patch.object(startstep.launch, "start", return_value={"name": "review-api-7"}), \
                mock.patch.object(startstep.history, "started"):
            startstep.start_next(top, self.config, {}, NOW)
        self.assertEqual(lines()[2:], ["pass api#7:stubpass: waits → running by app v3"])
        self.assertEqual(self.line(), [], "started: off the line, and not dropped")

    def test_a_short_pass_whose_work_is_gone_logs_dropped(self):
        stub = mock.Mock(NOUN="stub pass", GONE="nothing left to do", still_due=lambda config, repo, entry: None)
        shortpasses.register_kind("stubpass", "stubQueued", "stub", lambda: stub)
        self.addCleanup(shortpasses.TABLE.pop, "stubpass", None)
        top = self.top(live_claims={}, working_hours={"active": True})
        api.put_in_line(top, self.config, API, 7, 3, "auto", short_pass={"stubpass": {"head": "a"}})
        files.write_json(api.home(self.config, "sessions.json"), {"review-api-7": {}})
        with mock.patch.object(ready, "active", return_value=(True, True)):
            api.take_next(top, self.config, {}, NOW, said=[])
        with open(os.path.join(self.config["state_dir"], statemachine.LOG)) as source:
            self.assertEqual(source.read().splitlines()[-1].split(" ", 1)[1],
                             "pass api#7:stubpass: queued → dropped by app v2 · nothing left to do")

    def test_the_start_step_starts_nothing_while_the_top_says_the_plan_limit_holds(self):
        top = self.top(plan_holds=True)
        with mock.patch.object(startstep, "start_next") as start, mock.patch.object(ready, "lacking"):
            self.assertEqual(api.tick(top, self.config, {}, NOW), [])
        start.assert_not_called()
        self.assertEqual(top.called("plan_holds"), [(self.config, NOW)])
        self.assertEqual(top.called("settle_reopened"), [], "no tmux: no window's turn")

    def test_a_pass_a_usage_limit_holds_stays_in_line_says_why_and_lets_the_next_start(self):
        held = {"limit": "week budget", "until": "2026-10-15T20:00:00Z"}
        first = {"repo": "api", "pr": 7, "why": "auto"}
        top = self.top(pass_kind="full", usage_held=lambda config, kind, now: held, private_kind=None,
                       private_review=None, pr_key=lambda name, number: f"{name}#{number}", queue_of="prs", at_once=2, not_started=[],
                       start_round=lambda *given: mock.Mock(end=lambda: []))
        with mock.patch.object(startstep.startpick, "take_next", side_effect=[(API, first), None]) as take, \
                mock.patch.object(startstep.folders, "checkout") as checkout:
            startstep.start_next(top, self.config, {}, NOW)
        checkout.assert_not_called()
        self.assertEqual(top.called("usage_held"), [(self.config, "full", NOW)])
        self.assertEqual(take.call_args_list[1].kwargs["skip"], {"api#7"}, "the next pick leaves it out")
        self.assertEqual(heldcard.of(self.config, "api#7", NOW),
                         {"usageWait": dict(held, prompt="Use the pr-review skill on api PR 7")})
        self.assertEqual(heldcard.of(self.config, "api#7", NOW.replace(day=16)), {}, "its time is over")
        usagehold.keep(self.config, "api#9", dict(held, private=True), NOW)
        self.assertEqual(heldcard.of(self.config, "api#9", NOW)["usageWait"]["prompt"],
                         "Use the pr-review skill in private mode on my own PR api PR 9", "your own PR: a private review")
        top.answers["usage_held"] = lambda config, kind, now: None
        with mock.patch.object(startstep.startpick, "take_next", side_effect=[(API, first), None]), \
                mock.patch.object(startstep.folders, "checkout", side_effect=RuntimeError("it started")):
            startstep.start_next(top, self.config, {}, NOW)
        self.assertEqual(heldcard.of(self.config, "api#7", NOW), {}, "no limit holds it now: the note goes")

    def test_a_pass_another_hold_keeps_stays_in_line_when_the_usage_tab_says_nothing(self):
        first = {"repo": "api", "pr": 7, "why": "auto"}
        held.hold(self.config, held.EVERY, "limit", "2026-10-15T20:00:00Z", NOW)
        top = self.top(pass_kind="full", usage_held=lambda config, kind, now: None, private_kind=None,
                       private_review=None, pr_key=lambda name, number: f"{name}#{number}", queue_of="prs", at_once=2,
                       not_started=[], start_round=lambda *given: mock.Mock(end=lambda: []))
        with mock.patch.object(startstep.startpick, "take_next", side_effect=[(API, first), None]) as take, \
                mock.patch.object(startstep.folders, "checkout") as checkout:
            startstep.start_next(top, self.config, {}, NOW)
        checkout.assert_not_called()
        self.assertEqual(take.call_args_list[1].kwargs["skip"], {"api#7"}, "the next pick leaves it out")

    def test_a_stopped_pass_takes_its_lock_off_through_the_top(self):
        record = {"repo": "api", "pr": 7, "name": "review-api-7", "session": "s-7"}
        top = self.top(claims_dir=os.path.join(self.config["state_dir"], "claims"), live_claims={},
                       take_off_lock=("", ""), fold_finished=(None, ""))
        self.assertEqual(api.end_pass(top, self.config, record, "stopped"), "")
        self.assertEqual(top.called("take_off_lock"), [(self.config, API, 7, "stopped")])


if __name__ == "__main__":
    unittest.main()


class SessionEnvironment(unittest.TestCase):

    def test_a_review_session_on_an_enterprise_repo_gets_its_host(self):
        top = Top(gh_path="/opt/gh/gh", config_passed_on="/c/config.json")
        values = api.session_env(top, "review-api-7", "/opt/claude/claude", "github.example.com")[1::2]
        self.assertIn("GH_HOST=github.example.com", values)
        self.assertFalse([value for value in api.session_env(top, "review-api-7", "/opt/claude/claude", "github.com")[1::2]
                          if value.startswith("GH_HOST")])
