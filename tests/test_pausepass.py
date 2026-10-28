"""A running review paused and going on later in its own session (bin/pausepass.py), and the question when a press
sends a PR to the front of a queue whose workers are all busy (bin/busyfront.py; its answers on the dashboard and
its setting: test_server, the review-now and rules tests; the page's: test_pages, the review line's). The
maintainer: "moving an item higher in the review queue should pause the currently running worker and start a new
worker for the higher item", then "a button somewhere in the queue on the job should be there, for pause". A sandbox
with the fake gh, tmux and claude; PR_WATCH_NOW is the clock file the sessions read."""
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
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
import pausepass  # noqa: E402
import prwatch  # noqa: E402
import test_sessions as sessions_tests  # noqa: E402  (the module, not its classes: their tests run there only)

from reviews import api as reviews  # noqa: E402

PAUSEPASS = os.path.join(REPO, "bin", "pausepass.py")


class GoOnByMessenger(unittest.TestCase):
    """A paused pass whose session takes Claude Code's messages is told "continue" through them, not typed."""

    def test_go_on_reaches_a_paused_session_by_messenger_when_it_takes_messages(self):
        folder = tempfile.mkdtemp(prefix="pausepass-")
        self.addCleanup(shutil.rmtree, folder, True)
        config = {"state_dir": folder, "repos": [], "check_interval": 60}
        record = {"name": "review-api-215", "repo": "api", "pr": 215, "session": "s-215", "startedAt": "2026-10-06T10:00:00Z",
                  "limit": 30, "paused": "2026-10-06T10:05:00Z", "resume": True, "where": folder}
        prwatch.write_json(background.home(config, "sessions.json"), {"review-api-215": record})
        sent, typed = [], []
        row = {"session": "s-215", "messaging": True, "waiting": ""}
        with mock.patch.object(background, "listing", return_value={"queue": {}}), \
                mock.patch.multiple(reviews.TellHands, row=lambda hands, session: row,
                                    send=lambda hands, cfg, target, text: sent.append((target["session"], text))
                                    or ("sent", "")), \
                mock.patch.object(pausepass.paneinput, "type_into", side_effect=lambda *args: typed.append(args)):
            said = pausepass.go_on_next(config, set(), prwatch.parse_stamp("2026-10-06T10:30:00Z"))
        self.assertEqual([(session, text.split("\n")[0]) for session, text in sent], [("s-215", "continue")])
        self.assertEqual(typed, [], "nothing typed: the session takes messages")
        self.assertEqual(said, [("api PR 215: background review goes on after its pause (tmux review-api-215)", None)])


