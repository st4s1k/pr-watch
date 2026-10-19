"""Settings › Tickets › Jira moves (jiramoves.py): the four points of a ticket's work, each its Jira status and How, in
config.json's tickets.jira_moves (defaults, a bad value, the old In Progress switch), and the project's statuses read
from Jira, kept a day. On the test kit; seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files, jira  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import jiramoves, read  # noqa: E402
from tickets.tests.startfixtures import SITE, row  # noqa: E402

DEFAULTS = {"start": ("In Progress", "auto"), "pr": ("Pending", "auto"), "merge": ("Closed", "auto"),
            "story": ("Ready to Test", "ask")}
STATUSES = "/rest/api/3/project/ABC/statuses"
LISTED = [{"name": "Story", "statuses": [{"name": "To Do"}, {"name": "In Progress"}, {"name": "Closed"}]},
          {"name": "Bug", "statuses": [{"name": "To Do"}, {"name": "Pending"}]}]


class Rows(unittest.TestCase):

    def test_a_config_with_none_has_the_defaults(self):
        self.assertEqual(jiramoves.rows({}), DEFAULTS)
        self.assertEqual(jiramoves.rows({"tickets": {"jira_moves": "x"}}), DEFAULTS)

    def test_each_row_is_its_own_and_a_bad_value_is_the_default(self):
        found = jiramoves.rows({"tickets": {"jira_moves": {
            "pr": {"status": "In Review", "how": "ask"}, "merge": {"status": "—"}, "story": {"status": "", "how": "now"},
            "start": "In Progress", "other": {"status": "x"}}}})
        self.assertEqual(found, {"start": DEFAULTS["start"], "pr": ("In Review", "ask"), "merge": (None, "auto"),
                                 "story": DEFAULTS["story"]})

    def test_the_old_in_progress_switch_off_is_no_move_at_the_start_until_it_is_saved_again(self):
        loaded = {"tickets": {"in_progress_at_start": False, "jira_moves": jiramoves.DEFAULT}}   # as the settings fill it
        self.assertEqual(jiramoves.rows(loaded)["start"], (None, "auto"))
        self.assertEqual(jiramoves.rows({"tickets": {"in_progress_at_start": False}})["start"], (None, "auto"))
        saved = {"tickets": {"in_progress_at_start": False, "jira_moves": {"start": {"status": "Doing", "how": "auto"}}}}
        self.assertEqual(jiramoves.rows(saved)["start"], ("Doing", "auto"))
        retired = {"tickets": {"in_progress_at_start": "", "jira_moves": jiramoves.DEFAULT}}   # the page's Save drops it
        self.assertEqual(jiramoves.rows(retired)["start"], DEFAULTS["start"])


class Statuses(unittest.TestCase):

    def setUp(self):
        self.jira = fakes.Jira({STATUSES: LISTED})
        self.kit = Kit(config={"jira_site": SITE}, jira=self.jira)
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [row("ABC-8"), row("ABC-9")]})

    def test_the_names_of_its_projects_statuses_in_the_order_first_seen(self):
        found = jiramoves.statuses(self.kit, self.state)
        self.assertEqual((found["names"], found["projects"]), (["To Do", "In Progress", "Closed", "Pending"], ["ABC"]))
        self.assertEqual([path for _, path, _ in self.jira.calls], [STATUSES], "one call for the one project")

    def test_kept_a_day_read_again_by_a_press_a_new_project_or_another_site(self):
        jiramoves.statuses(self.kit, self.state)
        jiramoves.statuses(self.kit, self.state)
        self.assertEqual(len(self.jira.calls), 1, "kept")
        self.kit.clock.move(hours=25)
        jiramoves.statuses(self.kit, self.state)
        self.assertEqual(len(self.jira.calls), 2, "a day old")
        jiramoves.statuses(self.kit, self.state, fresh=True)
        self.assertEqual(len(self.jira.calls), 3, "fresh")
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE, "rows": [row("XYZ-1")]})
        self.jira.answers["/rest/api/3/project/XYZ/statuses"] = LISTED[:1]
        self.assertEqual(jiramoves.statuses(self.kit, self.state)["projects"], ["XYZ"])

    def test_a_failed_read_keeps_the_names_before_and_none_before_the_first(self):
        self.jira.answers[STATUSES] = jira.Failed(500, "HTTP 500")
        self.assertEqual(jiramoves.statuses(self.kit, self.state)["names"], [])
        self.jira.answers[STATUSES] = LISTED
        jiramoves.statuses(self.kit, self.state)
        self.jira.answers[STATUSES] = jira.Failed(500, "HTTP 500")
        self.assertEqual(jiramoves.statuses(self.kit, self.state, fresh=True)["names"][0], "To Do")


if __name__ == "__main__":
    unittest.main()
