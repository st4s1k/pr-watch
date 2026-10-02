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
        body = self.comments()[0]["fields"]["body"]
        self.assertIn(f"Rebased on main {main[:7]} after #12 merged: new head {new[:7]} (was {self.head[:7]}).", body)
        self.assertIn("Patches unchanged (git range-diff).", body)
        self.assertIn("Check `test -f feature.txt && echo checked`: passed.", body)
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
    moves the private review to the new head; changed patches get one private review that reads only what changed;
    someone else's push is a push as always. Automatic review on, #199 the only PR."""
    pr = staticmethod(Rebase.pr)
    setUp_rebase, branch, remote_head, cycle, results, comments, actions = (
        Rebase.setUp, Rebase.branch, Rebase.remote_head, Rebase.cycle, Rebase.results, Rebase.comments,
        Rebase.actions)

    def setUp(self):
        self.setUp_rebase()
        self.box.background_on()
        self.box.repo("acme/api", lambda d: d.update(prs=[p for p in d["prs"] if p["number"] == 199]))

    def reviewed_at(self, head, findings):
        folder = os.path.join(self.box.state, "self-review", "api")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "199.json"), "w") as out:
            json.dump({"repo": "api", "pr": 199, "head": head, "reviewedAt": "2026-10-02T09:00:00Z", "summary": "s",
                       "findings": findings, "fixed": [], "previousHead": None, "pushSeen": None}, out)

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
        self.assertEqual((result["state"], result["patches"]), ("rebased", False), result)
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

    def test_someone_else_s_push_with_equal_patches_is_a_push(self):
        self.box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        self.reviewed_at(self.head, [])
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        work = self.work
        self.box.git(work, "checkout", "-q", "feature")
        self.box.git(work, "rebase", "-q", "main")
        self.box.git(work, "push", "-q", "-f", self.remote, "feature")
        new = self.box.git(work, "rev-parse", "HEAD")
        self.box.git(work, "checkout", "-q", "main")
        self.box.repo("acme/api", lambda d: self.pr(d).update(headRefOid=new))
        self.cycle()
        self.assertEqual(len(self.queued()), 1, self.actions())
        self.assertEqual(self.record()["head"], self.head, "nothing carried")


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
