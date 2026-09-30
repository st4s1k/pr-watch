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
import prwatch  # noqa: E402
import server  # noqa: E402
import setup  # noqa: E402
from sandbox import local_zone  # noqa: E402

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
            "| | Step | What it does | State |\n|---|---|---|---|\n\nFinished 10:40 UTC.")   # review-status.py --final
LOOKALIKE = "Checks ran against the old schema only. Please add a migration test."   # a person's finding


class ReviewFacts(unittest.TestCase):
    def test_hold_is_found_and_real_findings_are_not(self):
        facts = server.review_facts(ME, 80, [review(1, "CHANGES_REQUESTED", "Please add a test.", minutes_ago=300),
                                             review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=40)],
                                    "https://github.com/acme/web/pull/80")
        self.assertTrue(facts["rebaseBlock"])
        self.assertEqual(facts["rebaseKind"], "old-main")
        self.assertEqual(facts["rebaseAsks"], 1)
        self.assertTrue(facts["rebaseUrl"].endswith("#pullrequestreview-2"))
        self.assertFalse(facts["liveLock"])

    def test_a_finding_that_starts_like_a_hold_is_a_finding(self):
        facts = server.review_facts(ME, 81, [review(3, "CHANGES_REQUESTED", LOOKALIKE)], "https://x/pull/81")
        self.assertFalse(facts["rebaseBlock"], "Unblock would dismiss a real finding")
        self.assertEqual(facts["rebaseAsks"], 0)
        self.assertTrue(facts["changesRequested"])
        self.assertEqual(facts["changesBy"], ["octo"])
        self.assertFalse(prwatch.is_guard_ask(LOOKALIKE))
        self.assertFalse(prwatch.is_guard_ask("The branch conflicts with main in the footer, please look."))
        self.assertTrue(prwatch.is_guard_ask(HOLD))

    def test_lock_is_parsed_and_never_counts_as_changes_requested(self):
        body = ("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜ looking for problems\n\n"
                "⏳ **Waiting for:** the verify checks\n\nUpdated 10:00 UTC.")
        facts = server.review_facts(ME, 214, [review(5, "CHANGES_REQUESTED", body)], "https://x/pull/214")
        self.assertTrue(facts["liveLock"])
        self.assertFalse(facts["changesRequested"])
        lock = facts["lock"]
        self.assertEqual((lock["step"], lock["of"], lock["name"]), (4, 6, "Find"))
        self.assertEqual(lock["detail"], "looking for problems")
        self.assertEqual(lock["waiting"], "the verify checks")
        self.assertTrue(lock["url"].endswith("#pullrequestreview-5"))

    def test_own_finding_under_a_hold_stays_on_the_card(self):
        """Item: a guard hold posted on top of my own finding hid it, before and after Unblock."""
        finding = review(1, "CHANGES_REQUESTED", "The header overlaps the menu. Please add a test.", minutes_ago=300)
        hold = review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=40)
        facts = server.review_facts(ME, 80, [finding, hold], "https://x/pull/80")
        self.assertTrue(facts["changesRequested"], "my finding is hidden by the hold")
        self.assertEqual(facts["changesBy"], ["octo"])
        self.assertTrue(facts["changesUrl"].endswith("#pullrequestreview-1"))
        self.assertTrue(facts["rebaseBlock"])
        self.assertTrue(facts["holdOverFinding"], "Unblock would lift my finding")
        card = dict(facts, ci={"state": "green"}, mergeable="MERGEABLE", defaultBranch="main")
        self.assertEqual(server.reason_of(card, server.turn_of(card)), "Author must fix: changes requested by octo")
        self.assertEqual(server.since_of(card, "author", []), finding["submitted_at"])
        # the hold dismissed on top of it (an Unblock from before this rule): the finding is still shown
        dismissed = dict(hold, state="DISMISSED")
        facts = server.review_facts(ME, 80, [finding, dismissed], "https://x/pull/80")
        self.assertTrue(facts["changesRequested"])
        self.assertEqual((facts["rebaseBlock"], facts["holdOverFinding"]), (False, False))
        # my own later verdict still counts: an approval after the finding closes it
        facts = server.review_facts(ME, 80, [finding, hold, review(3, "APPROVED", "ok", minutes_ago=5)], "https://x/pull/80")
        self.assertFalse(facts["changesRequested"])

    def test_the_word_reviewing_in_a_finding_is_not_a_lock(self):
        """Item: "While reviewing the footer ..." counted as a live review lock."""
        finding = "While reviewing the footer I found it breaks on mobile. Please fix."
        facts = server.review_facts(ME, 81, [review(4, "CHANGES_REQUESTED", finding)], "https://x/pull/81")
        self.assertFalse(facts["liveLock"])
        self.assertIsNone(facts["lock"])
        self.assertTrue(facts["changesRequested"])
        for body in (finding, "reviewing the docs later", "### Reviewing notes", "Still reviewing: step 2 of 6",
                     "### While reviewing: the footer breaks"):
            self.assertFalse(prwatch.is_lock(body), body)
        status = ("### \U0001F7E1 reviewing: step 4 of 6, Find\n\n\U0001F7E9\U0001F7E9\U0001F7E9\U0001F7E8\u2B1C\u2B1C "
                  "looking\n\nUpdated 10:00 UTC.")
        for body in ("reviewing: starting.", status, "### \U0001F7E1 reviewing: reading the ticket", "\n reviewing: x"):
            self.assertTrue(prwatch.is_lock(body), body)
            self.assertTrue(server.is_lock({"body": body}), body)

    def test_the_finished_lock_is_a_lock_too_never_a_finding(self):
        """The table review-status.py --final pushes at the end of a pass: scaffolding, which the end of every pass
        folds away (a background session's own fold step was refused once, and it stayed on the PR in full)."""
        for body in (FINISHED, FINISHED.replace("all 6 steps done", "4 steps done, 2 skipped")):
            self.assertTrue(prwatch.is_lock(body), body)
        for body in ("reviewed: looks fine to me", "### Reviewed files", "I reviewed: the footer breaks. Please fix."):
            self.assertFalse(prwatch.is_lock(body), body)
        finished = review(5, "CHANGES_REQUESTED", FINISHED)             # pushed, not dismissed yet
        facts = server.review_facts(ME, 214, [finished], "https://x/pull/214")
        self.assertEqual((facts["liveLock"], facts["changesRequested"]), (True, False))
        self.assertEqual(facts["lock"]["detail"], "all 6 steps done")
        self.assertIsNone(prwatch.open_finding([finished], "octo"), "never your own change request")

    def test_other_reviewers_change_request_is_linked(self):
        facts = server.review_facts(ME, 9, [review(7, "CHANGES_REQUESTED", "Rename this.", login="anna")], "https://x/pull/9")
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
        parsed = server.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["name"]), (3, "Code"))
        self.assertEqual(parsed["detail"], "reading the code, 9 of 19 files")
        self.assertEqual(parsed["waiting"], "the build")
        self.assertRegex(parsed["updated"], r"^\d\d:\d\d$")

    def test_final_is_an_argument_and_final_1_still_works(self):
        """A background session refuses `FINAL=1 review-status.py ...` (a VAR=value in front is not one plain
        command), so the finished table is `review-status.py --final ...`; older callers keep FINAL=1."""
        folder = temp_folder(self)
        status = os.path.join(folder, "status")
        with open(status, "w") as out:
            out.write("6 posting the verdict\n")
        with open(status + ".steps.json", "w") as out:
            json.dump({str(step): 0 for step in range(2, 7)}, out)

        def body(*args, **env):
            found = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), *args],
                                   env=dict(os.environ, DRY_RUN="1", **env), capture_output=True, text=True)
            return re.sub(r"Finished .*", "", found.stdout)               # the minute it ran
        given = body("--final", "github.com/acme/api", "7", "1", status)
        self.assertTrue(given.startswith("### \U0001F7E2 reviewed: all 6 steps done"), given)
        self.assertEqual(given, body("github.com/acme/api", "7", "1", status, FINAL="1"))
        self.assertEqual(given, body("github.com/acme/api", "7", "1", status, "--final"))
        self.assertTrue(prwatch.is_lock(given))
        self.assertTrue(body("github.com/acme/api", "7", "1", status).startswith("### \U0001F7E1 reviewing: step 6 of 6"))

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
            self.assertIn("working, 0 actions so far", body, saved)
            self.assertNotIn(", -", body)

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
            self.assertRegex(server.parse_lock(body)["updated"], r"^\d\d:\d\d$")
        self.assertRegex(seen["UTC"], r"^\d\d:\d\d UTC$")
        self.assertRegex(seen["Asia/Kolkata"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT\+5:30\)$")
        self.assertRegex(seen["Asia/Tokyo"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT\+9\)$")
        self.assertRegex(seen["America/Sao_Paulo"], r"^\d\d:\d\d UTC \(\d\d:\d\d GMT-3\)$")

    def test_lock_age_uses_the_updated_line(self):
        server.LOCK_SEEN.clear()
        old = (datetime.now(timezone.utc) - timedelta(minutes=12)).strftime("%H:%M")
        rev = review(9, "CHANGES_REQUESTED", f"### reviewing: step 2 of 6, Ticket\n\nUpdated {old} UTC.", minutes_ago=30)
        changed = server.lock_time(("web", 1, 9), rev, server.parse_lock(rev["body"]))
        age = (datetime.now(timezone.utc) - changed).total_seconds()
        self.assertGreater(age, 600)
        self.assertEqual(server.lock_state(age), "stuck")
        self.assertEqual(server.lock_state(400), "slow")
        self.assertEqual(server.lock_state(30), "ok")


def status_body(status, session=None, final=False, **env):
    """What review-status.py would push (DRY_RUN=1): the running body, or with `final` the finished one."""
    args = ["--final"] if final else []
    found = subprocess.run([sys.executable, os.path.join(REPO, "bin", "review-status.py"), *args, "github.com/acme/api",
                            "7", "1", status] + ([session] if session else []), env=dict(os.environ, DRY_RUN="1", **env),
                           capture_output=True, text=True)
    return found.stdout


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

    def tables(self, body):
        """{step title: [(what it did, kind, ×)]} from the folded tables."""
        found = {}
        for title, table in re.findall(r"<summary><b>(\d\. \w+)</b>[^\n]*</summary>\n<dl><dd>\n<br>\n\n(\| What it did.*?)"
                                       r"\n\n</dd></dl>", body, re.S):
            rows = [line.strip("|").rsplit(" | ", 2) for line in table.splitlines()[2:]]
            found[title] = [(what.strip(), kind.strip(), int(count)) for what, kind, count in rows]
        return found

    def test_the_finished_body_is_one_line_with_the_rest_folded(self):
        session, status = self.pass_log(*self.calls())
        body = status_body(status, session, final=True)
        first, rest = body.split("\n", 1)
        self.assertRegex(first, r"^### \U0001F7E2 reviewed: all 6 steps done · Finished \d\d:\d\d UTC")
        self.assertTrue(rest.startswith("\n<details><summary><b>Steps and what the review did</b> (19 actions)</summary>"
                                        "\n<dl><dd>\n<br>\n\n| | Step |"), rest[:200])
        self.assertIn("<details><summary><b>What the review did</b> (19 actions)</summary>\n<dl><dd>\n<br>", body)
        self.assertNotIn("<details open>", body, "a finished pass has nothing open")
        self.assertNotIn(">", body.replace("<details>", "").replace("</details>", "").replace("<summary>", "").replace(
            "</summary>", "").replace("<dl><dd>", "").replace("</dd></dl>", "").replace("<br>", "").replace("<b>", "")
            .replace("</b>", "").replace("&gt;", ""), "no quote block (it greys the text) and no other HTML")
        self.assertEqual(body.count("<details>"), body.count("</details>"))
        tables = self.tables(body)
        self.assertEqual(list(tables), ["1. Lock", "2. Ticket", "3. Code", "4. Find", "5. Comments", "6. Verdict"])
        for title, rows in tables.items():
            count = int(re.search(re.escape(title) + r"</b> · \$\\color\{green\}\{\\textsf\{done, (\d+) actions?",
                                  body).group(1))
            self.assertEqual(sum(n for _, _, n in rows), count, f"{title}: the × column adds up to its count")
            self.assertIn(f"| {title} |", body)
        self.assertEqual(tables["1. Lock"], [("read PR 7 gate fields", "check", 1),
                                             ("pr-watch bookkeeping (setup, claim, lock)", "bookkeeping", 3)])
        self.assertEqual(tables["2. Ticket"], [("read the ticket ABC-12", "ticket", 1),
                                               ("pr-watch bookkeeping (status)", "bookkeeping", 1)])
        self.assertEqual(tables["3. Code"][:3], [("read `src/Order.java`", "read", 2), ("read `src/Price.java`", "read", 1),
                                                 ('searched the code for "cancel\\|refund&lt;T&gt;"', "search", 1)])
        self.assertEqual(tables["3. Code"][3], ("read a local file and a local file", "check", 1))
        self.assertEqual(tables["4. Find"], [("a helper agent: checks one finding", "helper", 1),
                                             ("a helper agent: read the adapters", "helper", 1)])
        self.assertEqual(tables["5. Comments"], [("post a comment on a line", "post", 2)])
        self.assertEqual(tables["6. Verdict"], [("approve the PR", "post", 1), ("post the triage note", "post", 1),
                                                ("pr-watch bookkeeping (status)", "bookkeeping", 2)])
        for private in (UNIT_HOME, os.path.basename(UNIT_HOME), "/Users/", self.checkout, "null check"):
            self.assertNotIn(private, body, "never this Mac's paths or user name, never a finding's text")
        self.assertTrue(prwatch.is_lock(body) and prwatch.is_finished_lock(body))
        parsed = server.parse_lock(body)
        self.assertEqual((parsed["step"], parsed["detail"]), (None, "all 6 steps done"))

    def test_the_running_body_keeps_the_table_open_and_the_actions_folded_but_the_running_step(self):
        """The maintainer: "keep the main spoiler closed, but the inner current step unfolded"."""
        calls, starts = self.calls()
        session, status = self.pass_log(calls[:14], {k: v for k, v in starts.items() if k <= 5})
        with open(status, "w") as out:
            out.write("5 posting comments\n")
        body = status_body(status, session)
        head, fold_part = body.split("<details><summary><b>What the review did</b> (14 actions)</summary>")
        self.assertIn("| 🟡 | **5. Comments** |", head, "the steps table stays open")
        self.assertIn("$\\color{green}{\\textsf{done, 5 actions}}$", head)
        self.assertIn("$\\color{orange}{\\textsf{working, 1 action so far}}$", head)
        self.assertEqual(re.findall(r"<details( open)?><summary><b>\d\. (\w+)", fold_part),
                         [("", "Lock"), ("", "Ticket"), ("", "Code"), ("", "Find"), (" open", "Comments")])
        self.assertIn("<b>5. Comments</b> · $\\color{orange}{\\textsf{working, 1 action so far}}$", fold_part)
        self.assertNotIn("6. Verdict</b>", fold_part)
        parsed = server.parse_lock(body)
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
        lock, card = server.parse_lock(body), background.progress(config, name)
        same = ("step", "of", "name", "detail", "waiting")
        self.assertEqual({key: card[key] for key in same}, {key: lock[key] for key in same})
        self.assertEqual(card["name"], "Comments")
        self.assertEqual(card["actions"], 1)
        self.assertIn("working, 1 action so far", body)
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

    def test_an_earlier_pass_in_the_same_session_is_not_counted(self):
        """A session a person opened may review one PR after another: step 1 begins after the last pass's end."""
        before = [("Read", {"file_path": os.path.join(self.checkout, "before.java")}),
                  ("Bash", {"command": "'/x/bin/watch-prs.py' release api 6 s1"}),
                  ("Bash", {"command": "mvn test", "description": "Run my own tests for the salary fix"})]
        calls, starts = self.calls()
        session, status = self.pass_log(calls, starts, before=before)
        body = status_body(status, session, final=True)
        self.assertIn("(19 actions)", body)
        self.assertIn("<b>1. Lock</b> · $\\color{green}{\\textsf{done, 4 actions}}$", body)
        for other in ("before.java", "salary"):
            self.assertNotIn(other, body, "the person's own work before the pass is not the review's")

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
        tables = self.tables(status_body(status, session, final=True))
        self.assertEqual(tables["1. Lock"], [("pr-watch bookkeeping (session, start of pass)", "bookkeeping", 2)])
        self.assertEqual(tables["6. Verdict"], [("pr-watch bookkeeping (end of pass)", "bookkeeping", 1)])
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
        rows = self.tables(status_body(status, session, final=True))["2. Ticket"]
        self.assertEqual(rows, [("checked a finding", "check", 1), ("read the review threads", "check", 1),
                                ("resolve a thread", "post", 1), ("list the reviews", "check", 1),
                                ('searched the code for "@\u2060Transactional"', "search", 1),
                                ('searched the code for "a\\\\\\|b"', "search", 1)])

    def test_without_saved_step_starts_no_counts_are_made_up(self):
        """The loop never saved where each step began (or saved it for another log): the steps say "done", with no
        count, and no list; the session's own --final in the log is no earlier pass."""
        calls, _ = self.calls()
        session, status = self.pass_log(calls, {})
        os.remove(status + ".steps.json")
        body = status_body(status, session, final=True)
        self.assertTrue(body.startswith("### \U0001F7E2 reviewed: all 6 steps done · Finished"), body)
        self.assertNotIn("action", body)
        self.assertEqual(body.count("$\\color{green}{\\textsf{done}}$"), 6)

    def test_a_long_pass_stays_within_githubs_size_limit(self):
        calls = [("Read", {"file_path": f"/nowhere/{n}"}) for n in range(3)]
        session, status = self.pass_log(calls, {2: 3})
        with open(session + ".jsonl", "a") as log:
            for n in range(4000):
                block = {"type": "tool_use", "id": f"many_{n}", "name": "Read",
                         "input": {"file_path": os.path.join(self.checkout, "src", f"{'deep/' * 12}File{n}.java")}}
                log.write(json.dumps({"type": "assistant", "cwd": self.checkout, "message": {"content": [block]}}) + "\n")
        body = status_body(status, session, final=True)
        self.assertLess(len(body), 65536)
        rows = self.tables(body)["2. Ticket"]
        self.assertLessEqual(len(rows), 15)
        self.assertEqual(rows[-1][0], f"and {4000 - len(rows) + 1} more")
        self.assertEqual(sum(n for _, _, n in rows), 4000, "the × still adds up")

    def test_the_finished_lock_of_an_older_body_is_read_too(self):
        new = "### \U0001F7E2 reviewed: 4 steps done, 2 skipped · Finished 18:59 UTC (21:59 GMT+3)\n\n<details>…"
        for body, detail in ((FINISHED, "all 6 steps done"), (new, "4 steps done, 2 skipped")):
            self.assertEqual(server.parse_lock(body)["detail"], detail)
            self.assertTrue(prwatch.is_finished_lock(body))
        self.assertFalse(prwatch.is_finished_lock("### \U0001F7E1 reviewing: step 2 of 6, Ticket"))
        self.assertFalse(prwatch.is_finished_lock("I reviewed: the footer breaks."))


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
        self.assertEqual(server.turn_of(self.pr(rebaseBlock=True)), "author")
        self.assertEqual(server.turn_of(self.pr()), "author")

    def test_approved_by_someone_else_with_your_comment_open_is_the_authors_turn(self):
        """Seen: a PR another reviewer approved sat in Quiet while your comment on it was still open."""
        card = self.pr(reviewDecision="APPROVED", myOpenThreads=1)
        self.assertEqual(server.turn_of(card), "author")
        self.assertEqual(server.reason_of(card, "author"), "Approved by others · your comment is open")
        self.assertEqual(server.reason_of(self.pr(myOpenThreads=2), "author"), "Author's turn: your 2 comments are open")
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
        self.assertEqual(server.since_of(self.pr(background=running), "reviewing", []), running["startedAt"])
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
        self.assertEqual(said(waitingForReview="main moved to abc1234 after the approval"), "main moved after your approval")
        self.assertEqual(said(waitingForReview="lena resolved your comment on src/app.py"),
                         "lena resolved your comment on src/app.py")
        self.assertEqual(said(waitingForReview="lena, mia resolved 3 of your comments"),
                         "lena, mia resolved 3 of your comments")
        self.assertEqual(said(rebaseBlock=True, rebaseKind="old-main"), "Author must rebase: CI ran on old main")
        self.assertEqual(said(rebaseBlock=True, rebaseKind="conflicts"), "Author must rebase: conflicts with main")
        self.assertEqual(said(rebaseBlock=True, rebaseKind="waiting"), "Held until checks run on the latest main")
        self.assertEqual(said(changesRequested=True, changesBy=["anna"]), "Author must fix: changes requested by anna")
        self.assertEqual(said(ci={"state": "red"}), "Author must fix: CI red")
        self.assertEqual(said(draft=True), "Draft")


class ApprovalSkips(unittest.TestCase):
    """approval_skip_checks: the checks the review's approval does not wait for (e.g. a deploy job)."""

    def run_of(self, name, status="completed", conclusion="success"):
        return {"name": name, "status": status, "conclusion": conclusion, "html_url": f"https://x/runs/{name}",
                "pull_requests": [{"base": {"sha": MAIN}}]}

    def test_a_listed_workflow_is_not_waited_for_case_aside(self):
        runs = [self.run_of("Deploy", status="in_progress"), self.run_of("Lint")]
        ci = server.ci_of(runs, MAIN, ["deploy", "Docs"])
        self.assertEqual(ci["state"], "running", "it still runs, and a red one still blocks the merge")
        self.assertEqual([(r["name"], r["waited"]) for r in ci["runs"]], [("Deploy", False), ("Lint", True)])
        self.assertTrue(all(r["waited"] for r in server.ci_of(runs, MAIN)["runs"]), "empty: every check is waited for")

    def test_a_skipped_check_still_running_never_hides_a_red_one(self):
        runs = [self.run_of("Deploy", status="in_progress"), self.run_of("Lint", conclusion="failure")]
        ci = server.ci_of(runs, MAIN, ["Deploy"])
        self.assertEqual((ci["state"], ci["url"]), ("red", "https://x/runs/Lint"))
        pr = {"ci": ci}
        self.assertEqual(server.reason_of(pr, server.turn_of(pr)), "Author must fix: CI red")
        self.assertEqual(server.ci_of(runs, MAIN)["state"], "running", "a waited check still running comes first")

    def test_the_key_defaults_to_an_empty_list(self):
        self.assertEqual(prwatch.expand({})["approval_skip_checks"], [])
        self.assertEqual(prwatch.expand({"approval_skip_checks": None})["approval_skip_checks"], [])



MAIN, OLD = "b" * 40, "c" * 40


class GuardPlan(unittest.TestCase):
    """prwatch.guard_plan: the one decision the watcher acts on and the "Will block now" preview lists."""

    def plan(self, reviews=(), base=OLD, unblocked=None, comments=None, main=MAIN, **pr):
        fields = dict({"number": 77, "author": {"login": "lena"}, "isDraft": False, "baseRefName": "main",
                       "headRefOid": "7" * 40, "mergeable": "MERGEABLE"}, **pr)
        runs = [{"name": "test", "pull_requests": [{"base": {"sha": base}}]}] if base else []
        return prwatch.guard_plan(fields, list(reviews), runs, "main", main, "octo", unblocked, comments)

    def test_what_would_block(self):
        self.assertEqual(prwatch.would_block(self.plan()), "CI on old main")
        self.assertEqual(prwatch.would_block(self.plan(mergeable="CONFLICTING", base=MAIN)), "merge conflicts")
        self.assertTrue(self.plan()["body"].startswith("Checks ran against main@ccccccc; main is now bbbbbbb."))
        self.assertIsNone(prwatch.would_block(self.plan(base=MAIN)))
        self.assertIsNone(prwatch.would_block(self.plan(base=None)), "no run yet: nothing to say")

    def test_never_blocks_what_the_watcher_skips(self):
        self.assertEqual(self.plan(isDraft=True)["action"], "skip")
        self.assertEqual(self.plan(baseRefName="release")["action"], "skip")
        self.assertEqual(self.plan(author={"login": "octo"})["action"], "skip")
        self.assertEqual(self.plan(unblocked="7" * 40)["action"], "skip")
        self.assertEqual(self.plan(unblocked="8" * 40)["action"], "hold", "a new push ends the unblock")
        lock = review(5, "CHANGES_REQUESTED", "### \U0001F7E1 reviewing: step 2 of 6, Ticket")   # the lock's real format
        self.assertEqual(self.plan([lock])["action"], "skip")
        self.assertIn("live lock", self.plan([lock])["why"])
        finished = review(5, "CHANGES_REQUESTED", FINISHED)             # the pass is ending: not a finding to note
        self.assertEqual((self.plan([finished])["action"], self.plan([dict(finished, state="DISMISSED")])["action"]),
                         ("skip", "hold"))

    def test_a_standing_hold_is_not_listed_again(self):
        words = self.plan()["body"]
        self.assertEqual(self.plan([review(1, "CHANGES_REQUESTED", words)])["action"], "already")
        # the guard's hold, then a real change request of mine: my finding blocks it, the guard only comments
        later = [review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=60), review(2, "CHANGES_REQUESTED", "Add a test.")]
        self.assertEqual(self.plan(later)["action"], "note")
        self.assertIsNone(prwatch.would_block(self.plan(later)))

    def test_an_approval_after_the_hold_means_a_new_hold(self):
        approved = [review(1, "CHANGES_REQUESTED", HOLD, minutes_ago=60), review(2, "APPROVED", "ok")]
        plan = self.plan(approved)
        self.assertEqual((plan["action"], [a["id"] for a in plan["asks"]]), ("replace", [1]))
        self.assertEqual(prwatch.would_block(plan), "CI on old main")

    def test_the_guard_recognises_exactly_its_own_words(self):
        for fields in ({}, {"mergeable": "CONFLICTING", "base": MAIN}):
            body = self.plan(**fields)["body"]
            self.assertTrue(prwatch.is_guard_ask(body), body)
            self.assertEqual(self.plan([review(1, "CHANGES_REQUESTED", body)], **fields)["action"], "already")
        # a finding of mine that starts like a hold is not one: it is my own finding, which already blocks
        plan = self.plan([review(1, "CHANGES_REQUESTED", LOOKALIKE)])
        self.assertEqual((plan["action"], plan["asks"]), ("note", []))
        self.assertIn("your own change request 1", plan["why"])
        self.assertIsNone(prwatch.standing_hold([review(1, "CHANGES_REQUESTED", LOOKALIKE)], "octo"))

    def test_never_holds_over_or_releases_from_under_your_own_finding(self):
        """Item: the guard posted a hold on top of my own finding; dismissing that hold would lift the finding."""
        finding = review(1, "CHANGES_REQUESTED", "Please add a test.", minutes_ago=300)
        hold = review(2, "CHANGES_REQUESTED", HOLD, minutes_ago=60)
        for reviews, base, action in (([finding], OLD, "note"), ([finding, hold], OLD, "skip"), ([finding, hold], MAIN, "skip"),
                                      ([finding, dict(hold, state="DISMISSED")], OLD, "note")):
            plan = self.plan(reviews, base=base)
            self.assertEqual((plan["action"], plan["asks"]), (action, []), (reviews, base))
            self.assertIsNone(prwatch.would_block(plan))
        # an old hold of ours on top of my finding already tells the author: no comment repeats it
        self.assertIn("old hold on top of it already says so", self.plan([finding, hold], comments=[])["why"])
        # my finding dismissed (by me), or answered by my approval: the guard works as before
        self.assertEqual(self.plan([dict(finding, state="DISMISSED")])["action"], "hold")
        self.assertEqual(self.plan([finding, hold, review(3, "APPROVED", "ok")], base=MAIN)["action"], "release")
        # a finding that uses the word "reviewing" is a finding, not a live lock
        plan = self.plan([review(4, "CHANGES_REQUESTED", "While reviewing the footer I found a bug.")])
        self.assertIn("your own change request", plan["why"])

    def test_a_note_instead_of_a_hold_once_per_push(self):
        """The maintainer: when my own change request blocks a stale PR, a plain comment says main is stale."""
        finding = review(1, "CHANGES_REQUESTED", "Please add a test.", minutes_ago=300)
        plan = self.plan([finding], comments=[])
        self.assertEqual(plan["action"], "note")
        self.assertEqual(plan["body"], HOLD.replace("c0c0c0c", "ccccccc").replace("b0b0b0b", "bbbbbbb"), "a hold's words")
        self.assertIsNone(prwatch.would_block(plan), "not listed under Will block now")
        words = plan["body"]
        posted = prwatch.note_text(words, "7" * 40)
        self.assertTrue(posted.startswith(words))
        self.assertTrue(posted.endswith("<!-- pr-watch:stale-main " + "7" * 40 + " -->"))
        mine = {"id": 50, "user": {"login": "octo"}, "body": posted}
        # a note of mine at this head: nothing more, also after main moves again
        for main in (MAIN, "d" * 40):
            plan = self.plan([finding], comments=[mine], main=main)
            self.assertEqual((plan["action"], plan["noted"]), ("skip", mine), main)
            self.assertIn("already noted in a comment", plan["why"])
        # a new push: one new note; the same words from someone else, or quoted without the marker, are not mine
        self.assertEqual(self.plan([finding], comments=[mine], headRefOid="8" * 40)["action"], "note")
        self.assertEqual(self.plan([finding], comments=[dict(mine, user={"login": "anna"})])["action"], "note")
        self.assertEqual(self.plan([finding], comments=[dict(mine, body=words)])["action"], "note")
        self.assertEqual(self.plan([finding], comments=[], unblocked="7" * 40)["action"], "skip", "unblocked at this head")
        # conflicts: the same, with the conflict words
        plan = self.plan([finding], comments=[], mergeable="CONFLICTING", base=MAIN)
        self.assertEqual(plan["action"], "note")
        self.assertTrue(plan["body"].startswith("The branch conflicts with main (now bbbbbbb)"))

    def test_comments_are_read_only_when_a_note_is_due(self):
        read = []
        comments = lambda: read.append(1) or []
        finding = review(1, "CHANGES_REQUESTED", "Please add a test.", minutes_ago=300)
        self.assertEqual(self.plan([finding], base=MAIN, comments=comments)["action"], "skip", "not stale: nothing to say")
        self.assertEqual(self.plan(comments=comments)["action"], "hold")
        self.assertEqual(read, [])
        self.assertEqual(self.plan([finding], comments=comments)["action"], "note")
        self.assertEqual(read, [1])

    def test_release_once_checks_ran_on_the_latest_main(self):
        plan = self.plan([review(1, "CHANGES_REQUESTED", HOLD)], base=MAIN)
        self.assertEqual(plan["action"], "release")
        self.assertIsNone(prwatch.would_block(plan))


    def test_a_hold_whose_words_no_longer_hold_is_replaced_by_one_with_the_current_reason(self):
        """The maintainer: "stale main lock should've released after rebase and if a new stale main appeared, another
        lock should've been placed, but can't have old locks hanging around"."""
        conflict = self.plan(mergeable="CONFLICTING", base=None)["body"]
        held = review(1, "CHANGES_REQUESTED", conflict)
        # the rebase fixed the conflict (a new head), no check has run on it yet: one hold with the current reason
        plan = self.plan([held], base=None, headRefOid="8" * 40)
        self.assertEqual((plan["action"], [a["id"] for a in plan["drop"]]), ("replace", [1]))
        self.assertEqual(plan["body"], "Checks have not run on 8888888 against main@bbbbbbb yet. "
                                       "The hold goes once they have.")
        self.assertTrue(prwatch.is_guard_ask(plan["body"]))
        waiting = review(2, "CHANGES_REQUESTED", plan["body"])
        self.assertEqual(self.plan([dict(held, state="DISMISSED"), waiting], base=None, headRefOid="8" * 40)["action"],
                         "already")
        # its checks then run on the latest main: released, nothing new
        done = self.plan([dict(held, state="DISMISSED"), waiting], base=MAIN, headRefOid="8" * 40)
        self.assertEqual((done["action"], [a["id"] for a in done["drop"]]), ("release", [2]))
        # main moved again: the old words say an old sha, so a new hold replaces them
        moved = self.plan([review(3, "CHANGES_REQUESTED", self.plan()["body"])], main="d" * 40)
        self.assertEqual((moved["action"], moved["body"][:53]), ("replace", "Checks ran against main@ccccccc; main is now ddddddd."))
        # checks ran on the latest main but GitHub has not worked out the merge yet: they run only on a clean
        # merge, so the hold goes now, not with its old words left standing
        self.assertEqual(self.plan([held], base=MAIN, headRefOid="8" * 40, mergeable="UNKNOWN")["action"], "release")
        # no hold stands: nothing to say about checks not run yet
        self.assertEqual(self.plan(base=None)["action"], "fine")

    def test_a_push_after_a_stale_main_hold_changes_it_within_one_check(self):
        """Seen on 2026-09-29: "Checks ran against main@a1b2c3d; main is now e4f5a6b" still stood minutes after the
        author's rebase, while GitHub had not worked out the merge of the new head yet."""
        held = review(1, "CHANGES_REQUESTED", self.plan()["body"])
        pushed = dict(headRefOid="8" * 40, mergeable="UNKNOWN")
        # no check on the new head yet: one hold with the current reason replaces the old one
        plan = self.plan([held], base=None, **pushed)
        self.assertEqual((plan["action"], [a["id"] for a in plan["drop"]]), ("replace", [1]))
        self.assertTrue(plan["body"].startswith("Checks have not run on 8888888 against main@bbbbbbb yet."))
        # its checks run on the latest main: released and folded, also before GitHub has worked out the merge
        for mergeable in ("UNKNOWN", "MERGEABLE"):
            waiting = [dict(held, state="DISMISSED"), review(2, "CHANGES_REQUESTED", plan["body"])]
            done = self.plan(waiting, base=MAIN, headRefOid="8" * 40, mergeable=mergeable)
            self.assertEqual((done["action"], [a["id"] for a in done["drop"]]), ("release", [2]), mergeable)
        # checks already ran on the latest main at the first check after the push: the old hold goes at once
        now = self.plan([held], base=MAIN, **pushed)
        self.assertEqual((now["action"], [a["id"] for a in now["drop"]]), ("release", [1]))
        # the new head's checks still ran on the old main (not rebased on the latest): the words still hold
        self.assertEqual(self.plan([held], headRefOid="8" * 40)["action"], "already")
        # no hold stands: an unknown merge is still no reason to say anything
        self.assertEqual(self.plan(base=MAIN, mergeable="UNKNOWN")["action"], "fine")

    def test_one_hold_at_a_time_and_none_left_that_blocks_nothing(self):
        words = self.plan()["body"]
        twice = [review(1, "CHANGES_REQUESTED", words, minutes_ago=2), review(2, "CHANGES_REQUESTED", words, minutes_ago=2)]
        plan = self.plan(twice)
        self.assertEqual((plan["action"], [a["id"] for a in plan["drop"]]), ("already", [1]), "the older copy goes")
        # an approval of mine after a hold, and the PR is fine now: the hold blocks nothing, and goes
        cancelled = [review(1, "CHANGES_REQUESTED", words, minutes_ago=60), review(2, "APPROVED", "ok")]
        plan = self.plan(cancelled, base=None)
        self.assertEqual((plan["action"], [a["id"] for a in plan["drop"]]), ("release", [1]))
        self.assertIsNone(prwatch.would_block(plan))


class Age(unittest.TestCase):
    """The age on a card is the time of the thing its reason names, not of the newest log line."""
    EVENTS = [("2026-09-25T09:00:00Z", "new PR by james: Add a thing"),
              ("2026-09-25T13:05:31Z", "new replies or reviews from james")]

    def since(self, turn, events=EVENTS, marked=None, **pr):
        return server.since_of(pr, turn, list(events), marked)

    def test_a_hold_after_the_reply_does_not_reset_it(self):
        # actions.log (the guard's hold at 14:10:49) is not read for a "your turn" card at all
        self.assertEqual(self.since("me", waitingForReview="new replies or reviews from james", rebaseBlock=True,
                                    holdAt="2026-09-25T14:10:49Z"), "2026-09-25T13:05:31Z")
        self.assertIsNone(self.since("me", waitingForReview="pushed a -> b"), "not logged yet: no age")

    def test_author_turn_uses_the_hold_the_request_the_run_or_the_last_look(self):
        self.assertEqual(self.since("author", rebaseBlock=True, holdAt="2026-09-25T14:10:49Z"), "2026-09-25T14:10:49Z")
        self.assertEqual(self.since("author", changesRequested=True, changesAt="2026-09-25T11:00:00Z"),
                         "2026-09-25T11:00:00Z")
        self.assertEqual(self.since("author", ci={"state": "red", "redAt": "2026-09-25T12:00:00Z"}), "2026-09-25T12:00:00Z")
        self.assertEqual(self.since("author", marked="2026-09-25T10:00:00Z", ci={"state": "green"}), "2026-09-25T10:00:00Z")
        self.assertEqual(self.since("author", mergeable="CONFLICTING"), "2026-09-25T13:05:31Z")

    def test_your_turn_age_is_a_line_after_the_last_mark(self):
        """Item: after a review pass, an older line with the same words ("james replied" before the pass)
        gave the card its age until the watcher logged the new one."""
        why = "new replies or reviews from james"
        mark = "2026-09-25T14:47:39Z"
        older = [("2026-09-23T10:00:00Z", why), ("2026-09-25T13:56:19Z", why)]
        self.assertIsNone(server.since_of({"waitingForReview": why}, "me", older, mark), "no age rather than a wrong one")
        newer = older + [("2026-09-25T14:48:09Z", why)]
        self.assertEqual(server.since_of({"waitingForReview": why}, "me", newer, mark), "2026-09-25T14:48:09Z")
        self.assertEqual(server.since_of({"waitingForReview": why}, "me", older, None), "2026-09-25T13:56:19Z",
                         "never marked: every line counts")

    def test_a_read_cut_short_by_the_server_stopping_is_no_error(self):
        """At an automatic update the old server stops while it reads GitHub: Python refuses new threads then. That
        is not an error to show or notify (seen once as three, one per repo); a real failure still is."""
        folder = temp_folder(self)
        saved = (server.WATCH_DIR, server.repos_config, server.repo_data, dict(server.LAST_GOOD))
        configs = [{"name": "api", "repo": "acme/api", "host": "github.com"},
                   {"name": "web", "repo": "acme/web", "host": "github.com"}]
        failures = {"api": RuntimeError("cannot schedule new futures after interpreter shutdown"),
                    "web": RuntimeError("gh api repos/acme/web: HTTP 500")}

        def fails(config, pool):
            raise failures[config["name"]]
        try:
            server.WATCH_DIR, server.repos_config, server.repo_data = folder, lambda: configs, fails
            server.LAST_GOOD.clear()                     # read again from the temp folder: none there
            server.github()
        finally:
            server.WATCH_DIR, server.repos_config, server.repo_data = saved[:3]
            server.LAST_GOOD.clear()
            server.LAST_GOOD.update(saved[3])
        self.assertEqual([record["message"] for record in prwatch.read_errors(folder)],
                         ["web: GitHub read failed: gh api repos/acme/web: HTTP 500"])

    def test_the_status_reads_only_events_log(self):
        folder = temp_folder(self)
        saved = server.WATCH_DIR
        with open(os.path.join(folder, "events.log"), "w") as out:
            out.write("2026-09-25T13:05:31Z api PR 209 (291 lines): new replies or reviews from james · review: auto\n")
        with open(os.path.join(folder, "actions.log"), "w") as out:
            out.write(f"2026-09-25T14:10:49Z api PR 209: request changes: {HOLD}\n")
        try:
            server.WATCH_DIR = folder
            lines = server.event_lines()
        finally:
            server.WATCH_DIR = saved
        self.assertEqual(lines, {("api", 209): [("2026-09-25T13:05:31Z", "new replies or reviews from james")]})


class GitHubRead(unittest.TestCase):
    """The dashboard's read of GitHub. Item: a read of 5 repos took ~40 s, one call after another in each repo, and
    right after a restart over 2 min: the page greyed its cards meanwhile."""

    def test_the_repos_and_their_calls_are_read_side_by_side(self):
        folder, calls = temp_folder(self), []
        configs = [{"name": f"r{n}", "repo": f"acme/r{n}", "host": "github.com", "me": "me"} for n in range(2)]
        pr = {"title": "Fix", "author": {"login": "james"}, "url": "https://github.com/acme/r/pull/1", "additions": 1,
              "deletions": 1, "headRefOid": "a" * 40, "isDraft": False, "mergeable": "MERGEABLE",
              "reviewDecision": None, "baseRefName": "main"}

        def gh(host, *args):                             # every call answers after 0.4 s, as a slow GitHub
            calls.append(args)
            time.sleep(0.4)
            if args[0] == "pr":
                return [dict(pr, number=n) for n in (1, 2)]
            if "--jq" in args:
                return {"b": "main", "sha": "b" * 40}
            return [] if "/reviews" in args[1] else {"workflow_runs": []}
        with mock.patch.multiple(server, WATCH_DIR=folder, repos_config=lambda: configs, gh=gh, LAST_GOOD={},
                                 FAILED_AT={}, waiting=lambda name: {}, author_name=lambda host, author: author["login"],
                                 remember_authors=lambda name, prs: None, my_open_threads=lambda name: {},
                                 unblocked=dict, save_last_good=lambda names: None):
            began = time.time()
            data = server.github()
            took = time.time() - began
        self.assertEqual([[p["number"] for p in repo["prs"]] for repo in data["repos"]], [[1, 2]] * 2)
        self.assertEqual(len(calls), 2 * (3 + 2 * 2), "branch, main, the list; each PR's reviews and runs")
        # its longest chain: the branch (the list meanwhile), then main (the PRs' reviews and runs meanwhile, 10 calls
        # in a pool of 12): 0.8 s. One call after another in a repo: 2 s; one repo after another: 4 s
        self.assertLess(took, 1.4, f"the read took {took:.1f} s")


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
        self.watch.my_threads = lambda repo, number: self.asked.append(number) or self.threads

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
    W = {"running": True, "installed": True, "paused": None, "secondsAgo": 20, "interval": 60, "lastCheck": stamp()}

    def test_levels(self):
        ok = server.health_of(self.W, {"lastGoodAt": stamp(), "repos": {"api": {"ok": True}}})
        self.assertEqual((ok["level"], ok["kind"]), ("green", "ok"))
        paused = server.health_of(dict(self.W, paused={"since": stamp(40), "until": None}), {})
        self.assertEqual((paused["level"], paused["kind"]), ("grey", "paused"))
        stopped = server.health_of(dict(self.W, running=False), {})
        self.assertEqual((stopped["level"], stopped["text"]), ("red", "Stopped"))
        late = server.health_of(dict(self.W, secondsAgo=900), {})
        self.assertEqual((late["level"], late["text"]), ("red", "Stopped"))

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

    def test_paused_says_whether_updates_go_on(self):
        """Pause stops the PR checks, never updates: only when the watcher looks by itself (update_check_interval > 0)
        and is loaded (a pause of an older version took it out of launchd)."""
        stops = "No PR checks, no holds, no PR notifications until you resume."
        paused = dict(self.W, paused={"since": stamp(40), "until": None})
        said = [(chip["level"], chip["detail"]) for chip in (server.health_of(paused, {}, looks=True),
                                                            server.health_of(paused, {}, looks=False),
                                                            server.health_of(dict(paused, running=False), {}, looks=True))]
        self.assertEqual(said, [("grey", stops + " Updates go on."), ("grey", stops),
                                ("amber", stops + " The watcher is not loaded, so no update runs either: press Resume.")])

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

    def test_timeline_wording_uses_the_guard_words(self):
        held = prwatch.describe("web PR 77: request changes: " + HOLD, "action")
        self.assertEqual((held["short"], held["kind"]), ("web #77 held: checks ran on old main", "held"))
        noted = prwatch.describe("web PR 77: comment: " + HOLD, "action")
        self.assertEqual((noted["short"], noted["kind"]), ("web #77 noted in a comment: checks ran on old main", "other"))
        released = prwatch.describe("web PR 77: dismiss 5 (runs on main b0b0b0b)", "action")
        self.assertEqual(released["short"], "web #77 released: checks now on latest main")
        for why in ("guard turned off", "watcher removed"):
            for by in ("the dashboard", "the terminal"):
                said = prwatch.describe(f"web PR 80: released from {by} ({why})", "action")
                self.assertEqual((said["short"], said["kind"]), (f"web #80 released: {why}", "released"))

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
        self.assertEqual([item["short"] for item in items], ["api: block failed", "web #77 held: checks ran on old main"])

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
            f"web PR 77: request changes: {HOLD} · {review}": ("hold", "web", 77, "web #77 held: checks ran on old main", review),
            f"web PR 81: request changes: {conflict}": ("hold", "web", 81, "web #81 held: conflicts with main", None),
            f"api PR 7: comment: {HOLD} · {comment}": ("note", "api", 7, "api #7 noted in a comment: checks ran on old main", comment),
            "web PR 74: dismiss 7401 (runs on main a1a1a1a)": ("release", "web", 74, "web #74 released: checks now on latest main", None),
            "web PR 80: dismiss 8001 (a later review of ours cancelled its block)":
                ("release", "web", 80, "web #80 old hold dismissed: a new one replaces it", None),
            "web PR 80: unblocked from the dashboard": ("unblock", "web", 80, "web #80 unblocked by you", None),
            "api PR 205: released from the terminal (watcher removed)":
                ("release", "api", 205, "api #205 released: watcher removed (from the terminal)", None),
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
                         "web #77 held: checks ran on old main", "Recent reads the line as before")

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
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump(dict(old, state_dir=folder), out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])
        prwatch.save_config(dict(old, state_dir=folder, check_interval=0), by="dashboard: interval")
        prwatch.save_config(dict(old, state_dir=folder, check_interval=0))      # the same again: no line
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
            f"2026-09-25T14:00:00Z api block failed: {down}",
            f"2026-09-25T14:30:00Z api watch still failing since 14:00 UTC: {down}",
            f"2026-09-25T14:30:00Z api block still failing since 14:00 UTC: {down}",
            f"2026-09-25T15:00:00Z api watch still failing since 14:00 UTC: {down}",
            f"2026-09-25T15:00:00Z api block still failing since 14:00 UTC: {down}",
            "2026-09-25T15:30:00Z api block recovered (failing since 14:00 UTC)",
            "2026-09-25T15:30:00Z api watch recovered (failing since 14:00 UTC)"])
        [record] = prwatch.read_errors(self.state)      # the Mac cannot reach the host: one record for its steps
        self.assertEqual(record["message"], "Can't reach github.com from this Mac · check the VPN or the network (api)")
        self.assertEqual((record["source"], record["severity"], record["count"], record["firstSeen"], record["lastSeen"],
                          record["recoveredAt"], record["link"]),
                         ("network", "warning", 180, "2026-09-25T14:00:00Z", "2026-09-25T15:29:00Z", "2026-09-25T15:30:00Z",
                          None))
        self.assertEqual(record["detail"], f"acme/api on github.com, step block:\n{down}")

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
        wd = watcher_module()
        repos = [{"name": "api", "host": "a.example"}, {"name": "web", "host": "a.example"},
                 {"name": "ops", "host": "b.example"}]
        failing = {"web watch": {"error": "gh pr list: dial tcp 10.0.0.1:443: i/o timeout"},
                   "ops block": {"error": "gh api: HTTP 500"}}
        self.assertEqual(wd.reached_hosts(repos, {"api watch", "ops watch", "background"}, failing), ["b.example"],
                         "web could not reach a.example: its record stays open; a 500 is no network failure")

    def test_a_new_message_is_a_new_line(self):
        lines = self.run_cycles(10, lambda m: {"web block": "HTTP 500" if m < 5 else "HTTP 422"})
        self.assertEqual([line.split(" ", 1)[1] for line in lines], ["web block failed: HTTP 500", "web block failed: HTTP 422"])
        self.assertEqual([(r["message"], r["count"]) for r in prwatch.read_errors(self.state)],
                         [("web block failed: HTTP 500", 5), ("web block failed: HTTP 422", 5)])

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
                          ("warning", None), ("error", "https://github.com/acme/api"),   # the network: no status page
                          ("warning", None), ("warning", "https://www.githubstatus.com"),
                          ("critical", None)])
        self.assertTrue(all(hint for _, hint, _ in advice.values()))
        self.assertEqual([hint.split(" to ")[0] for severity, hint, _ in advice.values() if severity == "critical"],
                         ["Set Your login in ⚙ Settings", "Log gh in", "Log gh in"],
                         "a wrong login is fixed in Settings; no login at all by logging gh in")
        self.assertIsNone(prwatch.failure_advice("error connecting to git.example.com", "git.example.com")[2],
                          "githubstatus.com only for github.com")


