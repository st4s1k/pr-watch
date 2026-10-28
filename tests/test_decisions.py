"""Unit-ish checks of the decisions: what each card says, when the chip turns red, what Unblock may touch,
how config values and log lines are read, what a team preset adds and changes (and the format of the built-in
presets file and of your own). No server, no subprocess except review-status.py in dry run.
Every folder these tests make lives in UNIT_HOME, which is deleted when the test process ends."""
import atexit
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-unit-")
atexit.register(shutil.rmtree, UNIT_HOME, True)    # also when only some of these tests run
os.environ["HOME"] = UNIT_HOME                     # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"        # a child python writes no cache into it
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
NOTIFIED = os.path.join(UNIT_HOME, "notifications.log")
os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED     # an error's notification is a line there, never on the screen
import cardread  # noqa: E402
import prwatch  # noqa: E402
from cards import recency  # noqa: E402
import resolvedby  # noqa: E402
from refs.refs import ago  # noqa: E402
import repocards  # noqa: E402
import server  # noqa: E402
from reviews import reviewmap  # noqa: E402
import setup  # noqa: E402
from core import sidebyside  # noqa: E402
from zone import local_zone  # noqa: E402

ME = {"name": "web", "repo": "acme/web", "host": "github.com", "me": "octo"}


def temp_folder(test):
    """A folder inside UNIT_HOME, deleted when the test ends."""
    folder = tempfile.mkdtemp(dir=UNIT_HOME)
    test.addCleanup(shutil.rmtree, folder, True)
    return folder


def stamp(minutes_ago=0):
    return (datetime.now(timezone.utc) - timedelta(minutes=minutes_ago)).strftime("%Y-%m-%dT%H:%M:%SZ")


def review(id_, state, body, login="octo", minutes_ago=10):
    return {"id": id_, "user": {"login": login}, "state": state, "body": body, "submitted_at": stamp(minutes_ago)}


HOLD = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again."
FINISHED = ("### \U0001F7E2 reviewed: all 6 steps done\n\n\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E9\n\n"
            "| | Step | What it does | State |\n|---|---|---|---|\n\nFinished 10:40 UTC.")   # an older --final's
STEPPER = "$`\\begin{array}{llllll}\\color{#2da44e}{\\rule{72px}{6px}} & … \\end{array}`$"   # under the words
FINISHED_NOW = f"**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC (12:06 GMT+3)\n\n{STEPPER}"   # --final's now
LOOKALIKE = "Checks ran against the old schema only. Please add a migration test."   # a person's finding


class ReviewFacts(unittest.TestCase):
    def test_a_hold_the_old_guard_left_is_no_finding(self):
        """The Stale-main guard left pr-watch: a hold of it still standing says nothing about the code."""
        facts = cardread.review_facts(ME, 80, [review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=40)],
                                    "https://github.com/acme/web/pull/80")
        self.assertFalse(facts["changesRequested"])
        self.assertFalse(facts["liveLock"])
        self.assertFalse(any(key.startswith(("rebase", "hold")) for key in facts), facts)

    def test_a_finding_that_starts_like_a_hold_is_a_finding(self):
        facts = cardread.review_facts(ME, 81, [review(3, "CHANGES_REQUESTED", LOOKALIKE)], "https://x/pull/81")
        self.assertTrue(facts["changesRequested"])
        self.assertEqual(facts["changesBy"], ["octo"])
        self.assertFalse(prwatch.is_guard_ask(LOOKALIKE))
        self.assertFalse(prwatch.is_guard_ask("The branch conflicts with main in the footer, please look."))
        self.assertTrue(prwatch.is_guard_ask(HOLD))

    def test_lock_is_parsed_and_never_counts_as_changes_requested(self):
        body = ("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜ looking for problems\n\n"
                "⏳ **Waiting for:** the verify checks\n\nUpdated 10:00 UTC.")
        facts = cardread.review_facts(ME, 214, [review(5, "CHANGES_REQUESTED", body)], "https://x/pull/214")
        self.assertTrue(facts["liveLock"])
        self.assertFalse(facts["changesRequested"])
        lock = facts["lock"]
        self.assertEqual((lock["step"], lock["of"], lock["name"]), (4, 6, "Find"))
        self.assertEqual(lock["detail"], "looking for problems")
        self.assertEqual(lock["waiting"], "the verify checks")
        self.assertTrue(lock["url"].endswith("#pullrequestreview-5"))

    def test_the_lock_s_line_of_words_is_parsed_and_never_counts_as_changes_requested(self):
        """The lock opens with one line of words and the stepper under it (2026-10-12): read back as before."""
        body = ("**Reviewing** · step 4 of 6 · looking for problems · 7 min · Ticket skipped: no ticket  \n"
                f"⏳ **Waiting for:** the verify checks\n\n{STEPPER}\n\nUpdated 10:00 UTC.")
        facts = cardread.review_facts(ME, 214, [review(5, "CHANGES_REQUESTED", body)], "https://x/pull/214")
        self.assertEqual((facts["liveLock"], facts["changesRequested"]), (True, False))
        lock = facts["lock"]
        self.assertEqual((lock["step"], lock["of"], lock["name"], lock["detail"], lock["waiting"], lock["updated"]),
                         (4, 6, "Find", "looking for problems", "the verify checks", "10:00"))
        for line, detail in (("**Reviewing** · step 3 of 6 · reading the code · under 1 min", "reading the code"),
                             ("**Reviewing** · step 3 of 6 · a · b · 12 min", "a · b"),
                             ("**Reviewing** · step 3 of 6 · reading the code", "reading the code"),
                             ("**Reviewing** · step 3 of 6 · 4 min", ""),
                             ("**Reviewing** · step 2 of 6 · reading · Lock skipped: x · Ticket skipped: y",
                              "reading")):
            parsed = cardread.parse_lock(f"{line}\n\n{STEPPER}")
            self.assertEqual((parsed["step"], parsed["detail"]), (int(line.split("step ")[1][0]), detail), line)
        self.assertEqual(cardread.parse_lock("**Reviewing** · starting · 2 min")["detail"], "starting")

    def test_own_finding_under_a_hold_stays_on_the_card(self):
        """Item: a guard hold posted on top of my own finding hid it, before and after Unblock (holds the old guard
        left stand until the sweep after the update)."""
        finding = review(1, "CHANGES_REQUESTED", "The header overlaps the menu. Please add a test.", minutes_ago=300)
        hold = review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=40)
        facts = cardread.review_facts(ME, 80, [finding, hold], "https://x/pull/80")
        self.assertTrue(facts["changesRequested"], "my finding is hidden by the hold")
        self.assertEqual(facts["changesBy"], ["octo"])
        self.assertTrue(facts["changesUrl"].endswith("#pullrequestreview-1"))
        card = dict(facts, ci={"state": "green"}, mergeable="MERGEABLE", defaultBranch="main")
        self.assertEqual(server.reason_of(card, server.turn_of(card)), "Author must fix: changes requested by octo")
        self.assertEqual(recency.last(card), finding["submitted_at"], "the change request moved it last")
        # the hold dismissed on top of it (an Unblock from before this rule): the finding is still shown
        dismissed = dict(hold, state="DISMISSED")
        facts = cardread.review_facts(ME, 80, [finding, dismissed], "https://x/pull/80")
        self.assertTrue(facts["changesRequested"])
        # my own later verdict still counts: an approval after the finding closes it
        facts = cardread.review_facts(ME, 80, [finding, hold, review(3, "APPROVED", "ok", minutes_ago=5)], "https://x/pull/80")
        self.assertFalse(facts["changesRequested"])

    def test_the_word_reviewing_in_a_finding_is_not_a_lock(self):
        """Item: "While reviewing the footer ..." counted as a live review lock."""
        finding = "While reviewing the footer I found it breaks on mobile. Please fix."
        facts = cardread.review_facts(ME, 81, [review(4, "CHANGES_REQUESTED", finding)], "https://x/pull/81")
        self.assertFalse(facts["liveLock"])
        self.assertIsNone(facts["lock"])
        self.assertTrue(facts["changesRequested"])
        for body in (finding, "reviewing the docs later", "### Reviewing notes", "Still reviewing: step 2 of 6",
                     "### While reviewing: the footer breaks"):
            self.assertFalse(prwatch.is_lock(body), body)
        status = ("### \U0001F7E1 reviewing: step 4 of 6, Find\n\n\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E8\u2B1C\u2B1C "
                  "looking\n\nUpdated 10:00 UTC.")
        for body in ("reviewing: starting.", status, "### \U0001F7E1 reviewing: reading the ticket", "\n reviewing: x",
                     "**Reviewing** · step 3 of 6 · reading the code · 4 min",
                     f"**Reviewing** · starting\n\n{STEPPER}\n\nUpdated 10:00 UTC.",
                     "**Reviewing**  \n⏳ **Waiting for:** the ticket\n\nUpdated 10:00 UTC (13:00 GMT+3)."):
            self.assertTrue(prwatch.is_lock(body), body)
            self.assertTrue(prwatch.is_lock({"body": body}), body)
        for body in ("**Reviewing** this now, comments soon", "**Reviewed** the docs: fine", "**Reviewed**: looks good",
                     "**Reviewed** · LGTM, one nit below", "**Reviewed** abcdef1 · fine",
                     "**Reviewing** · will finish tomorrow", "**Reviewed** · LGTM\n\nfinished 09:06 UTC"):
            self.assertFalse(prwatch.is_lock(body), body)
            self.assertFalse(prwatch.is_finished_lock(body), body)

    def test_the_finished_lock_is_a_lock_too_never_a_finding(self):
        """The line review-status.py --final pushes at the end of a pass: scaffolding, which the end of every pass
        folds away (a background session's own fold step was refused once, and it stayed on the PR in full)."""
        for body in (FINISHED, FINISHED.replace("all 6 steps done", "4 steps done, 2 skipped"), FINISHED_NOW,
                     FINISHED_NOW.replace("1 comment", "nothing to fix · 1 step skipped"),
                     FINISHED_NOW.replace("**Reviewed** 4600d2e", "**Reviewed**")):
            self.assertTrue(prwatch.is_lock(body), body)
            self.assertTrue(prwatch.is_finished_lock(body), body)
        self.assertEqual(cardread.parse_lock(FINISHED_NOW)["detail"], "4600d2e · 1 comment", "its time left out")
        for body in ("reviewed: looks fine to me", "### Reviewed files", "I reviewed: the footer breaks. Please fix."):
            self.assertFalse(prwatch.is_lock(body), body)
        finished = review(5, "CHANGES_REQUESTED", FINISHED)             # pushed, not dismissed yet
        facts = cardread.review_facts(ME, 214, [finished], "https://x/pull/214")
        self.assertEqual((facts["liveLock"], facts["changesRequested"]), (True, False))
        self.assertEqual(facts["lock"]["detail"], "all 6 steps done")
        self.assertIsNone(prwatch.open_finding([finished], "octo"), "never your own change request")

    def test_other_reviewers_change_request_is_linked(self):
        facts = cardread.review_facts(ME, 9, [review(7, "CHANGES_REQUESTED", "Rename this.", login="anna")], "https://x/pull/9")
        self.assertTrue(facts["changesRequested"])
        self.assertEqual(facts["changesBy"], ["anna"])
        self.assertTrue(facts["changesUrl"].endswith("#pullrequestreview-7"))

    def test_lock_body_from_review_status_script(self):
        """The body review-status.py really writes is read back as step, detail and waiting."""
        folder = temp_folder(self)
        status = os.path.join(folder, "status")
        with open(status, "w") as out:
            out.write("3 reading the code, 9 of 19 files\nthe build\n")
        body = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), "github.com/acme/api", "7",
                               "1", status], env=dict(os.environ, DRY_RUN="1"), capture_output=True, text=True).stdout
        parsed = cardread.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["name"]), (3, "Code"))
        self.assertEqual(parsed["detail"], "reading the code, 9 of 19 files")
        self.assertEqual(parsed["waiting"], "the build")
        self.assertRegex(parsed["updated"], r"^\d\d:\d\d$")

    def test_final_is_an_argument_and_final_1_still_works(self):
        """A background session refuses `FINAL=1 review-status.py ...` (a VAR=value in front is not one plain
        command), so the finished status is `review-status.py --final ...`; older callers keep FINAL=1."""
        folder = temp_folder(self)
        status = os.path.join(folder, "status")
        with open(status, "w") as out:
            out.write("6 posting the verdict\n")
        with open(status + ".steps.json", "w") as out:
            json.dump({str(step): 0 for step in range(2, 7)}, out)

        def body(*args, **env):
            found = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), *args],
                                   env=dict(os.environ, DRY_RUN="1", **env), capture_output=True, text=True)
            return re.sub(r"finished \d\d:\d\d UTC.*", "finished 00:00 UTC", found.stdout)   # the minute it ran
        given = body("--final", "github.com/acme/api", "7", "1", status)
        self.assertTrue(given.startswith("**Reviewed** · "), given)
        self.assertEqual(given, body("github.com/acme/api", "7", "1", status, FINAL="1"))
        self.assertEqual(given, body("github.com/acme/api", "7", "1", status, "--final"))
        self.assertTrue(prwatch.is_lock(given))
        self.assertTrue(body("github.com/acme/api", "7", "1", status).startswith("**Reviewing** · step 6 of 6"))

    def test_step_counts_of_another_pass_are_not_used(self):
        """Seen on a PR: "working, -41 steps". A new pass on the same PR reused the pass folder, and read the step
        starts the last pass had saved (from its own, longer session log). Counts belong to one session's log."""
        folder = temp_folder(self)
        status, session = os.path.join(folder, "status"), os.path.join(folder, "session")
        with open(status, "w") as out:
            out.write("4 checking the answered threads\n")
        open(session + ".jsonl", "w").close()               # the new pass: no tool call yet
        for saved in ({"3": 8, "4": 41}, {"log": "/an/older/session.jsonl", "starts": {"3": 8, "4": 41}}):
            with open(status + ".steps.json", "w") as out:
                json.dump(saved, out)
            body = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), "github.com/acme/api",
                                   "7", "1", status, session], env=dict(os.environ, DRY_RUN="1"),
                                  capture_output=True, text=True).stdout
            self.assertIn("\\color{#0969da}{\\textsf{Find}}", body, saved)
            self.assertNotIn(", -", body)
            self.assertNotIn("-41", body)

    def test_the_status_says_utc_and_the_macs_time(self):
        """"Updated 08:57 UTC (11:57 GMT+3)": UTC, which the dashboard reads back, then the Mac's own clock."""
        folder = temp_folder(self)
        status = os.path.join(folder, "status")
        with open(status, "w") as out:
            out.write("4 checking 6 findings\n")
        seen = {}
        for zone in ("UTC", "Asia/Kolkata", "Asia/Tokyo", "America/Sao_Paulo"):
            body = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), "github.com/acme/api",
                                   "7", "1", status], env=dict(os.environ, DRY_RUN="1", TZ=zone),
                                  capture_output=True, text=True).stdout
            seen[zone] = re.search(r"Updated (\d\d:\d\d UTC.*)\.", body).group(1)
            self.assertRegex(cardread.parse_lock(body)["updated"], r"^\d\d:\d\d$")
        self.assertRegex(seen["UTC"], r"^\d\d:\d\d UTC$")
        self.assertRegex(seen["Asia/Kolkata"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT\+5:30\)$")
        self.assertRegex(seen["Asia/Tokyo"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT\+9\)$")
        self.assertRegex(seen["America/Sao_Paulo"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT-3\)$")

    def test_lock_age_uses_the_updated_line(self):
        old = (datetime.now(timezone.utc) - timedelta(minutes=12)).strftime("%H:%M")
        rev = review(9, "CHANGES_REQUESTED", f"### reviewing: step 2 of 6, Ticket\n\nUpdated {old} UTC.", minutes_ago=30)
        changed, _, seen = cardread.lock_time(rev, cardread.parse_lock(rev["body"]))
        self.assertIsNone(seen, "the first sight of a lock says nothing of when it changed")
        age = (datetime.now(timezone.utc) - changed).total_seconds()
        self.assertGreater(age, 600)
        self.assertEqual(server.lock_state(age), "stuck")
        self.assertEqual(server.lock_state(400), "slow")
        self.assertEqual(server.lock_state(30), "ok")

    def test_a_lock_text_one_check_saw_change_is_as_old_as_that_check_also_for_the_next_one(self):
        """The check is a new process each time: when it saw a lock's text change is kept in the cards it wrote
        (bodySum, seenAt), as the server kept it in its memory before."""
        rev = review(9, "CHANGES_REQUESTED", "### \U0001F7E1 reviewing: step 2 of 6, Ticket", minutes_ago=30)
        first = cardread.review_facts(ME, 1, [rev], "https://x/pull/1")["lock"]   # a lock by its exact format
        self.assertIsNone(first["seenAt"])
        moved = dict(rev, body="### \U0001F7E1 reviewing: step 3 of 6, Code")
        at = datetime.now(timezone.utc).replace(microsecond=0)
        second = cardread.review_facts(ME, 1, [moved], "https://x/pull/1", before=first, now=at)["lock"]
        said = at.strftime("%Y-%m-%dT%H:%M:%SZ")
        self.assertEqual((second["seenAt"], second["changedAt"]), (said, said))
        third = cardread.review_facts(ME, 1, [moved], "https://x/pull/1", before=second, now=at + timedelta(minutes=9))
        self.assertEqual(third["lock"]["changedAt"], said, "the same text: as old as its change")


def status_body(status, session=None, final=False, **env):
    """What review-status.py would push (DRY_RUN=1): the running body, or with `final` the finished one."""
    args = ["--final"] if final else []
    found = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), *args, "github.com/acme/api",
                            "7", "1", status] + ([session] if session else []), env=dict(os.environ, DRY_RUN="1", **env),
                           capture_output=True, text=True)
    return found.stdout


BOOK_WHY, TICKET_WHY = "to keep the lock and the status current", "to know what the PR must do"


class ApproveAgain(unittest.TestCase):
    """A review whose findings stand and whose lock took your approval at its head out of the count: the card says
    so and offers Approve again (the mark's "dropped"), until GitHub counts one of yours there again or a push came.
    The maintainer (2026-10-13): no approval put back over findings that stand; Approve again on the card."""
    HEAD = "2150000000000000000000000000000000000215"
    SETTINGS = {"pass_level": "full", "why": {"review_level": "global"}, "auto_approve": False}

    def approved(self, *states):
        """Your reviews, oldest first, each at HEAD."""
        return [dict(review(n, state, "", minutes_ago=10 - n), commit_id=self.HEAD) for n, state in enumerate(states)]

    def test_the_card_knows_the_approval_github_counts_for_you(self):
        for states, counted in ((["APPROVED"], "2150000"), (["APPROVED", "COMMENTED"], "2150000"),
                                (["APPROVED", "DISMISSED"], None), (["APPROVED", "CHANGES_REQUESTED"], None), ([], None)):
            with self.subTest(states=states):
                self.assertEqual(cardread.review_facts(ME, 215, self.approved(*states))["myApproval"], counted)
        other = [dict(review(1, "APPROVED", "", login="lena"), commit_id=self.HEAD)]
        self.assertIsNone(cardread.review_facts(ME, 215, other)["myApproval"], "only yours")

    def test_the_card_lists_when_others_approved_it(self):
        """The review map's history: each teammate's approval, with its time; yours is the card's myApproval."""
        reviews = [review(1, "APPROVED", "", login="lena", minutes_ago=30), review(2, "COMMENTED", "", login="lena"),
                   review(3, "APPROVED", "", login=ME["me"], minutes_ago=20),
                   review(4, "APPROVED", "", login="victor", minutes_ago=5)]
        self.assertEqual(cardread.review_facts(ME, 215, reviews)["approvedTimes"], [stamp(30), stamp(5)])
        self.assertEqual(cardread.review_facts(ME, 215, [])["approvedTimes"], [])

    def card(self, mark, level="full", **pr):
        with mock.patch.object(server.prwatch, "pr_settings", return_value=dict(self.SETTINGS, pass_level=level)):
            return server.with_level({}, ME, dict({"head": "2150000", "author": "lena"}, **pr), mark)

    def test_approve_again_until_github_counts_yours_or_a_push_came(self):
        mark = {"head": self.HEAD, "at": stamp(5), "dropped": self.HEAD}
        self.assertEqual(self.card(mark)["approvalDropped"], "2150000")
        self.assertIsNone(self.card(mark)["readyAt"], "the findings stand: not ready for your approval")
        self.assertIsNone(self.card(mark, myApproval="2150000")["approvalDropped"], "you approved it on GitHub since")
        self.assertIsNone(self.card(dict(mark, approved=self.HEAD))["approvalDropped"], "approved here, not read yet")
        self.assertIsNone(self.card(mark, head="2151111")["approvalDropped"], "a new push: it gets its own review")
        self.assertIsNone(self.card(mark, level="comments")["approvalDropped"], "Comments only: Approve is refused")
        self.assertIsNone(self.card({"head": self.HEAD, "at": stamp(5), "ready": True})["approvalDropped"],
                          "nothing outstanding: Approve, not Approve again")

    def test_a_clean_comments_only_pass_at_this_head_marks_the_card(self):
        mark = {"head": self.HEAD, "at": stamp(5), "clean": True}
        self.assertEqual(self.card(mark, level="comments")["commentsClean"], mark["at"])
        self.assertIsNone(self.card(mark, level="comments", head="2151111")["commentsClean"], "a new push")
        self.assertIsNone(self.card(mark)["commentsClean"], "a Full review's clean pass stays Ready")
        self.assertIsNone(self.card(dict(mark, clean=False), level="comments")["commentsClean"], "something is open")


