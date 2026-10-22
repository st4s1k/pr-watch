"""The error model (prwatch.report and errors.log): one record per distinct error with a count and first / last seen,
secrets blanked out, rotation, two writers at once, acknowledge and a comeback; and its announcements: a notification
the first time, "still failing", "works again", critical ones always, one per event. No server; the two writers are
two python processes. Every folder these tests make lives in UNIT_HOME, which is deleted when the test process ends;
a notification is a line in UNIT_HOME/notifications.log, never one on the screen."""
import atexit
import json
import os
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
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-errors-")
atexit.register(shutil.rmtree, UNIT_HOME, True)
os.environ["HOME"] = UNIT_HOME                         # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
NOTIFIED = os.path.join(UNIT_HOME, "notifications.log")
os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED            # the writers below inherit it too
import prwatch  # noqa: E402
from core import github  # noqa: E402
from errors import model, records  # noqa: E402

DOWN = "api block failed: gh api repos/acme/api/pulls/{pr}/reviews?per_page=100: error connecting to api.github.com"


def config_in(test, state):
    """The config of `test` is state/config.json: the state folder is the config's own folder (core/home.py)."""
    patch = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": os.path.join(state, "config.json")})
    patch.start()
    test.addCleanup(patch.stop)


def at(minute):
    return f"2026-09-26T{10 + minute // 60:02d}:{minute % 60:02d}:00Z"