class Config(unittest.TestCase):
    def test_guard_alias(self):
        config = {"github_host": "github.com", "me": "octo"}
        self.assertFalse(prwatch.repo_entry(config, {"repo": "a/b", "stale_main_guard": False})["blocker"])
        self.assertTrue(prwatch.repo_entry(config, {"repo": "a/b"})["blocker"])
        self.assertFalse(prwatch.repo_entry(config, {"repo": "a/b", "blocker": False, "stale_main_guard": True})["blocker"])

    def test_a_null_or_empty_key_takes_its_default(self):   # config.json edited by hand
        config = prwatch.expand({"check_interval": None, "label": "", "reference_repos": None,
                                 "auto_review": {"enabled": None, "max_lines": 400}})
        self.assertEqual((config["check_interval"], config["label"], config["reference_repos"]), (60, "local.pr-watch", []))
        self.assertEqual(config["working_hours"], {"on": False, "from": "08:00", "to": "19:00"})
        self.assertEqual(config["auto_review"], {"enabled": True, "max_lines": 400, "max_per_day": None, "background": True,
                                                 "session_minutes": 30, "stay_open_minutes": 30, "quiet_minutes": 5,
                                                 "model": "", "effort": ""})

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

    def test_timed_pause_runs_out(self):
        folder = temp_folder(self)
        config = {"state_dir": folder}
        prwatch.set_paused(config, 3600)
        self.assertIsNotNone(prwatch.pause_state(config)["until"])
        prwatch.write_json(prwatch.pause_path(config), {"since": stamp(120), "until": stamp(60)})
        self.assertIsNone(prwatch.pause_state(config))
        self.assertIsNotNone(prwatch.pause_state(config, raw=True))
        prwatch.set_paused(config)
        self.assertIsNone(prwatch.pause_state(config)["until"])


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
        self.assertEqual(self.at(config, "07:59"), ("paused until 08:00", outside))
        self.assertEqual(self.at(config, "08:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "18:59"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "19:00"), ("paused until tomorrow 08:00", outside), "the next start is tomorrow")
        self.assertEqual(self.at(config, "23:30"), ("paused until tomorrow 08:00", outside))

    def test_a_window_across_midnight(self):
        config = self.hours(**{"from": "22:00", "to": "6:30"})
        self.assertEqual(config["working_hours"], {"on": True, "from": "22:00", "to": "06:30"}, "written as HH:MM")
        outside = (False, "notify only (outside 22:00–06:30)")
        self.assertEqual(self.at(config, "21:59"), ("paused until 22:00", outside))
        self.assertEqual(self.at(config, "22:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "02:00"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "06:29"), ("active now", (True, "auto")))
        self.assertEqual(self.at(config, "06:30"), ("paused until 22:00", outside), "today, not tomorrow")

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


class AfterHours(unittest.TestCase):
    """Outside the working hours (here 22:00-06:30 in Tokyo, across midnight): the interval in force, when the
    next check starts, and what counts as late for the Health panel and the chip."""
    def setUp(self):
        local_zone(self, "Asia/Tokyo")
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = prwatch.expand({"state_dir": self.state, "working_hours": {"from": "22:00", "to": "06:30"}})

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
        config_file = os.path.join(self.home, "config.json")
        with open(config_file, "w") as out:
            json.dump(raw, out)
        os.makedirs(self.config["state_dir"])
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


class IntervalWords(unittest.TestCase):
    def test_presets_in_words(self):
        self.assertEqual([server.every_text(s) for s in server.INTERVAL_PRESETS],
                         ["manual", "1 min", "5 min", "15 min", "30 min", "1 h"])
        self.assertEqual(server.every_text(90), "90 s")


class TeamPresets(unittest.TestCase):
    """The team presets: the built-in file keeps its format, a wrong file is named, and applying one adds and
    switches, never removes (tests/fixtures/presets.json, not the built-in file)."""
    BUILT_IN = os.path.join(REPO, "presets", "default-presets.json")
    FIXTURE = os.path.join(TESTS, "fixtures", "presets.json")
    CONFIG = {"github_host": "github.com", "me": "octo", "check_interval": 60, "jira_team": "",
              "auto_review": {"enabled": True, "hours": {"from": "00:00", "to": "00:00"}},
              "repos": [{"repo": "acme/api", "name": "api", "blocker": True},
                        {"repo": "acme/web", "name": "web", "stale_main_guard": False},
                        {"repo": "acme/tools", "name": "tools", "blocker": False}]}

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
                 ("blocker", "yes", "Rockets: acme/api: blocker and auto_review are true or false"),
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
        self.assertEqual(merged["repos"][1], {"repo": "acme/web", "name": "web", "blocker": True, "auto_review": False})
        self.assertEqual(merged["repos"][2], self.CONFIG["repos"][2], "not in the preset: kept as it is")
        self.assertEqual(merged["repos"][3], {"repo": "acme/jobs", "name": "jobs", "blocker": True})
        self.assertEqual([(entry["name"], entry["host"], entry["evidence"]) for entry in changes["added"]],
                         [("jobs", None, "CODEOWNERS: * @acme/rockets")])
        self.assertEqual([(entry["name"], entry["what"]) for entry in changes["changed"]],
                         [("web", ["Stale-main guard off → on", "automatic review on → off"])])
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
            {"what": "Rule api · dotnet", "from": "Not reviewed, approves by itself", "to": "Comments only, approves by itself"},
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
        self.assertEqual(merged["repos"][-1], {"repo": "moon/api", "name": "api-2", "blocker": False,
                                               "host": "github.example.com"})
        self.assertEqual([(entry["name"], entry["host"]) for entry in changes["added"]], [("api-2", "github.example.com")])
        self.assertEqual((merged["jira_team"], merged["github_host"], changes["settings"]), ("ACME-Suns", "github.com", []))

    def test_with_no_repo_yet_the_preset_host_becomes_the_default(self):
        preset = dict(self.preset("Moons"), host="github.example.com")
        merged, changes = server.apply_preset({"github_host": "github.com", "repos": []}, preset)
        self.assertEqual((merged["github_host"], merged["repos"]),
                         ("github.example.com", [{"repo": "acme/tools", "name": "tools", "blocker": False}]))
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
                                                   dict(self.preset("Moons")["repos"][0], repo="acme/api", name="api")])
        merged, changes = server.apply_preset(self.CONFIG, preset)
        self.assertEqual(merged["repos"][-1], {"repo": "acme/tools", "name": "tools-2", "blocker": False,
                                               "host": "github.example.com"}, "acme/tools on github.com is another repo")
        self.assertEqual([(entry["name"], entry["host"]) for entry in changes["added"]], [("tools-2", "github.example.com")])
        self.assertEqual([entry["name"] for entry in changes["changed"]], ["api"], "the others on the preset's host")

    def test_your_own_file_names_each_host_needs_no_evidence_and_lists_the_hidden(self):
        mine = {"title": "Suns", "host": "github.com", "repos": [
            {"repo": "acme/api", "name": "api", "blocker": True, "auto_review": True},
            {"repo": "corp/one", "name": "one", "host": "github.example.com", "blocker": False, "auto_review": True}]}
        self.assertEqual(server.preset_problems({"presets": [mine], "hidden": ["Moons"]}, local=True), [])
        self.assertEqual(server.preset_problems({"presets": [dict(mine, host="")], "hidden": "Moons"}, local=True),
                         ["hidden: a list of titles", "Suns: host: a host name, e.g. github.com"])
        self.assertEqual(server.preset_problems({"host": "github.com", "presets": [mine]}), [
            "Suns: each repo needs repo, name, blocker, auto_review, evidence"] * 2, "a built-in one needs its evidence")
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
            {"repo": "acme/api", "name": "api", "blocker": True, "auto_review": False, "evidence": "mine"},
            {"repo": "api", "name": "api", "blocker": False, "auto_review": True, "evidence": "", "host": "github.example.com"}],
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
        diff = self.jira.text_diff("Given a gift\nWhen it settles\n", "Given a gift\nWhen it is voided\n\n")
        self.assertEqual(diff.splitlines(), ["      -When it settles", "      +When it is voided"])
        long = self.jira.text_diff("", "\n".join(f"line {n}" for n in range(50)))
        self.assertTrue(long.endswith("… 10 more lines"), long[-40:])


if __name__ == "__main__":
    unittest.main()