class WhatTheReviewDid(unittest.TestCase):
    """The lock shows what the review did, per step, for the author: "done, 14 actions" and a folded table under the
    steps whose × adds up. The maintainer: "for the author to understand what is being checked"; "what do steps mean?"
    ("step" is only one of the six)."""

    def setUp(self):
        self.folder = temp_folder(self)
        self.checkout = os.path.join(self.folder, "checkout")
        os.makedirs(self.checkout)

    def pass_log(self, calls, starts, before=()):
        """A session log in a checkout folder, with `before` (an earlier pass in the same session) ahead of `calls`,
        and the step starts the loop saved (counted from the first of `calls`)."""
        folder = self.folder
        session, status = os.path.join(folder, "session"), os.path.join(folder, "status")
        with open(session + ".jsonl", "w") as log:
            for index, (name, given) in enumerate(list(before) + list(calls)):
                block = {"type": "tool_use", "id": f"toolu_{index}", "name": name, "input": given}
                row = json.dumps({"type": "assistant", "cwd": self.checkout, "message": {"content": [block]}})
                log.write(row + "\n" + (row + "\n" if index % 5 == 0 else ""))     # a call's line written twice
        with open(status + ".steps.json", "w") as out:
            json.dump({"log": session + ".jsonl", "starts": {str(k): v + len(before) for k, v in starts.items()}}, out)
        return session, status

    def posted_nothing(self, status):
        """The pass's end kept its open comments, none, as passloop.finish() does: Comments is skipped only then."""
        with open(status + ".pass.json", "w") as out:
            json.dump({"comments": 0}, out)

    def calls(self):
        inside = lambda path: os.path.join(self.checkout, path)
        return [
            ("Bash", {"command": "'/x/bin/config.sh' me", "description": "Read my login"}),               # step 1
            ("Bash", {"command": "gh pr view 7 -R acme/api --json state,author", "description": "Read PR 7 gate fields"}),
            ("Bash", {"command": "'/x/bin/watch-prs.py' claim api 7 abc s1"}),
            ("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -f event=REQUEST_CHANGES -f 'body=reviewing: "
                                 "starting.' --jq .id"}),
            ("Read", {"file_path": os.path.join(UNIT_HOME, "tickets", "api", "ABC-1", "ABC-12.xml")}),     # step 2
            ("Write", {"file_path": os.path.join(UNIT_HOME, "tickets", "api", "ABC-1", "WORK.md")}),
            ("Read", {"file_path": inside("src/Order.java")}),                                              # step 3
            ("Read", {"file_path": inside("src/Order.java")}),
            ("Read", {"file_path": inside("src/Price.java")}),
            ("Grep", {"pattern": "cancel|refund<T>", "path": self.checkout}),
            ("Bash", {"command": "cat x", "description": f"Read {UNIT_HOME}/notes/secret.md and /Users/someone/x.md"}),
            ("Agent", {"description": "Verify finding 3: the null check on refund is missing"}),            # step 4
            ("Agent", {"description": "Read the adapters"}),
            ("Bash", {"command": "gh api repos/acme/api/pulls/7/comments -F body=@c.md -f path=src/Order.java",   # step 5
                      "description": "Post comment: the null check on refund is missing"}),
            ("Bash", {"command": "gh api repos/acme/api/pulls/7/comments -F body=@d.md -f path=src/Price.java"}),
            ("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -f event=APPROVE"}),                 # step 6
            ("Bash", {"command": "gh api repos/acme/api/issues/7/comments -F body=@note.md"}),
            ("Bash", {"command": "rm /x/status"}),
            ("Bash", {"command": "'/x/bin/review-status.py' --final acme/api 7 1 /x/status /x/s"}),
        ], {2: 4, 3: 6, 4: 11, 5: 13, 6: 15}

    def counts(self, status, session):
        """{step number: its action count} the card shows, of the log a pass kept."""
        from reviews import actions, api as reviews
        return actions.counts(reviews.final_steps(status, session + ".jsonl")[0])

    def tables(self, status, session):
        """{step title: [(what it did, why, ×)]}: the card's rows (actions.card_did()) of the log a pass kept."""
        from reviews import actions, api as reviews
        steps, _ = reviews.final_steps(status, session + ".jsonl")
        found = {}
        for step, what, why, count in actions.card_did(steps):
            found.setdefault(f"{[name for name, _ in reviews.REVIEW_STEPS].index(step) + 1}. {step}", []).append(
                (what, why, count))
        return found

    def test_the_finished_body_is_one_line_and_the_stepper_with_no_action_log(self):
        session, status = self.pass_log(*self.calls())
        body = status_body(status, session, final=True)
        first, stepper = body.split("\n\n")
        self.assertRegex(first, r"^\*\*Reviewed\*\* · finished \d\d:\d\d UTC[^\n]*$")
        self.assertTrue(stepper.startswith("$`\\begin{array}{llllll}"), stepper)
        self.assertEqual(stepper.count("\\color{#2da44e}{\\rule{72px}{6px}}"), 6, "every step done: all green")
        self.assertNotIn("What the review did", body, "the actions are on the card, not on the PR")
        self.assertNotIn("<details", body, "no questions written: no fold")
        tables = self.tables(status, session)
        self.assertEqual(list(tables), ["1. Lock", "2. Ticket", "3. Code", "4. Find", "5. Comments", "6. Verdict"])
        self.assertEqual(sum(n for rows in tables.values() for _, _, n in rows), 19)
        self.assertEqual(tables["1. Lock"], [("read PR 7 gate fields", "", 1),
                                             ("pr-watch bookkeeping (setup, claim, lock)", BOOK_WHY, 3)])
        self.assertEqual(tables["2. Ticket"], [("read the ticket ABC-12", TICKET_WHY, 1),
                                               ("pr-watch bookkeeping (status)", BOOK_WHY, 1)])
        self.assertEqual(tables["3. Code"][:3], [("read `src/Order.java`", "", 2), ("read `src/Price.java`", "", 1),
                                                 ('searched the code for "cancel|refund<T>"', "", 1)])
        self.assertEqual(tables["3. Code"][3], ("read a local file and a local file", "", 1))
        self.assertEqual(tables["4. Find"], [("a helper agent: checks one finding", "", 1),
                                             ("a helper agent: read the adapters", "", 1)])
        self.assertEqual(tables["5. Comments"], [("post a comment on a line", "", 2)])
        self.assertEqual(tables["6. Verdict"], [("approve the PR", "", 1), ("post the triage note", "", 1),
                                                ("pr-watch bookkeeping (status)", BOOK_WHY, 2)])
        for private in (UNIT_HOME, os.path.basename(UNIT_HOME), "/Users/", self.checkout, "null check"):
            self.assertNotIn(private, json.dumps(tables), "never this Mac's paths or user name, never a finding's text")
        self.assertTrue(prwatch.is_lock(body) and prwatch.is_finished_lock(body))
        parsed = cardread.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["detail"]), (None, ""), "the line's time is no detail")

    def test_the_running_body_keeps_the_stepper_and_no_action_log(self):
        calls, starts = self.calls()
        session, status = self.pass_log(calls[:14], {k: v for k, v in starts.items() if k <= 5})
        with open(status, "w") as out:
            out.write("5 posting comments\n")
        body = status_body(status, session)
        self.assertTrue(body.startswith("**Reviewing** · step 5 of 6 · posting comments\n\n$`"), body)
        self.assertIn("\\color{#0969da}{\\textsf{Comments}}", body, "the step it is on blue")
        self.assertNotIn("What the review did", body, "the actions are on the card, not on the PR")
        self.assertNotIn("<details", body, "no questions written: no fold")
        parsed = cardread.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["name"], parsed["detail"]), (5, "Comments", "posting comments"))
        self.assertRegex(parsed["updated"], r"^\d\d:\d\d$")

    def test_the_reviewing_card_says_what_the_lock_says(self):
        """The maintainer: "not showing same steps in sync with github lock progress". The card reads the files the
        lock is made of: step, name, detail, waiting, and the running step's action count the lock shows."""
        import background
        state, name = self.folder, "pr-watch-api-7"
        self.folder = os.path.join(state, "background", name)     # where a background pass keeps its status file
        os.makedirs(self.folder)
        calls, starts = self.calls()
        session, status = self.pass_log(calls[:14], {k: v for k, v in starts.items() if k <= 5})
        config = {"state_dir": state}
        with open(status, "w") as out:
            out.write("5 posting comments, 1 of 2\nthe architecture check\n")
        self.assertIsNone(background.progress(config, name)["actions"], "no count before the lock shows one")
        body = status_body(status, session)
        lock, card = cardread.parse_lock(body), background.progress(config, name)
        same = ("step", "of", "name", "detail", "waiting")
        self.assertEqual({key: card[key] for key in same}, {key: lock[key] for key in same})
        self.assertEqual(card["name"], "Comments")
        self.assertEqual(card["actions"], 1, "the running step's count: the loop saved what it shows")
        with open(status, "w") as out:
            out.write("6 posting the verdict\n")
        card = background.progress(config, name)
        self.assertEqual((card["step"], card["name"], card["detail"], card["waiting"], card["actions"]),
                         (6, "Verdict", "posting the verdict", None, None), "a new step: no count until the lock has one")
        self.assertIsNone(background.progress(config, "pr-watch-web-1"), "no status file: nothing to show")
        for steps in ("", '{"log": null, "shown": null}', '{"shown": [3]}', '{"shown": {"step": 6, "actions": "7"}}'):
            with open(status + ".steps.json", "w") as out:                 # half written, or not ours
                out.write(steps)
            self.assertEqual(background.progress(config, name)["actions"], None, steps)
        open(status, "w").close()                                          # the session rewrites it
        self.assertIsNone(background.progress(config, name), "an empty status file: the lock stays as it is")
        with open(status, "wb") as out:
            out.write(b"4 \xff\xfe broken\n")
        self.assertIsNone(background.progress(config, name))
        with open(os.path.join(state, "background", "sessions.json"), "w") as out:
            json.dump({name: {"name": name, "repo": "api", "pr": 7, "session": "s", "limit": 30, "stay": 30,
                              "startedAt": stamp(1)}}, out)
        with mock.patch.object(prwatch, "live_claims", return_value={}):
            self.assertEqual(background.listing(dict(config, repos=[], auto_review={}))["running"], ["api#7"],
                             "a status file it cannot read never hides the pass")

    def test_a_skipped_step_says_why_from_the_first_status_and_the_finished_line_counts_it(self):
        """A PR that names no ticket: its Ticket step is skipped from the start (start-pass, bin/cards/ticketkey.py), grey
        in the stepper with why on the running lock's line, "no ticket" on the card; the finished line counts the
        skipped steps, grey in its stepper (the maintainer: the lock said "reading the ticket" for a PR with no ticket;
        2026-10-12, mockup A6b: a skipped step looks like one to come, the words say why)."""
        import background
        from reviews import api as reviews
        from cards import ticketkey
        state, name = self.folder, "pr-watch-api-7"
        self.folder = os.path.join(state, "background", name)
        os.makedirs(self.folder)
        calls, starts = self.calls()
        starts = {3: starts[3], 4: starts[4], 6: starts[6]}            # no Ticket step, no Comments step
        session, status = self.pass_log(calls[:4] + calls[6:13] + calls[15:], {3: 4, 4: 9, 6: 11})
        reviews.begin_status(status, ticketkey.skips(ticketkey.find("readme-typo", "Fix a typo", "UTF-8 only")))
        with open(status) as source:
            self.assertEqual(source.read(), "3 reading the code\n")
        none = "no ticket named in the branch, title or description"
        self.assertEqual(reviews.skipped_steps(status), {2: {"short": "no ticket", "why": none}})
        body = status_body(status, session)
        self.assertTrue(body.startswith("**Reviewing** · step 3 of 6 · reading the code · Ticket skipped: no "
                                        "ticket\n"), body[:200])
        self.assertIn("\\color{#8c959f}{\\rule{72px}{6px}} & \\color{#0969da}{\\rule{72px}{6px}}", body,
                      "Ticket grey as one to come, Code blue")
        card = background.progress({"state_dir": state}, name)
        self.assertEqual((card["step"], card["name"], card["detail"]), (3, "Code", "no ticket · reading the code"))
        with open(status, "w") as out:
            out.write("2 reading the description\n")                  # the session wrote 2 all the same
        self.assertEqual(reviews.read_status(status)[0], 3, "a skipped step is never the one it is on")
        self.assertIn("**Reviewing** · step 3 of 6", status_body(status, session))
        with open(status, "w") as out:
            out.write("6 posting the verdict\n")
        self.posted_nothing(status)
        final = status_body(status, session, final=True)
        self.assertTrue(final.startswith("**Reviewed** · nothing to fix · 2 steps skipped · finished "), final)
        self.assertIn("\\color{#8c959f}{\\textsf{Ticket}}", final)
        self.assertIn("\\color{#8c959f}{\\textsf{Comments}}", final)
        self.assertEqual(final.count("\\color{#2da44e}{\\rule{72px}{6px}}"), 4)
        self.assertEqual(self.counts(status, session)[1], 4, "the lock step, before the loop began")

    def test_the_reviewing_card_lists_the_six_steps_with_the_counts_and_rows_the_lock_shows(self):
        """Item: "A reviewing card shows the review's steps and what it did, live, as the GitHub status does". The loop
        saves each step's count and the rows of "What the review did"; the card lists the six steps (done, the current
        one working, waiting) with the lock's counts, and the same rows, which add up to them."""
        import background
        state, name = self.folder, "pr-watch-api-7"
        self.folder = os.path.join(state, "background", name)
        os.makedirs(self.folder)
        calls, starts = self.calls()
        session, status = self.pass_log(calls[:14], {k: v for k, v in starts.items() if k <= 5})
        with open(status, "w") as out:
            out.write("5 posting comments, 1 of 2\n")
        status_body(status, session)                       # the loop saves what the card shows
        card = background.progress({"state_dir": state}, name)
        self.assertEqual([(step["name"], step["state"]) for step in card["steps"]],
                         [("Lock", "done"), ("Ticket", "done"), ("Code", "done"), ("Find", "done"),
                          ("Comments", "working"), ("Verdict", "waiting")])
        lock = {title.split(". ")[1]: sum(count for _, _, count in rows) for title, rows in self.tables(status, session).items()}
        self.assertEqual(lock, {"Lock": 4, "Ticket": 2, "Code": 5, "Find": 2, "Comments": 1})
        self.assertEqual({step["name"]: step["actions"] for step in card["steps"] if step["actions"] is not None}, lock,
                         "each step's count is the rows'")
        self.assertEqual(card["steps"][4]["actions"], card["actions"], "the running step's count is the line's")
        self.assertIsNone(card["steps"][5]["actions"], "a waiting step has no count")
        self.assertEqual(card["steps"][1]["what"], "reads the story and its acceptance criteria")
        added = {}
        for step, _, _, count in card["did"]:
            added[step] = added.get(step, 0) + count
        self.assertEqual(added, lock, "the rows add up to each step's count")
        self.assertIn(["Ticket", "read the ticket ABC-12", TICKET_WHY, 1], card["did"])

    def test_the_finished_card_folds_to_one_line_and_each_skipped_step_says_why(self):
        """Item: when the review ends the list folds to one line, "Reviewed · 4 steps done, 2 skipped"; a skipped step
        says why (the pass's own reason in full, else what a step never entered means). --final keeps it for the card
        also with no lock to update ("-": a private review, a lock already off); a dry run keeps nothing."""
        from reviews import api as reviews
        from cards import ticketkey
        calls, _ = self.calls()
        session, status = self.pass_log(calls[:4] + calls[6:13] + calls[15:], {3: 4, 4: 9, 6: 11})
        reviews.begin_status(status, ticketkey.skips(None))
        with open(status, "w") as out:
            out.write("6 posting the verdict\n")
        self.posted_nothing(status)
        status_body(status, session, final=True)
        self.assertIsNone(reviews.pass_reviewed(status), "a dry run keeps nothing")
        ended = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), "--final",
                                "github.com/acme/api", "7", "-", status, session], capture_output=True, text=True)
        self.assertEqual(ended.returncode, 0, ended.stderr)
        self.assertIn("no lock to update", ended.stdout)
        done = reviews.pass_reviewed(status)
        self.assertEqual(done["title"], "4 steps done, 2 skipped")
        self.assertEqual([(step["name"], step["state"], step["why"]) for step in done["steps"]], [
            ("Lock", "done", None), ("Ticket", "skipped", "no ticket named in the branch, title or description"),
            ("Code", "done", None), ("Find", "done", None), ("Comments", "skipped", "nothing posted"),
            ("Verdict", "done", None)])
        self.assertEqual([step["actions"] for step in done["steps"]], [4, None, 5, 2, None, 4],
                         "the lock step's count too, from before the loop began")
        self.assertEqual(sum(row[3] for row in done["did"]), 15, "the rows add up to the pass's actions")
        self.assertTrue(done["did"] and all(len(row) == 5 for row in done["did"]),
                        "every row with its kind, for What it did's panel (bin/reviews/actions.py finished_did())")

    def test_an_earlier_pass_in_the_same_session_is_not_counted(self):
        """A session a person opened may review one PR after another: step 1 begins after the last pass's end."""
        before = [("Read", {"file_path": os.path.join(self.checkout, "before.java")}),
                  ("Bash", {"command": "'/x/bin/watch-prs.py' release api 6 s1"}),
                  ("Bash", {"command": "mvn test", "description": "Run my own tests for the salary fix"})]
        calls, starts = self.calls()
        session, status = self.pass_log(calls, starts, before=before)
        counts = self.counts(status, session)
        self.assertEqual((sum(counts.values()), counts[1]), (19, 4))
        tables = json.dumps(self.tables(status, session))
        for other in ("before.java", "salary"):
            self.assertNotIn(other, tables, "the person's own work before the pass is not the review's")

    def test_a_pass_that_starts_and_ends_in_one_call_each(self):
        """start-pass and end-pass (watch-prs.py): one bookkeeping action at each end; an earlier pass's end-pass
        bounds the next pass, as its release did."""
        before = [("Read", {"file_path": os.path.join(self.checkout, "before.java")}),
                  ("Bash", {"command": "'/x/bin/watch-prs.py' end-pass api 6 s1 abc1234 --verdict approve"})]
        calls = [("Skill", {"skill": "pr-review"}),                                                           # step 1
                 ("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}),
                 ("Read", {"file_path": os.path.join(self.checkout, "src/Order.java")}),                      # step 3
                 ("Bash", {"command": "'/x/bin/watch-prs.py' end-pass api 7 s1 abc1234 --verdict approve "     # step 6
                                      "--note /x/note.md"})]
        session, status = self.pass_log(calls, {2: 2, 3: 2, 6: 3}, before=before)
        tables = self.tables(status, session)
        self.assertEqual(tables["1. Lock"], [("pr-watch bookkeeping (session, start of pass)", BOOK_WHY, 2)])
        self.assertEqual(tables["6. Verdict"], [("pr-watch bookkeeping (end of pass)", BOOK_WHY, 1)])
        self.assertNotIn("before.java", json.dumps(tables))

    def test_what_could_mislead_on_the_pr_is_written_plainly(self):
        """A command's description that names a finding, a GraphQL read (a "query" field is no post), a search for
        an annotation (no @mention) and a pattern with a backslash and a pipe (no extra column)."""
        calls = [("Bash", {"command": "'/x/bin/config.sh' me"}),
                 ("Bash", {"command": "'/x/bin/watch-prs.py' claim api 7 abc s1"}),
                 ("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -f event=REQUEST_CHANGES -f body=x"}),
                 ("Bash", {"command": "gh pr diff 7", "description": "Confirm mapper ignores archived flag (finding 2)"}),
                 ("Bash", {"command": "gh api graphql -f query='query { repository { pullRequest { reviewThreads } } }'",
                           "description": "Read the review threads"}),
                 ("Bash", {"command": "gh api graphql -f query='mutation { resolveReviewThread }' -f id=PRRT_1"}),
                 ("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -X GET -f per_page=100",
                           "description": "List the reviews"}),
                 ("Grep", {"pattern": "@Transactional", "path": self.checkout}),
                 ("Grep", {"pattern": "a\\|b", "path": self.checkout})]
        session, status = self.pass_log(calls, {2: 3})
        rows = self.tables(status, session)["2. Ticket"]
        self.assertEqual(rows, [("checked a finding", "", 1), ("read the review threads", "", 1),
                                ("resolve a thread", "", 1), ("list the reviews", "", 1),
                                ('searched the code for "@Transactional"', "", 1),
                                ('searched the code for "a\\|b"', "", 1)])

    def test_every_row_says_why(self):
        """"<what> — to <why>" (or " - to ") fills the Why column: what the review wanted to know, never a verdict;
        repeats merge per what and why; an older description without a why leaves the cell empty. The
        maintainer: "it would be nice to see why the agent is performing these actions"."""
        changed = "Read the PR's changed files — to see what the PR touches"
        calls = [("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}),
                 ("Read", {"file_path": os.path.join(UNIT_HOME, "tickets", "api", "ABC-1", "ABC-12.xml")}),
                 ("Bash", {"command": "gh pr view 7 --json files", "description": changed}),
                 ("Bash", {"command": "gh pr view 7 --json files", "description": changed}),
                 ("Bash", {"command": "gh pr view 7 --json files",
                           "description": "Read the PR's changed files – to see how big it is"}),
                 ("Bash", {"command": "cat a", "description": "Read the error handler — to see if errors are broken"}),
                 ("Bash", {"command": "cat b", "description": "Read the mapper — to verify finding 2"}),
                 ("Bash", {"command": "cat c", "description": "Read the price rules - to see how prices round"}),
                 ("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -X GET", "description": "List the reviews"}),
                 ("Agent", {"description": "Read the adapters — to see how events are sent"}),
                 ("Read", {"file_path": os.path.join(self.checkout, "src/Order.java")}),
                 ("Grep", {"pattern": "cancel", "path": self.checkout})]
        session, status = self.pass_log(calls, {2: 1})
        tables = self.tables(status, session)
        self.assertEqual(tables["2. Ticket"], [("read the ticket ABC-12", TICKET_WHY, 1),
                                               ("read the PR's changed files", "to see what the PR touches", 2),
                                               ("read the PR's changed files", "to see how big it is", 1),
                                               ("read the error handler", "", 1), ("checked a finding", "", 1),
                                               ("read the price rules", "to see how prices round", 1),
                                               ("list the reviews", "", 1),
                                               ("a helper agent: read the adapters", "to see how events are sent", 1),
                                               ("read `src/Order.java`", "", 1), ('searched the code for "cancel"', "", 1)])
        self.assertEqual(tables["1. Lock"], [("pr-watch bookkeeping (start of pass)", BOOK_WHY, 1)])
        self.assertEqual(sum(n for _, _, n in tables["2. Ticket"]), 11, "the × still adds up")
        self.assertNotIn("broken", json.dumps(tables))
        self.assertNotIn("mapper", json.dumps(tables), "a finding check shows no subject either")

    def test_a_call_the_why_hook_refused_never_ran_and_is_not_counted(self):
        """The session's hook (background.py why) refuses a description without a why; the session asks again with
        one. Only the call that ran is a row, and only it counts."""
        from reviews import api as reviews
        calls = [("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}),
                 ("Bash", {"command": "gh pr diff 7", "description": "Read the diff"}),
                 ("Bash", {"command": "gh pr diff 7", "description": "Read the diff — to see what changed"})]
        session, status = self.pass_log(calls, {2: 1})
        with open(session + ".jsonl", "a") as log:
            log.write(json.dumps({"type": "user", "message": {"content": [{
                "type": "tool_result", "tool_use_id": "toolu_1", "is_error": True,
                "content": f"PreToolUse:Bash hook error: [hook]: {reviews.WHY_REFUSED}"}]}}) + "\n")
        self.assertEqual(self.tables(status, session)["2. Ticket"], [("read the diff", "to see what changed", 1)])
        self.assertEqual(self.counts(status, session)[2], 1, "the card's count")

    def test_a_command_nothing_describes_is_no_row_and_not_counted(self):
        """A command with no description and no known pattern said only "ran a command". The maintainer: "no command
        given, no reason given, then what's the informational value?" It is left out, as a refused call; every row
        with words stays."""
        calls = [("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}),
                 ("Bash", {"command": "ls src"}),
                 ("Bash", {"command": "cat a", "description": "Read the handler — to see the codes"})]
        session, status = self.pass_log(calls, {2: 1})
        self.assertEqual(self.tables(status, session)["2. Ticket"], [("read the handler", "to see the codes", 1)])
        self.assertEqual(self.counts(status, session)[2], 1, "the card's count")
        self.assertNotIn("ran a command", json.dumps(self.tables(status, session)))

    def test_a_step_of_only_commands_nothing_describes_shows_as_an_empty_step(self):
        """Its rows gone, a step reads as one with no calls at all: no rows, done in the stepper. Beside
        bookkeeping, only the bookkeeping row is left."""
        start = ("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"})
        bare = [("Bash", {"command": "ls src"}), ("Bash", {"command": "wc -l a b"})]
        status_file = ("Bash", {"command": "rm /x/status"})
        handler = ("Bash", {"command": "cat a", "description": "Read the handler — to see the codes"})
        session, status = self.pass_log([start, *bare, status_file, *bare, handler], {2: 1, 3: 4, 4: 6})
        body = status_body(status, session, final=True)
        tables = self.tables(status, session)
        self.assertEqual(tables["2. Ticket"], [("pr-watch bookkeeping (status)", BOOK_WHY, 1)])
        self.assertNotIn("3. Code", tables, "no rows: no table")
        self.assertEqual(tables["4. Find"], [("read the handler", "to see the codes", 1)])
        session, status = self.pass_log([start, status_file, handler], {2: 1, 3: 2, 4: 2})
        empty = status_body(status, session, final=True)
        self.assertNotIn("3. Code", self.tables(status, session))
        self.assertEqual(body.split("\n", 1)[1], empty.split("\n", 1)[1], "as a step the review never called in")

    def test_without_saved_step_starts_no_counts_are_made_up(self):
        """The loop never saved where each step began (or saved it for another log): the steps say "done", with no
        count, and no list; the session's own --final in the log is no earlier pass."""
        calls, _ = self.calls()
        session, status = self.pass_log(calls, {})
        os.remove(status + ".steps.json")
        body = status_body(status, session, final=True)
        self.assertTrue(body.startswith("**Reviewed** · finished "), body)
        self.assertNotIn("action", body)
        self.assertEqual(body.count("\\color{#2da44e}{\\rule{72px}{6px}}"), 6, "every step done, with no count")

    def test_a_long_pass_leaves_the_lock_small_and_cuts_the_cards_rows(self):
        calls = [("Read", {"file_path": f"/nowhere/{n}"}) for n in range(3)]
        session, status = self.pass_log(calls, {2: 3})
        with open(session + ".jsonl", "a") as log:
            for n in range(4000):
                block = {"type": "tool_use", "id": f"many_{n}", "name": "Read",
                         "input": {"file_path": os.path.join(self.checkout, "src", f"{'deep/' * 12}File{n}.java")}}
                log.write(json.dumps({"type": "assistant", "cwd": self.checkout, "message": {"content": [block]}}) + "\n")
        body = status_body(status, session, final=True)
        self.assertLess(len(body), 2000, "the actions are not on the PR")
        rows = self.tables(status, session)["2. Ticket"]
        self.assertLessEqual(len(rows), 15)
        self.assertEqual(rows[-1][0], f"and {4000 - len(rows) + 1} more")
        self.assertEqual(sum(n for _, _, n in rows), 4000, "the × still adds up")

    def test_the_finished_lock_of_an_older_body_is_read_too(self):
        new = "### \U0001F7E2 reviewed: 4 steps done, 2 skipped · Finished 18:59 UTC (21:59 GMT+3)\n\n<details>…"
        for body, detail in ((FINISHED, "all 6 steps done"), (new, "4 steps done, 2 skipped")):
            self.assertEqual(cardread.parse_lock(body)["detail"], detail)
            self.assertTrue(prwatch.is_finished_lock(body))
        self.assertFalse(prwatch.is_finished_lock("### \U0001F7E1 reviewing: step 2 of 6, Ticket"))
        self.assertFalse(prwatch.is_finished_lock("I reviewed: the footer breaks."))


class TicketKey(unittest.TestCase):
    """Which ticket a PR names (bin/cards/ticketkey.py): a Jira key in its branch, title or description, the team's own
    first; none: the review has no ticket to read."""

    def test_the_team_s_key_first_in_any_case_then_any_jira_key(self):
        from cards import ticketkey
        named = ticketkey.find
        self.assertEqual(ticketkey.team_key("ABC-Owls"), "ABC")
        self.assertIsNone(ticketkey.team_key(" Owls "), "a team name with no key in it")
        self.assertIsNone(ticketkey.team_key("Platform team"))
        self.assertIsNone(ticketkey.team_key(""))
        self.assertEqual(named("feature/abc-3894-spread", "Spread replicas", "", "ABC-Owls"), ("ABC-3894", "branch"),
                         "a key only in the branch counts, lower case too")
        self.assertEqual(named("fix", "OPS-7: spread replicas (ABC-12)", "", "ABC-Owls"), ("ABC-12", "title"),
                         "the team's own key before another")
        self.assertEqual(named("fix", "Spread replicas", "Story: OPS-7", "ABC-Owls"), ("OPS-7", "description"))
        self.assertEqual(named("feature/ops-12-fix", "Spread replicas", ""), ("OPS-12", "branch"),
                         "a lower-case key where a part of the branch starts, with no team set")
        self.assertEqual(named("ops-12", "Spread replicas", "", "ABC-Owls"), ("OPS-12", "branch"))
        for branch in ("renovate/node-18.x", "fix-2-typo", "release-1.4", "hotfix/java-21", "spread-replicas-2"):
            self.assertIsNone(named(branch, "Spread replicas", ""), branch)
        self.assertIsNone(named("fix/chart", "fix(chart): spread replicas across nodes; upgrade to JDK-21 (JEP-444)",
                                "UTF-8 output, SHA-256 sums, RFC-7231, CVE-2024-1234, GHSA-4374-p667-p6c8, GH-123, PR-12. "
                                "ABC-12x is no key.", ""), "ids of other things")
        self.assertEqual(named(None, None, None), None)
        self.assertEqual(ticketkey.in_pr({"jira_team": "ABC-Owls"}, {"headRefName": "x/abc-9", "title": "t", "body": None}),
                         ("ABC-9", "branch"))
        self.assertEqual(ticketkey.ticket_line(("ABC-9", "branch")), "ticket: ABC-9 (named in the branch)")
        self.assertEqual((ticketkey.skips(("ABC-9", "branch")), list(ticketkey.skips(None))), ({}, ["Ticket"]))

    def test_a_branch_and_a_title_naming_different_tickets_are_both_named(self):
        """Seen on team-repo PR 131: the branch named API-3011, the title API-3013; the line named only the first."""
        from cards import ticketkey
        config = {"jira_team": "API-Owls"}
        pr = {"headRefName": "feature/API-3011-x", "title": "API-3013 add a test", "body": None}
        ticket = ticketkey.in_pr(config, pr)
        self.assertEqual(ticket, ("API-3011", "branch"), "the key kept for the card stays the branch's")
        other = ticketkey.other_in_pr(config, pr, ticket)
        self.assertEqual(other, ("API-3013", "title"))
        self.assertEqual(ticketkey.ticket_line(ticket, other=other),
                         "ticket: API-3011 (named in the branch); the title names API-3013: read both and say in the "
                         "review which one the change serves")
        same = dict(pr, title="API-3011 add a test")
        self.assertIsNone(ticketkey.other_in_pr(config, same, ticket))
        self.assertIsNone(ticketkey.other_in_pr(config, dict(pr, title="add a test"), ticket))
        self.assertIsNone(ticketkey.other_in_pr(config, pr, None))
        self.assertEqual(ticketkey.ticket_line(ticket, other=None), "ticket: API-3011 (named in the branch)")

    def test_the_sessions_prompts_say_what_to_do_without_a_ticket(self):
        import background
        import selfreview
        self.assertIn('Its "ticket" line names the PR\'s ticket; with none there is no ticket to read: review the PR '
                      "against its description.", background.PROMPT)
        self.assertIn("(it prints the head, the base, the ticket, the earlier findings and the file to write). With no "
                      "ticket named there is no ticket to read: review the PR against its description.",
                      selfreview.prompt({"state_dir": "/s"}, {"name": "api", "repo": "acme/api", "host": "github.com"},
                                        5, "s1", "pr-watch-api-5", 30, 30, "/h"))


class Turns(unittest.TestCase):
    def pr(self, **kw):
        base = {"number": 1, "author": "james", "defaultBranch": "main", "base": "main", "ci": {"state": "green"},
                "mergeable": "MERGEABLE", "draft": False}
        base.update(kw)
        return base

    def test_turn_order(self):
        self.assertEqual(server.turn_of(self.pr(liveLock=True, waitingForReview="pushed a -> b")), "reviewing")
        self.assertEqual(server.turn_of(self.pr(waitingForReview="new PR by x: t")), "me")
        self.assertEqual(server.turn_of(self.pr(draft=True)), "done")
        self.assertEqual(server.turn_of(self.pr(reviewDecision="APPROVED")), "done")
        self.assertEqual(server.turn_of(self.pr(reviewDecision="APPROVED", mergeable="CONFLICTING")), "author")
        self.assertEqual(server.turn_of(self.pr(staleMain={"state": "red"})), "author")
        self.assertEqual(server.turn_of(self.pr()), "author")

    def test_a_pr_in_the_review_queue_is_queued_from_any_band(self):
        """The maintainer, 2026-10-22: Queued is its own band, apart from Your turn."""
        queued = {"why": "auto", "place": 1}
        for name, more in (("new", {"waitingForReview": "new PR by x: t"}),
                           ("ready", {"readyAt": stamp(5), "level": "full"}),
                           ("approved", {"reviewDecision": "APPROVED"}),
                           ("changes requested", {"changesRequested": True})):
            with self.subTest(name):
                self.assertEqual(server.turn_of(self.pr(queued=queued, **more)), "queued")
        self.assertEqual(server.turn_of(self.pr(queued=queued, liveLock=True)), "reviewing")
        self.assertEqual(server.turn_of(self.pr(queued=queued, draft=True)), "done")
        self.assertEqual(server.turn_of(self.pr(queued=queued, level="none")), "skipped")
        news = self.pr(queued=queued, waitingForReview="new PR by x: t", authorName="X")
        self.assertEqual(server.reason_of(news, "queued"), "New PR by X")
        self.assertEqual(server.reason_of(self.pr(queued=queued, changesRequested=True, changesBy=["lena"]), "queued"),
                         "Author must fix: changes requested by lena")

    def test_the_review_maps_now_is_the_cards_band(self):
        """The map's Now and the card's band come from the same facts: one card per open state."""
        queued = {"why": "auto", "place": 1}
        for state, card in (("Draft", self.pr(draft=True)), ("Queued", self.pr(queued=queued)),
                            ("Your turn", self.pr(waitingForReview="new PR by x: t")),
                            ("Reviewing now", self.pr(liveLock=True)),
                            ("Ready for your approval", self.pr(readyAt=stamp(5), level="full")),
                            ("Author's turn", self.pr()), ("Approved", self.pr(reviewDecision="APPROVED")),
                            ("Reviewed, nothing open", self.pr(commentsClean=stamp(5))),
                            ("Not reviewed", self.pr(level="none"))):
            with self.subTest(state):
                self.assertEqual(reviewmap.state_of(dict(card, turn=server.turn_of(card))), state)

    def test_a_comments_only_pass_with_nothing_open_is_quiet(self):
        clean = self.pr(commentsClean=stamp(5))
        self.assertEqual(server.turn_of(clean), "done")
        self.assertEqual(server.reason_of(clean, "done"), "Reviewed · comments only · nothing open")
        for name, more in (("open comment", {"myOpenThreads": 1}), ("red ci", {"ci": {"state": "red"}}),
                           ("conflict", {"mergeable": "CONFLICTING"})):
            with self.subTest(name):
                self.assertEqual(server.turn_of(dict(clean, **more)), "author")
        self.assertEqual(server.turn_of(self.pr()), "author")
        self.assertEqual(server.reason_of(self.pr(), "author"), "Nothing new since your last look")
        self.assertEqual(server.reason_of(self.pr(commentsClean=stamp(5), reviewDecision="APPROVED"), "done"), "Approved")

    def test_approved_by_someone_else_with_your_comment_open_is_the_authors_turn(self):
        """Seen: a PR another reviewer approved sat in Quiet while your comment on it was still open."""
        card = self.pr(reviewDecision="APPROVED", myOpenThreads=1)
        self.assertEqual(server.turn_of(card), "author")
        self.assertEqual(server.reason_of(card, "author"), "Approved by others · your comment is open")
        self.assertEqual(server.reason_of(self.pr(myOpenThreads=2), "author"), "your 2 comments are open")
        self.assertEqual(server.turn_of(self.pr(reviewDecision="APPROVED", myOpenThreads=0)), "done")

    def test_the_open_comments_come_from_the_last_pass_mark(self):
        folder = temp_folder(self)
        os.makedirs(os.path.join(folder, "review"))
        with open(os.path.join(folder, "review", "api.json"), "w") as out:
            json.dump({"143": {"head": "abc", "threads": {"open": 1, "resolved": []}}, "142": {"head": "def"}}, out)
        saved = server.WATCH_DIR
        try:
            server.WATCH_DIR = folder
            self.assertEqual(server.my_open_threads("api"), {143: 1, 142: 0})
            self.assertEqual(server.my_open_threads("web"), {})
        finally:
            server.WATCH_DIR = saved

    def test_a_background_pass_is_reviewing_before_its_lock(self):
        running, done = {"phase": "reviewing", "startedAt": stamp(1)}, {"phase": "open"}
        self.assertEqual(server.turn_of(self.pr(background=running, waitingForReview="new PR by x: t")), "reviewing")
        self.assertEqual(server.reason_of(self.pr(background=running), "reviewing"), "Starting in the background")
        self.assertEqual(server.turn_of(self.pr(background=done)), "author", "a finished pass: the PR's own turn")

    def test_a_pass_run_here_shows_its_status_file_ahead_of_the_lock(self):
        github = {"step": 2, "of": 6, "name": "Ticket", "detail": "reading the ticket", "waiting": None,
                  "changedAt": stamp(4), "url": "https://github.com/acme/web/pull/1#pullrequestreview-5"}
        progress = {"step": 4, "of": 6, "name": "Find", "detail": "looking for problems", "waiting": "the build",
                    "actions": 15, "changedAt": stamp(0)}
        running = {"phase": "reviewing", "startedAt": stamp(9), "progress": progress}
        card = server.with_progress(self.pr(liveLock=True, lock=github, background=running))
        self.assertEqual(server.reason_of(card, server.turn_of(card)), "Reviewing · step 4 of 6 · Find")
        self.assertEqual({key: card["lock"][key] for key in progress}, progress)
        self.assertEqual((card["lock"]["url"], card["lock"]["state"]), (github["url"], "ok"))
        early = server.with_progress(self.pr(background=running, waitingForReview="new PR by james: t"))
        self.assertEqual(server.reason_of(early, server.turn_of(early)), "Reviewing · step 4 of 6 · Find",
                         "before its lock shows on GitHub")
        stale = server.with_progress(self.pr(lock=github, background=dict(running, progress=dict(
            progress, changedAt=stamp(8)))))
        self.assertEqual(stale["lock"]["changedAt"], github["changedAt"], "the later of the two")
        by_hand = self.pr(liveLock=True, lock=github)             # a pass run by hand: no session of the watcher
        self.assertIs(server.with_progress(by_hand), by_hand)
        self.assertEqual(server.reason_of(by_hand, "reviewing"), "Reviewing · step 2 of 6 · Ticket")
        ended = self.pr(lock=github, background={"phase": "open", "progress": None})
        self.assertIs(server.with_progress(ended), ended)

    def test_reasons_are_one_plain_sentence(self):
        said = lambda **kw: server.reason_of(self.pr(**kw), server.turn_of(self.pr(**kw)))
        self.assertEqual(said(waitingForReview="new replies or reviews from james"), "james replied")
        self.assertEqual(said(waitingForReview="pushed abc -> def"), "james pushed new commits")
        self.assertEqual(said(waitingForReview="lena resolved your comment on src/app.py"),
                         "lena resolved your comment on src/app.py")
        self.assertEqual(said(waitingForReview="lena, mia resolved 3 of your comments"),
                         "lena, mia resolved 3 of your comments")
        self.assertEqual(said(staleMain={"state": "red"}), "Author must update the branch")
        self.assertEqual(said(staleMain={"state": "red"}, ci={"state": "red"}), "Author must update the branch",
                         "an update runs the checks again anyway")
        self.assertEqual(said(changesRequested=True, changesBy=["anna"]), "Author must fix: changes requested by anna")
        red = lambda *names: {"state": "red", "failing": [{"name": n, "required": True} for n in names]
                              + [{"name": "labeler", "required": False}]}
        self.assertEqual(said(ci=red("test")), "Author must fix: test red", "named, never the amber one")
        self.assertEqual(said(ci=red("test", "lint", "build", "e2e", "scan")),
                         "Author must fix: test, lint, build and 2 more red")
        self.assertEqual(said(draft=True), "Draft")


class CheckPills(unittest.TestCase):
    """A check's pill is red when GitHub requires it, amber when not; only a red one makes Author must fix. The
    maintainer: "CI red should ignore PR size labeler, its non blocking", "we can display all the checks that fail,
    even those non required, but with another color, not red"."""

    def run_of(self, name, required=True, status="COMPLETED", conclusion="SUCCESS"):
        return {"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion,
                "detailsUrl": f"https://x/runs/{name}", "isRequired": required, "completedAt": "2026-01-01T09:00:00Z"}

    def test_a_failing_check_not_required_is_amber_and_holds_nothing(self):
        ci = cardread.ci_of([self.run_of("PR Size Labeler", required=False, conclusion="FAILURE"), self.run_of("test")])
        self.assertEqual((ci["state"], [(c["name"], c["required"], c["url"]) for c in ci["failing"]]),
                         ("amber", [("PR Size Labeler", False, "https://x/runs/PR Size Labeler")]))
        pr = {"ci": ci, "reviewDecision": "APPROVED"}
        self.assertEqual(server.turn_of(pr), "done", "approved stays approved")
        self.assertEqual(server.turn_of({"ci": ci, "readyAt": "2026-01-01T09:00:00Z"}), "ready")

    def test_a_required_one_red_wins_over_running_and_comes_first(self):
        ci = cardread.ci_of([self.run_of("labeler", required=False, conclusion="FAILURE"),
                           self.run_of("deploy", status="IN_PROGRESS", conclusion=None),
                           self.run_of("test", conclusion="TIMED_OUT")])
        self.assertEqual((ci["state"], ci["running"], [c["name"] for c in ci["failing"]]), ("red", 1, ["test", "labeler"]))
        pr = {"ci": ci}
        self.assertEqual(server.reason_of(pr, server.turn_of(pr)), "Author must fix: test red")

    def test_a_commit_status_counts_as_a_check(self):
        status = {"__typename": "StatusContext", "context": "ci/jenkins", "state": "ERROR", "isRequired": True,
                  "targetUrl": "https://jenkins/1", "createdAt": "2026-01-01T08:00:00Z"}
        ci = cardread.ci_of([status, dict(status, context="docs", state="PENDING", isRequired=False)])
        self.assertEqual((ci["state"], ci["failing"], ci["running"]),
                         ("red", [{"name": "ci/jenkins", "required": True, "url": "https://jenkins/1",
                                   "at": "2026-01-01T08:00:00Z"}], 1))
        self.assertEqual(cardread.ci_of([])["state"], "none")
        self.assertEqual(cardread.ci_of([self.run_of("skipped", conclusion="SKIPPED")])["state"], "green")

    def test_each_running_check_keeps_its_name_its_start_and_whether_required(self):
        """The maintainer (2026-10-08), on #89: "all looks green and auto merge is on, but not merged": its required
        test ran and the card kept only a count. Each one that runs is kept, the oldest first, and the ones passed."""
        running = lambda name, at, **more: dict(self.run_of(name, status="IN_PROGRESS", conclusion=None),  # noqa: E731
                                                startedAt=at, **more)
        status = {"__typename": "StatusContext", "context": "ci/jenkins", "state": "PENDING", "isRequired": False,
                  "targetUrl": "https://jenkins/1", "createdAt": "2026-01-01T08:50:00Z"}
        queued = self.run_of("e2e", status="QUEUED", conclusion=None)   # not started: no startedAt
        ci = cardread.ci_of([queued, running("test", "2026-01-01T09:10:00Z"), self.run_of("lint"), self.run_of("build"),
                             running("polaris", "2026-01-01T09:05:00Z"), status])
        self.assertEqual((ci["state"], ci["running"], ci["passed"]), ("running", 4, 2))
        self.assertEqual(ci["runningChecks"], [
            {"name": "ci/jenkins", "required": False, "url": "https://jenkins/1", "since": "2026-01-01T08:50:00Z"},
            {"name": "polaris", "required": True, "url": "https://x/runs/polaris", "since": "2026-01-01T09:05:00Z"},
            {"name": "test", "required": True, "url": "https://x/runs/test", "since": "2026-01-01T09:10:00Z"},
            {"name": "e2e", "required": True, "url": "https://x/runs/e2e", "since": None}], "one not started last")
        self.assertEqual((cardread.ci_of([self.run_of("test")])["runningChecks"], cardread.ci_of([])["passed"]), ([], 0))

    def test_a_run_again_counts_its_newest_run_only(self):
        """A labeler's label starts the workflow again and cancels the first run: both stay listed under the commit."""
        old = dict(self.run_of("test", conclusion="CANCELLED"), startedAt="2026-01-01T09:00:00Z")
        new = dict(self.run_of("test"), startedAt="2026-01-01T09:05:00Z")
        self.assertEqual(cardread.ci_of([old, new])["state"], "green")
        self.assertEqual(cardread.ci_of([new, old])["state"], "green", "whatever the order")
        other = dict(self.run_of("test", conclusion="FAILURE"), checkSuite={"workflowRun": {"workflow": {"name": "e2e"}}})
        self.assertEqual([c["name"] for c in cardread.ci_of([old, new, other])["failing"]], ["test"],
                         "a job of the same name in another workflow is another check")

    def test_approval_skip_checks_defaults_to_an_empty_list(self):
        self.assertEqual(prwatch.expand({})["approval_skip_checks"], [])
        self.assertEqual(prwatch.expand({"approval_skip_checks": None})["approval_skip_checks"], [])

    def test_a_notification_check_is_a_check_like_any_other(self):
        ci = cardread.ci_of([self.run_of("Slack notify", required=False, conclusion="FAILURE")])
        self.assertEqual((ci["state"], [c["name"] for c in ci["failing"]]), ("amber", ["Slack notify"]))


class StaleMain(unittest.TestCase):
    """The repo's own "Stale main" check (a workflow's commit status, or a check run), read with the PR list: a red
    pill and its own reason on the card, never CI red. pr-watch holds no PR any more."""
    RED = {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE",
           "description": "main moved to abc1234; checks ran on def5678: update the branch",
           "targetUrl": "https://github.com/acme/web/actions/runs/9", "createdAt": "2026-10-01T09:40:00Z"}

    def card(self, rollup, **kw):
        base = {"number": 1, "author": "james", "defaultBranch": "main", "base": "main", "ci": {"state": "green"},
                "mergeable": "MERGEABLE", "draft": False, "staleMain": prwatch.stale_main_of(rollup)}
        base.update(kw)
        return base

    def test_a_red_status_is_its_own_pill_and_reason_not_ci_red(self):
        found = prwatch.stale_main_of([{"__typename": "CheckRun", "name": "test", "status": "COMPLETED",
                                       "conclusion": "SUCCESS"}, self.RED])
        self.assertEqual((found["state"], found["at"]), ("red", self.RED["createdAt"]))
        self.assertNotIn("url", found, "the status's link is a run of main: never the card's (the maintainer, 2026-10-07)")
        self.assertIn("update the branch", found["text"])
        card = self.card([self.RED])
        self.assertEqual(server.turn_of(card), "author")
        self.assertEqual(server.reason_of(card, "author"), "Author must update the branch")
        self.assertEqual(recency.last(card), self.RED["createdAt"], "the time Stale main went red")
        self.assertEqual(card["ci"]["state"], "green", "never counted as CI red")
        approved = self.card([self.RED], reviewDecision="APPROVED")
        self.assertEqual(server.turn_of(approved), "author", "approved, but the branch must be updated first")

    def test_a_check_run_of_that_name_any_case_and_its_other_states(self):
        run = {"__typename": "CheckRun", "name": "stale main", "status": "COMPLETED", "conclusion": "FAILURE",
               "detailsUrl": "https://x/runs/1"}
        self.assertEqual(prwatch.stale_main_of([run])["state"], "red")
        self.assertEqual(prwatch.stale_main_of([dict(run, conclusion="SUCCESS")])["state"], "green")
        self.assertEqual(prwatch.stale_main_of([dict(run, status="IN_PROGRESS", conclusion=None)])["state"], "pending")
        self.assertEqual(prwatch.stale_main_of([dict(self.RED, state="SUCCESS")])["state"], "green")
        self.assertEqual(prwatch.stale_main_of([dict(self.RED, state="PENDING")])["state"], "pending")
        self.assertIsNone(prwatch.stale_main_of([dict(self.RED, context="Stale mainline")]))
        self.assertIsNone(prwatch.stale_main_of(None), "a repo without the workflow")
        for state in ("green", "pending"):
            card = self.card([dict(self.RED, state={"green": "SUCCESS", "pending": "PENDING"}[state])],
                             reviewDecision="APPROVED")
            self.assertEqual(server.turn_of(card), "done", state)

    def test_its_check_is_not_among_the_check_pills(self):
        checks = [dict(self.RED, isRequired=True),
                  {"__typename": "CheckRun", "name": "Stale main", "status": "COMPLETED", "conclusion": "FAILURE",
                   "isRequired": True},
                  {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "SUCCESS"}]
        ci = cardread.ci_of(checks)
        self.assertEqual((ci["state"], ci["failing"]), ("green", []), "its own pill and reason, never CI red")

    def test_the_old_guard_recognises_exactly_its_own_words(self):
        """The sweep after the update releases the old guard's holds by their words: never a finding."""
        for body in (HOLD, "The branch conflicts with main (now bbbbbbb), so no checks have run on 7777777. Rebase on "
                           "main and push so they run.",
                     "Checks have not run on 7777777 against main@bbbbbbb yet. The hold goes once they have."):
            self.assertTrue(prwatch.is_guard_ask(body), body)
        self.assertIsNone(prwatch.standing_hold([review(1, "CHANGES_REQUESTED", LOOKALIKE)], "octo"))
        self.assertTrue(prwatch.standing_hold([review(1, "CHANGES_REQUESTED", HOLD)], "octo"))
        self.assertIsNone(prwatch.standing_hold([review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=9),
                                                 review(2, "APPROVED", "ok", minutes_ago=1)], "octo"))


