"""After the first private review, a pass on your own PR is a recheck, as on others' PRs (bin/selfrecheck.py): its
prompt names the head it rechecks since and the recheck rule, self-start prints the range to read, the record keeps the
last full review's head and says it was a recheck; Review now and a PR that changed a lot get a full review again. The
maintainer: "for my prs after I fix something it always finds something else to fix". No sandbox: plain functions, a
temporary folder, gh answered here (nothing reaches GitHub)."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402
import selfcarry  # noqa: E402
from myprs import api as myprs  # noqa: E402
import selfrecheck  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
import threadcarry  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
FULL, OLD, NEW = "1110000" + "1" * 33, "3b57126" + "3" * 33, "4440000" + "4" * 33
PR = {"number": 5, "title": "Retry the upload", "body": "Bounds the retry.", "state": "OPEN", "author": {"login": "me"},
      "headRefOid": NEW, "headRefName": "feature/retry", "baseRefName": "main", "additions": 90, "deletions": 10,
      "changedFiles": 3, "url": "https://github.com/acme/api/pull/5"}
EARLIER = [{"id": "f1", "file": "src/retry.py", "line": 4, "problem": "The retry never stops.", "mark": ""},
           {"id": "f2", "file": "src/db.py", "line": 9, "problem": "The connection leaks.", "mark": "done"}]


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "repos": [API]}
        os.makedirs(selfreview.folder(self.config, "api"))
        self.compared = {}                                # "<base>...<head>": GitHub's compare answer
        self.asked = []

    def reviewed(self, **record):
        prwatch.write_json(selfreview.record_path(self.config, "api", 5),
                           dict({"repo": "api", "pr": 5, "head": OLD, "findings": EARLIER}, **record))

    def gh(self, host, *args, **kwargs):
        self.asked.append(args)
        if args[:2] == ("pr", "view"):
            return dict(PR)
        pair = args[1].rsplit("/compare/", 1)[1]
        if pair not in self.compared:
            raise RuntimeError("HTTP 404: no compare")
        return dict(self.compared[pair])

    def start(self, recheck=True):
        """self-start's printout and the start file it wrote."""
        out = io.StringIO()
        with mock.patch.object(prwatch, "gh", side_effect=self.gh), redirect_stdout(out):
            code = selfstart.start_info(self.config, API, 5, recheck=recheck)
        self.assertEqual(code, 0, out.getvalue())
        with open(selfreview.start_path(self.config, "api", 5)) as source:
            return out.getvalue(), json.load(source)

    def end_pass(self, start, draft):
        """self-end of a pass that wrote this start file and findings file: its message and the record."""
        prwatch.write_json(selfreview.start_path(self.config, "api", 5), start)
        prwatch.write_json(selfreview.draft_path(self.config, "api", 5), draft)
        with mock.patch.object(threadcarry, "reviewed"):      # the record alone: nothing goes to your session here
            code, said = selfreview.end(self.config, API, 5)
        self.assertEqual(code, 0, said)
        return said, selfreview.read(self.config, "api", 5)


