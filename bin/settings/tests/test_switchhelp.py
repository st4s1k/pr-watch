"""The one switch table (bin/settings/switchhelp.py): every switch has one name and one row, its words say what on
gives, what off means and its default, the default read from config.json's defaults; no name or help text is written
anywhere else. Plain functions: seconds. The page carrying them and every switch having its circle:
tests/test_switchhelp.py."""
import os
import re
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from settings import api, defaults, switches, switchhelp  # noqa: E402

IDS = ["auto_review", "notifications", "working_hours", "auto_rebase", "mine_review", "auto_fix", "auto_push",
       "auto_merge", "repo_auto_review", "pr_auto_fix", "pr_auto_push",   # Auto-rebase has no switch per repo
       "ticket_plan", "ticket_build", "ticket_full", "ticket_card_full",   # My tickets' flow (bin/tickets/flow.py)
       "ask_reviewers", "finish_in_jira", "post_every_reply", "ask_again", "solve_conflicts",   # the Automation tab's
       "auto_approve", "suggest_conflicts", "investigate_checks"]   # other rows
RETIRED = ("Enable Auto-fix", "Enable Auto-push", "Rebase when main moves", "Merge when approved",
           "Investigate failing checks", "Look into checks", "My PRs Auto review", "Auto review for My PRs",
           "Push the fixes", "Auto-rebase my PRs", "Auto-review my PRs")   # names a switch had before the table
RETIRED_ANYWHERE = ("Suggest how to resolve conflicts", "Approve when nothing is outstanding")   # long enough to be
# found in the middle of a sentence too
SOURCE = re.compile(r"\.(py|js|html|sh|swift|css)$")
SKIPPED = ("tests", "node_modules", "vendor", "__pycache__")


class Words(unittest.TestCase):
    def test_every_switch_says_what_on_gives_what_off_means_and_its_default(self):
        words = api.switch_words()
        self.assertEqual(list(words), IDS)
        for key, row in words.items():
            with self.subTest(switch=key):
                self.assertTrue(row["name"].strip())
                self.assertRegex(row["on"], r"^[A-Z].{20,}\.$")
                self.assertRegex(row["off"], r"^[A-Z].{10,}\.$")
                self.assertIn(row["default"], (True, False))

    def test_the_default_is_the_config_s_or_the_switch_s_own(self):
        found = {key: row["default"] for key, row in api.switch_words().items()}
        self.assertEqual(found, {"auto_review": True, "notifications": True, "working_hours": False,
                                 "auto_rebase": False, "mine_review": True, "auto_fix": True, "auto_push": True,
                                 "auto_merge": False, "repo_auto_review": True, "pr_auto_fix": False,
                                 "pr_auto_push": False, "ticket_plan": False, "ticket_build": False,
                                 "ticket_full": False, "ticket_card_full": False, "ask_reviewers": True,
                                 "finish_in_jira": True, "post_every_reply": True, "ask_again": True,
                                 "solve_conflicts": True, "auto_approve": False, "suggest_conflicts": True,
                                 "investigate_checks": True})

    def test_a_changed_default_changes_the_words(self):
        with mock.patch.dict(defaults.DEFAULTS, notifications={"on": False}), \
                mock.patch.dict(defaults.AUTO_DEFAULTS, on=False):
            words = api.switch_words()
        self.assertIs(words["notifications"]["default"], False)
        self.assertIs(words["auto_review"]["default"], False)


def read(path):
    with open(path, encoding="utf-8") as source:
        return source.read()


def shipped():
    """{path: text} of the shipped sources (bin/, dashboard/, app/ and the scripts at the top): not the tests, not the
    table itself, not the setup page (it keeps its own first-run switch texts, before the table is served)."""
    paths = [os.path.join(REPO, name) for name in os.listdir(REPO) if name.endswith(".sh")]
    for top in ("bin", "dashboard", "app"):
        for root, folders, names in os.walk(os.path.join(REPO, top)):
            folders[:] = [name for name in folders if name not in SKIPPED]
            paths += [os.path.join(root, name) for name in names if SOURCE.search(name) and name != "setup.html"]
    table = os.path.join(REPO, "bin", "settings", "switchhelp.py")
    return {os.path.relpath(path, REPO): read(path) for path in paths if path != table}


class OneTable(unittest.TestCase):
    def test_every_switch_key_has_one_row(self):
        ids = [row.id for row in switchhelp.SWITCHES]
        self.assertEqual(ids, IDS)
        self.assertEqual(len(set(ids)), len(ids))
        for action, (table_id, _) in switches.SWITCHES.items():
            self.assertEqual(ids.count(table_id), 1, action)
        for action, table_id in switches.PAGE_NAMES.items():
            self.assertEqual(ids.count(table_id), 1, action)
        with open(os.path.join(REPO, "dashboard", "ui", "automation", "automation.js"), encoding="utf-8") as source:
            listed = re.search(r"const IDS = \[(.*?)\]", source.read(), re.S).group(1)
        automation = re.findall(r'"(\w+)"', listed)
        self.assertEqual(len(automation), 17)
        for table_id in automation:
            self.assertEqual(ids.count(table_id), 1, table_id)
            self.assertTrue(switchhelp.row(table_id).key, f"{table_id}: the Automation tab turns a config key")

    def test_a_switch_has_the_name_the_card_shows_and_the_step_it_belongs_to(self):
        names = {row.id: (row.name, row.step) for row in switchhelp.SWITCHES}
        self.assertEqual(names["auto_fix"], ("Auto-fix", "Fix"))
        self.assertEqual(names["auto_push"], ("Auto-push", "Push"))
        self.assertEqual(names["auto_merge"], ("Auto-merge", "Merge"))
        self.assertEqual(names["mine_review"], ("Private review", "Review"))
        self.assertEqual(names["auto_rebase"], ("Auto-rebase", ""))
        self.assertEqual(names["ticket_plan"], ("Plan by itself", "Plan"))
        self.assertEqual(switchhelp.name("investigate_checks"), "Look into failing checks")

    def test_the_words_carry_the_whole_row(self):
        row = api.switch_words()["auto_fix"]
        self.assertEqual(sorted(row), ["default", "key", "name", "off", "on", "short", "step"])
        self.assertEqual((row["key"], row["step"], row["name"]), ("auto_fix.on", "Fix", "Auto-fix"))

    def test_no_name_or_help_outside_the_table(self):
        sources = shipped()
        self.assertIn("bin/prswitches.py", sources)
        self.assertNotIn("bin/settings/switchhelp.py", sources)
        for row in switchhelp.SWITCHES:
            for part in (row.short, row.on, row.off):
                if len(part) < 20:
                    continue
                for path, text in sources.items():
                    with self.subTest(switch=row.id, path=path):
                        self.assertNotIn(part, text, f"{row.id}'s words are written in {path}, not only in the table")
        for old in RETIRED_ANYWHERE:
            for path, text in sources.items():
                with self.subTest(retired=old, path=path):
                    self.assertNotIn(old, text, f"{old}: a name the table replaced, in {path}")
        for old in RETIRED:
            quoted = re.compile(r"[\"'`>]" + re.escape(old))
            for path, text in sources.items():
                with self.subTest(retired=old, path=path):
                    self.assertIsNone(quoted.search(text), f"{old}: a name the table replaced, in {path}")


if __name__ == "__main__":
    unittest.main()