class CardRecency(unittest.TestCase):
    """A card's last activity (bin/cards/recency.py): its band's order, newest first, and the time on the card. The
    maintainer: "sort pr cards by recency, newest on top, not by tab order"."""
    EVENTS = [("2026-09-25T09:00:00Z", "new PR by james: Add a thing"),
              ("2026-09-25T13:05:31Z", "lena resolved your comment on src/app.py"),
              ("2026-09-25T17:00:00Z", "new replies or reviews from james"), ("2026-09-25T17:00:00Z", "pushed a -> b")]

    def test_the_latest_of_github_the_change_request_a_red_check_and_the_watchers_lines(self):
        pr = {"updatedAt": "2026-09-25T12:00:00Z", "changesAt": "2026-09-25T11:00:00Z",
              "ci": {"state": "red", "redAt": "2026-09-25T10:00:00Z"},
              "staleMain": {"state": "red", "at": "2026-09-25T09:30:00Z"}}
        self.assertEqual(recency.last(pr), "2026-09-25T12:00:00Z", "GitHub's updatedAt: a push, a comment, an edit")
        self.assertEqual(recency.last(pr, self.EVENTS), "2026-09-25T13:05:31Z",
                         "a resolve the watcher saw, newer: GitHub's updatedAt does not count it")
        self.assertEqual(recency.last(dict(pr, ci={"state": "red", "redAt": "2026-09-25T14:00:00Z"}), self.EVENTS),
                         "2026-09-25T14:00:00Z", "a required check that turned red since")
        self.assertEqual(recency.last({"staleMain": {"state": "red", "at": "2026-09-25T15:00:00Z"}}, self.EVENTS),
                         "2026-09-25T15:00:00Z", "Stale main turned red")
        self.assertEqual(recency.last({"changesAt": "2026-09-25T16:00:00Z"}), "2026-09-25T16:00:00Z")

    def test_the_watchers_other_lines_are_the_checks_time_never_the_prs(self):
        """A first look logs every open PR as new, and a check after a night logs what moved meanwhile: stamped then."""
        self.assertIsNone(recency.last({}, [line for line in self.EVENTS if "resolved" not in line[1]]))
        self.assertEqual(recency.last({"updatedAt": "2026-09-25T12:00:00Z"}, self.EVENTS[2:]), "2026-09-25T12:00:00Z")
        self.assertEqual(recency.resolved([("2026-09-25T18:00:00Z", "lena, mia resolved 3 of your comments")]),
                         ["2026-09-25T18:00:00Z"])

    def test_a_green_stale_main_is_not_activity(self):
        self.assertEqual(recency.last({"staleMain": {"state": "green", "at": "2026-09-25T15:00:00Z"}}, self.EVENTS),
                         "2026-09-25T13:05:31Z", "a check that passed moves nothing")

    def test_times_compare_in_utc_and_an_unknown_one_is_none(self):
        self.assertEqual(recency.last({"updatedAt": "2026-09-25T14:00:00+02:00"}, self.EVENTS), "2026-09-25T13:05:31Z",
                         "14:00 at +02:00 is 12:00 UTC, older than the resolve")
        self.assertEqual(recency.last({"updatedAt": "2026-09-25T14:00:00.250Z"}), "2026-09-25T14:00:00Z")
        self.assertIsNone(recency.last({}), "no time known: none, never now")
        self.assertIsNone(recency.last({"updatedAt": "soon", "ci": None, "staleMain": None}, []))


