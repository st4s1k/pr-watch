"""Review now presses keep the order the page sent them in (dashboard/reviewpress.py Turn): a press that reaches the
server before the one the page sent first still goes in line after it; a press whose earlier one never comes goes
on after a short wait. No sandbox: the class alone."""
import os
import sys
import threading
import time
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import reviewpress  # noqa: E402


class PressOrder(unittest.TestCase):
    def test_a_press_that_arrives_first_but_was_sent_second_gets_the_later_turn(self):
        """The page sent 209 (press 1) and then 215 (press 2) within 25 ms; 215's request reached the server first
        (an open connection beats a new one), and went in line first: "api #209 is 2nd in the queue"."""
        taken = {}
        second = threading.Thread(target=lambda: taken.update(second=reviewpress.Turn("page-a", 2).number))
        second.start()
        time.sleep(0.2)                                   # 215 is here and waits for 209
        self.assertNotIn("second", taken)
        taken["first"] = reviewpress.Turn("page-a", 1).number
        second.join(5)
        self.assertLess(taken["first"], taken["second"])

    def test_a_press_whose_earlier_one_never_comes_goes_on_after_the_grace(self):
        """The page's first request was lost: the second is not held longer than the grace."""
        started = time.monotonic()
        reviewpress.Turn("page-b", 2)
        self.assertLess(time.monotonic() - started, reviewpress.Turn.GRACE + 1)

    def test_a_press_with_no_page_takes_the_next_turn_at_once(self):
        """`pr-watch-ctl.sh` and old pages send no press number."""
        started = time.monotonic()
        first, second = reviewpress.Turn(), reviewpress.Turn()
        self.assertLess(first.number, second.number)
        self.assertLess(time.monotonic() - started, 0.5)


if __name__ == "__main__":
    unittest.main()
