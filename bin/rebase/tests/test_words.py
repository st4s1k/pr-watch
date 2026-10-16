"""The rebase comment's words and the session's line (bin/rebase/words.py) and what git range-diff says
(bin/rebase/rangediff.py), as plain functions: no install or server; git only in a folder of the test's own. Seconds."""
import os
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import reviewbody  # noqa: E402
from rebase import rangediff, words  # noqa: E402

RESULT = {"base": "main", "main": "1a2b3c4d5e", "after": "#72 merged", "newHead": "9f8e7d6c5b", "head": "1234567890",
          "patches": True, "changedFiles": [], "check": "passed"}

# git 2.50's range-diff of a rebase whose patches moved: a context line main changed in app.txt (its hunk header),
# a far hunk of big.txt, a new file, a renamed one changed, and a commit that stayed the same
CHANGED = """1:  8d1c21f ! 1:  f3a932c change
    @@ Commit message
      ## big.txt ##
     @@
      2
    - 3
    + THREE
      4
     -5
     +five
    -@@
    +@@ big.txt: THREE
      47
    @@ new file.txt (new)
      ## old.txt => renamed.txt ##
     @@
    - a
    + A
      b
     +d
    @@ app.txt (mode change 100644 => 100755)
    -@@
    +@@ app.txt: ONE
2:  acc84de = 2:  a337497 rename
"""


