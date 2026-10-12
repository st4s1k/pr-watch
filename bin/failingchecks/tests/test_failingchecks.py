"""The failingchecks feature alone: the fold each failing check gets on GitHub (its line the summary, a <br> right
after it, none at its end), the section in a triage note, the pass's file read, and the record (what is due, what
shows). Seconds: no install, no dashboard, no session."""
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from failingchecks import api as failingchecks  # noqa: E402
from failingchecks import words  # noqa: E402

READING = "- What failed: 1 of 4629 tests.\n- Suggestion: nothing to change in this PR. Re-run the failed job."
NOTE = "**Triage — head `affbba7`.** Nothing outstanding.\n\n- f1: fixed in affbba7.\n"


class Words(unittest.TestCase):

    def test_each_check_is_one_fold_its_line_the_summary_with_a_space_after_it_and_none_at_its_end(self):
        self.assertEqual(words.fold("test", "infra, not this PR; a re-run should clear it.", READING),
                         "<details><summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — infra, not this PR; a re-run "
                         f"should clear it.</summary>\n<br>\n\n{READING}\n\n</details>")

    def test_a_name_and_a_verdict_are_escaped_and_the_verdict_is_one_line(self):
        line = words.summary("trivy <scan>", "main's dependencies,\n not this PR.")
        self.assertEqual(line, "&nbsp;❌&nbsp;&nbsp;<b>trivy &lt;scan&gt;</b> (required) — main's dependencies, not this "
                               "PR.")

    def test_the_section_names_the_head_and_none_is_empty(self):
        block = words.section("affbba7123", ["<details>a</details>", "<details>b</details>"])
        self.assertEqual(block.splitlines()[:2], [words.START, "**Failing checks at `affbba7`**"])
        self.assertIn("<details>a</details>\n\n<details>b</details>", block)
        self.assertTrue(block.endswith(words.END))
        self.assertEqual(words.section("affbba7", []), "")

    def test_the_section_goes_into_a_note_is_replaced_in_place_and_taken_out_the_rest_as_written(self):
        first = words.section("affbba7", ["<details>a</details>"])
        added = words.into(NOTE, first)
        self.assertEqual(added, NOTE.rstrip() + "\n\n" + first + "\n")
        second = words.section("affbba7", ["<details>b</details>"])
        replaced = words.into(added + "\nA line after it.\n", second)
        self.assertNotIn("<details>a</details>", replaced)
        self.assertEqual(replaced, NOTE.rstrip() + "\n\n" + second + "\n\nA line after it.\n")
        self.assertEqual(words.into(added, ""), NOTE.rstrip() + "\n")
        self.assertTrue(words.has_section(added))
        self.assertFalse(words.has_section(NOTE))

    def test_the_comment_of_its_own_is_found_by_its_marker(self):
        body = words.comment("block")
        self.assertTrue(words.is_comment(body))
        self.assertFalse(words.is_comment(NOTE))


