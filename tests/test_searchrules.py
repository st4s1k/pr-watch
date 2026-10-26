"""Errors 02322f97c03b (2026-10-16): "the Grep tool was missing (No such tool available: Grep), while the prompt says
to search with the Grep tool and not a Bash grep. A Bash grep was then refused in don't-ask mode". Claude Code 2.1.301
(its native build) has no Grep or Glob tool: a session searches with Bash grep or rg and finds files with find. Every
session PR Watch starts with a fixed list may run them (bin/guard/searchreads.py), never with an option that runs a
command or writes a file; the prompts say so, and Activity tells them as it told the tools. No sandbox: the rules as
each launch writes them in its --settings file, matched as the other list tests match a rule (fnmatch)."""
import os
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
import checkpass  # noqa: E402
import fixtools  # noqa: E402
import launches  # noqa: E402
import permrules  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import shortpass  # noqa: E402
from core import launchsettings  # noqa: E402
from rebase import conflictpass  # noqa: E402
from reviews import actions  # noqa: E402

APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
SESSION = "b1b2b3b4-0000-4000-8000-000000000215"
RUN = ('grep -rn "lockTimeout" src', "rg -n foo", 'find . -name "*.java"', "grep -n -i retry Retry.java",
       "rg -n -g '*.java' lockTimeout src", "find src -type f -iname '*Test.java'")
REFUSED = ("find . -delete", "find . -exec rm {} ;", "grep --pre=sh x .", "rg --pre sh x", "grep --filter='sh' x .",
           "find . -execdir rm {} +", "find . -okdir rm {} ;", "find . -fprint /Users/me/.zshrc", "find . -fls x",
           "find . '-delete'", "grep --view=vim x .", "grep -Q x", "grep --config=.ugrep x .", "grep ---x x .",
           "grep --save-config x", "find . -rm")


class EverySession(unittest.TestCase):
    """Each kind's rules as its launch writes them in its --settings file (permrules.launched())."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(__import__("shutil").rmtree, self.state, True)
        home = mock.patch.dict(os.environ, {"HOME": self.state})     # a launch makes its project folder under ~/.claude
        home.start()
        self.addCleanup(home.stop)
        self.tickets = os.path.join(self.state, "tickets")
        os.makedirs(self.tickets)

    def written(self, allowed, flags):
        """The rules a launch with the list `allowed` and the flags after it writes in its --settings file."""
        return permrules.launched(launchsettings.args(self.state, "{}", ["--allowedTools", *allowed, *flags]))

    def full_review(self):
        config = {"state_dir": self.state, "tickets_dir": self.tickets, "auto_review": {}}
        args = launches.new_session(config, API, {"pr": 215}, self.state,
                                    datetime(2026, 10, 16, 8, 0, tzinfo=timezone.utc), SESSION, APP)
        return args, permrules.launched(args)

    def kinds(self):
        """{kind: its rules}: the full review as it starts, the others from their own launch flags."""
        spelled, own = background.spelled, os.path.join(self.state, "own")
        config = {"state_dir": self.state}
        return {
            "full review": self.full_review()[1],
            "private review": self.written(selftools.allowed_tools(config, "api", spelled, APP, 215),
                                           selftools.launch_flags(config, "api", spelled)),
            "failing-check pass": self.written(checkpass.allowed_tools(own, spelled, APP),
                                               shortpass.launch_flags(checkpass, spelled)),
            "conflict pass": self.written(conflictpass.ConflictPass.allowed_tools(own, spelled, APP),
                                          shortpass.launch_flags(conflictpass.ConflictPass, spelled)),
            "own fixer": permrules.launched(launchsettings.args(self.state, "{}", fixtools.launch_flags(
                APP, spelled, [own], ["./mvnw"]))),
        }

    def test_each_may_grep_rg_and_find_and_keeps_the_tools(self):
        for kind, rules in self.kinds().items():
            for command in RUN:
                with self.subTest(kind=kind, command=command):
                    self.assertTrue(permrules.runs(command, rules["allow"], rules["deny"]))
            with self.subTest(kind=kind):
                self.assertTrue({"Grep", "Glob"} <= set(rules["allow"]), "for a build that still has them")

    def test_none_may_run_a_command_or_write_through_them(self):
        for kind, rules in self.kinds().items():
            for command in REFUSED:
                with self.subTest(kind=kind, command=command):
                    self.assertTrue(permrules.matches(command, rules["allow"]), "an allowed start")
                    self.assertFalse(permrules.runs(command, rules["allow"], rules["deny"]))

    def test_a_full_review_has_its_record_folder_as_one_of_its_folders(self):
        """Outside its folders don't-ask mode refuses even a read-only Bash command (DECISIONS "A background
        session's allowed list stays tight"): the start's grep of the review records runs there."""
        args, _ = self.full_review()
        folders = [args[at + 1] for at, arg in enumerate(args) if arg == "--add-dir"]
        self.assertIn(self.tickets, folders)
        gone = {"state_dir": os.path.join(self.state, "none"), "tickets_dir": os.path.join(self.state, "none")}
        self.assertNotIn("--add-dir", reviewtools.launch_flags(gone), "a folder not there is not given (no skills folder either)")


class Prompts(unittest.TestCase):

    def test_the_prompts_and_skills_name_grep_and_find(self):
        said = {"private review": " ".join(selfreview.PROMPT.split()),
                "failing-check pass": " ".join(checkpass.PROMPT.split()),
                "conflict pass": " ".join(conflictpass.PROMPT.split())}
        for kind, text in said.items():
            with self.subTest(kind=kind):
                self.assertIn("search with grep or rg in Bash (or the Grep tool where there is one)", text)
                self.assertIn("find files with find (or Glob)", text)
                self.assertNotIn("a Bash grep", text)
        with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md")) as source:
            skill = " ".join(source.read().split())
        self.assertIn("Search with `grep` or `rg` in Bash (or the Grep tool where there is one); look for files and "
                      "folders with `find` (or the Glob tool", skill)
        self.assertNotIn("Search with the Grep tool;", skill)


class Activity(unittest.TestCase):
    """A Bash grep or find in Activity reads as the Grep and Glob tools did."""
    ROOTS = ["/work/api"]

    def said(self, command, description="Search the code — to see where the lock timeout is used"):
        return actions.action("Bash", {"command": command, "description": description}, self.ROOTS)[:2]

    def test_a_bash_search_reads_as_the_tool_it_stands_for(self):
        for command, row in (('grep -rn "lockTimeout" src', 'searched the code for "lockTimeout" in src'),
                             ("rg -n foo", 'searched the code for "foo"'),
                             ("rg -n -g '*.java' -e lockTimeout .", 'searched the code for "lockTimeout"'),
                             ("grep -n -A 3 retry /work/api/src/Retry.java",
                              'searched the code for "retry" in src/Retry.java'),
                             ('find . -name "*.java"', 'looked for files named "*.java"'),
                             ("find src -type d", "looked for files in src")):
            with self.subTest(command=command):
                self.assertEqual(self.said(command), ("search", row))
        self.assertEqual(actions.action("Grep", {"pattern": "x", "path": "/work/api/src"}, self.ROOTS)[:2],
                         ("search", 'searched the code for "x" in src'), "the tool as before")

    def test_a_search_of_the_macs_other_folders_is_review_notes(self):
        for command in ("grep -rn 'PR 7' /Users/me/tickets --include=WORK.md", "find ~/tickets -name WORK.md",
                        "grep -n x ../other"):
            with self.subTest(command=command):
                self.assertEqual(self.said(command), (actions.BOOK, "review notes"))


if __name__ == "__main__":
    unittest.main()
