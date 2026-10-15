"""A queued review starts at once while its queue has a free worker (bin/startsoon.py): the check queues each repo's
events right after its look and runs the start step there, not at the end of the whole check; between two checks the
tick starts the next when a quiet wait or a pass ended. The maintainer: "my prs new review shows Go first, while a new
worker hasn't picked up the job yet, even though there were free workers". No sandbox: plain functions on a state
folder of their own, the start step itself replaced here (its own tests are in test_sessions)."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import prwatch  # noqa: E402
import startsoon  # noqa: E402
from core import clock, files  # noqa: E402
from reviews import startsoon as start_plugin  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
WEB = {"name": "web", "repo": "acme/web", "host": "github.com", "me": "me"}
T0 = datetime(2026, 10, 6, 10, 0, tzinfo=timezone.utc)


def stamp(minutes=0):
    return (T0 + timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")


class State(unittest.TestCase):
    """A state folder of its own: config, background/queue.json and sessions.json, the watcher's marks."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        os.makedirs(os.path.join(self.state, "background"))
        self.config = {"state_dir": self.state, "repos": [API, WEB],
                       "auto_review": {"quiet_minutes": 5, "at_once": {"prs": 1, "mine": 1}}}

    def put(self, name, data):
        with open(os.path.join(self.state, "background", name), "w") as out:
            json.dump(data, out)

    def mark(self, name, minutes):
        with open(os.path.join(self.state, name), "w") as out:
            out.write(stamp(minutes))

    def running(self, *records):
        self.put("sessions.json", {f"pr-watch-{r['repo']}-{r['pr']}": dict({"session": f"s-{r['pr']}"}, **r)
                                   for r in records})


class Due(State):
    """The tick's start alone, between two checks: a quiet wait that ended since the last check and the last start
    alone, or a worker that came free since the last start step began, while PRs are queued; once."""

    def due(self, minutes):
        return startsoon.due(self.config, T0 + timedelta(minutes=minutes))

    def test_a_worker_freed_since_the_last_start_step_while_prs_are_queued_is_due(self):
        self.mark(os.path.join("background", start_plugin.STEPPED), 0)
        self.put("queue.json", [{"repo": "api", "pr": 220, "lines": 5, "why": "auto", "at": stamp(0)}])
        self.assertFalse(self.due(1), "no worker came free")
        self.mark(os.path.join("background", startsoon.FREED), 2)
        self.assertTrue(self.due(2), "a pass ended, a Stop, its time limit: the next starts now, not at the next check")
        self.mark(os.path.join("background", start_plugin.STEPPED), 2)
        self.assertTrue(self.due(2), "freed in the second the start step began: once more")
        self.mark(os.path.join("background", start_plugin.STEPPED), 3)
        self.assertFalse(self.due(3), "once: the start step after it filled it")

    def test_a_worker_freed_after_the_check_s_last_start_step_but_before_its_end_is_due(self):
        self.mark(os.path.join("background", start_plugin.STEPPED), 0)
        self.mark(os.path.join("background", startsoon.FREED), 1)   # during the check's rebases, after its start
        self.mark(prwatch.DONE_FILE, 2)
        self.put("queue.json", [{"repo": "api", "pr": 220, "lines": 5, "why": "auto", "at": stamp(0)}])
        self.assertTrue(self.due(3))

    def test_a_worker_freed_before_a_start_alone_that_failed_early_is_not_due_again(self):
        """The start alone writes its mark first: one that fails before its start step began is not tried every 10 s."""
        self.mark(os.path.join("background", start_plugin.STEPPED), 0)
        self.mark(os.path.join("background", startsoon.FREED), 2)
        self.mark(prwatch.QUIET_FILE, 3)
        self.put("queue.json", [{"repo": "api", "pr": 220, "lines": 5, "why": "auto", "at": stamp(0)}])
        self.assertFalse(self.due(4))

    def test_a_worker_freed_in_the_future_is_not_due(self):
        """A clock set back: no start alone every 10 s until it passes the stamp."""
        self.mark(os.path.join("background", start_plugin.STEPPED), 0)
        self.mark(os.path.join("background", startsoon.FREED), 30)
        self.put("queue.json", [{"repo": "api", "pr": 220, "lines": 5, "why": "auto", "at": stamp(0)}])
        self.assertFalse(self.due(4))
        self.assertTrue(self.due(30))

    def test_a_worker_freed_with_nothing_queued_is_not(self):
        self.mark(os.path.join("background", startsoon.FREED), 2)
        self.put("queue.json", [])
        self.assertFalse(self.due(4), "nothing queued: nothing to start")

    def test_a_quiet_wait_that_ended_is_due_as_before(self):
        self.mark(prwatch.DONE_FILE, 0)
        self.mark(os.path.join("background", start_plugin.STEPPED), 0)
        waits = {"repo": "api", "pr": 215, "lines": 2, "why": "auto", "at": stamp(0),
                 "wait": {"since": stamp(0), "unanswered": 2, "open": 3}}
        self.put("queue.json", [waits])
        self.assertFalse(self.due(4), "still in its wait")
        self.assertTrue(self.due(5), "its wait is over")
        self.mark(prwatch.QUIET_FILE, 5)
        self.assertFalse(self.due(6), "once")

    def test_files_that_cannot_be_read_are_nothing_due(self):
        self.mark(prwatch.DONE_FILE, 0)
        for queue, freed in (("{not json", stamp(2)), ('{"a": 1}', stamp(2)), ('[{"repo": "api", "pr": 1}]', "bad")):
            with self.subTest(queue=queue, freed=freed):
                for name, text in (("queue.json", queue), (startsoon.FREED, freed)):
                    with open(os.path.join(self.state, "background", name), "w") as out:
                        out.write(text)
                self.assertFalse(self.due(5))


