"""A ticket's session moves to the repo your user named (repomove.py, `pr-watch-ctl.sh repo`): its story's start turns
"starting" in that repo, why "you named <repo>", with the old session's window and worktree for the start to leave;
its plan, question and answer go, its notes stay; then the start is launched. A repo PR Watch does not watch, the same
repo, a ticket whose draft PR is open and a ticket no session of PR Watch's is on are refused with why; on a claimed
ticket it says stop. Stop while it moves, and a move's start that never finished, end the old session too; Start after
a move's start failed starts it again in the repo you named. On the test kit, with the fake acts of startfixtures;
seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import api, card, claims, plan, repomove, start, starts, stop, storystart, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402

RECORD = {"key": "ABC-11", "title": "ABC-11's title", "repo": "api", "why": "the first repo", "state": "started",
          "at": "2026-10-06T09:00:00Z", "session": "s1", "name": "ABC-1 · Implementing",
          "tmux": "pr-watch+dev-api-ABC-1", "where": "/w/api-ABC-1", "build": "2026-10-06T09:30:00Z",
          "waiting": ["ABC-12"]}
QUESTION = "Can you restart this ticket on the web repo?"


class Move(Setup):

    def started(self, kit, **more):
        files.write_json(starts.path(self.state), {"ABC-1": dict(RECORD, **more)})
        work.ask(self.state, "ABC-11", QUESTION, kit.clock())

    def move(self, kit, name):
        return repomove.move(kit, self.state, self.acts, "ABC-11", name)

    def refused(self, kit, name):
        with self.assertRaises(ValueError) as refusal:
            self.move(kit, name)
        return str(refusal.exception)

    def test_it_moves_to_the_repo_you_named_its_question_and_plan_gone_its_notes_kept(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        folder = work.folder(self.state, "ABC-11")
        files.write_text(os.path.join(folder, plan.FILE), "# ABC-11\nRepo: api\n")
        files.write_text(os.path.join(folder, "notes.md"), "The test lives in web.\n")
        self.assertEqual(self.move(kit, "web"), repomove.MOVES.format(key="ABC-11", repo="web"))
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["state"], kept["repo"], kept["why"], kept["at"], kept["waiting"]),
                         ("starting", "web", "you named web", "2026-10-06T10:00:00Z", ["ABC-12"]))
        self.assertEqual(kept["from"], {"repo": "api", "tmux": "pr-watch+dev-api-ABC-1", "where": "/w/api-ABC-1",
                                        "session": "s1"}, "what the start leaves first")
        self.assertNotIn("build", kept, "Build it said yes to the plan that went")
        self.assertEqual(self.acts.launched, [(self.state, "ABC-1")])
        said = work.record(self.state, "ABC-11")
        self.assertEqual([said.get(name) for name in ("question", "asked", "answer", "step")], [None] * 4)
        self.assertEqual([os.path.exists(os.path.join(folder, name)) for name in (plan.FILE, "notes.md")],
                         [False, True], "the plan was for api")
        shown = card.card(kept, said, None)
        self.assertEqual((shown["repo"]["name"], shown["repo"]["why"], shown.get("question")),
                         ("web", "you named web", None))
        self.assertEqual(kit.lines, ["ABC-11: you named web: PR Watch moves its session there from api"])

    def test_a_repo_not_watched_and_the_same_repo_are_refused_and_nothing_moves(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        self.assertEqual(self.refused(kit, "trading"), "trading is not watched by PR Watch: api, web")
        self.assertEqual(self.refused(kit, "api"), "ABC-11 is in api already")
        self.assertEqual(starts.kept(self.state)["ABC-1"], RECORD)
        self.assertEqual((work.record(self.state, "ABC-11")["question"], self.acts.launched), (QUESTION, []))

    def test_after_its_draft_pr_it_stays(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        work.step(self.state, "ABC-11", work.PUSH, kit.clock())
        self.assertEqual(self.refused(kit, "web"), "its PR is open in api: it stays there")
        self.assertEqual((starts.kept(self.state)["ABC-1"]["repo"], self.acts.launched), ("api", []))

    def test_no_session_of_pr_watch_s_on_it_is_refused(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit, state="ended")
        self.assertEqual(self.refused(kit, "web"), "PR Watch's session is not on ABC-11")
        files.write_json(starts.path(self.state), {})
        self.assertEqual(self.refused(kit, "web"), "PR Watch's session is not on ABC-11")

    def test_a_ticket_you_claimed_says_stop_and_nothing_moves(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        claims.claim(self.state, "ABC-1", "a terminal", kit.clock())
        with self.assertRaises(api.Claimed):
            api.move_repo(kit, self.state, self.acts, "ABC-11", "web")
        self.assertEqual((starts.kept(self.state)["ABC-1"], self.acts.launched), (RECORD, []))


    def test_stop_while_it_moves_ends_the_old_session_too(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        self.move(kit, "web")
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-11"), (200, {"ok": True}))
        self.assertEqual(self.acts.closed, [("s1", stop.STOPPED)], "the old window is only in its from")

    def test_a_move_s_start_that_never_finished_ends_the_old_session_too(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", subtask=True)])
        self.started(kit)
        self.move(kit, "web")
        moving = starts.kept(self.state)["ABC-1"]
        files.write_json(starts.path(self.state), {"ABC-1": dict(moving, at="2026-10-06T09:00:00Z")})
        start.sweep(kit, self.state, self.acts)
        self.assertEqual((starts.kept(self.state)["ABC-1"]["state"], self.acts.closed),
                         ("failed", [("s1", "its start did not finish")]))

    def test_start_after_a_move_s_start_failed_starts_it_again_in_the_repo_you_named(self):
        kit = self.kit([row("ABC-1"), row("ABC-11", "In Progress", "indeterminate", subtask=True)])
        self.started(kit, moved="ABC-11 moved to In Progress")
        self.move(kit, "web")
        moving = starts.kept(self.state)["ABC-1"]
        failed = dict(moving, state="failed", error="no clone of web here")
        files.write_json(starts.path(self.state), {"ABC-1": failed})
        self.assertEqual(storystart.again(failed, [row("ABC-11", "In Progress", "indeterminate", subtask=True)]),
                         "ABC-11", "the story's row has Start for it")
        self.assertEqual(start.start(kit, self.state, lambda config: {}, self.acts, "ABC-11"), (200, {"ok": True}),
                         "In Progress since its Build it: Start still takes it up")
        kept = starts.kept(self.state)["ABC-1"]
        self.assertEqual((kept["state"], kept["repo"], kept["why"], kept["from"], kept["moved"]),
                         ("starting", "web", "you named web", moving["from"], "ABC-11 moved to In Progress"))


if __name__ == "__main__":
    unittest.main()
