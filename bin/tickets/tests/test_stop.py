"""Stop on a ticket's card (stop.py, through api.py's POST /api/tickets/stop): PR Watch's session on it ends, its record
first, then its window; the row says "You stopped it" with Resume, and Resume starts it again in the same repo; a
start still making its worktree is given up without a window to close; a window that does not close says so in
Errors and the stop stays; nothing to stop is refused. On the test kit, with the fake acts of startfixtures; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files, statemachine  # noqa: E402
from tickets import api, door, own, start, starts, stop, work  # noqa: E402
from tickets.tests.startfixtures import REPOS, Setup, row  # noqa: E402

RECORD = {"key": "ABC-8", "title": "ABC-8's title", "repo": "api", "why": "the only repo PR Watch watches",
          "state": "started", "at": "2026-10-06T09:00:00Z", "session": "s1", "name": "ABC-8 · Implementing",
          "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}


class Stop(Setup):

    def started(self, kit, **more):
        files.write_json(starts.path(self.state), {"ABC-8": dict(RECORD, **more)})
        work.step(self.state, "ABC-8", "build", kit.clock())

    def test_its_session_ends_its_record_first_and_the_row_has_resume(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit)
        seen = []
        self.acts.close = lambda config, record, why: seen.append((starts.kept(self.state)["ABC-8"]["state"],
                                                                  record["session"], why))
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(seen, [("ended", "s1", stop.STOPPED)], "the record said so before the window closed")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["state"], kept["error"], kept["byYou"], kept["at"]),
                         ("ended", stop.STOPPED, True, "2026-10-06T10:00:00Z"))
        self.assertEqual(kit.lines, ["ABC-8: Stop on My tickets: PR Watch's session on it ended; its branch, "
                                     "worktree and plan stay"])
        line = own.line(kept, work.record(self.state, "ABC-8"), None)
        self.assertEqual((line["text"], line["title"], line["button"]["label"]),
                         ("you stopped it. Resume goes on from its plan.", own.STOPPED, "Resume"))
        self.assertEqual(start.start(kit, self.state, lambda config: {}, self.acts, "ABC-8"), (200, {"ok": True}),
                         "Resume: its own session ended, so it starts again")
        again = starts.kept(self.state)["ABC-8"]
        self.assertEqual((again["state"], again["repo"], "byYou" in again), ("starting", "api", False))

    def test_a_start_still_making_its_worktree_is_given_up_with_no_window_to_close(self):
        kit = self.kit([row("ABC-8")])
        files.write_json(starts.path(self.state), {"ABC-8": dict(RECORD, state="starting")})
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8")[0], 200)
        self.assertEqual((starts.kept(self.state)["ABC-8"]["state"], self.acts.closed), ("ended", []))

    def test_a_window_that_does_not_close_says_so_and_the_stop_stays(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)

        def broken(config, record, why):
            raise OSError("tmux: no server running")
        self.acts.close = broken
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "ended")
        self.assertEqual([args[:3] for kind, args, _ in kit.reported if kind == "report"],
                         [(start.SOURCE, "warning", "ABC-8: Stop did not close the window of PR Watch's session: "
                                                    "tmux: no server running")])

    def test_nothing_to_stop_is_refused(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8"), (409, {
            "ok": False, "message": "PR Watch's session is not on ABC-8"}))
        self.started(kit, state="ended", error="exit 1")
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8"), (409, {
            "ok": False, "message": "ABC-8's session has ended: there is nothing to stop"}))
        self.assertEqual((self.acts.closed, kit.lines), ([], []))

    def test_the_route_answers_with_the_tab_drawn_again(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        status, got = api.routes(kit, lambda config: {}, self.acts)["POST", api.STOP]({"key": "ABC-8"}, self.state)
        shown = got["answer"]["groups"][0]["rows"][0]
        self.assertEqual((status, shown["now"]["text"], shown["button"]["label"], shown["card"]["stop"]),
                         (200, "you stopped it. Resume goes on from its plan.", "Resume", False))

    def test_a_stop_with_an_old_version_is_refused_and_with_the_current_one_it_stops(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        api.step(self.state, "ABC-8", "test", kit.clock())
        shown = lambda: api.answer(kit, self.state, lambda config: {}, self.acts)["versions"]["ABC-8"]
        old = shown()
        api.step(self.state, "ABC-8", "pr", kit.clock())         # the ticket moved since the page showed it
        self.assertNotEqual(shown(), old)
        press = api.routes(kit, lambda config: {}, self.acts)["POST", api.STOP]
        before = len(self.log())
        status, got = press({"key": "ABC-8", "version": old}, self.state)
        self.assertEqual((status, got["ok"], got["message"]), (409, False, door.STALE))
        self.assertIn("groups", got["answer"], "the page draws it again")
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "started")
        added = self.log()[before:]
        self.assertEqual(len(added), 1, added)
        self.assertIn("refused click Stop on ABC-8", added[0])
        self.assertEqual(press({"key": "ABC-8", "version": shown()}, self.state)[0], 200)
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "ended")

    def test_the_versions_the_tab_shows_are_those_after_the_sweep_moved_an_ended_session(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        self.acts.ended = lambda config, record: "exit 1"        # its window is gone: the sweep ends it
        shown = api.answer(kit, self.state, lambda config: {}, self.acts)["versions"]
        self.assertEqual(starts.kept(self.state)["ABC-8"]["state"], "ended")
        self.assertEqual(shown["ABC-8"], door.token(self.state, "ABC-8"))

    def log(self):
        with open(os.path.join(self.state, statemachine.LOG)) as source:
            return source.read().splitlines()


if __name__ == "__main__":
    unittest.main()
