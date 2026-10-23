"""After pr-watch rebases a PR of yours, moves it onto the PR below, sets its base after that one merged, or skips it,
the PR's ticket's session hears it in one line, once per (main head, PR head) and outcome, with no answer asked
(bin/rebasetell.py, carried by bin/threadcarry.py, sent by bin/devtell.py; its words: bin/rebase/tests/test_words.py).
A ticket's session, 2026-10-13: its own rebase and Auto-rebase raced twice for one branch because nothing told it. No
sandbox: temporary folders, a fake session list, the send and the clock given."""
import json
import os
import re
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core.host import Host  # noqa: E402
import devtell  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase_api  # noqa: E402
import rebasetell  # noqa: E402
import selfreview  # noqa: E402
import threadcarry  # noqa: E402
import ticketsession  # noqa: E402
from thread import api as thread  # noqa: E402

T0 = datetime(2026, 10, 13, 9, 0, tzinfo=timezone.utc)
BRANCH = "feature/retry"
API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "lena"}
MAIN, HEAD, NEW = "c" * 40, "1" * 40, "2" * 40


def session(name, cwd="/work/api"):
    return {"pid": 1000 + sum(map(ord, name)), "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False,
            "tmux": "", "pr_watch": False, "headless": False, "messaging": True, "since": "2026-10-13T08:00:00Z"}


def pushed(**more):
    """A result of a push (bin/rebase/steps.py's), patches unchanged, on main."""
    return dict({"state": "rebased", "main": MAIN, "head": HEAD, "newHead": NEW, "base": "main", "patches": True,
                 "changedFiles": [], "check": None, "parent": None, "review": "carried", "local": None}, **more)


def skipped(why, text, **more):
    return dict({"state": "skipped", "why": why, "text": f"not rebased: {text}", "main": MAIN, "head": HEAD,
                 "base": "main", "parent": None}, **more)


