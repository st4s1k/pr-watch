"""The working hours as config.json keeps them (bin/settings/hours.py): a time of day in 24 h, the hours of a config
from before moved where Settings shows them, and their switch as saved. Plain functions: seconds. What the watcher does
with them: tests/test_decisions.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from settings import api  # noqa: E402


class Hours(unittest.TestCase):

    def test_a_time_of_day_in_24_h(self):
        self.assertEqual([api.hhmm(text) for text in ("8:05", " 07:30 ", "23:59", "24:00", "0800", None)],
                         ["08:05", "07:30", "23:59", None, None, None])

    def test_the_hours_of_a_config_from_before_move_where_settings_shows_them(self):
        before = {"auto_review": {"enabled": True, "hours": {"from": "9:00", "to": "17:00"}}}
        self.assertEqual(api.hours_of(before), {"from": "9:00", "to": "17:00"})
        self.assertEqual(api.hours_moved(before), {"auto_review": {"enabled": True},
                                                   "working_hours": {"from": "9:00", "to": "17:00", "on": True}})
        self.assertEqual(api.hours_moved({"me": "octo"}), {"me": "octo"}, "none saved: as it is")

    def test_their_switch_as_saved(self):
        self.assertFalse(api.hours_on({"working_hours": {"on": False, "from": "09:00"}}))
        self.assertTrue(api.hours_on({"working_hours": {"from": "09:00"}}), "hours saved before the switch: on")
        self.assertFalse(api.hours_on({}), "a new install: always working")


if __name__ == "__main__":
    unittest.main()
