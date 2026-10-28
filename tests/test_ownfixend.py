"""PR Watch's own session, its hold, its push and its end (bin/devsession/fixhold.py, bin/pullnote.py, bin/devend.py): it holds,
as a call on the card, while your checkout has work on the PR's branch not on GitHub; a session of yours that opens on
the branch after its push is told once to pull; it ends once its push is seen and its replies are posted, or once you
give the PR back on the card (it is told, and its claim is refused). The maintainer (2026-10-09): "go with your pick"
(DECISIONS: "Auto-push needs no dev session"). No sandbox: tests/test_devstart.py's setup (temporary folders, a fake
session list, fake windows, the clock given) and small git repos of our own."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
from core import paneinput  # noqa: E402
import test_devstart as devstart_tests  # noqa: E402  (the module, not its classes: their tests run there only)
import claims  # noqa: E402
import devend  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import pullnote  # noqa: E402
import pushfixes  # noqa: E402
import pushseen  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import threadhint  # noqa: E402
import ticketsession  # noqa: E402
from core.git import clone_folder  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from myprs import api as myprs  # noqa: E402
from thread import api as thread  # noqa: E402

T0, RETRY, FakeHands, session = devstart_tests.T0, devstart_tests.RETRY, devstart_tests.FakeHands, \
    devstart_tests.session
TIE = devstart_tests.TIE
MIN = timedelta(minutes=1)
STARTS = "api #199: Auto-fix starts ABC-120's session (nobody was on it)"
UNPUSHED = f"your local branch {RETRY} has commits not on GitHub"
GIT = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.com", "GIT_COMMITTER_NAME": "t",
       "GIT_COMMITTER_EMAIL": "t@example.com"}


def git(folder, *args):
    return subprocess.run(["git", "-C", folder, *args], check=True, capture_output=True, text=True).stdout.strip()


def commit(folder, name, text, *more):
    with open(os.path.join(folder, name), "w") as out:
        out.write(text)
    git(folder, "add", name)
    git(folder, "commit", "--quiet", *more, "-m", name)
    return git(folder, "rev-parse", "HEAD")


def edit_review(config, number=199, marks=None, **changes):
    """The PR's private review: its findings marked not relevant (settled=True), or as `marks` says, or its fields
    changed."""
    review = selfreview.read(config, "api", number)
    settled = changes.pop("settled", False)
    for item in review["findings"]:
        mark = (marks or {}).get(item["id"]) or ("not relevant" if settled else None)
        if mark:
            item["mark"] = mark
    with open(selfreview.record_path(config, "api", number), "w") as out:
        json.dump(dict(review, **changes), out)


class Hold(devstart_tests.Setup):
    """Your own checkout of api (the repo's Local folder) and PR Watch's clone, both of one origin."""

    def setUp(self):
        super().setUp()
        patched = mock.patch.dict(os.environ, GIT)
        patched.start()
        self.addCleanup(patched.stop)
        origin, self.seed = os.path.join(self.tmp, "origin.git"), os.path.join(self.tmp, "seed")
        git(self.tmp, "init", "--quiet", "--bare", origin)
        git(self.tmp, "clone", "--quiet", origin, self.seed)
        self.head = commit(self.seed, "a.txt", "one\n")
        git(self.seed, "push", "--quiet", "origin", f"HEAD:refs/heads/{RETRY}")
        self.clone = clone_folder(self.config["state_dir"], "api")
        git(self.tmp, "clone", "--quiet", origin, self.clone)
        self.yours = os.path.join(self.tmp, "yours")
        git(self.tmp, "clone", "--quiet", "--branch", RETRY, origin, self.yours)
        self.config["repos"][0]["folder"] = self.yours
        edit_review(self.config, head=self.head)

    def test_unpushed_commits_in_your_checkout_hold_the_start_as_a_call_until_they_are_cleared(self):
        commit(self.yours, "b.txt", "mine\n")
        self.assertEqual(self.due(), [f"api #199: Auto-fix holds ABC-120's session: {UNPUSHED}"])
        self.assertEqual(self.started, [], "never started over your work")
        self.assertEqual([one["text"] for one in devstart.call(self.config, "api", 199)],
                         [f"Not fixed by PR Watch: {UNPUSHED}. Its own session starts once that is cleared"])
        self.assertEqual(needsyou.announce.call_count, 1)
        self.assertEqual(self.due(T0 + MIN), [], "said once")
        self.assertEqual((self.started, needsyou.announce.call_count), ([], 1), "notified once")
        git(self.yours, "reset", "--quiet", "--hard", self.head)
        self.assertEqual(self.due(T0 + 2 * MIN), [STARTS], "cleared: it starts")
        self.assertEqual(devstart.call(self.config, "api", 199), [], "the call goes")

    def test_uncommitted_changes_in_your_checkout_of_the_branch_hold_it_too(self):
        with open(os.path.join(self.yours, "a.txt"), "w") as out:
            out.write("changed\n")
        self.assertEqual(self.due(), [f"api #199: Auto-fix holds ABC-120's session: your checkout of {RETRY} has "
                                      "uncommitted changes"])

    def test_your_branch_only_behind_a_force_push_is_not_held(self):
        """Its own push amends the PR's commit: your branch, still at the old head, has nothing GitHub lacks."""
        new = commit(self.seed, "a.txt", "one, fixed\n", "--amend")
        git(self.seed, "push", "--quiet", "--force", "origin", f"HEAD:refs/heads/{RETRY}")
        git(self.clone, "fetch", "--quiet", "origin")
        edit_review(self.config, head=new)
        self.assertEqual(self.due(), [STARTS])

    def test_a_hold_on_one_pr_of_the_ticket_holds_its_start_through_another(self):
        self.save(200, branch="feature/ABC-121-second")               # the same story, nothing of yours on it
        commit(self.yours, "b.txt", "mine\n")
        self.assertEqual(self.due(), [f"api #199: Auto-fix holds ABC-120's session: {UNPUSHED}"])
        self.assertEqual(self.started, [], "#200 starts nothing over #199's hold: one session fixes both")

    def test_a_held_start_goes_when_nothing_is_left_to_fix(self):
        commit(self.yours, "b.txt", "mine\n")
        self.due()
        edit_review(self.config, settled=True)
        self.assertEqual(self.due(T0 + MIN), [])
        self.assertNotIn(TIE, devstart.read(self.config), "nothing open: no call")

    def test_its_push_is_held_as_a_call_while_your_checkout_has_unpushed_work_and_a_push_of_yours_never_is(self):
        commit(self.yours, "b.txt", "mine\n")
        record = dict(selfreview.read(self.config, "api", 199), local={"patch": "p1", "folder": localreview.SENT})
        with mock.patch.object(pushfixes, "active", return_value=True), \
                mock.patch.object(pushfixes.pushready, "settled", return_value=(["f1", "f2"], None)):
            with mock.patch.object(takeover, "fixing", return_value={"session": "id-own"}):
                self.assertEqual(pushfixes.checked(self.config, "api", 199, record, T0), [])
                self.assertEqual(pushfixes.held_now(self.config, "api", 199, record)["why"],
                                 f"{UNPUSHED}: PR Watch's own session pushes once that is cleared")
                self.assertEqual(needsyou.announce.call_count, 1, "a call, notified")
                git(self.yours, "reset", "--quiet", "--hard", self.head)
                self.assertEqual(pushfixes.checked(self.config, "api", 199, record, T0 + MIN), ["f1", "f2"])
                self.assertIsNone(pushfixes.held_now(self.config, "api", 199, record), "cleared: told to push")
            commit(self.yours, "b.txt", "mine\n")
            self.assertEqual(pushfixes.checked(self.config, "api", 199, record, T0 + 2 * MIN), ["f1", "f2"],
                             "your session's push: its work is in your checkout")


class End(devstart_tests.Setup):
    """A session Auto-fix started has ABC-120: nobody else was on it."""

    def setUp(self):
        super().setUp()
        self.assertEqual(self.due(), [STARTS])
        hands = FakeHands(alive=self.alive)
        self.assertEqual(devstart.run(self.config, "api", 199, T0, hands)[0], True)
        self.own = hands.launched[0]
        self.found = [session("ABC-120 · Auto-fix", self.where, sid=self.own["session"])]
        self.typed = []
        typed = mock.patch.object(paneinput, "type_into", side_effect=lambda name, text: self.typed.append(
            (name, text)) or paneinput.SENT)
        typed.start()
        self.addCleanup(typed.stop)
        self.ended = f"api#199: the session Auto-fix started for ABC-120 ended: {devend.PUSHED}"

    def pushed(self, by=None):
        """Its push of the fixes, seen (bin/pushseen.py)."""
        fixpush.change(self.config["state_dir"], "api", 199, {"pushed": {
            "sha": "2" * 40, "ids": ["f1", "f2"], "from": "1" * 40, "at": "2026-10-07T09:20:00Z",
            "own": by or self.own["session"]}})

    def gone(self):
        """The PR merged: the turn marks the running session's start gone, and forgets the PR's switch and push."""
        devstart.drop(self.config, ["api#199"])
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        fixpush.change(self.config["state_dir"], "api", 199, {"pushed": None})

    def test_it_ends_once_its_push_is_seen_and_nothing_is_left_and_only_once_it_is_idle(self):
        self.pushed()
        self.found[0]["busy"] = True
        self.assertEqual(self.due(T0 + MIN), [], "findings open: not done")
        edit_review(self.config, settled=True)
        self.assertEqual(self.due(T0 + 2 * MIN), [], "done, but in the middle of a step")
        self.assertEqual(devstart.read(self.config)[TIE]["done"],
                         {"why": devend.PUSHED, "at": "2026-10-07T09:02:00Z"})
        self.found[0]["busy"] = False
        self.assertEqual(self.due(T0 + 3 * MIN), [self.ended])
        self.assertNotIn(self.own["window"], self.alive, "its window closed")
        self.assertNotIn(TIE, devstart.read(self.config))
        self.assertNotIn(TIE, ticketsession.read(self.config), "the turn's list still has it: never picked")
        self.assertEqual(self.typed, [], "nothing said: its work is done")
        self.save(199)                                           # a new pass, f1 and f2 open
        self.assertEqual(self.due(T0 + 4 * MIN), [STARTS], "new work starts a session again")

    def test_one_that_never_goes_idle_closes_its_wait_after_it_was_done(self):
        self.pushed()
        edit_review(self.config, settled=True)
        self.found[0]["busy"] = True
        self.assertEqual(self.due(T0 + MIN), [])
        self.assertEqual(self.due(T0 + MIN + devend.WAIT - timedelta(seconds=1)), [])
        self.assertEqual(self.due(T0 + MIN + devend.WAIT), [self.ended])

    def test_one_done_whose_window_ends_by_itself_lets_the_ticket_go(self):
        self.pushed()
        edit_review(self.config, settled=True)
        self.found[0]["busy"] = True
        self.due(T0 + MIN)
        self.alive.clear()                                       # you ended it in Open terminal
        self.assertEqual(self.due(T0 + 2 * MIN), [f"{self.ended} (its window is gone)"])
        self.assertEqual((devstart.read(self.config), ticketsession.read(self.config)), ({}, {}))

    def test_a_reply_left_to_post_or_a_failing_check_told_to_it_and_acked_keeps_it(self):
        self.pushed()
        edit_review(self.config, settled=True)
        with mock.patch.object(devend.teamcomments, "replies", return_value=[{"id": "T1"}]):
            self.assertEqual(self.due(T0 + MIN), [], "its replies are not posted yet")
        failingchecks.change(self.config["state_dir"], "api", 199, {"head": "1" * 40, "failing": [{"name": "test"}]})
        thread.told(self.config["state_dir"], "api", 199, ["check:test"], T0 + MIN)
        thread.answer(self.config["state_dir"], "api", 199, ["check:test"], thread.ACK, "ABC-120 · Auto-fix",
                      self.own["session"], T0 + MIN)
        self.assertEqual(self.due(T0 + 2 * MIN), [], "a failing check it was told: its ack is no fix")
        failingchecks.change(self.config["state_dir"], "api", 199, {"failing": []})
        self.assertEqual(self.due(T0 + 3 * MIN), [self.ended], "green, posted")

    def test_staged_work_auto_push_is_to_push_keeps_it_and_with_auto_push_off_it_waits_in_the_worktree(self):
        self.pushed()
        edit_review(self.config, marks={"f1": selfreview.LOCALLY, "f2": "not relevant"})
        with mock.patch.object(pushfixes, "active", return_value=True):
            self.assertEqual(self.due(T0 + MIN), [], "f1 fixed locally, its push to come")
        with mock.patch.object(pushfixes, "active", return_value=False):
            self.assertEqual(self.due(T0 + 2 * MIN), [self.ended], "nobody pushes it: it ends")

    def test_with_nothing_left_and_no_push_of_its_own_it_ends_too(self):
        """Every finding agreed, or gone to you after 3 rounds: nothing for it to push."""
        self.pushed(by="id-API-12")
        edit_review(self.config, settled=True)
        self.assertEqual(self.due(T0 + MIN), [f"api#199: the session Auto-fix started for ABC-120 ended: "
                                              f"{devend.SETTLED}"])

    def test_a_finding_that_comes_before_it_closes_makes_it_not_done_again(self):
        self.pushed()
        edit_review(self.config, settled=True)
        self.found[0]["busy"] = True
        self.due(T0 + MIN)
        self.save(199)                                           # a new pass: f1 and f2 open again
        self.found[0]["busy"] = False
        self.assertEqual(self.due(T0 + 2 * MIN), [])
        self.assertNotIn("done", devstart.read(self.config)[TIE])
        self.assertIn(self.own["window"], self.alive)

    def test_its_pr_merged_after_its_push_still_ends_it(self):
        self.pushed()
        edit_review(self.config, settled=True)
        self.found[0]["busy"] = True
        self.due(T0 + MIN)
        self.gone()
        self.found[0]["busy"] = False
        self.assertEqual(self.due(T0 + 2 * MIN), [self.ended])

    def test_its_pr_merged_with_nothing_pushed_ends_it(self):
        self.gone()
        self.assertEqual(self.due(T0 + MIN),
                         [f"api#199: the session Auto-fix started for ABC-120 ended: {devend.GONE}"])

    def test_given_back_on_the_card_it_is_told_once_its_claim_is_refused_and_it_closes(self):
        self.found.append(session("API-13", "/work/api"))
        ok, _ = ticketsession.switch(self.config, "api", 199, "id-API-13", found=self.found, now=T0 + MIN)
        self.assertTrue(ok)
        yours = {"session": "id-API-13", "name": "API-13", "pid": 1600}
        self.assertEqual(claims.claim(self.config, "api", 199, yours, T0 + MIN)[0], 0, "yours claims it, as told")
        given = takeover.GIVEN.format(label="ABC-120", name="API-13")
        own = {"session": self.own["session"], "name": "ABC-120 · Auto-fix", "pid": 1700}
        self.assertEqual(claims.claim(self.config, "api", 199, own, T0 + 2 * MIN), (1, given))
        self.found[0]["busy"] = True
        self.assertEqual(self.due(T0 + 2 * MIN), [], "told; it closes once idle")
        self.assertEqual(self.typed, [(self.own["window"], given)])
        self.due(T0 + 3 * MIN)
        self.assertEqual(len(self.typed), 1, "told once")
        self.found[0]["busy"] = False
        self.assertEqual(self.due(T0 + 4 * MIN),
                         ["api#199: the session Auto-fix started for ABC-120 ended: you gave ABC-120 to API-13"])
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-13", "yours keeps it")


class Pull(unittest.TestCase):
    """The note to pull after its push, and the push kept as its own."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, GIT)
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "auto_fix": {"on": True}, "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        self.yours = os.path.join(self.tmp, "yours")
        git(self.tmp, "init", "--quiet", self.yours)
        self.old = commit(self.yours, "a.txt", "one\n")
        self.review = {"head": "3" * 40, "branch": RETRY, "findings": []}

    def push(self, sha, own="id-own"):
        fixpush.change(self.config["state_dir"], "api", 199, {"pushed": {"sha": sha, "ids": ["f1"], "own": own}})

    def line(self, session, review=None):
        return pullnote.line(self.config, "api", 199, review or self.review, session, self.yours, lambda sha: True)

    def test_the_hook_tells_a_session_of_yours_whose_copy_lacks_its_push_once_to_pull(self):
        self.push("3" * 40)
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump(self.review, out)
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        heard = threadhint.first_time(self.config, "api#199 " + "3" * 40, "id-API-12", T0)   # its findings, heard
        with mock.patch.object(threadhint.prwatch, "session_repo", return_value=self.config["repos"][0]), \
                mock.patch.object(threadhint.devsession, "branch_of", return_value=RETRY), \
                mock.patch.object(threadhint, "told", return_value=""):
            said = threadhint.line(self.config, "id-API-12", self.yours, T0)
            self.assertEqual(said, f"PR Watch pushed 3333333 on {RETRY}: pull before you work. Its own session "
                                   "folded the fixes of api #199 into the PR's commit, so your copy is behind."
                                   + threadhint.FROM)
            self.assertEqual(threadhint.line(self.config, "id-API-12", self.yours, T0), "", "once")
            self.assertEqual(threadhint.line(self.config, "id-own", self.yours, T0), "", "the session that pushed")
        self.assertTrue(heard)
        self.assertFalse(threadhint.first_time(self.config, "api#199 " + "3" * 40, "id-API-12", T0),
                         "the note kept what it heard of the findings: they are not told again")

    def test_a_copy_that_has_the_push_a_push_of_yours_or_a_head_moved_on_says_nothing(self):
        self.push(self.old)
        self.assertEqual(self.line("id-API-12", dict(self.review, head=self.old)), "", "your copy has it")
        self.push("3" * 40, own=None)
        self.assertEqual(self.line("id-API-12"), "", "your session's push")
        self.push("3" * 40)
        self.assertEqual(self.line("id-API-12", dict(self.review, head="4" * 40)), "", "the PR moved on since")
        self.assertTrue(self.line("id-API-12"))

    def test_a_session_you_stopped_telling_or_that_said_not_mine_hears_nothing(self):
        self.push("3" * 40)
        devtell.change(self.config, "api", 199, {"stopped": "id-API-12"})
        self.assertEqual(self.line("id-API-12"), "", "Stop telling on the card")
        devtell.refuse(self.config, "api", 199, {"session": "id-API-13", "name": "API-13"}, T0, "not mine", [],
                       thread.NOT_MINE)
        self.assertEqual(self.line("id-API-13"), "", "it said the PR is not its")
        self.assertTrue(self.line("id-API-14"))

    def test_a_push_pr_watchs_own_session_made_is_kept_as_its(self):
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": "p1"})
        record = {"head": "1" * 40, "local": {"patch": "p1", "at": "2026-10-07T09:10:00Z"}}
        with mock.patch.object(pushfixes, "active", return_value=True), \
                mock.patch.object(takeover, "fixing", return_value={"session": "id-own"}):
            self.assertTrue(pushseen.seen(self.config, "api", 199, record, "2" * 40, ["f1"], now=T0))
        self.assertEqual(fixpush.of(self.config["state_dir"], "api", 199)["pushed"]["own"], "id-own")
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            self.assertIn("api PR 199: PR Watch pushed 2222222 for PR Watch's own session", log.read())
        kept = json.loads(open(os.path.join(self.config["state_dir"], "rebase", "api.json")).read())["199"]
        self.assertEqual(kept["pushes"], [["1" * 40, "2" * 40, None, "fix"]],
                         "the PRs built on it follow it as after pr-watch's own rebase (bin/rebase/stack.py)")

    def test_a_push_your_own_session_made_leaves_the_stack_to_you(self):
        fixpush.change(self.config["state_dir"], "api", 199, {"offered": "p1"})
        record = {"head": "1" * 40, "local": {"patch": "p1", "at": "2026-10-07T09:10:00Z"}}
        with mock.patch.object(pushfixes, "active", return_value=True), \
                mock.patch.object(takeover, "fixing", return_value=None):
            self.assertTrue(pushseen.seen(self.config, "api", 199, record, "2" * 40, ["f1"], now=T0))
        self.assertFalse(os.path.exists(os.path.join(self.config["state_dir"], "rebase", "api.json")))


if __name__ == "__main__":
    unittest.main()
