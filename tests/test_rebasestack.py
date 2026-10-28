"""The PRs of yours built on one that pr-watch rebased follow it (bin/rebase/stack.py): the watcher's Auto-rebase and
Rebase now move them with git rebase --onto, against a local bare remote and the fake gh. Item: "A rebase by pr-watch
moves the PRs of yours built on the rebased one, so it never leaves them in conflict" (seen: #149 rebased on main left
#150, built on it, in conflict with the rebased commits), and one whose base PR merged gets main as its base first
(bin/rebase/basemerged.py). Which PRs follow, from the records alone: bin/rebase/tests/test_stack.py."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
BIN = os.path.join(REPO, "bin")


def asking(key):
    """The code that asks Rebase now about one PR (bin/rebase/: press(), the review sessions read as the server
    reads them), its answer printed as JSON."""
    return ("import json, background, prwatch; from rebase import api as rebase; config = prwatch.load(); "
            f"print(json.dumps(rebase.press(prwatch.HOST, config, {{'prs': ['{key}'], 'ask': True}}, "
            "lambda: background.listing(config)['sessions'])))")


class Stack(unittest.TestCase):
    """api #199 (branch "feature", base main) is yours; #150 (branch "stack", base "feature") is built on it, with one
    commit of its own; Auto-rebase on."""

    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        self.remote = os.path.join(box.home, "remotes", "acme", "api.git")
        box.reference_repo("acme/api", {"README.md": "api\n", "app.txt": "one\ntwo\nthree\n"})
        self.work = os.path.join(box.home, "pushers", "acme", "api")
        self.a = self.commit("feature", {"feature.txt": "my change\n"}, start="main")
        self.b = self.commit("stack", {"stack.txt": "built on it\n"}, start="feature")
        box.repo("acme/api", lambda d: self.pr(d, 199).update(headRefOid=self.a, headRefName="feature", baseRefName="main"))
        self.open_pr(150, self.b, "stack", "feature")
        box.edit_config(lambda c: c.update(auto_rebase={"on": True}))

    @staticmethod
    def pr(data, number):
        return next(p for p in data["prs"] if p["number"] == number)

    def open_pr(self, number, head, branch, base):
        """One more open PR of yours, as #199 is."""
        def add(data):
            data["prs"] = [p for p in data["prs"] if p["number"] != number]
            data["prs"].append(dict(self.pr(data, 199), number=number, headRefOid=head, headRefName=branch,
                                    baseRefName=base, title=f"Part {number}"))
        self.box.repo("acme/api", add)

    def commit(self, branch, files, start=None):
        """A commit of yours on `branch` (from `start` when given), pushed; returns its sha."""
        box, work = self.box, self.work
        box.git(work, "checkout", "-q", *(["-B", branch, start] if start else [branch]))
        for path, text in files.items():
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        box.git(work, "add", "-A")
        box.git(work, "commit", "-q", "-m", f"change on {branch}")
        box.git(work, "push", "-q", "-f", self.remote, branch)
        sha = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        return sha

    def head(self, branch):
        return self.box.git(self.remote, "rev-parse", branch)

    def parent(self, sha):
        return self.box.git(self.remote, "rev-parse", f"{sha}^")

    def cycle(self):
        result = self.box.run(CYCLE)
        self.assertEqual(result.returncode, 0, result.stderr)

    def results(self):
        return json.loads(self.box.state_file(os.path.join("rebase", "api.json")) or "{}")

    def comments(self, number):
        return [m["fields"]["body"] for m in self.box.mutations()
                if m.get("path") == f"repos/acme/api/issues/{number}/comments"]

    def actions(self, number):
        return [line for line in self.box.state_file("actions.log").splitlines() if f" api PR {number}: " in line]

    def heads_read(self, **heads):
        """The fake gh's heads as GitHub would show them after the pushes: {"199": sha, …}."""
        self.box.repo("acme/api", lambda d: [self.pr(d, int(n)).update(headRefOid=sha) for n, sha in heads.items()])

    def test_a_rebase_of_a_moves_b_onto_its_new_head_pushes_once_and_carries_b_s_review(self):
        box = self.box
        box.put_state(os.path.join("self-review", "api", "150.json"), {
            "repo": "api", "pr": 150, "head": self.b, "reviewedAt": "2026-10-05T09:00:00Z", "summary": "s",
            "findings": [{"id": "f1", "file": "stack.txt", "line": 1, "problem": "Say why.", "fix": "x",
                          "since": "new", "mark": "", "link": "old"}],
            "fixed": [], "previousHead": None, "pushSeen": None})
        main = box.push_to("acme/api", {"other.txt": "someone else's change\n"}, "Add other (#151)")
        self.cycle()
        new_a, new_b = self.head("feature"), self.head("stack")
        self.assertNotEqual(new_a, self.a)
        self.assertEqual(self.parent(new_b), new_a, "its one commit, on #199's new head")
        self.assertEqual(box.git(self.remote, "show", "-s", "--format=%s", new_b), "change on stack")
        result = self.results()["150"]
        self.assertEqual((result["state"], result["base"], result["main"], result["head"], result["newHead"],
                          result["patches"]), ("rebased", "feature", new_a, self.b, new_b, True), result)
        self.assertEqual(self.comments(150), [
            f"Rebased on #199 `{new_a[:7]}`, which is now on main `{main[:7]}`.\nThis PR's diff is unchanged."])
        record = json.loads(box.state_file(os.path.join("self-review", "api", "150.json")))
        self.assertEqual((record["head"], record["carried"]["from"], record["carried"]["base"]),
                         (new_b, self.b, "feature"), "patches unchanged: its review carried over")
        order = [line for line in box.state_file("actions.log").splitlines() if " pushed " in line]
        self.assertEqual([line.split(": ")[0].split()[-1] for line in order], ["199", "150"], "the base PR first")
        self.heads_read(**{"199": new_a, "150": new_b})
        self.cycle()
        self.assertEqual((self.head("stack"), len(self.comments(150)), len(self.actions(150))), (new_b, 1, 2),
                         "pushed once (and its review carried over): on its new base already")
        self.assertEqual(box.unhandled(), [])

    def test_a_conflict_in_b_skips_b_only_and_a_stays_pushed(self):
        self.b = self.commit("stack", {"app.txt": "one\nmine\nthree\n"})
        self.heads_read(**{"150": self.b})
        self.box.push_to("acme/api", {"app.txt": "one\ntheirs\nthree\n"})
        self.cycle()
        self.assertNotEqual(self.head("feature"), self.a, "#199 pushed")
        self.assertEqual(self.head("stack"), self.b, "#150 not pushed")
        result, new_a = self.results()["150"], self.head("feature")[:7]
        self.assertEqual((result["state"], result["why"], result["files"]), ("skipped", "conflicts", ["app.txt"]))
        self.assertEqual(result["text"], f"not rebased: conflicts with #199's new head {new_a}: app.txt")
        self.assertEqual(self.comments(150), [])
        records = [json.loads(line) for line in self.box.state_file("errors.log").splitlines()]
        self.assertEqual([r["message"] for r in records if r["severity"] == "warning"],
                         [f"api #150: not rebased: conflicts with #199's new head {new_a}: app.txt"],
                         "one warning in Errors")
        tried = len(self.actions(150))
        self.cycle()
        self.assertEqual(len(self.actions(150)), tried, "the same pair: not tried again")
        self.heads_read(**{"199": self.head("feature")})
        self.box.push_to("acme/api", {"other.txt": "main moves again\n"})
        self.cycle()
        again = self.results()["150"]
        self.assertEqual((again["state"], again["main"], again["head"]), ("skipped", self.head("feature"), self.b),
                         "#199 rebased again: #150 tried again from where it sits, still red, never \"current\"")
        self.assertEqual(self.head("stack"), self.b)

    def test_a_stack_of_three_moves_both_in_order(self):
        c = self.commit("top", {"top.txt": "on the stack\n"}, start="stack")
        self.open_pr(151, c, "top", "stack")
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        new_a, new_b, new_c = self.head("feature"), self.head("stack"), self.head("top")
        self.assertEqual((self.parent(new_b), self.parent(new_c)), (new_a, new_b))
        self.assertEqual(self.comments(151), [f"Rebased on #150 `{new_b[:7]}`, which is now on feature `{new_a[:7]}`.\n"
                                              "This PR's diff is unchanged."])
        order = [line.split(": ")[0].split()[-1] for line in self.box.state_file("actions.log").splitlines()
                 if " pushed " in line]
        self.assertEqual(order, ["199", "150", "151"])

    def fix_pushed(self, files):
        """PR Watch's own fix session pushed #199 on Auto-push's word (bin/pushseen.py keeps it so): its fix folded
        into the PR's one commit, force-pushed; returns the new head."""
        new = self.commit("feature", files, start="main")
        code = ("import prwatch; from rebase import api as rebase; config = prwatch.load()\n"
                f"rebase.fix_pushed(prwatch.HOST, config, 'api', 199, '{self.a}', '{new}')")
        result = self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.heads_read(**{"199": new})
        return new

    def handed(self, number):
        code = ("import json, prwatch; from handed import api as handed; config = prwatch.load()\n"
                f"print(json.dumps(handed.of(config['state_dir'], 'api', {number})))")
        result = self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout.strip().splitlines()[-1])

    def test_a_push_by_pr_watchs_own_fix_session_moves_the_pr_built_on_it(self):
        """Item: "A stack follows a push by PR Watch's own fix session" (seen: #108 left on #107's old head, DIRTY,
        and nothing said so)."""
        new_a = self.fix_pushed({"feature.txt": "my change, fixed\n"})
        self.cycle()
        new_b = self.head("stack")
        self.assertEqual(self.parent(new_b), new_a, "its one commit, on #199's new head")
        self.assertEqual(self.box.git(self.remote, "rev-list", "--count", f"{new_a}..stack"), "1")
        self.assertEqual(self.comments(150),
                         [f"Rebased on #199's new head `{new_a[:7]}`.\nThis PR's diff is unchanged."])
        self.assertEqual(self.head("feature"), new_a, "#199 itself is not pushed again")
        self.assertEqual(len([line for line in self.actions(150) if " pushed " in line]), 1)
        self.heads_read(**{"150": new_b})
        self.cycle()
        self.assertEqual((self.head("stack"), len(self.comments(150))), (new_b, 1), "moved once")

    def test_a_conflict_after_a_fix_sessions_push_is_said_and_handed_to_the_prs_session_once(self):
        self.b = self.commit("stack", {"feature.txt": "my change, and more\n"})
        self.heads_read(**{"150": self.b})
        code = ("import prwatch; from myprs import api as myprs; config = prwatch.load()\n"
                "myprs.put_auto_fix(config, 'api', 150, True, 'test')")
        self.assertEqual(self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN}).returncode, 0)
        new_a = self.fix_pushed({"feature.txt": "my change, fixed\n"})
        self.cycle()
        self.assertEqual(self.head("stack"), self.b, "nothing pushed")
        result = self.results()["150"]
        text = f"not rebased: conflicts with #199's new head {new_a[:7]}: feature.txt"
        self.assertEqual((result["state"], result["text"], result["files"]), ("skipped", text, ["feature.txt"]))
        self.assertTrue(any(line.endswith(f"api PR 150: {text}") for line in self.actions(150)), self.actions(150))
        changes = self.handed(150)
        self.assertEqual(len(changes), 1, changes)
        change = changes["h1"]
        self.assertTrue(change["what"].startswith(f"Rebase this branch yourself onto {new_a[:7]}: PR Watch cannot, it "
                                                  "conflicts in feature.txt."), change["what"])
        self.assertIn(f"`git rebase --onto {new_a} {self.a}`", change["what"])
        self.assertTrue(any("PR Watch handed h1 to" in line for line in self.actions(150)), self.actions(150))
        self.cycle()
        self.assertEqual(len(self.handed(150)), 1, "once per (push, head)")
        skipped, handed = self.stack_lines()
        self.assertTrue(skipped.startswith("stack api#150: none → skipped by app v1 · api#199 moved · not rebased: "),
                        skipped)
        self.assertTrue(skipped.endswith(" · owner you"), skipped)
        self.assertEqual(handed, "stack api#150: skipped → handed by app v2 · api#199 moved · owner session")

    def test_a_conflict_with_the_prs_auto_fix_off_is_said_but_not_handed(self):
        self.b = self.commit("stack", {"feature.txt": "my change, and more\n"})
        self.heads_read(**{"150": self.b})
        self.fix_pushed({"feature.txt": "my change, fixed\n"})
        self.cycle()
        self.assertEqual(self.results()["150"]["why"], "conflicts")
        self.assertEqual(len(self.handed(150)), 0)

    def merge_199(self, squash=True):
        """#199 merged into main (squashed: one new commit with its change; else main moved to its head), its branch
        deleted as GitHub Enterprise does, #150 still on that branch; returns main's new head."""
        box = self.box
        main = box.push_to("acme/api", {"feature.txt": "my change\n"}, "Part 199 (#199)") if squash else self.a
        box.git(self.remote, "update-ref", "refs/heads/main", main)
        box.git(self.remote, "branch", "-D", "feature")
        box.repo("acme/api", lambda d: self.pr(d, 199).update(state="MERGED"))
        return main

    def base_on_github(self, number):
        seen = []
        self.box.repo("acme/api", lambda d: seen.append(self.pr(d, number)["baseRefName"]))
        return seen[0]

    def edits(self, number):
        return [m["base"] for m in self.box.mutations() if m.get("path") == f"pr edit {number}"]

    def test_a_merged_base_pr_gives_b_main_as_its_base_then_its_own_commit_moves_onto_main(self):
        """Item: "When a lower PR of yours merges, PR Watch moves the PR above it onto main and its note says
        "merged"" (seen: #153 kept the deleted base of #152, showed its old head and DIRTY after the push, no CI)."""
        main = self.merge_199()
        self.cycle()
        new_b = self.head("stack")
        self.assertEqual(self.parent(new_b), main, "its one commit on main: #199's own commit is not carried again")
        self.assertEqual(self.box.git(self.remote, "show", "-s", "--format=%s", new_b), "change on stack")
        self.assertEqual((self.edits(150), self.base_on_github(150)), (["main"], "main"))
        writes = [m.get("path") for m in self.box.mutations()]
        self.assertLess(writes.index("pr edit 150"), writes.index("repos/acme/api/issues/150/comments"))
        self.assertEqual(self.comments(150), [f"#199 merged; rebased on main `{main[:7]}`.\n"
                                              "This PR's diff is unchanged."])
        result = self.results()["150"]
        self.assertEqual((result["state"], result["base"], result["main"], result["upstream"], result["patches"]),
                         ("rebased", "main", main, self.a, True), result)
        self.heads_read(**{"150": new_b})
        self.cycle()
        self.assertEqual((self.head("stack"), self.edits(150), len(self.comments(150))), (new_b, ["main"], 1),
                         "on main now: nothing more")
        self.assertEqual(self.box.unhandled(), [])

    def stack_lines(self, key="api#150"):
        """The state log's lines of the table "stack" for `key`, without their time."""
        return [line.split(" ", 1)[1] for line in self.box.state_file("state-machine.log").splitlines()
                if f" stack {key}: " in line]

    def test_a_merged_base_logs_below_merged_then_rebased_with_the_base_named(self):
        self.merge_199()
        self.cycle()
        below, rebased = self.stack_lines()
        self.assertEqual(below, "stack api#150: none → below merged by check v1 · api#199 merged · owner app")
        self.assertTrue(rebased.startswith("stack api#150: below merged → rebased by app v2 · api#199 merged · "),
                        rebased)
        self.assertTrue(rebased.endswith(" · owner app"), rebased)
        self.heads_read(**{"150": self.head("stack")})
        self.cycle()
        self.assertEqual(len(self.stack_lines()), 2, "on main now: nothing more")

    def test_a_base_that_lives_on_logs_kept(self):
        self.merge_199()
        self.box.git(self.remote, "update-ref", "refs/heads/feature", self.a)
        self.cycle()
        self.assertEqual(self.stack_lines(), [
            "stack api#150: none → below merged by check v1 · api#199 merged · owner app",
            "stack api#150: below merged → kept by app v2 · api#199 merged, its branch lives on · owner nobody"])

    def test_a_pr_holding_main_when_its_base_pr_merged_gets_only_the_new_base(self):
        self.merge_199(squash=False)
        self.cycle()
        self.assertEqual((self.edits(150), self.head("stack"), self.comments(150)), (["main"], self.b, []),
                         "nothing to rebase: no push, no note")
        self.assertEqual(self.results()["150"]["state"], "current")

    def test_a_pr_on_someone_elses_open_pr_keeps_its_base(self):
        self.box.repo("acme/api", lambda d: self.pr(d, 199).update(author={"login": "james"}))
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        self.cycle()
        self.assertEqual((self.edits(150), self.head("stack"), self.base_on_github(150)), ([], self.b, "feature"))

    def test_a_base_github_does_not_change_is_red_and_nothing_is_pushed(self):
        self.merge_199()
        self.box.repo("acme/api", lambda d: self.pr(d, 150).update(edit_refused="HTTP 403: Must have admin rights"))
        self.cycle()
        result = self.results()["150"]
        self.assertEqual((result["state"], self.head("stack"), self.comments(150)), ("skipped", self.b, []))
        self.assertTrue(result["text"].startswith("not rebased: #199 merged, but its base stays feature: "),
                        result["text"])
        records = [json.loads(line) for line in self.box.state_file("errors.log").splitlines()]
        self.assertEqual([r["message"] for r in records if r["severity"] == "warning"], [f"api #150: {result['text']}"])
        self.cycle()
        self.assertEqual(self.edits(150), ["main"], "the same pair: not tried again")
        below, skipped = self.stack_lines()
        self.assertTrue(skipped.startswith("stack api#150: below merged → skipped by app v2 · api#199 merged · "), skipped)
        self.assertTrue(skipped.endswith(" · owner you"), skipped)

    def test_the_pr_built_on_b_follows_it_onto_main_and_keeps_its_base(self):
        c = self.commit("top", {"top.txt": "on the stack\n"}, start="stack")
        self.open_pr(151, c, "top", "stack")
        main = self.merge_199()
        self.cycle()
        new_b, new_c = self.head("stack"), self.head("top")
        self.assertEqual((self.parent(new_b), self.parent(new_c)), (main, new_b))
        self.assertEqual(self.comments(151), [f"Rebased on #150 `{new_b[:7]}`, which is now on main `{main[:7]}`.\n"
                                              "This PR's diff is unchanged."])
        self.assertEqual((self.edits(151), self.base_on_github(151)), ([], "stack"), "#150 is open: its base stays")

    def test_a_merged_branch_that_lives_on_keeps_the_pr_on_it(self):
        """#199 merged but its branch stays (an integration branch such as develop): only a deleted one counts."""
        self.merge_199()
        self.box.git(self.remote, "update-ref", "refs/heads/feature", self.a)
        self.cycle()
        self.assertEqual((self.edits(150), self.head("stack"), self.comments(150)), ([], self.b, []))

    def rebase_by_hand(self, branch, onto="main", to=None):
        """`branch` rebased on `onto` outside pr-watch and pushed (to `to`, else to itself); returns the new head."""
        box, work = self.box, self.work
        box.git(work, "checkout", "-q", "-B", "byhand", branch)
        box.git(work, "rebase", "-q", onto)
        box.git(work, "push", "-q", "-f", self.remote, f"byhand:{to or branch}")
        new = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        return new

    def test_a_pr_on_a_base_someone_else_rebased_is_left_alone(self):
        """pr-watch pushed #199 from the head #150 holds; then someone else rebased #199 again (not on that push)."""
        box = self.box
        main = box.push_to("acme/api", {"other.txt": "x\n"})
        ours = self.rebase_by_hand("feature", to="pr-watch-push")    # pr-watch's push, on record
        box.put_state(os.path.join("rebase", "api.json"), {"199": {
            "state": "rebased", "main": main, "head": self.a, "newHead": ours, "base": "main", "patches": True,
            "at": "2026-10-05T12:40:00Z", "text": "rebased"}})
        later = box.push_to("acme/api", {"other.txt": "y\n"})
        theirs = self.rebase_by_hand("feature", onto=later)
        self.heads_read(**{"199": theirs})
        self.cycle()
        self.assertEqual((self.head("feature"), self.head("stack"), self.comments(150)), (theirs, self.b, []))
        self.assertEqual(self.results()["150"]["state"], "current", "nothing to do: not looked at again")

    def test_a_pr_left_behind_before_this_change_is_moved_at_the_next_check(self):
        """The record: #199's push by pr-watch (in rebase/api.json) from the head #150 still holds."""
        box, work = self.box, self.work
        main = box.push_to("acme/api", {"other.txt": "x\n"}, "Add other (#151)")
        box.git(work, "checkout", "-q", "feature")
        box.git(work, "rebase", "-q", "main")
        box.git(work, "push", "-q", "-f", self.remote, "feature")
        new_a = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        box.put_state(os.path.join("rebase", "api.json"), {"199": {
            "state": "rebased", "main": main, "head": self.a, "newHead": new_a, "base": "main", "patches": True,
            "at": "2026-10-05T12:40:00Z", "text": f"rebased on main {main[:7]}, patches unchanged, no check"}})
        self.heads_read(**{"199": new_a})
        self.cycle()
        new_b = self.head("stack")
        self.assertEqual(self.parent(new_b), new_a)
        self.assertEqual(len(self.comments(150)), 1)
        self.assertEqual(self.results()["199"]["newHead"], new_a, "#199's record stays: its card says what it did")
        self.assertEqual(self.comments(199), [], "#199 is on main: not pushed again")

    def test_a_pr_whose_private_review_runs_waits_and_follows_later_also_after_another_push_of_its_base(self):
        self.box.push_to("acme/api", {"other.txt": "x\n"})
        code = ("import prwatch; from myprs.api import selfcarry; from rebase import api as rebase; config = prwatch.load()\n"
                "repo = config['repos'][0]\n"
                f"mine = [{{'number': 199, 'head': '{self.a}', 'base': 'main', 'branch': 'feature', 'cross': False}},"
                f" {{'number': 150, 'head': '{self.b}', 'base': 'feature', 'branch': 'stack', 'cross': False}}]\n"
                "rebase.run_repo(prwatch.HOST, config, repo, mine, selfcarry.review_after_rebase, {150})")
        result = self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        self.assertEqual(result.returncode, 0, result.stderr)
        new_a = self.head("feature")
        self.assertEqual((self.head("stack"), self.comments(150)), (self.b, []), "its review runs: not now")
        self.heads_read(**{"199": new_a})
        self.box.push_to("acme/api", {"other.txt": "main moves again\n"})   # #199 is rebased again first
        self.cycle()
        new_a2 = self.head("feature")
        self.assertNotEqual(new_a2, new_a)
        self.assertEqual(self.parent(self.head("stack")), new_a2, "its own commit, from the head it held, on the last push")
        self.assertEqual(self.box.git(self.remote, "rev-list", "--count", f"{new_a2}..stack"), "1")

    def test_rebase_now_names_the_prs_that_follow_and_moves_them_with_auto_rebase_off(self):
        box = self.box
        box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        main = box.push_to("acme/api", {"other.txt": "x\n"})
        box.repo("acme/api", lambda d: d.update(main_sha=main, behind={self.a: 1}))
        code = asking("api#199")
        asked = box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        self.assertEqual(json.loads(asked.stdout.strip().splitlines()[-1])["prs"][0]["follow"],
                         [{"key": "api#150", "branch": "stack"}], asked.stderr)
        self.assertEqual(self.head("stack"), self.b, "asking pushes nothing")
        result = box.run(["/usr/bin/python3", os.path.join(BIN, "rebasenow.py"), "api#199"])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.parent(self.head("stack")), self.head("feature"))
        now = json.loads(box.state_file(os.path.join("rebase", "now.json")))
        self.assertEqual((now["summary"]["text"], now["summary"]["prs"]), ("2 rebased", ["api#199", "api#150"]))

    def test_rebase_now_says_a_pr_it_passed_over_and_rebase_now_on_its_own_card_moves_it(self):
        """#150's private review runs: Rebase now on #199 says so; once it is done, Rebase now on #150's card (its
        base PR's push left it behind) asks with what it does and moves it."""
        box = self.box
        box.edit_config(lambda c: c.update(auto_rebase={"on": False}))
        box.push_to("acme/api", {"other.txt": "x\n"})
        box.put_state(os.path.join("background", "sessions.json"), {"review-api-150": {
            "repo": "api", "pr": 150, "startedAt": "2026-10-05T12:00:00Z", "limit": 30, "stay": 10, "private": True}})
        press = lambda key: box.run(["/usr/bin/python3", os.path.join(BIN, "rebasenow.py"), key])
        summary = lambda: json.loads(box.state_file(os.path.join("rebase", "now.json")))["summary"]["text"]
        self.assertEqual(press("api#199").returncode, 0)
        self.assertEqual(summary(), "1 rebased, 1 not: its private review runs now; Rebase now on its card moves it "
                                    "once that is done (api #150)")
        new_a = self.head("feature")
        self.assertEqual(self.head("stack"), self.b)
        box.put_state(os.path.join("background", "sessions.json"), {})
        self.heads_read(**{"199": new_a})
        box.repo("acme/api", lambda d: d.update(behind={self.b: 1}))
        code = asking("api#150")
        asked = box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        fact = json.loads(asked.stdout.strip().splitlines()[-1])["prs"][0]
        self.assertEqual((fact["base"], fact["main"], fact["builtOn"], fact["behind"]), ("feature", new_a[:7], 199, 1),
                         asked.stderr)
        self.assertEqual(press("api#150").returncode, 0)
        self.assertEqual(self.parent(self.head("stack")), new_a)
        self.assertTrue(summary().startswith(f"api #150: rebased on feature {new_a[:7]}, patches unchanged"), summary())

    def test_a_pr_on_another_base_nobody_left_behind_is_still_refused(self):
        code = asking("api#150")
        asked = self.box.run(["/usr/bin/python3", "-c", code], env={"PYTHONPATH": BIN})
        self.assertEqual(json.loads(asked.stdout.strip().splitlines()[-1])["refused"],
                         ["api #150: its base is feature, not main"], asked.stderr)


class Plain(unittest.TestCase):
    """The card's part (no git)."""

    def test_the_card_says_which_pr_it_waits_on_until_it_moved(self):
        """dashboard/mine.py: "follows" puts Rebase now on the card of a PR left behind by its base PR's push."""
        sys.path.insert(0, BIN)
        sys.path.insert(0, os.path.join(REPO, "dashboard"))
        import mine
        stack = [{"number": 1, "head": "n", "base": "main", "branch": "a"},
                 {"number": 2, "head": "h", "base": "a", "branch": "b"}]
        pushed = {1: {"state": "current", "main": "m", "head": "n", "pushes": [["o", "n", "main"]]}}
        self.assertEqual((mine.follows(stack, 2, pushed), mine.follows(stack, 1, pushed)), (1, None))
        self.assertIsNone(mine.follows(stack, 2, {**pushed, 2: {"state": "rebased", "main": "n", "head": "h"}}),
                          "moved onto it already")
        self.assertIsNone(mine.follows([dict(stack[0]), dict(stack[1], fork=True, cross=True)], 2, pushed), "a fork's")


if __name__ == "__main__":
    unittest.main()
