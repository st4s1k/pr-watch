"""Auto-rebase (bin/rebase.py): a PR of yours behind main, rebased in pr-watch's own clone and pushed with lease by
the watcher's check, against a local bare remote and the fake gh."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]


class Rebase(unittest.TestCase):
    """api #199 is yours, on the branch "feature" of acme/api's local remote; main moves under it."""

    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        self.remote = os.path.join(box.home, "remotes", "acme", "api.git")
        self.mine = box.reference_repo("acme/api", {"README.md": "api\n", "app.txt": "one\ntwo\nthree\n"})
        self.work = os.path.join(box.home, "pushers", "acme", "api")
        self.head = self.branch({"feature.txt": "my change\n"})
        box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=self.head, headRefName="feature", baseRefName="main"))
        box.edit_config(lambda c: c.update(auto_rebase={"on": True}))

    @staticmethod
    def pr(data):
        return next(p for p in data["prs"] if p["number"] == 199)

    def branch(self, files, message="my change"):
        """A commit of yours on "feature" (from main the first time), pushed; returns its sha."""
        box, work = self.box, self.work
        known = box.git(work, "branch", "--list", "feature")
        box.git(work, "checkout", "-q", "feature" if known else "-b", *([] if known else ["feature"]))
        for path, text in files.items():
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        box.git(work, "add", "-A")
        box.git(work, "commit", "-q", "-m", message)
        box.git(work, "push", "-q", self.remote, "feature")
        sha = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        return sha

    def remote_head(self, ref="feature"):
        return self.box.git(self.remote, "rev-parse", ref)

    def cycle(self):
        result = self.box.run(CYCLE)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result

    def results(self):
        return json.loads(self.box.state_file(os.path.join("rebase", "api.json")) or "{}")

    def comments(self):
        return [m for m in self.box.mutations() if m.get("path") == "repos/acme/api/issues/199/comments"]

    def actions(self):
        return [line for line in self.box.state_file("actions.log").splitlines() if " api PR 199: " in line]

    def test_main_moves_the_pr_is_rebased_checked_pushed_with_lease_and_commented(self):
        self.box.edit_config(lambda c: c["repos"][0].update(auto_rebase={"check": "test -f feature.txt && echo checked"}))
        main = self.box.push_to("acme/api", {"other.txt": "someone else's change\n"}, "Add other (#12)")
        self.cycle()
        new = self.remote_head()
        self.assertNotEqual(new, self.head, "pushed")
        self.assertEqual(self.box.git(self.remote, "rev-parse", f"{new}^"), main, "on main's head")
        self.assertEqual(self.box.git(self.remote, "log", "-1", "--format=%an %s", new), "Test Author my change",
                         "your commit, as it was")
        result = self.results()["199"]
        self.assertEqual((result["state"], result["main"], result["head"], result["newHead"], result["patches"],
                          result["check"]), ("rebased", main, self.head, new, True, "passed"))
        self.assertEqual(result["text"], f"rebased on main {main[:7]}, patches unchanged, check passed")
        self.assertEqual(self.comments()[0]["fields"]["body"],
                         f"Rebased on main {main[:7]} after #12 merged: new head {new[:7]} (was {self.head[:7]}).\n"
                         "The changes are the same; only the base moved.\n"
                         "`test -f feature.txt && echo checked` passed after the rebase.", "only what its readers need")
        self.assertEqual(len(self.actions()), 1)
        self.assertIn(f"pushed {self.head[:7]} -> {new[:7]}", self.actions()[0])
        self.assertFalse(os.listdir(os.path.join(self.box.state, "checkouts", ".rebase")), "its worktree is gone")
        self.assertEqual(self.box.unhandled(), [])

    def test_a_pr_behind_already_is_rebased_at_the_first_check_and_one_on_main_is_left_alone(self):
        """Switching it on rebases what was behind before ("I want them rebased"); a PR on main's head is not pushed."""
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        self.cycle()
        self.assertEqual((self.remote_head(), self.comments(), self.results()), (self.head, [], {}), "off: nothing")
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": True}))
        self.cycle()
        rebased = self.remote_head()
        self.assertNotEqual(rebased, self.head)
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=rebased))
        self.cycle()
        self.assertEqual((self.remote_head(), len(self.comments()), self.results()["199"]["state"]),
                         (rebased, 1, "rebased"), "its own push: not again, and the card keeps what it did")
        self.box.repo("acme/api", lambda d: d["prs"].remove(self.pr(d)))
        self.cycle()
        self.assertEqual(self.results(), {}, "a PR no longer open is forgotten")

    def test_off_by_default(self):
        self.box.edit_config(lambda c: c.pop("auto_rebase"))
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.assertEqual((self.remote_head(), self.comments()), (self.head, []))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "rebase")))

    def test_a_fork_another_base_or_another_gh_login_is_left_alone(self):
        main = self.box.push_to("acme/api", {"other.txt": "x\n"})
        for change in ({"isCrossRepository": True}, {"baseRefName": "release"}):
            with self.subTest(change=change):
                self.box.repo("acme/api", lambda d: self.pr(d).update(dict({"isCrossRepository": False, "baseRefName": "main"}, **change)))
                self.cycle()
                self.assertEqual((self.remote_head(), self.comments(), self.results()), (self.head, [], {}))
        self.box.repo("acme/api", lambda d: self.pr(d).update(isCrossRepository=False, baseRefName="main"))
        self.box.hosts(lambda h: h["github.com"].update(login="other-user"))
        self.cycle()
        self.assertEqual((self.remote_head(), self.comments(), self.results()), (self.head, [], {}),
                         "gh posts as someone else: nothing is pushed")
        self.box.hosts(lambda h: h["github.com"].update(login="octo-reviewer"))
        self.cycle()
        self.assertEqual(self.box.git(self.remote, "rev-parse", "feature^"), main)

    def test_a_pr_whose_private_review_runs_waits_for_it(self):
        """Never during a review pass of the same PR: the watcher passes the PRs whose session is reviewing."""
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        code = ("import json, prwatch, rebase; config = prwatch.load(); repo = config['repos'][0]\n"
                "sessions = {'api#199': {'phase': 'reviewing'}, 'api#7': {'phase': 'open'}, 'web#8': {'phase': 'reviewing'}}\n"
                "busy = rebase.busy(sessions, 'api'); print(json.dumps(sorted(busy)))\n"
                "mine = [{'number': 199, 'head': '%s', 'base': 'main', 'branch': 'feature', 'cross': False}]\n"
                "rebase.run_repo(config, repo, mine, busy)") % self.head
        result = self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": os.path.join(REPO, "bin")})
        self.assertEqual((result.returncode, result.stdout.strip()), (0, "[199]"), result.stderr)
        self.assertEqual((self.remote_head(), self.results()), (self.head, {}), "tried at a later check")

    def skipped(self, why, text):
        result = self.results()["199"]
        self.assertEqual((result["state"], result["why"]), ("skipped", why), result)
        self.assertIn(text, result["text"])
        self.assertEqual((self.remote_head(), self.comments()), (self.head, []), "nothing pushed, nothing posted")
        records = [json.loads(line) for line in self.box.state_file("errors.log").splitlines()]
        self.assertTrue([r for r in records if r["severity"] == "warning" and text in r["message"]], records)
        self.assertTrue(self.actions() and text in self.actions()[-1], self.actions())
        return result

    def test_a_conflict_skips_and_the_same_pair_is_not_tried_again(self):
        self.branch({"app.txt": "one\nmine\nthree\n"})
        head = self.remote_head()
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=head))
        self.head = head
        main = self.box.push_to("acme/api", {"app.txt": "one\ntheirs\nthree\n"})
        self.cycle()
        self.assertEqual(self.skipped("conflicts", "conflicts with main in app.txt")["files"], ["app.txt"],
                         "the files, for the card's line and its Copy as prompt")
        tried = len(self.actions())
        self.cycle()
        self.assertEqual(len(self.actions()), tried, "the same main and head: not tried again")
        self.box.push_to("acme/api", {"app.txt": "one\nmine\nthree\n"})   # main moves: tried again, and it goes
        self.cycle()
        self.assertNotEqual(self.remote_head(), head)
        self.assertNotEqual(self.results()["199"]["main"], main)

    def test_a_failed_check_skips_with_its_last_lines(self):
        self.box.edit_config(lambda c: c["repos"][0].update(auto_rebase={"check": "echo compiling; echo 'Test x failed'; exit 3"}))
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        result = self.skipped("check", "the check failed")
        self.assertEqual(result["detail"], "compiling\nTest x failed")

    def test_commits_by_someone_else_skip(self):
        self.box.repo("acme/api", lambda d: d.update(pr_commits={"199": [
            {"author": {"login": "octo-reviewer"}, "commit": {"author": {"email": "me@example.com"}}},
            {"author": {"login": "mia"}, "commit": {"author": {"email": "mia@example.com"}}}]}))
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.skipped("foreign", "the branch has commits by mia")

    def test_your_local_unpushed_commit_or_uncommitted_change_skips(self):
        box, mine = self.box, self.mine
        box.edit_config(lambda c: c["repos"][0].update(folder=mine))
        box.git(mine, "fetch", "-q", "origin")
        box.git(mine, "checkout", "-q", "-b", "feature", "origin/feature")
        with open(os.path.join(mine, "feature.txt"), "w") as out:
            out.write("not committed\n")
        box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.skipped("dirty", "your checkout of feature has uncommitted changes")
        box.git(mine, "commit", "-q", "-am", "local only")
        box.push_to("acme/api", {"other.txt": "y\n"})       # main moves: tried again
        self.cycle()
        self.skipped("unpushed", "your local branch feature has commits not on GitHub")

    def test_a_push_made_meanwhile_is_never_overwritten(self):
        other = os.path.join(self.box.home, "other")
        self.box.git(self.box.home, "clone", "-q", "-b", "feature", self.remote, other)
        sneak = (f"git -C {other} -c user.name=x -c user.email=x@example.com commit -q --allow-empty -m meanwhile"
                 f" && git -C {other} push -q origin feature")
        self.box.edit_config(lambda c: c["repos"][0].update(auto_rebase={"check": sneak}))
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        meanwhile = self.box.git(other, "rev-parse", "HEAD")
        self.assertEqual(self.box.git(self.remote, "rev-parse", "feature"), meanwhile, "their push stays")
        result = self.results()["199"]
        self.assertEqual((result["state"], result["why"]), ("skipped", "lease"))
        self.assertIn("pushed meanwhile", result["text"])
        self.assertEqual(self.comments(), [])