class CardsFile(unittest.TestCase):
    """The cards the check writes, and what the status reads beside them."""

    def test_a_repo_the_check_cannot_read_keeps_its_last_cards_greyed_and_one_read_well_closes_the_old_record(self):
        """cardread.save: the cards of every repo, whole; one whose read failed keeps its last good cards "as of" their
        read, failing since its first failure; a record the dashboard's own reads left is closed once its repo reads."""
        folder = temp_folder(self)
        config = {"state_dir": folder, "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"},
                                                 {"name": "web", "repo": "acme/web", "host": "github.com"}]}
        good = lambda name, at: {"name": name, "prs": [{"number": 1}], "mine": [], "fetchedAt": at, "error": None}
        prwatch.report("dashboard", "error", "api: GitHub read failed: HTTP 500", state_dir=folder, repo="api")
        cardread.save(config, {"api": good("api", "2026-10-06T10:00:00Z"), "web": good("web", "2026-10-06T10:00:00Z")}, {})
        self.assertTrue(prwatch.read_errors(folder)[0].get("recoveredAt"), "the old record is closed")
        cardread.save(config, {"api": good("api", "2026-10-06T10:05:00Z")}, {"web": "gh: Server Error (HTTP 500)"})
        first = cardread.load(config)["repos"]["web"]
        self.assertEqual((first["stale"], first["asOf"], first["prs"], first["error"]),
                         (True, "2026-10-06T10:00:00Z", [{"number": 1}], "gh: Server Error (HTTP 500)"))
        cardread.save(config, {"api": good("api", "2026-10-06T10:10:00Z")}, {"web": "gh: Server Error (HTTP 500)"})
        again = cardread.load(config)["repos"]["web"]
        self.assertEqual((again["asOf"], again["failedAt"]), ("2026-10-06T10:00:00Z", first["failedAt"]),
                         "failing since its first failure, its cards as of their read")
        self.assertEqual(oct(os.stat(cardread.path(config)).st_mode & 0o777), "0o600", "PR titles: this user only")

    def test_a_repo_with_no_cards_yet_drops_no_thread(self):
        """A repo added since the last check (or no cards file at all) has no cards yet: the threads of its PRs are not
        taken for merged or closed PRs (bin/threadcarry.py forget())."""
        import threadcarry
        from thread import api as thread
        state = temp_folder(self)
        config = {"state_dir": state}
        for repo, number in (("api", 199), ("web", 82), ("web", 81)):
            thread.say(state, repo, number, thread.YOU, thread.REVIEW, ["f1"], "why?", prwatch.clock())
        repos = [{"name": "api", "mine": [], "waiting": True}, {"name": "web", "mine": [{"number": 81}]}]
        self.assertEqual(threadcarry.forget(config, repos), ["web#82: merged or closed, its threads with your session dropped"])
        self.assertEqual(sorted(thread.read(state)), ["api#199", "web#81"])

    def test_the_status_reads_only_events_log(self):
        folder = temp_folder(self)
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.write("2026-09-25T13:05:31Z api PR 209 (291 lines): new replies or reviews from james · review: auto\n"
                      "2026-09-25T13:00:00Z web PR 81 (12 lines): new · review: notify only (first look)\n"
                      "2026-09-25T12:00:00Z web PR 77: an old line, no decision\n")
        with open(os.path.join(folder, "actions.log"), "w") as out:
            out.write(f"2026-09-25T14:10:49Z api PR 209: request changes: {HOLD}\n")
        lines = server.reviews_api.event_lines(folder)
        self.assertEqual(lines, {("api", 209): [("2026-09-25T13:05:31Z", "new replies or reviews from james", "auto")],
                                 ("web", 81): [("2026-09-25T13:00:00Z", "new", "notify only (first look)")],
                                 ("web", 77): [("2026-09-25T12:00:00Z", "", "")]},
                         "each line's review decision kept: a first look's tells its card (bin/autohandled.py)")


class Spans(unittest.TestCase):
    """Every span reads s, min, h, d, then whole weeks: weeks are the largest unit, never months (they vary). The
    maintainer, on "CI red · 126 d": "more than 24h 1d, 7d - 1w, max in weeks". The page's span() is the same
    (test_pages)."""
    SECONDS = [59, 150, 59 * 60, 3570, 23 * 3600, 84600, 6 * 86400, 561600, 7 * 86400, 126 * 86400, 400 * 86400]
    SAID = ["59 s", "3 min", "59 min", "1 h", "23 h", "1 d", "6 d", "1 w", "1 w", "18 w", "57 w"]   # never 60 min, 24 h, 7 d

    def test_setup_and_the_reference_repos_say_them_alike(self):
        self.assertEqual([setup.span(s) for s in self.SECONDS], self.SAID)
        now = datetime(2026, 10, 1, 12, 0, tzinfo=timezone.utc)
        said = [ago((now - timedelta(seconds=s)).strftime("%Y-%m-%dT%H:%M:%SZ"), now) for s in self.SECONDS]
        self.assertEqual(said, [s + " ago" for s in self.SAID])


class GitHubRead(unittest.TestCase):
    """The check's read of the cards (bin/cardread.py). Item: a read of 5 repos took ~40 s, one call after another in
    each repo; a repo's calls go side by side."""

    def read(self, by_look=None):
        """One repo's cards, two PRs of james, read from a GitHub that answers each call after 0.4 s: (the cards, the
        calls, the seconds it took). by_look: what the look read (cardread.looked)."""
        folder, calls = temp_folder(self), []
        repo = {"name": "r0", "repo": "acme/r0", "host": "github.com", "me": "me"}
        pr = {"title": "Fix", "author": {"login": "james"}, "url": "https://github.com/acme/r/pull/1", "additions": 1,
              "deletions": 1, "headRefOid": "a" * 40, "isDraft": False, "mergeable": "MERGEABLE",
              "reviewDecision": None, "baseRefName": "main",
              "statusCheckRollup": [{"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE"}]}

        def gh(host, *args, timeout=None):               # every call answers after 0.4 s, as a slow GitHub
            calls.append(args)
            time.sleep(0.4)
            if args[0] == "pr":
                return [dict(pr, number=n) for n in (1, 2)]
            if "--jq" in args:
                return {"b": "main", "sha": "b" * 40}
            return [] if "/reviews" in args[1] else {}
        began = time.time()
        data = repocards.read(repo, gh, None, folder, {"1": "pushed a -> b"}, by_look)
        return data, calls, time.time() - began

    def test_a_repos_calls_are_read_side_by_side(self):
        data, calls, took = self.read()
        self.assertEqual([p["number"] for p in data["prs"]], [1, 2])
        self.assertEqual([p["waitingForReview"] for p in data["prs"]], ["pushed a -> b", None], "the look's reasons")
        self.assertIn("statusCheckRollup", calls[[a[0] for a in calls].index("pr")][-1], "read with the list: no call more")
        self.assertEqual(data["prs"][0]["staleMain"]["state"], "red")
        self.assertEqual(len(calls), 3 + 1 + 2 + 1,
                         "branch, main, the list; main's CI; each PR's reviews; their checks in one query")
        # its longest chain: the branch (the list meanwhile), then main and its CI (the PRs' reviews and checks
        # meanwhile): 0.8 s. One call after another: 2.8 s
        self.assertLess(took, 1.4, f"the read took {took:.1f} s")

    def test_the_reviews_the_look_read_are_not_read_again_and_the_read_counts_from_the_look(self):
        """The full suite: three tests job runs under 15 min. A check read a PR's reviews in its look and again in the
        cards' read; the cards take the look's. Read from the look's start: a pass of this Mac that ended after it
        wins over these cards (readFrom)."""
        finding = {"id": 9, "user": {"login": "me"}, "state": "CHANGES_REQUESTED", "submitted_at": "2026-01-01T09:00:00Z",
                   "body": "Rename this."}
        data, calls, _ = self.read(by_look=("2026-01-01T10:00:00Z", {1: [finding]}, {}))
        self.assertEqual([args[1] for args in calls if "/reviews" in args[1]], ["repos/acme/r0/pulls/2/reviews?per_page=100"])
        self.assertEqual([p["changesBy"] for p in data["prs"]], [["me"], []], "PR 1's reviews: the look's")
        self.assertEqual(data["readFrom"], "2026-01-01T10:00:00Z")

    def test_the_looks_reviews_come_in_its_lines(self):
        reviews = [{"id": 9, "body": "Two notes.\nOne more."}]
        lines = ["PR 12 (40 lines): pushed abc -> def", "# open 3", f"# reviews 12 {json.dumps(reviews)}", "# reviews 7 []"]
        self.assertEqual(cardread.looked("2026-01-01T10:00:00Z", lines), ("2026-01-01T10:00:00Z", {12: reviews, 7: []}, {}))
        part = {"commits": {"totalCount": 2, "nodes": []}}
        self.assertEqual(cardread.looked("t", lines + [f"# checks 12 {json.dumps(part)}", "# call {}"])[2], {12: part},
                         "the look's checks too")

    def test_the_checks_the_look_read_are_not_read_again(self):
        """Read GitHub is slow: the look's one query holds each PR's checks; the cards ask for none of those PRs."""
        parts = {number: {"commits": {"totalCount": 1, "nodes": []}, "headRefOid": "a" * 40} for number in (1, 2)}
        data, calls, _ = self.read(by_look=("2026-01-01T10:00:00Z", {1: [], 2: []}, parts))
        self.assertEqual([args[1] for args in calls if args[:2] == ("api", "graphql")], [], "no query for their checks")
        self.assertEqual([p["ci"]["state"] for p in data["prs"]], ["none", "none"])
        parts[2]["headRefOid"] = "9" * 40                # PR 2 was pushed since the look: its checks are read again
        _, calls, _ = self.read(by_look=("2026-01-01T10:00:00Z", {1: [], 2: []}, parts))
        [query] = [args[3] for args in calls if args[:2] == ("api", "graphql")]
        self.assertEqual((" pr2:" in query, " pr1:" in query), (True, False))

    def test_the_looks_lines_give_each_pr_its_reason(self):
        self.assertEqual(cardread.reasons(["PR 12 (40 lines): pushed abc -> def", "# open 3", "",
                                           "PR 7 (3 lines): new PR by lena: Fix: the footer"]),
                         {"12": "pushed abc -> def", "7": "new PR by lena: Fix: the footer"})


class SideBySide(unittest.TestCase):
    """The full suite: three tests job runs under 15 min. A look read its PRs one after another (each: reviews,
    comments, threads); now side by side (bin/core/sidebyside.py), and still as one after another would end."""

    def test_the_answers_come_in_order_and_the_first_failure_stops_what_has_not_started(self):
        ran, release = [], threading.Event()

        def work(item):
            ran.append(item)
            if item == 1:
                raise RuntimeError("gh: API rate limit exceeded (HTTP 403)")
            release.wait()                                # PR 0 is still read when PR 1 fails, and so is the next
            return item * 10
        threading.Timer(1.5, release.set).start()
        self.assertEqual(sidebyside.answers(lambda item: item * 10, [3, 1, 2], 2), [30, 10, 20])
        with self.assertRaisesRegex(RuntimeError, "rate limit"):
            sidebyside.answers(work, list(range(10)), 2)
        self.assertIn(sorted(ran), ([0, 1], [0, 1, 2]), "PR 2 may take PR 1's worker first; none after the failure")


class ResolvedThreads(unittest.TestCase):
    """watch-prs.py: a thread of yours that someone else resolved since the mark. GitHub does not say when a
    thread was resolved, so the check compares with the threads the mark saved."""

    def setUp(self):
        self.watch = watcher_module("watch-prs.py")
        self.mark = stamp(60)
        self.asked = []
        self.threads = [{"id": "T1", "path": "src/app.py", "resolved": True, "by": "lena"},
                        {"id": "T2", "path": "src/db.py", "resolved": True, "by": "octo"},
                        {"id": "T3", "path": "src/ui.py", "resolved": False, "by": None},
                        {"id": "T4", "path": "src/old.py", "resolved": True, "by": "mia"}]
        patch = mock.patch.object(resolvedby, "my_threads", lambda repo, number: self.asked.append(number) or self.threads)
        patch.start()
        self.addCleanup(patch.stop)

    def resolved(self, known, reviews=()):
        seen = dict({"at": self.mark, "head": "7" * 40}, **({"threads": known} if known is not None else {}))
        baselines = {}
        return self.watch.resolved_since(ME, 77, seen, list(reviews), baselines), baselines

    def test_only_what_someone_else_resolved_since_the_mark(self):
        found, _ = self.resolved({"open": 2, "resolved": ["T4"]})
        self.assertEqual([t["id"] for t in found], ["T1"], "T2 you resolved yourself; T4 was resolved at the mark")
        self.assertEqual(self.watch.resolved_reason(found), "lena resolved your comment on src/app.py")
        self.assertEqual(self.watch.resolved_reason([self.threads[3], self.threads[0]]),
                         "lena, mia resolved 2 of your comments")

    def test_github_is_asked_only_where_it_can_matter(self):
        closed = {"open": 0, "resolved": ["T1", "T2", "T4"]}
        later = [review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=10),            # a hold and a lock start no thread
                 review(2, "CHANGES_REQUESTED", "reviewing: starting.", minutes_ago=5),
                 review(3, "COMMENTED", "Rename it.", login="anna", minutes_ago=5)]
        self.assertEqual(self.resolved(closed, later)[0], [])
        self.assertEqual(self.asked, [], "none of yours open at the mark, no review of yours since")
        self.resolved(closed, later + [review(4, "COMMENTED", "One more note.", minutes_ago=3)])
        self.assertEqual(self.asked, [77], "a review of yours after the mark may start a thread")

    def test_a_mark_from_before_gets_a_baseline_and_reports_nothing(self):
        found, baselines = self.resolved(None, [review(1, "COMMENTED", "Two notes.", minutes_ago=120)])
        self.assertEqual(found, [])
        self.assertEqual(baselines, {"77": (self.mark, {"open": 1, "resolved": ["T1", "T2", "T4"]})})
        self.asked.clear()
        found, baselines = self.resolved(None, [review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=120)])
        self.assertEqual((found, self.asked), ([], []), "no review of yours but the guard's hold: no threads")
        self.assertEqual(baselines, {"77": (self.mark, {"open": 0, "resolved": []})})


