"""A story waits for someone outside GitHub (bin/waitmark.py): `pr-watch-ctl.sh wait` on one PR holds that PR and the
PRs of yours stacked on it, no other PR of its story; with `--story` every PR of the story, and nothing else; a mark
kept from before this choice is a story mark; Merge's facts carry who it waits for; `unwait` clears it for all of them; a PR with no
ticket is its own; while Jira is asked for a PR's story, wait is refused, the card offers no form and no mark goes;
a PR not yours at the last check changes nothing; the marks of stories no open PR of yours is on go, once every repo
was read. No sandbox: temporary folders, the cards of the last check written here."""
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from cards import authors  # noqa: E402
import cardread  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from tickets import ticketroot  # noqa: E402
import waitmark  # noqa: E402
from waits import api as waits  # noqa: E402

T0 = datetime(2026, 10, 12, 14, 2, tzinfo=timezone.utc)
LENA = {"who": "Lena", "what": "which markets count as void?", "link": "https://acme.slack.com/archives/C1/p1"}
BY = "API-12"                                          # the session that ran the command


class WaitMark(unittest.TestCase):
    """api #195 to #197 and web #12 are subtasks' PRs of story API-3937: #197 is stacked on #196 (its base is #196's
    branch), #196 on #195, web #12 is on main; api #198 is another story's; api #300 names no ticket."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patcher = mock.patch.object(ticketroot, "spawn", mock.Mock(side_effect=AssertionError("Jira asked")))
        patcher.start()
        self.addCleanup(patcher.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "reference_repos": [], "auto_review": {},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"},
                                 {"name": "web", "repo": "acme/web", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        for subtask in ("API-4672", "API-4674", "API-4675", "API-4676"):
            ticketroot.keep(self.config, subtask, {"story": "API-3937", "from": "jira"})
        ticketroot.keep(self.config, "API-9998", {"story": "API-9999", "from": "jira"})
        self.review("api", 195, "API-4672")
        self.review("api", 196, "API-4674")
        self.review("api", 198, "API-9998")
        self.mine = {"api": [self.pr(195, "", branch="feature/API-4672"),
                             self.pr(196, "", branch="feature/API-4674", base="feature/API-4672"),
                             self.pr(197, "API-4675", base="feature/API-4674"), self.pr(198, ""), self.pr(300, "")],
                     "web": [self.pr(12, "API-4676")]}  # 197 and web #12: no private review yet, the branch names it
        self.cards(self.mine)

    @staticmethod
    def pr(number, key, branch=None, base="main"):
        return {"number": number, "branch": branch or (f"feature/{key}" if key else f"fix/typo.{number}"), "base": base,
                "title": f"{key} Change".strip()}

    def review(self, repo_name, number, ticket):
        where = selfreview.record_path(self.config, repo_name, number)
        os.makedirs(os.path.dirname(where), exist_ok=True)
        with open(where, "w") as out:
            json.dump({"head": "1" * 40, "branch": f"feature/{ticket}", "title": f"{ticket} Change", "findings": []}, out)

    def cards(self, mine):
        """The cards of the last check: your open PRs per repo."""
        with open(cardread.path(self.config), "w") as out:
            json.dump({"fetchedAt": "2026-10-12T14:00:00Z", "repos": {
                name: {"name": name, "mine": prs} for name, prs in mine.items()}}, out)

    def asked(self, subtask):
        """Jira is asked for the subtask's story right now: no answer yet."""
        ticketroot.keep(self.config, subtask, {"asked": datetime.now(timezone.utc).strftime(prwatch.STAMP)})

    def facts(self, repo_name, number):
        return waitmark.yours(self.config, repo_name, number)

    def read_from(self, repo_name, number):
        """What the card reads the PR's ticket from: its private review, else its card."""
        return waitmark.facts_of(self.config, repo_name, number, self.facts(repo_name, number))

    def waits_for(self, repo_name, number):
        return waitmark.who(self.config, repo_name, number, self.read_from(repo_name, number))

    def card(self, repo_name, number):
        return waitmark.card(self.config, waits.read(self.config["state_dir"]), repo_name, number,
                             self.read_from(repo_name, number))

    def wait(self, repo_name, number, **said):
        return waitmark.wait(self.config, repo_name, number, self.facts(repo_name, number), dict(LENA, **said), BY, T0)

    def log(self):
        with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
            return [line.split(" ", 1)[1].rstrip("\n") for line in source]

    def held(self):
        return [f"{name} #{number}" for name, numbers in (("api", (195, 196, 197, 198, 300)), ("web", (12,)))
                for number in numbers if self.waits_for(name, number)]

    def test_a_wait_on_196_holds_196_and_the_prs_stacked_on_it_and_no_other_pr_of_its_story(self):
        self.assertEqual(self.wait("api", 196), (0, "API-3937 waits for Lena: api #196 #197 hold their merge until "
                                                    "`pr-watch-ctl.sh unwait api 196`. Review, Fix and Push go on."))
        self.assertEqual(self.held(), ["api #196", "api #197"])
        self.assertEqual(self.card("api", 197)["mark"]["pr"], "api#196", "the card names the PR it holds from")
        self.assertEqual(self.card("api", 195), {"ticket": "API-3937", "mark": None}, "under it: not held, no Waits")
        self.assertEqual(self.card("web", 12), {"ticket": "API-3937", "mark": None}, "another repo of the story")
        self.assertEqual(self.wait("api", 197, who="Sam"), (0, "API-3937 waits for Sam: api #197 holds its merge "
                                                              "until `pr-watch-ctl.sh unwait api 197`. Review, Fix and Push go on."))
        self.assertEqual(self.held(), ["api #197"], "a new wait replaces the story's one mark")

    def test_a_mark_on_you_is_yours_by_your_login_or_github_name_and_merge_reads_you(self):
        """The maintainer, 2026-10-22, on a card that waited for their own name three times: "what should I do I DON'T
        UNDERSTAND". A mark whose who is you, your login, your GitHub name as the cards keep it (bin/cards/authors.py) or its
        first word is yours: the card's mark says so, and Merge's facts say "you", never the name."""
        self.config["repos"][0]["me"] = "sam-dev"
        authors.remember(self.config["state_dir"], "api", [{"number": 196, "author": {"login": "sam-dev"}}])
        authors.name(self.config["state_dir"], "github.com", {"login": "sam-dev", "name": "Sam Lee"})
        for who in ("sam-dev", "Sam Lee", "sam", "you"):
            with self.subTest(who=who):
                self.wait("api", 196, who=who)
                self.assertTrue(self.card("api", 196)["mark"]["yours"])
                self.assertEqual(self.waits_for("api", 196), "you")
        self.wait("api", 196)
        self.assertFalse(self.card("api", 196)["mark"]["yours"])
        self.assertEqual(self.waits_for("api", 196), "Lena", "someone else's: their name")

    def test_a_stack_wait_ends_where_the_chain_does_not_reach_and_never_loops(self):
        self.mine["api"][0]["base"] = "feature/API-4675"     # #195 on #197's branch: a loop, #196 under it
        self.cards(self.mine)
        self.wait("api", 196)
        self.assertEqual(self.held(), ["api #195", "api #196", "api #197"])
        self.mine["api"][2]["base"] = "fix/other"            # #197 moved onto a branch no PR of yours is from
        self.cards(self.mine)
        self.assertEqual(self.held(), ["api #196"])

    def test_unwait_lifts_a_stack_wait(self):
        self.wait("api", 196)
        self.assertEqual(waitmark.unwait(self.config, "api", 197, self.facts("api", 197), BY),
                         (0, "API-3937 waits for nobody now: Merge may merge its PRs again."))
        self.assertEqual(self.held(), [])

    def test_a_mark_kept_from_before_holds_the_whole_story(self):
        with open(os.path.join(self.config["state_dir"], waits.FILE), "w") as out:
            json.dump({"API-3937": dict(LENA, by=BY, at="2026-10-12T14:02:00Z")}, out)
        self.assertEqual(self.held(), ["api #195", "api #196", "api #197", "web #12"])
        self.assertIsNone(self.card("api", 195)["mark"]["pr"], "a story mark names no PR")

    def test_a_story_wait_on_196_marks_every_pr_of_its_story_and_no_other(self):
        self.assertEqual(self.wait("api", 196, story=True), (0, "API-3937 waits for Lena: api #195 #196 #197, web #12 hold their "
                                                    "merge until `pr-watch-ctl.sh unwait api 196`. Review, Fix and Push go on."))
        for repo_name, number in (("api", 195), ("api", 196), ("api", 197), ("web", 12)):
            with self.subTest(pr=f"{repo_name} #{number}"):
                self.assertEqual(self.waits_for(repo_name, number), "Lena", "Merge's facts: held")
                wait = self.card(repo_name, number)
                self.assertEqual((wait["ticket"], wait["mark"]["who"], wait["mark"]["what"], wait["mark"]["by"],
                                  wait["mark"]["linkName"]), ("API-3937", "Lena", LENA["what"], "API-12", "Slack"))
        self.assertIsNone(self.waits_for("api", 198), "another story")
        self.assertIsNone(self.waits_for("api", 300), "no ticket: its own")
        self.assertEqual(self.card("api", 198), {"ticket": "API-9999", "mark": None})
        self.assertEqual(self.log(), ["api PR 196: wait mark of API-3937: none → waits for Lena: which markets count as "
                                      "void? (API-12: pr-watch-ctl.sh wait)"])

    def test_unwait_on_any_pr_of_the_story_clears_it_for_all(self):
        self.wait("api", 196, story=True)
        self.assertEqual(waitmark.unwait(self.config, "web", 12, self.facts("web", 12), BY),
                         (0, "API-3937 waits for nobody now: Merge may merge its PRs again."))
        self.assertEqual([self.waits_for("api", n) for n in (195, 196, 197)], [None, None, None])
        self.assertEqual(self.log()[-1], "web PR 12: wait mark of API-3937: waits for Lena: which markets count as "
                                         "void? → none (API-12: pr-watch-ctl.sh unwait)")
        self.assertEqual(waitmark.unwait(self.config, "api", 196, self.facts("api", 196), BY),
                         (0, "API-3937 waits for nobody: nothing to clear"))
        self.assertEqual(len(self.log()), 2, "nothing cleared: no line")

    def test_a_pr_with_no_ticket_is_its_own(self):
        code, said = self.wait("api", 300, link="")
        self.assertEqual((code, said.split(":")[0]), (0, "api#300 waits for Lena"))
        self.assertEqual(self.waits_for("api", 300), "Lena")
        self.assertEqual([self.waits_for("api", n) for n in (195, 196, 198)], [None, None, None])

    def test_who_and_what_are_needed_and_a_bad_link_sets_nothing(self):
        self.assertEqual(self.wait("api", 196, who=""), (1, "say who it waits for and what: both are needed"))
        self.assertEqual(self.wait("api", 196, link="ftp://x"), (1, "the link must start with http:// or https://"))
        self.assertEqual(waits.read(self.config["state_dir"]), {})

    def test_while_jira_is_asked_for_a_pr_s_story_wait_and_unwait_are_refused_and_the_card_offers_no_form(self):
        self.wait("api", 196)
        self.asked("API-4675")                          # #197's subtask: its story not known yet
        refused = (1, "API-4675's story is not known yet: PR Watch is asking Jira. Run it again in a minute, so the "
                      "mark covers every PR of the story.")
        self.assertEqual(self.wait("api", 197, who="Sam"), refused)
        self.assertEqual(waitmark.unwait(self.config, "api", 197, self.facts("api", 197), BY), refused)
        self.assertEqual(list(waits.read(self.config["state_dir"])), ["API-3937"], "the story's mark stays as it was")
        self.assertEqual(waits.read(self.config["state_dir"])["API-3937"]["who"], "Lena")
        self.assertEqual(self.card("api", 197), {"ticket": None, "mark": None}, "no ticket: the card has no form")

    def test_the_marks_of_stories_no_open_pr_is_on_go_once_every_repo_was_read(self):
        self.wait("api", 196)
        self.wait("api", 300)
        closed = dict(self.mine, api=[pr for pr in self.mine["api"] if pr["number"] != 300])   # #300 merged
        read = lambda mine: [{"name": name, "mine": prs} for name, prs in mine.items()]  # noqa: E731
        self.assertEqual(waitmark.forget(self.config, None), [], "a repo not read: nothing goes")
        self.assertEqual(waitmark.forget(self.config, read(closed)),
                         ["api#300: no open PR of yours is on it, its wait mark cleared"])
        self.assertEqual(self.waits_for("api", 197), "Lena", "a closed PR drops nothing else's mark")
        story_closed = {"api": [pr for pr in closed["api"] if pr["number"] == 198], "web": [self.pr(13, "API-4677")]}
        self.asked("API-4677")                          # a new PR whose story is still asked: it may be API-3937
        self.assertEqual(waitmark.forget(self.config, read(story_closed)), [], "nothing goes while Jira is asked")
        ticketroot.keep(self.config, "API-4677", {"story": "API-5000", "from": "jira"})
        self.assertEqual(waitmark.forget(self.config, read(story_closed)),
                         ["API-3937: no open PR of yours is on it, its wait mark cleared"])
        self.assertEqual(waits.read(self.config["state_dir"]), {})

    def test_a_stack_wait_goes_once_its_pr_is_not_open_and_a_story_wait_stays(self):
        self.wait("api", 196)
        read = lambda mine: [{"name": name, "mine": prs} for name, prs in mine.items()]  # noqa: E731
        merged = dict(self.mine, api=[pr for pr in self.mine["api"] if pr["number"] != 196])
        self.assertEqual(waitmark.forget(self.config, read(merged)),
                         ["API-3937: api #196 is not open, its wait mark cleared"])
        self.wait("api", 196, story=True)
        self.assertEqual(waitmark.forget(self.config, read(merged)), [], "the story still has open PRs")
        self.assertEqual(self.waits_for("api", 195), "Lena")

    def test_a_pr_no_longer_open_waits_for_no_other_pr_with_no_wait_mark_set(self):
        waits.after_keep(self.config["state_dir"], "api#300", "web#45", "API-3937", "2026-10-12T14:00:00Z")
        read = lambda mine: [{"name": name, "mine": prs} for name, prs in mine.items()]  # noqa: E731
        self.assertEqual(waitmark.forget(self.config, read(self.mine)), [])
        self.assertIsNotNone(waits.after_of(self.config["state_dir"], "api#300"), "still open")
        waitmark.forget(self.config, read(dict(self.mine, api=[pr for pr in self.mine["api"] if pr["number"] != 300])))
        self.assertIsNone(waits.after_of(self.config["state_dir"], "api#300"))

    def test_the_command_line(self):
        self.assertEqual(waitmark.parsed(["wait", "api", "196", "Lena", "is it?", "--link", "https://x.io"]),
                         ("wait", "api", 196, {"who": "Lena", "what": "is it?", "link": "https://x.io", "story": False}))
        self.assertEqual(waitmark.parsed(["wait", "api", "196", "Lena", "is it?"]),
                         ("wait", "api", 196, {"who": "Lena", "what": "is it?", "link": "", "story": False}))
        for args in (["wait", "api", "196", "Lena", "is it?", "--story"],
                     ["wait", "api", "196", "Lena", "is it?", "--story", "--link", "https://x.io"],
                     ["wait", "api", "196", "Lena", "is it?", "--link", "https://x.io", "--story"]):
            with self.subTest(args=args):
                self.assertTrue(waitmark.parsed(args)[3]["story"])
        self.assertEqual(waitmark.parsed(["wait", "api", "196", "Lena", "is it?", "--story", "--link", "https://x.io"])[3]["link"],
                         "https://x.io")
        self.assertEqual(waitmark.parsed(["unwait", "api", "196"]), ("unwait", "api", 196, {}))
        for args in (["wait", "api", "196", "Lena"], ["wait", "api", "x", "Lena", "is it?"], ["unwait", "api"],
                     ["claim", "api", "196"], ["unwait", "api", "196", "--story"]):
            with self.subTest(args=args):
                self.assertIsNone(waitmark.parsed(args))

    def test_a_pr_that_is_not_one_of_your_open_prs_changes_nothing(self):
        out = io.StringIO()
        with mock.patch.object(prwatch, "load", return_value=self.config), \
                mock.patch.object(sys, "argv", ["waitmark.py", "wait", "api", "401", "Lena", "is it?"]), \
                redirect_stdout(out), self.assertRaises(SystemExit) as exit_:
            waitmark.main()
        self.assertEqual(exit_.exception.code, 1)
        self.assertEqual(out.getvalue(), "api #401 is not one of your open PRs at the last check: nothing changed\n")
        self.assertEqual(waits.read(self.config["state_dir"]), {})


if __name__ == "__main__":
    unittest.main()
