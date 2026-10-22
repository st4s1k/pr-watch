"""The waits feature alone, on the test kit: a mark per ticket made from who and what (both needed, each on one line)
and a link (only http or https), holding the PR it was set on and the PRs stacked on it, or with "story" every PR of
the ticket (a mark kept from before: the story too), set, replaced and cleared, each change one line in actions.log; a PR's ticket keys
find it (the story first); the marks of tickets no open PR is on go, and no other; the card's mark with its link's
name; the card's form and its Clear (its two addresses). Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
import typecheck  # noqa: E402
from automerge import api as automerge  # noqa: E402
from waits import api  # noqa: E402

NOW = "2026-10-12T14:02:00Z"
LENA = {"who": "Lena", "what": "which markets count as void?", "link": "https://acme.slack.com/archives/C1/p1"}
WHERE = ("api", 196, "API-12: pr-watch-ctl.sh wait")
SET_LINE = "api PR 196: wait mark of API-3937: none → waits for Lena: which markets count as void? ({})"


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))
                                and getattr(value, "__module__", "") == api.__name__),
                         ["after_clear", "after_forget", "after_keep", "after_of", "after_settle", "card", "clear", "forget", "holds",
                          "of", "put", "read", "register", "waits_for"],
                         "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("waits")
        self.assertEqual(code, 0, said)


class Marks(unittest.TestCase):

    def setUp(self):
        self.kit = Kit(at=NOW).plug(api)
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir

    def put(self, ticket="API-3937", by="API-12", **said):
        return api.put(self.state, self.kit.logged, WHERE, ticket, dict(LENA, **said), by, NOW)

    def test_who_and_what_are_needed_each_on_one_line_and_a_link_only_http_or_https(self):
        self.assertEqual(self.put(who="  Lena ", what="which markets\n  count as void?", link=""),
                         ({"who": "Lena", "what": "which markets count as void?", "link": "", "by": "API-12", "at": NOW,
                           "pr": "api#196"}, ""), "a mark holds the PR it was set on and the PRs on it")
        self.assertNotIn("pr", self.put(story=True)[0], "a story mark names no PR")
        self.kit.lines.clear()
        for who, what in (("", "is it?"), ("Lena", "  "), (None, None)):
            with self.subTest(who=who, what=what):
                self.assertEqual(self.put(ticket="API-1", who=who, what=what),
                                 (None, "say who it waits for and what: both are needed"))
        for link in ("javascript:alert(1)", "slack.com/x", "https://"):
            with self.subTest(link=link):
                self.assertEqual(self.put(ticket="API-1", link=link), (None, "the link must start with http:// or https://"))
        self.assertNotIn("API-1", api.read(self.state), "nothing set")
        self.assertEqual(self.kit.lines, [], "nothing logged")
        self.assertEqual(self.put(ticket="API-2", who="L" * 80)[0]["who"], "L" * 60, "kept short")

    def test_a_ticket_s_mark_is_set_replaced_and_cleared_each_change_one_line(self):
        first, _ = self.put()
        self.assertEqual(api.read(self.state), {"API-3937": first})
        second, _ = self.put(who="Sam")
        self.assertEqual(api.read(self.state), {"API-3937": second}, "a new mark replaces it")
        self.assertEqual(api.clear(self.state, self.kit.logged, WHERE, "API-3937"), second)
        self.assertEqual(api.read(self.state), {})
        self.assertIsNone(api.clear(self.state, self.kit.logged, WHERE, "API-3937"), "nothing to clear")
        self.assertEqual(self.kit.lines, [
            SET_LINE.format(WHERE[2]),
            "api PR 196: wait mark of API-3937: waits for Lena: which markets count as void? → waits for Sam: which "
            "markets count as void? (API-12: pr-watch-ctl.sh wait)",
            "api PR 196: wait mark of API-3937: waits for Sam: which markets count as void? → none (API-12: "
            "pr-watch-ctl.sh wait)"], "as settings.log says a change; nothing cleared: no line")

    def test_a_pr_finds_its_story_s_mark_first(self):
        story, _ = self.put()
        own, _ = self.put(ticket="API-4674", who="Sam")
        marks = api.read(self.state)
        self.assertEqual(api.of(marks, ["API-3937", "API-4674"]), ("API-3937", story))
        self.assertEqual(api.of(marks, ["API-9999", "API-4674"]), ("API-4674", own))
        self.assertIsNone(api.of(marks, ["api#12"]))

    def test_the_marks_of_tickets_no_open_pr_is_on_go_and_no_other(self):
        self.put()
        self.put(ticket="api#12", who="Sam")
        self.assertEqual(api.forget(self.state, {"API-3937", "API-4674", "api#196"}, {"api#196"}), ["api#12"])
        self.assertEqual(list(api.read(self.state)), ["API-3937"])
        self.assertEqual(api.forget(self.state, {"API-3937"}, {"api#195"}), ["API-3937"], "its PR is not open")
        self.put(story=True)
        self.assertEqual(api.forget(self.state, {"API-3937"}, set()), [], "a story mark stays while the story is open")

    def test_a_mark_holds_its_pr_and_the_prs_stacked_on_it_or_with_story_every_pr(self):
        mark, _ = self.put()
        mine = [{"number": 195, "branch": "a", "base": "main"}, {"number": 196, "branch": "b", "base": "a"},
                {"number": 197, "branch": "c", "base": "b"}, {"number": 198, "branch": "d", "base": "c"},
                {"number": 199, "branch": "e", "base": "main"}, {"number": 200, "branch": "b", "base": "e", "fork": True},
                {"number": 201, "branch": "f", "base": "b"}]
        held = lambda found, name="api": [pr["number"] for pr in mine if api.holds(found, name, pr["number"], mine)]  # noqa: E731
        self.assertEqual(held(mark), [196, 197, 198, 201], "its own, and each PR whose base chain reaches it; a fork's "
                                                            "branch b is another repo's, not #196's")
        self.assertEqual(held(mark, "web"), [], "another repo's PRs: never on it")
        self.assertEqual(held(dict(mark, pr="api#199")), [199, 200], "a fork's PR on its branch is on it")
        self.assertEqual(held(self.put(story=True)[0]), [195, 196, 197, 198, 199, 200, 201])
        self.assertEqual(held({"who": "Lena", "what": "?", "link": "", "by": "you", "at": NOW}),
                         [195, 196, 197, 198, 199, 200, 201], "a mark kept from before: the story")
        loop = [{"number": 1, "branch": "x", "base": "y"}, {"number": 2, "branch": "y", "base": "x"}]
        self.assertFalse(api.holds(dict(mark, pr="api#9"), "api", 1, loop), "a loop ends")

    def test_the_card_says_its_ticket_and_the_mark_with_its_link_s_name(self):
        mark, _ = self.put()
        self.assertEqual(api.card("API-3937", None), {"ticket": "API-3937", "mark": None})
        self.assertEqual(api.card(None, None), {"ticket": None, "mark": None}, "Jira asked: no form")
        self.assertEqual(api.card("API-3937", ("API-4674", mark)),
                         {"ticket": "API-3937", "mark": dict(mark, ticket="API-4674", linkName="Slack", yours=False)})
        story = {key: value for key, value in mark.items() if key != "pr"}
        self.assertIsNone(api.card("A", ("A", story))["mark"]["pr"], "a story mark: no PR")
        names = {"https://acme.atlassian.net/browse/API-1": "Jira", "https://jira.acme.io/browse/API-1": "Jira",
                 "https://github.com/acme/api/issues/3": "GitHub", "https://www.example.org/q": "example.org", "": ""}
        for link, name in names.items():
            with self.subTest(link=link):
                self.assertEqual(api.card("A", ("A", dict(mark, link=link)))["mark"]["linkName"], name)

    def test_a_mark_on_you_is_yours_by_you_your_login_your_name_or_its_first_word(self):
        """The maintainer, 2026-10-22, on a card that waited for their own name three times: "what should I do I DON'T
        UNDERSTAND". A mark whose who is you is yours: the card says your move, Merge "held: your go"."""
        mark, _ = self.put()
        you = ("sam-dev", "Sam Lee")
        for who in ("you", "You", "sam-dev", "SAM-DEV", "Sam Lee", "sam  lee", "Sam", "sam"):
            with self.subTest(who=who):
                found = api.card("A", ("A", dict(mark, who=who)), you)["mark"]
                self.assertTrue(found["yours"])
                self.assertEqual(api.waits_for(found), "you")
        for who in ("Lena", "Samantha", "Lee", "sam-dev-2"):
            with self.subTest(who=who):
                found = api.card("A", ("A", dict(mark, who=who)), you)["mark"]
                self.assertFalse(found["yours"])
                self.assertEqual(api.waits_for(found), who, "someone else's: today's words")
        self.assertTrue(api.card("A", ("A", dict(mark, who="you")))["mark"]["yours"], "you: yours with no name known")
        self.assertIsNone(api.waits_for(None), "no mark: nobody")


