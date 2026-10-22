"""Merge in the watcher's check (bin/minesteps.py, bin/automerge/): a PR of yours into main, approved and green, is
merged by the check with gh pr merge and the method set, once; one into another branch, or waiting for an approval,
is left alone, as is one behind main in a repo without a Stale main check; a merge GitHub refuses is kept with its
answer and tried again at the next check, once. Against the fake gh."""
import json
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(REPO, "bin", "pr-watchd.py")]
HEAD = "1990000000000000000000000000000000000199"
GREEN = [{"name": "build", "status": "completed", "conclusion": "success",
          "html_url": "https://github.com/acme/api/actions/runs/9", "pull_requests": []}]


def approval(oid, body="LGTM"):
    """A teammate's approval of a commit, as gh's latestReviews has it."""
    return {"author": {"login": "lena"}, "state": "APPROVED", "body": body, "commit": {"oid": oid}}


class MergeStep(unittest.TestCase):
    """api #199 is yours, into main, approved, its build green; Merge is on."""

    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        self.mine(reviewDecision="APPROVED", headRefName="feature", baseRefName="main",
                  latestReviews=[approval(HEAD)])
        box.repo("acme/api", lambda d: d.setdefault("runs", {}).update({HEAD: GREEN}))
        box.edit_config(lambda c: c.update(auto_merge={"on": True}))

    def mine(self, **changes):
        self.box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 199).update(changes))

    def cycle(self):
        result = self.box.run(CYCLE)
        self.assertEqual(result.returncode, 0, result.stderr)

    def merges(self):
        return [(m["path"], m["merge"], m["head"]) for m in self.box.mutations() if m.get("method") == "MERGE"]

    def told(self):
        return [n[n.index("-message") + 1] for n in self.box.notifications() if "merged #" in " ".join(n)]

    def tries(self):
        return json.loads(self.box.state_file(os.path.join("automerge", "tries.json")) or "{}")

    def test_an_approved_green_pr_into_main_is_merged_once_with_squash_said_in_activity(self):
        with open(os.path.join(self.box.state, ".dashboard.json"), "w") as run:   # a page that stopped: its file stays
            json.dump({"pid": 1, "url": "http://127.0.0.1:8123/?t=abc", "port": 8123, "token": "abc"}, run)
        self.cycle()
        self.assertEqual(self.merges(), [("pr merge 199", "squash", HEAD)], "squash by default, at the head it read")
        self.assertIn("api PR 199: merged #199 · squash", self.box.state_file("actions.log"))
        self.assertEqual(self.told(), ["api: merged #199 · squash"])
        [note] = [n for n in self.box.notifications() if "merged #" in " ".join(n)]
        self.assertEqual(note[note.index("-open") + 1], "https://github.com/acme/api/pull/199",
                         "a run file of a page that stopped: GitHub")
        self.cycle()
        self.assertEqual(len(self.merges()), 1, "once: merged, it is no longer open")
        self.assertEqual(len(self.told()), 1)
        self.assertEqual(self.box.unhandled(), [])

    def test_the_method_set_in_settings(self):
        self.box.edit_config(lambda c: c.update(auto_merge={"on": True, "method": "merge"}))
        self.cycle()
        self.assertEqual(self.merges(), [("pr merge 199", "merge", HEAD)])

    def test_a_pr_into_another_branch_waiting_for_approval_or_a_draft_is_never_merged(self):
        for changes in ({"baseRefName": "feature/base"}, {"reviewDecision": "REVIEW_REQUIRED"}, {"isDraft": True}):
            with self.subTest(changes=changes):
                self.mine(**dict({"baseRefName": "main", "reviewDecision": "APPROVED", "isDraft": False}, **changes))
                self.cycle()
                self.assertEqual(self.merges(), [])

    def test_only_a_person_s_approval_of_its_head_counts(self):
        self.mine(latestReviews=[approval("1" * 40)])   # GitHub kept it over a push of new code
        self.cycle()
        self.assertEqual(self.merges(), [], "approved at an older head, a fix pushed since: it waits")
        self.mine(latestReviews=[approval(HEAD, "Reviewed: nothing outstanding, ready for approval.")])
        self.cycle()
        self.assertEqual(self.merges(), [], "PR Watch's own approval on a teammate's side is no person's")
        self.mine(latestReviews=[approval(HEAD)])
        self.cycle()
        self.assertEqual(self.merges(), [("pr merge 199", "squash", HEAD)])

    def test_a_pr_behind_main_in_a_repo_without_stale_main_is_never_merged(self):
        """api has no Stale main check: the check's compare says #199 lacks 2 of main's commits. A PR that removes a
        method breaks main with no conflict when one merged before it still calls that method."""
        self.box.repo("acme/api", lambda d: d.update(behind={HEAD: 2}))
        self.cycle()
        self.assertEqual((self.merges(), self.tries()), ([], {}))

    def test_a_pr_with_a_red_check_is_never_merged(self):
        """Its own sandbox: the checks of your PRs are read again only when the PR moves."""
        self.box.repo("acme/api", lambda d: d["runs"].update({HEAD: [dict(GREEN[0], conclusion="failure")]}))
        self.cycle()
        self.assertEqual(self.merges(), [])

    def test_a_pr_with_an_open_finding_or_a_fix_only_in_your_checkout_is_never_merged(self):
        """A private review of its head with a finding open, or one marked fixed locally (staged, not pushed)."""
        for mark in ("", "fixed locally"):
            with self.subTest(mark=mark):
                self.box.put_state("self-review/api/199.json", {
                    "repo": "api", "pr": 199, "head": HEAD, "reviewedAt": "2026-10-07T10:00:00Z", "summary": "",
                    "fixed": [], "findings": [{"id": "f1", "file": "a.py", "line": 3,
                                               "problem": "The retry never stops.", "fix": "", "mark": mark}]})
                self.cycle()
                self.assertEqual(self.merges(), [])

    def test_off_nothing_is_merged(self):
        self.box.edit_config(lambda c: c.update(auto_merge={"on": False}))
        self.cycle()
        self.assertEqual(self.merges(), [])

    def test_a_refused_merge_is_kept_with_github_s_answer_and_tried_again_once(self):
        why = "Pull request is not mergeable: the base branch policy prohibits the merge."
        self.mine(merge_refused=why)
        self.cycle()
        self.assertEqual(self.tries()["api#199"]["refused"], why)
        self.assertIn(f"api PR 199: not merged: {why}", self.box.state_file("actions.log"))
        self.cycle()
        self.cycle()
        self.assertEqual(len(self.merges()), 2, "tried again at the next check, once")
        self.assertEqual(self.told(), [], "a refusal is said on the card, not notified")


