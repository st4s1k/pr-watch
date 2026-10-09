"""The docs check of the shipping (runner/ts/docs.ts, run by node from run-queue.sh's ship) on real git: a build that
grows README.md past test_docs's limit is caught before the push, gets one fix session in ../pr-watch-fix and ships;
still too long, it is parked; a build that changes no doc runs no test_docs; a page an earlier session left in the fix
folder is gone before test_docs reads it. PR Watch's tests/run.sh is a fake here: it says where and what it ran, and
fails while README.md has more than 3 lines or docs/stray.md is there. The part itself, on a made-up world:
runner/ts/tests/docs.test.mjs. Everything in a temp HOME (test_shipping.ShipHome).

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import os
import unittest

from test_shipping import SAID, ShipHome
from test_toolsrunner import after_charter, git, write

RUN = """#!/bin/bash
echo "$PWD $*" >> "$DOCS_RAN"
lines=$(wc -l < README.md)
if [ -e docs/stray.md ]; then echo "FAIL test_docs.Docs.test_every_picture_in_docs_is_shown: docs/stray.md"; exit 1; fi
if [ "$lines" -le 3 ]; then echo "ALL CHECKS PASSED"; exit 0; fi
echo "FAIL test_docs.Docs.test_the_readme_is_short_and_the_details_are_in_docs: README.md has $lines lines"
exit 1
"""
LONG = "".join(f"Line {n}.\n" for n in range(10))


class ShipDocs(ShipHome):
    def setUp(self):
        super().setUp()
        git(self.dev, "checkout", "-q", "--detach", self.base)       # main gets a README and the fake tests/run.sh
        write(os.path.join(self.dev, "README.md"), "# PR Watch\n")
        write(os.path.join(self.dev, "tests", "run.sh"), RUN, 0o755)
        git(self.dev, "add", "-A")
        git(self.dev, "commit", "-q", "-m", "A README and the tests.")
        git(self.dev, "push", "-q", "origin", "HEAD:main")
        self.base = self.main()
        self.env.update(DOCS_RAN=os.path.join(self.home, "docs-ran"))

    def ran(self):
        """Each tests/run.sh call: its folder, then its arguments."""
        try:
            with open(self.env["DOCS_RAN"]) as f:
                return f.read().splitlines()
        except OSError:
            return []

    def test_a_readme_past_the_limit_is_caught_before_the_push_and_fixed_once(self):
        sha = self.commit({"README.md": LONG})
        self.plan("fixdocs")
        self.assertIn("rc=0", self.queue("ship", sha))
        fixed = self.main()
        self.assertNotEqual(fixed, sha)
        self.assertEqual(git(self.repo, "show", f"{fixed}:README.md"), "# PR Watch, short")
        self.assertEqual(self.ran(), [f"{self.fix} test_docs"] * 2)
        log = self.log()
        self.assertRegex(log, SAID + rf"  {sha[:7]} fails test_docs\n")
        self.assertRegex(log, SAID + rf"  {fixed[:7]} passes test_docs\n")
        with open(os.path.join(self.t, "sessions", f"docs-{sha[:7]}.log")) as f:
            self.assertIn("FAIL test_docs.Docs.test_the_readme_is_short", f.read())
        [call] = self.sessions()
        self.assertTrue(after_charter(call["argv"][1]).startswith(f"PR Watch's test_docs fails on commit {sha}"))
        self.assertEqual(self.released(), ["v1.3.0"])

    def test_still_too_long_after_the_fix_session_is_parked_and_not_pushed(self):
        sha = self.commit({"README.md": LONG})
        self.plan("noop")
        self.assertIn("rc=2", self.queue("ship", sha))
        waiting = git(self.repo, "show", "origin/main:WORK.md").split("## Waiting for the maintainer")[1]
        self.assertIn("test_docs still fails after a fix session (log ", waiting)
        self.assertEqual(git(self.repo, "rev-parse", "refs/parked/first-item"), sha)
        self.assertEqual(self.released(), [])

    def test_a_page_an_earlier_session_left_in_the_fix_folder_is_gone_before_test_docs(self):
        git(self.repo, "worktree", "add", "-q", "--detach", self.fix, "origin/main")
        write(os.path.join(self.fix, "docs", "stray.md"), "Left behind.\n")
        sha = self.commit({"README.md": "# PR Watch\nOne more line.\n"})
        self.assertIn("rc=0", self.queue("ship", sha))
        self.assertFalse(os.path.exists(os.path.join(self.fix, "docs", "stray.md")))
        self.assertRegex(self.log(), SAID + rf"  {sha[:7]} passes test_docs\n")
        self.assertEqual(self.main(), sha)

    def test_a_build_that_changes_no_doc_runs_no_test_docs(self):
        sha = self.commit({"tool.py": "print(1)\n"})
        self.assertIn("rc=0", self.queue("ship", sha))
        self.assertEqual(self.main(), sha)
        self.assertEqual(self.ran(), [])
        self.assertNotIn("test_docs", self.log())


if __name__ == "__main__":
    unittest.main()
