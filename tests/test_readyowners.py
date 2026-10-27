"""Who must act on what a ready PR of yours lacks (dashboard/mine.py: ready_owners): the session told while it is on the
PR, else you. The maintainer, 2026-10-19, on #107 whose row said "Your move · 1 failing check" while its fix session
worked: a point a session owns names that session, never "Your move". Pure functions: seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path[:0] = [os.path.join(REPO, "bin"), os.path.join(REPO, "dashboard")]
import mine  # noqa: E402

REBASE_OFF, REBASE_ON = {}, {"auto_rebase": {"on": True}}


def tell(state="telling", name="Fixing #107-web"):
    return {"state": state, "name": name}


class TheOwners(unittest.TestCase):

    def owners(self, thread, solve=None, config=REBASE_OFF, push_on=False):
        return mine.ready_owners(config, "web", thread, solve, push_on)

    def test_fixes_not_pushed_are_the_sessions_under_auto_push_else_yours(self):
        self.assertEqual(self.owners({"tell": tell()}, push_on=True)["pusher"], "Fixing #107")
        self.assertEqual(self.owners({"tell": tell()})["pusher"], "you")
        self.assertEqual(self.owners({}, push_on=True)["pusher"], "you", "nobody to push")

    def test_a_live_fix_session_is_the_fixer_whatever_the_message_said(self):
        """Seen on #109: the session lived, its line said it waited, and the card handed its comments to "you"."""
        held = dict(tell(), told={"status": "held"})
        for thread in ({}, {"tell": tell("stopped")}, {"tell": held}):
            found = mine.ready_owners(REBASE_OFF, "web", thread, None, True, "Fixing #107")
            self.assertEqual((found["fixer"], found["pusher"]), ("Fixing #107", "Fixing #107"), thread)
        self.assertEqual(mine.ready_owners(REBASE_OFF, "web", {}, None, False, None)["fixer"], "you", "no session lives")

    def test_nobody_told_is_you(self):
        self.assertEqual(self.owners({}), {"fixer": "you", "checks": {}, "conflict": "you", "rebase": "you", "pusher": "you"})

    def test_the_session_told_is_the_fixer_of_the_rest(self):
        found = self.owners({"tell": tell()})
        self.assertEqual((found["fixer"], found["conflict"], found["rebase"]), ("Fixing #107",) * 3)

    def test_a_session_that_did_not_get_the_message_is_not_the_fixer(self):
        self.assertEqual(self.owners({"tell": tell("stopped")})["fixer"], "you")

    def test_a_session_that_does_not_run_or_waits_for_you_is_not_on_it(self):
        for status in ("failed", "not delivered", "not reached", "held"):
            told = dict(tell(), told={"status": status})
            self.assertEqual(self.owners({"tell": told})["fixer"], "you", status)
        self.assertEqual(self.owners({"tell": dict(tell(), told={"status": "delivered"})})["fixer"], "Fixing #107")

    def test_auto_fixs_own_session_without_a_name(self):
        self.assertEqual(self.owners({"tell": tell("started", None)})["fixer"], "the session Auto-fix started")

    def test_a_check_goes_to_the_session_on_it(self):
        thread = {"tell": tell(), "owners": {"check:test": {"kind": "on it", "who": "API-7"},
                                              "check:lint": {"kind": "waits", "who": "API-7"}}}
        self.assertEqual(self.owners(thread)["checks"], {"test": "API-7"})

    def test_a_solve_on_the_conflict_names_who_solves(self):
        self.assertEqual(self.owners({"tell": tell()}, {"who": "API-12-web", "at": "x"})["conflict"], "API-12")

    def test_auto_rebase_does_the_rebase(self):
        self.assertEqual(self.owners({}, config=REBASE_ON)["rebase"], "PR Watch")


class OneRow(unittest.TestCase):
    """The maintainer, 2026-10-27, on #201: a conflict Solve handed to a live fix session was two rows ("You" and
    "No session"); it is one piece of work, under the session that has it."""

    def change(self, by="Solve", done=False, closed=None):
        return {"id": f"h-{by}-{done}", "by": by, "done": {"did": "x"} if done else None, "closed": closed}

    def test_a_conflict_solve_handed_is_one_row(self):
        mine_open, other, finished = self.change(), self.change("Ticket"), self.change(done=True)
        solve = {"who": "X", "at": "2026-10-27T11:41:00Z"}
        self.assertEqual(mine.listed_changes([mine_open, other, finished], solve), [other, finished])
        self.assertEqual(mine.listed_changes([mine_open, other, finished], None), [mine_open, other, finished])

    def test_the_conflict_names_the_live_session_over_pr_watchs_own(self):
        solve = {"who": "PR Watch's own session", "at": "t"}
        found = mine.ready_owners(REBASE_OFF, "web", {}, solve, False, "Fixing #201")
        self.assertEqual(found["conflict"], "Fixing #201")
        found = mine.ready_owners(REBASE_OFF, "web", {}, solve, False, None)
        self.assertEqual(found["conflict"], "PR Watch's own session")
        yours = {"who": "ABC-1-web", "at": "t"}
        self.assertEqual(mine.ready_owners(REBASE_OFF, "web", {}, yours, False, "Fixing #201")["conflict"], "ABC-1",
                         "a Solve to your own session stays with it")


if __name__ == "__main__":
    unittest.main()
