"""The error model (prwatch.report and errors.log): one record per distinct error with a count and first / last seen,
secrets blanked out, rotation, two writers at once, acknowledge and a comeback. No server; the two writers are two
python processes. Every folder these tests make lives in UNIT_HOME, which is deleted when the test process ends."""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
UNIT_HOME = tempfile.mkdtemp(prefix="pr-watch-errors-")
atexit.register(shutil.rmtree, UNIT_HOME, True)
os.environ["HOME"] = UNIT_HOME                         # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(UNIT_HOME, "config.json")
import prwatch  # noqa: E402

DOWN = "api block failed: gh api repos/acme/api/pulls/{pr}/reviews?per_page=100: error connecting to api.github.com"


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
        long = self.report("a long traceback", detail="x" * prwatch.DETAIL_MAX + "\nthe line that matters")["detail"]
        self.assertEqual((len(long), long[0], long.splitlines()[-1]), (prwatch.DETAIL_MAX + 1, "…", "the line that matters"))

    def test_rotation_keeps_the_newest_and_one_older_file(self):
        def error(minute):                                # eleven different errors (a number alone would be one)
            self.report("error " + "x" * (minute + 1), minute, detail="d" * 200)
        for minute in range(10):
            error(minute)
        prwatch.acknowledge(self.state, {self.records()[-1]["id"]})     # the newest, acknowledged: it goes first
        self.assertFalse(os.path.exists(prwatch.errors_path(self.state, older=True)))
        self.addCleanup(setattr, prwatch, "ERRORS_MAX", prwatch.ERRORS_MAX)
        prwatch.ERRORS_MAX = os.path.getsize(prwatch.errors_path(self.state)) + 100   # the next one goes over
        error(10)
        kept, older = self.records(), self.records(older=True)
        self.assertLessEqual(os.path.getsize(prwatch.errors_path(self.state)), prwatch.ERRORS_MAX // 2)
        self.assertEqual(sorted(r["lastSeen"] for r in kept + older), [at(m) for m in range(11)], "each in one file")
        self.assertEqual(kept[-1]["lastSeen"], at(10), "the newest stays")
        self.assertIn(at(9), [r["lastSeen"] for r in older], "the acknowledged one went first")
        self.assertLess(max(r["lastSeen"] for r in older if not r["acknowledged"]), min(r["lastSeen"] for r in kept))
        for minute in range(11, 30):
            error(minute)
        self.assertNotIn(at(0), [r["lastSeen"] for r in self.records(older=True)], "one older file: it is replaced")
        self.assertEqual(sorted(os.listdir(self.state)), ["errors.log", "errors.log.1", "errors.log.lock"])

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
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "state_dir": self.state, "repos": []}, out)
        self.addCleanup(os.remove, os.environ["PR_WATCH_CONFIG"])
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


if __name__ == "__main__":
    unittest.main()
