"""The check steps' contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import inspect
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from checksteps import api  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["acted", "advance", "begin", "changed", "jira_done", "read_words", "register", "shown"]


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if inspect.isfunction(value) and not name.startswith("_")),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("checksteps")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
