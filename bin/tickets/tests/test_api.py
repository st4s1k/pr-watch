"""My tickets' contract (api.py): what it gives, each name typed, pyright finds no fault in its modules (on this Mac
only), and its addresses: GET answers from the kept read, POST reads Jira first when due; `on` is asked only with a
login (Start: test_start.py; Build it: test_buildit.py). On the test kit: seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, fields, read, search, starts, testing  # noqa: E402
from tickets.tests.startfixtures import SITE, FakeActs, row  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["answer", "ask", "before_push", "builds_by_itself", "checked", "claim", "extra", "folder", "follow",
         "move_repo", "not_yours", "open_dialog", "opened", "read_claimed", "register", "routes", "rules_lines",
         "session_of", "skills", "start_record", "started", "started_windows", "step", "subtasks_kept", "subtasks_of",
         "taken", "unask", "unclaim", "work", "working_in"]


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
        self.jira = fakes.Jira({fields.FIELDS: [], testing.STATUSES: [],
                                search.SEARCH: {"issues": [{"key": "API-1", "fields": {"summary": "Fix it"}}],
                                                "isLast": True}}, signed=signed)
        kit = Kit(config={"jira_site": "https://acme.atlassian.net"}, jira=self.jira).plug(api)
        self.addCleanup(kit.close)
        self.asked = []
        self.acts = FakeActs()
        self.table = api.routes(kit, lambda config: self.asked.append(config["state_dir"]) or {"API-1": {"session": "x"}},
                                self.acts)
        return kit

    def test_get_answers_from_the_kept_read_and_post_reads_jira_when_due(self):
        kit = self.kit()
        status, got = self.table["GET", api.TICKETS]({}, kit.state_dir)
        self.assertEqual((status, got["login"], got["count"], self.jira.calls), (200, True, 0, []), "GET never asks Jira")
        status, got = self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual((status, got["count"], got["groups"][0]["rows"][0]["now"]["kind"]), (200, 1, "session"))
        self.assertEqual(len(self.jira.calls), 5, "the fields, the statuses, who you are, your tickets, their subtasks")
        self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual(len(self.jira.calls), 5, "the tab opened again within 5 min: the kept read")
        self.assertEqual(self.asked, [kit.state_dir] * 3)

    def test_groups_answer_one_group_per_key_from_the_kept_read_and_the_started_stories(self):
        """GET groups?keys=: each key asked, a story whose session runs too; a key the read does not have keeps its key
        and its Jira link; never a call to Jira."""
        kit = self.kit()
        state = kit.state_dir
        self.table["POST", api.READ]({}, state)
        files.write_json(starts.path(state), {"API-1": {"key": "API-1", "repo": "api", "state": "started",
                                                         "at": "2026-10-06T10:00:00Z"}})
        status, got = self.table["GET", api.GROUPS]({"keys": ["API-7,API-8"]}, state)
        self.assertEqual((status, got["ok"], got["login"]), (200, True, True))
        self.assertEqual(sorted(got["tickets"]), ["API-1", "API-7", "API-8"])
        self.assertEqual((got["tickets"]["API-1"]["title"], got["tickets"]["API-1"]["running"]), ("Fix it", True))
        self.assertEqual(got["tickets"]["API-7"]["url"], "https://acme.atlassian.net/browse/API-7")

    def test_flipping_fully_automatic_flips_the_tickets_open_prs(self):
        kit = self.kit()
        state = kit.state_dir
        files.write_json(starts.path(state), {"API-1": {"key": "API-1", "repo": "api", "state": "started",
                                                         "at": "2026-10-06T10:00:00Z", "session": "s", "full": False, "prs": ["api#5", "api#6"]}})
        self.assertEqual(self.table["POST", api.AUTO]({"key": "API-1", "on": True}, state)[0], 200)
        self.assertTrue(starts.kept(state)["API-1"]["full"])
        self.assertEqual(self.acts.automatic_calls, [(["api#5", "api#6"], True)], "its open PRs, switched on")
        self.assertTrue(api.fully_automatic(kit.config(), "API-1"))
        self.assertEqual(self.table["POST", api.AUTO]({"key": "API-1", "on": False}, state)[0], 200)
        self.assertFalse(api.fully_automatic(kit.config(), "API-1"))
        status, got = self.table["POST", api.AUTO]({"key": "API-9", "on": True}, state)
        self.assertEqual((status, got["message"]), (409, "no PR Watch session on API-9"))

    def test_the_switch_waits_while_its_session_is_starting(self):
        kit = self.kit()
        files.write_json(starts.path(kit.state_dir), {"API-1": {"key": "API-1", "repo": "api", "state": "starting",
                                                                 "at": "2026-10-06T10:00:00Z", "full": False,
                                                                 "prs": ["api#5"]}})
        status, got = self.table["POST", api.AUTO]({"key": "API-1", "on": True}, kit.state_dir)
        self.assertEqual(status, 409, got)
        self.assertEqual((starts.kept(kit.state_dir)["API-1"]["full"], self.acts.automatic_calls), (False, []),
                         "its start settles the record once: nothing changes under it")

    def test_a_prs_story_is_found_by_the_subtask_before_too(self):
        kit = self.kit()
        files.write_json(starts.path(kit.state_dir), {"API-1": {"key": "API-12", "after": "API-11", "repo": "api",
                                                                 "state": "started", "session": "s", "full": True}})
        self.assertEqual(api.adopt_prs(kit.config(), "api", {5: {"API-11"}, 6: {"API-99"}}), {"api#5"})

    def test_the_dialog_opens_on_the_switch(self):
        kit = self.kit()
        self.assertFalse(self.table["GET", api.TICKETS]({}, kit.state_dir)[1]["startFull"], "the switch is off")
        kit.settings_now["tickets"] = {"auto_full": True}
        self.assertTrue(self.table["GET", api.TICKETS]({}, kit.state_dir)[1]["startFull"], "the dialog opens on it")

    def test_no_login_asks_nothing(self):
        kit = self.kit(signed=None)
        status, got = self.table["POST", api.READ]({}, kit.state_dir)
        self.assertEqual((status, got["login"], got["note"], self.jira.calls, self.asked),
                         (200, False, "Connect Jira to see your tickets.", [], []))


class Starts(unittest.TestCase):
    """What a start of PR Watch's session takes from the plugin (bin/ticketstart.py), never its inner modules."""

    def test_a_subtask_s_session_is_its_story_s_start_and_a_start_settles_only_as_it_was(self):
        kit = Kit()
        self.addCleanup(kit.close)
        state, held = kit.state_dir, {"key": "ABC-11", "state": "starting", "repo": "api"}
        rows = [row("ABC-1"), row("ABC-11", subtask=True)]
        files.write_json(read.path(state), {"at": "x", "site": SITE, "rows": rows})
        files.write_json(starts.path(state), {"ABC-1": held})
        self.assertEqual((api.start_record(state, "ABC-1"), api.start_record(state, "ABC-2")), (held, {}))
        self.assertEqual((api.session_of(state, "ABC-11"), api.session_of(state, "ABC-1")), (held, None),
                         "the story's start works on its subtask ABC-11, not on the story")
        self.assertFalse(api.settle_start(state, "ABC-1", dict(held, state="started"), None), "changed meanwhile")
        self.assertTrue(api.settle_start(state, "ABC-1", held, dict(held, state="started")))
        self.assertEqual(api.start_record(state, "ABC-1")["state"], "started")
        self.assertEqual((api.folder(state, "ABC-11"), api.PLAN), (os.path.join(state, "tickets", "ABC-11"), "plan.md"))
        self.assertRaises(ValueError, api.folder, state, "../x")

    def test_a_story_s_subtasks_are_read_from_jira_whoever_s_they_are(self):
        found = {"issues": [{"key": "ABC-11", "fields": {}}, {"key": "ABC-12", "fields": {}}], "isLast": True}
        config = {"jira_site": SITE}
        kit = Kit(jira=fakes.Jira({search.SEARCH: found}))
        self.addCleanup(kit.close)
        self.assertEqual(api.subtasks_of(kit, config, "ABC-1"), ["ABC-11", "ABC-12"])
        self.assertEqual(kit.jira.calls[0][2]["jql"], "parent = ABC-1 ORDER BY Rank ASC")
        self.assertRaises(ValueError, api.subtasks_of, kit, config, "ABC-1 OR project = X")
        unsigned = Kit(jira=fakes.Jira({search.SEARCH: found}, signed=None))
        self.addCleanup(unsigned.close)
        self.assertEqual((api.subtasks_of(unsigned, config, "ABC-1"), unsigned.jira.calls), ([], []),
                         "no Jira login: none, nothing asked")


if __name__ == "__main__":
    unittest.main()