class Freed(State):
    """A pass that ended, its time limit or your Stop frees its worker (background.ended(), settle_one(), end());
    a session that died does not (its callers never mark it), nor an Update's or Shut down's Stop."""

    def freed(self, by=None, minutes=2):
        with mock.patch.object(clock, "clock", return_value=T0 + timedelta(minutes=minutes)):
            startsoon.freed(self.config, by)
        return prwatch.mark_of(os.path.join(self.state, "background"), startsoon.FREED)

    def test_a_pass_end_a_time_limit_or_your_stop_marks_its_worker_free(self):
        self.assertEqual(self.freed(), stamp(2), "a pass that ended, its time limit")
        self.assertEqual(self.freed("the dashboard", minutes=3), stamp(3), "your Stop")
        self.assertEqual(self.freed("the terminal", minutes=4), stamp(4))

    def test_an_update_s_or_shut_down_s_stop_frees_none(self):
        for by in start_plugin.HOLDS:
            with self.subTest(by=by):
                self.assertIsNone(self.freed(by), "nothing may start meanwhile")

    def test_a_mark_that_cannot_be_written_only_waits_for_the_next_check(self):
        with mock.patch.object(files, "write_text", side_effect=OSError("disk full")):
            startsoon.freed(self.config)                  # raises nothing: the Stop or the end goes on
        self.assertIsNone(prwatch.mark_of(os.path.join(self.state, "background"), startsoon.FREED))

    def test_the_start_step_marks_when_it_began(self):
        with mock.patch.object(clock, "clock", return_value=T0 + timedelta(minutes=4)):
            startsoon.stepped(self.config)
        self.assertEqual(prwatch.mark_of(os.path.join(self.state, "background"), start_plugin.STEPPED), stamp(4))


class Free(State):

    def test_a_queue_has_a_free_worker_until_its_passes_take_them_all(self):
        self.assertTrue(startsoon.free(self.config, "prs"), "nothing runs")
        self.running({"repo": "api", "pr": 215, "startedAt": stamp(0)})
        self.assertFalse(startsoon.free(self.config, "prs"), "its one worker busy")
        self.assertTrue(startsoon.free(self.config, "mine"), "the other queue's worker is its own")
        self.config["auto_review"]["at_once"]["prs"] = 2
        self.assertTrue(startsoon.free(self.config, "prs"), "two workers, one busy")
        self.config["auto_review"]["at_once"]["prs"] = 1
        self.running({"repo": "api", "pr": 215, "startedAt": stamp(0), "passEndedAt": stamp(1)})
        self.assertTrue(startsoon.free(self.config, "prs"), "a pass that ended (its window open) takes none")