class Health(unittest.TestCase):
    W = {"running": True, "installed": True, "secondsAgo": 20, "interval": 60, "lastCheck": stamp()}

    def test_levels(self):
        ok = server.health_of(self.W, {"lastGoodAt": stamp(), "repos": {"api": {"ok": True}}})
        self.assertEqual((ok["level"], ok["kind"]), ("green", "ok"))
        stopped = server.health_of(dict(self.W, running=False), {})
        self.assertEqual((stopped["level"], stopped["text"], stopped["detail"]),
                         ("red", "Stopped", "The watcher is not loaded. Press Power on."), "Pause and Resume are gone")
        late = server.health_of(dict(self.W, secondsAgo=900), {})
        self.assertEqual((late["level"], late["text"]), ("red", "Stopped"))

    def test_a_state_folder_that_is_gone_is_red_and_says_which(self):
        """The state folder is ~/.pr-watch (core/home.py), no setting: gone, the line names it and the fix is Check now."""
        folder = os.path.join(temp_folder(self), "gone")
        line = setup.state_line({"state_dir": folder})
        self.assertEqual((line["level"], line["text"], line["fix"]),
                         ("red", f"The state folder {folder} is missing", "Check now makes it."))
        os.makedirs(folder)
        self.assertEqual(setup.state_line({"state_dir": folder})["level"], "green")

    def test_a_check_that_runs_long_is_slow_never_stopped(self):
        """Item: with the VPN off one check took 20+ min and the chip said red "Stopped" while the watcher ran. Stopped
        only when it is not loaded, or when no check started 5 min past the interval; a check that runs long says
        what it met so far, and "Can't reach" once every repo failed on the network."""
        running = dict(self.W, secondsAgo=900, checking=True)
        chip = server.health_of(running, {"repos": {"api": {"ok": True}}, "checking": True,
                                          "unreachable": {"github.example.com": "gh api user: timed out after 10 s"}})
        self.assertEqual((chip["level"], chip["kind"], chip["text"]),
                         ("amber", "slow", "Checking… slow: can't reach github.example.com"))
        self.assertIn("check the VPN or the network", chip["detail"])
        plain = server.health_of(running, {"repos": {"api": {"ok": True}}})
        self.assertEqual((plain["level"], plain["text"]), ("amber", "Checking… slow"))
        cut = {"repos": {name: {"ok": False, "kind": "offline", "error": "gh api user: timed out after 10 s"}
                         for name in ("api", "web")}}
        self.assertEqual(server.health_of(running, cut)["text"], server.CANT_REACH)
        self.assertEqual(server.health_of(dict(running, running=False), cut)["text"], "Stopped", "not loaded")
        self.assertEqual(server.health_of(dict(running, checking=False), {})["text"], "Stopped", "no check started")
        self.assertEqual(server.health_of(dict(running, secondsAgo=100), {"repos": {"api": {"ok": True}}})["kind"],
                         "ok", "a check within its interval")

    def test_manual_is_never_late(self):
        """Manual (interval 0): only Check now checks, so the last check may be hours old and still be fine."""
        for ago in (200, 900, 86400):
            chip = server.health_of(dict(self.W, interval=0, secondsAgo=ago), {"repos": {"api": {"ok": True}}})
            self.assertEqual((chip["level"], chip["kind"]), ("green", "ok"), ago)

    def test_github_down_and_repeated_failures(self):
        down = {"badSince": stamp(10), "repos": {"api": {"ok": False, "kind": "down", "error": "error connecting"},
                                                  "web": {"ok": False, "kind": "down", "error": "error connecting"}}}
        chip = server.health_of(self.W, down)
        self.assertEqual((chip["level"], chip["kind"], chip["since"]), ("amber", "down", down["badSince"]))
        failing = {"repos": {"api": {"ok": False, "kind": "error", "step": "block", "failures": 3, "error": "x"},
                             "web": {"ok": True}}}
        self.assertEqual(server.health_of(self.W, failing)["text"], "api: block failed 3 times")

    def test_a_mac_that_cannot_reach_github_is_not_github_down(self):
        """Item: the chip said "GitHub down for api, web, ..." all night while the Mac could not reach the
        Enterprise host (a VPN off). A timeout says "Can't reach"; a 502 still "GitHub down"; one line for all."""
        names = ("api", "web", "docs", "infra", "app")
        timeout = "gh pr list: dial tcp 10.0.0.1:443: i/o timeout"
        cut = {"badSince": stamp(10), "repos": {name: {"ok": False, "kind": prwatch.failure_kind(timeout), "step": "watch",
                                                        "error": timeout} for name in names}}
        chip = server.health_of(self.W, cut, hosts={name: "github.example.com" for name in names})
        self.assertEqual((chip["level"], chip["kind"], chip["text"], chip["since"]),
                         ("amber", "offline", "Can't reach GitHub · VPN?", cut["badSince"]))
        self.assertTrue(chip["detail"].startswith("Can't reach github.example.com from this Mac · check the VPN or the network\n"))
        bad = "gh api: HTTP 502: Bad Gateway"
        down = {"repos": {name: {"ok": False, "kind": prwatch.failure_kind(bad), "error": bad} for name in names}}
        self.assertEqual(server.health_of(self.W, down)["text"], "GitHub down")
        some = {"repos": dict({name: {"ok": True} for name in names}, api=cut["repos"]["api"], web=cut["repos"]["web"])}
        self.assertEqual(server.health_of(self.W, some)["text"], "Can't reach GitHub for api, web")
        fetch = {"repos": list(names), "kind": "error", "every": True, "detail": "x"}
        fine = {"repos": {name: {"ok": True} for name in names}}
        self.assertEqual(server.health_of(self.W, fine, fetch=fetch)["text"], "GitHub error in every repo")

    def test_one_failed_check_is_never_ok(self):
        http500 = {"ok": False, "kind": "error", "step": "watch", "failures": 1, "error": "gh api: HTTP 500"}
        both = server.health_of(self.W, {"lastGoodAt": stamp(5), "repos": {"api": dict(http500), "web": dict(http500)}})
        self.assertEqual((both["level"], both["text"]), ("amber", "GitHub error in every repo"))
        mixed = {"repos": {"api": {"ok": False, "kind": "down", "step": "watch", "failures": 1, "error": "error connecting"},
                           "web": dict(http500)}}
        self.assertEqual(server.health_of(self.W, mixed)["text"], "GitHub error in every repo")
        one = server.health_of(self.W, {"repos": {"api": dict(http500), "web": {"ok": True}}})
        self.assertEqual((one["level"], one["text"]), ("amber", "api: watch failed"))
        fetch = {"repos": ["web"], "kind": "error", "detail": "web: HTTP 500"}
        seen = server.health_of(self.W, {"repos": {"api": {"ok": True}, "web": {"ok": True}}}, fetch=fetch)
        self.assertEqual((seen["level"], seen["text"]), ("amber", "GitHub error in web"),
                         "the banner shows an error: the chip does not say OK")

    def test_a_missing_repo_is_not_github_down(self):
        """Item: "Could not resolve to a Repository" (renamed or missing repo) showed as "GitHub down"."""
        gone = "gh api: GraphQL: Could not resolve to a Repository with the name 'acme/api'. (repository)"
        self.assertEqual(prwatch.failure_kind(gone), "repo")
        self.assertEqual(prwatch.failure_kind("gh: Not Found (HTTP 404)"), "repo")
        self.assertEqual(prwatch.failure_kind("could not resolve host: api.github.com"), "offline")
        self.assertEqual(prwatch.failure_kind("gh: HTTP 503: Service Unavailable"), "down")
        both = {"badSince": stamp(10), "repos": {"api": {"ok": False, "kind": "repo", "step": "watch", "error": gone},
                                                  "web": {"ok": False, "kind": "repo", "step": "watch", "error": gone}}}
        chip = server.health_of(self.W, both)
        self.assertEqual((chip["level"], chip["kind"], chip["text"]), ("amber", "plain", "api, web: repo not found or no access"))
        one = server.health_of(self.W, {"repos": {"api": both["repos"]["api"], "web": {"ok": True}}})
        self.assertEqual(one["text"], "api: repo not found or no access")
        fetch = server.health_of(self.W, {"repos": {"api": {"ok": True}}}, fetch={"repos": ["api"], "kind": "repo", "detail": gone})
        self.assertEqual(fetch["text"], "api: repo not found or no access")

    def test_auth_and_wrong_login_are_red(self):
        auth = {"repos": {"api": {"ok": False, "kind": "auth", "error": "gh auth login"}}}
        self.assertEqual(server.health_of(self.W, auth)["text"], "gh not logged in")
        wrong = {"repos": {"api": {"ok": False, "kind": "error", "error": "gh is logged in as bob, not octo: nothing posted"}}}
        chip = server.health_of(self.W, wrong)
        self.assertEqual((chip["level"], chip["text"]), ("red", "gh is logged in as bob, not octo"))


class Words(unittest.TestCase):
    def test_short_event(self):
        self.assertEqual(prwatch.short_event("api", "PR 209 (291 lines): new replies or reviews from james"),
                         ("api #209: reply from james", 209))
        self.assertEqual(prwatch.short_event("api", "PR 7 (3 lines): pushed abc1234 -> def5678")[0], "api #7: new push")

    def test_a_resolved_comment_in_recent_and_the_notification(self):
        for why in ("lena resolved your comment on src/app.py", "lena, mia resolved 3 of your comments"):
            said = prwatch.describe(f"web PR 77 (320 lines): {why} · review: auto")
            self.assertEqual((said["short"], said["kind"], said["number"]), (f"web #77: {why}", "resolved", 77))
        title = prwatch.describe("web PR 77 (320 lines): new PR by lena: Show who resolved your comment on a file")
        self.assertEqual(title["kind"], "new", "a PR title is not a resolved comment")

    def test_an_old_main_moved_line_still_reads_in_recent(self):
        """main moving on after an approval is no event any more; the lines an older version wrote keep their words."""
        said = prwatch.describe("api PR 203 (8 lines): main moved to 7777777 after the approval · review: auto")
        self.assertEqual((said["short"], said["kind"], said["number"]), ("api #203: main moved after your approval",
                                                                         "main", 203))

    def test_timeline_wording_of_the_old_guards_lines(self):
        """The Stale-main guard left pr-watch: its old lines still read short, and so does the release after the
        update."""
        held = prwatch.describe("web PR 77: request changes: " + HOLD, "action")
        self.assertEqual((held["short"], held["kind"]), ("web #77 held (old Stale-main guard)", "other"))
        noted = prwatch.describe("web PR 77: comment: " + HOLD, "action")
        self.assertEqual(noted["short"], "web #77 noted in a comment (old Stale-main guard)")
        self.assertEqual(prwatch.describe("web PR 77: dismiss 5 (runs on main b0b0b0b)", "action")["short"],
                         "web #77 released (old Stale-main guard)")
        said = prwatch.describe(f"web PR 80: released from the update ({prwatch.GUARD_GONE}): 5, 6", "action")
        self.assertEqual((said["short"], said["kind"]), (f"web #80 released: {prwatch.GUARD_GONE}", "released"))

    def test_background_review_lines_in_recent(self):
        for line, short, kind in (
                ("started (tmux pr-watch-web-77)", "web #77: review started in the background", "other"),
                ("finished; tmux pr-watch-web-77 stays open 30 min for questions", "web #77: review finished", "other"),
                ("stopped: over its 30 min limit (tmux pr-watch-web-77)", "web #77: review stopped: over its 30 min limit",
                 "failed"),
                ("stopped from the dashboard", "web #77: review stopped from the dashboard", "other"),
                ("failed: the session ended before its pass did (tmux pr-watch-web-77)",
                 "web #77: review failed: the session ended before its pass did", "failed"),
                ("not started: folder /x not found", "web #77: review not started: folder /x not found", "failed"),
                ("not started: Claude Code is not logged in (claude auth login); it waits, tried again at each check",
                 "web #77: review not started: Claude Code is not logged in (claude auth login)", "failed"),
                ("closed while a recheck ran (tmux pr-watch-web-77)", "web #77: review closed while a recheck ran", "other"),
                ("may be waiting for your answer; no claim 3 min after its start (tmux pr-watch-web-77)",
                 "web #77: review may be waiting for your answer", "failed")):
            said = prwatch.describe(f"web PR 77: background review {line}", "action")
            self.assertEqual((said["short"], said["kind"], said["number"]), (short, kind, 77), line)
        self.assertEqual(prwatch.describe("background failed: bad JSON", "action")["short"], "background failed")

    def test_failure_log_lines_in_recent(self):
        still = prwatch.describe("api block still failing since 14:02 UTC: gh api: error connecting", "action")
        self.assertEqual((still["short"], still["kind"]), ("api: block still failing", "failed"))
        back = prwatch.describe("api block recovered (failing since 14:02 UTC)", "action")
        self.assertEqual((back["short"], back["kind"]), ("api: block works again", "recovered"))

    def test_errors_are_one_line(self):
        self.assertEqual(prwatch.one_line("error connecting to api.github.com\ncheck your internet connection"),
                         "error connecting to api.github.com check your internet connection")

    def test_recent_skips_the_extra_lines_of_an_old_multi_line_error(self):
        folder = temp_folder(self)
        saved = server.WATCH_DIR
        with open(os.path.join(folder, "actions.log"), "w") as out:
            out.write(f"{stamp(3)} api block failed: gh api repos/acme/api: error connecting to api.github.com\n"
                      "check your internet connection or https://githubstatus.com\n"
                      f"{stamp(1)} web PR 77: request changes: {HOLD}\n")
        try:
            server.WATCH_DIR = folder
            items = server.tail("actions.log", "action", {})
        finally:
            server.WATCH_DIR = saved
        self.assertEqual([item["short"] for item in items], ["api: block failed", "web #77 held (old Stale-main guard)"])

    def test_failure_kinds(self):
        self.assertEqual(prwatch.failure_kind("error connecting to api.github.com"), "offline")
        self.assertEqual(prwatch.failure_kind("To get started with GitHub CLI, please run:  gh auth login"), "auth")
        self.assertEqual(prwatch.failure_kind("HTTP 404: Not Found"), "repo")

    def test_applescript_text_keeps_unicode(self):
        self.assertEqual(prwatch.applescript_text('a "b" · c'), '"a \\"b\\" · c"')


class Activity(unittest.TestCase):
    """The Activity panel: what pr-watch did under your name, read from actions.log; the rest of it is not listed."""
    def test_each_kind_of_line_and_its_link(self):
        review = "https://github.com/acme/web/pull/77#pullrequestreview-9001"
        comment = "https://github.com/acme/api/pull/7#issuecomment-5001"
        conflict = "The branch conflicts with main (now a1a1a1a), so no checks have run on 0810000. Rebase on main and push so they run."
        lines = {
            # the old Stale-main guard's lines, from before it left pr-watch: one kind of their own
            f"web PR 77: request changes: {HOLD} · {review}": ("guard", "web", 77, "web #77 held: checks ran on old main", review),
            f"web PR 81: request changes: {conflict}": ("guard", "web", 81, "web #81 held: conflicts with main", None),
            f"api PR 7: comment: {HOLD} · {comment}": ("guard", "api", 7, "api #7 noted in a comment: checks ran on old main", comment),
            "web PR 74: dismiss 7401 (runs on main a1a1a1a)": ("guard", "web", 74, "web #74 released: checks now on latest main", None),
            "web PR 80: dismiss 8001 (a later review of ours cancelled its block)":
                ("guard", "web", 80, "web #80 old hold dismissed: a new one replaces it", None),
            "web PR 80: unblocked from the dashboard": ("guard", "web", 80, "web #80 unblocked by you", None),
            "api PR 205: released from the terminal (watcher removed)":
                ("guard", "api", 205, "api #205 released: watcher removed (from the terminal)", None),
            f"api PR 206: released from the update ({prwatch.GUARD_GONE}): 9, 10":
                ("guard", "api", 206, f"api #206 released: {prwatch.GUARD_GONE} (from the update)", None),
            "pr-watch updated v1.0.0 -> v1.1.0 (d4d61e9 -> 55e1328): watcher unchanged":
                ("update", None, None, "Updated v1.0.0 → v1.1.0", None),
            "pr-watch auto-updated v1.1.0 -> v1.2.0 (55e1328 -> 0123abc): skills unchanged":
                ("update", None, None, "Updated by itself v1.1.0 → v1.2.0", None),
            "config changed: check_interval, repos.web.blocker":
                ("config", None, None, "Settings changed: check_interval, repos.web.blocker", None),
            "pr-watch updated v1.2.0 -> v1.3.0 (app): downloaded, SHA-256 and signature checked; PR Watch.app swapped":
                ("update", None, None, "Updated v1.2.0 → v1.3.0 (the app)", None),
            "team preset saved: Payments": ("config", None, None, "Team preset saved: Payments", None),
            "team preset hidden: Moons": ("config", None, None, "Team preset hidden: Moons", None),
            "team presets shown again: Moons, Rockets": ("config", None, None, "Team presets shown again: Moons, Rockets", None),
            "settings imported from /Users/me/pr-watch": ("config", None, None, "Settings imported from /Users/me/pr-watch", None),
            "watcher moved here from /Applications/PR Watch.app":
                ("config", None, None, "Watcher moved here from /Applications/PR Watch.app", None),
            "web PR 77: background review started (tmux pr-watch-web-77)":
                ("review", "web", 77, "web #77 review started in the background", None),
            "web PR 77: background review finished; tmux pr-watch-web-77 stays open 30 min for questions":
                ("review", "web", 77, "web #77 review finished", None),
            "web PR 77: background review stopped: over its 30 min limit (tmux pr-watch-web-77)":
                ("review", "web", 77, "web #77 review stopped: over its 30 min limit", None),
            "web PR 77: background review failed: the session ended before its pass did (tmux pr-watch-web-77)":
                ("review", "web", 77, "web #77 review failed: the session ended before its pass did", None),
            "web PR 77: background review stopped from the dashboard":
                ("review", "web", 77, "web #77 review stopped from the dashboard", None),
            "web PR 77: background review closed while a recheck ran (tmux pr-watch-web-77)":
                ("review", "web", 77, "web #77 review closed while a recheck ran", None),
        }
        for line, want in lines.items():
            said = prwatch.activity(line)
            self.assertEqual((said["kind"], said["name"], said["number"], said["short"], said["link"]), want, line)
        for line in ("api watch failed: gh: Server Error (HTTP 500)", "api block still failing since 14:00 UTC: HTTP 500",
                     "api block recovered (failing since 14:00 UTC)", "pr-watch auto-update refused: local changes",
                     "web PR 77: something else",
                     "web PR 77: background review not started: Claude Code is not logged in (claude auth login); it "
                     "waits, tried again at each check",
                     "web PR 77: background review may be waiting for your answer; no claim 3 min after its start "
                     "(tmux pr-watch-web-77)", "background session pr-watch-web-1: record dropped, it cannot be read"):
            self.assertIsNone(prwatch.activity(line), line)
        self.assertEqual(prwatch.describe(f"web PR 77: request changes: {HOLD} · {review}", "action")["short"],
                         "web #77 held (old Stale-main guard)", "Recent reads the line short")

    def test_a_save_names_the_keys_it_changes_and_logs_them(self):
        old = {"me": "octo", "check_interval": 60, "repos": [
            {"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web", "stale_main_guard": False}]}
        new = dict(old, check_interval=300, update_check_interval=21600, auto_review={"hours": {"from": "09:00"}},   # from before
                   repos=[{"repo": "acme/web", "name": "web", "blocker": False, "auto_review": False},
                          {"repo": "acme/docs", "name": "docs"}])
        self.assertEqual(prwatch.config_changes(old, new), [
            "check_interval", "working_hours.from", "working_hours.on", "repos.api removed", "repos.docs added",
            "repos.web.auto_review"],
            "a default written out (update_check_interval) or an alias (stale_main_guard) is no change; hours saved"
            " where none were turn them on")
        self.assertEqual([one for one in prwatch.config_changes(old, new, values=True)
                          if one[0] in ("check_interval", "repos.docs added", "repos.web.auto_review")],
                         [("check_interval", 60, 300), ("repos.docs added", None, None),
                          ("repos.web.auto_review", True, False)])
        self.assertEqual([prwatch.change_text(*one) for one in (("repos.web.auto_review", True, False),
                                                                ("working_hours.from", "08:00", "09:00"),
                                                                ("repos.docs added", None, None),
                                                                ("reference_repos", [], ["/a/" + "x" * 50]))],
                         ["repos.web.auto_review: true → false", "working_hours.from: 08:00 → 09:00", "repos.docs added",
                          'reference_repos: [] → ["/a/' + "x" * 34 + "…"])
        self.assertEqual(prwatch.config_changes(old, dict(old, me="other")), ["me"], "not each repo's me too")
        self.assertEqual(prwatch.config_changes(old, dict(old, github_host="ghe.example.com")), ["github_host"])
        folder = temp_folder(self)
        config_file = os.path.join(folder, "config.json")      # the state folder is the config's own
        with open(config_file, "w") as out:
            json.dump(dict(old), out)
        with mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": config_file}):
            prwatch.save_config(dict(old, check_interval=0), by="dashboard: interval")
            prwatch.save_config(dict(old, check_interval=0))      # the same again: no line
        with open(os.path.join(folder, "settings.log")) as log:
            self.assertEqual([line.split(" ", 1)[1] for line in log.read().splitlines()],
                             ["config changed: check_interval: 60 → 0 (dashboard: interval)"],
                             "who wrote it, and the old and the new value: a switch that changed by itself is seen")
        self.assertFalse(os.path.exists(os.path.join(folder, "actions.log")),
                         "not in actions.log: a review session's Monitor wakes on each of its lines")