class KeepsReview(unittest.TestCase):
    """A rebase that changes no patch keeps its review: Auto-rebase's push of api #199 with its patches unchanged
    moves the private review to the new head; changed patches get one private review that reads only what changed.
    Your own rebase, pushed by hand, does the same (bin/pushcarry.py). Automatic review on, #199 the only PR."""
    pr = staticmethod(Rebase.pr)
    setUp_rebase, branch, remote_head, cycle, results, comments, actions = (
        Rebase.setUp, Rebase.branch, Rebase.remote_head, Rebase.cycle, Rebase.results, Rebase.comments,
        Rebase.actions)

    def setUp(self):
        self.setUp_rebase()
        self.box.background_on()
        self.box.repo("acme/api", lambda d: d.update(prs=[p for p in d["prs"] if p["number"] == 199]))

    def reviewed_at(self, head, findings, **more):
        folder = os.path.join(self.box.state, "self-review", "api")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "199.json"), "w") as out:
            json.dump(dict({"repo": "api", "pr": 199, "head": head, "reviewedAt": "2026-10-02T09:00:00Z",
                            "summary": "s", "findings": findings, "fixed": [], "previousHead": None,
                            "pushSeen": None}, **more), out)

    def below(self, files, *how):
        """The PR below #199: a commit on "below" (made from main the first time) in your folder that writes `files`
        (`how`: --amend), pushed over the branch; returns its sha."""
        work = self.work
        known = self.box.git(work, "branch", "--list", "below")
        self.box.git(work, "checkout", "-q", *(["below"] if known else ["-b", "below"]))
        for path, text in files.items():
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        self.box.git(work, "add", "-A")
        self.box.git(work, "commit", "-q", *how, "-m", "the PR below")
        self.box.git(work, "push", "-q", "-f", self.remote, "below")
        sha = self.box.git(work, "rev-parse", "HEAD")
        self.box.git(work, "checkout", "-q", "main")
        return sha

    def rebase_by_hand(self, *onto, change=None):
        """Your own rebase of "feature" in your folder (git rebase <onto>), `change` ({path: text}) written into its
        commit when given, pushed over the branch; the PR at the new head. Returns it."""
        work = self.work
        self.box.git(work, "checkout", "-q", "feature")
        self.box.git(work, "rebase", "-q", *onto)
        for path, text in (change or {}).items():
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        if change:
            self.box.git(work, "commit", "-q", "-a", "--amend", "--no-edit")
        self.box.git(work, "push", "-q", "-f", self.remote, "feature")
        new = self.box.git(work, "rev-parse", "HEAD")
        self.box.git(work, "checkout", "-q", "main")
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        return new

    def record(self):
        return json.loads(self.box.state_file(os.path.join("self-review", "api", "199.json")))

    def queued(self):
        return [line for line in self.actions() if "private review" in line and "queued" in line]

    def test_patches_unchanged_the_review_moves_to_the_new_head_and_nothing_is_queued(self):
        """Seen right after Auto-rebase shipped: its own pushes of two PRs started two full private reviews of
        identical code."""
        self.reviewed_at(self.head, [
            {"id": "f1", "file": "app.txt", "line": 3, "problem": "Three is wrong.", "fix": "x", "since": "new",
             "mark": "done", "link": "old"},
            {"id": "f2", "file": "feature.txt", "line": 1, "problem": "Say why.", "fix": "y", "since": "new",
             "mark": "", "link": "old"}])
        main = self.box.push_to("acme/api", {"app.txt": "zero\nzero again\none\ntwo\nthree\n"})
        self.cycle()
        new = self.remote_head()
        self.assertEqual(self.results()["199"]["patches"], True)
        record = self.record()
        self.assertEqual(record["head"], new)
        self.assertEqual([(f["id"], f["file"], f["line"], f["mark"]) for f in record["findings"]],
                         [("f1", "app.txt", 5, "done"), ("f2", "feature.txt", 1, "")],
                         "same findings and marks; app.txt's line moved with main's two new lines")
        self.assertEqual(record["findings"][0]["link"], f"https://github.com/acme/api/blob/{new}/app.txt#L5")
        self.assertEqual((record["carried"]["from"], record["carried"]["main"], record["carried"]["base"]),
                         (self.head, main, "main"))
        self.assertEqual(record["baseHead"], main, "the next rebase is compared from the main it moved onto")
        self.assertIn(f"private review of {self.head[:7]} carried over to {new[:7]}", "\n".join(self.actions()))
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        self.cycle()
        self.assertEqual(self.queued(), [], "the head it expects: no event, no private review")
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [])

    def test_patches_changed_one_private_review_that_reads_only_what_changed(self):
        old = self.branch({"app.txt": "one\ntwo\nTHREE\n"})
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=old))
        self.reviewed_at(old, [])
        main = self.box.push_to("acme/api", {"app.txt": "ONE\ntwo\nthree\n"})   # clean, but a context line moved
        self.cycle()
        new = self.remote_head()
        result = self.results()["199"]
        self.assertEqual((result["state"], result["patches"], result["changedFiles"]), ("rebased", False, ["app.txt"]),
                         result)
        self.assertIn("The rebase changed the patches in `app.txt`: worth a second look.",
                      self.comments()[0]["fields"]["body"])
        record = self.record()
        self.assertEqual((record["head"], record["rebase"]["to"], record.get("carried")), (old, new, None))
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        started = self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py"), "self-start", "api",
                                "199", "session-a"])
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        self.assertIn(f"after the rebase: pr-watch's Auto-rebase moved the PR from {old[:7]} onto main {main[:7]}, "
                      f"reviewed at {old[:7]}; git range-diff finds its patches changed. Read only what changed: git "
                      f"range-diff {result['oldBase']}..{old} {main}..{new}", started.stdout)
        self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py"), "self-end", "api", "199",
                      "session-a", "--none"])
        self.cycle()
        self.assertEqual(len(self.queued()), 1, self.actions())
        self.assertIn(f"pushed {new[:7]}: private review queued", self.queued()[0])

    def test_your_rebase_with_patches_unchanged_moves_the_review_and_queues_nothing(self):
        """Seen 2026-10-03: a session rebased a PR of the maintainer's right after a clean review, and the push queued a
        full private review of the same patches; only Auto-rebase's own push carried the review over."""
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        self.reviewed_at(self.head, [
            {"id": "f1", "file": "app.txt", "line": 3, "problem": "Three is wrong.", "fix": "x", "since": "new",
             "mark": "done", "link": "old"}])
        main = self.box.push_to("acme/api", {"app.txt": "zero\nzero again\none\ntwo\nthree\n"})
        new = self.rebase_by_hand("main")
        self.cycle()
        self.assertEqual(self.queued(), [], self.actions())
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [])
        record = self.record()
        self.assertEqual(record["head"], new)
        self.assertEqual([(f["id"], f["line"], f["mark"]) for f in record["findings"]], [("f1", 5, "done")],
                         "same finding and mark; its line moved with main's two new lines")
        self.assertEqual((record["carried"]["from"], record["carried"]["main"], record["carried"]["base"]),
                         (self.head, main, "main"), "the card says carried over")
        self.assertIn(f"private review of {self.head[:7]} carried over to {new[:7]}", "\n".join(self.actions()))
        self.cycle()
        self.assertEqual(self.queued(), [], "the next check sees the head it expects")

    def test_your_rebase_that_also_changes_a_patch_queues_a_pass(self):
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        self.reviewed_at(self.head, [])
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        new = self.rebase_by_hand("main", change={"feature.txt": "my change, reworded\n"})
        self.cycle()
        self.assertEqual(len(self.queued()), 1, self.actions())
        self.assertIn(f"pushed {new[:7]}: private review queued", self.queued()[0])
        record = self.record()
        self.assertEqual((record["head"], record.get("carried")), (self.head, None), "nothing carried")

    def test_your_rebase_with_main_merged_in_after_it_queues_a_pass(self):
        """A merge commit can hold any edit, and range-diff skips it: the patches look the same, never carried."""
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        self.reviewed_at(self.head, [])
        first = self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.box.push_to("acme/api", {"more.txt": "y\n"})
        self.rebase_by_hand(first)
        work = self.work
        self.box.git(work, "checkout", "-q", "feature")
        self.box.git(work, "merge", "-q", "--no-edit", "main")
        self.box.git(work, "push", "-q", "-f", self.remote, "feature")
        new = self.box.git(work, "rev-parse", "HEAD")
        self.box.git(work, "checkout", "-q", "main")
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        self.cycle()
        self.assertEqual(len(self.queued()), 1, self.actions())
        self.assertEqual(self.record()["head"], self.head, "nothing carried")

    def test_a_pr_built_on_another_keeps_its_review_when_rebased_onto_that_pr_pushed_over(self):
        """The case seen: a PR rebased by hand onto the new head of the PR it is built on. Its commits are counted
        from the base commit the review read, so the PR below's old commit is not taken for one of its own."""
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        below = self.below({"base.txt": "the PR below\n"})
        old = self.rebase_by_hand("below")
        self.box.repo("acme/api", lambda d: self.pr(d).update(baseRefName="below"))
        self.reviewed_at(old, [], baseHead=below)
        moved = self.below({"base.txt": "the PR below, fixed\n"}, "--amend")
        new = self.rebase_by_hand("--onto", "below", below)
        self.cycle()
        self.assertEqual(self.queued(), [], self.actions())
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["from"], record["carried"]["base"],
                          record["carried"]["main"]), (new, old, "below", moved))

    def test_self_start_says_its_folder_holds_the_prs_files(self):
        """Errors record 5ab320190780: nothing told a pass whether its folder's files were the PR's."""
        self.box.git(self.mine, "fetch", "-q", "origin", "feature")
        self.box.git(self.mine, "checkout", "-q", "--detach", self.head)
        os.makedirs(os.path.join(self.box.state, "background"), exist_ok=True)
        with open(os.path.join(self.box.state, "background", "sessions.json"), "w") as out:
            json.dump({"pr-watch-api-199": {"name": "pr-watch-api-199", "repo": "api", "pr": 199, "private": True,
                                            "session": "session-a", "where": self.mine}}, out)
        started = self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py"), "self-start", "api",
                                "199", "session-a"])
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        self.assertIn(f"folder: {self.mine}, at the PR's head {self.head[:7]}, so Read and Grep there show the PR's "
                      "files\n", started.stdout)

    def test_self_start_keeps_the_base_commit_the_review_reads_against(self):
        main = self.box.git(self.remote, "rev-parse", "main")
        self.box.repo("acme/api", lambda d: self.pr(d).update(baseRefOid=main))
        watch = ["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py")]
        started = self.box.run(watch + ["self-start", "api", "199", "session-a"])
        self.assertEqual(started.returncode, 0, started.stdout + started.stderr)
        start = json.loads(self.box.state_file(os.path.join("self-review", "api", "199.start.json")))
        self.assertEqual(start["baseHead"], main)
        with open(os.path.join(self.box.state, "self-review", "api", "199.new.json"), "w") as out:
            json.dump({"head": self.head, "summary": "s", "findings": [], "fixed": []}, out)
        ended = self.box.run(watch + ["self-end", "api", "199", "session-a"])
        self.assertEqual(ended.returncode, 0, ended.stdout + ended.stderr)
        self.assertEqual(self.record()["baseHead"], main)


