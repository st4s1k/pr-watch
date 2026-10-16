"""pr-watch-ctl.sh switches <repo> <pr> [--json] (bin/prswitches.py): one PR's switches, for a session or a script,
each in plain words with the PR's own value and the Enable switch behind it; and the My PRs line of status. A
ticket-workflow session (2026-10-13) must know whether PR Watch rebases, pushes and merges a PR before it acts
on its own. No sandbox: temporary folders, GitHub's answer given."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import datetime

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import prswitches  # noqa: E402
from core import files  # noqa: E402

MORNING, NIGHT = datetime(2026, 10, 13, 10, 0), datetime(2026, 10, 13, 22, 0)   # local time


def github_says(state="OPEN", login="me"):
    """A read of GitHub that answers the PR's state and author."""
    def read(host, *args):
        return {"state": state, "author": {"login": login}}
    return read


class Switches(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": self.tmp, "auto_review": {"mine": {"on": True}}, "auto_fix": {"on": True},
                       "auto_push": {"on": True}, "auto_merge": {"on": True, "method": "squash"},
                       "auto_rebase": {"on": True}, "working_hours": {"on": True, "from": "08:00", "to": "20:00"},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]}
        self.own(fix=True)

    def own(self, fix=None, push=None):
        """The PR's own Auto-fix and Auto-push, as the cards keep them."""
        if fix is not None:
            files.write_json(os.path.join(self.tmp, "autofix.json"), {"met": True, "api#12": fix})
        if push is False:
            files.write_json(os.path.join(self.tmp, "fixpush.json"), {"api#12": {"stay": True}})

    def lines(self, now=MORNING):
        return prswitches.lines(prswitches.read(self.config, "api", 12, now))

    def test_each_switch_in_plain_words(self):
        self.assertEqual(self.lines(), ["Auto-review on", "Auto-fix on", "Auto-push on", "Auto-merge on (squash)",
                                        "Auto-rebase on (all repos) · 08:00–20:00, inside now"])

    def test_each_switch_off(self):
        self.config.update(auto_review={"mine": {"on": False}}, auto_merge={"on": False}, auto_rebase={"on": False})
        self.own(fix=False, push=False)
        self.assertEqual(self.lines(), ["Auto-review off", "Auto-fix off", "Auto-push off", "Auto-merge off",
                                        "Auto-rebase off (all repos)"])

    def test_a_pr_not_seen_yet_has_its_auto_fix_off(self):
        os.remove(os.path.join(self.tmp, "autofix.json"))
        self.assertEqual(self.lines()[1], "Auto-fix off")

    def test_the_merge_method_and_the_hours_as_set(self):
        self.config["auto_merge"]["method"] = "rebase"
        self.assertEqual(self.lines(NIGHT)[3:], ["Auto-merge on (rebase)",
                                                 "Auto-rebase on (all repos) · 08:00–20:00, outside now"])
        self.config["working_hours"]["on"] = False
        self.assertEqual(self.lines(NIGHT)[4], "Auto-rebase on (all repos) · always")

    def test_a_switch_held_by_its_enable_switch_says_so(self):
        self.config["auto_push"]["on"] = False
        self.assertEqual(self.lines()[2], "Auto-push on, but Enable Auto-push is off")
        self.config["auto_fix"]["on"] = False
        self.assertEqual(self.lines()[1:3], ["Auto-fix on, but Enable Auto-fix is off",
                                             "Auto-push on, but Enable Auto-push is off"])
        self.config["auto_push"]["on"] = True
        self.assertEqual(self.lines()[2], "Auto-push on, but Enable Auto-fix is off")

    def test_json_keys(self):
        self.config["auto_push"]["on"] = False
        shown = prswitches.read(self.config, "api", 12, MORNING)
        self.assertEqual(list(shown), ["repo", "pr", "auto_review", "auto_fix", "auto_push", "auto_merge",
                                       "auto_rebase"])
        self.assertEqual(shown["auto_push"], {"on": True, "held_by": "Enable Auto-push", "active": False,
                                              "words": "Auto-push on, but Enable Auto-push is off"})
        self.assertEqual(shown["auto_merge"]["method"], "squash")
        self.assertEqual(shown["auto_rebase"]["hours"], {"window": "08:00–20:00", "inside": True})
        self.assertIs(shown["auto_fix"]["active"], True)

    def run_main(self, args, read):
        out = io.StringIO()
        with redirect_stdout(out):
            code = prswitches.main(args, self.config, read, MORNING)
        return code, out.getvalue()

    def test_the_command_prints_a_line_each_or_one_object(self):
        code, said = self.run_main(["api", "12"], github_says())
        self.assertEqual((code, said.splitlines()), (0, self.lines()))
        code, said = self.run_main(["api", "12", "--json"], github_says())
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(said)["auto_fix"]["on"], True)

    def test_a_pr_not_yours_is_refused(self):
        code, said = self.run_main(["api", "12"], github_says(login="someone"))
        self.assertEqual(code, 1)
        self.assertEqual(said, "api #12 is not yours (by someone): My PRs' switches are on your own PRs only\n")

    def test_a_pr_not_open_or_not_read_is_refused(self):
        self.assertEqual(self.run_main(["api", "12"], github_says(state="MERGED")),
                         (1, "api #12 is merged: My PRs' switches are on open PRs only\n"))

        def offline(host, *args):
            raise RuntimeError("could not connect")
        self.assertEqual(self.run_main(["api", "12"], offline), (1, "api #12 not read: could not connect\n"))

    def test_an_unknown_repo_is_refused(self):
        with self.assertRaises(SystemExit) as stop:
            self.run_main(["web", "12"], github_says())
        self.assertIn("unknown repo web", str(stop.exception.code))

    def test_status_names_the_enable_switches(self):
        self.config["auto_push"]["on"] = False
        self.assertEqual(prswitches.status_line(self.config),
                         "My PRs: Auto-fix on · Auto-push off · Auto-merge on · Auto-rebase on")


if __name__ == "__main__":
    unittest.main()
