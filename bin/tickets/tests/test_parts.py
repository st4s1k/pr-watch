"""A ticket's parts (parts.py): a plan's "Also in: <repo>: <change>" at step planned starts PR Watch's own session in
that watched repo, once ("<STORY>@<repo>", hidden from the story's loops); Build it, Stop and the story's Resume reach
it; it ends with the story's session, when that session moves on or the ticket stops, or once its PR merged; a
crashed one starts again once per run; "Merges first:" keeps the other PR after the first one's merge. On the test
kit, with fake acts and fake reads of GitHub; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import api, parts, pick, plan, prs, start, starts, stop, work  # noqa: E402
from tickets.tests.startfixtures import REPOS, row, Setup  # noqa: E402
from waits import api as waits  # noqa: E402


class Parts(Setup):

    STORY = {"key": "ABC-8", "title": "ABC-8's title", "repo": "api", "why": pick.ONLY, "state": "started",
             "session": "s1", "name": "ABC-8 · Implementing", "tmux": "pr-watch+dev-api-ABC-8", "where": "/w",
             "at": "2026-10-06T09:00:00Z", "full": True}

    def planned(self, kit, step="planned", **story):
        files.write_json(starts.path(self.state), {"ABC-8": dict(self.STORY, **story)})
        os.makedirs(work.folder(self.state, "ABC-8"), exist_ok=True)
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE),
                         "Repo: api\nAlso in: web: the Cancel button\n")
        work.step(self.state, "ABC-8", step, kit.clock())

    def follow(self, kit):
        parts.follow(kit, self.state, self.acts, prs.Reads(kit))

    def test_a_plan_also_in_web_at_planned_starts_a_second_session(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit, step="plan")
        self.follow(kit)
        self.assertEqual(self.acts.launched, [], "no part before the plan is ready")
        work.step(self.state, "ABC-8", "planned", kit.clock())
        self.follow(kit)
        part = starts.every(self.state)["ABC-8@web"]
        self.assertEqual((part["key"], part["repo"], part["state"], part["part"], part["change"], part["full"]),
                         ("ABC-8", "web", "starting", True, "the Cancel button", True), "the ticket's choice")
        self.assertEqual(part["first"], {"repo": "api", "name": "ABC-8 · Implementing"})
        self.assertEqual(self.acts.launched, [(self.state, "ABC-8@web")])
        self.assertEqual(list(starts.kept(self.state)), ["ABC-8"], "the story's loops never see a part")
        self.assertEqual(starts.parts(self.state, "ABC-8"), {"web": part})
        self.assertEqual(starts.split("ABC-8@web"), ("ABC-8", "web"))
        self.assertEqual(list(api.started(self.state)), ["ABC-8"], "My PRs' groups never see a part")
        self.assertEqual(parts.card(self.state, "ABC-8", "ABC-8"), [{"repo": "web", "state": "starting", "why": ""}])
        self.follow(kit)
        self.assertEqual(len(self.acts.launched), 1, "one session per repo")
        self.assertIsNone(starts.claim(self.state, "ABC-8@web", dict(part, at="later")), "claimed once")
        self.assertEqual(kit.lines, ["ABC-8: its plan names a change in web: PR Watch starts its session there"])

    def test_a_repo_not_watched_starts_nothing(self):
        kit = self.kit([row("ABC-8")], repos=REPOS[:1])
        self.planned(kit)
        self.follow(kit)
        self.assertEqual((self.acts.launched, starts.parts(self.state, "ABC-8")), ([], {}))

    def test_build_it_tells_each_part(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        files.write_json(starts.path(self.state), {
            "ABC-8": self.STORY, "ABC-8@web": dict(self.STORY, repo="web", part=True, session="s2"),
            "ABC-8@ops": dict(self.STORY, repo="ops", part=True, state="starting", session=None)})
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual([session for session, _ in self.acts.messages], ["s1", "s2"])
        every = starts.every(self.state)
        self.assertEqual((every["ABC-8@web"]["build"], "build" in every["ABC-8@ops"]), ("2026-10-06T10:00:00Z", False),
                         "one starting is never changed under its start")
        files.write_json(starts.path(self.state), dict(every, **{"ABC-8@ops": dict(every["ABC-8@ops"], state="started",
                                                                                     session="s3")}))
        self.follow(kit)
        self.assertEqual([session for session, _ in self.acts.messages], ["s1", "s2", "s3"], "told once it runs")
        self.follow(kit)
        self.assertEqual(len(self.acts.messages), 3, "once")

    def test_build_it_held_by_the_storys_session_still_reaches_its_parts(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        files.write_json(starts.path(self.state), {
            "ABC-8": self.STORY, "ABC-8@web": dict(self.STORY, repo="web", part=True, session="s2")})
        self.acts.told = ("held", "")
        self.assertEqual(start.build(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        self.assertEqual([session for session, _ in self.acts.messages], ["s1", "s2"])
        self.assertEqual(kit.lines[-1], "ABC-8: Build it: its session in web holds it for your approval")

    def test_a_part_ends_once_the_storys_session_is_on_another_ticket_or_its_ticket_stopped(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        part = dict(self.STORY, repo="web", part=True, session="s2", since=self.STORY["at"])
        files.write_json(starts.path(self.state), {"ABC-8": dict(self.STORY, key="ABC-9"), "ABC-8@web": part})
        self.follow(kit)
        self.assertEqual(self.acts.closed, [("s2", "the story's session is on ABC-9 now")])
        files.write_json(starts.path(self.state), {"ABC-8": self.STORY, "ABC-8@web": part})
        work.stop(self.state, "ABC-8", "reassigned to Ana", kit.clock())
        self.follow(kit)
        self.assertEqual(self.acts.closed[-1], ("s2", "its ticket stopped before the push: reassigned to Ana"))

    def test_a_crashed_part_starts_again_once_per_run_of_the_storys_session(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        files.write_json(starts.path(self.state), {"ABC-8": self.STORY, "ABC-8@web": dict(
            self.STORY, repo="web", part=True, state="ended", crashed=True, at="2026-10-06T09:30:00Z")})
        self.follow(kit)
        part = starts.every(self.state)["ABC-8@web"]
        self.assertEqual((part["state"], part["retried"], self.acts.launched),
                         ("starting", self.STORY["at"], [(self.state, "ABC-8@web")]))
        files.write_json(starts.path(self.state), dict(starts.every(self.state), **{"ABC-8@web": dict(
            part, state="ended", crashed=True, at="2026-10-06T10:00:00Z")}))
        self.follow(kit)
        self.assertEqual(len(self.acts.launched), 1, "once per run")

    def test_stop_ends_each_part(self):
        kit = self.kit([row("ABC-8")])
        files.write_json(starts.path(self.state), {
            "ABC-8": self.STORY, "ABC-8@web": dict(self.STORY, repo="web", part=True, session="s2")})
        self.assertEqual(stop.stop(kit, self.state, self.acts, "ABC-8"), (200, {"ok": True}))
        part = starts.every(self.state)["ABC-8@web"]
        self.assertEqual((part["state"], part["error"], part["byYou"]), ("ended", stop.STOPPED, True))
        self.assertEqual(self.acts.closed, [("s1", stop.STOPPED), ("s2", stop.STOPPED)])

    def test_a_part_ends_with_its_story_and_starts_again_on_its_resume(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        files.write_json(starts.path(self.state), {
            "ABC-8": dict(self.STORY, state="ended"), "ABC-8@web": dict(self.STORY, repo="web", part=True,
                                                                         session="s2", since="2026-10-06T09:00:00Z")})
        self.follow(kit)
        self.assertEqual(starts.every(self.state)["ABC-8@web"]["state"], "ended")
        self.assertEqual(self.acts.closed, [("s2", parts.STORY_ENDED)])
        files.write_json(starts.path(self.state), dict(starts.every(self.state), **{
            "ABC-8": dict(self.STORY, at="2026-10-06T11:00:00Z")}))
        self.follow(kit)
        self.assertEqual((starts.every(self.state)["ABC-8@web"]["state"], self.acts.launched),
                         ("starting", [(self.state, "ABC-8@web")]))

    def test_merges_first_keeps_the_other_pr_after_it_until_it_merges(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit, step="pr")
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE),
                         "Repo: api\nAlso in: web: the Cancel button\nMerges first: web\n")
        files.write_json(starts.path(self.state), {
            "ABC-8": self.STORY, "ABC-8@web": dict(self.STORY, repo="web", part=True, session="s2")})
        found = {"api": {"number": 201, "state": "open"}}

        class Reads:
            def newest(self, repo, key, since=""):
                return found.get(repo["name"])
        parts.follow(kit, self.state, self.acts, Reads())
        self.assertEqual(waits.after_of(self.state, "api#201"), {"pr": "web's PR", "closed": False},
                         "held from when it opens, before web has a PR")
        found["web"] = {"number": 45, "state": "open"}
        parts.follow(kit, self.state, self.acts, Reads())
        self.assertEqual(waits.after_of(self.state, "api#201"), {"pr": "web #45", "closed": False})
        self.assertIsNone(waits.after_of(self.state, "web#45"), "the first waits for nothing")
        found["web"] = {"number": 45, "state": "merged"}
        parts.follow(kit, self.state, self.acts, Reads())
        self.assertIsNone(waits.after_of(self.state, "api#201"))
        self.assertEqual(starts.every(self.state)["ABC-8@web"]["state"], "ended", "its PR merged: its session ends")
        self.assertIn("api#201 no longer waits: web #45 merged", kit.lines)

    def test_a_part_never_starts_again_in_the_storys_repo_or_once_its_ticket_stopped(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit)
        ended = dict(self.STORY, repo="web", part=True, state="ended", at="2026-10-06T08:00:00Z")
        files.write_json(starts.path(self.state), {"ABC-8": dict(self.STORY, repo="web"), "ABC-8@web": ended})
        self.follow(kit)
        files.write_json(starts.path(self.state), {"ABC-8": self.STORY, "ABC-8@web": ended})
        work.stop(self.state, "ABC-8", "reassigned to Ana", kit.clock())
        self.follow(kit)
        self.assertEqual(self.acts.launched, [])

    def test_the_card_lists_only_the_parts_of_the_ticket_the_story_works_on(self):
        kit = self.kit([row("ABC-8")])
        files.write_json(starts.path(self.state), {"ABC-8": self.STORY, "ABC-8@web": dict(
            self.STORY, key="ABC-7", repo="web", part=True, state="ended", error="its PR #45 merged")})
        self.assertEqual(parts.card(self.state, "ABC-8", "ABC-8"), [])
        self.assertEqual(parts.card(self.state, "ABC-8", "ABC-7"), [{"repo": "web", "state": "ended",
                                                                     "why": "its PR #45 merged"}])

    def test_an_old_merged_pr_of_a_reopened_ticket_never_settles_the_wait(self):
        kit = self.kit([row("ABC-8")])
        self.planned(kit, step="pr")
        files.write_text(os.path.join(work.folder(self.state, "ABC-8"), plan.FILE),
                         "Repo: api\nAlso in: web: the Cancel button\nMerges first: api\n")
        files.write_json(starts.path(self.state), {"ABC-8": self.STORY, "ABC-8@web": dict(
            self.STORY, repo="web", part=True, session="s2", since="2026-10-06T09:30:00Z")})

        class Reads:                                   # api has only #30, merged a week before: no PR of this plan
            def newest(self, repo, key, since=""):
                if repo["name"] == "web":
                    return {"number": 45, "state": "open"}
                return {"number": 30, "state": "merged"} if since < "2026-10-01" else None
        parts.follow(kit, self.state, self.acts, Reads())
        parts.follow(kit, self.state, self.acts, Reads())
        self.assertEqual(waits.after_of(self.state, "web#45"), {"pr": "api's PR", "closed": False})
        self.assertNotIn("merged", " ".join(kit.lines))


if __name__ == "__main__":
    unittest.main()