class Comment(unittest.TestCase):
    """The comment says only what the PR's readers need: the maintainer, "just a message about the rebase and if
    anything else important as well, but not the apps status and stuff"."""

    def test_unchanged_patches_and_a_check_that_passed(self):
        self.assertEqual(words.body(RESULT, "mvn -q verify"),
                         "Rebased on main 1a2b3c4 after #72 merged: new head 9f8e7d6 (was 1234567).\n"
                         "The changes are the same; only the base moved.\n"
                         "`mvn -q verify` passed after the rebase.")

    def test_a_pr_built_on_another_says_that_one_was_rebased_and_what_it_is_on_now(self):
        """Item: "When a lower PR of yours merges, PR Watch moves the PR above it onto main and its note says
        "merged"": ticket-workflow's push note."""
        moved = dict(RESULT, base="feature/x", after=None, check=None,
                     parent={"kind": "moved", "number": 73, "base": "main", "on": "20b8045aaa"})
        self.assertEqual(words.body(moved, ""),
                         "Rebased on #73 `1a2b3c4`, which is now on main `20b8045`.\nThis PR's diff is unchanged.")
        self.assertEqual(words.body(dict(moved, parent=dict(moved["parent"], on=None)), "").splitlines()[0],
                         "Rebased on #73 `1a2b3c4`, which is now on main.", "its sha not on record: only the branch")

    def test_a_pr_built_on_one_pr_watchs_fix_session_pushed_says_its_new_head(self):
        """Item: "A stack follows a push by PR Watch's own fix session": that PR was not rebased, only pushed."""
        fixed = dict(RESULT, base="feature/x", after=None, check=None,
                     parent={"kind": "fixed", "number": 107, "base": None, "on": None})
        self.assertEqual(words.body(fixed, ""), "Rebased on #107's new head `1a2b3c4`.\nThis PR's diff is unchanged.")
        self.assertTrue(reviewbody.is_own(words.body(fixed, "")))

    def test_a_conflict_names_the_base_or_the_new_head_of_the_pr_it_is_built_on(self):
        files = ["A.java", "ATest.java"]
        self.assertEqual(words.conflict_text("main", "1d428fcaaa", files), "conflicts with main in A.java, ATest.java")
        for kind in ("moved", "fixed"):
            self.assertEqual(words.conflict_text("feature/x", "1d428fcaaa", files, {"kind": kind, "number": 107}),
                             "conflicts with #107's new head 1d428fc: A.java, ATest.java")

    def test_a_pr_whose_base_pr_merged_says_merged_not_rebased(self):
        merged = dict(RESULT, main="20b8045aaa", after=None, parent={"kind": "merged", "number": 152})
        self.assertEqual(words.body(merged, "mvn -q verify"),
                         "#152 merged; rebased on main `20b8045`.\nThis PR's diff is unchanged.\n"
                         "`mvn -q verify` passed after the rebase.")
        self.assertEqual(words.body(dict(merged, patches=False, changedFiles=["a.py"], check=None), ""),
                         "#152 merged; rebased on main `20b8045`.\n"
                         "The rebase changed the patches in `a.py`: worth a second look.")
        self.assertNotIn("#152 was rebased", words.body(merged, ""))

    def test_no_footer_no_settings_and_no_tool_names(self):
        for result in (RESULT, dict(RESULT, patches=False, changedFiles=["a.py"], check=None, after=None),
                       dict(RESULT, patches=None, check=None)):
            with self.subTest(patches=result["patches"]):
                text = words.body(result, "")
                for said in ("pr-watch", "Auto-rebase", "check command", "range-diff", "_"):
                    self.assertNotIn(said, text)
                self.assertNotIn("\n\n", text, "no line set apart for a footer")
                self.assertTrue(text.startswith("Rebased on main 1a2b3c4"))
        self.assertEqual(words.body(dict(RESULT, check=None), "").count("\n"), 1, "no check ran: no line")

    def test_each_comment_reads_as_pr_watchs_own_and_answers_no_teammate(self):
        """Item: "A teammate's comment in your PR's conversation … shows under From reviewers": a comment of yours
        after it answers it, but not this one (core/reviewbody.py is_own(), bin/teamcomments/conversation.py)."""
        moved = dict(RESULT, after=None, parent={"kind": "moved", "number": 73, "base": "main", "on": "20b8045aaa"})
        merged = dict(RESULT, after=None, parent={"kind": "merged", "number": 152})
        for result in (RESULT, dict(RESULT, after=None), moved, dict(moved, parent=dict(moved["parent"], on=None)),
                       merged):
            with self.subTest(body=words.body(result, "")):
                self.assertTrue(reviewbody.is_own(words.body(result, "mvn -q verify")))
        self.assertFalse(reviewbody.is_own("Rebased on main as you asked: the save is in the transaction now."))

    def test_changed_patches_name_their_files(self):
        self.assertEqual(words.changes(dict(RESULT, patches=False, changedFiles=["src/a.py", "b.py"])),
                         "The rebase changed the patches in `src/a.py`, `b.py`: worth a second look.")
        many = [f"f{n}.py" for n in range(8)]
        self.assertEqual(words.changes(dict(RESULT, patches=False, changedFiles=many)),
                         "The rebase changed the patches in `f0.py`, `f1.py`, `f2.py`, `f3.py`, `f4.py` and 3 more: "
                         "worth a second look.")
        self.assertEqual(words.changes(dict(RESULT, patches=False, changedFiles=[])),
                         "The rebase changed the patches: worth a second look.")
        self.assertEqual(words.changes(dict(RESULT, patches=None)),
                         "The changes could not be compared with the ones before the rebase: worth a second look.")

    def test_a_check_with_backticks_stays_one_code_span(self):
        self.assertEqual(words.code("echo `date`"), "`` echo `date` ``")
        self.assertEqual(words.code("make test"), "`make test`")


