"""The ticket groups of My PRs (groups.py): from the tab's answer, the started stories and the keys the PR cards name,
one group per ticket: a ticket's own words, its story, its card and whether its session runs. Pure words, seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from tickets import groups  # noqa: E402

SITE = "https://acme.example"
CARD = {"say": "answer its question before the build.", "owner": "You:", "tone": "you", "steps": []}


def row(key, title, card=None, subtasks=None):
    return {"key": key, "title": title, "url": f"{SITE}/browse/{key}", "now": None, "card": card,
            **({"subtasks": subtasks} if subtasks is not None else {})}


def answer(*rows):
    return {"login": True, "groups": [{"id": "open", "title": "", "rows": list(rows), "fold": False}]}


class Groups(unittest.TestCase):
    def test_two_prs_of_one_ticket_one_group(self):
        """Two PRs that name ABC-1 ask for it once: one group, with the ticket's title and Jira link."""
        found = groups.groups(answer(row("ABC-1", "Cancel an order")), {}, ["ABC-1", "ABC-1"], SITE)
        self.assertEqual(list(found), ["ABC-1"])
        self.assertEqual((found["ABC-1"]["title"], found["ABC-1"]["url"], found["ABC-1"]["story"],
                          found["ABC-1"]["running"]), ("Cancel an order", f"{SITE}/browse/ABC-1", "ABC-1", False))

    def test_a_ticket_on_my_tickets_is_listed(self):
        """A ticket the tab lists gets "listed", so its My PRs card can jump to it; another team's ticket does not."""
        found = groups.groups(answer(row("ABC-1", "Cancel an order")), {}, ["ABC-1", "XYZ-9"], SITE)
        self.assertEqual((found["ABC-1"]["listed"], found["XYZ-9"]["listed"]), (True, False))

    def test_one_key_in_two_repos_one_group(self):
        """The PRs of one ticket in two repos (team-repo #118 and web #45, PR Watch's session in each) are one group."""
        cards = [{"repo": "team-repo", "number": 118, "ticket": "ABC-1"}, {"repo": "web", "number": 45, "ticket": "ABC-1"}]
        found = groups.groups(answer(row("ABC-1", "Cancel an order")), {"ABC-1": {"key": "ABC-1", "state": "started"}},
                              [card["ticket"] for card in cards], SITE)
        self.assertEqual((list(found), found["ABC-1"]["running"]), (["ABC-1"], True))

    def test_subtask_prs_group_under_story(self):
        """A subtask's group names its story; the story's row and its subtask's both read, Done folds too."""
        tree = answer(row("ABC-1", "Cancel an order", subtasks=[row("ABC-2", "Pay refunds"), row("ABC-3", "Tell users")]))
        found = groups.groups(tree, {}, ["ABC-2", "ABC-3"], SITE)
        self.assertEqual({key: (one["story"], one["title"]) for key, one in found.items()},
                         {"ABC-2": ("ABC-1", "Pay refunds"), "ABC-3": ("ABC-1", "Tell users"),
                          "ABC-1": ("ABC-1", "Cancel an order")}, "the story has its group too: its title line")

    def test_started_ticket_without_pr_has_group(self):
        """A story whose session runs has its group with no PR asking for it, with its card's words."""
        tree = answer(row("ABC-1", "Cancel an order", card=CARD))
        found = groups.groups(tree, {"ABC-1": {"key": "ABC-1", "state": "started"}}, [], SITE)
        self.assertEqual(list(found), ["ABC-1"])
        self.assertTrue(found["ABC-1"]["running"])
        self.assertEqual(found["ABC-1"]["card"]["say"], CARD["say"])

    def test_key_not_in_read_keeps_its_group(self):
        """A key the read does not have (another team's ticket) still groups its PRs, titled by its key alone."""
        found = groups.groups(answer(row("ABC-1", "Cancel an order")), {}, ["XYZ-9"], SITE)
        self.assertEqual(found["XYZ-9"], {"key": "XYZ-9", "story": "XYZ-9", "title": "", "url": f"{SITE}/browse/XYZ-9",
                                          "now": None, "card": None, "running": False,
                                          "version": "0.0", "listed": False})

    def test_group_carries_its_version(self):
        """Stop on My PRs sends the version of the ticket's states, as My tickets' press does; unknown: 0.0."""
        tree = dict(answer(row("ABC-1", "Cancel an order")), versions={"ABC-1": "3.2"})
        found = groups.groups(tree, {}, ["ABC-1", "XYZ-9"], SITE)
        self.assertEqual((found["ABC-1"]["version"], found["XYZ-9"]["version"]), ("3.2", "0.0"))


if __name__ == "__main__":
    unittest.main()
