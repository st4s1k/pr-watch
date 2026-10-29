"""Errors, part 3: every outside call fails in a way the next step can live with. A program that is not there or
hangs (launchctl, osascript, a repo's read), GitHub's answers (401, 403, the rate limit, 404, 422, 500, half an
answer), a state file that does not parse or cannot be read, a folder that cannot be written, a notification no
sender can show; and the support bundle a bug report needs. Every folder these tests make lives in UNIT_HOME,
deleted when the test process ends; the GitHub calls go to the fake gh of a sandbox."""
import atexit
import json
import os
import shutil
import stat
import sys
import tempfile
import unittest
import zipfile
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
sys.path.insert(0, TESTS)
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-faults-")
atexit.register(shutil.rmtree, UNIT_HOME, True)
os.environ["HOME"] = UNIT_HOME                         # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
NOTIFIED = os.path.join(UNIT_HOME, "notifications.log")
os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED
import prwatch  # noqa: E402
from core import github  # noqa: E402
from errors import model  # noqa: E402
from sandbox import Sandbox  # noqa: E402

CYCLE = ["/usr/bin/python3", os.path.join(BIN, "pr-watchd.py")]
RATE = "gh: API rate limit exceeded for user ID 1. (HTTP 403)"


def folder():
    made = tempfile.mkdtemp(dir=UNIT_HOME)
    return made


def records(state):
    return prwatch.read_errors(state)


class OutsidePrograms(unittest.TestCase):
    def test_a_missing_program_and_one_that_hangs_answer_instead_of_raising(self):
        missing = prwatch.outside([os.path.join(UNIT_HOME, "no-such-tool"), "x"])
        self.assertEqual(missing.returncode, 127)
        self.assertIn("no-such-tool", missing.stderr)
        hung = prwatch.outside(["/bin/sleep", "5"], timeout=0.2)
        self.assertEqual((hung.returncode, hung.stderr), (124, "sleep: no answer in 0 s"))
        raw = prwatch.outside(["/bin/sleep", "5"], timeout=0.2, text=False)
        self.assertIsInstance(raw.stderr, bytes)
        self.assertEqual(prwatch.outside(["/bin/echo", "fine"]).stdout, "fine\n")

    def test_launchctl_missing_reads_as_not_loaded(self):
        with mock.patch.object(prwatch, "LAUNCHCTL", os.path.join(UNIT_HOME, "no-launchctl")):
            self.assertEqual(prwatch.launchctl("print", "gui/1/x").returncode, 127)
            self.assertFalse(prwatch.agent_loaded("local.pr-watch"))


OUTSIDE = prwatch.outside


