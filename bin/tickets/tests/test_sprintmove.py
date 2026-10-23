"""Start on a ticket of a future sprint (sprintmove.py): PR Watch's own code moves it into the active sprint of the same
board first (a subtask: its story); an active sprint already, or no active sprint on the board: no move; a failed call
is no hold on the start. On the test kit; seconds."""
import os
import sys
import unittest
from types import SimpleNamespace

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, jira  # noqa: E402
from tickets import sprintmove  # noqa: E402
from tickets.tests.startfixtures import SITE, row  # noqa: E402

FUTURE = {"id": 22, "name": "Sprint 22", "state": "future"}
ACTIVE = {"id": 21, "name": "Sprint 21", "state": "active"}
BOARD = {"originBoardId": 5}
ADD = "/rest/agile/1.0/sprint/21/issue"


def jira_for(active=(ACTIVE,)):
    return host_of({"/rest/agile/1.0/sprint/22": BOARD, "/rest/agile/1.0/board/5/sprint": {"values": list(active)},
                    ADD: {}})


def host_of(answers):
    fake = fakes.Jira(answers)
    return SimpleNamespace(jira=fake, calls=fake.calls)


def ticket(key, sprint, **more):
    return dict(row(key, **more), sprint=sprint)


class SprintMove(unittest.TestCase):

    def test_a_ticket_of_a_future_sprint_moves_into_the_active_one_of_its_board(self):
        host = jira_for()
        sprintmove.into_active(host, SITE, ticket("ABC-8", FUTURE), [])
        self.assertEqual(host.calls[-1], (SITE, ADD, {"issues": ["ABC-8"]}))

    def test_a_subtask_moves_its_story(self):
        host = jira_for()
        story = ticket("ABC-1", FUTURE, parent=None)
        sprintmove.into_active(host, SITE, ticket("ABC-8", FUTURE, subtask=True), [story])
        self.assertEqual(host.calls[-1][2], {"issues": ["ABC-1"]})

    def test_an_active_sprint_already_makes_no_call(self):
        host = jira_for()
        sprintmove.into_active(host, SITE, ticket("ABC-8", ACTIVE), [])
        sprintmove.into_active(host, SITE, ticket("ABC-9", None), [])
        self.assertEqual(host.calls, [])

    def test_no_active_sprint_on_the_board_makes_no_move(self):
        host = jira_for(active=())
        sprintmove.into_active(host, SITE, ticket("ABC-8", FUTURE), [])
        self.assertNotIn(ADD, [call[1] for call in host.calls])

    def test_a_failed_call_raises_for_the_caller_to_report(self):
        host = host_of({"/rest/agile/1.0/sprint/22": jira.Failed(500, "HTTP 500")})
        with self.assertRaises(jira.Failed):
            sprintmove.into_active(host, SITE, ticket("ABC-8", FUTURE), [])


if __name__ == "__main__":
    unittest.main()