def look(number, state):
    """after_settle()'s look: the first repo's newest PR of the ticket."""
    return lambda repo, key, since: {"number": number, "state": state}


class After(unittest.TestCase):
    """A PR kept after another of its ticket (the plan's Merges first): it waits for that one's merge."""

    def setUp(self):
        self.kit = Kit(at=NOW).plug(api)
        self.addCleanup(self.kit.close)
        self.state = self.kit.state_dir

    def test_after_goes_when_the_first_merges(self):
        self.assertTrue(api.after_keep(self.state, "team-repo#118", "web#45", "ABC-1", NOW))
        self.assertFalse(api.after_keep(self.state, "team-repo#118", "web#9", "ABC-1", NOW), "kept once")
        self.assertEqual(api.after_of(self.state, "team-repo#118"), {"pr": "web #45", "closed": False})
        facts = dict(number=118, base="main", reviewDecision="APPROVED", ci={"state": "green"}, mergeable="MERGEABLE",
                     behind=0, approvedAt=["h"], head="h")
        self.assertEqual(automerge.waits(dict(facts, after=api.after_of(self.state, "team-repo#118")), "main"),
                         ("held", "held: waits for web #45 to merge"))
        api.after_settle(self.state, self.kit.logged, look(45, "open"))
        self.assertEqual((api.after_of(self.state, "team-repo#118")["closed"], self.kit.lines), (False, []))
        api.after_settle(self.state, self.kit.logged, look(45, "merged"))
        self.assertIsNone(api.after_of(self.state, "team-repo#118"))
        self.assertEqual(self.kit.lines, ["team-repo#118 no longer waits: web #45 merged"])
        self.assertEqual(automerge.waits(dict(facts, after=api.after_of(self.state, "team-repo#118")), "main"),
                         ("ready", "merges when approved and green"), "the next row")

    def test_a_first_pr_closed_unmerged_holds_it_until_you_clear_it(self):
        api.after_keep(self.state, "team-repo#118", "web#45", "ABC-1", NOW)
        api.after_settle(self.state, self.kit.logged, look(45, "closed"))
        self.assertEqual(api.after_of(self.state, "team-repo#118"), {"pr": "web #45", "closed": True})
        self.assertEqual(self.kit.routes()["POST", api.AFTER_CLEAR]({"repo": "team-repo", "pr": 118}, self.state),
                         (200, {"ok": True, "message": "team-repo #118 waits for no other PR now"}))
        self.assertIsNone(api.after_of(self.state, "team-repo#118"))


    def test_a_wait_kept_before_the_first_pr_opens_takes_its_number(self):
        api.after_keep(self.state, "team-repo#118", "web", "ABC-1", NOW, since="2026-10-12T13:00:00Z")
        api.after_keep(self.state, "team-repo#119", "web", "ABC-2", NOW)
        self.assertEqual(api.after_of(self.state, "team-repo#118"), {"pr": "web's PR", "closed": False})
        asked = []

        def first(repo, key, since):
            asked.append((repo, key, since))
            return {"number": 45, "state": "open"} if key == "ABC-1" else None
        api.after_settle(self.state, self.kit.logged, first)
        self.assertEqual(sorted(asked), [("web", "ABC-1", "2026-10-12T13:00:00Z"), ("web", "ABC-2", "")],
                         "each its own ticket, after its own time")
        self.assertEqual(api.after_of(self.state, "team-repo#119"), {"pr": "web's PR", "closed": False})
        self.assertEqual((api.after_of(self.state, "team-repo#118"), self.kit.lines),
                         ({"pr": "web #45", "closed": False}, []), "its number, no line")
        api.after_settle(self.state, self.kit.logged, look(44, "merged"))
        self.assertIsNotNone(api.after_of(self.state, "team-repo#118"), "an older PR of the key is not it")

    def test_a_pr_no_longer_open_waits_for_nothing(self):
        api.after_keep(self.state, "team-repo#118", "web#45", "ABC-1", NOW)
        self.assertEqual(api.after_forget(self.state, {"web#45"}), ["team-repo#118"])
        self.assertIsNone(api.after_of(self.state, "team-repo#118"))