class AskAgain(unittest.TestCase):
    """api #199 is yours, out of draft; lena approved an earlier head and GitHub dismissed it at the push (a repo
    that dismisses stale approvals). Ask again after fixes is on by default; Merge is off."""

    def setUp(self):
        self.box = box = Sandbox()
        self.addCleanup(box.close)
        dismissed = dict(approval("1" * 40), state="DISMISSED")
        box.repo("acme/api", lambda d: next(p for p in d["prs"] if p["number"] == 199).update(
            isDraft=False, headRefName="feature", baseRefName="main", latestReviews=[dismissed]))

    def requested(self):
        return [m["fields"] for m in self.box.mutations()
                if m.get("method") == "POST" and m.get("path") == "repos/acme/api/pulls/199/requested_reviewers"]

    def test_a_push_that_drops_an_approval_asks_that_person_again_once(self):
        for _ in range(2):
            result = self.box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.requested(), [{"reviewers[]": "lena"}], "once per push")
        self.assertIn("api PR 199: asked lena to review again: a push since their review",
                      self.box.state_file("actions.log"))
        self.assertEqual(self.box.unhandled(), [])

    def test_off_nobody_is_asked(self):
        self.box.edit_config(lambda c: c.update(ask_again={"on": False}))
        self.assertEqual(self.box.run(CYCLE).returncode, 0)
        self.assertEqual(self.requested(), [])


