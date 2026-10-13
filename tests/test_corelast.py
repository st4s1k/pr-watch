"""The last adapters in core (ARCHITECTURE.md, "Core"): GitHub's kept reads, calls side by side, a check's state in
one word, the review GitHub counts, what a session's own log says and the session that runs a command. Each is in
bin/core/ with no old name left, types its functions, and pyright finds no fault in it (tests/typecheck.py: on this
Mac only). That each imports only core: tests/test_layers.py. Seconds."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
from core import caller, checkstate, ghreads, reviewdecision, sessionfile, sidebyside  # noqa: E402
import typecheck  # noqa: E402

MOVED = (caller, checkstate, ghreads, reviewdecision, sessionfile, sidebyside)


class TheLastAdapters(unittest.TestCase):
    """Item "Move-out: core takes the last adapters"."""

    def test_they_live_in_core_and_no_old_name_is_left(self):
        for name in [module.__name__.split(".")[-1] for module in MOVED] + ["filelock"]:
            self.assertFalse(os.path.exists(os.path.join(REPO, "bin", name + ".py")), f"bin/{name}.py is left")

    def test_each_function_has_its_types(self):
        for module in MOVED:
            own = [name for name in typecheck.untyped(module) if getattr(module, name).__module__ == module.__name__]
            self.assertEqual(own, [], module.__name__)

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_them(self):
        code, said = typecheck.check("core", [module.__name__.split(".")[-1] for module in MOVED])
        self.assertEqual(code, 0, said)


class CheckState(unittest.TestCase):
    """A check's state in one word, the same for a PR's checks and main's own CI: no test read it alone before."""

    def test_a_check_run_as_graphql_or_rest_and_a_commit_status(self):
        for item, word in (({"status": "COMPLETED", "conclusion": "SUCCESS"}, "green"),
                           ({"status": "completed", "conclusion": "skipped"}, "green"),
                           ({"status": "completed", "conclusion": "neutral"}, "green"),
                           ({"status": "COMPLETED", "conclusion": "FAILURE"}, "red"),
                           ({"status": "completed", "conclusion": None}, "red"),
                           ({"status": "IN_PROGRESS", "conclusion": None}, "running"),
                           ({"status": "queued"}, "running"),
                           ({"context": "ci/build", "state": "SUCCESS"}, "green"),
                           ({"context": "ci/build", "state": "PENDING"}, "running"),
                           ({"context": "ci/build", "state": "EXPECTED"}, "running"),
                           ({"context": "ci/build", "state": "ERROR"}, "red")):
            self.assertEqual(checkstate.of(item), word, item)


if __name__ == "__main__":
    unittest.main()
