"""The updates' contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). That the app's top gives every part of Top:
tests/test_updatetop.py. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from updates import api  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["Top", "app_upstream", "app_version", "apply", "auto", "changelog", "check", "cut_release", "differs", "due",
         "git", "installing_now", "job_named", "look_now", "own_changelog", "quick_check", "read_state", "release_key",
         "remember", "retry", "running", "skill_names", "status", "unfinished", "upstream", "upstream_of", "version"]


class Contract(unittest.TestCase):

    def test_it_gives_these_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual((api.RELOAD_FAILED, api.SKIP_IN_COPY), ("watcher reload FAILED: ",
                                                                 (".DS_Store", "__pycache__", ".git")))

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("updates")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
