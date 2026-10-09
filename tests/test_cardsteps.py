"""A reviewing card shows the review's steps and what it did, live, as the GitHub status does: the six steps with their
states and counts (bin/reviewsteps.py), the rows of "What the review did" (bin/reviewactions.py), what the card reads
of the pass's files (bin/passcard.py), and a private review's steps, which have no lock on GitHub (bin/passloop.py).
The maintainer: "it's also weird that I don't see the review steps in the UI except some colored pills". No sandbox:
plain functions, a temporary folder."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import passcard  # noqa: E402
import passloop  # noqa: E402
import prwatch  # noqa: E402
import reviewactions  # noqa: E402
import reviewsteps  # noqa: E402
import selfreview  # noqa: E402
import ticketkey  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
NO_TICKET = "no ticket named in the branch, title or description"
SKIPS = {2: {"short": "no ticket", "why": NO_TICKET}}


class Steps(unittest.TestCase):

    def test_a_running_pass_has_six_steps_the_current_one_working(self):
        steps = reviewsteps.card_steps(3, {1: 3, 3: 4}, SKIPS)
        self.assertEqual([(step["name"], step["state"], step["actions"]) for step in steps], [
            ("Lock", "done", 3), ("Ticket", "skipped", None), ("Code", "working", 4), ("Find", "waiting", None),
            ("Comments", "waiting", None), ("Verdict", "waiting", None)])
        self.assertEqual(steps[1]["why"], NO_TICKET, "a skipped step says why, in full")
        self.assertEqual(steps[0]["what"], "holds the merge while the review runs")
        self.assertEqual([step["state"] for step in reviewsteps.card_steps(None, {}, {})], ["waiting"] * 6)

    def test_the_finished_steps_fold_to_one_line(self):
        done = reviewsteps.finished_card({1: 2, 3: 5, 4: 1, 6: 2}, {3: 2, 4: 7, 6: 8}, SKIPS)
        self.assertEqual(done["title"], "4 steps done, 2 skipped")
        self.assertEqual([(step["state"], step["why"], step["actions"]) for step in done["steps"]], [
            ("done", None, 2), ("skipped", NO_TICKET, None), ("done", None, 5), ("done", None, 1),
            ("skipped", "nothing posted", None), ("done", None, 2)])
        self.assertEqual(reviewsteps.done_words(0), "all 6 steps done")
        self.assertEqual(reviewsteps.done_words(5), "1 step done, 5 skipped")
        self.assertEqual(reviewsteps.final_skips({3: 5}, {3: 2}, SKIPS), {2: "no ticket", 4: "not entered",
                                                                       5: "nothing posted", 6: "not entered"},
                         "the lock's finished table keeps its few words")

    def test_the_rows_are_the_locks_and_add_up_to_each_steps_count(self):
        code = [("read", "read `a.py`", "to see it"), ("read", "read `a.py`", "to see it"),
                (reviewactions.BOOK, "lock", reviewactions.BOOK_WHY), ("check", "read the CI checks", "")]
        steps = {1: [(reviewactions.BOOK, "start of pass", reviewactions.BOOK_WHY)], 3: code}
        self.assertEqual(reviewactions.card_did(steps), [
            ["Lock", "pr-watch bookkeeping (start of pass)", reviewactions.BOOK_WHY, 1],
            ["Code", "read `a.py`", "to see it", 2], ["Code", "read the CI checks", "", 1],
            ["Code", "pr-watch bookkeeping (lock)", reviewactions.BOOK_WHY, 1]])
        self.assertEqual(reviewactions.counts(steps), {1: 1, 3: 4})
        many = [("read", f"read {number}", "") for number in range(5)]
        self.assertEqual(reviewactions.action_rows(many, 3), [("read 0", "", 1), ("read 1", "", 1),
                                                               ("and 3 more", "…", 3)])
        self.assertEqual(reviewactions.actions_table(code, 15).splitlines()[0], "| What it did | Why | × |")

    def test_a_finished_pass_keeps_every_row_in_the_order_they_ran(self):
        """Item: "A finished review is one line on its card; "What it did" opens its steps in a panel": the panel shows
        the picked step's every row in the order they ran, the app's bookkeeping rows never hidden, no "N more"."""
        book = lambda what: (reviewactions.BOOK, what, reviewactions.BOOK_WHY)  # noqa: E731
        code = [book("status"), *[("read", f"read {n}", "to see it") for n in range(40)], ("read", "read 3", "to see it"),
                book("status")]
        rows = reviewactions.finished_did({1: [book("start of pass")], 3: code})
        self.assertEqual(rows[:2], [
            ["Lock", "pr-watch bookkeeping: start of pass", reviewactions.BOOK_WHY, 1, reviewactions.BOOK],
            ["Code", "pr-watch bookkeeping: status", reviewactions.BOOK_WHY, 2, reviewactions.BOOK]],
            "each bookkeeping row where it first ran, its repeats merged, marked as bookkeeping")
        self.assertEqual([row[1] for row in rows[2:]], [f"read {n}" for n in range(40)], "nothing cut, in the order they ran")
        self.assertEqual((rows[5][3], rows[5][4]), (2, "read"), "a repeat merged where it first ran")
        self.assertEqual(sum(row[3] for row in rows), 1 + len(code), "the × add up to the steps' counts")
        self.assertEqual(len(reviewactions.card_did({3: code})), reviewactions.MAX_ROWS + 1,
                         "the running card keeps the lock's rows: its live view stays as it is")

    def test_a_command_nothing_describes_is_no_row_on_the_card_and_not_counted(self):
        """The card's rows are the lock's: a command with no description and no known pattern (it said only "ran a
        command") is left out, as a refused call; a step left with none counts 0."""
        calls = [("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}, "", "t0"),
                 ("Bash", {"command": "ls src"}, "", "t1"),
                 ("Bash", {"command": "gh pr diff 7", "description": "Read the diff — to see what changed"}, "",
                  "t2"),
                 ("Bash", {"command": "wc -l a b"}, "", "t3")]
        steps = reviewactions.per_step(calls, {2: 1, 3: 3})
        self.assertEqual(reviewactions.card_did(steps), [
            ["Lock", "pr-watch bookkeeping (start of pass)", reviewactions.BOOK_WHY, 1],
            ["Ticket", "read the diff", "to see what changed", 1]])
        self.assertEqual(reviewactions.counts(steps), {1: 1, 2: 1, 3: 0})
        self.assertIsNone(reviewactions.action("Bash", {"command": "ls src"}, set()))

    def test_pr_watchs_own_scripts_keep_a_row_in_fixed_words(self):
        """pr-watch's own scripts run with no description (background.py OWN_STEPS): each has fixed words, so leaving
        out what has nothing to say never drops a reference read or a reply."""
        app = "'/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/"
        book = lambda what: (reviewactions.BOOK, what, reviewactions.BOOK_WHY)
        read, reply = ("read", "read the reference repos", ""), ("post", "reply on a finding's thread", "")
        for command, row in ((f"{app}refs.py' grep -n -e retry-policy architecture", read),
                             (f"{app}refs.py' sync", read),
                             (f"{app}threadreply.py' api 7 f1 'fixed in 3a4b'", reply),
                             (f"{app}pr-watch-ctl.sh' reply api 7 f1 'fixed'", reply),
                             (f"{app}selfmark.py' api 7 f1 done 'fixed'", book("findings")),
                             (f"{app}settlefinding.py' api 7 f1 agreed 'a null check'", book("findings")),
                             (f"{app}threadread.py' api 7", book("findings")),
                             (f"{app}localreview.py' read api 7", book("findings")),
                             (f"{app}pr-watch-ctl.sh' report 'the push failed'", book("session"))):
            with self.subTest(command=command):
                self.assertEqual(reviewactions.action("Bash", {"command": command}, set()), row)
        said = {"command": f"{app}refs.py' grep -n -e retry-policy architecture",
                "description": "Search the platform repo for the retry policy — to check the retry limit"}
        self.assertEqual(reviewactions.action("Bash", said, set()),
                         ("check", "search the platform repo for the retry policy", "to check the retry limit"),
                         "a reference read the session described keeps its words")
        for command in ("cat refs.py", "cat src/prefs.py", "pr-watch-ctl.sh  reply"):
            with self.subTest(command=command):
                self.assertNotIn(reviewactions.action("Bash", {"command": command}, set()), (read, book("session")))


class Card(unittest.TestCase):
    """What the card reads of a pass's files: never GitHub."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-cardsteps-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}
        self.status = os.path.join(self.folder, "status")

    def write(self, line, saved=None, skips=None):
        with open(self.status, "w") as out:
            out.write(line)
        if saved is not None:
            prwatch.write_json(self.status + ".steps.json", saved)
        if skips:
            prwatch.write_json(self.status + reviewsteps.SKIPPED, {str(k): v for k, v in skips.items()})

    def test_the_card_reads_the_counts_and_rows_the_loop_saved(self):
        did = [["Lock", "pr-watch bookkeeping (start of pass)", reviewactions.BOOK_WHY, 3],
               ["Code", "read `a.py`", "to see it", 4]]
        self.write("3 reading the code\n", {"shown": {"step": 3, "actions": 4, "counts": {"1": 3, "3": 4}, "did": did}},
                   SKIPS)
        card = passcard.progress(self.status)
        self.assertEqual([(step["state"], step["actions"]) for step in card["steps"]], [
            ("done", 3), ("skipped", None), ("working", 4), ("waiting", None), ("waiting", None), ("waiting", None)])
        self.assertEqual((card["step"], card["actions"], card["did"]), (3, 4, did))
        self.assertEqual(card["detail"], "no ticket · reading the code")

    def test_a_count_from_before_the_step_moved_is_not_the_new_steps(self):
        self.write("4 looking for problems\n", {"shown": {"step": 3, "actions": 4, "counts": {"1": 3, "3": 4}}})
        card = passcard.progress(self.status)
        self.assertEqual([(step["state"], step["actions"]) for step in card["steps"][:4]],
                         [("done", 3), ("done", None), ("done", 4), ("working", None)])
        self.assertIsNone(card["actions"])
        self.write("4 looking for problems\n", {"shown": {"step": 4, "actions": 2, "counts": {"1": 3, "3": 4, "4": 2}}})
        self.assertEqual(passcard.progress(self.status)["steps"][3]["actions"], 2, "the loop saw the step: its count")

    def test_what_does_not_read_is_left_out(self):
        self.write("3 reading the code\n", {"shown": {"step": 3, "actions": 2, "counts": {"1": "3", "x": 2, "3": 2},
                                                      "did": [["Code", "read", "why", "2"], "a row",
                                                              ["Code", "read `a.py`", "", 2]]}})
        card = passcard.progress(self.status)
        self.assertEqual([step["actions"] for step in card["steps"][:3]], [None, None, 2])
        self.assertEqual(card["did"], [["Code", "read `a.py`", "", 2]])
        for saved in ({"shown": None}, {"shown": [3]}, {}):
            self.write("3 reading the code\n", saved)
            self.assertEqual(passcard.progress(self.status)["did"], [], saved)

    def test_the_finished_steps_say_when_the_pass_ran_and_keep_each_rows_kind(self):
        """Item: "A finished review is one line on its card": "✓ Reviewed in 6 min", and its panel's "review of <head> ·
        <when> · <how long>", from the pass's session record; each saved row keeps its kind (bookkeeping is faint)."""
        did = [["Lock", "pr-watch bookkeeping: claim", reviewactions.BOOK_WHY, 1, reviewactions.BOOK],
               ["Code", "read `a.py`", "", 5, "read"], ["Code", "read", "", 2, 7], ["Code", "x", "", True]]
        finished = dict(reviewsteps.finished_card({1: 1, 3: 5}, {3: 2}, SKIPS), did=did)
        prwatch.write_json(self.status + ".steps.json", {"finished": finished})
        record = {"startedAt": "2026-10-08T17:04:00Z", "passEndedAt": "2026-10-08T17:10:00Z", "head": "9c5502d1e2f3a4"}
        done = passcard.reviewed(self.status, record)
        self.assertEqual((done["startedAt"], done["endedAt"], done["head"]),
                         ("2026-10-08T17:04:00Z", "2026-10-08T17:10:00Z", "9c5502d"))
        self.assertEqual(done["did"], did[:2], "a kind that is no word, a count that is no number: left out")
        self.assertEqual([passcard.reviewed(self.status)[key] for key in ("startedAt", "endedAt", "head")], [None] * 3,
                         "no record: none known")

    def test_the_finished_steps_stay_until_the_next_pass_on_the_pr(self):
        status = passloop.status_path(self.config, "api", 7)
        os.makedirs(os.path.dirname(status))
        self.status = status
        finished = dict(reviewsteps.finished_card({1: 2, 3: 5}, {3: 2}, SKIPS), did=[["Code", "read `a.py`", "", 5]])
        self.write("6 posting the verdict\n", {"finished": finished})
        os.remove(status)                                    # the pass ended: its status file is gone
        done = passcard.reviewed(status)
        self.assertEqual((done["title"], len(done["steps"]), done["did"]), ("2 steps done, 4 skipped", 6,
                                                                           [["Code", "read `a.py`", "", 5]]))
        broken = dict(finished, steps=finished["steps"][:5])
        prwatch.write_json(status + ".steps.json", {"finished": broken})
        self.assertIsNone(passcard.reviewed(status), "not all six: nothing shown")
        prwatch.write_json(status + ".steps.json", {"finished": dict(finished, title=None)})
        self.assertIsNone(passcard.reviewed(status))
        prwatch.write_json(status + ".steps.json", {"finished": finished})
        with mock.patch.object(passloop.subprocess, "Popen") as popen, \
                mock.patch.object(prwatch, "stop_status_loops", return_value=0), \
                mock.patch.object(passloop, "session_folder", return_value=None):
            popen.return_value.pid = 4321
            passloop.begin(self.config, API, 7, "s2", "9001", {}, {"session": "s2", "repo": "api", "pr": 7})
        self.assertIsNone(passcard.reviewed(status), "a new pass starts without the last one's steps")


class PrivatePass(unittest.TestCase):
    """Your own PRs: a private review has no lock and no status on GitHub, so its steps begin here at self-start."""

    def setUp(self):
        self.folder = tempfile.mkdtemp(prefix="pr-watch-cardsteps-")
        self.addCleanup(shutil.rmtree, self.folder, True)
        self.config = {"state_dir": self.folder}

    def begin(self, ticket=("ABC-1", "branch")):
        with mock.patch.object(passloop.subprocess, "Popen") as popen, \
                mock.patch.object(prwatch, "stop_status_loops", return_value=0), \
                mock.patch.object(passloop, "session_folder", return_value=None):
            popen.return_value.pid = 4321
            status, running = passloop.begin(self.config, API, 199, "s1", passloop.NO_LOCK,
                                             dict(ticketkey.skips(ticket), **reviewsteps.PRIVATE),
                                             {"repo": "api", "pr": 199, "head": "abc", "private": True})
        return status, running, popen.call_args[0][0]

    def test_its_steps_begin_with_lock_comments_and_verdict_skipped_and_no_claim(self):
        status, running, loop = self.begin()
        self.assertEqual(status, os.path.join(self.folder, "background", "pr-watch-api-199", "status"))
        with open(status) as source:
            self.assertEqual(source.read(), "2 reading the ticket\n")
        self.assertEqual(loop[1:], [passloop.SCRIPT, "github.com/acme/api", "199", "-", status], "a loop with no lock")
        self.assertEqual(running, "running (pid 4321), without action counts: no log of this session in "
                                  "~/.claude/projects")
        with open(status + ".pass.json") as source:
            record = json.load(source)
        self.assertNotIn("session", record, "no claim to release when it goes quiet")
        self.assertEqual((record["marker"], record["pid"], record["private"]), ("-", 4321, True))
        card = passcard.progress(status)
        self.assertEqual([(step["name"], step["state"]) for step in card["steps"]], [
            ("Lock", "skipped"), ("Ticket", "working"), ("Code", "waiting"), ("Find", "waiting"),
            ("Comments", "skipped"), ("Verdict", "skipped")])
        self.assertEqual([step["why"] for step in card["steps"] if step["state"] == "skipped"],
                         ["a private review: no lock on GitHub", "a private review: its findings show on My PRs",
                          "a private review: no verdict on GitHub"])
        status, _, _ = self.begin(ticket=None)
        with open(status) as source:
            self.assertEqual(source.read(), "3 reading the code\n", "no ticket named: Ticket skipped too")

    def test_its_session_may_write_its_own_status_file_and_is_asked_to(self):
        with mock.patch.dict(os.environ, {"HOME": "/Users/me x"}):
            rules = selfreview.allowed_tools({"state_dir": "/s"}, "api", background.spelled, "/x/bin", 199)
            other = selfreview.allowed_tools({"state_dir": "/s"}, "api", background.spelled, "/x/bin")
        self.assertIn("Edit(//s/background/pr-watch-api-199/status)", rules)
        self.assertEqual([rule for rule in other if "/background/" in rule], [], "a reopened or channel session: not")
        prompt = selfreview.prompt({"state_dir": "/s", "repos": []}, API, 199, "s1", "pr-watch-api-199", 30, 30, "/x/bin")
        self.assertIn('line 1 "<step> <what is happening>" ("2 reading the ticket", "3 reading the code"', prompt)
        self.assertIn("and nothing else anywhere but that status file", prompt)

    def test_its_end_keeps_the_finished_steps_and_a_stop_drops_them(self):
        status, _, _ = self.begin()
        prwatch.write_json(status + ".pass.json", {"repo": "api", "pr": 199, "marker": "-", "sessionDir": "/x/s1"})
        with mock.patch.object(passloop, "finish", return_value="no lock to update") as finish, \
                mock.patch.object(prwatch, "stop_status_loops", return_value=1) as stopped:
            self.assertEqual(passloop.end_private(self.config, API, 199), "no lock to update")
        finish.assert_called_once_with(API, 199, "-", status, "/x/s1")
        stopped.assert_called_once_with(status)
        self.assertFalse(os.path.exists(status) or os.path.exists(status + reviewsteps.SKIPPED))
        self.assertEqual(passloop.end_private(self.config, API, 199), "no status file: no steps to keep")
        with mock.patch.object(passloop, "finish", side_effect=RuntimeError("boom")), \
                mock.patch.object(prwatch, "stop_status_loops", return_value=0):
            self.begin()
            self.assertEqual(passloop.end_private(self.config, API, 199), "steps not kept: boom", "never raises")
        status, _, _ = self.begin()
        with mock.patch.object(prwatch, "stop_status_loops", return_value=1) as stopped:
            self.assertEqual(background.end_pass(self.config, {"private": True, "name": "pr-watch-api-199",
                                                               "repo": "api", "pr": 199}, "stopped"), "")
        stopped.assert_called_once_with(status)
        self.assertFalse(os.path.exists(status), "Stop or its time limit: no step left on its card")


if __name__ == "__main__":
    unittest.main()