class Told(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "auto_fix": {"on": True}, "repos": [API],
                       "solve_conflicts": {"on": False}}      # off: the skip tests below keep their meaning
        os.makedirs(self.config["state_dir"])
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", 199)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", 199), "w") as out:
            json.dump({"head": HEAD, "branch": BRANCH, "findings": []}, out)
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        self.found = [session("API-12")]
        devtell.remember(self.config, "api", 199, self.found[0], T0, "earlier", "delivered")   # told about it before
        self.sent = []

    def send(self, config, target, text):
        self.sent.append((target["name"], re.sub(r"\n\n\(message [0-9a-f]{8}\)$", "", text)))   # the mark deliver() adds
        return "sent", ""

    def look(self, folder):
        return {"/work/api": ("api", BRANCH)}.get(folder, (None, ""))

    def carry(self, at=T0):
        threadcarry.run(self.config, "api", 199, at, send=self.send, found=self.found, look=self.look, review=False)

    def tell(self, result, at=T0):
        rebasetell.tell(self.config, API, 199, result, at)

    def test_a_push_tells_the_tickets_session_once_in_one_line_with_no_answer_asked(self):
        host = Host(clock=lambda: T0, config=lambda: self.config, notify=None, github=None, log=None)
        host.plug(rebase_api)
        rebasetell.register(host)
        host.fire("rebase.done", self.config, API, 199, pushed())
        self.carry()
        self.assertEqual(self.sent, [("API-12", f"pr-watch, api #199 ({BRANCH}): rebased onto main ccccccc, new head "
                                                "2222222, patches unchanged")])
        self.assertEqual(thread.unanswered(thread.of(self.config["state_dir"], "api", 199)), {}, "nothing to answer")
        told = devtell.of(self.config, "api", 199)
        self.assertEqual((told["told"]["what"], told["rebase"]),
                         ("rebased onto main ccccccc, new head 2222222, patches unchanged", f"{MAIN}@{HEAD}:rebased:"))
        host.fire("rebase.done", self.config, API, 199, pushed())   # a second check on the same heads
        self.carry(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 1, "the same (main head, PR head): nothing more")

    def test_a_skip_tells_why_and_a_new_pair_is_told_again(self):
        self.tell(skipped("conflicts", "conflicts with main in src/X.java"))
        self.carry()
        self.assertEqual(self.sent[0][1], f"pr-watch, api #199 ({BRANCH}): not rebased: conflicts with main in "
                                          "src/X.java, yours to do")
        self.tell(skipped("conflicts", "conflicts with main in src/X.java", main="d" * 40))   # main moved on
        self.carry(T0 + timedelta(minutes=1))
        self.assertEqual(len(self.sent), 2, "a new main head: told again")

    def test_with_solve_by_itself_on_a_conflict_skip_tells_no_line(self):
        """Solve's message to the session says the conflict; a rebase line too would tell it twice."""
        self.config["solve_conflicts"] = {"on": True}
        self.tell(skipped("conflicts", "conflicts with main in src/X.java"))
        self.tell(skipped("dirty", "your checkout of feature/retry has uncommitted changes"))
        under = {"kind": "moved", "number": 198}
        self.tell(skipped("conflicts", "conflicts with #198's new head in src/X.java", parent=under, main="d" * 40))
        self.assertEqual([one["text"] for one in thread.of(self.config["state_dir"], "api", 199)["log"]],
                         ["not rebased: your checkout of feature/retry has uncommitted changes, yours to do",
                          "not rebased: conflicts with #198's new head in src/X.java, yours to do"],
                         "only a conflict with main is Solve's; a dirty checkout and a conflict under a PR are not")

    def test_a_push_after_a_skip_at_the_same_heads_is_told(self):
        """Rebase now after Auto-rebase skipped: the session must hear the branch moved, or it rebases it too."""
        self.tell(skipped("dirty", "your checkout of feature/retry has uncommitted changes"))
        self.tell(pushed())
        self.carry()
        self.assertEqual(len(self.sent), 1, "both in one message")
        self.assertIn("uncommitted changes, yours to do; rebased onto main ccccccc, new head 2222222", self.sent[0][1])

    def test_a_skip_is_not_told_to_pr_watchs_own_fixer_but_a_push_is(self):
        """pr-fix never rebases on main: a skip is nothing for it to do; a push moved the branch under it."""
        own = {"session": "id-API-12", "claimed": ticketsession.STARTED}
        with mock.patch.object(ticketsession, "current", return_value=own):
            self.tell(skipped("conflicts", "conflicts with main in src/X.java"))
            self.tell(pushed(main="d" * 40))
        self.assertEqual([one["text"] for one in thread.of(self.config["state_dir"], "api", 199)["log"]],
                         ["rebased onto main ddddddd, new head 2222222, patches unchanged"])

    def test_a_session_not_told_before_reads_why_the_pr_is_its_own_under_the_line(self):
        devtell.change(self.config, "api", 199, {"told": None})
        self.tell(pushed())
        self.carry()
        lines = self.sent[0][1].splitlines()
        self.assertEqual(lines[0], f"pr-watch, api #199 ({BRANCH}): rebased onto main ccccccc, new head 2222222, "
                                   "patches unchanged")
        self.assertIn("#199 names no ticket", lines[1], "devintro's line")
        self.assertNotIn("Answer this message", self.sent[0][1])

    def test_the_watcher_and_rebase_now_hook_it(self):
        for script in ("minesteps.py", "rebasenow.py"):
            with open(os.path.join(REPO, "bin", script)) as source:
                self.assertIn("rebasetell.register(prwatch.HOST)", source.read(), script)

    def test_a_retarget_after_the_pr_below_merged_says_merged(self):
        self.tell(pushed(parent={"kind": "merged", "number": 196}))
        self.carry()
        self.assertIn("#196 merged: base set to main, rebased onto ccccccc", self.sent[0][1])

    def test_no_session_on_the_ticket_no_message(self):
        self.found = []
        self.tell(pushed())
        self.carry()
        self.assertEqual(self.sent, [])

    def test_with_the_prs_auto_fix_off_or_its_session_stopped_or_refused_nothing_is_told(self):
        myprs.put_auto_fix(self.config, "api", 199, False, "test")
        self.tell(pushed())
        self.carry()
        self.assertEqual((self.sent, thread.of(self.config["state_dir"], "api", 199).get("log")), ([], None),
                         "Auto-fix off: pr-watch tells nothing by itself")
        myprs.put_auto_fix(self.config, "api", 199, True, "test")
        devtell.change(self.config, "api", 199, {"stopped": "id-API-12"})   # Stop telling on its card
        self.tell(pushed(main="d" * 40))
        self.carry()
        self.assertEqual(self.sent, [], "a session you stopped telling hears nothing")
        devtell.change(self.config, "api", 199, {"stopped": None, "refused": {"id-API-12": {"word": "not-mine"}}})
        self.tell(pushed(main="e" * 40))
        self.carry()
        self.assertEqual(self.sent, [], "nor one that said the PR is not its")

    def test_with_other_messages_the_line_goes_among_them_and_asks_nothing_of_its_own(self):
        thread.say(self.config["state_dir"], "api", 199, thread.REVIEW, thread.YOU, ["f1"], "it retries forever", T0)
        self.tell(pushed())
        self.carry()
        text = self.sent[0][1]
        self.assertIn("2 new messages for you", text)
        self.assertIn("pr-watch: rebased onto main ccccccc, new head 2222222, patches unchanged", text)
        self.assertEqual(devtell.topics({"kind": thread.REBASE, "ids": []}), set(), "a rebase line: no topic")

    def test_a_failure_is_one_warning_never_the_rebases(self):
        with mock.patch.object(devtell, "change", side_effect=OSError("disk full")), \
                mock.patch.object(rebasetell.prwatch, "report") as report:
            self.tell(pushed())
        self.assertIn("the rebase was not told to the PR's session: disk full", report.call_args[0][2])


if __name__ == "__main__":
    unittest.main()