class Notifications(unittest.TestCase):
    def setUp(self):
        self.state = folder()
        self.bin = folder()
        env = mock.patch.dict(os.environ, {"PATH": self.bin, "PR_WATCH_NO_SYSTEM_NOTIFIER": "1"})
        env.start()
        self.addCleanup(env.stop)
        os.environ.pop("PR_WATCH_NOTIFIER_LOG")

    def tool(self, name, script):
        path = os.path.join(self.bin, name)
        with open(path, "w") as out:
            out.write("#!/bin/sh\n" + script + "\n")
        os.chmod(path, 0o755)

    def test_with_the_system_notifier_off_and_no_log_nothing_is_shown(self):
        calls = os.path.join(self.state, "osascript.calls")
        self.tool("osascript", f"echo called >> '{calls}'")
        self.assertEqual(prwatch.notify({"state_dir": self.state}, "api #199 needs your call"), "off")
        self.assertFalse(os.path.exists(calls), "osascript was not run")
        self.assertEqual(records(self.state), [], "off is no failure")

    def test_with_the_system_notifier_off_a_terminal_notifier_on_path_still_shows_it(self):
        calls = os.path.join(self.state, "osascript.calls")
        self.tool("terminal-notifier", "exit 0")
        self.tool("osascript", f"echo called >> '{calls}'")
        self.assertEqual(prwatch.notify({"state_dir": self.state}, "x"), "terminal-notifier")
        self.assertFalse(os.path.exists(calls), "osascript was not run")

    def test_a_notification_no_sender_shows_is_one_warning_and_never_a_notification(self):
        # the real senders are off here by patch, not by PR_WATCH_NO_SYSTEM_NOTIFIER, which now turns osascript off too
        for sender in ("notifier", "app_notifier"):
            patched = mock.patch.object(prwatch, sender, lambda: None)
            patched.start()
            self.addCleanup(patched.stop)
        os.environ["PR_WATCH_NO_SYSTEM_NOTIFIER"] = ""
        config = {"state_dir": self.state}
        announced = []
        patched = mock.patch.object(model, "announce", lambda host, record, *a: announced.append(record))
        patched.start()
        self.addCleanup(patched.stop)
        self.assertEqual(prwatch.notify(config, "web #77: new PR"), "none")
        self.tool("osascript", "echo 'not allowed to send' >&2; exit 1")
        self.assertEqual(prwatch.notify(config, "web #78: new PR"), "none")
        [record] = records(self.state)
        self.assertEqual((record["source"], record["severity"], record["count"]), ("notifications", "warning", 2))
        self.assertIn("web #78: new PR", record["detail"])
        self.assertIn("osascript: not allowed to send", record["detail"])
        self.assertEqual((announced, record["notice"]), ([], None), "a warning is never announced: no loop")
        self.tool("osascript", "/bin/sleep 5")
        with mock.patch.object(prwatch, "outside", lambda command, timeout=60, **o: OUTSIDE(command, 0.2, **o)):
            self.assertEqual(prwatch.notify(config, "web #78: new PR"), "none", "a stuck sender is given up on")
        self.assertIn("osascript: no answer in 0 s", records(self.state)[0]["detail"])
        self.tool("osascript", "exit 0")
        self.assertEqual(prwatch.notify(config, "web #79: new PR"), "osascript")
        self.tool("terminal-notifier", "exit 1")
        self.assertEqual(prwatch.notify(config, "web #80: new PR"), "osascript", "the next sender shows it")