class Findings(unittest.TestCase):

    def test_each_check_reads_its_verdict_line_and_the_details_under_it(self):
        text = "## test\nVerdict: flaky, not this PR.\n\n- What failed: x\n\n## `trivy`\nverdict : main's poms.\n- y\n"
        found, problem = failingchecks.parse_findings(text, ["test", "trivy"])
        self.assertIsNone(problem)
        self.assertEqual(found, {"test": {"verdict": "flaky, not this PR.", "details": "- What failed: x",
                                          "failingTest": ""},
                                 "trivy": {"verdict": "main's poms.", "details": "- y", "failingTest": ""}})

    def test_the_failing_test_is_the_one_its_what_failed_bullet_names_first_in_backticks(self):
        """Item: "My PRs' opened card ... lists the open items by owner", part 4: a failing check's row says the
        check's name and the failing test."""
        text = ("## build\nVerdict: the PR: the new test asserts the wrong value.\n"
                "- Why: `limit` is 10.\n- What failed: `OrderServiceTest.cancelsOrder` expected 200, was 500 "
                "(`status`)\n## lint\nVerdict: the PR.\n- What failed: the import order\n")
        found, _ = failingchecks.parse_findings(text, ["build", "lint"])
        self.assertEqual(found["build"]["failingTest"], "OrderServiceTest.cancelsOrder", "the What failed bullet's, first")
        self.assertEqual(found["lint"]["failingTest"], "", "none in backticks: none named")

    def test_a_missing_check_a_missing_verdict_or_nothing_under_it_is_refused_with_why(self):
        self.assertEqual(failingchecks.parse_findings("## test\nVerdict: x\n- y\n", ["test", "lint"])[1],
                         'no "## lint" section')
        self.assertEqual(failingchecks.parse_findings("## test\n- y\n", ["test"])[1],
                         'the section of test has no "Verdict: ..." line first')
        self.assertEqual(failingchecks.parse_findings("## test\nVerdict: x\n", ["test"])[1],
                         "the section of test has nothing under its verdict")

    def test_your_pr_s_red_required_check_names_its_fix_never_only_a_re_run(self):
        """Item: "A red required check on your PR is yours to fix". The maintainer (2026-10-08), on a PR red three
        times while the pass said "Flaky, not this PR: re-run the job": "check the ticket workflow about how we treat
        failing tests that are not ours"."""
        said = lambda verdict: {"test": {"verdict": verdict, "details": "- x"}}   # noqa: E731
        for verdict in ("Flaky, not this PR: re-run the job, no code change needed in this PR.",
                        "Infra: a rerun should clear it.", "Not caused by this PR.", "Retry it.",
                        "Flaky, not this PR: no fix needed, re-run.", "Nothing to fix here; re-run it.",
                        "Unrelated to this PR.", "The fixture failed to start; re-run."):
            self.assertEqual(failingchecks.dodges(said(verdict), ["test"]), "test", verdict)
        for verdict in ("Main's: fix the container wait in its own small PR, then rebase this one on it.",
                        "The PR: the new test asserts the wrong value.",
                        "Flaky (red, then green on abc1234): fix the test's timeout here; PR Watch re-runs it.",
                        "Fix the wait in its own small PR; no change in this PR; re-run after the rebase."):
            self.assertIsNone(failingchecks.dodges(said(verdict), ["test"]), verdict)
        self.assertIsNone(failingchecks.dodges(said("Re-run it."), []), "a check not required: not asked")

    def test_the_file_is_read_from_the_session_s_own_folder(self):
        own = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, own, True)
        self.assertIn("write it first", failingchecks.read_findings(own, ["test"])[1])
        with open(os.path.join(own, failingchecks.FILE_NAME), "w") as out:
            out.write("## test\nVerdict: the PR.\n- Suggestion: x\n")
        self.assertEqual(failingchecks.read_findings(own, ["test"]),
                         ({"test": {"verdict": "the PR.", "details": "- Suggestion: x", "failingTest": ""}}, None))