class Facts(unittest.TestCase):
    """bin/mergefacts.py: what is open on a card, for Merge's rules."""

    def setUp(self):
        sys.path.insert(0, os.path.join(REPO, "bin"))
        import mergefacts
        self.of = mergefacts.of

    @staticmethod
    def record(*marks, head=HEAD, **more):
        return dict({"head": head, "findings": [{"id": f"f{at}", "mark": mark} for at, mark in enumerate(marks, 1)]},
                    **more)

    def facts(self, record, head=HEAD):
        found = self.of({"number": 199, "head": head}, record, [], None, False, False)
        return {key: found[key] for key in ("findings", "local", "stale")}

    def test_open_findings_and_fixes_only_in_your_checkout_of_its_head(self):
        self.assertEqual(self.facts(self.record("", "fixed locally", "done")), {"findings": 1, "local": 1, "stale": False})

    def test_an_edit_of_the_title_or_description_keeps_them(self):
        edited = self.record("", textSeen="another hash", text="the hash it read")
        self.assertEqual(self.facts(edited)["findings"], 1)

    def test_how_many_of_main_s_commits_its_head_lacks_from_the_compare_kept_with_the_card(self):
        def behind(**card):
            return self.of(dict({"number": 199, "head": HEAD}, **card), None, [], None, False, False)["behind"]
        self.assertEqual(behind(compared={"tip": "a" * 40, "behind": 2, "base": "b" * 40}), 2)
        self.assertEqual(behind(compared={"tip": "a" * 40, "behind": 0, "base": "a" * 40}), 0)
        self.assertIsNone(behind(compared=None), "the check could not compare it: not known")
        self.assertIsNone(behind(), "a card from before the compare was kept")

    def test_the_comments_read_is_behind_when_the_pr_updated_after_it(self):
        from unittest import mock
        import mergefacts
        from teamcomments import read
        with mock.patch.object(read, "read", return_value={"api#7": {"updatedAt": "T1"}}):
            behind = lambda number, at: mergefacts.comments_behind({"state_dir": "x"}, {"name": "api"},
                                                                   {"number": number, "updatedAt": at})
            self.assertTrue(behind(7, "T2"), "a review came in since the read")
            self.assertFalse(behind(7, "T1"))
            self.assertFalse(behind(8, "T2"), "never read: left alone")

    def test_a_review_of_an_earlier_head_with_some_left_open_is_stale(self):
        self.assertEqual(self.facts(self.record("", head="0" * 40)), {"findings": 0, "local": 0, "stale": True})
        self.assertFalse(self.facts(self.record("done", head="0" * 40))["stale"], "nothing was left open")
        self.assertEqual(self.facts(None), {"findings": 0, "local": 0, "stale": False}, "never reviewed")

    def test_merge_waits_on_an_approved_pr_whose_optional_comment_has_no_reply(self):
        """An approval that comes with a "nit": the comment is open until your session replies (pr-fix's rule for an
        optional comment), and Merge does not merge on the approval meanwhile."""
        from automerge import api as automerge
        approved = {"number": 199, "head": HEAD, "base": "main", "draft": False, "reviewDecision": "APPROVED",
                    "approvedAt": [HEAD], "ci": {"state": "green"}, "staleMain": None, "mergeable": "MERGEABLE",
                    "compared": {"tip": "a" * 40, "behind": 0, "base": "a" * 40}}
        nit = {"id": "c1", "by": "teammate", "body": "nit: could be one line, optional"}
        open_nit = self.of(approved, None, [], {"threads": [nit]}, False, False)
        self.assertEqual(automerge.waits(open_nit, "main"), ("waits", "waits for 1 open comment"))
        answered = self.of(approved, None, [], {"threads": [dict(nit, answered=True)]}, False, False)
        self.assertEqual(automerge.waits(answered, "main"), ("ready", "merges when approved and green"),
                         "answered why not: the approval stands")

    def test_the_watcher_s_read_says_whether_its_private_review_read_this_head(self):
        """My tickets' Ready waits for that (bin/tickets/ticketflow.py): a review of this head and of this description."""
        from unittest import mock
        import mergefacts
        repo = {"name": "api", "repo": "acme/api", "host": "github.com"}
        for record, reviewed in ((self.record("done"), True), (self.record("done", head="0" * 40), False),
                                 (None, False), (self.record("done", textSeen="another hash", text="its hash"), False)):
            with mock.patch.object(mergefacts.selfreview, "read", return_value=record), \
                    mock.patch.object(mergefacts.needsyou, "of", return_value=[]), \
                    mock.patch.object(mergefacts.teamcomments, "card", return_value=None), \
                    mock.patch.object(mergefacts.rebase, "results", return_value={}):
                found = mergefacts.read({"state_dir": "/nowhere"}, repo, {"number": 199, "head": HEAD}, {})
            self.assertIs(found["reviewed"], reviewed, record)



class SettingsMethod(unittest.TestCase):
    """Settings → My PRs, "Merge my PRs with": squash, merge or rebase (empty: the default); anything else is an error
    on Save, never a silent squash."""

    def test_the_method_takes_only_the_three(self):
        sys.path.insert(0, os.path.join(REPO, "bin"))
        import setup
        state = tempfile.mkdtemp(prefix="mergestep-")
        self.addCleanup(shutil.rmtree, state, True)
        base = {"me": "octo", "repos": [{"repo": "acme/api"}], "state_dir": state, "tickets_dir": state}
        for method, error in (("rebase", None), ("", None), ("octopus", "Squash, Merge commit or Rebase")):
            with self.subTest(method=method):
                errors, _ = setup.validate(dict(base, auto_merge={"on": True, "method": method}), remote=False)
                self.assertEqual(errors.get("auto_merge.method"), error)

if __name__ == "__main__":
    unittest.main()
