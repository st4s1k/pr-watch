"""A claim takes the story's PRs in its own repo only: a story with PRs in several repos has one session per repo
(bin/devsession/tiekey.py, bin/ticketsession.py). Bug (2026-10-12): a session on a story claimed its PR in one repo, PR Watch
moved the story's PRs in two other repos to it too, and it and another repo's session passed each other's messages
back and forth. The setup of tests/test_ticketsession.py, with a second repo, web, and the story's PR #12 there."""
import json
import os
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import test_ticketsession as ticket_tests  # noqa: E402  (the module, not its classes: their tests run there only)
import devintro  # noqa: E402
from devsession import devsession  # noqa: E402
import devstart  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from devsession import tiekey  # noqa: E402

T0, DB, IN_API, session = ticket_tests.T0, ticket_tests.DB, ticket_tests.TIE, ticket_tests.session
IN_WEB = "ABC-120 in web"


class OneSessionPerRepo(ticket_tests.Fixture, unittest.TestCase):

    def setUp(self):
        super().setUp()
        self.config["repos"].append({"name": "web", "repo": "acme/web", "host": "github.com"})
        path = selfreview.record_path(self.config, "web", 12)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:                      # the story's subtask ABC-122 in web too
            json.dump({"head": "2" * 40, "branch": DB, "title": "The db side", "findings": []}, out)
        self.web = session("WEB-1", "/work/web", since="2026-10-07T07:00:00Z")   # the oldest discussion
        self.found.append(self.web)

    def look(self, folder):
        return ("web", DB) if folder == "/work/web" else super().look(folder)

    def chosen_in(self, repo_name, number):
        return ticketsession.chosen(self.config, repo_name, number, selfreview.read(self.config, repo_name, number),
                                    self.found, self.look, T0)

    def names(self, repo_name, number):
        return [one["name"] for one in self.chosen_in(repo_name, number)["sessions"]][:1]

    def test_a_claim_in_one_repo_leaves_the_storys_pr_in_another_with_its_own_session(self):
        self.assertEqual(self.names("web", 12), ["WEB-1"])
        api_12 = next(one for one in self.found if one["name"] == "API-12")
        self.assertEqual(ticketsession.take(self.config, "api", 199, devsession.row(api_12), T0),
                         (True, "API-12 has claimed every PR of ABC-120 in api: PR Watch tells it, and only it"))
        self.assertEqual((self.names("api", 199), self.names("web", 12)), (["API-12"], ["WEB-1"]),
                         "web #12 keeps its own session")
        kept = ticketsession.read(self.config)
        self.assertEqual({key: (one["session"], one.get("claimed")) for key, one in kept.items()},
                         {IN_API: ("id-API-12", "session"), IN_WEB: ("id-WEB-1", None)})

    def test_a_storys_two_prs_in_one_repo_still_go_to_one_session(self):
        self.assertEqual(self.names("api", 199), ["API-12"])
        self.assertEqual(self.names("api", 200), ["API-12"], "API-7 is on #200's branch, but the story has API-12")
        ok, said = ticketsession.switch(self.config, "api", 200, "id-API-7", "API-7", found=self.found, now=T0)
        self.assertEqual((ok, said), (True, "API-7 is the session from now on: every PR of ABC-120 in api tells it"))
        self.assertEqual((self.names("api", 199), self.names("web", 12)), (["API-7"], ["WEB-1"]),
                         "given on a card: every PR of the story in api, none in web")

    def test_the_first_pick_for_a_pr_is_a_session_in_its_own_repo(self):
        self.found = [session("ABC-120", "/work/api"), self.web]   # named for the story, but in api
        self.assertEqual(self.names("web", 12), ["WEB-1"], "in web: before one named for the story elsewhere")
        self.assertEqual(self.names("api", 199), ["ABC-120"])
        self.found = [session("ABC-120", "/work/api")]
        ticketsession.change(self.config, IN_WEB, None)
        self.assertEqual(self.names("web", 12), ["ABC-120"], "none in web: the rule picks from all on the story")
        self.assertEqual(set(ticketsession.read(self.config)), {IN_API, IN_WEB}, "kept apart, one per repo")

    def test_a_pick_outside_the_repo_goes_once_one_in_it_is_on_the_story_a_claim_stays(self):
        self.found = [session("ABC-120", "/work/api")]
        self.assertEqual(self.names("web", 12), ["ABC-120"])
        self.found.append(self.web)
        self.assertEqual(self.names("web", 12), ["WEB-1"], "PR Watch's pick only proposed")
        self.assertIn(f"{IN_WEB}: ABC-120 works outside web, so it is no longer its dev session", self.actions())
        api_one = devsession.row(self.found[0])
        self.assertTrue(ticketsession.take(self.config, "web", 12, api_one, T0)[0])
        self.assertEqual(self.names("web", 12), ["ABC-120"], "a claim is a word, not a guess")

    def test_the_first_message_names_the_repo(self):
        target = ticketsession.placed(self.web, self.look)
        self.chosen_in("web", 12)
        self.assertEqual(devintro.lines(self.config, "web", 12, selfreview.read(self.config, "web", 12), target),
                         "#12 is ABC-122, part of ABC-120, the story you are on in web: PR Watch picked you as the "
                         "first session on it.")

    # ---------- what was kept per story before ----------

    def test_a_record_kept_per_story_moves_to_the_repo_it_names(self):
        with open(ticketsession.path(self.config), "w") as out:
            json.dump({"ABC-120": {"session": "id-API-12", "name": "API-12", "why": "claimed by it for api #199",
                                   "claimed": "session"},
                       "ABC-300": {"session": "id-X", "name": "X", "why": "X under a new id in the same process"},
                       "api#7": {"session": "id-Y", "name": "Y", "why": "the first on it, seen for api #7"}}, out)
        self.assertEqual(set(ticketsession.read(self.config)), {IN_API, "ABC-300", "api#7"},
                         "one that names no repo stays as it is")
        self.assertEqual(self.names("web", 12), ["WEB-1"], "the claim stays with api")
        with open(ticketsession.path(self.config)) as source:
            self.assertEqual(set(json.load(source)), {IN_API, IN_WEB, "ABC-300", "api#7"},
                             "written so at its next change")
        ticketsession.change(self.config, IN_API, None)
        self.assertNotIn(IN_API, ticketsession.read(self.config), "a key let go never comes back")

    def test_a_record_kept_per_story_that_names_no_repo_goes_to_its_sessions_repo(self):
        with open(ticketsession.path(self.config), "w") as out:   # a claim, then a /clear in web
            json.dump({"ABC-120": {"session": "id-WEB-1", "name": "WEB-1", "claimed": "session",
                                   "at": "2026-10-07T08:00:00Z",
                                   "why": "WEB-1 under a new id in the same process"}}, out)
        with ticket_tests.listed([self.web]), \
                mock.patch.object(tiekey.devsession, "place", side_effect=lambda config, folder: self.look(folder)):
            self.assertEqual(self.names("api", 199), ["API-12"], "its session works in web: not api's")
            self.assertEqual(self.chosen_in("web", 12)["claimed"], {"by": "session", "at": "2026-10-07T08:00:00Z"})
        self.assertEqual(set(ticketsession.read(self.config)), {IN_API, IN_WEB})

    def test_a_start_kept_per_story_moves_to_its_prs_repo(self):
        with open(devstart.path(self.config), "w") as out:
            json.dump({"ABC-120": {"pr": "web#12", "state": "started", "session": "s1"}}, out)
        self.assertEqual(devstart.read(self.config), {IN_WEB: {"pr": "web#12", "state": "started", "session": "s1"}})

    def test_a_why_names_its_repo(self):
        for why, repo_name in (("the first on it, seen for api #199", "api"), ("given on web #12's card", "web"),
                               ("the first on it, at its prompt for api #200", "api"), ("API-12 under a new id", None)):
            with self.subTest(why=why):
                self.assertEqual(tiekey.repo_named({"why": why}), repo_name)
        self.assertEqual(tiekey.repo_named({"pr": "web#12", "why": "the first on it, seen for api #199"}), "web",
                         "a start's PR first")


if __name__ == "__main__":
    unittest.main()
