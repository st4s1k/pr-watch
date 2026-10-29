"""The statefolder plugin alone: a path the table does not list is named, every rule has an owner that is there and a
known lifetime, the known leaks only shrink, and a sandbox that leaves an unlisted path fails at close."""
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from statefolder import api  # noqa: E402
import sandbox  # noqa: E402

KNOWN_LEAKS = {"dashboard.out", "pr-watchd.out", "watcher-stuck-*.txt", "backups/*", "checkouts/*", "gh-etags/*",
               "launch-settings/*", "chats/*", "newticket/*", "devgrants/*", "sessionmodes/*", "refs-reads/*",
               "self-review/*", "runs/*", "tickets/*", "claims/*", "exports/*", "channels/*", "skill-edits/*"}


def plant(root, *relpaths):
    for rel in relpaths:
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        open(path, "w").close()


class Table(unittest.TestCase):
    def test_a_path_the_table_does_not_list_is_named(self):
        state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, state, True)
        plant(state, "config.json", "actions.log", "background/review-api-1/status.log", "nobody.json",
              "nosuch/actions.log", "nosuch/a.json.lock", "a.json.lock", "background/queue.json.lock")
        self.assertEqual(["nobody.json", "nosuch/a.json.lock", "nosuch/actions.log"], api.unlisted(state))

    def test_every_rule_has_an_owner_that_is_there_and_a_known_lifetime(self):
        patterns = [pattern for pattern, _owner, _lifetime in api.TABLE]
        self.assertEqual([], sorted({p for p in patterns if patterns.count(p) > 1}), "a pattern twice")
        for pattern, owner, lifetime in api.TABLE:
            self.assertTrue(os.path.exists(os.path.join(REPO, owner)), f"{pattern}: no owner {owner}")
            self.assertIn(lifetime, api.LIFETIMES, pattern)

    def test_the_known_leaks_only_shrink(self):
        leaks = {pattern for pattern, _owner, lifetime in api.TABLE if lifetime == "unbounded"}
        self.assertEqual(set(), leaks - KNOWN_LEAKS, "a new path must name a real end, not 'unbounded'")


class SandboxClose(unittest.TestCase):
    def test_a_sandbox_that_leaves_an_unlisted_path_fails_and_names_it(self):
        box = sandbox.Sandbox()
        self.addCleanup(box.close)
        plant(box.state, "nobody.json")
        with self.assertRaisesRegex(AssertionError, "nobody.json"):
            box.close()
        self.assertFalse(os.path.exists(box.home), "the sandbox is gone even then")

    def test_an_installed_sandbox_leaves_only_listed_paths(self):
        box = sandbox.Sandbox()
        self.addCleanup(box.close)
        box.install()
        box.close()


if __name__ == "__main__":
    unittest.main()