class Record(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_a_check_is_due_once_per_head(self):
        kept = {"head": "aaaaaaa", "queued": ["test"], "tried": {"test": "2026-10-08T08:00:00Z"}}
        test, lint = {"name": "test", "at": "2026-10-08T08:00:00Z"}, {"name": "lint", "at": "2026-10-08T08:00:00Z"}
        self.assertEqual(failingchecks.due(kept, "aaaaaaa", [test, lint]), ["lint"])
        self.assertEqual(failingchecks.due(kept, "bbbbbbb", [test]), ["test"], "a push: due again")
        self.assertEqual(failingchecks.due({}, "aaaaaaa", [test]), ["test"])

    def test_your_pr_s_check_that_fails_again_on_the_same_head_is_due_again(self):
        """Item: "A red required check on your PR is yours to fix". A third red attempt on the same head, on another
        test, is a new failure: your PR's pass is due again; another's keeps one pass per head."""
        kept = {"head": "aaaaaaa", "queued": ["test"], "tried": {"test": "2026-10-08T08:00:00Z"}}
        third = {"name": "test", "at": "2026-10-08T08:40:00Z"}
        self.assertEqual(failingchecks.due(kept, "aaaaaaa", [third], again=True), ["test"])
        self.assertEqual(failingchecks.due(kept, "aaaaaaa", [third]), [], "another's PR: today's one pass per head")
        self.assertEqual(failingchecks.due(kept, "aaaaaaa", [dict(third, at="2026-10-08T08:00:00Z")], again=True), [],
                         "the same failure: not again")
        self.assertEqual(failingchecks.due({"head": "aaaaaaa", "queued": ["test"]}, "aaaaaaa", [third], again=True),
                         [], "a record from before: no failure known, not again")
        self.assertFalse(failingchecks.anew(third["at"], None))
        twice = [third, {"name": "test", "at": "2026-10-08T08:00:00Z"}]   # one job of two workflows, the later first
        self.assertEqual(failingchecks.due(kept, "aaaaaaa", twice, again=True), ["test"], "once, by the later")
        marked = failingchecks.marked(kept, "aaaaaaa", twice, ["test"])
        self.assertEqual(marked, {"queued": ["test"], "tried": {"test": third["at"]}})
        self.assertEqual(failingchecks.due(dict(kept, **marked), "aaaaaaa", twice, again=True), [], "not again")

    def test_only_checks_failing_now_that_a_pass_read_at_this_head_show(self):
        kept = {"head": "bbbbbbb", "failing": [{"name": "test", "required": True}, {"name": "lint"}],
                "found": {"test": {"verdict": "the PR.", "details": "- x", "head": "bbbbbbb"},
                          "lint": {"verdict": "old", "details": "- y", "head": "aaaaaaa"},
                          "gone": {"verdict": "green now", "details": "- z", "head": "bbbbbbb"}}}
        self.assertEqual(failingchecks.shown(kept), [("test", "the PR.", "- x")])
        self.assertIn("<b>test</b> (required) — the PR.", failingchecks.block(kept))
        self.assertEqual(failingchecks.block(dict(kept, failing=[{"name": "lint"}])), "", "none read at this head")

    def test_a_check_github_does_not_require_never_shows_even_read_at_this_head(self):
        """Item: "A check GitHub does not require gets no failing-check pass …": the section lists only the required
        ones, so an older pass's reading of the size labeler leaves it."""
        kept = {"head": "bbbbbbb",
                "failing": [{"name": "test", "required": True}, {"name": "labeler", "required": False}],
                "found": {"test": {"verdict": "the PR.", "details": "- x", "head": "bbbbbbb"},
                          "labeler": {"verdict": "split the PR.", "details": "- y", "head": "bbbbbbb"}}}
        self.assertEqual(failingchecks.required(kept["failing"]), [{"name": "test", "required": True}])
        self.assertEqual(failingchecks.required(None), [])
        self.assertEqual(failingchecks.shown(kept), [("test", "the PR.", "- x")])
        self.assertNotIn("labeler", failingchecks.block(kept))
        self.assertEqual(failingchecks.block(dict(kept, failing=kept["failing"][1:])), "", "the labeler alone: none")

    def test_a_change_keeps_what_others_wrote_and_closed_prs_are_forgotten(self):
        failingchecks.change(self.state, "api", 12, {"head": "aaaaaaa", "found": {"test": {}}})
        failingchecks.change(self.state, "api", 12, {"failing": []})
        failingchecks.change(self.state, "api", 13, {"head": "ccccccc"})
        failingchecks.change(self.state, "api", failingchecks.LOOK, {"at": "2026-10-07T08:00:00Z"})
        self.assertEqual(failingchecks.of(self.state, "api", 12), {"head": "aaaaaaa", "found": {"test": {}}, "failing": []})
        failingchecks.forget(self.state, "api", [12])
        self.assertEqual(sorted(failingchecks.read(self.state, "api")), ["12", failingchecks.LOOK])


if __name__ == "__main__":
    unittest.main()
