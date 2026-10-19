"""A conflict with main gets a short pass that suggests the resolution (bin/rebase/: conflictpass.py, the check):
the watcher's check trial-merges each open PR into main in pr-watch's own clone (no Claude); only a conflict queues a
short session, which posts one PR comment (yours: kept for the My PRs card). Against a local bare remote, the fake gh
and the fake claude."""
import json
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import api as guard  # noqa: E402
import permrules  # noqa: E402
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
MARKER = "<!-- pr-watch:conflicts -->"
FIRST = {"app.txt": "one\ntwo\nthree\n", "lib.txt": "alpha\nbeta\n", "other.txt": "x\n"}


class Conflicts(unittest.TestCase):
    """api #230 by mia changes app.txt and lib.txt on "feat", reviewed at its head; main moves under it. Background
    sessions on; the first check is the conflict check's first look (nothing is said then)."""

    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        box.background_on()
        self.mine = box.reference_repo("acme/api", FIRST)
        self.remote = os.path.join(box.home, "remotes", "acme", "api.git")
        self.work = os.path.join(box.home, "pushers", "acme", "api")
        self.head = self.branch("feat", {"app.txt": "one\ntwo-pr\nthree\n", "lib.txt": "alpha\nbeta-pr\n"})
        box.repo("acme/api", lambda d: d["prs"].append({
            "number": 230, "title": "Change two", "author": {"login": "mia"}, "additions": 2, "deletions": 2,
            "headRefOid": self.head, "headRefName": "feat", "baseRefName": "main"}))
        marked = box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "watch-prs.py"), "mark", "api", "230", self.head])
        self.assertEqual(marked.returncode, 0, marked.stderr)   # reviewed already: no review pass of its own
        self.cycle()                                   # the conflict check's first look: nothing is said

    def branch(self, name, files):
        box, work = self.box, self.work
        box.git(work, "checkout", "-q", "-b", name)
        for path, text in files.items():
            with open(os.path.join(work, path), "w") as out:
                out.write(text)
        box.git(work, "commit", "-qam", f"change on {name}")
        box.git(work, "push", "-q", self.remote, name)
        sha = box.git(work, "rev-parse", "HEAD")
        box.git(work, "checkout", "-q", "main")
        return sha

    def cycle(self):
        result = self.box.run(CYCLE, env={"PR_WATCH_BEAT": "3600"})
        self.assertEqual(result.returncode, 0, result.stderr)

    def events(self, number=230):
        return [line for line in self.box.state_file("events.log").splitlines()
                if f"api PR {number} " in line and "conflicts with main" in line]

    def posts(self, number=230):
        return [m for m in self.box.mutations() if m["path"] == f"repos/acme/api/issues/{number}/comments"]

    def deletes(self):
        return [m["path"] for m in self.box.mutations() if m["method"] == "DELETE"]

    def started(self):
        return [args for args in self.box.tmux() if args[0] == "new-session"
                and any(arg.startswith("conflict pass api #") for arg in args)]   # its --name

    def record(self, number=230):
        return json.loads(self.box.state_file(os.path.join("conflicts", "api.json")) or "{}").get(str(number)) or {}

    def ended(self, count):
        """Waits for the count-th conflict pass to be over (its conflict-end); what conflict-end answered."""
        done = lambda: [line for line in self.box.lines("claude.log") if line.get("step") == "conflict-end"]
        self.assertTrue(self.box.wait_for(lambda: len(done()) >= count, timeout=30), self.box.lines("claude.log"))
        self.assertEqual(done()[count - 1]["rc"], 0, done()[count - 1])
        return done()[count - 1]["out"]

    def test_a_conflict_gets_one_pass_and_one_comment_replaced_when_it_changes_and_deleted_when_gone(self):
        before = (self.box.git(self.mine, "rev-parse", "HEAD"), self.box.git(self.mine, "worktree", "list"))
        self.box.push_to("acme/api", {"app.txt": "one\ntwo-main\nthree\n"}, "Change two on main (#12)")
        self.cycle()
        [event] = self.events()
        self.assertIn("conflicts with main after #12 merged: app.txt · review: conflict pass", event)
        [started] = self.started()
        prompt = (self.box.prompts("Suggest how to resolve the conflicts of PR 230 ") or [""])[0]
        self.assertIn("conflict-start api 230", prompt)
        rules = permrules.launched(started)
        tools, refused = rules["allow"], rules["deny"]
        self.assertEqual([tool for tool in tools if tool.startswith("Bash(git")], guard.git_reads(), "git's reads")
        self.assertEqual([rule for rule in refused if rule in guard.git_reads_refused()], guard.git_reads_refused(), refused)
        self.assertFalse([tool for tool in tools if tool.startswith("Bash(gh")], tools)
        for write in ("git push origin feat", "git commit -am x", "git reset --hard", "git checkout main",
                      "git diff --output=/tmp/x", "gh pr comment 230 -b x"):
            self.assertFalse(permrules.runs(write, tools, refused), write)
        answer = self.ended(1)
        self.assertIn(f"/acme/api/pull/230#issuecomment-{self.record()['comment']['id']}, the whole file", answer,
                      "conflict-end gives the comment's link: the session has nothing to read back")
        [post] = self.posts()
        body = post["fields"]["body"]
        self.assertTrue(body.startswith(MARKER), body)
        self.assertIn("**Conflicts with main** after #12 merged: suggestions to resolve them; the author decides.", body)
        self.assertIn("## app.txt", body)
        self.assertFalse([m for m in self.box.mutations() if "/pulls/230/reviews" in m["path"]], "no lock, no review")
        self.assertEqual((self.box.git(self.mine, "rev-parse", "HEAD"), self.box.git(self.mine, "worktree", "list")),
                         before, "your folder is never touched")

        self.box.push_to("acme/api", {"other.txt": "y\n"}, "Other (#13)")
        self.cycle()
        self.assertEqual((len(self.events()), len(self.posts()), len(self.started())), (1, 1, 1),
                         "main moved again with the same conflict: nothing")

        self.box.push_to("acme/api", {"lib.txt": "alpha\nbeta-main\n"}, "Lib (#14)")
        self.cycle()
        self.assertIn("conflicts with main after #12, #14 merged: app.txt, lib.txt", self.events()[-1])
        self.ended(2)
        self.assertEqual(len(self.posts()), 2)
        self.assertIn("## lib.txt", self.posts()[-1]["fields"]["body"])
        latest = self.record()["comment"]["id"]
        self.assertEqual(self.deletes(), [f"repos/acme/api/issues/comments/{latest - 1}"], "the earlier comment replaced")

        self.box.push_to("acme/api", {"app.txt": "one\ntwo-pr\nthree\n", "lib.txt": "alpha\nbeta-pr\n"}, "Take #230's (#15)")
        self.cycle()
        self.assertEqual(self.deletes()[-1], f"repos/acme/api/issues/comments/{latest}", "resolved: deleted")
        self.assertEqual((self.record()["files"], self.record().get("comment")), ([], None))
        self.assertEqual(len(self.started()), 2)

    def test_your_own_pr_gets_its_suggestions_on_the_card_and_nothing_on_github(self):
        head = self.branch("mine", {"other.txt": "mine\n"})
        self.box.repo("acme/api", lambda d: [p.update(headRefOid=head, headRefName="mine", baseRefName="main")
                                             for p in d["prs"] if p["number"] == 199])
        with open(os.path.join(self.box.state, "self-review", "api", "199.seen.json"), "w") as out:
            json.dump({"head": head}, out)                # its private review was decided: only the conflict here
        self.cycle()
        self.box.push_to("acme/api", {"other.txt": "main\n"}, "Other on main (#12)")
        self.cycle()
        self.assertIn("suggestions kept on the My PRs card, the whole file", self.ended(1))
        self.assertEqual(self.posts(199), [], "nothing on GitHub")
        kept = self.record(199)["suggested"]
        self.assertEqual((kept["head"], kept["files"]), (head, ["other.txt"]))
        self.assertIn("## other.txt", kept["text"])
        launched = [line for line in self.box.lines("claude.log") if "args" in line][-1]["args"]
        self.assertIn("conflict pass api #199", launched)

    def test_a_conflict_pass_in_line_is_apart_from_review_now_and_go_first(self):
        conflict = {"head": self.head, "main": "b" * 40, "files": ["app.txt"], "after": []}
        path = os.path.join(self.box.state, "background", "queue.json")
        with open(path, "w") as out:
            json.dump([{"repo": "api", "pr": 230, "lines": 2, "why": "auto", "at": "2026-10-03T08:00:00Z",
                        "since": "2026-10-03T08:00:00Z", "conflict": conflict}], out)
        listed = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); import background, "
                               "prwatch; found = background.listing(prwatch.load()); "
                               "print(json.dumps([sorted(found['queue']), sorted(found['conflicts'])]))"])
        self.assertEqual(json.loads(listed.stdout), [[], ["api#230"]], listed.stderr)
        self.box.run(["/usr/bin/python3", os.path.join(REPO, "bin", "background.py"), "review-now", "api", "230"])
        with open(path) as source:
            kept = [entry for entry in json.load(source) if entry.get("conflict")]
        self.assertEqual(len(kept), 1)
        self.assertFalse(kept[0].get("asked") or kept[0].get("front"), "Review now never takes the conflict pass")

    def test_not_reviewed_gets_nothing_and_the_setting_off_no_pass(self):
        self.box.edit_config(lambda c: c.update(rules=[{"author": "mia", "review_level": "none"}]))
        self.box.push_to("acme/api", {"app.txt": "one\ntwo-main\nthree\n"}, "Change two on main (#12)")
        self.cycle()
        self.assertEqual((self.events(), self.started(), self.posts()), ([], [], []), "Not reviewed: nothing")

        self.box.edit_config(lambda c: c.update(rules=[{"author": "mia", "suggest_conflicts": False}]))
        self.box.push_to("acme/api", {"lib.txt": "alpha\nbeta-main\n"}, "Lib (#14)")
        self.cycle()
        [event] = self.events()
        self.assertIn("review: no conflict pass (off)", event)
        self.assertEqual((self.started(), self.posts()), ([], []))
        self.assertEqual(json.loads(self.box.state_file("background/queue.json") or "[]"), [])


