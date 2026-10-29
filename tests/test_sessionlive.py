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
from devsession import nowlines  # noqa: E402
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


def fg_entry(tool_id, at, tool, given):
    return {"type": "assistant", "timestamp": at, "message": {"content": [{
        "type": "tool_use", "id": tool_id, "name": tool, "input": given}]}}


def answered(tool_id):
    return {"type": "user", "timestamp": "2026-10-19T13:47:00.000Z", "message": {"content": [{
        "type": "tool_result", "tool_use_id": tool_id, "content": "ok"}]}}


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


def row(busy=False, waiting="", pr_watch=True, by_pr_watch=None):
    return {"pid": 1, "session": "s1", "name": "ABC-1 · Implementing", "busy": busy, "waiting": waiting,
            "pr_watch": pr_watch, "by_pr_watch": pr_watch if by_pr_watch is None else by_pr_watch, "started": STARTED, "updated": STARTED, "since": AT}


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

    def doing(self, *entries, busy=True):
        """words() of a session whose log holds `entries`."""
        self.write(*entries)
        call = sessionlive.call(self.log, STARTED)
        return sessionlive.words(row(busy=busy), "ABC-1 \u00b7 Fixing #107", None, self.runs(), NOW, call)

    def test_an_open_buildwait_call_says_it_waits_for_a_build_slot(self):
        found = self.doing(fg_entry("c1", "2026-10-19T13:46:00.100Z", "Bash", {"command": "bin/buildwait.py --wait"}))
        self.assertEqual((found["now"], found["nowSince"]), ("waits for a build slot", "2026-10-19T13:46:00.100Z"))
        self.assertTrue(found["busy"])

    def test_a_test_command_says_running_tests(self):
        for command in ("mvn test", "npm test", "cd a && ./mvnw verify", "tests/run.sh test_x | tail -5"):
            found = self.doing(fg_entry("c1", AT, "Bash", {"command": command}))
            self.assertEqual(found["now"], "running tests", command)

    def test_git_push_says_pushing_and_git_rebase_rebasing(self):
        self.assertEqual(self.doing(fg_entry("c1", AT, "Bash", {"command": "git push --force-with-lease"}))["now"], "pushing")
        self.assertEqual(self.doing(fg_entry("c1", AT, "Bash", {"command": "git -C ../w rebase origin/main"}))["now"],
                         "rebasing")

    def test_an_edit_names_its_file_and_a_read_says_reading_the_code(self):
        edit = fg_entry("c1", AT, "Edit", {"file_path": "a/b/PaymentAdapter.java", "old_string": "x"})
        self.assertEqual(self.doing(edit)["now"], "editing PaymentAdapter.java")
        self.assertEqual(self.doing(fg_entry("c1", AT, "Grep", {"pattern": "x"}))["now"], "reading the code")
        self.assertEqual(self.doing(fg_entry("c1", AT, "Bash", {"command": "ls"}))["now"], "", "no row matches")

    def test_a_call_answered_by_its_result_is_over_and_a_busy_session_thinks(self):
        found = self.doing(fg_entry("c1", AT, "Edit", {"file_path": "a.txt"}), answered("c1"))
        self.assertIsNone(sessionlive.read_log(self.log)[2])
        self.assertEqual((found["now"], found["nowSince"]), ("thinking", AT))
        self.assertEqual(self.doing(fg_entry("c1", AT, "Edit", {"file_path": "a.txt"}), answered("c1"), busy=False)["now"], "")

    def test_an_idle_session_says_nothing_and_is_not_busy(self):
        found = self.doing(fg_entry("c1", AT, "Edit", {"file_path": "a.txt"}), busy=False)
        self.assertEqual((found["now"], found["busy"]), ("", False))

    def test_the_newest_of_the_call_and_the_runs_speaks(self):
        found = self.doing(run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"),
                           fg_entry("c1", "2026-10-19T13:46:00.100Z", "Read", {"file_path": "a.txt"}), busy=False)
        self.assertEqual((found["now"], found["busy"]), ("reading the code", True), "a run going is busy")
        older = self.doing(fg_entry("c1", "2026-10-19T13:30:00.100Z", "Read", {"file_path": "a.txt"}),
                           run_entry("t1", "2026-10-19T13:40:00.100Z", "mvn test"))
        self.assertEqual((older["now"], older["nowSince"]), ("running tests", "2026-10-19T13:40:00.100Z"))

    def test_only_a_command_at_the_start_of_a_part_says_pushing(self):
        said = lambda command: self.doing(fg_entry("c1", AT, "Bash", {"command": command}))["now"]  # noqa: E731
        self.assertEqual(said('grep -rn "git push" docs'), "")
        self.assertEqual(said('echo "later: git push"'), "")
        self.assertEqual(said("git -c a=b push"), "pushing")
        self.assertEqual(said("cd a\ngit push"), "pushing")
        self.assertEqual(said("JAVA_HOME=/x mvn test"), "running tests")

    def test_a_background_agent_says_it_is_waited_for_by_its_description_not_its_prompt(self):
        agent = run_entry("t1", "2026-10-19T13:40:00.100Z", "Fix the test, then git push the branch", "reading the Jira setup")
        agent["message"]["content"][0]["name"] = "Agent"
        found = self.doing(agent)
        self.assertEqual((found["now"], found["nowSince"]), ("waiting for a helper: reading the Jira setup", "2026-10-19T13:40:00.100Z"))

    def test_a_busy_session_with_no_call_and_no_run_is_thinking_since_its_status_changed(self):
        found = self.doing(user_entry(AT))
        self.assertEqual((found["now"], found["nowSince"], found["busy"]), ("thinking", AT, True))
        self.assertEqual(self.doing(user_entry(AT), busy=False)["now"], "", "idle: no words")

    def test_a_busy_session_with_only_a_run_that_has_no_words_says_nothing(self):
        found = self.doing(run_entry("t1", "2026-10-19T13:40:00.100Z", "sleep 600"))
        self.assertEqual((found["now"], found["busy"]), ("", True))

    def test_an_open_call_without_words_does_not_hide_an_older_one_with_words(self):
        message = fg_entry("c1", AT, "Bash", {"command": "mvn test"})
        message["message"]["content"].append({"type": "tool_use", "id": "c2", "name": "Agent", "input": {"prompt": "x"}})
        self.assertEqual(self.doing(message)["now"], "running tests")

    def test_a_call_before_the_process_start_is_over(self):
        self.write(fg_entry("c1", "2026-10-19T11:00:00.100Z", "Read", {"file_path": "a.txt"}))
        self.assertIsNone(sessionlive.call(self.log, STARTED))
        self.assertIsNone(sessionlive.call(None, STARTED))

    def test_the_role_is_the_part_after_the_ticket(self):
        self.assertEqual(sessionlive.role("ABC-1 · Fixing #107"), "Fixing #107")
        self.assertEqual(sessionlive.role("fix-ABC-1-api-107"), "Fixing #107", "the name table's names")
        self.assertEqual(sessionlive.role("fix-ABC-1-api-107-2"), "Fixing #107")
        self.assertEqual(sessionlive.role("review-api-12-2"), "Reviewing #12", "a reopened review window")
        self.assertEqual(sessionlive.role("plan-ABC-1-api"), "Planning")
        self.assertEqual(sessionlive.role("build-ABC-1-api-2"), "Implementing")
        self.assertEqual(sessionlive.role("Review"), "Review")
        self.assertEqual(sessionlive.role(""), "Session")

    def test_a_story_session_says_its_step_not_the_name_it_started_with(self):
        self.assertEqual(sessionlive.role("plan-ABC-1-api", "Building"), "Building")
        self.assertEqual(sessionlive.role("plan-ABC-1-api", "Planning"), "Planning")
        self.assertEqual(sessionlive.role("plan-ABC-1-api", "Planning"), "Planning")
        self.assertEqual(sessionlive.role("build-ABC-1-api", "Planning"), "Planning")
        self.assertEqual(sessionlive.role("fix-ABC-1-api-107", "Building"), "Fixing #107", "only a story's own session")

    def test_the_stage_follows_the_step_as_the_line_above_does(self):
        from tickets import own
        for step, word in ((None, "Planning"), ("read", "Planning"), ("plan", "Planning"), ("planned", "Building"),
                           ("build", "Building"), ("test", "Building"), ("pr", "Building")):
            self.assertEqual(own.stage(step), word, step)
            self.assertTrue(own.running({"key": "A-1"}, {"step": step}, None)["title"].startswith(word + " ·"), step)

    def test_the_line_of_a_building_story_says_building_working(self):
        live = sessionlive.of(self.tmp, "s1", "plan-ABC-1-api", [row(busy=True)], NOW, "Building")
        self.assertTrue(live["text"].startswith("Building · working"), live["text"])
        live = sessionlive.of(self.tmp, "s1", "plan-ABC-1-api", [row(busy=True)], NOW, "Planning")
        self.assertTrue(live["text"].startswith("Planning · working"), live["text"])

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

    def test_a_pr_watch_plus_session_gets_a_line_but_one_of_your_own_does_not(self):
        started = row(pr_watch=False, by_pr_watch=True)       # "pr-watch+dev-orders-162": not the old "pr-watch-"
        self.assertIsNotNone(sessionlive.of(self.tmp, "s1", "dev", [started], NOW))
        self.assertIsNone(sessionlive.of(self.tmp, "s1", "mine", [row(pr_watch=False, by_pr_watch=False)], NOW))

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
        self.assertEqual(got[0]["who"], "ABC-1 \u00b7 Fixing #107", "the full name heads the session's group")
        self.assertEqual([[one["text"] for one in lines] for lines in (alone, short, closed)],
                         [["Fixing #107 \u00b7 idle"]] * 3, "a short pass or a closed review is no review")

    def test_an_ended_fix_session_has_no_line(self):
        """Its session is gone from Claude Code's list: no line, so the page says No session."""
        own = {"session": "s1", "name": "ABC-1 \u00b7 Fixing #107"}
        with mock.patch.object(ticketsession, "current", return_value=own):
            got = sessionlive.card({"state_dir": self.tmp}, "api", 107, None,
                                   lambda: [dict(row(), session="s2", pid=2)], NOW)
        self.assertEqual(got, [])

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
