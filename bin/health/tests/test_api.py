"""Health's contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from health import api  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["claude_dir", "failing", "failure_line", "files_of", "is_review", "label", "live", "messaging", "named", "newest", "of_pid",
         "once", "reached_hosts", "ready", "recovery_lines", "sessions", "setup_line", "transcript"]


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual((api.TMUX_PREFIX, type(api.PROBE_SECONDS)), ("pr-watch-", float))

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("health")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