class ErrorLog(unittest.TestCase):
    def setUp(self):
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)
        self.addCleanup(shutil.rmtree, self.state, True)

    def report(self, message, minute=0, source="watcher", severity="warning", **fields):
        return prwatch.report(source, severity, message, state_dir=self.state, at=at(minute), **fields)

    def records(self, older=False):
        return prwatch.read_errors(self.state, older)

    def test_a_repeat_counts_up_and_keeps_its_first_and_last_time(self):
        first = self.report(DOWN.format(pr=77), 0, fix_hint="Nothing to do.", link="https://www.githubstatus.com")
        again = self.report(DOWN.format(pr=81), 5, detail="the second time")
        self.assertEqual((first["new"], again["new"]), (True, False))
        [record] = self.records()
        self.assertEqual((record["count"], record["firstSeen"], record["lastSeen"]), (2, at(0), at(5)))
        self.assertEqual((record["message"], record["detail"]), (DOWN.format(pr=81), "the second time"), "the newest")
        self.assertEqual((record["source"], record["severity"], record["acknowledged"]), ("watcher", "warning", False))
        self.report(DOWN.format(pr=81), 6, source="dashboard")
        self.assertEqual(len(self.records()), 2, "another source is another error")
        self.assertEqual(prwatch.report("watcher", "fatal", "x", state_dir=self.state)["severity"], "error")

    def test_numbers_ids_and_times_are_left_out_of_the_key_but_not_an_http_status(self):
        key = prwatch.error_key
        same = [("pulls/77: HTTP 502", "pulls/81: HTTP 502"),
                ("checks ran on 0770000 at 2026-09-26T10:00:00Z", "checks ran on 0810000 at 2026-09-27T11:30:05Z"),
                ("since 14:02 UTC (request ID: 8C3F:1F2A:3B4C5D)", "since 09:17 UTC (request ID: 91AA:0B2C:77D1E0)"),
                ("GraphQL: Something went wrong. Please include `D2E4:6A1B:1C3F2A:1D2B4C:6512A3F0` when reporting",
                 "GraphQL: Something went wrong. Please include `C701:3B9E:2A0F11:2B7C4D:6512A411` when reporting"),
                ("session 5e55a0b1-2c3d-4e5f-8a9b-0c1d2e3f4a5b gone", "session 0a1b2c3d-0000-4e5f-8a9b-111111111111 gone"),
                ("no answer in 60 s", "no answer in 30 s")]
        for one, two in same:
            self.assertEqual(key("watcher", one), key("watcher", two), (one, two))
        for one, two in (("pulls/77: HTTP 500", "pulls/77: HTTP 404"), ("svc2 watch failed", "svc3 watch failed")):
            self.assertNotEqual(key("watcher", one), key("watcher", two), (one, two))
        self.assertNotEqual(key("watcher", "svc-1 block failed: HTTP 404", "svc-1"),
                            key("watcher", "svc-2 block failed: HTTP 404", "svc-2"), "the repo's name stays whole")

    def test_repos_named_alike_are_two_errors(self):
        """Finding: svc-1 and svc-2 failing alike shared one record, and svc-1 working again marked svc-2's too."""
        for name in ("svc-1", "svc-2"):
            self.report(f"{name} block failed: HTTP 404: Not Found", 0, repo=name)
        prwatch.recovered("watcher", "svc-1 block failed: HTTP 404: Not Found", state_dir=self.state, at=at(1), repo="svc-1")
        self.assertEqual({r["message"].split()[0]: r["recoveredAt"] for r in self.records()}, {"svc-1": at(1), "svc-2": None})

    def test_secrets_never_reach_the_file(self):
        token, password = "ghp_" + "A1b2C3d4E5f6G7h8I9j0K1l2", "hunter2-secret"
        old, bearer, env, stored = "0123456789abcdef" * 2 + "01234567", "eyJhbGciOi.e30.x1y2z3w4", "s3cr3tValue1", "s3cr3tValue2"
        self.report(f"git fetch https://x-access-token:{token}@github.com/acme/api failed", link=f"http://127.0.0.1:4000/?t={token}",
                    detail=f"Authorization: token {token}\npassword={password}\nBearer {token}\n"
                           f"Authorization: token {old}\ncurl -H 'Bearer {bearer}'\nGH_TOKEN={env} gh api user\n"
                           f'{{"token": "{stored}"}}', fix_hint=f"token: {token}")      # no ghp_ on the last four
        with open(prwatch.errors_path(self.state)) as source:
            text = source.read()
        for secret in (token, password, old, bearer, env, stored):
            self.assertNotIn(secret, text)
        record = self.records()[0]
        self.assertEqual(record["detail"].splitlines()[-2:], ["GH_TOKEN=<secret> gh api user", '{"token": "<secret>"}'])
        self.assertEqual(record["message"], "git fetch https://<secret>@github.com/acme/api failed")
        self.assertEqual(record["link"], "http://127.0.0.1:4000/?t=<secret>")
        self.assertIsNone(self.report("x", link="javascript:alert(1)")["link"], "only a web link")
        self.assertEqual(oct(os.stat(prwatch.errors_path(self.state)).st_mode & 0o777), "0o600")
        long = self.report("a long traceback", detail="x" * model.DETAIL_MAX + "\nthe line that matters")["detail"]
        self.assertEqual((len(long), long[0], long.splitlines()[-1]), (model.DETAIL_MAX + 1, "…", "the line that matters"))

    def test_rotation_keeps_the_newest_and_one_older_file(self):
        def error(minute):                                # eleven different errors (a number alone would be one)
            self.report("error " + "x" * (minute + 1), minute, detail="d" * 200)
        for minute in range(10):
            error(minute)
        prwatch.acknowledge(self.state, {self.records()[-1]["id"]})     # the newest, acknowledged: it goes first
        self.assertFalse(os.path.exists(prwatch.errors_path(self.state, older=True)))
        self.addCleanup(setattr, records, "ERRORS_MAX", records.ERRORS_MAX)
        records.ERRORS_MAX = os.path.getsize(prwatch.errors_path(self.state)) + 100   # the next one goes over
        error(10)
        kept, older = self.records(), self.records(older=True)
        self.assertLessEqual(os.path.getsize(prwatch.errors_path(self.state)), records.ERRORS_MAX // 2)
        self.assertEqual(sorted(r["lastSeen"] for r in kept + older), [at(m) for m in range(11)], "each in one file")
        self.assertEqual(kept[-1]["lastSeen"], at(10), "the newest stays")
        self.assertIn(at(9), [r["lastSeen"] for r in older], "the acknowledged one went first")
        self.assertLess(max(r["lastSeen"] for r in older if not r["acknowledged"]), min(r["lastSeen"] for r in kept))
        for minute in range(11, 30):
            error(minute)
        self.assertNotIn(at(0), [r["lastSeen"] for r in self.records(older=True)], "one older file: it is replaced")
        self.assertEqual(sorted(os.listdir(self.state)), ["errors-history.log", "errors.log", "errors.log.1",
                                                          "errors.log.lock"], "the history: every occurrence")

    def test_two_writers_lose_nothing(self):
        script = ("import sys; sys.path.insert(0, sys.argv[1]); import prwatch\n"
                  "for i in range(150):\n"
                  "    prwatch.report('watcher', 'warning', f'shared pulls/{i}: HTTP 502', state_dir=sys.argv[2])\n"
                  "    prwatch.report('watcher', 'error', f'only {sys.argv[3]} pulls/{i}', state_dir=sys.argv[2])\n")
        writers = [subprocess.Popen(["/usr/bin/python3", "-c", script, BIN, self.state, name]) for name in ("one", "two")]
        self.assertEqual([writer.wait(timeout=120) for writer in writers], [0, 0])
        counts = {record["message"].split(" pulls/")[0]: record["count"] for record in self.records()}
        self.assertEqual(counts, {"shared": 300, "only one": 150, "only two": 150})
        self.assertFalse(os.path.exists(prwatch.errors_path(self.state) + ".tmp"))

    def test_acknowledged_stays_while_it_goes_on_and_comes_back_after_it_stopped(self):
        message = DOWN.format(pr=77)
        self.report(message, 0)
        self.report("update check failed: no network", 1, source="updates", severity="error")
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 2, "worst": "error"})
        one = next(r["id"] for r in self.records() if r["source"] == "watcher")
        self.assertEqual(prwatch.acknowledge(self.state, {one}, at=at(2)), 1)
        self.assertEqual(prwatch.acknowledge(self.state, {one}), 0, "already acknowledged")
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 1, "worst": "error"})
        going_on = self.report(message, 3)
        self.assertEqual((going_on["acknowledged"], going_on["acknowledgedAt"], going_on["new"]), (True, at(2), False))
        prwatch.recovered("watcher", message, state_dir=self.state, at=at(4))
        self.assertEqual(next(r for r in self.records() if r["id"] == one)["recoveredAt"], at(4))
        back = self.report(message, 5)
        self.assertEqual((back["acknowledged"], back["new"], back["count"], back["recoveredAt"]), (False, True, 3, None))
        prwatch.acknowledge(self.state, None, at=at(6))
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 0, "worst": None})
        self.assertFalse(self.report(message, 50)["new"], "45 min later: the same outage")
        quiet = self.report(message, 111)
        self.assertEqual((quiet["acknowledged"], quiet["new"]), (False, True), "over an hour without it: it came back")

    def test_with_recovers_only_recovered_ends_it(self):
        """Finding: with the 1 h check interval (or a Mac asleep for an hour) an acknowledged failure that never
        stopped came back at every check. A caller that calls recovered() says when it stopped; time alone does not."""
        hourly = [self.report(DOWN.format(pr=77), minute, recovers=True) for minute in (0, 60)]
        prwatch.acknowledge(self.state, at=at(61))
        hourly += [self.report(DOWN.format(pr=77), minute, recovers=True) for minute in (121, 600)]
        self.assertEqual([(r["new"], r["acknowledged"]) for r in hourly], [(True, False), (False, False),
                                                                         (False, True), (False, True)])
        prwatch.recovered("watcher", DOWN.format(pr=77), state_dir=self.state, at=at(601))
        back = self.report(DOWN.format(pr=77), 602, recovers=True)
        self.assertEqual((back["new"], back["acknowledged"], back["count"]), (True, False, 5))

    def test_a_missing_state_folder_is_not_made_again_and_nothing_raises(self):
        gone = os.path.join(self.state, "purged")
        self.assertIsNone(prwatch.report("setup", "error", "x", state_dir=gone))
        self.assertFalse(os.path.exists(gone), "uninstall --purge removed it")
        with open(os.path.join(self.state, "file"), "w") as out:
            out.write("not a folder")
        self.assertIsNone(prwatch.report("setup", "error", "x", state_dir=os.path.join(self.state, "file")))
        with open(prwatch.errors_path(self.state), "w") as out:
            out.write("not json\n")
        self.assertEqual(self.report("after a broken line", 1)["count"], 1)
        self.assertEqual([r["message"] for r in self.records()], ["after a broken line"])

    def test_a_line_report_did_not_write_is_left_out_and_stops_nothing(self):
        with open(prwatch.errors_path(self.state), "wb") as out:
            out.write(b'{"id": "q", "count": 1, "lastSeen": "2026-09-26T09:00:00Z", "message": "caf\xe9"}\n'   # not UTF-8
                      b'{"id": "x", "count": 5, "lastSeen": 5, "message": "a stamp that is a number"}\n'
                      b'{"id": "y", "count": "5", "lastSeen": "2026-09-26T09:00:00Z", "message": "a count as text"}\n'
                      b'{"id": "z", "count": 1, "lastSeen": "yesterday", "link": ["a list"]}\n')
        self.assertEqual([(r["id"], r["message"]) for r in self.records()], [("q", "caf\ufffd")])
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 1, "worst": "error"})
        self.assertEqual(self.report("after them", 1)["count"], 1)
        self.assertEqual(self.report("after them", 2)["count"], 2, "report() keeps working")
        self.assertEqual(prwatch.acknowledge(self.state), 2)
        self.assertEqual([r["message"] for r in self.records()], ["caf\ufffd", "after them"], "the others are gone")

    def test_the_command_lists_the_open_ones_newest_first(self):
        config_in(self, self.state)
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "repos": []}, out)
        self.report("older", 0, fix_hint="Wait.")
        self.report("newer", 1, severity="critical", link="https://example.com/x")
        prwatch.acknowledge(self.state, {self.records()[0]["id"]})
        command = ["/usr/bin/python3", os.path.join(BIN, "prwatch.py"), "errors"]
        shown = subprocess.run(command, capture_output=True, text=True, env=os.environ).stdout
        self.assertEqual(shown, f"[critical] watcher: newer\nonce, first seen {at(1)}, last seen {at(1)}\n"
                                "Link: https://example.com/x\n")
        every = subprocess.run(command + ["all"], capture_output=True, text=True, env=os.environ).stdout
        self.assertEqual([block.splitlines()[0] for block in every.split("\n\n")],
                         ["[critical] watcher: newer", "[warning] watcher: older"])


