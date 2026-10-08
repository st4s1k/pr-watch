"""A ticket's session is never one named for another story (bin/ticketlabels.py, bin/ticketsession.py): a session
whose name is another story's label (from its ticket folder's WORK.md title) or key is never PR Watch's pick; one
named with the story's label, its key or the PR's own wins over the most recent; a pick already made of one named for
another story goes at the next send. Seen 2026-10-07: a PR of the story labelled UPL-018 was tied to the session named
UPL-013, the first on its branch, and its findings went there; the maintainer: "isn't this <label>?", then "ok" to
this fix. No sandbox: temporary folders, a fake session list, a fake send and the clock given; Jira is never asked."""
import os
import sys
import unittest
from datetime import timedelta
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import test_ticketsession as ticket_tests  # noqa: E402  (the module, not its classes: their tests run there only)
import ticketlabels  # noqa: E402
import ticketsession  # noqa: E402

T0, RETRY, session = ticket_tests.T0, ticket_tests.RETRY, ticket_tests.session


class StoryNames(ticket_tests.Fixture, unittest.TestCase):

    def setUp(self):
        super().setUp()
        tickets = os.path.join(self.config["tickets_dir"], "api", "ABC-100")
        self.title("ABC-120", "# ABC-120 — UPL-018: Retry the upload\n\nThe work.\n")
        os.makedirs(os.path.join(tickets, "ABC-300"))
        open(os.path.join(tickets, "ABC-300", "ABC-300.xml"), "w").close()
        self.title("ABC-300", "# ABC-300 — UPL-013: Cache the prices, after ABC-120\n")
        self.other, self.own = session("UPL-013", "/work/api", since="2026-10-07T08:30:00Z"), \
            session("UPL-018", "/work/api-4")         # both on #199's branch; the other story's the newer
        self.found = [self.other, self.own]

    def title(self, key, text):
        with open(os.path.join(self.config["tickets_dir"], "api", "ABC-100", key, "WORK.md"), "w") as out:
            out.write(text)

    def look(self, folder):
        return ("api", RETRY) if folder == "/work/api-4" else super().look(folder)

    def ticket(self):
        return ticketsession.of_pr(self.config, "api", 199, ticket_tests.selfreview.read(self.config, "api", 199))

    # ---------- the labels ----------

    def test_a_ticket_folders_title_labels_its_story(self):
        open(os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-100.xml"), "w").close()   # the epic's
        self.assertEqual(ticketlabels.index(self.config["tickets_dir"]),
                         {"tickets": {"ABC-120": "ABC-120", "ABC-300": "ABC-300"},
                          "labels": {"UPL-018": "ABC-120", "UPL-013": "ABC-300"}},
                         "the first name of another project: ABC-120 in ABC-300's title is a ticket it names")
        self.assertEqual(ticketlabels.of(self.config, "ABC-120"), ["UPL-018"])
        self.assertEqual(ticketlabels.of(self.config, None), [], "a PR with no ticket has no label")
        ticket = self.ticket()
        self.assertTrue(ticketsession.for_another(self.config, ticket, "UPL-013"), "another story's label")
        self.assertTrue(ticketsession.for_another(self.config, ticket, "ABC-300 prices"), "another story's key")
        for name in ("UPL-018", "ABC-120", "ABC-121 retry", "ABC-122 db", "ABC-100 cleanup", "API-12", "main", None):
            with self.subTest(name=name):
                self.assertFalse(ticketsession.for_another(self.config, ticket, name),
                                 "its label, its keys, a subtask filed under it, the epic's or a name nothing knows")
        unknown = ticketsession.of_pr(self.config, "api", 205, {"branch": "feature/ABC-125-x", "title": "X"})
        self.assertEqual(unknown["ticket"], "ABC-125", "nothing filed and no Jira: the key stands in for its story")
        self.assertFalse(ticketsession.for_another(self.config, unknown, "UPL-018"),
                         "its story not known: UPL-018 may be its own, so no name is another story's")

    # ---------- the choice ----------

    def test_of_two_sessions_on_the_branch_the_one_named_for_the_story_is_told(self):
        self.found.append(session("ABC-300 prices", "/work/api", since="2026-10-07T08:40:00Z"))
        self.run_once(199)
        self.assertEqual(self.sent, ["UPL-018"], "never UPL-013 or ABC-300's, though they are newer")
        self.assertEqual(ticketsession.read(self.config)["ABC-120"]["session"], "id-UPL-018")
        self.assertEqual([one["name"] for one in self.card(199)["also"]], [], "another story's is not on this one")

    def test_one_named_with_the_story_or_the_prs_key_wins_over_a_newer_one(self):
        for name in ("UPL-018 · fix", "ABC-120", "ABC-121 retry"):
            with self.subTest(name=name):
                ticketsession.change(self.config, "ABC-120", None)
                self.found = [session("API-12", "/work/api", since="2026-10-07T08:30:00Z"),
                              session(name, "/work/api-4", since="2026-10-07T07:00:00Z")]
                self.assertEqual([one["name"] for one in self.chosen(199)["sessions"]], [name, "API-12"])

    def test_with_only_another_storys_session_there_nothing_is_sent_to_it(self):
        self.found = [self.other]
        self.run_once(199)
        self.assertEqual(self.sent, [], "UPL-013 is told nothing")
        self.assertEqual(self.chosen(199)["sessions"], [], "nobody on the ticket: Auto-fix may start one")
        self.assertNotIn("ABC-120", ticketsession.read(self.config))

    def test_a_saved_pick_of_another_storys_session_is_replaced_at_the_next_send(self):
        ticketsession.claim(self.config, "ABC-120", self.other, "the first on it, seen for api #199", T0)
        self.run_once(199, T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, ["UPL-018"])
        self.assertEqual(ticketsession.read(self.config)["ABC-120"]["session"], "id-UPL-018")
        self.assertIn("ABC-120: UPL-013 is named for another story, so it is no longer its dev session", self.actions())

    def test_a_claim_or_your_pick_on_the_card_stays_whatever_the_name(self):
        ticketsession.claim(self.config, "ABC-120", self.other, "claimed by it for api #199", T0, by="session")
        self.run_once(199, T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, ["UPL-013"], "a claim is a word, not PR Watch's guess")

    def test_the_hook_never_makes_another_storys_session_the_first_on_it(self):
        review = ticket_tests.selfreview.read(self.config, "api", 199)
        with mock.patch.object(ticketsession.presence, "files_of", return_value=[{"name": "UPL-013", "pid": 7}]):
            self.assertFalse(ticketsession.hears(self.config, "api", 199, review, "id-UPL-013", T0))
        self.assertNotIn("ABC-120", ticketsession.read(self.config), "nobody kept")
        ticketsession.claim(self.config, "ABC-120", self.other, "the first on it, seen for api #199", T0)
        with mock.patch.object(ticketsession.presence, "files_of", return_value=[{"name": "UPL-018", "pid": 8}]):
            self.assertTrue(ticketsession.hears(self.config, "api", 199, review, "id-UPL-018", T0),
                            "the pick of UPL-013 goes, and the one at its prompt is the first on it")
        self.assertEqual(ticketsession.read(self.config)["ABC-120"]["session"], "id-UPL-018")


if __name__ == "__main__":
    unittest.main()