class SessionLine(unittest.TestCase):
    """The one line for the PR's ticket's session (bin/rebasetell.py tells it), for each result results.py keeps."""

    def pushed(self, **more):
        return dict({"state": "rebased", "main": "c" * 40, "head": "1" * 40, "newHead": "2" * 40, "base": "main",
                     "patches": True, "changedFiles": [], "check": None, "parent": None, "review": "carried",
                     "local": None}, **more)

    def skipped(self, why, text):
        return {"state": "skipped", "why": why, "text": f"not rebased: {text}", "main": "c" * 40, "head": "1" * 40,
                "base": "main", "parent": None}

    def test_a_push_says_the_base_the_new_head_and_the_patches(self):
        self.assertEqual(words.session_line(self.pushed(), True),
                         "rebased onto main ccccccc, new head 2222222, patches unchanged")
        self.assertEqual(words.session_line(self.pushed(patches=False, changedFiles=["src/X.java", "src/Y.java"],
                                                        review="rebased", local="moved"), True),
                         "rebased onto main ccccccc, new head 2222222, patches changed in src/X.java, src/Y.java: "
                         "the review reads them, your local branch moved to it")
        self.assertEqual(words.session_line(self.pushed(patches=None, review=None), True),
                         "rebased onto main ccccccc, new head 2222222, patches not compared")
        self.assertEqual(words.card_text(self.pushed(local="moved")),
                         "rebased on main ccccccc, patches unchanged, no check, your local branch moved to it",
                         "the card's line keeps its words")

    def test_a_retarget_after_the_pr_below_merged_says_merged(self):
        merged = {"kind": "merged", "number": 196}
        self.assertEqual(words.session_line(self.pushed(parent=merged), True),
                         "#196 merged: base set to main, rebased onto ccccccc, new head 2222222, patches unchanged")
        self.assertEqual(words.session_line({"state": "current", "main": "c" * 40, "head": "1" * 40, "base": "main",
                                             "parent": merged}, True), "#196 merged: base set to main, on it already")
        self.assertIsNone(words.session_line({"state": "current", "main": "c" * 40, "head": "1" * 40}, True),
                          "on main already, nothing moved: nothing to say")

    def test_a_pr_built_on_another_says_the_one_it_moved_onto(self):
        moved = {"kind": "moved", "number": 196, "base": "main", "on": "d" * 40}
        self.assertEqual(words.session_line(self.pushed(base="feature/a", main="e" * 40, parent=moved), True),
                         "rebased onto #196 eeeeeee, which is now on main ddddddd, new head 2222222, "
                         "patches unchanged")

    def test_a_pr_built_on_one_a_fix_session_pushed_says_its_new_head(self):
        fixed = {"kind": "fixed", "number": 107, "base": None, "on": None}
        self.assertEqual(words.session_line(self.pushed(base="feature/a", main="e" * 40, parent=fixed), True),
                         "rebased onto #107's new head eeeeeee, new head 2222222, patches unchanged")

    def test_a_skip_says_why_and_whose_it_is(self):
        self.assertEqual(words.session_line(self.skipped("conflicts", "conflicts with main in src/X.java"), True),
                         "not rebased: conflicts with main in src/X.java, yours to do")
        for why, text in (("check", "the check failed (make test)"),
                          ("foreign", "the branch has commits by sam"),
                          ("unpushed", "your local branch feature/retry has commits not on GitHub"),
                          ("dirty", "your checkout of feature/retry has uncommitted changes")):
            self.assertEqual(words.session_line(self.skipped(why, text), True), f"not rebased: {text}, yours to do")

    def test_a_push_made_meanwhile_is_tried_again_only_with_auto_rebase_on(self):
        lease = self.skipped("lease", "pushed meanwhile: the branch moved on GitHub, nothing was overwritten")
        self.assertEqual(words.session_line(lease, True), "not rebased: pushed meanwhile: the branch moved on "
                                                          "GitHub, nothing was overwritten, pr-watch tries again at "
                                                          "its next check")
        self.assertEqual(words.session_line(lease, False), "not rebased: pushed meanwhile: the branch moved on "
                                                           "GitHub, nothing was overwritten, yours to do",
                         "Auto-rebase off (a Rebase now press): nothing tries again")