class GitHubAnswers(unittest.TestCase):
    def setUp(self):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        patched = mock.patch.dict(os.environ, {name: self.box.env[name] for name in ("HOME", "PATH")})
        patched.start()
        self.addCleanup(patched.stop)
        os.environ.pop("PR_WATCH_BACKOFF", None)
        self.slept = []
        for patch in (mock.patch.dict(prwatch.UNREACHED, clear=True),
                      mock.patch.object(github, "sleep", self.slept.append)):
            patch.start()
            self.addCleanup(patch.stop)
        self.state = folder()

    def flaky(self, match, times, error=None, stdout=None):
        self.box.flaky({"match": match, "times": times, **({"stdout": stdout} if stdout is not None else {"error": error})})

    def tries(self, words):
        with open(os.path.join(self.box.home, ".fake-gh", "calls.log")) as log:
            return sum(1 for line in log if words in " ".join(json.loads(line)["args"]) and "flaky" not in line)

    def test_each_answer_says_what_it_is_and_what_to_do(self):
        answers = {
            "gh: Bad credentials (HTTP 401)": ("auth", "critical"),
            RATE: ("rate", "warning"),
            "gh: You have exceeded a secondary rate limit (HTTP 403)": ("rate", "warning"),
            "gh: Too Many Requests (HTTP 429)": ("rate", "warning"),
            "gh: Resource not accessible by integration (HTTP 403)": ("forbidden", "error"),
            "gh: Not Found (HTTP 404)": ("repo", "error"),
            "gh: Validation Failed (HTTP 422)": ("refused", "error"),
            "gh: Server Error (HTTP 500)": ("error", "error"),
            "gh: Bad Gateway (HTTP 502)": ("down", "warning"),
            "dial tcp: lookup api.github.com: no such host": ("offline", "info"),   # the network pause's record
            "something else": ("error", "error"),
        }
        for text, (kind, severity) in answers.items():
            self.assertEqual(prwatch.failure_kind(text), kind, text)
            found, hint, _ = prwatch.failure_advice(text)
            self.assertEqual(found, severity, text)
            self.assertTrue(hint, text)
        self.assertIn("resets", prwatch.failure_advice(RATE)[1])
        for repo in ("saml-gw", "authentication-svc", "rate-limit-api"):   # a repo's name is no answer
            self.assertEqual(prwatch.failure_kind(f"gh api repos/acme/{repo}/pulls: timed out after 120 s"), "offline")

    def test_only_what_passes_is_tried_again(self):
        """A rate limit, a 401/403/404/500 are answers: once; a 422 on a write too. A 502 on a read passes: again;
        on a write it may have landed: once."""
        for error in (RATE, "gh: Bad credentials (HTTP 401)", "gh: Not Found (HTTP 404)",
                      "gh: Resource not accessible by integration (HTTP 403)", "gh: Server Error (HTTP 500)"):
            self.flaky("repos/acme/api", 1, error)
            with self.assertRaises(RuntimeError):
                prwatch.gh("github.com", "api", "repos/acme/api")
        self.assertEqual((self.tries("repos/acme/api"), self.slept), (5, []))
        self.flaky("pulls/77/reviews", 1, "gh: Validation Failed (HTTP 422)")
        with self.assertRaises(RuntimeError):
            prwatch.gh("github.com", "api", "-X", "POST", "repos/acme/api/pulls/77/reviews", "-f", "event=COMMENT")
        self.assertEqual((self.tries("pulls/77/reviews"), self.slept), (1, []))
        self.flaky("repos/acme/web", 1, "gh: Bad Gateway (HTTP 502)")
        self.assertEqual(prwatch.gh("github.com", "api", "repos/acme/web", "--jq", "{b: .default_branch}"), {"b": "main"})
        self.assertEqual(len(self.slept), 1)
        self.flaky("pulls/78/reviews", 1, "gh: Bad Gateway (HTTP 502)")
        with self.assertRaises(RuntimeError):
            prwatch.gh("github.com", "api", "-X", "POST", "repos/acme/api/pulls/78/reviews", "-f", "event=COMMENT")
        self.assertEqual(self.tries("pulls/78/reviews"), 1, "a write that may have landed is never sent twice")

    def test_in_a_check_a_rate_limit_stops_no_other_call(self):
        """GraphQL's rate limit and the REST API's are separate: one used up leaves the other calls to ask."""
        with mock.patch.object(github, "OUT_OF_REACH", {}):
            self.flaky("graphql", 1, RATE)
            with self.assertRaises(RuntimeError):
                prwatch.gh("github.com", "api", "graphql", "-f", "query={ viewer { login } }")
            self.assertEqual(prwatch.gh("github.com", "api", "repos/acme/web", "--jq", "{b: .default_branch}"),
                             {"b": "main"})
            self.assertEqual(github.OUT_OF_REACH, {})

    def test_a_rate_limit_is_one_record_per_host_until_it_answers_again(self):
        for place in ("api", "web"):
            self.assertTrue(prwatch.network_failure(f"gh api repos/acme/{place}: {RATE}", "github.com", place,
                                                    state_dir=self.state))
        [record] = records(self.state)
        self.assertEqual((record["severity"], record["message"]),
                         ("warning", "GitHub's rate limit used up on github.com (api, web)"))
        prwatch.network_recovered("github.com", state_dir=self.state)
        self.assertTrue(records(self.state)[0]["recoveredAt"])

    def test_half_an_answer_is_one_plain_error(self):
        self.flaky("repos/acme/api", 1, stdout="<html><body>Unicorn!")
        with self.assertRaises(RuntimeError) as failed:
            prwatch.gh("github.com", "api", "repos/acme/api")
        self.assertEqual(str(failed.exception), "gh api repos/acme/api: GitHub's answer is not JSON: <html><body>Unicorn!")
        self.assertEqual(self.slept, [])


