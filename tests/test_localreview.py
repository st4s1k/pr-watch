"""Review before the push (bin/localreview.py): the review that answers on a PR's channel reads the fixes in your
checkout, read only, marks them fixed locally, and a push of exactly that change needs no new pass. The maintainer:
"fix locally until the reviewer is satisfied". No sandbox: temporary folders, git clones of our own, the clock given."""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import autofix  # noqa: E402
import background  # noqa: E402
import channel  # noqa: E402
import channelhint  # noqa: E402
import channeltalk  # noqa: E402
import localreview  # noqa: E402
import mineevent  # noqa: E402
import prwatch  # noqa: E402
import pushcarry  # noqa: E402
import selfcarry  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402

T0 = datetime(2026, 10, 4, 9, 30, tzinfo=timezone.utc)
RETRY = "".join(f"retry line {n}\n" for n in range(1, 51))
DB = "".join(f"db line {n}\n" for n in range(1, 21))
PR = {"title": "Retry the upload", "body": "Bounds the retry."}
FINDINGS = [{"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": "with connect() as db:"}]


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                           *args], check=True, capture_output=True, text=True).stdout.strip()


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        rebased = mock.patch.object(pushcarry, "carried", return_value=False)   # it asks GitHub: tests/test_rebase.py
        rebased.start()
        self.addCleanup(rebased.stop)
        self.clone = os.path.join(self.tmp, "api")
        os.makedirs(os.path.join(self.clone, "src"))
        git(self.tmp, "init", "-q", "-b", "main", self.clone)
        git(self.clone, "remote", "add", "origin", "https://github.com/acme/api.git")
        self.write("src/retry.py", RETRY)
        self.write("src/db.py", DB)
        git(self.clone, "add", ".")
        git(self.clone, "commit", "-q", "-m", "base")
        git(self.clone, "checkout", "-q", "-b", "feature/retry")
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "while True: retry()\n"))
        git(self.clone, "commit", "-q", "-am", "the PR")
        self.head = git(self.clone, "rev-parse", "HEAD")
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me", "folder": self.clone}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [self.repo], "session_list": True, "title": "PR Watch"}
        os.makedirs(channel.folder(self.config))
        os.makedirs(selfreview.folder(self.config, "api"))
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": self.head, "text": selfreview.text_hash(PR), "branch": "feature/retry",
                            "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": self.head, "summary": "one line", "findings": FINDINGS, "fixed": []})
        code, message = selfreview.end(self.config, self.repo, 199)      # the channel opens by itself
        self.assertEqual(code, 0, message)
        self.assertIsNotNone(channel.opened(self.config, "api", 199))

    def write(self, path, text):
        with open(os.path.join(self.clone, path), "w") as out:
            out.write(text)

    def record(self):
        return selfreview.read(self.config, "api", 199)

    def finding(self, key):
        return next(item for item in self.record()["findings"] if item["id"] == key)

    def fix_locally(self):
        """The session that fixes: f1 fixed in the retry, two lines added above f2's line in db.py, staged."""
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3): retry()\n"))
        self.write("src/db.py", DB.replace("db line 3\n", "db line 3\nimport contextlib\nimport db\n"))
        git(self.clone, "add", "src")

    def state_of_the_folder(self):
        """What a read must leave as it was: the index's bytes, the status, the head."""
        with open(os.path.join(self.clone, ".git", "index"), "rb") as source:
            index = hashlib.sha1(source.read()).hexdigest()
        return index, git(self.clone, "status", "--porcelain"), git(self.clone, "rev-parse", "HEAD")


