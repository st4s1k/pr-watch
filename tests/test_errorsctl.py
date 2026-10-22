"""pr-watch-ctl.sh report (bin/errors/ctl.py; its command line bin/errorsctl.py): any session, a terminal or a script
reports a PR Watch problem it noticed with one command, and nothing in PR Watch names who calls it. One warning record
in errors.log, "reported by" the caller its environment names (a session pr-watch started: its tmux session; a Claude
Code session: its name in Claude Code's list; else "a terminal"), never a notification by itself; --pr links the PR.
The review sessions may run it (their allowed lists, only that one of pr-watch-ctl.sh's commands), the private
review's prompt and the skills say so. The maintainer (2026-10-07): sessions bring the content, PR Watch owns how it
travels. A sandbox HOME; nothing reaches launchctl or gh."""
import atexit
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
sys.path.insert(0, TESTS)
HOME = tempfile.mkdtemp(prefix="pr-watch-errorsctl-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
NOTIFIED = os.path.join(HOME, "notifications.log")
os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED
CALLER_VARIABLES = ("PR_WATCH_BACKGROUND", "CLAUDE_CODE_SESSION_ID")   # the test's own session must not name the caller
for variable in CALLER_VARIABLES:
    os.environ.pop(variable, None)
import background  # noqa: E402
import errorsctl  # noqa: E402
from errors import api as errors_api  # noqa: E402
from health import api as health, sessionlist  # noqa: E402
import permrules  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
SESSION = "b1b2b3b4-0000-4000-8000-000000000074"


def write_session(folder, pid, session, name):
    """One file of Claude Code's session list, as bin/health/sessionlist.py read() takes it."""
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, f"{pid}.json"), "w") as out:
        json.dump({"pid": pid, "sessionId": session, "name": name, "cwd": "/w/api", "status": "busy"}, out)