class Paused(unittest.TestCase):
    """api #215 (2 lines) is new in the fixture: the first check starts its pass; one PR-review worker. api's remote
    has a commit, so each pass gets its own folder, as on a real repo: a paused pass holds its folder, and with no
    commit to make a folder of every pass would share pr-watch's clone, the next waiting for it."""
    cycle, set_clock, sessions, started, closed, new_pr, stop, queued, said, review_now, dismissals = (
        getattr(sessions_tests.Background, name) for name in ("cycle", "set_clock", "sessions", "started", "closed",
                                                              "new_pr", "stop", "queued", "said", "review_now",
                                                              "dismissals"))

    def setUp(self):
        sessions_tests.Background.setUp(self)
        self.prompted = set()
        self.box.reference_repo("acme/api", {"README.md": "api\n"})

    def in_bin(self, code, **env):
        """Python in the sandbox with bin/ on its path and the sandbox's clock: what it prints."""
        done = self.box.run(["/usr/bin/python3", "-c", "import json, sys; sys.path.insert(0, 'bin'); " + code],
                            env=dict({"PR_WATCH_NOW": self.clock, "FAKE_CLAUDE": "hang", "PR_WATCH_SENT_WAIT": "3"}, **env))
        self.assertEqual(done.returncode, 0, done.stderr)
        return done.stdout

    def by_hand(self, what, number, **env):
        """`pausepass.py pause|resume api <number>`, as the dashboard's row does it."""
        self.at_its_prompt(f"review-api-{number}")
        return self.box.run(["/usr/bin/python3", PAUSEPASS, what, "api", str(number)],
                            env=dict({"PR_WATCH_NOW": self.clock, "FAKE_CLAUDE": "hang", "PR_WATCH_SENT_WAIT": "3"}, **env))

    def at_its_prompt(self, name="review-api-215"):
        """The pass's session in Claude Code's list, its window at an empty prompt (Sandbox.at_prompt), once."""
        record = self.sessions().get(name)
        if record and name not in self.prompted:
            self.prompted.add(name)
            self.box.at_prompt(name, record["session"])

    def start_step(self):
        self.at_its_prompt()
        self.in_bin("import background, prwatch; background.start_now(prwatch.load())")

    def listing(self):
        return json.loads(self.in_bin("import background, prwatch; print(json.dumps(background.listing(prwatch.load())))"))

    def escapes(self, name):
        return sum(1 for args in self.box.tmux() if args[:1] == ["send-keys"] and f"={name}:" in args
                   and args[-1] == "Escape")

    def typed(self, name):
        """The lines Enter sent into a session's window (the fake tmux keeps them)."""
        try:
            with open(os.path.join(self.box.fake, "tmux", f"{name}.sent")) as sent:
                return [json.loads(line).split("\n")[0] for line in sent if line.strip()]   # its mark follows
        except FileNotFoundError:
            return []

    def paused_for_220(self):
        """215 runs, 220 waits; Go first on 220, then the busy question's Pause: 215 paused, 220 started."""
        self.new_pr(220, 5)
        self.cycle(FAKE_CLAUDE="hang")
        self.assertEqual((self.started(), self.queued()), (["review-api-215"], [220]))
        moved = self.review_now(220)
        self.assertEqual(moved.returncode, 0, moved.stderr)
        return self.in_bin("import background, busyfront, prwatch; config = prwatch.load(); "
                           "asked = busyfront.question(config, 'api#220'); "
                           "ok, message, start = busyfront.pause_for(config, 'api#220', 'the test'); "
                           "print(json.dumps({'asked': asked, 'message': message})); "
                           "start and background.start_now(config)")

    def test_go_first_with_every_worker_busy_pauses_the_review_that_started_by_itself_and_starts_the_moved_one(self):
        said = json.loads(self.paused_for_220())
        asked = said["asked"]
        self.assertEqual((asked["title"], asked["sub"], asked["pause"]["title"], asked["add"]["title"]),
                         ("The PR-review worker is busy", "Start api #220 now?", "Pause api #215 and start it",
                          "Add another worker and start it"))
        self.assertRegex(asked["pause"]["text"], r"^api #215 started by itself at \d\d:\d\d\. It keeps its work and goes "
                                                 r"on next, in its own session\. Its lock stays on GitHub\.$")
        self.assertEqual((asked["add"]["text"], asked["wait"]["title"]),
                         ("2 reviews at the same time: more of your usage at once.", "Wait at the front"))
        self.assertEqual(said["message"], "api #215 paused: it goes on next, in its own session; api #220 starts in its "
                                          "worker")
        self.assertEqual(self.escapes("review-api-215"), 1, "Esc, as you would")
        record = self.sessions()["review-api-215"]
        self.assertEqual((bool(record.get("paused")), record.get("pausedBy"), record.get("madeWayFor")),
                         (True, "the test", "api#220"))
        self.assertEqual((self.started(), self.closed()), (["review-api-215", "review-api-220"], []),
                         "220 starts in that worker; 215's window and session are kept")
        self.assertEqual(self.dismissals(215), [], "its lock stays on GitHub: nothing merges half-reviewed")
        listed = self.listing()
        self.assertEqual((listed["running"], listed["runs"]["prs"]), (["api#220"], ["api#220"]))
        self.assertEqual((listed["sessions"]["api#215"]["phase"], bool(listed["sessions"]["api#215"]["paused"]),
                          listed["sessions"]["api#215"]["endsAt"]), ("reviewing", True, None), "no time limit while paused")
        self.assertIn("api PR 215: background review paused from the test (tmux review-api-215); api #220 goes first",
                      self.said())
        self.assertIsNone(json.loads(self.in_bin("import busyfront, prwatch; "
                                                 "print(json.dumps(busyfront.question(prwatch.load(), 'api#215')))")),
                          "a paused pass not sent first: no question")

    def test_the_paused_one_goes_on_in_its_own_session_when_a_worker_frees_and_paused_time_does_not_count(self):
        self.paused_for_220()
        started = self.sessions()["review-api-215"]["startedAt"]
        self.set_clock(minutes=10)
        self.stop(220)                                    # its worker comes free
        self.start_step()
        self.assertEqual(self.typed("review-api-215"), ["continue"], "it goes on where it stopped")
        record = self.sessions()["review-api-215"]
        self.assertEqual(({"paused", "pausedBy", "madeWayFor", "resume"} & set(record), record.get("pausedFor")),
                         (set(), 600))
        self.assertEqual(self.listing()["sessions"]["api#215"]["endsAt"],
                         (prwatch.parse_stamp(started) + timedelta(minutes=40)).strftime(prwatch.STAMP),
                         "its 30 min limit, and the 10 min it was paused")
        self.assertEqual((self.started(), self.closed()), (["review-api-215", "review-api-220"], ["review-api-220"]),
                         "no new session: the same one goes on")
        self.assertIn("api PR 215: background review goes on after its pause (tmux review-api-215)", self.said())

    def test_paused_time_does_not_count_toward_its_time_limit(self):
        """215 starts at T0 with a 30 min limit, is paused for 10 min, then goes on: its limit is at T0 + 40 min."""
        self.paused_for_220()
        self.set_clock(minutes=10)
        self.stop(220)
        self.start_step()                                 # 215 goes on, 10 min paused
        self.assertEqual(self.typed("review-api-215"), ["continue"])
        over = "api PR 215: background review stopped: over its 30 min limit (tmux review-api-215)"
        self.set_clock(minutes=35)
        self.start_step()
        self.assertFalse([line for line in self.said() if line.startswith(over)], "35 min after its start, 25 of them run")
        self.assertIn("review-api-215", self.sessions())
        self.set_clock(minutes=41)
        self.start_step()
        self.assertTrue([line for line in self.said() if line.startswith(over)], "past 30 min of running: stopped")

    def test_pause_by_hand_frees_its_worker_for_the_next_and_the_paused_one_goes_on_before_the_others(self):
        self.new_pr(220, 5)
        self.new_pr(221, 9)
        self.cycle(FAKE_CLAUDE="hang")                    # 215 runs; 220, then 221 wait
        paused = self.by_hand("pause", 215)
        self.assertEqual((paused.returncode, paused.stdout),
                         (0, "api #215 paused: it goes on next, in its own session; its worker takes the next\n"),
                         paused.stderr)
        self.assertEqual((self.started(), self.queued()), (["review-api-215", "review-api-220"], [221]))
        listed = self.listing()
        self.assertEqual((listed["running"], listed["queue"]["api#221"].get("place")), (["api#220"], 1))
        self.set_clock(minutes=1)                         # a worker that comes free after the pause, not in its second
        self.stop(220)
        self.start_step()
        self.assertEqual((self.typed("review-api-215"), self.queued()), (["continue"], [221]),
                         "the paused one goes on next, before 221")
        self.assertEqual(self.by_hand("pause", 220).stderr, "api #220: no review of it runs\n")

    def test_resume_puts_it_first_and_starts_it_with_a_free_worker(self):
        self.cycle(FAKE_CLAUDE="hang")
        self.by_hand("pause", 215)
        self.assertEqual(self.typed("review-api-215"), [], "nothing queued: its worker stays free, it waits")
        resumed = self.by_hand("resume", 215)
        self.assertEqual((resumed.returncode, resumed.stdout), (0, "api #215 goes on now, in its own session\n"),
                         resumed.stderr)
        self.assertEqual(self.typed("review-api-215"), ["continue"])
        self.assertEqual(self.by_hand("resume", 215).stderr, "api #215: not paused\n")

    def test_a_pause_waits_for_the_passs_own_start_or_end_step(self):
        self.cycle(FAKE_CLAUDE="hang")
        session = self.sessions()["review-api-215"]["session"]
        step = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)", "watch-prs.py", "end-pass", "api",
                                 "215", session])        # as its end-pass looks in the process list
        self.addCleanup(step.kill)
        paused = self.by_hand("pause", 215)
        self.assertEqual(paused.stdout, "api #215 pauses once its start or end step ends; its worker takes the next\n",
                         paused.stderr)
        self.assertEqual((self.escapes("review-api-215"), bool(self.sessions()["review-api-215"].get("pausing"))),
                         (0, True), "never during its end step")
        self.assertTrue(self.in_bin("import prwatch, startsoon; print(startsoon.due(prwatch.load(), prwatch.clock()))")
                        .startswith("True"), "the tick lands it")
        step.kill()
        step.wait()
        self.start_step()
        self.assertEqual(self.escapes("review-api-215"), 1, "its step over: the pause lands")
        self.assertTrue(self.sessions()["review-api-215"].get("paused"))

    def test_its_status_line_says_it_is_paused_and_comes_back_when_it_goes_on(self):
        self.cycle(FAKE_CLAUDE="start")                   # start-pass: its status file and loop
        status = os.path.join(self.box.state, "background", "review-api-215", "status")
        self.assertTrue(self.box.wait_for(lambda: any(entry.get("step") == "start-pass" for entry in
                                                      self.box.lines("claude.log")), timeout=30, step=0.2))
        self.by_hand("pause", 215, FAKE_CLAUDE="start")
        with open(status) as source:
            lines = source.read().splitlines()
        self.assertEqual(lines[1:], ["paused: its worker was freed by hand"], "the lock's Waiting for:")
        self.by_hand("resume", 215, FAKE_CLAUDE="start")
        with open(status) as source:
            self.assertEqual(source.read().splitlines(), lines[:1])


