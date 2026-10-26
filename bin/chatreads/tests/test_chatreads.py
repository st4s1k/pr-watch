"""The words a chat's session reads with (code, board, prs, pr-checks; refs is refs.py's): each prints for a sample on
the test kit, a fake Jira and gh and a temp git repo with a local remote, and writes nothing. Seconds."""
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chatreads import api  # noqa: E402
from chatreads import board, code as codeword  # noqa: E402
from core import fakes, jira  # noqa: E402
from kit import Kit  # noqa: E402

SITE = "https://shop.example.test"
SEARCH = "/rest/api/3/search/jql"
ISSUES = {"issues": [
    {"key": "SHOP-12", "fields": {"summary": "Refund a cancelled order", "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
                                  "assignee": {"displayName": "Ana"}}},
    {"key": "SHOP-13", "fields": {"summary": "Cancel a paid order", "status": {"name": "To Do", "statusCategory": {"key": "new"}},
                                  "assignee": None}}], "isLast": True}


def git(folder, *args):
    subprocess.run(["git", "-C", folder, "-c", "user.name=t", "-c", "user.email=t@example.test", *args], check=True,
                   capture_output=True)


class Reads:
    """What the top gives the words (bin/chatreadsctl.py): GitHub's open PRs of a repo, one PR and the failing checks of
    one; Jira's search, the team's project key and the JQL quoting."""

    issues = staticmethod(lambda host, site, jql: host.jira.call(site, SEARCH, {"jql": jql})["issues"])
    project = staticmethod(lambda config: str(config.get("jira_team") or "").split("-")[0] if "-" in str(config.get("jira_team")) else "")
    quoted = staticmethod(lambda words: '"' + words.replace("\\", "\\\\").replace('"', '\\"') + '"')
    broken = clean = False

    def __init__(self):
        self.asked = []

    def open_prs(self, repo):
        self.asked.append(("prs", repo["name"]))
        if self.broken and repo["name"] == "web":
            raise RuntimeError("HTTP 502")
        return [{"number": 7, "title": "Fix the refund", "author": {"login": "ana"}, "headRefName": "fix/refund", "isDraft": False}] \
            if repo["name"] == "api" else []

    def pr(self, repo, number):
        self.asked.append(("pr", repo["name"], number))
        return {"number": number, "title": "Fix the refund", "author": {"login": "ana"}, "headRefName": "fix/refund",
                "state": "OPEN", "url": "https://github.com/acme/api/pull/7"}

    def failing(self, repo, number):
        self.asked.append(("failing", repo["name"], number))
        if self.clean:
            return []
        return [{"name": "unit-tests", "required": True, "url": "https://github.com/acme/api/actions/runs/1", "at": None}]


