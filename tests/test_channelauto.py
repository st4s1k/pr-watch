"""Findings reach your Claude session in the repo by themselves (bin/channelauto.py, bin/channelhint.py): a private
review with open findings opens its PR's channel, the review joins it, and a session on that PR's branch hears it
once from pr-watch's hook. The maintainer: "I don't want to maintain two windows, intellij and pr watch UI". No
sandbox: temporary folders, a git clone of our own, the clock given."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import background  # noqa: E402
import channel  # noqa: E402
import channelauto  # noqa: E402
import channelfile  # noqa: E402
import autofix  # noqa: E402
import channelhint  # noqa: E402
import mine  # noqa: E402
import prwatch  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402

T0 = datetime(2026, 10, 4, 9, 30, tzinfo=timezone.utc)
HEAD = "a" * 40
FINDINGS = [{"file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": "for _ in range(3):"},
            {"file": "src/db.py", "line": 9, "problem": "The connection leaks.", "fix": ""}]


class Base(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.notices = os.path.join(self.tmp, "notifications.log")    # an error's notification: a line here, never
        notices = mock.patch.dict(os.environ, {"PR_WATCH_NOTIFIER_LOG": self.notices})   # the Mac's screen
        notices.start()
        self.addCleanup(notices.stop)
        self.repo = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "reference_repos": [], "auto_review": {},
                       "repos": [self.repo], "session_list": True, "title": "PR Watch"}
        os.makedirs(channel.folder(self.config))
        os.makedirs(selfreview.folder(self.config, "api"))

    def review(self, findings, head=HEAD, branch="feature/retry"):
        """One private review of api #199 as a pass ends it: self-start's file, the findings file, self-end."""
        prwatch.write_json(selfreview.start_path(self.config, "api", 199),
                           {"head": head, "text": "t", "branch": branch, "title": "Retry the upload"})
        prwatch.write_json(selfreview.draft_path(self.config, "api", 199),
                           {"head": head, "summary": "one line", "findings": findings, "fixed": []})
        code, message = selfreview.end(self.config, self.repo, 199)
        self.assertEqual(code, 0, message)
        return selfreview.read(self.config, "api", 199)

    def text(self):
        with open(channel.opened(self.config, "api", 199)["file"]) as source:
            return source.read()


class OpensByItself(Base):

    def test_a_pass_with_open_findings_opens_the_channel_without_a_press(self):
        record = self.review(FINDINGS)
        self.assertEqual((record["branch"], record["title"]), ("feature/retry", "Retry the upload"), "kept for the hook")
        opened = channel.opened(self.config, "api", 199)
        self.assertEqual((opened["name"], opened["auto"], opened["line"]), ("api-199", True, "/open-channel join api-199 api"))
        self.assertNotIn("joined", opened, "the review joins at the channels' turn, once its pass has ended")
        text = self.text()
        self.assertIn('"Retry the upload"', text)
        self.assertIn("The retry never stops.", text)
        self.assertIn("The connection leaks.", text)
        with open(os.path.join(self.config["state_dir"], "actions.log")) as log:
            self.assertIn("api PR 199: channel api-199 opened by itself: 2 open findings", log.read())

    def test_a_clean_pass_opens_none(self):
        self.review([])
        self.assertIsNone(channel.opened(self.config, "api", 199))

    def test_off_in_settings_opens_none_and_a_channel_open_already_hears_the_result(self):
        self.config["auto_review"]["open_channel"] = False
        self.review(FINDINGS)
        self.assertIsNone(channel.opened(self.config, "api", 199), "Open a channel for findings by itself: off")
        self.config["auto_review"]["open_channel"] = True
        channel.open_channel(self.config, self.repo, 199, "Retry the upload", selfreview.read(self.config, "api", 199),
                             "/r", T0)
        self.review([dict(FINDINGS[0], earlier="f1")], head="b" * 40)
        self.assertNotIn("auto", channel.opened(self.config, "api", 199), "the one open stays: one per PR")
        self.assertIn("private review at bbbbbbb: 0 new, 1 fixed, 1 still open", self.text())
        self.assertEqual(len(channel.registry(self.config)), 1)

    def test_a_channel_closing_is_left_to_its_acks(self):
        self.review(FINDINGS)
        channel.close(self.config, "api", 199, "Close on the card", T0)
        self.review([dict(FINDINGS[0], earlier="f1")], head="b" * 40)
        self.assertTrue(channel.opened(self.config, "api", 199).get("closing"), "not replaced while it waits")