class Victim(unittest.TestCase):
    """Which review the busy question's Pause names: the one that started by itself last; when you asked for every one
    that runs, the one you asked for first. Never one that ended, is paused, or is another queue's."""

    def victim(self, records, queue="prs"):
        with tempfile.TemporaryDirectory() as state:
            os.makedirs(os.path.join(state, "background"))
            with open(os.path.join(state, "background", "sessions.json"), "w") as out:
                json.dump({f"review-api-{n}": dict(record, repo="api", pr=n) for n, record in records.items()}, out)
            found = pausepass.victim({"state_dir": state}, queue)
            return found and found[1]["pr"]

    def test_the_one_that_started_by_itself_last(self):
        records = {1: {"startedAt": "2026-10-07T10:00:00Z", "asked": True},
                   2: {"startedAt": "2026-10-07T10:05:00Z"}, 3: {"startedAt": "2026-10-07T10:10:00Z"},
                   4: {"startedAt": "2026-10-07T10:20:00Z", "passEndedAt": "2026-10-07T10:25:00Z"},
                   5: {"startedAt": "2026-10-07T10:30:00Z", "paused": "2026-10-07T10:31:00Z"},
                   6: {"startedAt": "2026-10-07T10:40:00Z", "private": True},
                   7: {"startedAt": "2026-10-07T10:45:00Z", "checks": {"head": "1"}}}   # a short pass: never
        self.assertEqual(self.victim(records), 3)
        self.assertEqual(self.victim(records, "mine"), 6)

    def test_every_one_asked_for_the_one_asked_for_first(self):
        self.assertEqual(self.victim({1: {"startedAt": "2026-10-07T10:00:00Z", "asked": True, "queuedAt": "2026-10-07T09:58:00Z"},
                                      2: {"startedAt": "2026-10-07T10:15:00Z", "asked": True, "queuedAt": "2026-10-07T09:50:00Z"}}), 2)
        self.assertIsNone(self.victim({}))

    def test_a_pr_sent_to_the_front_after_the_pause_goes_before_it(self):
        """What you pressed last goes first: a paused pass whose turn came yields to a PR of its queue sent to the
        front after its pause, or after its Resume."""
        record = {"repo": "api", "pr": 1, "paused": "2026-10-07T10:00:00Z"}
        later = {"web#2": {"place": 1, "asked": True, "at": "2026-10-07T10:01:00Z"}}
        self.assertTrue(pausepass.yields(later, record))
        for found, why in (({"web#2": dict(later["web#2"], at="2026-10-07T09:59:00Z")}, "pressed before the pause"),
                           ({"web#2": dict(later["web#2"], private=True)}, "another queue"),
                           ({"web#2": dict(later["web#2"], asked=None)}, "only placed or queued, not sent"),
                           ({"web#2": {"asked": True, "at": "2026-10-07T10:01:00Z"}}, "one that cannot start yet")):
            with self.subTest(why=why):
                self.assertFalse(pausepass.yields(found, record))
        self.assertFalse(pausepass.yields(later, dict(record, resume="2026-10-07T10:02:00Z")), "Resume pressed after it")

    def test_its_time_limit_counts_only_its_running_time(self):
        record = {"startedAt": "2026-10-07T10:00:00Z", "limit": 30, "pausedFor": 600}
        config = {"state_dir": ""}                       # a pass from before the awake clock: nothing else left out
        self.assertEqual(pausepass.ends_stamp(record, config), "2026-10-07T10:40:00Z")
        self.assertIsNone(pausepass.ends_at(dict(record, paused="2026-10-07T10:05:00Z"), config))


if __name__ == "__main__":
    unittest.main()
