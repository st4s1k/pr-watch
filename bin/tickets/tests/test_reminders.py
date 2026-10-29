"""A state that waits for you reminds once after the setting's hours (reminders.py): each of the eight states, read
from its stamp at the check; once per stay, never for a state left before, the setting moving the time, a notice the
rules held back tried again at the next check, and the state map saying it. Kept files written by hand in a Kit's
state folder, the clock passed in; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import prkeep, reminders, statemap, states  # noqa: E402

NOW = "2026-10-29T12:00:00Z"
HOURS_AGO = {1: "2026-10-29T11:00:00Z", 3: "2026-10-29T09:00:00Z", 4: "2026-10-29T08:00:00Z",
             5: "2026-10-29T07:00:00Z", 24 * 8: "2026-10-21T12:00:00Z"}
# (the eight states of the spec as the tables keep them: table, state, key)
WAITING = (("step", "planned", "ABC-1"), ("session", "stopped", "ABC-1"), ("question", "asked in plan", "ABC-1"),
           ("step", "left", "ABC-1"), ("pr", "Waits for GitHub", "api#109"), ("pr", "Your call", "api#109"),
           ("pr", "Held", "api#109"), ("pr", "Merge refused", "api#109"))


class Remind(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(config={"tickets": {}})
        self.addCleanup(self.kit.close)
        self.dir = self.kit.state_dir

    def keep(self, table, state, key, hours=5, **more):
        """The state kept `hours` before NOW."""
        where = prkeep.path(self.dir) if table == "pr" else states.path(self.dir)
        data = files.read_json(where)
        data[table] = {**data.get(table, {}), key: {"state": state, "version": 1, "at": HOURS_AGO[hours], **more}}
        files.write_json(where, data)

    def entry(self, table, key):
        where = prkeep.path(self.dir) if table == "pr" else states.path(self.dir)
        return files.read_json(where)[table][key]

    def due(self, config=None):
        reminders.due(self.kit, dict(self.kit.settings_now, **(config or {})), self.dir, NOW)

    def test_each_state_that_waits_for_you_reminds_once_after_4_hours(self):
        for table, state, key in WAITING:
            with self.subTest(state=state):
                self.kit.messages.clear()
                self.keep(table, state, key, hours=4)
                self.due()
                self.assertEqual(len(self.kit.messages), 1, "one reminder")
                self.assertIn(key, self.kit.messages[0]["text"])
                self.assertEqual(self.entry(table, key)["reminded"], HOURS_AGO[4], "kept: for this stay")

    def test_a_second_check_does_not_remind_again(self):
        for table, state, key in WAITING:
            with self.subTest(state=state):
                self.kit.messages.clear()
                self.keep(table, state, key)
                self.due()
                self.due()
                self.assertEqual(len(self.kit.messages), 1)

    def test_a_state_left_before_4_hours_never_reminds(self):
        for table, state, key in WAITING:
            with self.subTest(state=state):
                self.kit.messages.clear()
                self.keep(table, state, key, hours=3)
                self.due()
                self.assertEqual(self.kit.messages, [])
                self.assertNotIn("reminded", self.entry(table, key))
        self.keep("step", "build", "ABC-1", hours=3)   # left for a state that works: nothing at the next check
        self.due()
        self.assertEqual(self.kit.messages, [])

    def test_a_state_that_does_not_wait_for_you_never_reminds(self):
        for table, state, key in (("step", "build", "ABC-1"), ("session", "running", "ABC-1"),
                                  ("pr", "Fixing", "api#109"), ("pr", "In review", "api#109"),
                                  ("question", "answered", "ABC-1")):
            self.keep(table, state, key, hours=5)
        self.due()
        self.assertEqual(self.kit.messages, [])

    def test_the_setting_changes_the_time(self):
        self.keep("pr", "Held", "api#109", hours=3)
        self.due({"tickets": {"remind_hours": 2}})
        self.assertEqual(len(self.kit.messages), 1, "2 hours: due at 3")
        self.kit.messages.clear()
        self.keep("pr", "Held", "api#110", hours=5)
        self.due({"tickets": {"remind_hours": 6}})
        self.assertEqual(self.kit.messages, [], "6 hours: not due at 5")
        self.assertEqual(reminders.hours({}), 4, "4 by default")
        self.assertEqual([reminders.hours({"tickets": {"remind_hours": value}}) for value in (0, 999, "x", True, None)],
                         [1, 168, 4, 4, 4], "out of range the nearest end, no number the default")

    def test_a_stay_after_a_reminder_reminds_again(self):
        self.keep("pr", "Held", "api#109", hours=5, reminded=HOURS_AGO[24 * 8])
        self.due()
        self.assertEqual(len(self.kit.messages), 1, "a reminder for an earlier stay does not count")

    def test_a_stay_older_than_a_week_is_not_reminded(self):
        self.keep("step", "left", "ABC-1", hours=24 * 8)
        self.due()
        self.assertEqual(self.kit.messages, [], "kept long before reminders: no flood at the first check")

    def test_a_flag_inside_the_stay_does_not_start_it_over(self):
        move = {"from": None, "to": "planned", "by": "session", "at": HOURS_AGO[5], "why": ""}
        self.keep("step", "planned", "ABC-1", hours=5, moves=[move])
        self.due()
        self.kit.messages.clear()
        entry = self.entry("step", "ABC-1")
        files.write_json(states.path(self.dir), {"step": {"ABC-1": {**entry, "at": HOURS_AGO[1]}}})   # flag(): at = now
        self.due()
        self.assertEqual(self.kit.messages, [], "the stay began at its move, not at the flag")
        self.assertIn("reminded", reminders.words(self.entry("step", "ABC-1")))

    def test_the_longest_setting_still_reminds_before_the_stay_is_stale(self):
        self.keep("step", "left", "ABC-1", hours=24 * 8)   # 192 h: 168 h waited, a night outside the hours lost
        self.due({"tickets": {"remind_hours": 168}})
        self.assertEqual(len(self.kit.messages), 1)

    def test_two_tables_of_one_ticket_each_get_their_notice(self):
        self.keep("step", "planned", "ABC-1")
        self.keep("question", "asked in plan", "ABC-1")
        self.due()
        self.assertEqual(len({one["group"] for one in self.kit.messages}), 2, "one does not replace the other")

    def test_a_notice_the_rules_hold_back_is_tried_at_the_next_check(self):
        self.kit.notify = lambda *_, **__: None        # outside the working hours, or the switch off
        self.keep("pr", "Held", "api#109")
        self.due()
        self.assertNotIn("reminded", self.entry("pr", "api#109"))
        self.kit.notify = self.kit.told
        self.due()
        self.assertEqual(self.entry("pr", "api#109")["reminded"], HOURS_AGO[5])

    def test_the_reminder_opens_the_card_and_the_state_map_says_it(self):
        self.keep("pr", "Held", "api#109", moves=[{"from": None, "to": "Held", "by": "check", "at": HOURS_AGO[5],
                                                   "why": "waits for Lena"}])
        self.due()
        self.assertEqual(self.kit.messages[0]["card"], "my-prs/api/109")
        _, answer = statemap.answer(self.kit, self.dir, "api", "109")
        self.assertIn("reminded", answer["now"]["words"])
        self.assertIn("waits for Lena", answer["now"]["words"])

    def test_a_broken_file_is_a_log_line_and_the_check_goes_on(self):
        os.makedirs(os.path.dirname(prkeep.path(self.dir)), exist_ok=True)
        with open(prkeep.path(self.dir), "w") as broken:
            broken.write("{")
        self.keep("step", "planned", "ABC-1")
        self.due()
        self.assertEqual(len(self.kit.messages), 1, "the tickets' file still reminded")


if __name__ == "__main__":
    unittest.main()