class HealthReport(unittest.TestCase):
    def test_a_repo_named_like_a_part_keeps_the_parts_record(self):
        """Finding: a repo named "config" marked the Config line's error recovered at each run, and the Config line
        then reported it as new: it flapped, and notified at each run."""
        os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED
        open(NOTIFIED, "w").close()
        state = temp_folder(self)
        wrong = "check_interval: at least 30 seconds, or Manual"
        lines = [setup.health_line("repo:config", "config", "green", "last good check 1 min ago"),
                 setup.health_line("config", "Config", "red", wrong, "Open ⚙ Settings.", ("error", f"Config: {wrong}"))]
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-09-26T12:00:00Z"}):   # in the working hours
            for _ in range(3):
                setup.health_report(lines, state)
        [record] = prwatch.read_errors(state)
        self.assertEqual((record["message"], record["count"], record["recoveredAt"]), (f"Config: {wrong}", 3, None))
        with open(NOTIFIED) as log:
            self.assertEqual([json.loads(line)["text"] for line in log], [f"Config: {wrong}"])


def watcher_module(name="pr-watchd.py"):
    """bin/pr-watchd.py (or another script of bin/) as a module (its file name has a dash)."""
    spec = importlib.util.spec_from_file_location(name[:-3].replace("-", "_"), os.path.join(REPO, "bin", name))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FailureLog(unittest.TestCase):
    """Item: a repeating failure was logged every cycle for the second failing step. Each (repo, step,
    message) goes to actions.log once, "still failing" at most every 30 min, "recovered" once; and to errors.log
    as one record, counted every cycle. A fake clock: one cycle a minute, no waiting."""
    STEPS = ("api watch", "api block", "web watch", "web block")

    def run_cycles(self, minutes, failing, every=1):
        """failing(minute) -> {"api block": "message", ...}; the other steps work. One cycle every `every` minutes.
        Returns actions.log lines."""
        wd = watcher_module()
        wd.STATE, wd.dry_run = temp_folder(self), False
        wd.CONFIG = {"repos": [{"name": name, "host": "github.com"} for name in {key.split()[0] for key in self.STEPS}]}
        self.state = wd.STATE
        host_log = mock.patch("core.clock.now", lambda: wd.now())   # the host's log (the pause's line) too
        host_log.start()
        self.addCleanup(host_log.stop)
        start = datetime(2026, 9, 25, 14, 0, tzinfo=timezone.utc)
        previous = {}
        for minute in range(0, minutes, every):
            at = (start + timedelta(minutes=minute)).strftime("%Y-%m-%dT%H:%M:%SZ")
            wd.now = lambda at=at: at
            wd.HEALTH.update(repos={key.split()[0]: {"ok": True} for key in self.STEPS}, previous={}, failing={},
                             was_failing=previous)
            wd.RAN_OK.clear()
            now_failing = failing(minute)
            for key in self.STEPS:
                name, step = key.split()
                if key in now_failing:
                    wd.failed({"name": name, "repo": f"acme/{name}", "host": "github.com"}, step, now_failing[key])
                else:
                    wd.RAN_OK.add(key)
            wd.log_recoveries()
            previous = json.loads(json.dumps(wd.HEALTH["failing"]))   # what health.json keeps
        try:
            with open(os.path.join(wd.STATE, "actions.log")) as log:
                return [line.rstrip("\n") for line in log]
        except OSError:
            return []

    def test_once_then_every_30_min_then_recovered_once(self):
        down = "gh api: error connecting to api.github.com"
        lines = self.run_cycles(120, lambda m: {"api watch": down, "api block": down} if m < 90 else {})
        self.assertEqual(lines, [
            f"2026-09-25T14:00:00Z api watch failed: {down}",
            "2026-09-25T14:00:00Z paused: can't reach GitHub; checks, reviews, rebases and the update check wait "
            "until the health check is green",              # the first failure that can't reach GitHub pauses, once
            f"2026-09-25T14:00:00Z api block failed: {down}",
            f"2026-09-25T14:30:00Z api watch still failing since 14:00 UTC: {down}",
            f"2026-09-25T14:30:00Z api block still failing since 14:00 UTC: {down}",
            f"2026-09-25T15:00:00Z api watch still failing since 14:00 UTC: {down}",
            f"2026-09-25T15:00:00Z api block still failing since 14:00 UTC: {down}",
            "2026-09-25T15:30:00Z api block recovered (failing since 14:00 UTC)",
            "2026-09-25T15:30:00Z api watch recovered (failing since 14:00 UTC)"])
        [record] = prwatch.read_errors(self.state)      # the Mac cannot reach the host: the pause's one record
        self.assertEqual(record["message"], "Can't reach github.com from this Mac · check the VPN or the network (api)")
        self.assertEqual((record["source"], record["severity"], record["count"], record["firstSeen"], record["lastSeen"],
                          record["recoveredAt"], record["link"]),
                         ("network", "info", 1, "2026-09-25T14:00:00Z", "2026-09-25T14:00:00Z", "2026-09-25T15:30:00Z",
                          None), "one per pause: the failures after the first are the pause, not more records")
        self.assertEqual(record["detail"], f"acme/api on github.com, step watch:\n{down}")

    def sent(self):
        with open(NOTIFIED) as log:
            return [(note["text"], note["subtitle"]) for note in map(json.loads, log)]

    @staticmethod
    def since(sent):
        """14:00 UTC as a reminder sent at that time (UTC) says it: "yesterday 23:00" where midnight lies between."""
        return prwatch.when("2026-09-25T14:00:00Z", prwatch.parse_stamp(f"2026-09-25T{sent}:00Z"))

    def test_an_error_notifies_the_first_time_every_30_min_and_once_when_it_works_again(self):
        os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED  # another test module imported in this process may have set it
        open(NOTIFIED, "w").close()
        failure = "web block failed: gh: Server Error (HTTP 500)"
        self.run_cycles(81, lambda m: {"web block": "gh: Server Error (HTTP 500)"} if m < 70 else {})
        self.assertEqual(self.sent(), [(failure, "Error · watcher"),
                                       (f"Still failing since {self.since('14:30')}: {failure}", "Error · watcher"),
                                       (f"Still failing since {self.since('15:00')}: {failure}", "Error · watcher"),
                                       ("web block works again", "Recovered · watcher")],
                         "at 14:00, 14:30, 15:00; 15:20, once it worked for 10 min")

    def test_an_error_that_comes_and_goes_is_one_stretch(self):
        """Finding: web failing every other check sent a notification every check ("failed", "works again", ...)."""
        os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED
        open(NOTIFIED, "w").close()
        failure = "web watch failed: gh: Server Error (HTTP 500)"
        self.run_cycles(72, lambda m: {"web watch": "gh: Server Error (HTTP 500)"} if m < 60 and m % 2 == 0 else {})
        self.assertEqual(self.sent(), [(failure, "Error · watcher"),
                                       (f"Still failing since {self.since('14:30')}: {failure}", "Error · watcher"),
                                       ("web watch works again", "Recovered · watcher")],
                         "at 14:00 and 14:30 while it comes and goes; 15:09, 10 min after it last worked again")

    def test_a_host_is_reached_only_when_no_step_failed_to_reach_it(self):
        health = watcher_module().health
        repos = [{"name": "api", "host": "a.example"}, {"name": "web", "host": "a.example"},
                 {"name": "ops", "host": "b.example"}]
        failing = {"web watch": {"error": "gh pr list: dial tcp 10.0.0.1:443: i/o timeout"},
                   "ops block": {"error": "gh api: HTTP 500"}}
        self.assertEqual(health.reached_hosts(repos, {"api watch", "ops watch", "background"}, failing), ["b.example"],
                         "web could not reach a.example: its record stays open; a 500 is no network failure")

    def test_a_new_message_is_a_new_line(self):
        lines = self.run_cycles(10, lambda m: {"web block": "HTTP 500" if m < 5 else "HTTP 422"})
        self.assertEqual([line.split(" ", 1)[1] for line in lines], ["web block failed: HTTP 500", "web block failed: HTTP 422"])
        self.assertEqual([(r["message"], r["count"]) for r in prwatch.read_errors(self.state)],
                         [("web block failed: HTTP 500", 5), ("web block failed: HTTP 422", 5)])

    def test_a_step_that_works_again_closes_every_record_it_left(self):
        """Item: a record closed only on the step's last message: logged out (critical), then a 500, then both fixed,
        and the critical record stayed open (the menu-bar dot stayed red)."""
        self.run_cycles(12, lambda m: {"web block": "HTTP 401: Bad credentials" if m < 5 else "HTTP 500"} if m < 10
                        else {})
        records = {r["message"]: r["recoveredAt"] for r in prwatch.read_errors(self.state)}
        self.assertEqual(records, {"web block failed: HTTP 401: Bad credentials": "2026-09-25T14:10:00Z",
                                   "web block failed: HTTP 500": "2026-09-25T14:10:00Z"})

    def test_a_step_that_failed_then_did_not_run_closes_its_record_when_it_works(self):
        """A step that failed, did not run for a check (its repo skipped), then works: its record closes too, also
        with nothing of it in the last check's failing steps."""
        self.run_cycles(1, lambda m: {"web block": "HTTP 401: Bad credentials"})
        wd = watcher_module()
        wd.STATE, wd.dry_run, wd.now = self.state, False, lambda: "2026-09-25T14:05:00Z"
        wd.CONFIG = {"repos": [{"name": "web", "host": "github.com"}]}
        wd.HEALTH.update(failing={}, was_failing={})
        wd.RAN_OK.clear()
        wd.RAN_OK.update({"web block", "api block"})
        wd.log_recoveries()
        [record] = prwatch.read_errors(self.state)
        self.assertEqual(record["recoveredAt"], "2026-09-25T14:05:00Z")

    def test_an_hourly_check_keeps_an_acknowledged_failure_acknowledged(self):
        """Finding: with the 1 h check interval an acknowledged failure that never stopped came back at every
        check. Only the step working again brings it back."""
        acknowledged = []

        def failing(minute):                                # before each check: what the Errors panel shows
            if minute == 61:
                prwatch.acknowledge(self.state)
            acknowledged.extend(record["acknowledged"] for record in prwatch.read_errors(self.state))
            return {} if minute == 244 else {"web watch": "HTTP 500"}
        self.run_cycles(306, failing, every=61)
        self.assertEqual(acknowledged, [True] * 5, "at 61, 122, 183, 244 and 305 min, each 61 min after the last")
        [record] = prwatch.read_errors(self.state)
        self.assertEqual((record["acknowledged"], record["count"]), (False, 5), "back after it worked once")

    def test_repos_named_alike_keep_their_own_records(self):
        """Finding: svc-1 and svc-2 failing alike shared one record, and svc-1 working again marked it recovered."""
        self.STEPS = ("svc-1 block", "svc-2 block")
        self.run_cycles(3, lambda m: {key: "HTTP 404: Not Found" for key in self.STEPS if m < 2 or key == "svc-2 block"})
        self.assertEqual({record["message"]: (record["count"], bool(record["recoveredAt"]))
                          for record in prwatch.read_errors(self.state)},
                         {"svc-1 block failed: HTTP 404: Not Found": (2, True),
                          "svc-2 block failed: HTTP 404: Not Found": (3, False)})

    def test_each_kind_of_failure_says_how_bad_it_is_and_what_to_do(self):
        unsure = "cannot tell who gh is logged in as on github.com: "      # the login check itself failed
        advice = {text: prwatch.failure_advice(text, "github.com", "https://github.com/acme/api") for text in (
            "gh is logged in as other-user, not octo: nothing posted on github.com",
            "To get started with GitHub CLI, please run:  gh auth login",
            "HTTP 404: Not Found", "error connecting to api.github.com", "gh: Server Error (HTTP 500)",
            unsure + "gh api user: error connecting to api.github.com", unsure + "gh: Bad Gateway (HTTP 502)",
            unsure + "To get started with GitHub CLI, please run:  gh auth login")}
        self.assertEqual([(severity, link) for severity, _, link in advice.values()],
                         [("critical", None), ("critical", None), ("error", "https://github.com/acme/api"),
                          ("info", None), ("error", "https://github.com/acme/api"),   # the network: a pause, no status page
                          ("info", None), ("warning", "https://www.githubstatus.com"),
                          ("critical", None)])
        self.assertTrue(all(hint for _, hint, _ in advice.values()))
        self.assertEqual([hint.split(" to ")[0] for severity, hint, _ in advice.values() if severity == "critical"],
                         ["Set Your login in ⚙ Settings", "Log gh in", "Log gh in"],
                         "a wrong login is fixed in Settings; no login at all by logging gh in")
        self.assertIsNone(prwatch.failure_advice("error connecting to git.example.com", "git.example.com")[2],
                          "githubstatus.com only for github.com")


class Config(unittest.TestCase):
    def test_the_old_guard_switch_is_ignored_and_dropped_on_save(self):
        """The Stale-main guard left pr-watch: an old config with "blocker" (or its alias) loads, and Save drops it."""
        config = {"github_host": "github.com", "me": "octo"}
        for entry in ({"repo": "a/b", "stale_main_guard": False}, {"repo": "a/b", "blocker": True}):
            self.assertNotIn("blocker", prwatch.repo_entry(config, entry))
        raw = {"github_host": "github.com", "me": "octo", "repos": [
            {"repo": "acme/api", "name": "api", "blocker": True}, {"repo": "acme/web", "stale_main_guard": False}]}
        errors, clean = setup.validate(raw, remote=False)
        self.assertEqual(errors, {})
        self.assertEqual(clean["repos"], [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"}])

    def test_a_null_or_empty_key_takes_its_default(self):   # config.json edited by hand
        config = prwatch.expand({"check_interval": None, "label": "", "reference_repos": None,
                                 "auto_review": {"enabled": None, "max_lines": 400}})
        self.assertEqual((config["check_interval"], config["label"], config["reference_repos"]), (60, "local.pr-watch", []))
        self.assertEqual(config["working_hours"], {"on": False, "from": "08:00", "to": "19:00"})
        self.assertEqual(config["auto_review"], {"enabled": True, "max_lines": 400, "max_per_day": None, "background": True,
                                                 "session_minutes": 30, "stay_open_minutes": 30, "quiet_minutes": 5,
                                                 "max_wait": 900, "model": "", "effort": "",
                                                 "at_once": {"prs": 1, "mine": 1}, "mine": {"on": True},
                                                 "when_busy": "ask"})

    def test_example_values_are_found(self):
        with open(os.path.join(REPO, "config.example.json")) as source:
            example = json.load(source)
        self.assertEqual(prwatch.example_values(example), ["me", "repos.0", "repos.1", "repos.2"])
        fresh = setup.new_config("github.com", "octo", ["acme/api", "acme/web"])
        self.assertEqual(prwatch.example_values(fresh), [])
        self.assertEqual([r["name"] for r in fresh["repos"]], ["api", "web"])
        for key in ("jira_site", "jira_team", "tickets_dir", "reference_repos", "approval_skip_checks", "auto_update"):
            self.assertIn(key, example, key)
            self.assertIn(key, example["_help"], key)

    def test_a_pause_from_before_is_manual_once(self):
        """The maintainer: "I like manual cause it implies something, that the user should press the button, but pause
        doesn't do this". Pause is gone: a pause file an older version left turns into Manual (check_interval 0),
        the interval it had kept for the page's one note, the file gone; one that already ran out, or a pause in
        Manual, is only removed."""
        folder = temp_folder(self)
        config = {"state_dir": folder}
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"check_interval": 300, "me": "octo"}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])
        pause = os.path.join(folder, prwatch.PAUSE_FILE)
        self.assertIsNone(prwatch.pause_to_manual(config), "nothing to move")
        prwatch.write_json(pause, {"since": stamp(120), "until": stamp(60)})
        self.assertIsNone(prwatch.pause_to_manual(config), "ran out: no Manual")
        self.assertEqual((os.path.exists(pause), prwatch.read_raw()["check_interval"]), (False, 300))
        prwatch.write_json(pause, {"since": stamp(120), "until": None})
        self.assertEqual(prwatch.pause_to_manual(config), 300)
        self.assertEqual((os.path.exists(pause), prwatch.read_raw()["check_interval"]), (False, 0))
        self.assertEqual(prwatch.pause_note(config)["interval"], 300)
        prwatch.clear_pause_note(config)
        self.assertIsNone(prwatch.pause_note(config))
        prwatch.write_json(pause, {"since": stamp(120), "until": None})
        self.assertEqual((prwatch.pause_to_manual(config), prwatch.pause_note(config)), (0, None), "Manual already")
        prwatch.write_json(pause, {"since": stamp(120), "until": None})
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            out.write("{ broken")
        self.assertIsNone(prwatch.pause_to_manual(config))
        self.assertTrue(os.path.exists(pause), "config.json does not read: the pause stays, never automatic checks")
        self.assertEqual(prwatch.check_interval_now(dict(config, check_interval=60)), 0, "the watcher: Manual")


