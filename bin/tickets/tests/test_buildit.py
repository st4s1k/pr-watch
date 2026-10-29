"""Build it (start.py's build()): it tells the session and moves nothing; a second press is refused; a message held
for approval says where to approve it; a window that cannot start again or a messenger that breaks gives Build it
back. On the test kit, with fake acts; seconds."""
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import api, pick, start, starts, work  # noqa: E402
from tickets.tests.startfixtures import (  # noqa: E402
    REPOS, ISSUE, MOVES, TO_DO, TRANSITIONS, row, Setup)


class BuildIt(Setup):

    def started(self, kit, step="planned", **more):
        files.write_json(starts.path(self.state), {"ABC-8": dict({
            "key": "ABC-8", "repo": "api", "why": pick.ONLY, "state": "started", "at": "2026-10-06T10:00:00Z",
            "session": "s1", "name": "ABC-8 · Implementing", "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}, **more)})
        work.step(self.state, "ABC-8", step, kit.clock())

    def test_build_it_tells_the_session_and_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual([text[:24] for _, text in self.acts.messages], ["PR Watch: Build it. Your"])
        self.assertNotIn("In Progress", self.acts.messages[0][1], "the session is not told PR Watch moves it")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((self.jira.calls, kept["build"], "moved" in kept), ([], "2026-10-06T10:00:00Z", False))
        self.assertEqual(kit.lines, ["ABC-8: Build it on My tickets: its session was told"])
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[0], 409, "once")

    def test_build_it_that_starts_the_window_on_the_building_model_is_not_told_again(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit, kind="planning", model="opus", effort="high")
        self.acts.moved = {"kind": "building", "model": "sonnet", "effort": "high"}
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(([text[:24] for _, text in self.acts.moves], self.acts.messages),
                         (["PR Watch: Build it. Your"], []), "the word is the window's first message")
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual((kept["kind"], kept["model"], kept["effort"], kept["build"]),
                         ("building", "sonnet", "high", "2026-10-06T10:00:00Z"), "its row says what it runs on now")
        self.assertEqual(kit.lines, ["ABC-8: Build it on My tickets: its session was told"])

    def test_a_limit_of_the_usage_tab_holds_build_it_and_nothing_is_kept(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)
        kit.on("pass.start", lambda config, kind, now: {"limit": "5 h window", "until": "2026-10-06T12:10:00Z"}
               if kind == "building" else None)
        status, answer = start.build(kit, self.state, self.acts, "ABC-8")
        self.assertEqual((status, answer["ok"], answer["message"].startswith("Waits: 5 h window · ")), (409, False, True))
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual(("build" in kept, self.acts.messages), (False, []), "Build it again once the limit lifts")

    def test_a_window_that_cannot_start_again_gives_build_it_back(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit, kind="planning", model="opus", effort="high")

        def refused(config, record, text, story):
            raise RuntimeError("tmux: no server")
        self.acts.switch = refused
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: tmux: no server")}))
        kept = starts.kept(self.state)["ABC-8"]
        self.assertEqual(("build" in kept, kept["model"]), (False, "opus"), "Build it again once it can start")

    def test_a_second_press_while_the_first_tells_is_refused(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        told = self.acts.tell

        def meanwhile(config, record, text):                 # the other tab presses while this one tells
            self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {
                "ok": False, "message": "Its plan is not waiting for Build it"}))
            return told(config, record, text)
        self.acts.tell = meanwhile
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[0], 200)
        self.assertEqual(len(self.acts.messages), 1, "told once")

    def test_a_message_held_for_approval_says_where_to_approve_it_and_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.acts.told = ("held", "waiting for approval in the session")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual(starts.kept(self.state)["ABC-8"]["held"], "waiting for approval in the session")
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "report"], [("My tickets", "info")],
                         "the Errors panel says where to approve it")
        work.step(self.state, "ABC-8", "build", kit.clock())
        start.sweep(kit, self.state, self.acts)
        self.assertEqual(self.jira.calls, [], "the session builds: still no move")

    def test_a_session_the_message_does_not_reach_moves_nothing(self):
        kit = self.kit([row("ABC-8")], jira_answers={ISSUE: TO_DO, MOVES: TRANSITIONS})
        self.started(kit)
        self.acts.told = ("not reached", "the session is gone: no process of it runs")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: the session is gone: no process of it runs")}))
        self.assertEqual((self.jira.calls, "build" in starts.kept(self.state)["ABC-8"]), ([], False),
                         "Build it again once the session hears it")

    def test_a_messenger_that_breaks_gives_build_it_back(self):
        kit = self.kit([row("ABC-8")])
        self.started(kit)

        def broken(config, record, text):
            raise OSError("the session list does not read")
        self.acts.tell = broken
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (409, {"ok": False, "message": (
            "Its session did not get Build it: the session list does not read")}))
        self.assertNotIn("build", starts.kept(self.state)["ABC-8"], "Build it shows again")

    def test_a_prompt_in_its_sessions_window_says_approve_in_its_session(self):
        """Bug (2026-10-13): PR Watch's session on a ticket runs in auto mode, which still falls back to a prompt after
        3 blocks in a row or 20 in all. The tab asks the record's session (Acts' prompted): the row is amber."""
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.started(kit, "build")
        table = api.routes(kit, lambda config: {}, self.acts)
        self.assertEqual(table["GET", api.TICKETS]({}, self.state)[1]["groups"][0]["rows"][0]["now"]["text"],
                         "it builds the change.")
        self.acts.prompts.add("s1")
        now = table["GET", api.TICKETS]({}, self.state)[1]["groups"][0]["rows"][0]["now"]
        self.assertEqual((now["kind"], now["tone"], now["text"]), ("asks", "you", "approve what waits in its session."))

    def test_only_a_plan_waiting_for_it_and_only_a_session_of_pr_watchs(self):
        kit = self.kit([row("ABC-8")])
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[1]["message"], "PR Watch's session is not on ABC-8")
        self.started(kit, step="plan")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8")[1]["message"], "Its plan is not waiting for Build it")
        self.assertEqual(self.acts.messages, [])