class BrokenState(unittest.TestCase):
    def setUp(self):
        self.state = folder()
        self.path = os.path.join(self.state, "health.json")

    def write(self, text):
        with open(self.path, "w") as out:
            out.write(text)

    def test_a_file_that_does_not_parse_is_kept_aside_and_started_again(self):
        for broken in ('{"lastGoodAt": "2026-', "[1, 2]", "\xff\xfe"):
            self.write(broken)
            self.assertEqual(prwatch.read_health({"state_dir": self.state}), {})
            self.assertFalse(os.path.exists(self.path), "started again: written new at the next save")
            with open(self.path + ".broken") as kept:
                self.assertEqual(kept.read(), broken)
        [record] = records(self.state)
        self.assertEqual((record["source"], record["severity"], record["count"]), ("state", "warning", 3))
        self.assertEqual(record["message"], "health.json was broken and was started again")
        self.assertEqual(prwatch.read_health({"state_dir": self.state}), {}, "a missing file")
        self.assertEqual(records(self.state)[0]["count"], 3, "a missing file is no error")

    def test_a_file_that_cannot_be_read_is_an_error_and_stays_where_it_is(self):
        self.write('{"lastGoodAt": "x"}')
        os.chmod(self.path, 0)
        self.addCleanup(os.chmod, self.path, stat.S_IRUSR | stat.S_IWUSR)
        self.assertEqual(prwatch.read_health({"state_dir": self.state}), {})
        self.assertTrue(os.path.exists(self.path))
        [record] = records(self.state)
        self.assertEqual((record["source"], record["severity"]), ("state", "error"))
        self.assertIn("cannot be read", record["message"])

    def test_a_write_is_whole_or_nothing(self):
        prwatch.write_json(self.path, {"a": 1})
        mask = os.umask(0)
        os.umask(mask)
        self.assertEqual(stat.S_IMODE(os.stat(self.path).st_mode), 0o666 & ~mask)
        old = os.umask(0o077)                          # a caller that keeps a file to this user
        try:
            prwatch.write_json(self.path + "2", {})
        finally:
            os.umask(old)
        self.assertEqual(stat.S_IMODE(os.stat(self.path + "2").st_mode), 0o600)
        os.remove(self.path + "2")
        os.chmod(self.state, 0o555)                    # a read-only folder: the old file stays as it was
        self.addCleanup(os.chmod, self.state, 0o755)
        with self.assertRaises(PermissionError):
            prwatch.write_json(self.path, {"a": 2})
        os.chmod(self.state, 0o755)
        with mock.patch("json.dumps", return_value="x" * 10), mock.patch("os.replace", side_effect=OSError("full")):
            with self.assertRaises(OSError):
                prwatch.write_json(self.path, {"a": 3})
        self.assertEqual(json.load(open(self.path)), {"a": 1})
        self.assertEqual(sorted(os.listdir(self.state)), ["health.json"], "no temporary file is left")


class Watcher(unittest.TestCase):
    def test_broken_state_files_are_rebuilt_by_the_next_check(self):
        with Sandbox() as box:
            for name in (".reported.json", "health.json", "update.json"):
                with open(os.path.join(box.state, name), "w") as out:
                    out.write("{not json")
            result = box.run(CYCLE)
            self.assertEqual(result.returncode, 0, result.stderr)
            for name in (".reported.json", "health.json"):
                self.assertIsInstance(json.loads(box.state_file(name)), dict, name)
            for name in (".reported.json", "health.json"):
                self.assertEqual(box.state_file(name + ".broken"), "{not json", name)
            found = {r["message"] for r in prwatch.read_errors(box.state) if r["source"] == "state"}
            self.assertIn(".reported.json was broken and was started again", found)
            self.assertIn("health.json was broken and was started again", found)
            self.assertEqual(json.loads(box.state_file("health.json"))["lastGoodAt"],
                             json.loads(box.state_file("health.json"))["finishedAt"], "every repo was read")

    def test_a_repo_whose_read_hangs_fails_alone_and_the_check_goes_on(self):
        with Sandbox() as box:
            result = box.run(CYCLE, env={"PR_WATCH_REPO_TIMEOUT": "0.001"})
            self.assertEqual(result.returncode, 0, result.stderr)
            health = json.loads(box.state_file("health.json"))
            for name in ("api", "web"):
                self.assertEqual(health["repos"][name]["step"], "watch", health)
                self.assertIn(f"reading {name} took over 0 min: stopped", health["repos"][name]["error"])
            self.assertIn("api watch failed", box.state_file("actions.log"))
            self.assertTrue(any(c["args"][:2] == ["api", "user"] for c in box.calls()),
                            "the login step still ran")