class Routes(unittest.TestCase):
    """The card's form (the ⋯ menu's Waits for someone…) and the Clear on the mark's line."""

    def setUp(self):
        self.kit = Kit(at=NOW).plug(api)
        self.addCleanup(self.kit.close)
        self.routes = self.kit.routes()

    def post(self, path, body):
        return self.routes["POST", path](body, self.kit.state_dir)

    def test_the_card_s_form_sets_the_mark_and_its_clear_takes_it_off(self):
        self.assertEqual(self.post(api.SET, dict(LENA, ticket="API-3937", repo="api", pr=196)),
                         (200, {"ok": True, "message": "api #196 and the PRs on it wait for Lena: Merge holds them until "
                                                       "you clear it"}))
        self.assertEqual(api.read(self.kit.state_dir), {"API-3937": dict(LENA, by="you", at=NOW, pr="api#196")},
                         "the card says you; this PR and the ones on it, by default")
        self.post(api.CLEAR, {"ticket": "API-3937", "repo": "api", "pr": 196})
        self.kit.lines.clear()
        self.assertEqual(self.post(api.SET, dict(LENA, ticket="API-3937", repo="api", pr=196, story=True)),
                         (200, {"ok": True, "message": "API-3937 waits for Lena: Merge holds its PRs until you clear it"}))
        self.assertEqual(api.read(self.kit.state_dir), {"API-3937": dict(LENA, by="you", at=NOW)}, "the whole story")
        self.assertEqual(self.kit.lines, [SET_LINE.format("dashboard: its My PRs card")])
        clear = {"ticket": "API-3937", "repo": "api", "pr": 196}
        self.assertEqual(self.post(api.CLEAR, clear), (200, {"ok": True, "message": "API-3937 waits for nobody now"}))
        self.assertEqual(api.read(self.kit.state_dir), {})
        self.assertEqual(len(self.kit.lines), 2, "one line each")
        self.assertEqual(self.post(api.CLEAR, clear), (200, {"ok": True, "message": "API-3937 had no wait mark"}))
        self.assertEqual(len(self.kit.lines), 2, "nothing cleared: no line")

    def test_a_request_with_no_ticket_a_pr_that_is_no_number_or_no_who_changes_nothing(self):
        self.assertEqual(self.post(api.SET, dict(LENA, repo="api", pr=196))[0], 400)
        self.assertEqual(self.post(api.SET, dict(LENA, ticket="API-3937", repo="api", pr="196"))[0], 400)
        self.assertEqual(self.post(api.CLEAR, {"ticket": "", "repo": "api", "pr": 196})[0], 400)
        self.assertEqual(self.post(api.SET, dict(LENA, who=" ", ticket="API-3937", repo="api", pr=196)),
                         (400, {"ok": False, "message": "say who it waits for and what: both are needed"}))
        self.assertEqual((api.read(self.kit.state_dir), self.kit.lines), ({}, []))


if __name__ == "__main__":
    unittest.main()