class RebaseNow(unittest.TestCase):
    """Item: "Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch" (the switches per repo went
    with "Auto-rebase has one switch, not one per repo"): an old one ignored, the turn a Rebase now and the watcher
    share, your local branch following the push, and Rebase now itself."""
    pr = staticmethod(Rebase.pr)
    setUp, branch, remote_head, cycle, results, comments = (
        Rebase.setUp, Rebase.branch, Rebase.remote_head, Rebase.cycle, Rebase.results, Rebase.comments)

    def test_an_old_switch_per_repo_is_ignored_and_none_can_be_set(self):
        """Item: "Auto-rebase has one switch, not one per repo" (the maintainer: "just my prs autorebase that's it").
        Auto-rebase on, a repos[].auto_rebase.on: false an earlier version wrote: the repo is rebased all the same;
        set-auto-rebase with a repo is refused and writes nothing (it never turns Auto-rebase off everywhere)."""
        flip = lambda *args: self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "prwatch.py"), "set-auto-rebase", *args])
        self.box.edit_config(lambda c: c["repos"][0].update(auto_rebase={"check": "true", "on": False}))
        before = self.box.read("config.json")
        refused = flip("false", "api")
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("Auto-rebase has no switch per repo", refused.stderr)
        self.assertEqual(self.box.read("config.json"), before)
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.assertNotEqual(self.remote_head(), self.head, "rebased: the old switch is not read")
        self.assertEqual(self.results()["199"]["state"], "rebased", self.results())

    def test_a_settings_save_keeps_a_repo_s_check_and_drops_its_old_switch(self):
        code = ("import json, sys; sys.path.insert(0, 'bin'); import prwatch, setup; raw = prwatch.read_raw();"
                " raw['repos'] = [dict(raw['repos'][0], auto_rebase={'on': False, 'check': ' make test '}),"
                " dict(raw['repos'][0], name='api2', auto_rebase={'on': True}),"
                " dict(raw['repos'][0], name='api3', auto_rebase={'on': False})];"
                " errors, clean = setup.validate(raw); print(json.dumps([errors, [r.get('auto_rebase') for r in clean['repos']]]))")
        result = self.box.run(["/usr/bin/python3", "-c", code])
        self.assertEqual(json.loads(result.stdout or "null"), [{}, [{"check": "make test"}, None, None]], result.stderr)

    def test_the_watcher_waits_while_a_rebase_now_holds_the_turn(self):
        import fcntl
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        os.makedirs(os.path.join(self.box.state, "rebase"), exist_ok=True)
        with open(os.path.join(self.box.state, "rebase", ".turn"), "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX)
            self.cycle()
            self.assertEqual((self.remote_head(), self.comments()), (self.head, []), "the next check")
        self.cycle()
        self.assertNotEqual(self.remote_head(), self.head)

    def local_checkout(self, on_feature=True):
        """Your own clone (repos[].folder) with the branch at the PR's head; checked out there, or not."""
        box, mine = self.box, self.mine
        box.edit_config(lambda c: c["repos"][0].update(folder=mine))
        box.git(mine, "fetch", "-q", "origin")
        box.git(mine, "branch", "-q", "feature", "origin/feature")
        if on_feature:
            box.git(mine, "checkout", "-q", "feature")
        return mine

    def test_your_clean_local_branch_at_the_old_head_moves_to_the_new_head(self):
        for on_feature in (True, False):
            with self.subTest(checked_out=on_feature):
                self.setUp()
                mine = self.local_checkout(on_feature)
                self.box.push_to("acme/api", {"other.txt": "x\n"})
                self.cycle()
                new = self.remote_head()
                self.assertNotEqual(new, self.head)
                self.assertEqual(self.box.git(mine, "rev-parse", "feature"), new)
                self.assertEqual(self.box.git(mine, "status", "--porcelain", "--untracked-files=no"), "")
                self.assertEqual(self.box.git(mine, "rev-parse", "--abbrev-ref", "HEAD"), "feature" if on_feature else "main")
                self.assertEqual(self.results()["199"]["local"], "moved")
                self.assertTrue(self.results()["199"]["text"].endswith(", your local branch moved to it"))

    def test_a_rebase_of_your_own_in_your_checkout_skips_and_your_branch_stays(self):
        mine = self.local_checkout(on_feature=True)
        stopped = self.box.run(["git", "-C", mine, "rebase", "-q", "--exec", "false", "HEAD~1"])   # stops mid-way
        self.assertNotEqual(stopped.returncode, 0)
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.assertEqual((self.remote_head(), self.results()["199"]["text"]),
                         (self.head, "not rebased: you are rebasing feature in your checkout"))
        self.assertEqual(self.box.git(mine, "rev-parse", "feature"), self.head, "your branch stays")

    def test_a_local_branch_elsewhere_is_left_alone(self):
        mine = self.local_checkout(on_feature=False)
        self.box.git(mine, "branch", "-q", "-f", "feature", "origin/main")   # an older place, not the PR's head
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.assertNotEqual(self.remote_head(), self.head)
        self.assertEqual(self.results()["199"].get("local"), None)
        self.assertNotEqual(self.box.git(mine, "rev-parse", "feature"), self.remote_head())

    def press(self, request):
        code = ("import json, sys; sys.path.insert(0, 'bin'); import prwatch, rebasenow; "
                f"print(json.dumps(rebasenow.press(prwatch.load(), {request!r})))")
        result = self.box.run(["/usr/bin/python3", "-c", code])
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout.strip().splitlines()[-1])

    def test_rebase_now_asks_with_what_it_would_do_then_rebases_whatever_the_switches_say(self):
        """Rebase now: the dialog's facts read now (branch, head, main, how far behind, the approvals, the check), the
        ones it leaves alone named; then the run, with Auto-rebase off everywhere: pushed, commented, summed up."""
        box = self.box
        box.edit_config(lambda c: (c.update(auto_rebase={"on": False}), c["repos"][0].update(auto_rebase={"check": "true"})))
        main = box.push_to("acme/api", {"other.txt": "x\n"}, "Add other (#12)")
        box.repo("acme/api", lambda d: (d.update(main_sha=main, behind={self.head: 1}), self.pr(d).update(latestReviews=[
            {"author": {"login": "lena"}, "state": "APPROVED"}, {"author": {"login": "james"}, "state": "COMMENTED"}])))
        asked = self.press({"prs": ["api#199", "nope#1"], "ask": True})
        self.assertEqual(asked["prs"], [{"key": "api#199", "repo": "api", "number": 199, "branch": "feature",
                                         "head": self.head[:7], "base": "main", "main": main[:7], "behind": 1, "builtOn": None,
                                         "approvals": ["lena"], "check": "true", "follow": []}])
        self.assertEqual(asked["refused"], [], "a repo not watched is not asked about")
        self.assertEqual(self.remote_head(), self.head, "asking pushes nothing")
        result = box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "rebasenow.py"), "api#199"])
        self.assertEqual(result.returncode, 0, result.stderr)
        new = self.remote_head()
        self.assertEqual(box.git(self.remote, "rev-parse", f"{new}^"), main)
        self.assertEqual(self.results()["199"]["state"], "rebased")
        self.assertEqual(len(self.comments()), 1)
        now = json.loads(box.state_file(os.path.join("rebase", "now.json")))
        self.assertEqual((now["running"], now["summary"]["prs"]), ([], ["api#199"]))
        self.assertEqual(now["summary"]["text"], f"api #199: rebased on main {main[:7]}, patches unchanged, check passed")
        self.assertIn(f"Rebase now: api #199: rebased on main {main[:7]}", box.state_file("actions.log"))
        box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        result = box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "rebasenow.py"), "api#199"])
        self.assertEqual(json.loads(box.state_file(os.path.join("rebase", "now.json")))["summary"]["text"],
                         "api #199: already on main")
        self.assertEqual((self.remote_head(), len(self.comments())), (new, 1), "on main: left alone")

    def test_rebase_now_never_pushes_where_gh_is_someone_else(self):
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.box.hosts(lambda h: h["github.com"].update(login="other-user"))
        self.assertEqual(self.press({"prs": ["api#199"], "ask": True})["refused"],
                         ["api #199: gh is logged in as other-user, not octo-reviewer: nothing pushed on github.com"])
        result = self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "rebasenow.py"), "api#199"])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.remote_head(), self.comments()), (self.head, []))

    def test_rebase_now_leaves_a_fork_or_another_base_alone_and_runs_one_at_a_time(self):
        for change, why in (({"author": {"login": "mia"}}, "not one of your open PRs"),
                            ({"isCrossRepository": True}, "its branch is in a fork"),
                            ({"baseRefName": "release"}, "its base is release, not main")):
            with self.subTest(why=why):
                self.box.repo("acme/api", lambda d: self.pr(d).update(dict({"isCrossRepository": False, "baseRefName": "main", "author": {"login": "octo-reviewer"}}, **change)))
                self.assertEqual(self.press({"prs": ["api#199"], "ask": True}),
                                 {"ok": False, "prs": [], "refused": [f"api #199: {why}"], "message": f"api #199: {why}"})
        self.box.repo("acme/api", lambda d: self.pr(d).update(isCrossRepository=False, baseRefName="main", author={"login": "octo-reviewer"}))
        os.makedirs(os.path.join(self.box.state, "rebase"), exist_ok=True)
        with open(os.path.join(self.box.state, "rebase", "now.json"), "w") as out:
            json.dump({"pid": os.getpid(), "running": ["api#199"]}, out)   # a live process
        self.assertEqual(self.press({"prs": ["api#199"]})["message"], "a Rebase now runs already: its results show on the cards")
        with open(os.path.join(self.box.state, "rebase", "now.json"), "w") as out:
            json.dump({"pid": 99999999, "running": ["api#199"]}, out)     # gone: not running
        self.assertEqual(self.press({"prs": ["x"]}), {"ok": False, "message": "which PR?"})
        self.assertEqual(self.press({"prs": ["api#199"], "ask": True})["prs"][0]["key"], "api#199", "that one ended")


class LineMap(unittest.TestCase):
    """A carried finding's line follows main's changes: lines added or removed above it move it; a line main
    changed or removed goes to the start of that change."""

    def test_insertions_deletions_and_changes(self):
        box = Sandbox()
        self.addCleanup(box.close)
        where = os.path.join(box.tmp, "lines")
        os.makedirs(where)
        box.git(where, "init", "-q", "-b", "main")

        def commit(lines):
            with open(os.path.join(where, "f.txt"), "w") as out:
                out.write("".join(f"{line}\n" for line in lines))
            box.git(where, "add", "-A")
            box.git(where, "commit", "-q", "-m", "x")
            return box.git(where, "rev-parse", "HEAD")
        old = commit(range(1, 11))
        new = commit(["0", 1, 2, 4, 5, "six", 7, 8, 9, 10])   # 0 added, 3 removed, 6 changed
        sys.path.insert(0, os.path.join(REPO, "bin"))
        import rebase
        self.assertEqual([rebase.line_map(where, old, new, "f.txt", line) for line in (1, 2, 3, 4, 6, 7, 10)],
                         [2, 3, 3, 4, 6, 7, 10])


if __name__ == "__main__":
    unittest.main()