class Report(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        config = os.path.join(self.state, "config.json")        # the state folder is the config's own (core/home.py)
        patch = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": config})
        patch.start()
        self.addCleanup(patch.stop)
        with open(config, "w") as out:
            json.dump({"me": "octo", "repos": [{"repo": "acme/api"}]}, out)
        self.sessions = os.path.join(HOME, ".claude", "sessions")
        self.addCleanup(shutil.rmtree, self.sessions, True)

    def ctl(self, *words, **environment):
        return subprocess.run([CTL, *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false", **environment))

    def records(self):
        return prwatch.read_errors(self.state)

    def test_one_warning_record_with_its_text_and_the_caller_it_prints_the_id_of(self):
        done = self.ctl("report", "start-pass printed no ticket line", "--detail", "exit 0, 3 lines")
        [record] = self.records()
        self.assertEqual((done.returncode, done.stdout), (0, record["id"] + "\n"))
        self.assertEqual({key: record[key] for key in ("severity", "source", "message", "detail", "link", "count")},
                         {"severity": "warning", "source": "reported by a terminal",
                          "message": "start-pass printed no ticket line", "detail": "exit 0, 3 lines", "link": None,
                          "count": 1})
        self.assertFalse(os.path.exists(NOTIFIED), "never a notification by itself")
        self.assertEqual(errors_api.error_text(record).splitlines()[0],
                         "[warning] reported by a terminal: start-pass printed no ticket line", "the Errors panel's")

    def test_the_same_text_twice_is_one_record_counted_twice(self):
        first = self.ctl("report", "the push carried a code change for a plain rebase").stdout
        again = self.ctl("report", "the push carried a code change for a plain rebase").stdout
        self.assertEqual(first, again)
        [record] = self.records()
        self.assertEqual(record["count"], 2)

    def test_pr_names_and_links_the_pr(self):
        self.ctl("report", "the review asked in its own window", "--pr", "api", "74")
        [record] = self.records()
        self.assertEqual((record["message"], record["link"]),
                         ("api PR 74: the review asked in its own window", "https://github.com/acme/api/pull/74"))
        self.ctl("report", "the review asked in its own window", "--pr", "acme/api", "81")
        [record] = self.records()
        self.assertEqual((record["count"], record["link"]), (2, "https://github.com/acme/api/pull/81"),
                         "one error on two PRs of a repo: one record, the newest PR linked")

    def test_the_caller_is_the_session_its_environment_names(self):
        write_session(self.sessions, 4242, SESSION, "api-fix-74")
        self.ctl("report", "one", CLAUDE_CODE_SESSION_ID=SESSION)
        self.ctl("report", "two", PR_WATCH_BACKGROUND="pr-watch-api-74")
        self.ctl("report", "three", CLAUDE_CODE_SESSION_ID="a-session-with-no-file")
        self.assertEqual({record["message"]: record["source"] for record in self.records()},
                         {"one": "reported by api-fix-74", "two": "reported by pr-watch-api-74",
                          "three": "reported by a terminal"})

    def test_an_unknown_repo_says_the_known_ones_and_writes_nothing(self):
        done = self.ctl("report", "x", "--pr", "web", "7")
        self.assertEqual(done.returncode, 1)
        self.assertIn("unknown repo web; known: api", done.stderr)
        self.assertEqual(self.records(), [])

    def test_other_words_get_its_usage_and_write_nothing(self):
        for words in (["report"], ["report", "  "], ["report", "a", "b"], ["report", "a", "--pr", "api"],
                      ["report", "a", "--pr", "api", "seven"], ["report", "a", "--detail"], ["report", "a", "--bogus"],
                      ["report", "a", "--pr", "api", "1", "--pr", "api", "2"]):
            done = self.ctl(*words)
            self.assertEqual((done.returncode, done.stdout), (2, ""), words)
            self.assertIn('usage: pr-watch-ctl.sh report "<what went wrong>"', done.stderr, words)
        self.assertEqual(self.records(), [])

    def test_the_ctl_lists_it_with_its_other_commands(self):
        self.assertIn('report "<what went wrong>" [--pr <repo> <pr>]', self.ctl("help").stdout)


class Caller(unittest.TestCase):

    def setUp(self):
        self.folder = tempfile.mkdtemp(dir=HOME)
        self.addCleanup(shutil.rmtree, self.folder, True)
        kept, sessionlist.FOLDER = sessionlist.FOLDER, self.folder
        self.addCleanup(setattr, sessionlist, "FOLDER", kept)

    def test_pr_watch_s_session_first_then_the_claude_session_s_name_else_a_terminal(self):
        write_session(self.folder, 4242, SESSION, "api-fix-74")
        self.assertEqual(errors_api.caller(errorsctl, {"PR_WATCH_BACKGROUND": "pr-watch-api-74",
                                                      "CLAUDE_CODE_SESSION_ID": SESSION}), "pr-watch-api-74")
        self.assertEqual(errors_api.caller(errorsctl, {"CLAUDE_CODE_SESSION_ID": SESSION}), "api-fix-74")
        self.assertEqual(errors_api.caller(errorsctl, {"CLAUDE_CODE_SESSION_ID": "other"}), "a terminal")
        self.assertEqual(errors_api.caller(errorsctl, {}), "a terminal")

    def test_a_session_file_without_a_name_and_no_list_name_nobody(self):
        write_session(self.folder, 4242, SESSION, "")
        self.assertEqual(health.named(SESSION), "")
        self.assertEqual(health.named(None), "")
        self.assertEqual(health.named(SESSION, os.path.join(self.folder, "gone")), "")


class Sessions(unittest.TestCase):
    """The review sessions run in don't-ask mode: report is on their lists as the prompt and the skill spell it, and
    no other command of pr-watch-ctl.sh is (DECISIONS "A background session's allowed list stays tight")."""
    REPORT = f'{shlex.quote(os.path.join(APP, "pr-watch-ctl.sh"))} report "start-pass failed" --pr api 74'

    def lists(self):
        return {"private": selftools.allowed_tools({"state_dir": "/s"}, "api", background.spelled, APP, 74),
                "full": reviewtools.allowed_tools({"tickets_dir": "/t"}, "/own", APP, background.spelled)}

    @staticmethod
    def runs(command, rules):
        return permrules.matches(command, rules)

    def test_both_review_kinds_may_report_and_run_no_other_ctl_command(self):
        ctl = shlex.quote(os.path.join(APP, "pr-watch-ctl.sh"))
        for kind, rules in self.lists().items():
            with self.subTest(kind=kind):
                self.assertTrue(self.runs(self.REPORT, rules))
                self.assertTrue(self.runs(f'"{APP}/pr-watch-ctl.sh" report "x"', rules), "double quotes too")
                for other in ("shutdown", "errors-ack --all", "auto-fix-on", "post-replies api 74"):
                    self.assertFalse(self.runs(f"{ctl} {other}", rules), other)

    def test_a_report_needs_no_why_in_its_description(self):
        call = {"tool_name": "Bash", "tool_input": {"command": self.REPORT, "description": "Report a problem"}}
        self.assertEqual(reviews.why_refusal(call), "")

    def test_each_review_s_prompt_says_report_as_its_list_spells_it(self):
        ctl = shlex.quote(os.path.join(APP, "pr-watch-ctl.sh"))
        private = " ".join(selfreview.prompt({"state_dir": "/s"}, API, 74, SESSION, "pr-watch-api-74", 30, 30,
                                             APP).split())
        self.assertIn(f'with no question to anyone: {ctl} report "<what went wrong>" --pr api 74', private)
        config = {"tickets_dir": "/t", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        full = " ".join(background.prompt_of(config, API, 74, SESSION, "/own", APP).split())
        self.assertIn(f"Report a PR Watch problem you notice with {ctl} report.", full)
        lists = self.lists()
        for kind in lists:
            self.assertTrue(self.runs(f'{ctl} report "start-pass failed"', lists[kind]), kind)

    def test_the_skills_say_a_pr_watch_problem_is_reported_with_no_question(self):
        for skill, words in (("pr-review", '`<pr-watch-ctl.sh> report "<what went wrong>" --pr <repo> <number>'),
                             ("jira-ticket", '`<pr-watch-ctl.sh> report "<what went wrong>"`')):
            with open(os.path.join(REPO, "skills", skill, "SKILL.md")) as source:
                said = " ".join(source.read().split())
            with self.subTest(skill=skill):
                self.assertIn(words, said)
                self.assertIn("with no question to anyone", said)
                self.assertIn("the path its prompt gives, as it spells it: no other is on its list", said)


if __name__ == "__main__":
    unittest.main()