class Session(unittest.TestCase):
    """The pass trusts conflict-end's answer: don't-ask mode refuses a gh read of the comment (Errors filed one as a
    gap in the list, 2026-10-09). Step 3 says there is nothing to read back, and the list stays without gh. The
    answer names the comment's link: bin/rebase/tests/test_conflicts.py."""

    def setUp(self):
        sys.path.insert(0, os.path.join(REPO, "bin"))
        import background
        import shortpass
        self.background, self.conflicts = background, shortpass.module({"conflict": {"files": ["a.py"]}})
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}

    def step3(self, private):
        text = self.conflicts.prompt({}, self.repo, 230, "s1", "pr-watch-api-230", "/own", private, 10, 5, "/bin")
        return next(line for line in text.splitlines() if line.startswith("3. Run "))

    def test_step_3_says_there_is_nothing_to_read_back(self):
        self.assertIn("(it posts the file unchanged as one PR comment and prints its link). There is nothing to read "
                      "back.", self.step3(False))
        self.assertIn("(it keeps the file unchanged on the My PRs card). There is nothing to read back.",
                      self.step3(True))

    def test_the_list_has_no_gh_and_only_its_two_commands_the_searches_and_git_s_reads(self):
        tools = self.conflicts.allowed_tools("/own", self.background.spelled, "/bin")
        self.assertEqual([tool for tool in tools if tool.startswith("Bash(") and not tool.startswith("Bash(git ")],
                         ["Bash(/bin/watch-prs.py conflict-start *)", "Bash(/bin/watch-prs.py conflict-end *)"]
                         + guard.searches())
        self.assertIn("Bash(git diff *)", tools)
        self.assertNotIn("Bash(git push *)", tools)

    def test_the_list_has_the_trial_merge_that_names_the_files_that_clash(self):
        """Error 1247a2c96ec2: the pass's `git merge-tree --write-tree --name-only <main> <head>` was refused."""
        tools = self.conflicts.allowed_tools("/own", self.background.spelled, "/bin")
        self.assertIn("Bash(git merge-tree *)", tools)
        self.assertIn("Bash(git *--output*)", self.conflicts.denied_tools(self.background.spelled),
                      "its options that write a file stay refused")

    def test_its_launch_refuses_git_s_options_that_run_a_command_or_write_a_file(self):
        denied = self.conflicts.denied_tools(self.background.spelled)
        self.assertIn("Bash(git *--output*)", denied)
        self.assertIn("Bash(git *--ext-diff*)", denied)

    def test_the_prompt_says_git_reads_run_in_its_folder_and_no_git_c(self):
        text = self.conflicts.prompt({}, self.repo, 230, "s1", "pr-watch-api-230", "/own", False, 10, 5, "/bin")
        self.assertIn("git runs in this folder, no git -C", text)
        self.assertIn("git's reading commands (log, show, diff, blame)", text)