class Prompt(Base):

    def test_a_second_pass_is_asked_for_a_recheck_since_the_head_reviewed(self):
        self.reviewed()
        said = selfreview.prompt(self.config, API, 5, "s1", "pr-watch-api-5", 30, 30, "/h", "recheck")
        self.assertTrue(said.startswith("Recheck your own PR 5 of acme/api (https://github.com/acme/api/pull/5) with "
                                        "the pr-review skill in private mode: one pass over what changed since its "
                                        "last private review at 3b57126, then stop."), said[:200])
        self.assertIn("Start the pass in one call: /h/watch-prs.py self-start api 5 s1 --recheck (it prints", said)
        for words in ("A recheck, as on others' PRs: the PR was reviewed at 3b57126. Read the range self-start prints "
                      "(git diff 3b57126.., or git range-diff after a rebase) and the code those lines call and that "
                      "calls them, so a fix that breaks its neighbour is found.",
                      "Check each earlier finding at this head: fixed, still there, or no longer true; one marked "
                      "done, not relevant or left as is is settled: never raise it again as a new finding.",
                      "A new finding outside the changed lines only for a real defect (wrong behaviour, data loss, a "
                      "race, security), wherever it is; anything minor only in the changed lines.",
                      "When self-start's pass line says a full review, review the whole PR as a first review instead.",
                      "Style, formatting, naming and wording are never findings"):
            self.assertIn(words, said)

    def test_a_first_pass_and_review_now_read_the_whole_pr(self):
        said = selfreview.prompt(self.config, API, 5, "s1", "pr-watch-api-5", 30, 30, "/h")
        self.assertTrue(said.startswith("Review your own PR 5 of acme/api "))
        self.assertIn("self-start api 5 s1 (it prints", said)
        for words in ("--recheck", "A recheck, as on others' PRs", "outside the changed lines", "3b57126"):
            self.assertNotIn(words, said)

    def test_the_queue_entry_says_which_pass_runs(self):
        reviewed = {"head": OLD}
        self.assertEqual(selfrecheck.kind(None, {}), "full", "the first review of a PR stays a full one")
        self.assertEqual(selfrecheck.kind({"findings": []}, {}), "full", "a record with no head: never reviewed")
        self.assertEqual(selfrecheck.kind(reviewed, {"why": "auto", "private": True}), "recheck")
        self.assertEqual(selfrecheck.kind(reviewed, {"asked": True, "full": True}), "full", "Review now")
        self.assertEqual(selfrecheck.kind(reviewed, {"asked": True, "retried": True, "full": True}), "full",
                         "its one more try")
        self.assertEqual(selfrecheck.kind(reviewed, {"asked": True, "front": True}), "recheck",
                         "Go first only moves it ahead")
        self.assertEqual(selfrecheck.kind(reviewed, {"asked": True, "front": True, "full": True}), "full",
                         "Go first on a Review now keeps it a full review")
        self.assertEqual(selfrecheck.kind(reviewed, {"textOnly": True, "asked": True, "full": True}), "full",
                         "Review now over a short pass on the text in the queue")
        self.assertEqual(selfrecheck.kind(reviewed, {"retried": True}), "recheck")
        self.assertEqual(selfrecheck.kind(reviewed, {"textOnly": True}), "description", "an edit of the text alone")