class SupportBundle(unittest.TestCase):
    SECRET = "ghp_" + "a" * 36

    def setUp(self):
        self.state = folder()
        self.config = {"state_dir": self.state}
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "jira_token": "hunter2-secret"}, out)
        for name, text in (("events.log", f"web PR 77 · token {self.SECRET}\n"), ("actions.log", "x" * 600_000 + "\n" + "y" * 10 + "END"),
                           ("errors.log", ""), ("errors-history.log", '{"message": "token ' + self.SECRET + '"}\n'),
                           ("health.json", "{}"), ("unblocked.json.broken", "{half"), ("phone.json", "{}")):
            with open(os.path.join(self.state, name), "w") as out:
                out.write(text)

    def test_the_bundle_has_the_logs_and_state_and_no_secret(self):
        path = prwatch.support_bundle(self.config, about={"version": "v1.30.0"})
        self.assertEqual(os.path.dirname(path), os.path.join(self.state, "support"))
        with zipfile.ZipFile(path) as bundle:
            names = set(bundle.namelist())
            texts = {name: bundle.read(name).decode() for name in names}
        self.assertEqual(names, {"about.json", "events.log", "actions.log", "errors.log", "errors-history.log",
                                 "health.json", "unblocked.json.broken", "config.json"},
                         "no phone.json, review or session; every error as it happened (the Logs sheet's Errors)")
        about = json.loads(texts["about.json"])
        self.assertEqual(about["version"], "v1.30.0")
        self.assertTrue(about["macos"] and about["python"])
        self.assertNotIn(self.SECRET, texts["events.log"])
        self.assertNotIn(self.SECRET, texts["errors-history.log"])
        self.assertNotIn("hunter2", texts["config.json"])
        self.assertTrue(texts["actions.log"].endswith("END"))
        self.assertLess(len(texts["actions.log"]), prwatch.SUPPORT_TAIL, "the end of a long log, from a whole line")
        self.assertTrue(texts["actions.log"].startswith("y"), "never the middle of a line")
        self.assertEqual(oct(os.stat(path).st_mode & 0o777), "0o600")

    def test_the_bundle_has_the_apps_dashboard_log(self):
        log = os.path.join(UNIT_HOME, "Library", "Logs", "PR Watch", "dashboard.log")
        os.makedirs(os.path.dirname(log), exist_ok=True)
        self.addCleanup(os.remove, log)
        with open(log, "w") as out:
            out.write(f"Traceback (most recent call last):\nKeyError: 'repos' · token {self.SECRET}\n")
        with zipfile.ZipFile(prwatch.support_bundle(self.config)) as bundle:
            text = bundle.read("app-dashboard.log").decode()
        self.assertIn("KeyError: 'repos'", text)
        self.assertNotIn(self.SECRET, text)

    def test_a_checkout_apps_log_is_found_by_its_title(self):
        log = os.path.join(UNIT_HOME, "Library", "Logs", "Reviews", "dashboard.log")
        os.makedirs(os.path.dirname(log), exist_ok=True)
        self.addCleanup(os.remove, log)
        with open(log, "w") as out:
            out.write("started\n")
        with zipfile.ZipFile(prwatch.support_bundle(dict(self.config, title="Reviews"))) as bundle:
            self.assertEqual(bundle.read("app-dashboard-Reviews.log").decode(), "started\n")

    def test_the_newest_five_are_kept(self):
        from datetime import datetime, timedelta, timezone
        start = datetime(2026, 10, 1, 9, 0, tzinfo=timezone.utc)
        for minute in range(7):
            prwatch.support_bundle(self.config, at=start + timedelta(minutes=minute))
        kept = sorted(os.listdir(os.path.join(self.state, "support")))
        self.assertEqual(kept, [f"pr-watch-support-20261001-09{m:02d}00.zip" for m in range(2, 7)])
        again = prwatch.support_bundle(self.config, at=start + timedelta(minutes=6))
        self.assertEqual(os.path.basename(again), "pr-watch-support-20261001-090600-2.zip", "the same second: a new name")
        self.assertEqual([n for n in os.listdir(os.path.join(self.state, "support")) if n.endswith(".tmp")], [])

    def test_a_temporary_file_a_killed_writer_left_is_swept_after_an_hour(self):
        for name, age in ((".health.json.ab12.tmp", 7200), (".health.json.cd34.tmp", 60), ("config.json.tmp", 7200)):
            path = os.path.join(self.state, name)
            open(path, "w").close()
            os.utime(path, (os.path.getmtime(path) - age,) * 2)
        self.assertEqual(prwatch.sweep_temp(self.state), 1)
        self.assertNotIn(".health.json.ab12.tmp", os.listdir(self.state))
        self.assertIn(".health.json.cd34.tmp", os.listdir(self.state), "a writer may be at it now")


if __name__ == "__main__":
    unittest.main()
