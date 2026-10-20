"""Your claims on tickets (claims.py, through api.py): kept in <state_dir>/tickets/claims.json with who and when, the
first claim stays, unclaim lets it go; PR Watch's own session on a claimed ticket, or on a subtask of a claimed
story, keeps neither its step nor its question (Claimed) until you let it go. A temporary state folder; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import api, claims, read  # noqa: E402

T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)


class Claims(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-claims-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_a_claim_is_kept_with_who_and_when_and_the_first_stays(self):
        self.assertEqual(api.claim(self.state, "ABC-7", "a terminal", T0),
                         (True, {"by": "a terminal", "at": "2026-10-09T14:41:00Z"}))
        self.assertEqual(api.claim(self.state, "ABC-7", "ticket-board", T0 + timedelta(minutes=5)),
                         (False, {"by": "a terminal", "at": "2026-10-09T14:41:00Z"}), "the first claim stays")
        self.assertEqual(files.read_json(os.path.join(self.state, "tickets", "claims.json")),
                         {"ABC-7": {"by": "a terminal", "at": "2026-10-09T14:41:00Z"}})

    def test_unclaim_lets_it_go_and_says_when_there_was_none(self):
        api.claim(self.state, "ABC-7", "a terminal", T0)
        api.claim(self.state, "ABC-8", "a terminal", T0)
        self.assertEqual(api.unclaim(self.state, "ABC-7"), {"by": "a terminal", "at": "2026-10-09T14:41:00Z"})
        self.assertIsNone(api.unclaim(self.state, "ABC-7"))
        self.assertEqual(list(claims.kept(self.state)), ["ABC-8"], "the other claim stays")

    def test_a_key_that_is_no_jira_key_is_refused(self):
        for key in ("abc-7", "ABC-0", "../ABC-7", ""):
            with self.assertRaises(ValueError, msg=key):
                api.claim(self.state, key, "a terminal", T0)
            with self.assertRaises(ValueError, msg=key):
                api.unclaim(self.state, key)
        self.assertFalse(os.path.exists(os.path.join(self.state, "tickets")), "nothing kept")

    def test_its_own_session_on_a_claimed_ticket_stops_before_its_next_step(self):
        api.step(self.state, "ABC-7", "plan", T0)
        api.claim(self.state, "ABC-7", "API-205-export", T0)
        for said in (lambda: api.step(self.state, "ABC-7", "build", T0), lambda: api.ask(self.state, "ABC-7", "Which?", T0)):
            with self.assertRaises(api.Claimed) as raised:
                said()
            self.assertEqual((raised.exception.key, raised.exception.claim["by"]), ("ABC-7", "API-205-export"))
        kept = api.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept.get("question")), ("plan", None), "neither the step nor the question kept")
        api.step(self.state, "ABC-8", "read", T0)
        self.assertEqual(api.work(self.state, "ABC-8")["step"], "read", "another ticket goes on")
        api.unclaim(self.state, "ABC-7")
        self.assertEqual(api.step(self.state, "ABC-7", "planned", T0)["step"], "planned", "let go: it may go on")

    def test_a_storys_claim_stops_its_session_on_a_subtask_and_names_the_story(self):
        files.write_json(read.path(self.state), {"rows": [
            {"key": "ABC-7", "subtask": True, "parent": {"key": "ABC-1", "title": "Payouts"}},
            {"key": "ABC-1", "subtask": False, "parent": {"key": "EPIC-1", "title": "Money"}}]})
        api.claim(self.state, "ABC-1", "a terminal", T0)
        with self.assertRaises(api.Claimed) as raised:
            api.step(self.state, "ABC-7", "build", T0)
        self.assertEqual(raised.exception.key, "ABC-1", "the story claimed")
        api.unclaim(self.state, "ABC-1")
        api.claim(self.state, "EPIC-1", "a terminal", T0)
        self.assertEqual(api.step(self.state, "ABC-1", "read", T0)["step"], "read", "an epic is no story")

    def test_a_wrong_step_on_a_claimed_ticket_still_says_the_step_is_wrong(self):
        api.claim(self.state, "ABC-7", "a terminal", T0)
        with self.assertRaises(ValueError):
            api.step(self.state, "ABC-7", "review", T0)


if __name__ == "__main__":
    unittest.main()