class AfterLook(State):
    """The check's step 4 for one repo, right after its look: its events queued, the start step now while a PR
    reviews worker is free."""

    LINES = ["PR 215 (2 lines): new · review: auto", "PR 209 (291 lines): pushed · review: notify only"]

    def look(self, waits, repo=API, off=False):
        queued = []
        with mock.patch.object(background, "queue", side_effect=lambda c, r, n, *a, **k: queued.append((r["name"], n)) or []), \
                mock.patch.object(background, "tick", return_value=[("started", None)]) as tick, \
                mock.patch.object(background, "tell") as tell, \
                mock.patch.object(prwatch, "off_state", return_value={"since": "x"} if off else None):
            result = startsoon.after_look(self.config, repo, self.LINES, waits)
        return result, queued, tick, tell

    def test_with_a_free_worker_its_events_are_queued_and_the_start_step_runs_now(self):
        waits = [(API, 215, 2, "auto", self.LINES[0]), (WEB, 80, 9, "auto", "PR 80 (9 lines): new · review: auto")]
        result, queued, tick, tell = self.look(waits)
        self.assertEqual(queued, [("api", 215)], "only this repo's: web is queued after its own look")
        self.assertEqual(result, waits[:1], "what the end of the check must not queue again")
        tick.assert_called_once_with(self.config, {"api": {215, 209}}, skip=set())   # its PRs that need no pass leave first
        self.assertIn(mock.call(self.config, [("started", None)]), tell.call_args_list, "what it started is said")

    def test_with_every_worker_busy_it_is_queued_and_waits(self):
        self.running({"repo": "web", "pr": 77, "startedAt": stamp(0)})
        result, queued, tick, _ = self.look([(API, 215, 2, "auto", self.LINES[0])])
        self.assertEqual((result, queued), ([(API, 215, 2, "auto", self.LINES[0])], [("api", 215)]))
        tick.assert_not_called()

    def test_an_event_outside_the_hours_or_after_shut_down_starts_nothing(self):
        for waits, off in (([(API, 215, 2, "hours", self.LINES[0])], False), ([(API, 215, 2, None, self.LINES[0])], False),
                           ([(API, 215, 2, "auto", self.LINES[0])], True), ([], False)):
            with self.subTest(waits=waits, off=off):
                result, queued, tick, _ = self.look(waits, off=off)
                self.assertEqual(result, waits, "queued (or taken off) as an event is")
                tick.assert_not_called()

    def test_while_a_start_fails_only_the_end_of_the_check_tries_it(self):
        """A folder, clone or fetch that fails (failing.json): that repo's PRs are left out of the start right after a
        look, the others start; a start that fails for every PR (not logged in, tmux): none starts there. The end of
        the check tries them, once per check as before."""
        self.put("failing.json", {"web": {"why": "git fetch failed", "since": stamp(0)}})
        _, queued, tick, _ = self.look([(API, 215, 2, "auto", self.LINES[0])])
        tick.assert_called_once_with(self.config, {"api": {215, 209}}, skip={"web"})
        self.put("failing.json", {"": {"why": "not logged in", "since": stamp(0)}})
        _, queued, tick, _ = self.look([(API, 215, 2, "auto", self.LINES[0])])
        self.assertEqual(queued, [("api", 215)], "queued at its look all the same")
        tick.assert_not_called()

    def test_a_failure_is_said_and_left_to_the_end_of_the_check(self):
        with mock.patch.object(background, "queue", side_effect=RuntimeError("disk full")), \
                mock.patch.object(background, "tick") as tick:
            result = startsoon.after_look(self.config, API, self.LINES, [(API, 215, 2, "auto", self.LINES[0])])
        self.assertEqual(result, [], "nothing counts as queued: the end of the check queues it")
        tick.assert_not_called()
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("api: background start after its look failed: disk full; the end of the check tries again",
                          log.read())

    def test_needs_are_the_prs_its_lines_name(self):
        self.assertEqual(startsoon.needs_of(self.LINES + ["api: 3 open PRs to review", "PR x: odd"]), {215, 209})


if __name__ == "__main__":
    unittest.main()
