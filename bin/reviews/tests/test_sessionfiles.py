"""The sessions' files (bin/reviews/: jobfiles.py, jobwait.py, firstprompt.py, readsnow.py, startsoon.py,
sessionend.py, rogue.py) take what they need of the rest of PR Watch through the Top they are given (top.py), never
by an import: the queue, the starts and a window's end, the watcher's marks, your private review's record, what a
review owes your session, the automatic update's wait. A test's own Top answers here, on the test kit's state
folder. Seconds. Their behaviour with the app's Top (bin/reviewstop.py): tests/test_jobfiles.py, test_jobwait.py,
test_firstprompt.py, test_threadread.py, test_startsoon.py, test_sessionend.py, test_sessionhistory.py."""
import os
import sys
import unittest
from datetime import datetime, timezone
from types import SimpleNamespace
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import commands, files, tmux  # noqa: E402
from reviews import api, jobfiles, sessionend  # noqa: E402
from kit import Kit  # noqa: E402

NOW = datetime(2026, 10, 15, 9, 0, tzinfo=timezone.utc)
PASS = {"repo": "api", "pr": 212, "name": "review-api-212", "session": "s-212", "startedAt": "2026-10-15T08:00:00Z",
        "limit": 30, "stay": 15}


def read(path):
    """A mark's stamp, or None: as the watcher's mark_of() reads it."""
    try:
        with open(path) as mark:
            return mark.read().strip()
    except OSError:
        return None


class Top:
    """The top as a test gives it: each call kept by name, each answer the test set (None when it set none)."""
    SOURCE, DONE_FILE, QUIET_FILE = "background reviews", ".pr-watchd.done", ".pr-watchd.quiet-step"

    def __init__(self, **answers):
        self.calls, self.answers = [], answers

    def __getattr__(self, name):
        def call(*args, **fields):
            self.calls.append((name, args, fields))
            answer = self.answers.get(name)
            return answer(*args, **fields) if callable(answer) else answer
        return call

    def called(self, name):
        return [args for called, args, _ in self.calls if called == name]