class Ctl(unittest.TestCase):
    """pr-watch-ctl.sh errors and errors-ack (bin/errors/ctl.py): the records listed and acknowledged from a terminal
    or a script, through prwatch's own read and acknowledge. Nothing here reaches launchctl or gh."""
    CTL = os.path.join(BIN, "pr-watch-ctl.sh")

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        config_in(self, self.state)
        self.config(self.state)

    def config(self, state_dir):
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": state_dir, "repos": []}, out)

    def ctl(self, *words):
        return subprocess.run([self.CTL, *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false"))

    def report(self, message, minute, **fields):
        return prwatch.report("watcher", "warning", message, state_dir=self.state, at=at(minute), **fields)

    def listed(self, *words):
        return [record["id"] for record in json.loads(self.ctl("errors", *words).stdout)]

    def test_the_open_ones_newest_first_and_all_every_one(self):
        done = self.report("acknowledged", 0)["id"]
        fixed = self.report("works again", 1)["id"]
        still = self.report("still open", 2, fix_hint="Wait.", link="https://example.com/x")["id"]
        prwatch.acknowledge(self.state, {done})
        prwatch.recovered("watcher", "works again", state_dir=self.state, at=at(3))
        self.assertEqual(self.listed("--json"), [still], "neither the acknowledged one nor the one working again")
        self.assertEqual(self.listed("--all", "--json"), [still, fixed, done], "newest first")
        [record] = json.loads(self.ctl("errors", "--json").stdout)
        self.assertEqual(record, {"id": still, "severity": "warning", "source": "watcher", "message": "still open",
                                  "detail": None, "fixHint": "Wait.", "link": "https://example.com/x",
                                  "firstSeen": at(2), "failingSince": at(2), "lastSeen": at(2), "recoveredAt": None,
                                  "count": 1, "acknowledged": False, "acknowledgedAt": None},
                         "the stable shape: no key, notice or places")
        self.assertEqual(self.ctl("errors").stdout, f"[warning] watcher: still open\nonce, first seen {at(2)}, last seen "
                                                    f"{at(2)}\nFix: Wait.\nLink: https://example.com/x\n")
        every = self.ctl("errors", "--all").stdout
        self.assertEqual([block.splitlines()[0] for block in every.split("\n\n")],
                         ["[warning] watcher: still open", "[warning] watcher: works again",
                          "[warning] watcher: acknowledged"])

    def test_none_says_so(self):
        self.assertEqual((self.ctl("errors").stdout, self.ctl("errors", "--json").stdout), ("no errors\n", "[]\n"))

    def test_a_state_folder_that_is_gone_has_none_and_is_not_made_again(self):
        gone = os.path.join(self.state, "purged")
        self.config(gone)
        self.assertEqual((self.ctl("errors").stdout, self.ctl("errors", "--json").stdout), ("no errors\n", "[]\n"))
        self.assertEqual(self.ctl("errors-ack", "x").stdout, "0\n")
        self.assertFalse(os.path.exists(gone))

    def test_errors_ack_acknowledges_the_ids_it_finds_and_says_how_many(self):
        one = self.report("one", 0)["id"]
        self.report("two", 1)
        done = self.ctl("errors-ack", one, "not-there")
        self.assertEqual((done.returncode, done.stdout), (0, "1\n"))
        record = next(record for record in prwatch.read_errors(self.state) if record["id"] == one)
        self.assertTrue(record["acknowledged"] and record["acknowledgedAt"])
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 1, "worst": "warning"}, "the Errors badge")
        self.assertEqual(self.ctl("errors-ack", one).stdout, "0\n", "already acknowledged")
        self.assertEqual(self.ctl("errors-ack", "--all").stdout, "1\n")
        self.assertEqual(self.listed("--json"), [])

    def test_other_words_get_the_usage_and_change_nothing(self):
        self.report("one", 0)
        for words in (["errors-ack"], ["errors-ack", "--all", "x"], ["errors-ack", "--json"], ["errors", "--bogus"],
                      ["errors", "all"]):
            result = self.ctl(*words)
            self.assertEqual((result.returncode, result.stdout), (2, ""), words)
            self.assertIn("usage: pr-watch-ctl.sh errors", result.stderr, words)
        self.assertFalse(prwatch.read_errors(self.state)[0]["acknowledged"])


