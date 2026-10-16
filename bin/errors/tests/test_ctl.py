"""pr-watch-ctl.sh's errors, errors-ack and report on the test kit (bin/errors/ctl.py): the open records newest first,
acknowledged as the Errors panel does, a report written as one warning record named after its caller, the usage for
other words, and each name typed. Seconds: no install, no ctl, no dashboard. The ctl's own runs stay in
tests/test_errorsctl.py and tests/test_errors.py (Ctl)."""
import contextlib
import io
import json
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api, ctl  # noqa: E402
from kit import Kit  # noqa: E402
import typecheck  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com"}
NO_CALLER = {"PR_WATCH_BACKGROUND": "", "CLAUDE_CODE_SESSION_ID": ""}   # the test's own session names nobody


class Top:
    """What the commands need of the rest of PR Watch (ctl.Top), for a test: the kit's config with one repo, and one
    Claude Code session with a name. loads: how often the config was read."""

    def __init__(self, kit):
        self.kit, self.loads = kit, 0

    def load(self):
        self.loads += 1
        return dict(self.kit.config(), repos=[API])

    def find_repo(self, config, key):
        for repo in config["repos"]:
            if key in (repo["name"], repo["repo"]):
                return repo
        sys.exit(f"pr-watch: unknown repo {key}; known: api")

    def named(self, session_id):
        return {"b1-74": "api-fix-74"}.get(session_id or "", "")


