"""A stopped pass's lock taken off its PR (bin/stoppedlock.py): every lock of ours comes off, and our approval goes
back only for a stopped pass's own lock. No sandbox: GitHub's calls patched."""
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import prwatch  # noqa: E402
import stoppedlock  # noqa: E402

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "octo"}
RUNNING, FINISHED = "**Reviewing** · step 3 of 6", "**Reviewed** 2150000 · finished 10:05 UTC"


def lock(number, body):
    return {"id": number, "user": {"login": "octo"}, "state": "CHANGES_REQUESTED", "body": body}


class TakeOff(unittest.TestCase):

    def put_back_for(self, *locks):
        """take_off over these locks of ours: the lock whose dropped approval it asks to put back (None: none)."""
        with mock.patch.object(prwatch, "login_problem", return_value=None), \
                mock.patch.object(prwatch, "gh", return_value=list(locks)), \
                mock.patch.object(prwatch, "dismiss_reviews", return_value=[]) as dismissed, \
                mock.patch.object(stoppedlock.passapproval, "after_lock_off", return_value="") as put_back:
            self.assertEqual(stoppedlock.take_off({"state_dir": "unused"}, API, 215, "stopped"), ("", ""))
        self.assertEqual(dismissed.call_args.args[2], list(locks), "every lock of ours comes off")
        return put_back.call_args.args[3]

    def test_a_stopped_pass_s_own_lock_puts_back_the_approval_it_dropped(self):
        self.assertEqual(self.put_back_for(lock(1, FINISHED), lock(2, RUNNING)), 2)

    def test_a_finished_lock_an_end_pass_left_puts_back_nothing(self):
        """The review of this fix: an ended pass whose end could not take its lock off, its findings standing
        (--verdict request). A Stop of a later session takes that lock off, and the approval must stay gone."""
        self.assertIsNone(self.put_back_for(lock(1, FINISHED)))

    def test_no_lock_puts_back_nothing(self):
        self.assertIsNone(self.put_back_for())


if __name__ == "__main__":
    unittest.main()
