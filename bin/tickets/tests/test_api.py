"""My tickets' contract (api.py): what it gives, each name typed, pyright finds no fault in its modules (on this Mac
only), and its addresses: GET answers from the kept read, POST reads Jira first when due; `on` is asked only with a
login (Start and Build it: test_start.py). On the test kit: seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, fields, search  # noqa: E402
from tickets.tests.test_start import FakeActs  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["answer", "ask", "before_push", "checked", "claim", "extra", "follow", "opened", "register", "routes", "step",
         "taken", "unclaim", "work", "working_in"]


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))
                                and getattr(value, "__module__", "") == api.__name__),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual((api.FOLDER, api.SOURCE, api.TICKETS, api.READ, api.START, api.BUILD),
                         ("tickets", "Jira", "/api/tickets", "/api/tickets/read", "/api/tickets/start",
                          "/api/tickets/build"))

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("tickets")
        self.assertEqual(code, 0, said)


class Routes(unittest.TestCase):

    def kit(self, signed=("me@example.com", "token")):
        self.jira = fakes.Jira({fields.FIELDS: [], search.SEARCH: {"issues": [{"key": "API-1", "fields": {"summary": "Fix it"}}],
                                                                    "isLast": True}}, signed=signed)
        kit = Kit(config={"jira_site": "https://acme.atlassian.net"}, jira=self.jira).plug(api)
        self.addCleanup(kit.close)
        self.asked = []
        self.table = api.routes(kit, lambda config: self.asked.append(config["state_dir"]) or {"API-1": {"session": "x"}},
                                FakeActs())
        return kit

    def test_get_answers_from_the_kept_read_and_post_reads_jira_when_due(self):
        kit = self.kit()
        status, got = self.table["GET", api.TICKETS]({}, kit.state_dir)
        self.assertEqual((status, got["login"], got["count"], self.jira.calls), (200, True, 0, []), "GET never asks Jira")
        status, got = self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual((status, got["count"], got["groups"][0]["rows"][0]["now"]["kind"]), (200, 1, "session"))
        self.assertEqual(len(self.jira.calls), 2)
        self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual(len(self.jira.calls), 2, "the tab opened again within 5 min: the kept read")
        self.assertEqual(self.asked, [kit.state_dir] * 3)

    def test_no_login_asks_nothing(self):
        kit = self.kit(signed=None)
        status, got = self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual((status, got["login"], got["note"], self.jira.calls, self.asked),
                         (200, False, "Connect Jira to see your tickets.", [], []))


if __name__ == "__main__":
    unittest.main()
