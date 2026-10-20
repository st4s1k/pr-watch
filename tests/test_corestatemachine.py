"""The state machine's helper in core (bin/core/statemachine.py): a table of moves, the door that keeps each part's
state with a version and logs one line per move (log-only: a move with no row is logged "would refuse" and still
kept), the same door enforced (a move with no row is refused, logged and not kept), a flag (a word said in some states
that keeps the state and counts a version), and the table read as moves and states. Seconds."""
import os
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files, statemachine  # noqa: E402
from core.statemachine import Row, Table  # noqa: E402

TABLE = Table("job", [Row((None,), "read", ("check",), ""), Row(("read",), "build", ("session",), "Build it"),
                      Row(("build",), "test", ("session", "check"), "")],
              {"read": ("a session", "session"), "build": ("you", "you"), "test": ("the app", "app")},
              flags={"ask": ("read", "build"), "unask": (None, "read")})


class Door(unittest.TestCase):

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.dir = folder.name
        self.path = os.path.join(self.dir, "states.json")

    def move(self, to, by, key="ABC-1", **kwargs):
        return statemachine.move(self.dir, self.path, TABLE, key, to, by, **kwargs)

    def lines(self):
        try:
            with open(os.path.join(self.dir, statemachine.LOG)) as source:
                return source.read().splitlines()
        except OSError:
            return []

    def test_a_move_with_a_row_logs_one_line(self):
        self.assertEqual(self.move("read", "check")["version"], 1)
        said = self.move("build", "session")
        self.assertEqual((said["from"], said["to"], said["version"], said["refused"]), ("read", "build", 2, False))
        self.assertEqual(files.read_json(self.path)["job"]["ABC-1"]["state"], "build")
        lines = self.lines()
        self.assertEqual(len(lines), 2)
        self.assertTrue(lines[1].endswith("job ABC-1: read → build by session v2"), lines[1])

    def test_a_move_with_no_row_is_logged_would_refuse_and_kept(self):
        self.move("read", "check")
        self.move("build", "session")
        said = self.move("read", "session")
        self.assertTrue(said["refused"])
        self.assertEqual(files.read_json(self.path)["job"]["ABC-1"]["state"], "read")   # log-only: kept anyway
        self.assertIn("would refuse job ABC-1: build → read by session v3 · no row from build to read",
                      self.lines()[-1])

    def test_an_enforced_move_with_no_row_is_refused_logged_and_not_kept(self):
        self.move("read", "check")
        said = self.move("test", "session", enforce=True)
        self.assertEqual((said["refused"], said["version"]), (True, 1))
        kept = files.read_json(self.path)["job"]["ABC-1"]
        self.assertEqual((kept["state"], kept["version"]), ("read", 1))
        self.assertTrue(self.lines()[-1].endswith("refused job ABC-1: read → test by session v1 · no row from read to test"),
                        self.lines()[-1])
        self.assertEqual(self.move("build", "session", enforce=True)["version"], 2, "a move with a row is kept")

    def test_a_flag_in_its_states_keeps_the_state_and_counts_one_version(self):
        self.move("read", "check")
        said = statemachine.flag(self.dir, self.path, TABLE, "ABC-1", "ask", "session")
        self.assertEqual(said, {"state": "read", "version": 2, "refused": False})
        kept = files.read_json(self.path)["job"]["ABC-1"]
        self.assertEqual((kept["state"], kept["version"]), ("read", 2))
        self.assertTrue(self.lines()[-1].endswith("job ABC-1: ask in read by session v2"), self.lines()[-1])
        self.assertFalse(statemachine.flag(self.dir, self.path, TABLE, "ABC-9", "unask", "session")["refused"],
                         "None: no state yet")

    def test_a_flag_in_another_state_is_refused_and_writes_nothing(self):
        self.move("read", "check")
        self.move("build", "session")
        self.move("test", "session")
        before = files.read_json(self.path)
        said = statemachine.flag(self.dir, self.path, TABLE, "ABC-1", "ask", "session")
        self.assertEqual(said, {"state": "test", "version": 3, "refused": True})
        self.assertEqual(files.read_json(self.path), before)
        self.assertTrue(self.lines()[-1].endswith("refused job ABC-1: ask in test by session v3"), self.lines()[-1])
        self.assertTrue(statemachine.flag(self.dir, self.path, TABLE, "ABC-1", "nothing", "session")["refused"])

    def test_version_is_0_before_any_move(self):
        self.assertEqual(statemachine.version(self.path, TABLE, "ABC-1"), 0)
        self.move("read", "check")
        self.assertEqual(statemachine.version(self.path, TABLE, "ABC-1"), 1)

    def test_the_same_state_twice_changes_nothing(self):
        self.move("read", "check")
        said = self.move("read", "check")
        self.assertEqual(said["version"], 1)
        self.assertFalse(said["refused"])
        self.assertEqual(len(self.lines()), 1)

    def test_a_stale_version_is_logged_would_refuse(self):
        self.move("read", "check")
        self.move("build", "session")
        said = self.move("test", "session", version=1)
        self.assertTrue(said["refused"])
        self.assertIn("would refuse", self.lines()[-1])
        self.assertTrue(self.lines()[-1].endswith("· read v1, now v2"), self.lines()[-1])

    def test_check_may_send_what_a_session_sends(self):
        self.assertIsNotNone(statemachine.allowed(TABLE, "build", "test", "check"))
        self.assertIsNone(statemachine.allowed(TABLE, "read", "build", "you"))


class Reading(unittest.TestCase):

    def test_moves_are_one_per_pair_and_states_include_those_with_only_an_owner(self):
        table = Table("t", [Row((None, "a"), "b", ("app",), "go"), Row(("a",), "b", ("you",), "again"),
                            Row(("b",), "b")], {"c": ("you", "you")})
        self.assertEqual(statemachine.moves(table), [(None, "b", "go"), ("a", "b", "go")])
        self.assertEqual(statemachine.states(table), ["a", "b", "c"])
        self.assertEqual(statemachine.label(table, "a"), "A")

    def test_forget_drops_the_state_and_keeps_the_version(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = os.path.join(folder.name, "states.json")
        statemachine.move(folder.name, path, TABLE, "ABC-1", "read", "check")
        statemachine.move(folder.name, path, TABLE, "ABC-2", "read", "check")
        statemachine.forget(path, TABLE, "ABC-1")
        kept = files.read_json(path)["job"]
        self.assertEqual((kept["ABC-1"].get("state"), kept["ABC-1"]["version"]), (None, 1))
        self.assertEqual(kept["ABC-2"]["state"], "read")
        self.assertEqual(statemachine.move(folder.name, path, TABLE, "ABC-1", "read", "check")["version"], 2)


if __name__ == "__main__":
    unittest.main()