class Notices(unittest.TestCase):
    """Errors, part 2: an error or critical one is announced the first time, "still failing" every
    errors.still_failing_minutes (30) while it goes on, and once when it has worked again for 10 min. A fake clock
    (report's `at`)."""
    FAILING = "api watch failed: gh: Server Error (HTTP 500)"

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        config_in(self, self.state)
        self.config()
        os.environ["PR_WATCH_NOTIFIER_LOG"] = NOTIFIED   # another test module imported in this process may have set it
        open(NOTIFIED, "w").close()

    def config(self, **extra):
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump(dict({"title": "Test watch", "me": "octo", "state_dir": self.state, "repos": []}, **extra), out)

    def sent(self):
        with open(NOTIFIED) as log:
            return [json.loads(line) for line in log if line.strip()]

    def report(self, minute, message=FAILING, severity="error", **fields):
        return prwatch.report("watcher", severity, message, state_dir=self.state, at=at(minute), recovers=True, **fields)

    def test_first_time_then_still_failing_every_30_min_then_works_again_once_it_stays_so(self):
        record = self.report(0, fix_hint="It is tried again at the next check.", link="https://github.com/acme/api")
        [first] = self.sent()
        self.assertEqual(first, {"title": "Test watch", "text": self.FAILING, "url": "https://github.com/acme/api",
                                 "card": None, "group": f"pr-watch-error-{record['id']}", "subtitle": "Error · watcher"})
        for minute in range(1, 70):
            self.report(minute)
        since = [prwatch.when(at(0), prwatch.parse_stamp(at(minute))) for minute in (30, 60)]   # as said when sent
        self.assertEqual([n["text"] for n in self.sent()], [self.FAILING] + [f"Still failing since {s}: {self.FAILING}" for s in since],
                         "at 30 and at 60 min, not in between")
        prwatch.recovered("watcher", self.FAILING, state_dir=self.state, at=at(70))
        prwatch.recovered("watcher", self.FAILING, state_dir=self.state, at=at(71))
        prwatch.announce_recovered(self.state, at=at(79))
        self.assertEqual(len(self.sent()), 3, "not yet: it may come back")
        prwatch.announce_recovered(self.state, at=at(80))
        prwatch.announce_recovered(self.state, at=at(81))
        self.assertEqual(self.sent()[-1]["text"], "api watch works again")
        self.assertEqual((len(self.sent()), self.sent()[-1]["subtitle"]), (4, "Recovered · watcher"), "once")
        for minute in range(90, 121):
            self.report(minute)
        back = prwatch.when(at(90), prwatch.parse_stamp(at(120)))
        self.assertEqual([n["text"] for n in self.sent()[4:]], [self.FAILING, f"Still failing since {back}: {self.FAILING}"],
                         "back: announced as new again, and its reminder names when it came back")
        self.assertEqual([(n["notice"], n["at"]) for n in prwatch.notices(self.state, at(115))], [("still", at(120))],
                         "the dashboard's toasts: the announcements since a time")

    def test_one_that_comes_back_before_it_stayed_fixed_is_the_same_stretch(self):
        """Finding: an error that came and went sent "failed" and "works again" at every check."""
        for minute in range(0, 60):
            if minute % 2:
                prwatch.recovered("watcher", self.FAILING, state_dir=self.state, at=at(minute))
                prwatch.announce_recovered(self.state, at=at(minute))
            else:
                self.report(minute)
        since = prwatch.parse_stamp(at(0)).astimezone().strftime("%H:%M")
        self.assertEqual([n["text"] for n in self.sent()], [self.FAILING, f"Still failing since {since}: {self.FAILING}"])
        for minute in range(60, 69):
            prwatch.announce_recovered(self.state, at=at(minute))
        self.assertEqual(len(self.sent()), 2, "it last worked again at minute 59")
        prwatch.announce_recovered(self.state, at=at(69))
        prwatch.announce_recovered(self.state, at=at(70))
        self.assertEqual([n["text"] for n in self.sent()[2:]], ["api watch works again"])

    def test_an_error_acknowledged_before_notifications_existed_is_not_announced(self):
        """Finding: after the update, an error acknowledged in part 1's errors.log (no notice field) notified once."""
        record = self.report(0)
        prwatch.acknowledge(self.state, at=at(1))
        with open(prwatch.errors_path(self.state)) as log:
            old = [json.loads(line) for line in log]
        for line in old:
            for field in ("notice", "noticeAt", "failingSince"):
                line.pop(field, None)
        records.save_lines(prwatch.errors_path(self.state), old)
        open(NOTIFIED, "w").close()
        again = self.report(2)
        self.assertEqual((again["id"], again["acknowledged"], self.sent()), (record["id"], True, []), "you know")
        prwatch.recovered("watcher", self.FAILING, state_dir=self.state, at=at(3))
        self.report(4)
        self.assertEqual([n["text"] for n in self.sent()], [self.FAILING], "back after it stopped: announced")

    def test_warnings_are_never_announced_and_acknowledged_errors_are_not_reminded(self):
        for minute in range(0, 40):
            self.report(minute, "api watch failed: error connecting to api.github.com", "warning")
        prwatch.recovered("watcher", "api watch failed: error connecting to api.github.com", state_dir=self.state, at=at(41))
        self.assertEqual(self.sent(), [], "a warning shows in the Errors panel only, and so does its recovery")
        self.report(50, severity="warning")
        self.report(51)                                     # the same error, now an error: announced once
        self.assertEqual([n["text"] for n in self.sent()], [self.FAILING])
        prwatch.acknowledge(self.state, at=at(52))
        for minute in range(53, 120):
            self.report(minute)
        self.assertEqual(len(self.sent()), 1, "acknowledged: you know, no reminder")

    def test_a_critical_error_notifies_with_notifications_off_and_the_reminder_follows_the_setting(self):
        self.config(notifications=False, errors={"still_failing_minutes": 10})
        self.report(0, "web watch failed: HTTP 500")
        critical = "web block failed: gh is logged in as other-user, not octo: nothing posted on github.com"
        self.report(0, critical, "critical")
        self.report(10, critical, "critical")
        self.assertEqual([(n["text"].split(":")[0], n["subtitle"]) for n in self.sent()],
                         [("web block failed", "Critical · watcher"), ("Still failing since " + prwatch.parse_stamp(at(0))
                           .astimezone().strftime("%H"), "Critical · watcher")], "every 10 min, as set")
        self.assertEqual({n["text"].split(":")[0] for n in prwatch.notices(self.state, at(-1))},
                         {"web watch failed", "Still failing since " + prwatch.parse_stamp(at(0)).astimezone().strftime("%H")},
                         "the quiet one is still announced on the dashboard")
        self.config(errors={"still_failing_minutes": 0})
        with open(os.path.join(self.state, ".pr-watchd.no-notify"), "w"):
            pass                                            # the Notifications switch off
        for minute in range(11, 200):
            self.report(minute, critical, "critical")
        self.assertEqual(len(self.sent()), 2, "0: no reminder")
        prwatch.recovered("watcher", critical, state_dir=self.state, at=at(200))
        prwatch.announce_recovered(self.state, at=at(210))
        self.assertEqual(self.sent()[-1]["text"], "web block works again", "critical: also with the switch off")

    def test_nothing_is_announced_while_shut_down_and_a_critical_one_is_in_manual(self):
        """Shut down: no notification at all. Manual (Pause is gone) stops only the checks: a critical one notifies."""
        self.config(check_interval=0)                     # Manual
        self.report(0, "The watcher is not loaded", "critical")
        self.assertEqual([n["text"] for n in self.sent()], ["The watcher is not loaded"], "Manual: a critical one notifies")
        open(NOTIFIED, "w").close()
        with open(os.path.join(self.state, prwatch.OFF_FILE), "w") as out:
            json.dump({"since": at(0), "by": "shut down"}, out)
        self.report(0, "gh on github.com: not logged in", "critical")
        self.assertEqual(self.sent(), [])
        self.assertIn("gh on github.com: not logged in", [n["text"] for n in prwatch.notices(self.state, at(-1))],
                      "the dashboard still shows it")

    def test_a_critical_error_of_the_health_check_errors_log_cannot_take_is_announced_all_the_same(self):
        """Finding: a state folder that cannot be written never reached Errors or a notification: report() writes
        errors.log in that very folder. Finding: the watcher's critical errors then notified at every check, once per
        repo (each check is a new process): only the health check's are announced, the dashboard keeps what it said."""
        message = "State folder: cannot write to it"
        os.chmod(self.state, 0o555)
        self.addCleanup(os.chmod, self.state, 0o755)

        def health(minute, text=message, severity="critical"):
            return prwatch.report("health", severity, text, state_dir=self.state, at=at(minute), repo="state",
                                  recovers=True)
        self.assertIsNone(health(0))
        self.assertIsNone(health(1))
        self.assertIsNone(health(1, "Config: cannot be read", "error"), "an error: only in a log it can write")
        self.assertIsNone(self.report(1, "web block failed: gh is logged in as other-user", "critical"))
        health(30)
        since = prwatch.parse_stamp(at(0)).astimezone().strftime("%H:%M")
        self.assertEqual([(n["text"], n["subtitle"]) for n in self.sent()],
                         [(message, "Critical · health"), (f"Still failing since {since}: {message}", "Critical · health")],
                         "not the watcher's: the State folder line names the cause")
        self.assertFalse(os.path.exists(prwatch.errors_path(self.state)))
        prwatch.recovered("health", "", state_dir=self.state, at=at(31), repo="state", prefix=True)
        health(32)
        self.assertEqual(self.sent()[-1]["text"], message, "fixed, then back: announced as new")

    def test_one_notification_per_event_from_two_writers(self):
        script = ("import sys; sys.path.insert(0, sys.argv[1]); import prwatch\n"
                  "for i in range(60):\n"
                  "    prwatch.report('watcher', 'critical', 'api watch failed: HTTP 401: Bad credentials', state_dir=sys.argv[2],"
                  " recovers=True)\n")
        writers = [subprocess.Popen(["/usr/bin/python3", "-c", script, BIN, self.state]) for _ in range(2)]
        self.assertEqual([writer.wait(timeout=120) for writer in writers], [0, 0])
        self.assertEqual(len(self.sent()), 1, "the watcher and the dashboard never announce one event twice")
        self.assertEqual(self.records_count(), 120)

    def records_count(self):
        return sum(record["count"] for record in prwatch.read_errors(self.state))

    def test_errors_with_one_fix_at_once_are_one_notification(self):
        hint = "Log gh in to github.com: ⚙ Settings → Re-run setup → Log in (or gh auth login --hostname github.com)."
        for step in ("api watch", "api block", "web watch"):
            prwatch.report("watcher", "critical", f"{step} failed: HTTP 401: Bad credentials", fix_hint=hint,
                           state_dir=self.state, at=at(0), repo=step.split()[0], recovers=True)
        prwatch.report("dashboard", "critical", "web: GitHub read failed: HTTP 401", fix_hint=hint, state_dir=self.state,
                       at=at(3), repo="web")
        self.assertEqual([n["text"] for n in self.sent()], ["api watch failed: HTTP 401: Bad credentials"],
                         "gh logged out fails every step at once: one notification says it")
        self.assertEqual(len(prwatch.notices(self.state, at(-1))), 4, "the dashboard's toast counts them all")
        self.report(20)                                     # another cause: its own notification
        self.assertEqual(len(self.sent()), 2)
        for step in ("api watch", "api block", "web watch"):
            prwatch.recovered("watcher", f"{step} failed: HTTP 401: Bad credentials", state_dir=self.state, at=at(21),
                              repo=step.split()[0])
        prwatch.announce_recovered(self.state, at=at(31))
        self.assertEqual([n["text"] for n in self.sent()[2:]], ["api watch works again"])

    def test_errors_with_only_the_general_fix_are_not_one_notification(self):
        """Finding: a 500 on web and a 422 on api 3 min later shared the fix "It is tried again at the next check.",
        and the api error got no notification. The same failure in two repos or steps is one."""
        hint = "It is tried again at the next check."
        prwatch.report("watcher", "error", "web watch failed: gh: Server Error (HTTP 500)", fix_hint=hint,
                       state_dir=self.state, at=at(0), repo="web", recovers=True)
        prwatch.report("watcher", "error", "api watch failed: gh: Validation Failed (HTTP 422)", fix_hint=hint,
                       state_dir=self.state, at=at(3), repo="api", recovers=True)
        prwatch.report("watcher", "error", "api block failed: gh: Server Error (HTTP 500)", fix_hint=hint,
                       state_dir=self.state, at=at(4), repo="api", recovers=True)
        self.assertEqual([n["text"] for n in self.sent()], ["web watch failed: gh: Server Error (HTTP 500)",
                                                            "api watch failed: gh: Validation Failed (HTTP 422)"])

    def test_errors_with_one_cause_far_apart_are_two_notifications(self):
        """Only errors announced within 10 min of each other are one event: api's 401, acknowledged, keeps its
        announcement, and web's 401 20 min later must not hide behind it."""
        hint = "Log gh in to github.com: ⚙ Settings → Re-run setup → Log in (or gh auth login --hostname github.com)."
        prwatch.report("watcher", "critical", "api watch failed: HTTP 401: Bad credentials", fix_hint=hint,
                       state_dir=self.state, at=at(0), repo="api", recovers=True)
        prwatch.acknowledge(self.state, at=at(1))
        prwatch.report("watcher", "critical", "web watch failed: HTTP 401: Bad credentials", fix_hint=hint,
                       state_dir=self.state, at=at(20), repo="web", recovers=True)
        self.assertEqual([n["text"] for n in self.sent()], ["api watch failed: HTTP 401: Bad credentials",
                                                            "web watch failed: HTTP 401: Bad credentials"])

    def test_the_same_failure_met_by_the_watcher_and_the_dashboard_is_one_notification(self):
        """Finding: the watcher's gh pr list and the dashboard's gh api repos/acme/web met one HTTP 500; the gh command
        in front made them two causes, two notifications and two "still failing" every 30 min."""
        hint = "It is tried again at the next check."
        for minute in (0, 30):
            prwatch.report("dashboard", "error", "web: GitHub read failed: gh api repos/acme/web: gh: Server Error "
                           "(HTTP 500)", fix_hint=hint, state_dir=self.state, at=at(minute), repo="web")
            prwatch.report("watcher", "error", "web watch failed: gh pr list: gh: Server Error (HTTP 500)",
                           fix_hint=hint, state_dir=self.state, at=at(minute + 1), repo="web", recovers=True)
        since = prwatch.parse_stamp(at(0)).astimezone().strftime("%H:%M")
        self.assertEqual([n["text"] for n in self.sent()], [
            "web: GitHub read failed: gh api repos/acme/web: gh: Server Error (HTTP 500)",
            f"Still failing since {since}: web: GitHub read failed: gh api repos/acme/web: gh: Server Error (HTTP 500)"])

    def test_an_acknowledged_error_that_comes_and_goes_stays_acknowledged(self):
        """Finding: each comeback before it stayed fixed 10 min cleared the acknowledge, and "still failing" came
        again, also for a critical one with the Notifications switch off."""
        for minute in range(0, 120):
            if minute == 5:
                prwatch.acknowledge(self.state, at=at(minute))
            if minute % 2:
                prwatch.recovered("watcher", self.FAILING, state_dir=self.state, at=at(minute))
                prwatch.announce_recovered(self.state, at=at(minute))
            else:
                self.report(minute)
        self.assertEqual([n["text"] for n in self.sent()], [self.FAILING], "acknowledged at minute 5: you know")
        self.assertTrue(prwatch.read_errors(self.state)[0]["acknowledged"])
        prwatch.announce_recovered(self.state, at=at(129))
        back = self.report(140)
        self.assertEqual([n["text"] for n in self.sent()[1:]], ["api watch works again", self.FAILING])
        self.assertFalse(back["acknowledged"], "back after it stayed fixed: a new stretch")

    def test_recovered_by_the_start_of_the_message(self):
        """The dashboard's own GitHub reads, and the health check's parts, end every error of theirs at once."""
        prwatch.report("dashboard", "error", "api: GitHub read failed: HTTP 500", state_dir=self.state, at=at(0), repo="api")
        prwatch.report("dashboard", "error", "web: GitHub read failed: HTTP 500", state_dir=self.state, at=at(0), repo="web")
        prwatch.recovered("dashboard", "api: GitHub read failed", state_dir=self.state, at=at(1), repo="api", prefix=True)
        self.assertEqual({r["message"].split(":")[0]: bool(r["recoveredAt"]) for r in prwatch.read_errors(self.state)},
                         {"api": True, "web": False})
        before = os.stat(prwatch.errors_path(self.state)).st_mtime_ns
        prwatch.recovered("dashboard", "api: GitHub read failed", state_dir=self.state, at=at(2), repo="api", prefix=True)
        self.assertEqual(os.stat(prwatch.errors_path(self.state)).st_mtime_ns, before, "nothing to mark: nothing written")