class Settings(unittest.TestCase):
    """Suggest how to resolve conflicts with main: on by default; global, per repo and per author, as the other
    review settings; Save keeps it."""

    def setUp(self):
        sys.path.insert(0, os.path.join(REPO, "bin"))
        import prwatch
        from settings import api as settings
        self.prwatch, self.settings = prwatch, settings

    def test_on_by_default_and_a_rule_on_a_repo_or_an_author_wins(self):
        repo = {"name": "api", "repo": "acme/api", "host": "github.com"}
        rules = [{"repo": "api", "suggest_conflicts": False}, {"repo": "api", "author": "mia", "suggest_conflicts": True}]
        said = lambda config, author: self.prwatch.pr_settings(config, repo, author)["suggest_conflicts"]
        self.assertTrue(said({}, "lena"))
        self.assertFalse(said({"suggest_conflicts": False}, "lena"))
        self.assertEqual((said({"rules": rules}, "lena"), said({"rules": rules}, "mia")), (False, True))
        self.assertFalse(self.prwatch.pr_settings({}, dict(repo, suggest_conflicts=False), "lena")["suggest_conflicts"])

    def test_a_rule_that_sets_only_it_saves(self):
        groups, rules, problem = self.settings.review_rules({"rules": [{"author": "mia", "suggest_conflicts": False}]})
        self.assertEqual((rules, problem), ([{"author": "mia", "suggest_conflicts": False}], None))


if __name__ == "__main__":
    unittest.main()