class WorkingHours(unittest.TestCase):
    """The working hours on a fake local clock (here from auto_review.hours, as a config from before has them): the
    `now` the decision takes (the watcher and the dashboard pass
    none: they read the clock, PR_WATCH_NOW in the tests, in the local time zone)."""
    REPO = {"name": "api", "auto_review": True}

    def hours(self, **hours):                               # the hours on (a config from before, or the switch)
        return prwatch.expand({"auto_review": {"hours": hours}} if hours else {"working_hours": {"on": True}})

    def at(self, config, hhmm, lines=10, done=0):
        now = datetime(2026, 9, 26, *map(int, hhmm.split(":")))
        return prwatch.working_hours(config, now)["text"], prwatch.review_decision(config, self.REPO, lines, done, now)

    def test_default_08_to_19_local_time(self):
        config = self.hours()
        self.assertEqual(config["working_hours"], {"on": True, "from": "08:00", "to": "19:00"}, "none set: the default")
        outside = (False, "notify only (outside 08:00–19:00)")
        self.assertEqual(self.at(config, "07:59"), ("waits until 08:00", outside))
        self.assertEqual(self.at(config, "08:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "18:59"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "19:00"), ("waits until tomorrow 08:00", outside), "the next start is tomorrow")
        self.assertEqual(self.at(config, "23:30"), ("waits until tomorrow 08:00", outside))

    def test_a_window_across_midnight(self):
        config = self.hours(**{"from": "22:00", "to": "6:30"})
        self.assertEqual(config["working_hours"], {"on": True, "from": "22:00", "to": "06:30"}, "written as HH:MM")
        outside = (False, "notify only (outside 22:00–06:30)")
        self.assertEqual(self.at(config, "21:59"), ("waits until 22:00", outside))
        self.assertEqual(self.at(config, "22:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "02:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "06:29"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "06:30"), ("waits until 22:00", outside), "today, not tomorrow")

    def test_the_same_time_twice_is_all_day(self):
        config = self.hours(**{"from": "00:00", "to": "00:00"})
        for hhmm in ("00:00", "12:00", "23:59"):
            self.assertEqual(self.at(config, hhmm), ("all day", (True, "auto")), hhmm)

    def test_the_other_reasons_keep_their_order(self):
        config = self.hours()
        config["auto_review"].update(max_lines=100, max_per_day=2)
        self.assertEqual(self.at(config, "20:00", lines=500, done=2)[1], (False, "notify only (outside 08:00–19:00)"),
                         "outside the hours says so, not the size or the daily limit")
        self.assertEqual(self.at(config, "12:00", lines=500)[1], (False, "notify only (over 100 lines)"))
        self.assertEqual(self.at(config, "12:00", done=2)[1], (False, "notify only (daily limit 2 reached)"))
        self.assertEqual(prwatch.review_decision(config, dict(self.REPO, auto_review=False), 10, 0, datetime(2026, 9, 26, 20))[1],
                         "notify only (repo off)")
        config["auto_review"]["enabled"] = False
        self.assertEqual(self.at(config, "20:00")[1], (False, "notify only (off)"))

    def test_a_wrong_time_in_config_json_takes_the_default(self):   # edited by hand; Settings refuses it
        config = self.hours(**{"from": "7pm", "to": "24:00"})
        self.assertEqual(config["working_hours"], {"on": True, "from": "08:00", "to": "19:00"})
        self.assertEqual([prwatch.hhmm(text) for text in ("8:05", "08:05", "23:59", " 07:30 ", "24:00", "8:5", "0800", 8, None)],
                         ["08:05", "08:05", "23:59", "07:30", None, None, None, None, None])


class AutoAgain(unittest.TestCase):
    """bin/autoagain.py: which waiting PRs Auto review takes again once what held them has gone."""
    def state(self, events=(), queue=(), sessions=None):
        folder = temp_folder(self)
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.writelines(f"2026-10-21T10:00:00Z {line}\n" for line in events)
        os.makedirs(os.path.join(folder, "background"))
        with open(os.path.join(folder, "background", "queue.json"), "w") as out:
            json.dump(list(queue), out)
        with open(os.path.join(folder, "background", "sessions.json"), "w") as out:
            json.dump(sessions or {}, out)
        return folder

    def held(self, why):
        return f"api PR 7 (9 lines): pushed abc · review: notify only ({why})"

    def test_a_pr_held_by_the_daily_limit_is_taken_again(self):
        import autoagain
        last = autoagain.last_decisions(self.state([self.held("daily limit 2 reached")]))
        found = autoagain.candidates("api", ["PR 7 (9 lines): pushed abc"], [], last, set())
        self.assertEqual([(number, lines, what) for _, number, lines, what in found], [(7, 9, "daily limit")])

    def test_a_short_passs_line_does_not_replace_the_decision(self):
        import autoagain
        events = [self.held("daily limit 2 reached"), "api PR 7 (9 lines): the checks fail · review: check investigation"]
        self.assertEqual(autoagain.last_decisions(self.state(events)), {("api", 7): "notify only (daily limit 2 reached)"})

    def test_one_held_by_its_repo_switch_says_switch(self):
        import autoagain
        what = lambda why: autoagain.held(f"notify only ({why})")   # noqa: E731
        self.assertEqual([what("repo off"), what("off"), what("rule"), what("over 400 lines")],
                         ["switch", "switch", "rule", "size limit"])

    def test_auto_first_look_and_outside_are_never_taken_again(self):
        import autoagain
        for decision in ("auto", prwatch.FIRST_LOOK, "notify only (outside 08:00–19:00)", "notify only (repo not configured)", ""):
            self.assertIsNone(autoagain.held(decision), decision)

    def test_a_fresh_line_or_a_queued_or_running_pr_is_left_alone(self):
        import autoagain
        events = [f"api PR {n} (9 lines): pushed abc · review: notify only (daily limit 2 reached)" for n in (1, 2, 3)]
        folder = self.state(events, queue=[{"repo": "api", "pr": 2}],
                            sessions={"api-3": {"repo": "api", "pr": 3}, "api-4": {"repo": "api", "pr": 1, "passEndedAt": "x"}})
        busy = autoagain.busy(folder)
        self.assertEqual(busy, {("api", 2), ("api", 3)})
        current = [f"PR {n} (9 lines): pushed abc" for n in (1, 2, 3)]
        found = autoagain.candidates("api", current, [current[0]], autoagain.last_decisions(folder), busy)
        self.assertEqual(found, [])
        self.assertEqual(autoagain.busy(temp_folder(self)), set())     # no files: nobody is busy

    def test_smallest_first_one_per_pr(self):
        import autoagain
        events = [f"api PR {n} ({n * 10} lines): pushed abc · review: notify only (rule)" for n in (9, 1)]
        current = ["PR 9 (90 lines): pushed abc", "PR 1 (10 lines): pushed abc", "PR 1 (10 lines): new replies from jo"]
        found = autoagain.candidates("api", current, [], autoagain.last_decisions(self.state(events)), set())
        self.assertEqual([(number, lines) for _, number, lines, _ in found], [(1, 10), (9, 90)])
        self.assertEqual(autoagain.line_of(1, 10), "PR 1 (10 lines): Auto review on again")
        self.assertEqual(autoagain.line_of(1, None), "PR 1: Auto review on again")


class AfterHours(unittest.TestCase):
    """Outside the working hours (here 22:00-06:30 in Tokyo, across midnight): the interval in force, when the
    next check starts, and what counts as late for the Health panel and the chip."""
    def setUp(self):
        local_zone(self, "Asia/Tokyo")
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = dict(prwatch.expand({"working_hours": {"from": "22:00", "to": "06:30"}}), state_dir=self.state)

    def test_the_interval_and_the_next_check(self):
        night, day = prwatch.parse_stamp("2026-09-28T14:00:00Z"), prwatch.parse_stamp("2026-09-27T22:00:00Z")
        self.assertEqual((prwatch.after_hours(self.config, night), prwatch.check_every(self.config, night)), (False, 60),
                         "23:00: inside, across midnight")
        self.assertEqual(prwatch.hours_edge(self.config, night), prwatch.parse_stamp("2026-09-28T13:00:00Z"))
        self.assertEqual((prwatch.after_hours(self.config, day), prwatch.check_every(self.config, day)), (True, 3600),
                         "07:00: outside, a check every hour")
        self.assertEqual(prwatch.hours_edge(self.config, day, began=False), prwatch.parse_stamp("2026-09-28T13:00:00Z"),
                         "they start again at 22:00 the same day")
        with open(os.path.join(self.state, prwatch.DONE_FILE), "w") as out:
            out.write("2026-09-27T21:40:00Z\n")                    # 06:40
        self.assertEqual(prwatch.next_check(self.config, day), "2026-09-27T22:40:00Z")
        off = dict(self.config, after_hours_interval=0)
        self.assertEqual((prwatch.check_every(off, day), prwatch.next_check(off, day)), (None, "2026-09-28T13:00:00Z"),
                         "Off: none until the hours start")
        manual = dict(self.config, check_interval=0)
        self.assertEqual((prwatch.check_every(manual, day), prwatch.next_check(manual, day)), (0, None), "Manual")
        self.assertIsNone(prwatch.next_check(self.config, night), "inside: the normal countdown")

    def test_a_long_night_is_not_late(self):
        start = prwatch.parse_stamp("2026-09-28T13:00:05Z")        # 22:00:05, the hours just began
        self.assertEqual(setup.unchecked_for(3605, self.config, start), 5, "counted from the start of the hours")
        self.assertEqual(prwatch.checks_due_since(self.config, "2026-09-28T12:00:00Z", start), "2026-09-28T13:00:00Z")
        self.assertIsNone(setup.unchecked_for(None, self.config, start), "no check yet: not late")
        day = prwatch.parse_stamp("2026-09-27T22:00:00Z")
        self.assertEqual(setup.unchecked_for(1800, self.config, day), 1800, "outside: from the last check")

    def test_a_config_from_before_keeps_its_hours_and_save_moves_them(self):
        before = {"auto_review": {"enabled": True, "hours": {"from": "09:00", "to": "17:00"}}}
        self.assertEqual(prwatch.expand(before)["working_hours"], {"on": True, "from": "09:00", "to": "17:00"})
        self.assertEqual(prwatch.hours_moved(before), {"auto_review": {"enabled": True},
                                                       "working_hours": {"on": True, "from": "09:00", "to": "17:00"}})


class WorkingHoursOptional(unittest.TestCase):
    """The working hours are optional: off (a new install) means always working, at any hour; a config with hours
    but no switch keeps them on; off keeps the two times for when they go on again (the maintainer: "working hours
    is quite limiting, I want it to be optional, if off then always working")."""
    REPO = {"name": "api", "auto_review": True}

    def setUp(self):
        local_zone(self, "Asia/Tokyo")
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        with open(os.path.join(self.state, prwatch.DONE_FILE), "w") as out:
            out.write("2026-09-27T17:58:00Z\n")                   # 02:58 in Tokyo
        self.night = prwatch.parse_stamp("2026-09-27T18:00:00Z")    # 03:00

    def test_off_at_three_in_the_morning_works_as_by_day(self):
        config = prwatch.expand({"state_dir": self.state})       # a new install: no hours saved
        self.assertEqual(config["working_hours"], {"on": False, "from": "08:00", "to": "19:00"})
        self.assertEqual(prwatch.working_hours(config, self.night.astimezone()),
                         {"on": False, "from": "08:00", "to": "19:00", "window": "always", "active": True, "text": "always"})
        self.assertEqual((prwatch.after_hours(config, self.night), prwatch.check_every(config, self.night),
                          prwatch.next_check(config, self.night), prwatch.hours_edge(config, self.night),
                          prwatch.after_hours_idle(config, self.night)), (False, 60, None, None, False),
                         "every check at the interval, no slow check, no start of the hours")
        self.assertEqual(prwatch.review_decision(config, self.REPO, 10, 0, self.night.astimezone()), (True, "auto"),
                         "a pass starts at any hour")
        on = prwatch.expand({"state_dir": self.state, "working_hours": {"on": True, "from": "08:00", "to": "19:00"}})
        self.assertEqual((prwatch.after_hours(on, self.night), prwatch.check_every(on, self.night)), (True, 3600))
        self.assertEqual(prwatch.review_decision(on, self.REPO, 10, 0, self.night.astimezone()),
                         (False, "notify only (outside 08:00–19:00)"), "on: today's rules")

    def test_an_old_config_keeps_them_on_and_off_keeps_the_times(self):
        self.assertTrue(prwatch.expand({"working_hours": {"from": "09:00", "to": "17:00"}})["working_hours"]["on"])
        self.assertTrue(prwatch.expand({"working_hours": {"from": "00:00", "to": "00:00"}})["working_hours"]["on"])
        off = prwatch.expand({"working_hours": {"on": False, "from": "09:00", "to": "17:00"}})
        self.assertEqual(off["working_hours"], {"on": False, "from": "09:00", "to": "17:00"})
        self.assertEqual(prwatch.hours_moved({"working_hours": {"from": "09:00", "to": "17:00"}})["working_hours"],
                         {"on": True, "from": "09:00", "to": "17:00"}, "Settings shows the switch as it is in force")
        self.assertEqual(prwatch.hours_moved({"me": "octo"}), {"me": "octo"}, "none saved: Settings shows the default, off")

    def test_setup_saves_the_switch_and_the_after_hours_interval_takes_one_minute(self):
        base = {"me": "octo", "repos": [{"repo": "acme/api"}], "state_dir": self.state, "tickets_dir": self.state}
        errors, clean = setup.validate(dict(base), remote=False)
        self.assertEqual((clean["working_hours"], errors.get("after_hours_interval")),
                         ({"on": False, "from": "08:00", "to": "19:00"}, None), "a new install: off")
        errors, clean = setup.validate(dict(base, working_hours={"from": "09:00", "to": "17:00"}, after_hours_interval=60),
                                       remote=False)
        self.assertEqual((clean["working_hours"]["on"], clean["after_hours_interval"], errors.get("after_hours_interval")),
                         (True, 60, None), "hours saved before the switch: on; 1 min after hours is fine")
        errors, _ = setup.validate(dict(base, after_hours_interval=59), remote=False)
        self.assertEqual(errors.get("after_hours_interval"), "at least 1 min, or Manual")
        _, clean = setup.validate(dict(base, after_hours_interval=0), remote=False)
        self.assertEqual(clean["after_hours_interval"], 0, "Manual after hours")


class MergedKeep(unittest.TestCase):
    """Merged PRs stay for (merged_keep): a time field in Settings, General; config.json in seconds, default 1 day,
    Off (0) shows none; Save keeps it and refuses less than a minute (the maintainer: "with an expiration period
    configurable in settings, default 1d")."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.base = {"me": "octo", "repos": [{"repo": "acme/api"}], "state_dir": self.state, "tickets_dir": self.state}

    def test_one_day_by_default_saved_in_seconds_off_allowed_under_a_minute_refused(self):
        self.assertEqual(prwatch.expand({})["merged_keep"], 86400)
        errors, clean = setup.validate(dict(self.base), remote=False)
        self.assertEqual((clean["merged_keep"], errors.get("merged_keep")), (86400, None))
        errors, clean = setup.validate(dict(self.base, merged_keep=3 * 86400), remote=False)
        self.assertEqual((clean["merged_keep"], errors.get("merged_keep")), (259200, None))
        self.assertEqual(setup.validate(dict(self.base, merged_keep=0), remote=False)[1]["merged_keep"], 0)
        self.assertEqual(setup.validate(dict(self.base, merged_keep=30), remote=False)[0].get("merged_keep"),
                         "at least 1 min, or Off")


class Times(unittest.TestCase):
    """prwatch.when(): a time as every page says it, in the local time zone (here Tokyo: no summer time); the
    dashboard's when() says the same (test_pages)."""
    def setUp(self):
        local_zone(self, "Asia/Tokyo")

    def test_today_the_time_then_yesterday_the_weekday_and_the_date(self):
        now = prwatch.parse_stamp("2026-09-28T03:00:00Z")          # Monday 28 Sept, 12:00 in Tokyo
        said = {stamp: prwatch.when(stamp, now) for stamp in (
            "2026-09-28T00:30:00Z", "2026-09-27T15:00:00Z", "2026-09-27T14:59:00Z", "2026-09-26T05:41:00Z",
            "2026-09-22T05:41:00Z", "2026-09-21T05:41:00Z", "2026-09-29T00:00:00Z", "2026-10-02T00:00:00Z",
            "2025-12-31T05:41:00Z")}
        self.assertEqual(list(said.values()), [
            "09:30", "00:00",                                  # today, also its first minute (the day before in UTC)
            "yesterday 23:59", "Sat 14:41", "Tue 14:41",       # the weekday up to 6 days back
            "21 Sept 14:41",                                   # 7 days back: the date, not today's weekday
            "tomorrow 09:00", "Fri 09:00",                     # ahead (the end of a timed pause)
            "31 Dec 2025 14:41"])                              # another year: with it
        with mock.patch.dict(os.environ, {"PR_WATCH_NOW": "2026-09-28T03:00:00Z"}):
            self.assertEqual(prwatch.when("2026-09-26T05:41:00Z"), "Sat 14:41", "no now: the clock")

    def test_a_still_failing_notification_says_its_time_as_of_when_it_is_sent(self):
        record = {"message": "web watch failed: HTTP 500", "source": "watcher", "severity": "error", "notice": "still",
                  "firstSeen": "2026-09-20T14:30:00Z", "noticeAt": "2026-09-20T15:10:00Z"}   # 23:30 and 00:10 in Tokyo
        self.assertEqual(prwatch.notice_text(record),
                         ("Still failing since yesterday 23:30: web watch failed: HTTP 500", "Error · watcher"))


def git_clone(test, folder, remote=None):
    """A git repo at `folder` (made), its origin `remote` when given."""
    os.makedirs(folder, exist_ok=True)
    for args in [["init", "-q"]] + ([["remote", "add", "origin", remote]] if remote else []):
        subprocess.run(["git", "-C", folder] + args, check=True, capture_output=True)
    return folder


OLD_HOOK = {"type": "command", "command": "PR_WATCH_CONFIG=/old/config.json '/Applications/PR Watch.app/Contents/"
                                          "Resources/pr-watch/bin/session-start.sh'"}
THEIRS = {"type": "command", "command": "~/bin/my-own-hook.sh"}


class Hook(unittest.TestCase):
    """Nothing written into your repos: the PR list for sessions you open is one hook in ~/.claude/settings.json."""

    def setUp(self):
        self.home = temp_folder(self)
        self.config = {"state_dir": os.path.join(self.home, "state"), "label": "x.pr-watch"}
        patch = mock.patch.object(setup, "HOME", self.home)
        patch.start()
        self.addCleanup(patch.stop)
        self.path = os.path.join(self.home, ".claude", "settings.json")

    def settings(self):
        with open(self.path) as source:
            return json.load(source)

    def test_one_hook_at_user_level_keeps_the_rest_and_backs_up_into_the_state_folder(self):
        os.makedirs(os.path.dirname(self.path))
        mine = {"permissions": {"allow": ["Bash(ls:*)"]}, "hooks": {"SessionStart": [{"hooks": [THEIRS]}]}}
        with open(self.path, "w") as out:
            json.dump(mine, out)
        self.assertEqual(setup.merge_hook(dry=True, config=self.config)[0], "would add")
        self.assertEqual(self.settings(), mine, "a dry run writes nothing")
        status, _, backup = setup.merge_hook(config=self.config)
        self.assertEqual(status, "added")
        self.assertEqual(os.path.dirname(backup), os.path.join(self.config["state_dir"], "backups"))
        with open(backup) as source:
            self.assertEqual(json.load(source), mine)
        merged = self.settings()
        self.assertEqual(merged["permissions"], mine["permissions"])
        commands = [hook["command"] for group in merged["hooks"]["SessionStart"] for hook in group["hooks"]]
        self.assertEqual(len(commands), 2)
        self.assertEqual(commands[0], THEIRS["command"])
        self.assertIn(REPO + "/bin/session-start.sh", commands[1])
        self.assertEqual(setup.merge_hook(config=self.config)[0], "present", "once")
        self.assertEqual(os.listdir(os.path.dirname(self.path)), ["settings.json"], "no backup next to it")
        self.assertEqual(setup.merge_hook(remove=True, config=self.config)[0], "removed")
        self.assertEqual(self.settings(), mine, "only pr-watch's hook goes")
        self.assertEqual(setup.merge_hook(remove=True, config=self.config)[0], "absent")

    def test_the_one_hook_also_runs_at_each_prompt_and_an_older_install_gets_it(self):
        os.makedirs(os.path.dirname(self.path))
        theirs = {"hooks": {"SessionStart": [{"hooks": [dict(OLD_HOOK, command=setup.hook_command())]}],
                            "UserPromptSubmit": [{"matcher": "", "hooks": [THEIRS]}]}}
        with open(self.path, "w") as out:
            json.dump(theirs, out)
        self.assertEqual(setup.merge_hook(config=self.config)[0], "added", "a version before had only SessionStart")
        hooks = self.settings()["hooks"]
        for event in ("SessionStart", "UserPromptSubmit"):
            ours = [hook["command"] for group in hooks[event] for hook in group["hooks"] if setup.our_hook(hook)]
            self.assertEqual(ours, [setup.hook_command()], event)
        self.assertEqual(hooks["UserPromptSubmit"][0], {"matcher": "", "hooks": [THEIRS]}, "yours stays as it was")
        self.assertEqual(setup.merge_hook(config=self.config)[0], "present")
        self.assertEqual(setup.merge_hook(remove=True, config=self.config)[0], "removed")
        self.assertEqual(self.settings(), {"hooks": {"UserPromptSubmit": [{"matcher": "", "hooks": [THEIRS]}]}})

    def test_an_older_path_is_pointed_here_and_a_broken_file_left_alone(self):
        os.makedirs(os.path.dirname(self.path))
        with open(self.path, "w") as out:
            json.dump({"hooks": {"SessionStart": [{"hooks": [OLD_HOOK]}, {"hooks": [dict(OLD_HOOK)]}]}}, out)
        self.assertEqual(setup.merge_hook(config=self.config)[0], "added")
        starts = self.settings()["hooks"]["SessionStart"]
        self.assertEqual([[hook["command"] for hook in group["hooks"]] for group in starts], [[setup.hook_command()]])
        with open(self.path, "w") as out:
            out.write("{not json")
        self.assertTrue(setup.merge_hook(config=self.config)[0].startswith("failed: "))
        with open(self.path) as source:
            self.assertEqual(source.read(), "{not json")

    def test_rules_carry_the_real_paths(self):
        # Edit rules are paths as Claude Code reads them: "~/..." under the home folder; Bash rules are commands,
        # the path as typed. No rule for a file in a repo: nothing is written there
        self.assertEqual(setup.rules({"label": "x.pr-watch"}),
                         ['"Bash(launchctl:*)"', '"Bash(plutil:*)"', f'"Edit(~/Library/LaunchAgents/x.pr-watch.plist)"',
                          f'"Bash({REPO}/install.sh:*)"', f'"Bash({REPO}/bin/pr-watch-ctl.sh:*)"'])
        self.assertEqual(setup.rule_path("/tmp/some-repo"), "//tmp/some-repo")

    def old_repo(self, name, settings, tracked=()):
        """A clone with what an older version wrote in .claude/: `settings` as settings.local.json, two of its
        backups, and `tracked` (names in .claude/) committed."""
        folder = git_clone(self, os.path.join(self.home, "code", name))
        claude = os.path.join(folder, ".claude")
        os.makedirs(claude)
        with open(os.path.join(claude, "settings.local.json"), "w") as out:
            json.dump(settings, out)
        for backup in ("settings.local.json.bak-20260901101010", "settings.local.json.bak-before-pr-watch-cleanup"):
            with open(os.path.join(claude, backup), "w") as out:
                out.write("{}")
        for name in tracked:
            subprocess.run(["git", "-C", folder, "add", "-f", ".claude/" + name], check=True, capture_output=True)
        return folder

    def test_clean_up_takes_out_only_what_pr_watch_wrote(self):
        mine = {"permissions": {"allow": ["Bash(ls:*)"]}, "hooks": {"SessionStart": [{"hooks": [THEIRS, OLD_HOOK]}]}}
        kept = self.old_repo("api", mine)
        os.makedirs(os.path.join(kept, ".claude", "agents"))
        self.assertEqual(setup.clean_repo(kept, dry=True)[0], True)
        self.assertEqual(len(os.listdir(os.path.join(kept, ".claude"))), 4, "a dry run changes nothing")
        had, done = setup.clean_repo(kept)
        self.assertTrue(had, done)
        self.assertEqual(sorted(os.listdir(os.path.join(kept, ".claude"))), ["agents", "settings.local.json"])
        with open(os.path.join(kept, ".claude", "settings.local.json")) as source:
            self.assertEqual(json.load(source), {"permissions": {"allow": ["Bash(ls:*)"]},
                                                 "hooks": {"SessionStart": [{"hooks": [THEIRS]}]}})
        gone = self.old_repo("web", {"hooks": {"SessionStart": [{"hooks": [OLD_HOOK]}]}})
        self.assertEqual(setup.clean_repo(gone)[0], True)
        self.assertEqual(os.listdir(gone), [".git"], "an emptied file goes, then the emptied .claude/")
        mine = {"hooks": {"SessionStart": [{"hooks": [OLD_HOOK]}]}}
        tracked = self.old_repo("jobs", mine, tracked=("settings.local.json", "settings.local.json.bak-20260901101010"))
        self.assertFalse(setup.clean_repo(tracked)[0], "left working there: no second hook for it")
        self.assertEqual(sorted(os.listdir(os.path.join(tracked, ".claude"))),
                         ["settings.local.json", "settings.local.json.bak-20260901101010"], "git tracks them")
        with open(os.path.join(tracked, ".claude", "settings.local.json")) as source:
            self.assertEqual(json.load(source), mine)
        self.assertEqual(setup.clean_repo(os.path.join(self.home, "code", "none")), (False, []))

    def test_an_update_moves_old_hooks_to_the_one_switch(self):
        folder = self.old_repo("api", {"hooks": {"SessionStart": [{"hooks": [OLD_HOOK]}]}})
        raw = {"me": "octo", "state_dir": self.config["state_dir"], "repos": [{"repo": "acme/api", "folder": folder}]}
        os.makedirs(self.config["state_dir"])
        config_file = os.path.join(self.config["state_dir"], "config.json")   # the state folder is the config's own
        with open(config_file, "w") as out:
            json.dump(raw, out)
        with mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": config_file}):
            config = prwatch.load()
            self.assertTrue(setup.old_hooks(config))
            self.assertIn("would switch on", " ".join(setup.clean_repos(config, dry=True)))
            self.assertEqual(os.listdir(os.path.join(folder, ".claude")).__len__(), 3)
            steps = setup.clean_repos(config)
            self.assertFalse(setup.old_hooks(config))
            self.assertIs(prwatch.read_raw()["session_list"], True, steps)
        self.assertEqual(os.listdir(folder), [".git"])
        self.assertEqual(len(self.settings()["hooks"]["SessionStart"]), 1)
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            self.assertIn(f"pr-watch cleaned {os.path.realpath(folder)}/.claude: ", source.read())

    def test_the_hook_finds_the_repo_by_its_git_origin(self):
        config = {"session_list": True, "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"},
                                                  {"name": "svc", "repo": "Team/Svc", "host": "ghe.example.com"}]}
        code = os.path.join(self.home, "code")
        cases = {"https://github.com/acme/api.git": "api", "git@github.com:acme/api.git": "api",
                 "ssh://git@ghe.example.com:22/team/svc": "svc", "https://ghe.example.com/team/svc/": "svc",
                 "https://github.com/acme/other.git": None, "https://gitlab.com/acme/api.git": None,
                 "/some/local/path": None}
        for index, (remote, wanted) in enumerate(cases.items()):
            folder = git_clone(self, os.path.join(code, str(index)), remote)
            found = prwatch.session_repo(config, folder)
            self.assertEqual(found and found["name"], wanted, remote)
        inside = os.path.join(code, "0", "src", "deep")
        os.makedirs(inside)
        self.assertEqual(prwatch.session_repo(config, inside)["name"], "api", "a subfolder counts")
        self.assertIsNone(prwatch.session_repo(config, self.home), "not a clone")
        self.assertIsNone(prwatch.session_repo(dict(config, session_list=False), os.path.join(code, "0")), "off")

    def test_pr_watch_copies_keep_claude_out_of_git(self):
        import background
        folder = git_clone(self, os.path.join(self.home, "copy"))
        exclude = os.path.join(folder, ".git", "info", "exclude")
        with open(exclude, "w") as out:
            out.write("*.log")                              # no newline at the end
        background.exclude_claude(folder)
        background.exclude_claude(folder)
        with open(exclude) as source:
            self.assertEqual(source.read(), "*.log\n.claude/\n")

    def test_two_presses_in_one_second_keep_every_backup(self):
        home = temp_folder(self)
        os.makedirs(os.path.join(home, ".claude"))
        path = os.path.join(home, ".claude", "settings.json")
        with open(path, "w") as out:
            json.dump({"a": 1}, out)

        class Now(datetime):                              # the same second each time
            @classmethod
            def now(cls, tz=None):
                return datetime(2026, 9, 26, 16, 30, 24)
        with mock.patch.object(setup, "HOME", home), mock.patch.object(setup, "datetime", Now):
            backups = [setup.merge_rules([rule])[2] for rule in ("Bash(a)", "Bash(b)", "Bash(c)")]
        stamp = os.path.join(prwatch.load(allow_missing=True)["state_dir"], "backups", "settings.json.20260926163024")
        self.assertEqual(backups, [stamp, stamp + "-2", stamp + "-3"])
        kept = []
        for backup in backups:
            with open(backup) as source:
                kept.append(json.load(source))
        self.assertEqual(kept, [{"a": 1}, {"a": 1, "permissions": {"allow": ["Bash(a)"]}},
                                {"a": 1, "permissions": {"allow": ["Bash(a)", "Bash(b)"]}}], "the first one is the original")


