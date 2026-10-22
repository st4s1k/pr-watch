"""A recheck after a rebased or rewritten push (bin/selfrecheck.py, bin/myprs/interdiff.py): the lines that differ between
the PR's diff at its last full review and its diff now are measured against the PR's lines, 40 % or more is a full
review, and the range line's git range-diff pairs each commit with its old self however much its patch changed. Bug:
trading PR 198's one commit went from 21 files (+353 -299) to 29 files (+41 -1200); its pass stayed a recheck ("not
measured") and its range line paired nothing, so it showed no patch diff. No sandbox: plain functions, a temporary
folder, gh answered here, git only in a folder of the test's own."""
import os
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
sys.path.insert(0, TESTS)
from myprs import interdiff  # noqa: E402
import prwatch  # noqa: E402
import ghfake  # noqa: E402
import selfrecheck  # noqa: E402
import test_selfrecheck as recheck_tests  # noqa: E402  (the module, not its classes: their tests run there only)

API, FULL, OLD, NEW = recheck_tests.API, recheck_tests.FULL, recheck_tests.OLD, recheck_tests.NEW
THEN = [f"+    attempt_{n}()" for n in range(60)]   # the PR's changed lines at its last full review


def diff(*changed, at=3, context="    retry = 0", name="src/retry.py"):
    """GitHub's compare of base...head as interdiff.FILES reads it: one file whose patch holds these changed lines
    under a hunk header and a context line, neither of them counted."""
    patch = "\n".join([f"@@ -{at},2 +{at},80 @@ def upload():", f" {context}", *changed])
    return [{"name": name, "patch": patch, "changes": len(changed)}]


def files(*diffs):
    """interdiff.files() of these diff()s."""
    return {file["name"]: file for one in diffs for file in one}


class Measured(recheck_tests.Base):

    def test_a_rewrite_that_changes_40_percent_of_the_pr_gets_a_full_review(self):
        self.reviewed(fullHead=OLD)
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [5000]}   # main's changes too
        self.compared[f"main...{OLD}"] = diff(*THEN)
        self.compared[f"main...{NEW}"] = diff(*THEN[:50], *[f"+    bounded_{n}()" for n in range(30)])
        said, started = self.start()
        self.assertIn("pass: a full review: rebased or rewritten since its last full review at 3b57126: 40 changed "
                      "lines differ from its diff then, 40 % of the PR's 100 (40 % or more): review the whole PR as a "
                      "first review", said, "10 lines gone and 30 new of the PR's 100")
        self.assertNotIn("range:", said)
        self.assertEqual(started["pass"], "full")

    def test_a_rewrite_that_changes_less_stays_a_recheck_and_says_its_share(self):
        self.reviewed(fullHead=OLD)
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [5000]}
        self.compared[f"main...{OLD}"] = diff(*THEN)
        self.compared[f"main...{NEW}"] = diff(*THEN[:50], *[f"+    bounded_{n}()" for n in range(29)])
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (rebased or rewritten since its last full review at 3b57126: 39 % "
                      "of the PR's lines differ from its diff then)", said)
        self.assertNotIn("not measured", said)
        self.assertIn(f"range: git range-diff --creation-factor=100 origin/main {OLD} {NEW} (the PR's commits at the "
                      "last review against its commits now, each paired with its old self however much its patch "
                      "changed", said)
        self.assertEqual(started["pass"], "recheck")

    def test_a_rebase_that_moved_no_line_of_the_pr_is_0_percent(self):
        """main's changes are not the PR's: its hunks moved and their context changed, its own lines did not."""
        self.reviewed(fullHead=FULL)
        self.compared[f"{FULL}...{NEW}"] = {"status": "diverged", "changes": [400]}
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [400]}
        self.compared[f"main...{FULL}"] = diff(*THEN, "-    retry = 1")
        self.compared[f"main...{NEW}"] = diff(*THEN, "-    retry = 1", at=40, context="    retries = 0")
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (rebased or rewritten since its last full review at 1110000: 0 % "
                      "of the PR's lines differ from its diff then)", said)
        self.assertIn(f"range: git range-diff --creation-factor=100 origin/main {OLD} {NEW} (the PR's commits at the "
                      "last review against its commits now", said)
        self.assertNotIn("range: git diff", said)
        self.assertEqual(started["pass"], "recheck")

    def test_pr_watch_s_own_rebase_that_changed_40_percent_gets_a_full_review(self):
        """Its own line still names its range-diff, which pairs each commit with its old self too."""
        self.reviewed(rebase={"from": OLD, "to": NEW, "main": "5" * 40, "base": "main", "oldBase": "6" * 40,
                              "patches": False})
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [5000]}
        self.compared[f"main...{OLD}"] = diff(*THEN)
        self.compared[f"main...{NEW}"] = diff(*THEN[:50], *[f"+    bounded_{n}()" for n in range(30)])
        said, started = self.start()
        self.assertIn(f"Read only what changed: git range-diff --creation-factor=100 {'6' * 40}..{OLD} "
                      f"{'5' * 40}..{NEW} (a bad revision", said)
        self.assertIn("pass: a full review: rebased or rewritten since its last full review at 3b57126: 40 changed "
                      "lines differ", said)
        self.assertEqual(started["pass"], "full")

    def test_a_rewrite_whose_diffs_github_does_not_give_stays_a_recheck_not_measured(self):
        self.reviewed(fullHead=OLD)
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [5000]}
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (rebased or rewritten since its last full review at 3b57126: "
                      "GitHub's compare of its diffs did not answer: not measured)", said)
        self.assertIn(f"range: git range-diff --creation-factor=100 origin/main {OLD} {NEW}", said)
        self.assertEqual(started["pass"], "recheck")
        diffs = [args[1] for args in self.asked if "/compare/main..." in args[1]]
        self.assertEqual(diffs, [f"repos/acme/api/compare/main...{OLD}"], "the second diff is not asked for")