class SessionFiles(unittest.TestCase):

    def setUp(self):
        kit = Kit()
        self.addCleanup(kit.close)
        self.config = dict(kit.config(), label="local.pr-watch", auto_update=True)

    def keep(self, name, data):
        files.write_json(api.home(self.config, name), data)

    def test_a_running_job_is_stopped_through_the_top_and_its_step_read_here(self):
        self.keep("sessions.json", {"review-api-212": PASS})
        with mock.patch.object(commands, "outside", return_value=SimpleNamespace(stdout="")):
            jobs = api.running_jobs(Top(), self.config)
        self.assertEqual(jobs, [{"pr": "api #212", "kind": "review", "step": None, "stop": ["api", 212],
                                 "kept": False}])
        top = Top()
        self.assertEqual(api.stop_jobs(top, self.config, jobs), [])
        self.assertEqual(top.calls, [("end", (self.config, "api", 212), {"by": "Update"})])

    def test_a_job_that_ends_tries_the_waiting_update_through_the_top(self):
        top = Top(update_wait={"jobs": ["the review of api #212"]}, agent_loaded=True, retry_update=True)
        with mock.patch.object(commands, "outside", return_value=SimpleNamespace(stdout="")):
            self.assertTrue(api.job_ended(top, self.config))
        self.assertEqual(top.called("agent_loaded"), [("local.pr-watch",)])
        self.assertEqual(top.called("retry_update"), [(self.config,)])
        self.assertFalse(api.job_ended(Top(update_wait={}), self.config), "no wait: nothing to try")

    def test_a_first_prompt_waits_in_the_sessions_jobs_folder(self):
        command = api.first_prompt_command(self.config, "s1", "claude", "Review api #212")
        with open(command[-2]) as prompt:
            self.assertEqual(prompt.read(), "Review api #212")
        self.assertEqual(os.path.dirname(command[-2]), jobfiles.home(self.config, "s1"))
        api.drop_first_prompt(self.config, "s1")
        self.assertFalse(os.path.exists(jobfiles.home(self.config, "s1")))

    def test_what_a_review_reads_comes_from_the_top_s_claims_and_your_private_review(self):
        top = Top(live_claims={("api", 7): {"head": "abc1234"}})
        self.assertEqual(api.reads_now(top, self.config, "api", 7, sessions={}, in_thread=False), ("abc1234", None))
        top = Top(private_review={"head": "h1", "pushSeen": "h2", "textSeen": "t2"})
        self.assertEqual(api.entry_reads(top, self.config, {"private": True, "repo": "api", "pr": 7}), ("h2", "t2"))

    def test_the_answering_review_reads_for_the_top_s_time_limit(self):
        start = os.path.join(self.config["state_dir"], "talk.start.json")
        files.write_json(start, {"at": "2026-10-15T08:50:00Z", "tmux": "review-api-7", "session": "s-7",
                                 "head": "abc1234"})
        self.keep("sessions.json", {"review-api-7": {"session": "s-7"}})
        with mock.patch.object(tmux, "alive", return_value=True):
            self.assertEqual(api.thread_reads(Top(start_path=start, minutes=30), self.config, "api", 7, now=NOW),
                             ("abc1234", None))
            self.assertEqual(api.thread_reads(Top(start_path=start, minutes=5), self.config, "api", 7, now=NOW),
                             (None, None), "its 5 min are over")

    def test_a_free_worker_and_the_start_after_a_look_go_through_the_top(self):
        top = Top(busy_workers={"prs": 1, "mine": 0}, at_once=2, queue=[("api: PR 7 queued", None)], tick=[])
        self.assertTrue(api.worker_free(top, self.config, "prs"))
        repo = {"name": "api"}
        event = (repo, 7, ["PR 7 needs a pass"], "auto", "line")
        self.assertEqual(api.after_look(top, self.config, repo, ["PR 7 needs a pass"], [event]), [event])
        self.assertEqual(len(top.called("tick")), 1, "decided auto with a free worker: the start step now")

    def test_the_start_step_is_due_by_the_top_s_marks(self):
        self.keep("queue.json", [{"repo": "api", "pr": 7}])
        api.worker_freed(self.config)
        top = Top(mark_of=lambda folder, name: read(os.path.join(folder, name)))
        self.assertTrue(api.start_due(top, self.config, datetime.now(timezone.utc)))

    def test_a_finding_fixed_locally_is_the_top_s_to_tell(self):
        review = {"head": "abc1234def", "findings": [{"id": "f1", "mark": "local"}]}
        self.assertIn("ready to push: f1", sessionend.nothing_open(Top(fixed_locally=True), review))
        self.assertEqual(sessionend.nothing_open(Top(fixed_locally=False), review),
                         "every finding is marked done or not relevant at abc1234")

    def test_a_clean_review_ends_now_through_the_top_s_turn(self):
        record = dict(PASS, private=True, passEndedAt="2026-10-15T08:30:00Z")
        self.keep("sessions.json", {"review-api-212": record})
        top = Top(private_review={"head": "abc1234", "reviewedAt": "2026-10-15T08:20:00Z", "findings": []},
                  settle_one=[("api #212: session ended", None)])
        with mock.patch("reviews.jobwait.ended", return_value=False) as waited:
            said = api.end_when_clean(top, self.config, "api", 212)
        self.assertEqual(said, [("api #212: session ended", None)])
        self.assertEqual([name for name, *_ in top.calls if name in ("settle_one", "save_sessions", "tell")],
                         ["settle_one", "save_sessions", "tell"])
        self.assertEqual(waited.call_count, 1, "its window was a job: a waiting update tries now")

    def test_a_window_owes_your_session_by_the_top_s_answer(self):
        record = dict(PASS, private=True)
        self.assertEqual(api.closing(Top(owed={"f1": "x"}), self.config, record, "09:10"),
                         {"closesAt": None, "owes": True})
        self.assertEqual(api.closing(Top(owed={}), self.config, record, "09:10"), {"closesAt": "09:10"})

    def test_a_rogue_check_says_what_it_finds_to_the_top_s_errors(self):
        found = {"windows": {}, "processes": [], "sessions": {"review-api-212": PASS}, "reopened": {}}
        top = Top()
        with mock.patch("reviews.rogue.scan", return_value=found):
            api.rogue_check(top, self.config, NOW)
            self.assertEqual(api.rogue_look(self.config)["shown"], [], "seen once: not counted yet")
            api.rogue_check(top, self.config, NOW)
        reported = top.called("report")
        self.assertEqual(len(reported), 1, "found again by the second check")
        self.assertEqual(reported[0][:2], ("background reviews", "warning"))
        self.assertEqual(api.rogue_count(self.config), 1)
        look = api.rogue_look(self.config)
        self.assertEqual((look["shown"], look["group"], bool(look["at"])),
                         (["tmux review-api-212 (its window is gone)"], "|group|rogue sessions", True))

    def test_the_timer_and_the_server_are_said_as_pr_watch_s_own(self):
        found = {"windows": {api.TIMER: {"since": "x", "pid": 9}}, "processes": [{"pid": 4, "since": "y",
                                                                                  "server": True}]}
        self.assertEqual([part["own"] for part in api.own_parts(found)], ["the review timer",
                                                                         "PR Watch's tmux server"])
        self.assertEqual(api.TIMER, "pr-watch-timer", "the review timer's window keeps its name")


if __name__ == "__main__":
    unittest.main()