class SpottyNetwork(unittest.TestCase):
    """Item: "the internet is spotty ... retry with exponential backoff". Every GitHub call ran once, so each hiccup
    became errors in every repo, and the chip said "GitHub down" all night while the Mac could not reach GitHub."""
    TIMEOUT = "Get \"https://api.github.com/repos/acme/api\": dial tcp 10.0.0.1:443: i/o timeout"
    SENT = "Post \"https://api.github.com/graphql\": read tcp 10.0.0.2:5000->10.0.0.1:443: i/o timeout"
    REFUSED = "Post \"https://api.github.com/repos\": dial tcp 10.0.0.1:443: connect: connection refused"

    def setUp(self):
        from sandbox import Sandbox                     # noqa: E402 (its fake gh answers; nothing reaches GitHub)
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        env = {name: self.box.env[name] for name in ("HOME", "PATH")}
        patched = mock.patch.dict(os.environ, env)
        patched.start()
        self.addCleanup(patched.stop)
        os.environ.pop("PR_WATCH_BACKOFF", None)        # the real waits: 2, 4 and 8 s, not slept but recorded
        self.slept = []
        unreached = mock.patch.dict(prwatch.UNREACHED, clear=True)
        unreached.start()
        self.addCleanup(unreached.stop)
        slept = mock.patch.object(github, "sleep", self.slept.append)
        slept.start()
        self.addCleanup(slept.stop)
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)
        self.addCleanup(shutil.rmtree, self.state, True)

    def flaky(self, match, times, error):
        self.box.flaky({"match": match, "times": times, "error": error})

    def tries(self, words):
        with open(os.path.join(self.box.home, ".fake-gh", "calls.log")) as log:
            return sum(1 for line in log if words in " ".join(json.loads(line)["args"]) and "flaky" not in line)

    def assert_waits(self, waits):
        self.assertEqual(len(self.slept), len(waits), self.slept)
        for slept, wait in zip(self.slept, waits):
            self.assertTrue(wait * 0.75 <= slept <= wait * 1.25, (slept, wait))

    def test_a_read_that_times_out_twice_then_answers(self):
        self.flaky("repos/acme/api", 2, self.TIMEOUT)
        answer = prwatch.gh("github.com", "api", "repos/acme/api", "--jq", "{b: .default_branch}")
        self.assertEqual(answer, {"b": "main"})
        self.assert_waits([2, 4])
        self.assertEqual(self.tries("repos/acme/api"), 3)

    def test_four_timeouts_fail_once_after_2_4_and_8_s(self):
        self.flaky("repos/acme/api", 9, self.TIMEOUT)
        with self.assertRaises(RuntimeError) as failed:
            prwatch.gh("github.com", "api", "repos/acme/api")
        self.assertIn("i/o timeout", str(failed.exception))
        self.assert_waits([2, 4, 8])
        self.assertEqual(self.tries("repos/acme/api"), 4)
        self.flaky("repos/acme/web", 1, self.TIMEOUT)     # the host just out of reach: the next calls try once
        self.slept.clear()
        with self.assertRaises(RuntimeError):
            prwatch.gh("github.com", "api", "repos/acme/web")
        self.assertEqual(self.slept, [], "a cycle of many calls does not wait 14 s for each")
        prwatch.UNREACHED["github.com"] -= prwatch.UNREACHED_FOR
        self.flaky("repos/acme/web", 1, self.TIMEOUT)
        self.assertEqual(prwatch.gh("github.com", "api", "repos/acme/web", "--jq", "{b: .default_branch}"), {"b": "main"})
        self.assertEqual(len(self.slept), 1, "a minute later: tried again")

    def test_in_a_check_the_first_call_that_cannot_reach_a_host_gives_up_on_it(self):
        """Item: with the VPN off every call of a check waited for its timeout. In a check of the watcher
        (OUT_OF_REACH), the host's later calls fail at once with the first one's error; a timeout that runs out says
        so; GitHub's own answers (a 502, a 404) give up on nothing; the dashboard (no check) never gives up."""
        with mock.patch.object(github, "OUT_OF_REACH", {}):
            self.flaky("repos/acme/api", 1, "gh: Bad Gateway (HTTP 502)")
            with self.assertRaises(RuntimeError):
                prwatch.gh("github.com", "api", "repos/acme/api", timeout=1)   # a 5xx: GitHub answered
            self.flaky("repos/acme/api", 1, "gh: Not Found (HTTP 404)")
            with self.assertRaises(RuntimeError):
                prwatch.gh("github.com", "api", "repos/acme/api")
            self.assertEqual(github.OUT_OF_REACH, {})
            self.box.hosts(lambda h: h["github.com"].update(hang=3))
            with self.assertRaises(RuntimeError) as first:
                prwatch.gh_login("github.com", timeout=1)
            self.assertEqual(str(first.exception), "gh api user: timed out after 1 s")
            self.assertEqual(prwatch.failure_kind(str(first.exception)), "offline")
            before = self.tries("")
            with self.assertRaises(RuntimeError) as then:
                prwatch.gh("github.com", "pr", "list", "-R", "acme/web", "--json", "number")
            self.assertEqual((str(then.exception), self.tries("") - before), (str(first.exception), 0))
        self.assertIsNone(github.OUT_OF_REACH, "outside a check of the watcher: nothing is given up on")
        prwatch.UNREACHED.clear()
        self.box.hosts(lambda h: h["github.com"].pop("hang"))
        self.assertEqual(prwatch.gh_login("github.com"), "octo-reviewer")

    def test_an_answer_from_github_is_not_tried_again(self):
        for error in ("gh: Not Found (HTTP 404)", "GraphQL: Something went wrong: timeout (a query GitHub gave up on)",
                      "gh: Validation Failed (HTTP 422)"):
            self.flaky("repos/acme/api", 1, error)
            self.slept.clear()
            with self.assertRaises(RuntimeError):
                prwatch.gh("github.com", "api", "repos/acme/api")
            self.assertEqual(self.slept, [], error)

    def test_a_write_is_tried_again_only_when_it_never_reached_github(self):
        write = ("api", "repos/acme/api/issues/215/comments", "-f", "body=hello")
        self.flaky("issues/215/comments", 1, self.SENT)
        with self.assertRaises(RuntimeError):
            prwatch.gh("github.com", *write)            # it may have landed: the next check sees what is there
        self.assertEqual(self.slept, [])
        self.flaky("issues/215/comments", 2, self.REFUSED)
        self.assertIn("html_url", prwatch.gh("github.com", *write))
        self.assert_waits([2, 4])

    def test_one_record_for_one_host_with_the_repos_and_the_update_check_that_met_it(self):
        for minute, place in enumerate(("api", "web", "docs", "infra", "app", "update check", "api")):
            self.assertTrue(prwatch.network_failure(self.TIMEOUT, "github.example.com", place, state_dir=self.state,
                                                    at=at(minute)))
        prwatch.network_failure("gh: HTTP 502: Bad Gateway", "github.example.com", "api", state_dir=self.state, at=at(8))
        self.assertFalse(prwatch.network_failure("gh: Not Found (HTTP 404)", "github.example.com", "api",
                                                 state_dir=self.state))
        offline, down = prwatch.read_errors(self.state)
        self.assertEqual((offline["source"], offline["severity"], offline["count"], offline["message"]),
                         ("network", "info", 1, "Can't reach github.example.com from this Mac · check the VPN or the "
                                            "network (api)"), "the first pauses PR Watch: the others are the pause")
        self.assertEqual(offline["fixHint"], "Check the VPN or the network. PR Watch waits meanwhile and goes on by itself "
                                             "once it answers.")
        self.assertEqual(down["message"], "GitHub down on github.example.com (api)", "a 5xx is GitHub's side")
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 2, "worst": "warning"})
        prwatch.network_recovered("github.example.com", state_dir=self.state, at=at(20))
        self.assertTrue(all(record["recoveredAt"] == at(20) for record in prwatch.read_errors(self.state)))
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 0, "worst": None},
                         "the badge counts open ones: a record that works again is resolved")
        prwatch.netpause_api.end(prwatch.HOST, self.state, at=at(199))   # the health check came back green
        prwatch.network_failure(self.TIMEOUT, "github.example.com", "web", state_dir=self.state, at=at(200))
        self.assertTrue(prwatch.read_errors(self.state)[-1]["message"].endswith("(web)"),
                        "a new stretch names only the repos that meet it now")
        for host in ("ghe-1.example.com", "ghe-2.example.com"):
            prwatch.network_failure(self.TIMEOUT, host, "api", state_dir=self.state, at=at(201))
        prwatch.network_recovered("ghe-1.example.com", state_dir=self.state, at=at(202))
        self.assertEqual({r["message"].split()[2]: bool(r["recoveredAt"]) for r in prwatch.read_errors(self.state)
                          if "ghe-" in r["message"]}, {"ghe-1.example.com": True, "ghe-2.example.com": False},
                         "two hosts whose names differ by a number are two records")

    def test_the_words_say_what_failed(self):
        self.assertEqual(prwatch.failure_kind(self.TIMEOUT), "offline")
        self.assertEqual(prwatch.failure_kind("lookup github.example.com: no such host"), "offline")
        self.assertEqual(prwatch.failure_kind("gh: HTTP 502: Bad Gateway"), "down")
        self.assertEqual(prwatch.failure_kind("gh: HTTP 504: Gateway Timeout"), "down")
        self.assertEqual(prwatch.failure_kind("gh: Bad credentials (HTTP 401)"), "auth")


