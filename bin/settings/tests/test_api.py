"""Settings' contract (api.py): what it gives, each name typed, and pyright finds no fault in its modules
(tests/typecheck.py: on this Mac only, skipped where pyright is not). Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from settings import api  # noqa: E402
from kit import Kit  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["SaveParts", "anyone_on", "auto_off", "broken", "change_text", "config_broken", "config_changes",
         "config_path", "expand", "flip", "hhmm", "hours_moved", "hours_of", "hours_on", "last_good", "load",
         "move_switches", "one_of", "page_name", "pr_settings", "read_raw", "register", "repo_entry", "reread",
         "review_rules", "rules_table", "save_config", "settings_or_defaults", "switch_name", "switch_on", "switch_row",
         "switch_words", "switches_moved", "validate", "working_hours"]


class Contract(unittest.TestCase):

    def test_it_gives_these_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))
                                and getattr(value, "__module__", "").startswith("settings.")),   # not core's Host
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual(api.SaveParts._fields, ("rules", "auto_review", "branch", "github"),
                         "what Save's check takes of the other parts, in this order (bin/setup.py gives them)")

    def test_it_hooks_the_routes_point_only(self):
        kit = Kit().plug(api)
        self.addCleanup(kit.close)
        self.assertEqual(sorted(kit.routes()), [("POST", "/api/rules/check")])
        self.assertEqual(kit.settings(), {}, "its keys are config.json's own: it fills the others' blocks in")
        self.assertEqual([len(kit.hooked(point)) for point in ("check", "pr.changed", "card.parts", "errors.held",
                                                               "save.compare", "save.done")],
                         [0, 0, 0, 0, 0, 0], "Save fires its two points: the features hook them")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("settings")
        self.assertEqual(code, 0, said)


if __name__ == "__main__":
    unittest.main()