class RangeDiff(unittest.TestCase):
    """Whether the patches stayed the same, and in which of the PR's files they changed."""
    touched = {"big.txt", "old.txt", "renamed.txt", "new file.txt", "app.txt"}

    def test_changed_patches_name_each_file_once_in_order(self):
        self.assertEqual(rangediff.read(CHANGED, self.touched), (False, ["big.txt", "renamed.txt", "app.txt"]))
        self.assertEqual(rangediff.read(CHANGED, set()), (False, []), "the PR's files not known: none named")

    def test_same_patches_or_nothing_to_compare(self):
        same = "1:  aaaaaaa = 1:  bbbbbbb one\n2:  ccccccc = 2:  ddddddd two\n"
        self.assertEqual(rangediff.read(same, set()), (True, []))
        self.assertEqual(rangediff.read(" 9:  aaaaaaa = 9:  bbbbbbb nine\n", set()), (True, []), "rows of 10+ commits")
        self.assertEqual(rangediff.read("", set()), (None, []))
        self.assertEqual(rangediff.read("-:  ------- > 1:  bbbbbbb new commit\n", set()), (False, []), "a commit added")

    def test_a_changed_commit_message_names_no_file(self):
        message = ("1:  21f3622 ! 1:  175f9fa one\n    @@ Metadata\n     Author: t <t@t>\n      ## Commit message ##\n"
                   "    -    one\n    +    two\n      ## b (new) ##\n     @@\n")
        self.assertEqual(rangediff.read(message, {"b"}), (False, []))

    def test_lines_of_code_that_look_like_a_section_a_hunk_or_a_commit_are_code(self):
        """A shell comment "## build ##", a hunk named after a line of code, a line "1:  abc = def" in a file."""
        out = ("1:  aaaaaaa ! 1:  bbbbbbb one\n      ## build.sh ##\n     @@\n      ## build ##\n    -echo a\n"
               "    @@ build\n     @@\n      ## rows.txt ##\n     1:  abc = def\n    +x\n"
               "    @@ rows.txt: 1:  abc = def\n    -y\n")
        self.assertEqual(rangediff.read(out, {"build.sh", "rows.txt"}), (False, ["build.sh", "rows.txt"]))

    def test_a_hunk_named_after_a_line_of_code_names_its_file(self):
        """Real git: a long change to Svc.java whose context main changed; range-diff's hunk reads
        "@@ Svc.java: public class Svc {", and the comment names Svc.java alone."""
        with tempfile.TemporaryDirectory() as where:
            def git(folder, *args):
                done = subprocess.run(["git", "-C", folder, *args], capture_output=True, text=True,
                                      env=dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t",
                                               GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t",
                                               GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_NOSYSTEM="1"))
                return done.returncode, done.stdout.strip(), done.stderr.strip()

            def commit(lines, message):
                with open(os.path.join(where, "Svc.java"), "w") as out:
                    out.write("".join(f"{line}\n" for line in lines))
                git(where, "add", "-A")
                git(where, "commit", "-q", "-m", message)
                return git(where, "rev-parse", "HEAD")[1]
            git(where, "init", "-q", "-b", "main")
            body = [f"    int f{n};" for n in range(40)]
            base = commit(["public class Svc {", *body, "}"], "base")
            git(where, "checkout", "-q", "-b", "feature")
            old = commit(["public class Svc {", *body[:10], *[f"    int g{n};" for n in range(30)], *body[10:], "}"],
                         "add g")
            git(where, "checkout", "-q", "main")
            main = commit(["public class Svc {", *body[:12], "    int changed;", *body[13:], "}"], "main moves")
            git(where, "checkout", "-q", "feature")
            self.assertEqual(git(where, "rebase", "-q", "main")[0], 0)
            new = git(where, "rev-parse", "HEAD")[1]
            out = git(where, "range-diff", "--no-color", "--creation-factor=100", f"{base}..{old}", f"{main}..{new}")[1]
            self.assertIn("@@ Svc.java: public class Svc {", out, "the case this test is for")
            self.assertEqual(rangediff.compare(git, where, base, old, main, new), (False, ["Svc.java"]))
            self.assertEqual(rangediff.compare(git, where, base, old, base, old), (True, []))


if __name__ == "__main__":
    unittest.main()
