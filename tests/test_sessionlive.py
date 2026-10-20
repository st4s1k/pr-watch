"""What each PR Watch session does and waits for, as one line on its card and its My tickets row (bin/sessionlive.py):
read by code from Claude Code's session list, the session's log (its background runs) and the line it set. Temporary
folders and fixture logs; milliseconds."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock
from datetime import datetime, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import clock  # noqa: E402
import nowlines  # noqa: E402
import sessionlive  # noqa: E402
import ticketsession  # noqa: E402

NOW = datetime(2026, 10, 19, 13, 50, tzinfo=timezone.utc)
STARTED = int(datetime(2026, 10, 19, 12, 0, tzinfo=timezone.utc).timestamp() * 1000)
AT = "2026-10-19T13:45:00Z"


def run_entry(tool_id, at, command, description=None):
    return {"type": "assistant", "timestamp": at, "message": {"content": [{
        "type": "tool_use", "id": tool_id, "name": "Bash",
        "input": dict({"command": command, "run_in_background": True},
                      **({"description": description} if description else {}))}]}}


def ended(tool_id, status="completed"):
    return {"type": "queue-operation", "operation": "enqueue", "content": (
        f"<task-notification>\n<task-id>b1</task-id>\n<tool-use-id>{tool_id}</tool-use-id>\n"
        f"<status>{status}</status>\n</task-notification>")}


def user_entry(at, content="go on"):
    return {"type": "user", "timestamp": at, "message": {"content": content}}


def started(tool_id, task):
    return {"type": "user", "timestamp": "2026-10-19T13:40:01.000Z", "message": {"content": [{
        "type": "tool_result", "tool_use_id": tool_id,
        "content": f"Command running in background with ID: {task}. Output is being written to: /tmp/{task}.output"}]}}


def stop(task):
    return {"type": "assistant", "timestamp": "2026-10-19T13:41:00.000Z", "message": {"content": [{
        "type": "tool_use", "id": "t9", "name": "TaskStop", "input": {"task_id": task}}]}}


def row(busy=False, waiting="", pr_watch=True):
    return {"pid": 1, "session": "s1", "name": "ABC-1 · Implementing", "busy": busy, "waiting": waiting,
            "pr_watch": pr_watch, "started": STARTED, "updated": STARTED, "since": AT}


class Live(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.log = os.path.join(self.tmp, "s1.jsonl")

    def write(self, *entries):
        with open(self.log, "w") as out:
            out.write("".join(json.dumps(entry, separators=(",", ":")) + "\n" for entry in entries))
        sessionlive.LOGS.clear()

    def runs(self):
        return sessionlive.runs(self.log, STARTED)

    def test_a_working_session_with_two_runs_says_them(self):
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test -pl a", "My #107 tests"),
                   run_entry("t2", "2026-10-19T13:46:00.100Z", "mvn test -pl b"))
        found = sessionlive.words(row(busy=True), "ABC-1 · Fixing #107", None, self.runs(), NOW)
        self.assertEqual(found["text"], "Fixing #107 · working · 2 runs going")
        self.assertIn("My #107 tests · 10 min: mvn test -pl a", found["title"])
        self.assertIn("mvn test -pl b · 4 min: mvn test -pl b", found["title"])

    def test_an_idle_session_with_a_line_says_its_wait(self):
        kept = {"doing": "My #107 test run", "waits": "Fixing #108's test run", "on": "Fixing #108", "at": AT}
        found = sessionlive.words(row(), "ABC-1 · Implementing", kept, [], NOW)
        self.assertEqual(found["text"], f"Implementing · idle · waits for Fixing #108's test run · since "
                                        f"{clock.when(AT, NOW)}")
        self.assertIn("Fixing #108", found["title"])

    def test_the_line_comes_apart_for_the_card(self):
        """A fix session whose line names the user as `on` (a push waits for a word from outside) still has its doing
        and its wait, each on its own, for the card's two lines."""
        kept = {"doing": "push of 399ed57 refused again", "waits": "the guard cleared", "on": "team-repo", "at": AT}
        found = sessionlive.words(row(), "ABC-1 \u00b7 Fixing #109", kept, [], NOW)
        self.assertEqual({key: found[key] for key in ("name", "doing", "waits", "on")},
                         {"name": "Fixing #109", "doing": "push of 399ed57 refused again", "waits": "the guard cleared",
                          "on": "team-repo"})
        bare = sessionlive.words(row(), "ABC-1 \u00b7 Fixing #109", None, [], NOW)
        self.assertEqual((bare["doing"], bare["waits"]), ("", ""))

    def test_no_line_says_only_what_code_reads(self):
        found = sessionlive.words(row(), "ABC-1 · Fixing #107", None, [], NOW)
        self.assertEqual(found["text"], "Fixing #107 · idle")
        self.assertTrue(found["title"].startswith("It set no line"))

    def test_a_line_without_a_wait_says_what_it_does(self):
        kept = {"doing": "reading the ticket", "waits": "", "on": "", "at": AT}
        found = sessionlive.words(row(busy=True), "Fixing #107", kept, [], NOW)
        self.assertEqual(found["text"], f"Fixing #107 · working · reading the ticket · since {clock.when(AT, NOW)}")

    def test_a_prompt_in_its_window_is_a_wait_for_you(self):
        found = sessionlive.words(row(busy=True, waiting="permission prompt"), "Fixing #107", None, [], NOW)
        self.assertEqual(found["text"], "Fixing #107 · waits for your answer in its window")

    def test_a_run_with_its_notification_is_over(self):
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"), ended("t1"))
        self.assertEqual(self.runs(), [])

    def test_a_run_still_running_after_a_notification_stays(self):
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"), ended("t1", "running"))
        self.assertEqual([one["command"] for one in self.runs()], ["mvn test"])

    def test_a_run_stopped_with_taskstop_is_over(self):
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"), started("t1", "bg7"), stop("bg7"))
        self.assertEqual(self.runs(), [])
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"), started("t1", "bg7"), stop("bg8"))
        self.assertEqual(len(self.runs()), 1, "another run's stop leaves it")

    def test_a_run_before_the_process_start_is_over(self):
        self.write(run_entry("t1", "2026-10-19T11:00:00.100Z", "mvn test"))
        self.assertEqual(self.runs(), [])

    def test_a_log_that_cannot_be_read_has_no_runs(self):
        self.assertEqual(sessionlive.runs(os.path.join(self.tmp, "none.jsonl"), STARTED), [])
        self.assertEqual(sessionlive.runs(None, STARTED), [])

    def test_a_run_is_read_again_only_when_the_log_changed(self):
        self.write(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"))
        self.assertEqual(len(self.runs()), 1)
        with open(self.log, "a") as out:
            out.write(json.dumps(ended("t1"), separators=(",", ":")) + "\n")
        self.assertEqual(self.runs(), [])

    def test_the_role_is_the_part_after_the_ticket(self):
        self.assertEqual(sessionlive.role("ABC-1 · Fixing #107"), "Fixing #107")
        self.assertEqual(sessionlive.role("Review"), "Review")
        self.assertEqual(sessionlive.role(""), "Session")

    def test_the_newest_line_of_the_session_is_its_own(self):
        nowlines.keep(self.tmp, "A-1", {"doing": "old", "at": "2026-10-19T13:00:00Z", "session": "s1"})
        nowlines.keep(self.tmp, "A-2", {"doing": "new", "at": AT, "session": "s1"})
        nowlines.keep(self.tmp, "A-3", {"doing": "other", "at": AT, "session": "s2"})
        self.assertEqual(sessionlive.kept_line(self.tmp, "s1")["doing"], "new")
        self.assertIsNone(sessionlive.kept_line(self.tmp, "s9"))

    def test_a_line_set_before_the_latest_message_in_is_over(self):
        nowlines.keep(self.tmp, "A-1", {"doing": "d", "waits": "w", "at": AT, "session": "s1"})
        began = datetime(2026, 10, 19, 13, 46, tzinfo=timezone.utc)
        self.assertIsNone(sessionlive.kept_line(self.tmp, "s1", began))
        self.assertIsNotNone(sessionlive.kept_line(self.tmp, "s1", datetime(2026, 10, 19, 13, 40, tzinfo=timezone.utc)))
        self.write(user_entry("2026-10-19T13:46:00.000Z"))
        self.assertEqual(sessionlive.read(self.log)[1], began)

    def test_your_own_session_gets_no_line(self):
        self.assertIsNone(sessionlive.of(self.tmp, "s1", "mine", [row(pr_watch=False)], NOW))
        self.assertIsNone(sessionlive.of(self.tmp, "s1", "mine", [], NOW))

    def test_a_card_has_the_fix_session_then_its_review(self):
        rows = [row(), dict(row(busy=True), session="s2", pid=2)]
        own = {"session": "s1", "name": "ABC-1 \u00b7 Fixing #107"}
        config, review = {"state_dir": self.tmp}, {"session": "s2", "phase": "reviewing"}
        with mock.patch.object(ticketsession, "current", return_value=own):
            got = sessionlive.card(config, "api", 107, review, lambda: rows, NOW)
            alone = sessionlive.card(config, "api", 107, None, lambda: rows, NOW)
            short = sessionlive.card(config, "api", 107, dict(review, conflict=True), lambda: rows, NOW)
            closed = sessionlive.card(config, "api", 107, dict(review, phase="open"), lambda: rows, NOW)
        self.assertEqual([one["text"] for one in got], ["Fixing #107 \u00b7 idle", "Review \u00b7 working"])
        self.assertEqual([[one["text"] for one in lines] for lines in (alone, short, closed)],
                         [["Fixing #107 \u00b7 idle"]] * 3, "a short pass or a closed review is no review")

    def test_a_card_with_no_session_does_not_read_the_list(self):
        with mock.patch.object(ticketsession, "current", return_value=None):
            self.assertEqual(sessionlive.card({"state_dir": self.tmp}, "api", 1, None, self.fail, NOW), [])

    def test_a_busy_review_is_not_asking(self):
        running = {"session": "s1", "asking": "2026-10-19T13:00:00Z"}
        self.assertIsNone(sessionlive.unasked(running, [row(busy=True)])["asking"])
        self.assertEqual(sessionlive.unasked(running, [row()])["asking"], "2026-10-19T13:00:00Z")
        held = row(busy=True, waiting="permission prompt")
        self.assertEqual(sessionlive.unasked(running, [held])["asking"], "2026-10-19T13:00:00Z", "a prompt is asking")


if __name__ == "__main__":
    unittest.main()