class ReadsTheLocalWork(Base):

    def test_fixed_locally_is_read_read_only_in_the_folder_the_channel_names_and_then_marked(self):
        ok, said = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "the loop has a bound")
        self.assertFalse(ok, "not before the review read the local work")
        self.assertIn("localreview.py read api 199", said)
        self.fix_locally()
        before = self.state_of_the_folder()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertEqual(self.state_of_the_folder(), before, "a read writes nothing in your folder, not even the index")
        self.assertIn(f"the local work in {os.path.realpath(self.clone)} (branch feature/retry) against "
                      f"{self.head[:7]}", text)
        self.assertIn("+for _ in range(3): retry()", text)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", text)
        local = self.record()["local"]
        self.assertEqual((local["head"], local["lines"]), (self.head, {"src/db.py": [[4, 5]], "src/retry.py": [[42, 42]]}))
        self.assertTrue(local["patch"])
        ok, said = selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "the loop has a bound")
        self.assertTrue(ok, said)
        self.assertEqual((self.finding("f1")["mark"], self.finding("f1")["why"]), ("fixed locally", "the loop has a bound"))

    def test_the_review_session_may_run_the_read_and_no_git_in_another_folder(self):
        tools = selfreview.channel_tools(self.config, lambda path: [path])
        here = os.path.join(REPO, "bin", "localreview.py")
        self.assertIn(f"Bash({here} *)", tools)
        self.assertFalse([rule for rule in tools if "git -C" in rule], "the folder is read by pr-watch's command only")
        self.assertIn("localreview.py", background.OWN_STEPS, "its description needs no why")

    def test_the_read_runs_as_the_session_runs_it_a_command_not_python3(self):
        self.fix_locally()                     # without its run bit it does not start (a session gets exit 126)
        path = os.path.join(self.tmp, "config.json")
        prwatch.write_json(path, self.config)
        done = subprocess.run([os.path.join(REPO, "bin", "localreview.py"), "read", "api", "199"], capture_output=True,
                              text=True, env=dict(os.environ, PR_WATCH_CONFIG=path))
        self.assertEqual(done.returncode, 0, done.stderr or done.stdout)
        self.assertIn("lines changed: src/db.py 4-5; src/retry.py 42", done.stdout)
        self.assertEqual(self.record()["local"]["head"], self.head)

    def test_no_read_in_a_folder_on_another_branch_or_without_the_head_or_with_no_channel(self):
        git(self.clone, "checkout", "-q", "main")
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 1)
        self.assertIn("is on main, not on the PR's feature/retry", text)
        self.assertNotIn("local", self.record())
        git(self.clone, "checkout", "-q", "feature/retry")
        self.repo["folder"] = self.tmp
        self.assertIn("is not a clone of api", localreview.read(self.config, "api", 199)[1])
        self.repo["folder"] = self.clone
        channel.close(self.config, "api", 199, "Close on the card", T0)
        channel.due(self.config, T0.replace(hour=10))
        self.assertIn("no channel open", localreview.read(self.config, "api", 199)[1])

    def test_the_folder_of_a_session_the_hook_told_is_read_first(self):
        tree = os.path.join(self.tmp, "api-retry")
        git(self.clone, "checkout", "-q", "main")
        git(self.clone, "worktree", "add", "-q", tree, "feature/retry")
        self.config["auto_fix"] = {"on": True}            # the hook speaks only with Auto-fix on, and the PR's own
        autofix.put(self.config, "api", 199, True, "test")
        self.assertTrue(channelhint.line(self.config, "s-1", tree, T0))
        self.assertEqual(channel.opened(self.config, "api", 199)["folders"], [tree])
        with open(os.path.join(tree, "src", "retry.py"), "w") as out:
            out.write(RETRY)
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        self.assertIn(f"the local work in {os.path.realpath(tree)} (branch feature/retry)", text)

    def test_a_new_finding_goes_only_on_a_line_the_local_work_changed(self):
        self.fix_locally()
        self.assertIn("read the local work first", localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused.")[1])
        localreview.read(self.config, "api", 199)
        ok, said = localreview.add(self.config, "api", 199, "src/db.py", 12, "Unused import.")
        self.assertFalse(ok)
        self.assertIn("src/db.py:12 is not a line the local work changed (4-5)", said)
        ok, said = localreview.add(self.config, "api", 199, "src/db.py", 5, "Unused import.", "drop it")
        self.assertTrue(ok, said)
        added = self.finding("f3")
        self.assertEqual((added["line"], added["since"], added["mark"], added["local"]), (5, "new", "", True))

    def test_nothing_left_but_fixed_locally_closes_the_channel_saying_ready_to_push(self):
        self.fix_locally()
        localreview.read(self.config, "api", 199)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")
        self.assertEqual(channeltalk.nothing_left(self.record()), "", "f2 is still open")
        selfmark.mark(self.config, "api", 199, "f2", "fixed locally", "closed with a with")
        self.assertEqual(channeltalk.nothing_left(self.record()),
                         f"ready to push: f1, f2 fixed locally against {self.head[:7]}, nothing left open; a push of "
                         "exactly that change needs no new review")


class ThePush(Base):

    def setUp(self):
        super().setUp()
        self.fix_locally()
        code, text = localreview.read(self.config, "api", 199)
        self.assertEqual(code, 0, text)
        selfmark.mark(self.config, "api", 199, "f1", "fixed locally", "bounded")

    def test_a_push_of_the_diff_the_review_read_queues_no_pass_and_the_review_moves(self):
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        record = self.record()
        self.assertEqual((record["head"], record["carried"]["from"], record["carried"]["local"]), (new, self.head, True))
        self.assertNotIn("local", record, "a read counts for one push")
        self.assertEqual(self.finding("f1")["mark"], "done", "done comes with the push")
        self.assertEqual((self.finding("f2")["mark"], self.finding("f2")["line"]), ("", 11), "moved with the push")
        self.assertEqual(self.finding("f2")["link"], f"https://github.com/acme/api/blob/{new}/src/db.py#L11")
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            self.assertIn(f"api PR 199: pushed {new[:7]}, the change its review read before the push: the private "
                          f"review moved from {self.head[:7]}, no new review; f1 done", log.read())
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new), "and nothing at the next look")

    def test_the_tickets_criteria_move_with_the_push_as_the_findings_do(self):
        """A criterion's row has no id: its line moves by its place (bin/selfcriteria.py), as a finding's does."""
        record = self.record()
        record["acs"] = [{"ac": "1", "says": "Closes the connection", "verdict": "met", "file": "src/db.py", "line": 9,
                          "link": f"https://github.com/acme/api/blob/{self.head}/src/db.py#L9"},
                         {"ac": "2", "says": "The admin page", "verdict": "out of scope"}]
        prwatch.write_json(selfreview.record_path(self.config, "api", 199), record)
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertIsNone(localreview.news(self.config, self.repo, 199, new))
        rows = self.record()["acs"]
        self.assertEqual((rows[0]["line"], rows[0]["link"]), (11, f"https://github.com/acme/api/blob/{new}/src/db.py#L11"))
        self.assertEqual(rows[1], {"ac": "2", "says": "The admin page", "verdict": "out of scope"}, "no place: as it was")

    def test_a_push_with_more_in_it_is_a_recheck(self):
        self.write("src/db.py", DB.replace("db line 1\n", "db line one\n"))
        git(self.clone, "commit", "-q", "-am", "the fixes and more")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(localreview.news(self.config, self.repo, 199, new), "pushed")
        record = self.record()
        self.assertEqual(record["head"], self.head)
        self.assertNotIn("local", record)
        self.assertEqual(self.finding("f1")["mark"], "fixed locally", "the recheck says what still holds")

    def test_with_automatic_review_off_the_card_and_review_now_see_it_moved(self):
        git(self.clone, "commit", "-q", "-m", "the fixes")
        new = git(self.clone, "rev-parse", "HEAD")
        self.assertEqual(background.reviewed_at(self.config, self.repo, 199, dict(PR, headRefOid=new)), new,
                         "the start step's check: already reviewed at that head")
        self.assertEqual(localreview.record_at(self.config, self.repo, 199, new, self.record())["head"], new)

    def test_a_push_that_differs_only_in_whitespace_is_a_recheck(self):
        self.write("src/retry.py", RETRY.replace("retry line 42\n", "for _ in range(3):  retry()\n"))
        git(self.clone, "commit", "-q", "-am", "the fixes, spaced otherwise")
        self.assertEqual(localreview.news(self.config, self.repo, 199, git(self.clone, "rev-parse", "HEAD")), "pushed")

    def test_auto_rebase_carrying_the_review_opens_a_finding_fixed_locally_again(self):
        self.assertTrue(selfcarry.carry(self.config, self.repo, 199, self.head, "d" * 40, "e" * 40, "main",
                                        lambda path, line: line))
        self.assertEqual((self.finding("f1")["mark"], self.record()["head"]), ("", "d" * 40), "to be read again")
        self.assertNotIn("local", self.record())

    def test_the_watcher_asks_through_the_read(self):
        with mock.patch.object(background, "active", return_value=(True, "")), \
                mock.patch.object(localreview, "news", return_value=None) as news:
            self.assertEqual(mineevent.seen(self.config, self.repo, 199, "b" * 40, 10), [])
        news.assert_called_once_with(self.config, self.repo, 199, "b" * 40, None)

    def test_a_recheck_that_still_finds_one_fixed_locally_opens_it_again(self):
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": "c" * 40, "text": "t", "branch": "feature/retry", "title": PR["title"]})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": "c" * 40, "summary": "one line", "fixed": [],
                            "findings": [dict(FINDINGS[0], earlier="f1"), dict(FINDINGS[1], earlier="f2")]})
        self.assertEqual(selfreview.end(self.config, self.repo, 199)[0], 0)
        self.assertEqual(self.finding("f1")["mark"], "", "still there at the new head: open again")
        self.assertNotIn("why", self.finding("f1"))


class ChangedLines(unittest.TestCase):

    def test_added_changed_and_deleted_lines_per_file(self):
        diff = ("diff --git a/a.py b/a.py\n--- a/a.py\n+++ b/a.py\n@@ -3,3 +3,4 @@ def x():\n ctx\n-old\n+new\n+more\n"
                " ctx\n@@ -20,2 +21,1 @@\n ctx\n-gone\ndiff --git a/b.py b/b.py\ndeleted file mode 100644\n--- a/b.py\n"
                "+++ /dev/null\n@@ -1 +0,0 @@\n-all\n")
        self.assertEqual(localreview.changed_lines(diff), {"a.py": [[4, 5], [22, 22]]})


if __name__ == "__main__":
    unittest.main()