class TheReviewJoins(Base):

    def setUp(self):
        super().setUp()
        self.started = []
        self.start = lambda *pr: self.started.append(pr)

    def running(self, ended):
        record = {"session": "s1", "repo": "api", "pr": 199, "private": True}
        prwatch.write_json(background.home(self.config, "sessions.json"),
                           {background.session_name("api", 199): dict(record, passEndedAt="2026-10-04T09:31:00Z")
                            if ended else record})

    def test_it_joins_once_the_pass_has_ended_claimed_once_and_again_only_when_that_join_said_nothing(self):
        os.makedirs(background.home(self.config))
        self.running(ended=False)
        self.review(FINDINGS)
        self.assertEqual(channelauto.due_joins(self.config, T0, self.start), [], "its pass still runs")
        self.running(ended=True)
        with background.locked(background.home(self.config, "sessions.json")):   # as the watcher's and the timer's
            said = channelauto.due_joins(self.config, T0, self.start)              # turns hold it: no deadlock
        self.assertEqual((self.started, said), ([("api", 199)], ["api PR 199: the review joins channel api-199, opened "
                                                                   "by itself"]))
        self.assertEqual(channelauto.due_joins(self.config, T0 + timedelta(minutes=1), self.start), [],
                         "a second turn (the page's read beside the timer's) starts no second join")
        self.assertEqual(len(channelauto.due_joins(self.config, T0 + timedelta(minutes=11), self.start)), 1,
                         "a join that said nothing in 10 min (its process died) is started again")
        channel.joined(self.config, "api", 199, "open session", "pr-watch-api-199-channel", None, "s1")
        self.assertEqual(channelauto.due_joins(self.config, T0 + timedelta(minutes=30), self.start), [])
        self.assertEqual(len(self.started), 2)

    def test_a_join_that_fails_is_said_on_the_card_and_in_errors_and_not_tried_again(self):
        self.review(FINDINGS)
        import channeljoin
        failing = lambda *args: (_ for _ in ()).throw(RuntimeError("tmux is gone"))   # noqa: E731
        with mock.patch.object(channeljoin, "join_channel", failing), mock.patch.object(prwatch, "load",
                                                                                         lambda: self.config), \
                mock.patch.object(sys, "argv", ["channelauto.py", "join", "api", "199"]):
            channelauto.main()
        self.assertEqual(channel.opened(self.config, "api", 199)["joinWhy"], "the join failed: tmux is gone")
        self.assertIn("the review did not join the channel that opened by itself: tmux is gone",
                      open(os.path.join(self.config["state_dir"], "errors.log")).read())
        with open(self.notices) as log:
            self.assertIn("the review did not join the channel that opened by itself: tmux is gone",
                          json.loads(log.readline())["text"], "its notification went to the log")
        self.assertEqual(channelauto.due_joins(self.config, T0 + timedelta(hours=1), self.start), [], "not again")

    def test_a_channel_opened_with_a_press_is_left_to_the_press(self):
        channel.open_channel(self.config, self.repo, 199, "Retry the upload", {"head": HEAD, "findings": FINDINGS},
                             "/r", T0)
        self.assertEqual(channelauto.due_joins(self.config, T0, self.start), [])
        self.assertEqual(self.started, [])

    def test_a_failure_never_stops_the_pass_from_ending(self):
        os.chmod(channel.folder(self.config), 0o500)        # the channel cannot be written
        self.addCleanup(os.chmod, channel.folder(self.config), 0o700)
        self.review(FINDINGS)                               # self-end still records and exits 0
        self.assertIn("the channel for the private review's findings did not open",
                      open(os.path.join(self.config["state_dir"], "errors.log")).read())