class Words(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        remote, self.work = (os.path.join(self.tmp, name) for name in ("remote.git", "work"))
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", remote], check=True)
        subprocess.run(["git", "clone", "-q", remote, self.work], check=True, capture_output=True)
        git(self.work, "checkout", "-q", "-b", "main")
        self.write("src/refund.py", "def refund(order):\n    return order.paid\n")
        git(self.work, "add", "."), git(self.work, "commit", "-q", "-m", "first"), git(self.work, "push", "-q", "origin", "main")
        self.write("src/refund.py", "def refund(order):\n    return LOCAL_ONLY\n")   # not committed: never read
        self.kit = Kit(config={"jira_site": SITE, "jira_team": "SHOP-Owls", "reference_repos": [],
                               "repos": [{"name": "api", "repo": "acme/api", "host": "github.com", "folder": self.work},
                                         {"name": "web", "repo": "acme/web", "host": "github.com"}]},
                       jira=fakes.Jira({SEARCH: ISSUES}))
        self.addCleanup(self.kit.close)
        self.reads = Reads()
        env = {"PR_WATCH_LOCAL_REMOTES_ONLY": "1"}
        self.addCleanup(lambda old=dict(os.environ): (os.environ.clear(), os.environ.update(old)))
        os.environ.update(env)

    def write(self, path, text):
        os.makedirs(os.path.dirname(os.path.join(self.work, path)), exist_ok=True)
        with open(os.path.join(self.work, path), "w") as out:
            out.write(text)

    def run_word(self, *argv):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = api.run_ctl(self.kit, list(argv), self.reads)
        return code, out.getvalue(), err.getvalue()

    def push_new(self):
        """A commit on the remote's main that the folder has not fetched."""
        other = os.path.join(self.tmp, "other")
        subprocess.run(["git", "clone", "-q", os.path.join(self.tmp, "remote.git"), other], check=True, capture_output=True)
        os.makedirs(os.path.join(other, "src"), exist_ok=True)
        with open(os.path.join(other, "src", "ledger.py"), "w") as out:
            out.write("def ledger():\n    return 'fresh at main'\n")
        git(other, "add", "."), git(other, "commit", "-q", "-m", "ledger"), git(other, "push", "-q", "origin", "HEAD:main")

    # ---------- code ----------

    def test_code_searches_origins_main_never_the_work_tree(self):
        code, out, _ = self.run_word("code", "api", "refund")
        self.assertEqual(code, 0)
        self.assertIn("api:src/refund.py:1:def refund(order):", out)
        code, out, _ = self.run_word("code", "api", "LOCAL_ONLY")
        self.assertEqual((code, out), (1, ""))

    def test_code_fetches_first(self):
        self.push_new()
        code, out, _ = self.run_word("code", "api", "fresh at main")
        self.assertEqual(code, 0)
        self.assertIn("api:src/ledger.py:2:", out)

    def test_code_limits_the_search_to_paths_after_two_dashes(self):
        self.push_new()
        code, out, _ = self.run_word("code", "api", "def ", "--", "src/ledger.py")
        self.assertEqual(code, 0)
        self.assertEqual([line.split(":")[1] for line in out.splitlines()], ["src/ledger.py"])

    def test_code_show_prints_one_file_at_main(self):
        code, out, _ = self.run_word("code", "api", "show", "src/refund.py")
        self.assertEqual((code, out), (0, "def refund(order):\n    return order.paid\n"))

    def test_code_takes_a_pattern_that_looks_like_an_option_as_a_pattern(self):
        target = os.path.join(self.tmp, "written")
        code, out, err = self.run_word("code", "api", f"--output={target}")
        self.assertEqual((code, out), (1, ""))
        self.assertFalse(os.path.exists(target))

    def test_code_refuses_what_is_no_repo_or_no_path(self):
        for argv in (("code", "nope", "x"), ("code", "api"), ("code", "api", "x", "--", "../etc/passwd"),
                     ("code", "api", "x", "--", "-n"), ("code", "api", "x", "--", ":(top)src"),
                     ("code", "api", "show", "../x"), ("code", "api", "show", "-x"), ("code", "api", "show"),
                     ("code", "web", "x")):
            code, out, err = self.run_word(*argv)
            self.assertEqual((code, out), (2, ""), argv)
            self.assertTrue(err, argv)

    def test_code_cuts_a_long_search_and_says_so(self):
        with mock.patch.object(codeword, "LINES", 1):
            code, out, _ = self.run_word("code", "api", "order")
        self.assertEqual(len(out.splitlines()), 1 + 1)
        self.assertIn("cut at 1 of ", out)

    def test_code_reads_the_last_commit_when_the_fetch_fails(self):
        subprocess.run(["git", "-C", self.work, "remote", "set-url", "origin", os.path.join(self.tmp, "gone.git")], check=True)
        code, out, err = self.run_word("code", "api", "refund")
        self.assertEqual(code, 0)
        self.assertIn("api:src/refund.py:1:", out)
        self.assertIn("note: api:", err)

    def test_code_show_of_a_missing_file_or_a_binary_file_is_exit_1(self):
        with open(os.path.join(self.work, "logo.png"), "wb") as out:
            out.write(b"\x89PNG\0\0\0")
        git(self.work, "add", "logo.png"), git(self.work, "commit", "-q", "-m", "logo"), git(self.work, "push", "-q", "origin", "main")
        for path in ("src/nothing.py", "logo.png"):
            code, out, err = self.run_word("code", "api", "show", path)
            self.assertEqual((code, out), (1, ""), path)
            self.assertTrue(err, path)

    # ---------- board ----------

    def test_board_lists_the_open_tickets_of_the_team_project(self):
        code, out, _ = self.run_word("board")
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines(), ["SHOP-12 · Refund a cancelled order · In Progress · Ana",
                                            "SHOP-13 · Cancel a paid order · To Do · unassigned"])
        (site, path, body), = self.kit.jira.calls
        self.assertEqual((site, path), (SITE, SEARCH))
        self.assertEqual(body["jql"], "project = SHOP AND statusCategory != Done ORDER BY Rank ASC")

    def test_board_open_is_the_same_list(self):
        self.assertEqual(self.run_word("board", "open")[1], self.run_word("board")[1])

    def test_board_text_finds_a_duplicate_by_words_and_escapes_them(self):
        code, out, _ = self.run_word("board", 'refund "paid" \\ order')
        self.assertEqual(code, 0)
        self.assertIn("SHOP-12", out)
        self.assertEqual(self.kit.jira.calls[0][2]["jql"],
                         'project = SHOP AND text ~ "refund \\"paid\\" \\\\ order" ORDER BY updated DESC')

    def test_board_only_reads_jira(self):
        self.run_word("board"), self.run_word("board", "refund")
        self.assertEqual({call[1] for call in self.kit.jira.calls}, {SEARCH})
        self.assertTrue(all(len(call) == 3 for call in self.kit.jira.calls), "no PUT or POST with a method")

    def test_board_without_a_team_key_lists_your_own_open_tickets(self):
        self.kit.settings_now["jira_team"] = "Owls"
        self.run_word("board"), self.run_word("board", "refund")
        self.assertEqual([call[2]["jql"] for call in self.kit.jira.calls],
                         ["assignee = currentUser() AND statusCategory != Done ORDER BY Rank ASC",
                          'text ~ "refund" ORDER BY updated DESC'])

    def test_board_is_cut_at_a_hard_limit_and_says_so(self):
        with mock.patch.object(board, "LIMIT", 1):
            code, out, _ = self.run_word("board")
        self.assertEqual(out.splitlines(), ["SHOP-12 · Refund a cancelled order · In Progress · Ana", "cut at 1 of 2 tickets: search by words to narrow it"])

    def test_board_without_jira_set_up_says_so(self):
        self.kit.settings_now["jira_site"] = ""
        code, out, err = self.run_word("board")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Jira is not set up", err)

    def test_board_says_why_when_jira_does_not_answer(self):
        self.kit.jira.answers[SEARCH] = jira.Failed(500, "boom")
        code, out, err = self.run_word("board")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("boom", err)

    def test_board_gives_jiras_own_reason(self):
        self.kit.jira.answers[SEARCH] = jira.Failed(400, "HTTP 400", "the text parameter is invalid")
        self.assertIn("the text parameter is invalid", self.run_word("board", "*x")[2])

    # ---------- prs and pr-checks ----------

    def test_prs_lists_the_open_prs_of_every_repo_or_one(self):
        code, out, _ = self.run_word("prs", "all")
        self.assertEqual((code, out), (0, "api #7 · Fix the refund · ana · fix/refund\nweb: no open PRs\n"))
        self.assertEqual(self.run_word("prs", "web")[1], "web: no open PRs\n")
        self.assertEqual(self.run_word("prs")[1], out)
        self.assertEqual(self.run_word("prs", "nope")[0], 2)

    def test_pr_checks_names_the_pr_and_its_failing_checks(self):
        code, out, _ = self.run_word("pr-checks", "api", "7")
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines(), ["api #7 · Fix the refund · ana · fix/refund · OPEN · https://github.com/acme/api/pull/7",
                                            "failing: unit-tests (required) https://github.com/acme/api/actions/runs/1"])

    def test_pr_checks_takes_a_repo_and_a_number_only(self):
        for argv in (("pr-checks", "api"), ("pr-checks", "api", "7; ls"), ("pr-checks", "api", "-1"),
                     ("pr-checks", "nope", "7"), ("pr-checks", "api", "7", "8")):
            code, out, err = self.run_word(*argv)
            self.assertEqual((code, out), (2, ""), argv)
        self.assertEqual(self.reads.asked, [])

    def test_prs_goes_on_when_one_repo_cannot_be_read(self):
        self.reads.broken = True
        code, out, err = self.run_word("prs", "all")
        self.assertEqual((code, out), (1, "api #7 · Fix the refund · ana · fix/refund\n"))
        self.assertIn("web: HTTP 502", err)

    def test_pr_checks_says_when_nothing_fails(self):
        self.reads.clean = True
        self.assertEqual(self.run_word("pr-checks", "api", "7")[1].splitlines()[-1], "no failing checks")

    def test_an_unknown_word_is_refused(self):
        code, _, err = self.run_word("merge", "api", "7")
        self.assertEqual(code, 2)
        self.assertIn("usage", err)


if __name__ == "__main__":
    unittest.main()