class Support(unittest.TestCase):
    """Buy me a coffee: the details come only from support.json; missing or empty hides the button."""

    def support_from(self, content):
        folder = temp_folder(self)
        path = os.path.join(folder, "support.json")
        if content is not None:
            with open(path, "w") as out:
                out.write(content)
        old, server.SUPPORT_FILE = server.SUPPORT_FILE, path
        try:
            return server.support_info()
        finally:
            server.SUPPORT_FILE = old

    def test_missing_empty_or_silent_file_hides_it(self):
        for content in (None, "", "{}", "[]", "not json", '{"label": "Buy me a coffee", "note": "thanks"}',
                        '{"method": "  ", "phone": ""}'):
            with self.subTest(content=content):
                self.assertIsNone(self.support_from(content))

    def test_details_are_read_and_the_label_has_a_default(self):
        info = self.support_from(json.dumps({"method": "Bank transfer", "phone": "+10 000", "extra": "ignored"}))
        self.assertEqual(info, {"label": "Buy me a coffee", "method": "Bank transfer", "phone": "+10 000", "note": ""})
        info = self.support_from(json.dumps({"label": "Tip jar", "phone": 12345}))
        self.assertEqual((info["label"], info["phone"]), ("Tip jar", "12345"))

    def test_the_tracked_file_is_shown(self):
        self.assertIsNotNone(server.support_info(), "support.json in the repo has the maintainer's details")


class PageRequestFails(unittest.TestCase):
    """A page request that raises answers 500 and leaves one record in the Errors panel, never dies in its thread
    with its error only in the dashboard's own log."""

    def test_a_get_that_raises_answers_500_and_one_record(self):
        old, server.WATCH_DIR = server.WATCH_DIR, temp_folder(self)
        self.addCleanup(setattr, server, "WATCH_DIR", old)
        for attempt in range(2):
            handler, sent = object.__new__(server.Handler), []
            handler.path = "/api/status?t=secret-token"
            handler.get = mock.Mock(side_effect=KeyError("repos"))
            handler.send = lambda code, body, *rest, sent=sent: sent.append((code, body))
            handler.do_GET()
            self.assertEqual(sent, [(500, {"error": "failed", "message": "/api/status failed: 'repos'"})])
        [record] = prwatch.read_errors(server.WATCH_DIR)
        self.assertEqual((record["source"], record["severity"], record["count"]), ("dashboard", "error", 2))
        self.assertEqual(record["message"], "The page request /api/status failed: 'repos'")
        self.assertIn("KeyError", record["detail"])
        self.assertNotIn("secret-token", json.dumps(record))

    def test_a_page_that_went_away_is_no_error(self):
        old, server.WATCH_DIR = server.WATCH_DIR, temp_folder(self)
        self.addCleanup(setattr, server, "WATCH_DIR", old)
        handler = object.__new__(server.Handler)
        handler.path = "/"
        handler.get = mock.Mock(side_effect=BrokenPipeError())
        handler.send = mock.Mock()
        handler.do_GET()
        handler.send.assert_not_called()
        self.assertEqual(prwatch.read_errors(server.WATCH_DIR), [])

    def test_an_address_that_does_not_parse_answers_400_and_no_record(self):
        """urlparse raises on it ("Invalid IPv6 URL"): before, the 500 path raised again and the thread died; a
        device without the token must not write records either."""
        old, server.WATCH_DIR = server.WATCH_DIR, temp_folder(self)
        self.addCleanup(setattr, server, "WATCH_DIR", old)
        handler, sent = object.__new__(server.Handler), []
        handler.path = "//[x/"
        handler.send = lambda code, body, *rest: sent.append((code, body))
        handler.do_GET()
        self.assertEqual(sent, [(400, {"error": "bad address"})])
        self.assertEqual(prwatch.read_errors(server.WATCH_DIR), [])


class IntervalWords(unittest.TestCase):
    def test_presets_in_words(self):
        self.assertEqual([server.intervals.text(s) for s in server.intervals.PRESETS],
                         ["manual", "1 min", "5 min", "15 min", "30 min", "1 h"])
        self.assertEqual(server.intervals.text(90), "90 s")


class TeamPresets(unittest.TestCase):
    """The team presets: the built-in file keeps its format, a wrong file is named, and applying one adds and
    switches, never removes (tests/fixtures/presets.json, not the built-in file)."""
    BUILT_IN = os.path.join(REPO, "presets", "default-presets.json")
    FIXTURE = os.path.join(TESTS, "fixtures", "presets.json")
    CONFIG = {"github_host": "github.com", "me": "octo", "check_interval": 60, "jira_team": "",
              "auto_review": {"enabled": True, "hours": {"from": "00:00", "to": "00:00"}},
              "repos": [{"repo": "acme/api", "name": "api"}, {"repo": "acme/web", "name": "web"},
                        {"repo": "acme/tools", "name": "tools", "auto_review": False}]}

    def presets_from(self, content):
        folder = temp_folder(self)
        path = os.path.join(folder, "presets.json")
        if content is not None:
            with open(path, "w") as out:
                out.write(content)
        old, server.PRESETS_FILE = server.PRESETS_FILE, path
        try:
            return server.team_presets()
        finally:
            server.PRESETS_FILE = old

    def preset(self, title):
        with open(self.FIXTURE) as source:
            found = self.presets_from(source.read())
        return next(p for p in found["presets"] if p["title"] == title)

    def test_the_built_in_file_keeps_its_format(self):
        with open(self.BUILT_IN) as source:
            raw = json.load(source)
        self.assertEqual(server.preset_problems(raw), [])
        self.assertTrue(raw["presets"], "at least one team")
        for preset in raw["presets"]:
            repos = [entry["repo"].lower() for entry in preset["repos"]]
            self.assertEqual(len(repos), len(set(repos)), preset["title"])
            for entry in preset["repos"]:
                self.assertTrue(entry["evidence"].strip(), entry["repo"])
                self.assertTrue(entry["repo"].startswith(raw["org"] + "/"), entry["repo"])
        titles = [preset["title"].lower() for preset in raw["presets"]]
        self.assertEqual(len(titles), len(set(titles)))
        self.assertIsNone(self.presets_from(json.dumps(raw))["error"])

    def test_a_missing_file_has_no_presets_and_a_wrong_one_says_why(self):
        self.assertEqual(self.presets_from(None), {"host": None, "org": None, "presets": [], "error": None})
        self.assertIn("not readable", self.presets_from("{not json")["error"])
        with open(self.FIXTURE) as source:
            raw = json.load(source)
        entry = raw["presets"][0]["repos"][0]
        wrong = [("evidence", " ", "Rockets: acme/api: no evidence"),
                 ("repo", "acme/web", "Rockets: acme/web: listed twice"),
                 ("name", "web", "Rockets: acme/web: short name must be unique, letters/digits/dashes"),
                 ("auto_review", "yes", "Rockets: acme/api: auto_review is true or false"),
                 ("repo", "api", "Rockets: api: not owner/name")]
        for key, value, said in wrong:
            with self.subTest(key=key):
                broken = json.loads(json.dumps(raw))
                broken["presets"][0]["repos"][0] = dict(entry, **{key: value})
                self.assertIn(said, server.preset_problems(broken))
                found = self.presets_from(json.dumps(broken))
                self.assertEqual(found["presets"], [])
                self.assertIn(said, found["error"])
        broken = json.loads(json.dumps(raw))
        broken["presets"][1].update(title="rockets", hours={"from": "25:00", "to": "17:00"}, check_interval=10)
        broken["presets"].append({"title": "Empty", "repos": []})
        self.assertEqual(server.preset_problems(broken)[-4:], [
            "rockets: listed twice", "rockets: hours: from and to, a time of day, 24 h (HH:MM, e.g. 08:00)",
            "rockets: check_interval: at least 30 seconds, or Manual", "Empty: no repos"])

    def test_applying_adds_and_switches_and_removes_nothing(self):
        before = json.dumps(self.CONFIG)
        merged, changes = server.apply_preset(self.CONFIG, self.preset("Rockets"))
        self.assertEqual(json.dumps(self.CONFIG), before, "the config given is not changed")
        self.assertEqual([entry["repo"] for entry in merged["repos"]], ["acme/api", "acme/web", "acme/tools", "acme/jobs"])
        self.assertEqual(merged["repos"][1], {"repo": "acme/web", "name": "web", "auto_review": False})
        self.assertEqual(merged["repos"][2], self.CONFIG["repos"][2], "not in the preset: kept as it is")
        self.assertEqual(merged["repos"][3], {"repo": "acme/jobs", "name": "jobs"}, "a preset's blocker is ignored")
        self.assertEqual([(entry["name"], entry["host"], entry["evidence"]) for entry in changes["added"]],
                         [("jobs", None, "CODEOWNERS: * @acme/rockets")])
        self.assertEqual([(entry["name"], entry["what"]) for entry in changes["changed"]],
                         [("web", ["automatic review on → off"])])
        self.assertEqual((changes["same"], changes["kept"]), (["api"], ["tools"]))
        self.assertEqual(changes["settings"], [
            {"what": "Working hours", "from": "all day", "to": "09:00–17:00"},
            {"what": "Check PRs every", "from": "1 min", "to": "5 min"},
            {"what": "Jira team", "from": "none", "to": "ACME-Rockets"}])
        self.assertEqual((merged["check_interval"], merged["auto_review"], merged["jira_team"]),
                         (300, {"enabled": True}, "ACME-Rockets"))
        self.assertEqual(merged["working_hours"], {"on": True, "from": "09:00", "to": "17:00"},
                         "the hours of before move here, and a team's hours are on")
        again, changes = server.apply_preset(merged, self.preset("Rockets"))
        self.assertEqual((again, [changes[key] for key in ("added", "changed", "settings")]), (merged, [[], [], []]),
                         "applied twice: nothing more to change")

    def test_groups_and_rules_are_added_and_a_rule_on_the_same_repo_and_author_takes_the_preset_s(self):
        """Team presets carry the groups and levels (a built-in one: another team's developers in a shared repo,
        Comments only)."""
        preset = dict(self.preset("Rockets"), groups={"dotnet": ["lena", "mia"]}, rules=[
            {"repo": "acme/api", "group": "dotnet", "review_level": "comments"},
            {"author": "bot-1", "review_level": "none"}])
        self.assertEqual(server.preset_checks(preset), [])
        self.assertEqual(server.kept_preset(preset, "github.com")["rules"], preset["rules"])
        self.assertEqual(server.kept_preset(dict(preset, check_interval=0), "github.com")["check_interval"], 0,
                         "a preset set to Manual keeps it")
        config = dict(self.CONFIG, groups={"dotnet": ["Lena", "ana"], "mine": ["zed"]}, rules=[
            {"repo": "acme/api", "group": "dotnet", "review_level": "none", "auto_approve": True},
            {"repo": "web", "review_level": "none"}])
        merged, changes = server.apply_preset(config, preset)
        self.assertEqual(merged["groups"], {"dotnet": ["Lena", "ana", "mia"], "mine": ["zed"]}, "logins added only")
        self.assertEqual(merged["rules"], [
            {"repo": "acme/api", "group": "dotnet", "review_level": "comments", "auto_approve": True},
            {"repo": "web", "review_level": "none"}, {"author": "bot-1", "review_level": "none"}])
        said = [x for x in changes["settings"] if x["what"].startswith(("Group", "Rule"))]
        self.assertEqual(said, [
            {"what": "Group dotnet", "from": "Lena, ana", "to": "Lena, ana, mia"},
            {"what": "Rule api · dotnet", "from": "Not reviewed, approve when clear", "to": "Comments only, approve when clear"},
            {"what": "Rule bot-1", "from": "none", "to": "Not reviewed"}])
        broken = dict(preset, rules=[{"repo": "acme/api", "group": "nobody", "review_level": "comments"}])
        self.assertEqual(server.preset_checks(broken), [("rules", "rule 1: no group named nobody")])
        with open(self.BUILT_IN) as source:
            built_in = json.load(source)
        [(preset, rule)] = [(preset, rule) for preset in built_in["presets"] for rule in preset.get("rules", [])]
        self.assertEqual(rule["review_level"], "comments")
        self.assertIn(rule["repo"], [entry["repo"] for entry in preset["repos"]], "a repo of the same preset")
        self.assertTrue(preset["groups"][rule["group"]], "its group, with its logins")

    def test_a_jira_team_you_have_stays_and_a_taken_name_gets_a_number(self):
        moons = self.preset("Moons")
        preset = dict(moons, host="github.example.com", jira_team="ACME-Moons",
                      repos=[dict(moons["repos"][0], repo="moon/api", name="api")])
        merged, changes = server.apply_preset(dict(self.CONFIG, jira_team="ACME-Suns"), preset)
        self.assertEqual(merged["repos"][-1], {"repo": "moon/api", "name": "api-2", "host": "github.example.com"})
        self.assertEqual([(entry["name"], entry["host"]) for entry in changes["added"]], [("api-2", "github.example.com")])
        self.assertEqual((merged["jira_team"], merged["github_host"], changes["settings"]), ("ACME-Suns", "github.com", []))

    def test_with_no_repo_yet_the_preset_host_becomes_the_default(self):
        preset = dict(self.preset("Moons"), host="github.example.com")
        merged, changes = server.apply_preset({"github_host": "github.com", "repos": []}, preset)
        self.assertEqual((merged["github_host"], merged["repos"]),
                         ("github.example.com", [{"repo": "acme/tools", "name": "tools"}]))
        self.assertEqual(changes["settings"], [{"what": "GitHub host", "from": "github.com", "to": "github.example.com"}])

    def test_a_repo_on_its_own_host_is_found_there(self):
        preset = dict(self.preset("Rockets"), host="github.example.com")
        config = dict(self.CONFIG, repos=[dict(self.CONFIG["repos"][0], host="github.example.com"), self.CONFIG["repos"][1]])
        merged, changes = server.apply_preset(config, preset)
        self.assertEqual(merged["repos"][0], config["repos"][0], "watched there already: not added again")
        self.assertEqual((changes["same"], changes["kept"]), (["api"], ["web"]))
        self.assertEqual([(entry["repo"], entry["name"], entry["host"]) for entry in changes["added"]],
                         [("acme/web", "web-2", "github.example.com"), ("acme/jobs", "jobs", "github.example.com")],
                         "acme/web on github.com is another repo")
        self.assertEqual(len(merged["repos"]), 4)

    def test_a_preset_repo_that_names_its_own_host_is_watched_there(self):
        preset = dict(self.preset("Moons"), repos=[dict(self.preset("Moons")["repos"][0], host="github.example.com"),
                                                   dict(self.preset("Moons")["repos"][0], repo="acme/api", name="api",
                                                        auto_review=False)])
        merged, changes = server.apply_preset(self.CONFIG, preset)
        self.assertEqual(merged["repos"][-1], {"repo": "acme/tools", "name": "tools-2", "host": "github.example.com"},
                         "acme/tools on github.com is another repo")
        self.assertEqual([(entry["name"], entry["host"]) for entry in changes["added"]], [("tools-2", "github.example.com")])
        self.assertEqual([entry["name"] for entry in changes["changed"]], ["api"], "the others on the preset's host")

    def test_your_own_file_names_each_host_needs_no_evidence_and_lists_the_hidden(self):
        mine = {"title": "Suns", "host": "github.com", "repos": [
            {"repo": "acme/api", "name": "api", "auto_review": True},
            {"repo": "corp/one", "name": "one", "host": "github.example.com", "auto_review": True}]}
        self.assertEqual(server.preset_problems({"presets": [mine], "hidden": ["Moons"]}, local=True), [])
        self.assertEqual(server.preset_problems({"presets": [dict(mine, host="")], "hidden": "Moons"}, local=True),
                         ["hidden: a list of titles", "Suns: host: a host name, e.g. github.com"])
        self.assertEqual(server.preset_problems({"host": "github.com", "presets": [mine]}), [
            "Suns: each repo needs repo, name, auto_review, evidence"] * 2, "a built-in one needs its evidence")
        twice = dict(mine, repos=mine["repos"] + [dict(mine["repos"][1], name="one-2"), dict(mine["repos"][0], name="api-2",
                                                                                           host="github.example.com")])
        self.assertEqual(server.preset_problems({"presets": [twice]}, local=True), ["Suns: corp/one: listed twice"],
                         "the same repo on another host is another repo")

    def test_the_managers_form_is_tidied_and_checked_like_settings(self):
        form = {"title": " Suns ", "host": "", "jira_team": " ", "hours": {"from": "8:00", "to": ""},
                "check_interval": "10", "repos": [
                    {"repo": " acme/api ", "name": "", "host": "github.com", "blocker": True, "auto_review": False,
                     "evidence": " mine "},
                    {"repo": "api", "name": "api", "host": "github.example.com", "blocker": False, "auto_review": True,
                     "evidence": ""}]}
        preset = server.preset_from_form(form, "github.com")
        self.assertEqual(preset, {"title": "Suns", "host": "github.com", "jira_team": "", "repos": [
            {"repo": "acme/api", "name": "api", "auto_review": False, "evidence": "mine"},
            {"repo": "api", "name": "api", "auto_review": True, "evidence": "", "host": "github.example.com"}],
            "hours": {"from": "08:00", "to": ""}, "check_interval": 10})
        self.assertEqual(server.preset_checks(preset, local=True), [
            ("repos.1", "not owner/name"), ("repos.1", "short name must be unique, letters/digits/dashes"),
            ("hours", "from and to, a time of day, 24 h (HH:MM, e.g. 08:00)"),
            ("check_interval", "at least 30 seconds, or Manual")])
        empty = server.preset_from_form(dict(form, hours={"from": " ", "to": ""}, check_interval=""), "github.com")
        self.assertNotIn("hours", empty, "left empty: applying keeps yours")
        self.assertNotIn("check_interval", empty)
        self.assertEqual(server.preset_from_form(dict(form, check_interval="?"), "github.com")["check_interval"], "?",
                         "not a number: kept, so the check says so")



class JiraChanges(unittest.TestCase):
    """skills/jira-ticket/jira-changes.py: what changed in a ticket since the last look, without a new download.
    The parts that need no Jira: the baseline from the local export, the time formats, the text diff."""

    def setUp(self):
        spec = importlib.util.spec_from_file_location(
            "jira_changes", os.path.join(REPO, "skills", "jira-ticket", "jira-changes.py"))
        self.jira = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.jira)

    def test_the_baseline_is_the_export_of_that_issue(self):
        tickets = temp_folder(self)
        os.makedirs(os.path.join(tickets, "api", "ABC-1"))
        with open(os.path.join(tickets, "api", "ABC-1", "ABC-2.xml"), "w") as out:
            out.write("<rss><channel><updated>Mon, 1 Jan 2029 00:00:00 +0000</updated><item><key>ABC-2</key>"
                      "<updated>Fri, 25 Sep 2026 14:02:11 +0300</updated></item></channel></rss>")
        when, source = self.jira.export_updated(tickets, "ABC-2")
        self.assertEqual((when.astimezone(timezone.utc).isoformat(), source),
                         ("2026-09-25T11:02:11+00:00", "export api/ABC-1/ABC-2.xml"), "the item's date, not the feed's")
        self.assertEqual(self.jira.export_updated(tickets, "ABC-3"), (None, "no baseline"))

    def test_jira_times_and_a_text_diff(self):
        self.assertEqual(self.jira.parse_time("2026-09-28T17:35:22.123+0300").astimezone(timezone.utc).isoformat(),
                         "2026-09-28T14:35:22+00:00")
        self.assertIsNone(self.jira.parse_time(""))
        diff = self.jira.text_diff("Given a bet\nWhen it settles\n", "Given a bet\nWhen it is voided\n\n")
        self.assertEqual(diff.splitlines(), ["      -When it settles", "      +When it is voided"])
        long = self.jira.text_diff("", "\n".join(f"line {n}" for n in range(50)))
        self.assertTrue(long.endswith("… 10 more lines"), long[-40:])


if __name__ == "__main__":
    unittest.main()