class SelfStart(Base):

    def test_a_recheck_prints_the_range_since_the_last_review(self):
        self.reviewed(fullHead=OLD)
        self.compared[f"{OLD}...{NEW}"] = {"status": "ahead", "changes": [12, 3]}
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (15 % of the PR's lines changed since its last full review at "
                      "3b57126)", said)
        self.assertIn(f"range: git diff {OLD}..{NEW} (what changed since the last review; git log {OLD}..{NEW} lists "
                      "its commits; a bad revision: git fetch origin first)", said)
        self.assertIn("one marked done, not relevant or left as is is settled: never raise it again as a new finding", said)
        self.assertEqual(started["pass"], "recheck")
        self.assertEqual(len(self.asked), 2, "the PR and one compare: the last review was the full one")

    def test_a_recheck_after_a_rebase_reads_the_commits_old_against_new(self):
        self.reviewed(fullHead=FULL)
        self.compared[f"{FULL}...{NEW}"] = {"status": "diverged", "changes": [400]}
        self.compared[f"{OLD}...{NEW}"] = {"status": "diverged", "changes": [400]}
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (rebased or rewritten since its last full review at 1110000: not "
                      "measured)", said, "main's changes are not the PR's: no full review for a rebase")
        self.assertIn(f"range: git range-diff origin/main {OLD} {NEW} (the PR's commits at the last review against its "
                      "commits now", said)
        self.assertNotIn("range: git diff", said)
        self.assertEqual(started["pass"], "recheck")

    def test_a_pr_that_changed_a_lot_since_its_last_full_review_gets_a_full_one(self):
        self.reviewed(fullHead=FULL)                      # two rechecks since: 25 + 15 of its 100 lines
        self.compared[f"{FULL}...{NEW}"] = {"status": "ahead", "changes": [25, 15]}
        said, started = self.start()
        self.assertIn("pass: a full review: 40 of the PR's 100 lines (40 %) changed since its last full review at "
                      "1110000 (40 % or more): review the whole PR as a first review", said)
        self.assertNotIn("range:", said)
        self.assertIn("one marked not relevant or left as is was left on purpose: never raise it as a new finding", said)
        self.assertEqual(started["pass"], "full")
        self.compared[f"{FULL}...{NEW}"] = {"status": "ahead", "changes": [25, 14]}
        self.compared[f"{OLD}...{NEW}"] = {"status": "ahead", "changes": [14]}
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (39 % of the PR's lines changed since its last full review at "
                      "1110000)", said)
        self.assertIn(f"range: git diff {OLD}..{NEW}", said)
        self.assertEqual(started["pass"], "recheck")

    def test_a_merge_commit_since_the_last_review_gets_a_full_review(self):
        """GitHub's Update branch: a merge can hold any edit and git range-diff skips it, as for others' PRs."""
        self.reviewed(fullHead=OLD)
        self.compared[f"{OLD}...{NEW}"] = {"status": "ahead", "changes": [3],
                                           "parents": [[{"sha": "a"}], [{"sha": "a"}, {"sha": "b"}]]}
        said, started = self.start()
        self.assertIn("pass: a full review: a merge commit since 3b57126 (Update branch, or a merge of main) can hold "
                      "any edit, and git range-diff skips it: review the whole PR as a first review", said)
        self.assertNotIn("range:", said)
        self.assertEqual(started["pass"], "full")
        self.compared[f"{OLD}...{NEW}"]["parents"] = [[{"sha": "a"}], [{"sha": "c"}]]
        said, started = self.start()
        self.assertIn(f"range: git diff {OLD}..{NEW}", said, "plain commits: a recheck")
        self.assertEqual(started["pass"], "recheck")

    def test_a_compare_that_fails_is_still_a_recheck(self):
        self.reviewed()
        said, started = self.start()
        self.assertIn("pass: a recheck since 3b57126 (GitHub's compare did not answer: not measured)", said)
        self.assertIn(f"range: git range-diff origin/main {OLD} {NEW}", said)
        self.assertEqual(started["pass"], "recheck")

    def test_a_pass_with_no_review_before_it_or_review_now_is_a_full_one(self):
        said, started = self.start()
        self.assertIn("pass: a full review: the first private review of this PR", said)
        self.assertEqual(started["pass"], "full")
        self.reviewed()
        said, started = self.start(recheck=False)
        self.assertNotIn("pass:", said)
        self.assertNotIn("range:", said)
        self.assertEqual(started["pass"], "full")
        self.assertEqual([args[:2] for args in self.asked], [("pr", "view"), ("pr", "view")], "nothing to compare")

    def test_review_now_s_full_review_keeps_findings_marked_done_or_not_relevant_settled(self):
        """Item: Review now on every card runs a full review; on yours, "findings already marked Done or Not relevant
        stay settled". A full review the PR's change decided reads them again, as before."""
        self.reviewed()
        said, started = self.start(recheck=False)         # Review now: no --recheck in its prompt
        self.assertEqual(started["pass"], "full")
        self.assertIn("one marked done, not relevant or left as is is settled: never raise it again as a new finding", said)
        self.assertNotIn("left on purpose", said)

    def test_each_earlier_finding_prints_whole_however_long(self):
        """Bug: self-start cut each earlier finding at 160 characters with no mark of the cut, so the session read half
        a finding and thought it whole (trading PR 190's f1 ended at "so a reviewer")."""
        long = ("The retry loop never stops when the upload answers 503,\nso a reviewer who reads only the handler "
                "thinks it bounded; the bound lives in the caller, which the PR removed, and nothing else stops it "
                "now, so one bad upload holds a worker for good.")
        whole = " ".join(long.split())
        self.assertGreater(len(whole), 160)
        code = {"id": "f1", "file": "src/retry.py", "line": 4, "problem": long, "mark": ""}
        text = {"id": "f2", "where": "description", "problem": long, "mark": "not relevant"}
        self.reviewed(findings=[code, text])
        said, _ = self.start()
        self.assertIn(f"  f1 src/retry.py:4 open {whole}\n", said)
        self.assertIn(f"  f2 the PR description not relevant {whole}\n", said)
        kept = myprs.text_lines({"head": OLD, "findings": [code, text]}, PR, selfstart.finding_line)
        self.assertEqual(kept[-1], f"  f1 src/retry.py:4 open {whole}", "a short pass on the text lists them alike")

    def test_after_pr_watchs_rebase_its_own_line_says_what_to_read(self):
        rebase = {"from": OLD, "to": NEW, "main": "5" * 40, "base": "main", "oldBase": "6" * 40}
        self.reviewed(rebase=dict(rebase, patches=False))
        said, started = self.start()
        self.assertIn("after the rebase: pr-watch's Auto-rebase moved the PR", said)
        self.assertIn("pass: a recheck since 3b57126", said)
        self.assertNotIn("range:", said, "the rebase's own range-diff is the range")
        self.assertEqual(started["pass"], "recheck")
        self.reviewed(rebase=dict(rebase, patches=None))
        said, started = self.start()
        self.assertIn("git range-diff could not compare them: a full review", said)
        self.assertIn("pass: a full review: the rebase's patches could not be compared", said)
        self.assertEqual(started["pass"], "full")


