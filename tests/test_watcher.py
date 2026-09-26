"""One watcher cycle (bin/pr-watchd.py) at a time, in a sandbox with the fake gh."""
import json
import os
import re
import shutil
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]


def health(box):
    return json.loads(box.state_file("health.json") or "{}")


def comment_reads(box):
    """The PRs whose comments the guard read to find its note ("web#77"); the "since" reads of the
    watch step are not these."""
    reads = (re.match(r"^repos/acme/(\w+)/issues/(\d+)/comments\?(?!since=)", arg)
             for call in box.calls() for arg in call.get("args", []))
    return {f"{read.group(1)}#{read.group(2)}" for read in reads if read}


class Watcher(unittest.TestCase):
    def test_guard_holds_stale_prs_and_links_the_notification(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            posted = {m["path"]: m["input"]["body"] for m in box.mutations() if m["method"] == "POST"}
            self.assertEqual(sorted(posted), ["repos/acme/web/pulls/77/reviews", "repos/acme/web/pulls/81/reviews"])
            self.assertTrue(posted["repos/acme/web/pulls/77/reviews"].startswith("Checks ran against main@c0c0c0c"))
            self.assertTrue(posted["repos/acme/web/pulls/81/reviews"].startswith("The branch conflicts with main"))
            held = [n for n in box.notifications() if "web #77 held: checks ran on old main" in n]
            self.assertTrue(held, box.notifications())
            self.assertIn("-open", held[0])
            self.assertEqual(held[0][held[0].index("-open") + 1], "https://github.com/acme/web/pull/77")
            self.assertEqual(held[0][held[0].index("-group") + 1], "web#77")
            state = health(box)
            self.assertEqual(state["lastGoodAt"], state["finishedAt"])
            self.assertEqual((state["repos"]["api"]["prs"], state["repos"]["web"]["prs"]), (5, 3))
            self.assertEqual(box.unhandled(), [])

    def test_wrong_login_posts_nothing_and_logs_once(self):
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.hosts(lambda h: h["github.com"].update(login="other-user"))
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual([m for m in box.mutations() if m["method"] != "AUTH"], [])
            failures = [line for line in box.state_file("actions.log").splitlines() if "block failed" in line]
            self.assertEqual(len(failures), 2, "one line per repo, not one per cycle")
            self.assertIn("gh is logged in as other-user, not octo-reviewer", failures[0])
            self.assertEqual(health(box)["repos"]["web"]["failures"], 2)

    def test_new_event_notification_is_short_and_opens_the_pr(self):
        with Sandbox() as box:
            box.run(CYCLE)
            notes = [n for n in box.notifications() if "api #215: new PR by lena" in n]
            self.assertTrue(notes, box.notifications())
            self.assertEqual(notes[0][notes[0].index("-open") + 1], "https://github.com/acme/api/pull/215")
            self.assertEqual(notes[0][notes[0].index("-subtitle") + 1], "review: auto")

    def test_paused_cycle_does_nothing(self):
        with Sandbox() as box:
            box.run([os.path.join(REPO, "bin", "prwatch.py"), "pause-write", "0"])
            calls = len(box.calls())
            box.run(CYCLE)
            self.assertEqual(len(box.calls()), calls)
            self.assertEqual(box.state_file(".pr-watchd.last"), "")

    def test_timed_pause_ends_by_itself(self):
        with Sandbox() as box:
            with open(os.path.join(box.state, ".pr-watchd.paused"), "w") as out:
                json.dump({"since": "2026-01-01T10:00:00Z", "until": "2026-01-01T11:00:00Z"}, out)
            box.run(CYCLE)
            self.assertFalse(os.path.exists(os.path.join(box.state, ".pr-watchd.paused")))
            self.assertIn("pr-watch resumed", box.state_file("events.log"))
            self.assertNotEqual(box.state_file(".pr-watchd.last"), "")

    def test_github_down_keeps_the_last_good_time(self):
        with Sandbox() as box:
            box.run(CYCLE)
            good = health(box)["lastGoodAt"]
            box.hosts(lambda h: h["github.com"].update(state="down"))
            box.run(CYCLE)
            state = health(box)
            self.assertEqual(state["lastGoodAt"], good)
            self.assertIsNotNone(state["badSince"])
            self.assertEqual({e["kind"] for e in state["repos"].values()}, {"down"})
            for line in box.state_file("actions.log").splitlines():   # gh's hint lines stay on the same line
                self.assertRegex(line, r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ ")

    def test_a_failure_is_logged_once_and_its_recovery_once(self):
        """Item: while GitHub was down, the second failing step ("block") was logged every cycle."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.hosts(lambda h: h["github.com"].update(state="down"))
            for _ in range(3):
                box.run(CYCLE)
            lines = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines()
                     if " failed: " in line or " still failing " in line]
            self.assertEqual(sorted(line.split(" failed: ")[0] for line in lines),
                             ["api block", "api watch", "web block", "web watch"], lines)
            self.assertEqual(sorted(health(box)["failing"]), ["api block", "api watch", "web block", "web watch"])
            box.hosts(lambda h: h["github.com"].update(state="ok"))
            box.run(CYCLE)
            box.run(CYCLE)
            back = [line.split(" ", 1)[1] for line in box.state_file("actions.log").splitlines() if " recovered " in line]
            self.assertEqual(sorted(line.split(" recovered ")[0] for line in back),
                             ["api block", "api watch", "web block", "web watch"], back)
            self.assertEqual(health(box)["failing"], {})

    def test_a_missing_repo_is_a_repo_error(self):
        """Item: "Could not resolve to a Repository" was counted as GitHub down."""
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r.update(
                error="GraphQL: Could not resolve to a Repository with the name 'acme/web'. (repository)"))
            box.run(CYCLE)
            state = health(box)
            self.assertEqual((state["repos"]["web"]["kind"], state["repos"]["api"]["ok"]), ("repo", True))

    def test_the_guard_never_holds_over_your_own_finding(self):
        """Item: the guard posted its hold on top of the reviewer's own finding (and could dismiss it later)."""
        with Sandbox() as box:
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            box.repo("acme/web", lambda r: r["reviews"].update({
                "77": [{"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."}],
                "81": [{"id": 8101, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T09:00:00Z", "body": "While reviewing the footer I found a bug."},
                       {"id": 8102, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                        "submitted_at": "2026-01-01T13:00:00Z",
                        "body": "The branch conflicts with main (now b0b0b0b), so no checks have run on 0810000. "
                                "Rebase on main and push so they run."}]}))
            def fine_81(r):                                # #81 now merges clean and its checks ran on the latest main:
                r["prs"][2].update(mergeable="MERGEABLE")  # before, the guard released its hold here
                r["runs"]["0810000000000000000000000000000000000081"] = [
                    {"name": "test", "status": "completed", "conclusion": "success",
                     "html_url": "https://github.com/acme/web/actions/runs/81",
                     "pull_requests": [{"base": {"sha": "b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0"}}]}]
            box.repo("acme/web", fine_81)
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            # #77 is stale: one plain comment says so; #81 is fine now: its hold stays on top of the finding
            self.assertEqual([(m["method"], m["path"]) for m in box.mutations() if m["method"] != "AUTH"],
                             [("POST", "repos/acme/web/issues/77/comments")], "no hold, no release")
            dry = box.run(CYCLE, env={"DRY_RUN": "1"}).stdout
            self.assertIn("CHECKED web PR 77: skipped: your own change request 7701 blocks it: CI on old main "
                          "already noted in a comment at this head", dry)
            self.assertIn("CHECKED web PR 81: skipped: your own change request 8101 blocks it", dry)

    def test_a_note_instead_of_a_hold_once_per_push(self):
        """The maintainer: on a PR my own change request blocks, a plain comment says main is stale."""
        head, pushed = "0770000000000000000000000000000000000077", "0771000000000000000000000000000000000077"
        with Sandbox() as box:
            box.repo("acme/web", lambda r: r["reviews"].update({"77": [
                {"id": 7701, "user": {"login": "octo-reviewer"}, "state": "CHANGES_REQUESTED",
                 "submitted_at": "2026-01-01T09:00:00Z", "body": "Please split this PR."}]}))
            posted = lambda: [m for m in box.mutations() if m["method"] != "AUTH" and "/77/" in m["path"]]
            box.run(CYCLE)
            self.assertEqual(posted(), [], "the guard is off in web: no note")
            box.edit_config(lambda c: c["repos"][1].update(blocker=True))
            dry = box.run(CYCLE, env={"DRY_RUN": "1"}).stdout
            self.assertIn("WOULD web PR 77: comment: Checks ran against main@c0c0c0c; main is now b0b0b0b.", dry)
            self.assertEqual(posted(), [], "a dry run posts nothing")
            box.run(CYCLE)
            self.assertEqual([(m["method"], m["path"]) for m in posted()],
                             [("POST", "repos/acme/web/issues/77/comments")], "one comment, no review, no dismissal")
            body = posted()[0]["input"]["body"]
            self.assertTrue(body.startswith("Checks ran against main@c0c0c0c; main is now b0b0b0b. "
                                            "Rebase on main and push so they run again."), body)
            self.assertTrue(body.endswith(f"<!-- pr-watch:stale-main {head} -->"), body)
            self.assertFalse([n for n in box.notifications() if any("web #77" in part for part in n)], "not a block")
            self.assertIn("web PR 77: comment: Checks ran against main@c0c0c0c", box.state_file("actions.log"))
            self.assertEqual(comment_reads(box), {"web#77"}, "comments are read only where a note is due")
            box.run(CYCLE)
            box.repo("acme/web", lambda r: r.update(main_sha="d0" * 20))   # main moves again, no push
            box.run(CYCLE)
            self.assertEqual(len(posted()), 1, "once per push")
            box.repo("acme/web", lambda r: r["issue_comments"].update({    # 100 other comments before the note
                "77": [{"id": 6000 + i, "user": {"login": "lena"}, "created_at": "2026-01-01T08:00:00Z",
                        "body": f"Comment {i}."} for i in range(100)] + r["issue_comments"]["77"]}))
            box.run(CYCLE)
            self.assertEqual(len(posted()), 1, "the note is found on the second page of comments")
            def push(r):
                r["prs"][0]["headRefOid"] = pushed
                r["runs"][pushed] = [dict(r["runs"][head][0], html_url="https://github.com/acme/web/actions/runs/78")]
            box.repo("acme/web", push)
            box.run(CYCLE)
            box.run(CYCLE)
            self.assertEqual([m["path"] for m in posted()], ["repos/acme/web/issues/77/comments"] * 2,
                             "one more after a push")
            self.assertTrue(posted()[1]["input"]["body"].endswith(f"<!-- pr-watch:stale-main {pushed} -->"))
            self.assertIn("main is now d0d0d0d", posted()[1]["input"]["body"])
            self.assertEqual(box.unhandled(), [])

    def test_first_look_reviews_nothing_by_itself(self):
        with Sandbox() as box:
            os.remove(os.path.join(box.state, ".reported.json"))       # a fresh install: nothing seen yet
            shutil.rmtree(os.path.join(box.state, "review"))
            before = len(box.state_file("events.log").splitlines())
            box.run(CYCLE)
            events = box.state_file("events.log").splitlines()[before:]
            self.assertEqual(len(events), 7, events)
            self.assertTrue(all(line.endswith("review: notify only (first look)") for line in events), events)
            self.assertEqual(box.state_file("review-count.json"), "")
            counts = [n for n in box.notifications() if any("open PRs to review" in part for part in n)]
            self.assertEqual(len(counts), 2, "one count per repo, not one per PR")
            box.repo("acme/api", lambda r: r["prs"].append({"number": 220, "title": "Later", "author": {"login": "mia"},
                                                              "headRefOid": "2" * 40, "additions": 5, "deletions": 1}))
            box.run(CYCLE)
            self.assertTrue(box.state_file("events.log").rstrip().endswith("api PR 220 (6 lines): new PR by mia: Later · review: auto"))
            self.assertEqual(json.loads(box.state_file("review-count.json")).popitem()[1], 1)


if __name__ == "__main__":
    unittest.main()
