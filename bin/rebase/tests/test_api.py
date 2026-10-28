"""The rebase feature's contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from rebase import api  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["busy", "clone_holding", "committer", "conflict_card", "conflict_drop", "conflict_folder", "conflict_pass", "conflict_solved",
         "conflict_start", "default_branch", "fix_pushed", "holds_merges",
         "line_map", "local_folder", "local_problem", "local_tip", "now_state", "on", "press", "range_diff",
         "result_card", "results", "run_now", "run_repo", "same_patches", "session_line", "stack_moved", "turn",
         "waits_on"]


class Contract(unittest.TestCase):

    def test_it_gives_these_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")

    def test_it_offers_rebase_done(self):
        self.assertEqual(sorted(api.POINTS), ["rebase.done"])

    def test_it_hooks_no_point(self):
        """The top calls what it gives (bin/minesteps.py, bin/rebasenow.py, the dashboard): no register(host)."""
        self.assertFalse(hasattr(api, "register"))

    def test_the_run_of_a_press_starts_the_script_at_its_old_path(self):
        """A press starts bin/rebasenow.py, whose command line stays as it was (the tests run it too)."""
        from rebase import now
        self.assertEqual(now.ENTRY, os.path.join(REPO, "bin", "rebasenow.py"))
        self.assertTrue(os.path.isfile(now.ENTRY))

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("rebase")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
