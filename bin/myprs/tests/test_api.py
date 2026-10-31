"""My PRs' contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from myprs import api  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["Top", "auto_fix_enabled", "auto_fix_on", "auto_fix_switch", "auto_fixes", "base_tips", "behind_main",
         "changed_words", "check_criteria", "compare_wanted", "compared", "criteria_fields", "criteria_gaps",
         "criteria_label", "criteria_lines", "criteria_record", "decision_fields", "drop_auto_fixes", "fetch_starts", "is_text", "keep_compare",
         "kept_code", "known_auto_fixes", "lacks", "last_id", "mark_critical", "meet_auto_fixes", "missing_checks",
         "put_auto_fix", "reads_ticket", "ready", "refs_changes", "refs_commands", "refs_fields", "refs_marked", "refs_repos",
         "refs_say", "refs_spent", "refs_unqueued", "refs_words", "set_verdict", "text_instead", "text_lines", "text_refusal",
         "ticket_changes", "ticket_fields", "ticket_marked", "ticket_prints", "ticket_snapshot", "ticket_spent",
         "ticket_unqueued", "ticket_words", "title_fields"]


class Contract(unittest.TestCase):

    def test_it_gives_these_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual(api.TEXT_ONLY, "textOnly", "the key a queue entry, a session's record and self-start keep")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("myprs")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