class Record(Base):

    def end(self, kind):
        return self.end_pass(dict({"head": NEW, "branch": "feature/retry", "title": PR["title"]},
                                  **({"pass": kind} if kind else {})),
                             {"head": NEW, "summary": "one line", "pass": "full", "findings": [
                                 {"file": "src/retry.py", "line": 4, "problem": "The retry never stops.",
                                  "earlier": "f1"}], "fixed": []})[1]

    def test_a_recheck_keeps_the_last_full_review_and_says_it_was_one(self):
        self.reviewed(fullHead=FULL)
        record = self.end("recheck")
        self.assertEqual((record["fullHead"], record["recheck"], record["previousHead"]), (FULL, True, OLD))
        self.assertNotIn("pass", record)

    def test_a_full_pass_is_the_new_full_review(self):
        self.reviewed(fullHead=FULL, recheck=True)
        record = self.end("full")
        self.assertEqual(record["fullHead"], NEW)
        self.assertNotIn("recheck", record, "the card says since, not recheck since")

    def test_a_record_from_before_was_a_full_review_at_its_head(self):
        self.reviewed()
        self.assertEqual(self.end("recheck")["fullHead"], OLD)

    def test_a_pass_that_names_no_kind_keeps_the_full_review(self):
        """The reading of a push by the review answering your session, a pass on the text: no "pass" in its start file; the findings file cannot
        say one either."""
        self.reviewed(fullHead=FULL, recheck=True)
        record = self.end(None)
        self.assertEqual(record["fullHead"], FULL)
        self.assertNotIn("recheck", record)

    def test_a_rebase_that_changes_no_patch_moves_the_full_review_with_the_record(self):
        self.reviewed(fullHead=OLD)
        record = selfreview.read(self.config, "api", 5)
        selfcarry.move(API, record, NEW, lambda item: item["line"], {"from": OLD})
        self.assertEqual((record["head"], record["fullHead"]), (NEW, NEW))
        self.reviewed(fullHead=FULL)
        record = selfreview.read(self.config, "api", 5)
        selfcarry.move(API, record, NEW, lambda item: item["line"], {"from": OLD})
        self.assertEqual((record["head"], record["fullHead"]), (NEW, FULL), "an older full review stays where it was")


if __name__ == "__main__":
    unittest.main()