class Commands(unittest.TestCase):

    def setUp(self):
        self.kit = Kit().plug(api)
        self.addCleanup(self.kit.close)
        self.top = Top(self.kit)

    def run_ctl(self, *argv, **environ):
        """(what it printed, what it said on stderr, its exit code: None when it returned)."""
        out, err, code = io.StringIO(), io.StringIO(), None
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err), \
                mock.patch.dict(os.environ, dict(NO_CALLER, **environ)):
            try:
                api.run_ctl(self.kit, self.top, list(argv))
            except SystemExit as stop:
                code = stop.code
        return out.getvalue(), err.getvalue(), code

    def report(self, message, minutes=1):
        record = self.kit.report("watcher", "warning", message, state_dir=self.kit.state_dir)
        self.kit.clock.move(minutes=minutes)
        return record["id"]

    def test_list_shows_the_open_records_newest_first_and_all_every_one(self):
        done, fixed, still = self.report("acknowledged"), self.report("works again"), self.report("still open")
        api.acknowledge(self.kit, self.kit.state_dir, {done})
        self.kit.recovered("watcher", "works again", state_dir=self.kit.state_dir)
        listed = json.loads(self.run_ctl("list", "--json")[0])
        self.assertEqual([record["id"] for record in listed], [still], "neither acknowledged nor working again")
        self.assertEqual(sorted(listed[0]), sorted(ctl.FIELDS), "the stable shape: each field, no other")
        every = json.loads(self.run_ctl("list", "--all", "--json")[0])
        self.assertEqual([record["id"] for record in every], [still, fixed, done], "newest first")
        self.assertEqual(self.run_ctl("list")[0].splitlines()[0], "[warning] watcher: still open")

    def test_none_says_so(self):
        self.assertEqual((self.run_ctl("list")[0], self.run_ctl("list", "--json")[0]), ("no errors\n", "[]\n"))

    def test_ack_acknowledges_the_ids_it_finds_and_prints_how_many(self):
        one, _ = self.report("one"), self.report("two")
        self.assertEqual(self.run_ctl("ack", one, "not-there"), ("1\n", "", None))
        self.assertEqual(self.run_ctl("ack", one)[0], "0\n", "already acknowledged")
        self.assertEqual(self.run_ctl("ack", "--all")[0], "1\n")
        self.assertEqual(api.errors_summary(self.kit.state_dir), {"open": 0, "worst": None})

    def test_report_writes_one_warning_record_by_its_caller_and_prints_its_id(self):
        printed, _, code = self.run_ctl("report", "the review asked twice", "--pr", "acme/api", "74",
                                        "--detail", "2 asks", CLAUDE_CODE_SESSION_ID="b1-74")
        [record] = api.read_errors(self.kit.state_dir)
        self.assertEqual((printed, code), (record["id"] + "\n", None))
        self.assertEqual({key: record[key] for key in ("severity", "source", "message", "detail", "link", "count")},
                         {"severity": "warning", "source": "reported by api-fix-74",
                          "message": "api PR 74: the review asked twice", "detail": "2 asks",
                          "link": "https://github.com/acme/api/pull/74", "count": 1})
        self.assertEqual(self.kit.messages, [], "never a notification by itself")
        again = self.run_ctl("report", "the review asked twice", "--pr", "api", "74", CLAUDE_CODE_SESSION_ID="b1-74")
        self.assertEqual(again[0], printed, "the same text by the same caller counts up the same record")

    def test_a_report_goes_to_the_report_filed_point_with_its_words_and_window(self):
        filed = []
        self.kit.on(ctl.FILED, lambda config, record, text, background: filed.append((record["id"], text, background)))
        self.run_ctl("report", "refused twice", "--pr", "api", "107", PR_WATCH_BACKGROUND="pr-watch-api-107")
        self.run_ctl("report", "from a terminal")
        [first, second] = api.read_errors(self.kit.state_dir)
        self.assertEqual(filed, [(first["id"], "refused twice", "pr-watch-api-107"),
                                 (second["id"], "from a terminal", "")])

    def test_an_unknown_repo_stops_with_the_known_ones_and_writes_nothing(self):
        self.assertEqual(self.run_ctl("report", "x", "--pr", "web", "7")[2], "pr-watch: unknown repo web; known: api")
        self.assertEqual(api.read_errors(self.kit.state_dir), [])

    def test_other_words_get_their_usage_exit_2_and_change_nothing(self):
        one = self.report("one")
        for argv in ([], ["bogus"], ["list", "--bogus"], ["list", "all"], ["ack"], ["ack", "--all", "x"],
                     ["ack", "--json"], ["report"], ["report", "  "], ["report", "a", "b"],
                     ["report", "a", "--pr", "api"], ["report", "a", "--pr", "api", "seven"],
                     ["report", "a", "--detail"], ["report", "a", "--pr", "api", "1", "--pr", "api", "2"]):
            with self.subTest(argv=argv):
                printed, said, code = self.run_ctl(*argv)
                self.assertEqual((printed, code), ("", 2))
                usage = ctl.REPORT_USAGE if argv[:1] == ["report"] else ctl.USAGE
                self.assertEqual(said, usage + "\n")
        self.assertEqual([record["id"] for record in api.read_errors(self.kit.state_dir)], [one])
        self.assertFalse(api.read_errors(self.kit.state_dir)[0]["acknowledged"])

    def test_an_unknown_command_reads_no_config(self):
        self.run_ctl("bogus")
        self.assertEqual(self.top.loads, 0)


class Caller(unittest.TestCase):

    def test_pr_watch_s_session_first_then_the_claude_session_s_name_else_a_terminal(self):
        top = Top(None)
        self.assertEqual(api.caller(top, {"PR_WATCH_BACKGROUND": "pr-watch-api-74", "CLAUDE_CODE_SESSION_ID": "b1-74"}),
                         "pr-watch-api-74")
        self.assertEqual(api.caller(top, {"CLAUDE_CODE_SESSION_ID": "b1-74"}), "api-fix-74")
        self.assertEqual(api.caller(top, {"CLAUDE_CODE_SESSION_ID": "other"}), "a terminal")
        self.assertEqual(api.caller(top, {}), "a terminal")


class Typed(unittest.TestCase):

    def test_each_name_of_the_commands_and_the_page_s_error_is_typed(self):
        from errors import pagestart
        self.assertEqual((typecheck.untyped(ctl), typecheck.untyped(pagestart)), ([], []))

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("errors")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