class StaleRecords(unittest.TestCase):
    """Item: errors.log had 35 records, 23 not acknowledged, 27 of them working again. A record whose cause is gone
    closes by itself."""
    def setUp(self):
        self.state = tempfile.mkdtemp(dir=UNIT_HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "repos": [{"name": "api"}, {"name": "web"}]}

    def refusal(self, repo, pr, what):
        prwatch.report("background reviews", "warning", f"Background review of {repo} #{pr}: a step was refused: {what}",
                       state_dir=self.state, repo=repo)

    def open(self):
        return sorted(record["message"].split(": a step")[0] for record in prwatch.read_errors(self.state)
                      if not record.get("recoveredAt"))

    def session(self, name, command, denied=False):
        """A background session's log with one Bash call, refused (don't-ask mode) or run; the folder Claude Code
        keeps its logs in."""
        base = tempfile.mkdtemp(dir=UNIT_HOME)
        os.makedirs(os.path.join(base, "projects", "code"))
        with open(os.path.join(base, "projects", "code", f"{name}.jsonl"), "w") as log:
            log.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash",
                                                           "input": {"command": command}}]}}) + "\n")
            if denied:
                refusal = "Permission to use Bash has been denied because Claude Code is running in don't ask mode."
                log.write(json.dumps({"message": {"content": [{"type": "tool_result", "tool_use_id": "t1",
                                                               "content": refusal}]}}) + "\n")
        return base

    def told(self, record, base):
        import background
        with mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": base}):
            background.refused(self.config, record)

    def test_a_refused_step_closes_after_a_clean_pass_in_its_repo_or_an_update(self):
        import refusals
        self.refusal("api", 215, "rm /state/status")
        self.refusal("api", 209, "Write /etc/hosts")
        self.refusal("web", 77, "rm /state/status")
        self.told({"session": "s-1", "repo": "api", "pr": "214"}, self.session("s-1", "gh pr view 214"))
        self.assertEqual(self.open(), ["Background review of web #77"], "api's pass had no refusal")
        refusals.may_work(self.state)
        self.assertEqual(self.open(), [], "an update may have allowed the step")
        self.assertEqual(prwatch.errors_summary(self.state), {"open": 0, "worst": None})

    def test_a_step_a_failing_check_pass_was_refused_is_filed_as_its_own_and_closes_with_its_kind(self):
        """Errors, 2026-10-07: a failing-check pass's refused `gh pr view` was filed as "Background review of …", with
        a hint about the review's list. It is the checks pass's, its hint names that pass's list; a clean review in
        the repo leaves it open, a clean checks pass or an update closes it."""
        import refusals
        self.config["repos"][0].update(repo="acme/api", host="github.com")

        def checks(session, pr=74):
            return {"session": session, "repo": "api", "pr": str(pr), "checks": {"head": "1990000"}}
        first, read = checks("s-2"), "gh pr view 74 --repo acme/api --json baseRefName,headRefName"
        self.told(first, self.session("s-2", read, denied=True))
        record = next(record for record in prwatch.read_errors(self.state) if not record.get("recoveredAt"))
        self.assertEqual((record["message"], record["link"]),
                         (f"Failing-check pass of api #74: a step was refused: {read}",
                          "https://github.com/acme/api/pull/74"))
        self.assertIn("pr-watch's list of what a failing-check pass may run lacks this step", record["fixHint"])
        self.assertNotIn("background review", record["fixHint"])
        self.refusal("api", 215, "rm /state/status")
        self.told({"session": "s-3", "repo": "api", "pr": "216"}, self.session("s-3", "gh pr view 216"))
        self.assertEqual(self.open(), ["Failing-check pass of api #74"], "a clean review closes only the reviews'")
        self.told(checks("s-4", 75), self.session("s-4", "gh pr view 75 --repo acme/api --json baseRefName"))
        self.assertEqual(self.open(), [], "a clean checks pass in its repo closes the checks pass's")
        self.told(first, self.session("s-2", read, denied=True))
        self.assertEqual(self.open(), [], "said once per session")
        self.told(checks("s-5"), self.session("s-5", read, denied=True))
        self.assertEqual(self.open(), ["Failing-check pass of api #74"], "another pass refused it again")
        self.told({"session": "s-6", "repo": "api", "pr": "80", "private": True},
                  self.session("s-6", "rm /state/status", denied=True))
        mine = next(record for record in prwatch.read_errors(self.state) if "#80" in record["message"])
        self.assertEqual(mine["message"], "Private review of api #80: a step was refused: rm /state/status")
        self.assertIn("what a private review may run", mine["fixHint"])
        refusals.may_work(self.state)
        self.assertEqual(self.open(), [], "an update may have put them on the lists")


if __name__ == "__main__":
    unittest.main()