class TheHookSaysIt(Base):

    def setUp(self):
        super().setUp()
        self.clone = os.path.join(self.tmp, "api")
        for args in (["init", "-q", self.clone], ["-C", self.clone, "remote", "add", "origin",
                                                  "https://github.com/acme/api.git"],
                     ["-C", self.clone, "checkout", "-q", "-b", "feature/retry"],
                     ["-C", self.clone, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty",
                      "-m", "x"]):
            subprocess.run(["git", *args], check=True, capture_output=True)
        self.review(FINDINGS)
        self.config["auto_fix"] = {"on": True}            # off, pr-watch tells your sessions nothing by itself
        autofix.put(self.config, "api", 199, True, "test")    # and the PR's own, on its card

    def test_the_line_comes_once_to_a_session_on_that_branch(self):
        self.config["auto_fix"] = {"on": False}
        self.assertEqual(channelhint.line(self.config, "s-1", self.clone, T0), "", "Enable Auto-fix off: no line")
        self.config["auto_fix"] = {"on": True}
        autofix.put(self.config, "api", 199, False, "test")
        self.assertEqual(channelhint.line(self.config, "s-1", self.clone, T0), "", "the PR's own Auto-fix off: no line")
        autofix.put(self.config, "api", 199, True, "test")
        line = channelhint.line(self.config, "s-1", self.clone, T0)
        self.assertEqual(line, "api #199: 2 open findings of the private review in channel api-199; join it with "
                               "/open-channel join api-199 api · auto-fix on: fix, test, stage; never commit or push; "
                               "watch it: this Claude Code takes no session messages, so pr-watch cannot bring them "
                               "(from pr-watch; the open-channel skill says what to do)", "no session list here: it watches")
        self.assertEqual(channelhint.line(self.config, "s-1", os.path.join(self.clone, ".git"), T0), "",
                         "once per channel per session, from any folder of the clone")
        self.assertTrue(channelhint.line(self.config, "s-2", self.clone, T0).endswith(
            "pr-watch cannot bring them (from pr-watch; the open-channel skill says what to do)"),
            "a second session on the branch hears it too: the first to join fixes")

    def test_never_to_a_session_on_another_branch_or_with_the_hook_off(self):
        subprocess.run(["git", "-C", self.clone, "checkout", "-q", "-b", "other"], check=True)
        self.assertEqual(channelhint.line(self.config, "s-1", self.clone, T0), "")
        subprocess.run(["git", "-C", self.clone, "checkout", "-q", "feature/retry"], check=True)
        self.config["session_list"] = False
        self.assertEqual(channelhint.line(self.config, "s-1", self.clone, T0), "", "Show waiting PRs … off: no hook")
        self.config["session_list"] = True
        self.assertEqual(channelhint.line(self.config, "s-1", self.tmp, T0), "", "not a clone")
        channel.close(self.config, "api", 199, "Close on the card", T0)
        self.assertEqual(channelhint.line(self.config, "s-1", self.clone, T0), "", "a closing channel")

    def test_a_channel_opened_again_is_heard_again_and_none_with_nothing_left_open(self):
        self.assertTrue(channelhint.line(self.config, "s-1", self.clone, T0))
        opened = channel.opened(self.config, "api", 199)["openedAt"]
        with open(os.path.join(channel.folder(self.config), channelhint.HEARD)) as source:
            self.assertEqual(json.load(source), {f"api-199 {opened}": {"s-1": "2026-10-04T09:30:00Z"}})
        channel.close(self.config, "api", 199, "all fixed", T0)
        channel.due(self.config, T0 + timedelta(minutes=1))   # no ack in 30 s: removed, its name free again
        channel.open_channel(self.config, self.repo, 199, "Retry the upload", selfreview.read(self.config, "api", 199),
                             "/r", T0 + timedelta(hours=1))
        self.assertEqual(channel.opened(self.config, "api", 199)["name"], "api-199")
        self.assertTrue(channelhint.line(self.config, "s-1", self.clone, T0 + timedelta(hours=1)), "a new channel")
        for finding in ("f1", "f2"):
            selfmark.mark(self.config, "api", 199, finding, "done")
        self.assertEqual(channelhint.line(self.config, "s-9", self.clone, T0), "", "nothing left open: no line")


class AutoFixPerPr(Base):

    def test_with_the_setting_off_a_pr_whose_own_auto_fix_is_on_still_opens_its_channel(self):
        """Item: "Auto-fix per PR": its new findings go to your session by themselves, so they need a channel."""
        self.config["auto_review"] = {"open_channel": False}
        self.config["auto_fix"] = {"on": True}
        self.review(FINDINGS)
        self.assertIsNone(channel.opened(self.config, "api", 199), "the setting off and the PR's Auto-fix off: none")
        autofix.put(self.config, "api", 199, True, "test")
        self.review(FINDINGS, head="b" * 40)
        self.assertEqual(channel.opened(self.config, "api", 199)["name"], "api-199")


class TheDebateSettles(Base):

    def test_a_mark_set_on_the_card_is_final_kept_at_later_heads_and_told_in_the_channel(self):
        self.review(FINDINGS)
        self.assertEqual(mine.mark_finding(self.config, {"repo": "api", "pr": 199, "id": "f2", "mark": "not relevant"}),
                         (True, "api #199: f2 marked not relevant"))
        self.assertEqual(channelfile.sent(channel.opened(self.config, "api", 199)["file"])[-1],
                         ("pr-watch", "all", "f2 marked not relevant on the card by the person: final"))
        refused = selfmark.mark(self.config, "api", 199, "f2", "", why="the review wants it open")
        self.assertEqual(refused, (False, "api #199: f2 was marked not relevant on the card by the person: final"))
        record = self.review([dict(FINDINGS[0], earlier="f1"), dict(FINDINGS[1], earlier="f2")], head="b" * 40)
        self.assertEqual([(item["id"], item["mark"], item.get("markBy")) for item in record["findings"]],
                         [("f1", "", None), ("f2", "not relevant", "you")])
        self.assertTrue(selfmark.mark(self.config, "api", 199, "f2", "", by_hand=True)[0], "you may change your own")
        self.assertNotIn("markBy", selfreview.read(self.config, "api", 199)["findings"][1])

    def test_the_author_has_the_last_word(self):
        self.review(FINDINGS)
        self.assertEqual(selfmark.mark(self.config, "api", 199, "f1", "not relevant",
                                       why="author's call: the upload retries in the client"),
                         (True, "api #199: f1 marked not relevant (author's call: the upload retries in the client)"))
        record = self.review([dict(FINDINGS[0], earlier="f1")], head="b" * 40)
        self.assertEqual(record["findings"][0]["why"], "author's call: the upload retries in the client")


if __name__ == "__main__":
    unittest.main()