class Differ(unittest.TestCase):

    def test_lines_one_diff_has_and_the_other_has_not_count_both_ways(self):
        then = files(diff("+a", "+b", "-c", "+a"))
        now = files(diff("+a", "+d", "-c", at=9, context="other"))
        self.assertEqual(interdiff.differ(then, now), 3, "a second +a and +b gone, +d new; headers and context not")
        self.assertEqual(interdiff.differ(then, then), 0)

    def test_a_file_on_one_side_counts_all_its_changed_lines(self):
        then = files(diff("+a", "-b"))
        now = files(diff("+a", "-b"), diff("+x", "+y", "+z", name="src/new.py"))
        self.assertEqual(interdiff.differ(then, now), 3)
        self.assertEqual(interdiff.differ(now, then), 3)

    def test_a_file_renamed_with_the_same_lines_counts_none(self):
        then = files(diff("+a", "-b"), diff(*THEN, name="src/old_name.py"))
        now = files(diff("+a", "-b"), diff(*THEN, name="src/new_name.py"))
        self.assertEqual(interdiff.differ(then, now), 0)
        now = files(diff("+a", "-b"), diff(*THEN[:58], name="src/new_name.py"))
        self.assertEqual(interdiff.differ(then, now), 2, "renamed and two lines gone")

    def test_a_file_github_gives_no_patch_for_counts_the_difference_of_its_changes(self):
        """Its lines cannot be compared: a rebase that leaves its 3000 changed lines as they were counts none."""
        big = {"name": "data.json", "patch": None, "changes": 3000}
        self.assertEqual(interdiff.differ({"data.json": big}, {"data.json": dict(big)}), 0)
        self.assertEqual(interdiff.differ({"data.json": big}, {"data.json": dict(big, changes=3200)}), 200)
        self.assertEqual(interdiff.differ({}, {"data.json": big}), 3000, "new since")


class Paired(unittest.TestCase):

    def test_the_range_line_pairs_a_commit_whose_patch_changed_past_git_s_default(self):
        """Real git: one commit rewritten so its patch changed a lot (as trading PR 198's): git range-diff with no
        --creation-factor pairs nothing ("<" and ">"), the range line self-start prints pairs it ("!")."""
        with tempfile.TemporaryDirectory() as where:
            def git(*args):
                done = subprocess.run(["git", "-C", where, "-c", "color.ui=false", *args], capture_output=True,
                                      text=True, env=dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t",
                                                          GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t",
                                                          GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1"))
                self.assertEqual(done.returncode, 0, done.stderr)
                return done.stdout.strip()

            def commit(lines, message):
                with open(os.path.join(where, "Svc.java"), "w") as out:
                    out.write("".join(f"{line}\n" for line in lines))
                git("add", "-A")
                git("commit", "-q", "-m", message)
                return git("rev-parse", "HEAD")

            git("init", "-q", "-b", "main")
            body = [f"    int f{n};" for n in range(60)]
            base = commit(["class Svc {", *body, "}"], "base")
            git("update-ref", "refs/remotes/origin/main", base)
            git("checkout", "-q", "-b", "feature")
            old = commit(["class Svc {", *body[:30], *[f"    int g{n};" for n in range(12)], *body[30:], "}"],
                         "Add the retry")
            git("checkout", "-q", "-b", "rewritten", base)
            new = commit(["class Svc {", *body[:30], *[f"    int g{n};" for n in range(3)], *body[50:], "}"],
                         "Add the retry")
            pr = dict(recheck_tests.PR, headRefOid=new)
            with ghfake.gh("gh", side_effect=RuntimeError("HTTP 404")):
                kind, lines = selfrecheck.decide(API, pr, {"head": old})
            self.assertEqual(kind, "recheck")
            command = next(line for line in lines if line.startswith("range: ")).split(" (", 1)[0].split()[1:]
            self.assertEqual(command, ["git", "range-diff", "--creation-factor=100", "origin/main", old, new])
            unpaired = git(*[word for word in command[1:] if not word.startswith("--creation-factor")])
            self.assertRegex(unpaired, r"(?m)^1:\s+\w+ < -:", "the case this test is for: git's default pairs nothing")
            paired = git(*command[1:])
            self.assertRegex(paired, r"^1:\s+\w+ ! 1:\s+\w+ Add the retry")
            self.assertIsNone(re.search(r"(?m)^-:", paired), "no commit left without its old self")
            self.assertIn("+-    int f30;", paired, "the patch diff between them")


if __name__ == "__main__":
    unittest.main()
