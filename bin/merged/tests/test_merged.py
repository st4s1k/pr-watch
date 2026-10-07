"""The merged feature alone, on the test kit: the read after each check (one search, none with merged_keep 0), what
the page shows (within merged_keep, others' and yours apart, × kept across a restart), and Delete remote branch (only
a branch of the repo that is still there and no open PR is on; one DELETE to its ref; a refusal said on the
card and in the Errors panel). Seconds: no install, no dashboard, no Chrome."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import github  # noqa: E402
from kit import Kit  # noqa: E402
from merged import api  # noqa: E402
from merged import read  # noqa: E402

NOW = "2026-10-07T16:00:00Z"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com", "me": "me"}]
DELETE = ("api", "-X", "DELETE", "repos/acme/api/git/refs/heads/feature/export")
BASED = ("api", "repos/acme/api/pulls?state=open&base=feature%2Fexport&per_page=10")
OPENED_FROM = ("api", "repos/acme/api/pulls?state=open&head=acme:feature%2Fexport&per_page=10")


def node(number=215, merged="2026-10-07T14:00:00Z", author="lena", branch="feature/export", head="c0ffee1", **more):
    """One merged PR as the search answers it; its branch still there, at the head it merged with."""
    return dict({"number": number, "title": f"PR {number}", "url": f"https://github.com/acme/api/pull/{number}",
                 "mergedAt": merged, "isCrossRepository": False, "headRefName": branch, "headRefOid": head,
                 "repository": {"nameWithOwner": "acme/api"}, "author": {"login": author, "name": "Lena Kim"},
                 "mergedBy": {"login": "sam"}, "headRef": {"target": {"oid": head, "history": {"nodes": [{"oid": head}]}}}},
                **more)


def found(*nodes):
    return {"data": {"search": {"nodes": list(nodes)}}}


class Merged(unittest.TestCase):

    def kit(self, nodes=(), keep=86400, answers=None):
        """A host with the feature plugged in; answers: the fake gh's answers by the call's words, the search's
        besides (tuples: never ** keywords)."""
        kit = Kit(at=NOW, config={"repos": REPOS, "merged_keep": keep, "me": "me"},
                  answers={("api", "graphql"): found(*nodes), **(answers or {})}).plug(api)
        self.addCleanup(kit.close)
        return kit

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())

    def shown(self, kit, open_repos=()):
        return api.cards(kit, kit.config(), list(open_repos))

    def searched(self, kit):
        """The q of the last search."""
        return next(word for word in kit.github.calls[-1][1] if word.startswith("q="))

    def writes(self, kit):
        return [words for _, words, _ in kit.github.calls if github.is_write(words)]

    def restarted(self, kit, nodes):
        """The numbers of others' merged PRs a new host on the same state folder shows after its first check."""
        again = Kit(at=NOW, config={"repos": REPOS, "merged_keep": 86400}, answers={("api", "graphql"): found(*nodes)})
        self.addCleanup(again.close)
        again.settings_now["state_dir"] = kit.state_dir
        again.plug(api)
        again.fire("check", again.config(), kit.state_dir, again.clock.stamp())
        self.assertEqual(self.writes(again), [])
        return [pr["number"] for pr in api.cards(again, again.config(), [])["prs"]]

    def test_a_pr_merged_2_h_ago_shows_one_merged_2_d_ago_only_with_merged_keep_3_d(self):
        recent, old = node(215), node(190, merged="2026-10-05T16:00:00Z")
        kit = self.kit([recent, old])
        self.check(kit)
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [215])
        card = self.shown(kit)["prs"][0]
        self.assertEqual((card["mergedAt"], card["mergedBy"], card["author"], card["branchState"]),
                         ("2026-10-07T14:00:00Z", "sam", "lena", "there"))
        self.assertEqual(len(kit.github.calls), 1, "one search")
        self.assertIn("merged:>=2026-10-06T16:00:00Z", self.searched(kit), "from now − merged_keep")
        self.assertIn("repo:acme/api", self.searched(kit))
        kit.settings_now["merged_keep"] = 3 * 86400
        self.check(kit)
        self.assertIn("merged:>=2026-10-04T16:00:00Z", self.searched(kit))
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [215, 190], "newest first")
        self.assertEqual(self.writes(kit), [])

    def test_your_own_merged_pr_goes_to_my_prs_not_quiet(self):
        kit = self.kit([node(215), node(199, author="me", merged="2026-10-07T15:00:00Z")])
        self.check(kit)
        shown = self.shown(kit)
        self.assertEqual(([pr["number"] for pr in shown["prs"]], [pr["number"] for pr in shown["mine"]]), ([215], [199]))
        self.assertEqual(shown["keep"], 86400)

    def test_remove_takes_it_off_the_page_and_a_restart_keeps_it_off_with_nothing_written_on_github(self):
        kit = self.kit([node(215), node(216)])
        self.check(kit)
        status, said = kit.routes()["POST", api.REMOVE]({"repo": "api", "pr": 215}, kit.state_dir)
        self.assertEqual((status, said["ok"]), (200, True))
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [216])
        self.assertEqual(self.restarted(kit, [node(215), node(216)]), [216], "still gone")
        self.assertEqual(self.writes(kit), [])
        self.assertEqual(kit.routes()["POST", api.REMOVE]({"repo": "api", "pr": "215"}, kit.state_dir)[0], 400)
        self.assertEqual(kit.routes()["POST", api.REMOVE]({"repo": "api", "pr": 999}, kit.state_dir)[0], 404)

    def test_clear_all_takes_each_off_the_page_a_restart_keeps_them_off_and_only_a_new_merge_shows(self):
        """Item: "Merged PRs on All are one short list with Clear all": the list on this page only, nothing on GitHub;
        the PRs stay gone until a new merge."""
        kit = self.kit([node(215), node(216)])
        self.check(kit)
        clear = kit.routes()["POST", api.CLEAR]
        status, said = clear({"prs": [{"repo": "api", "pr": 215}, {"repo": "api", "pr": 216}]}, kit.state_dir)
        self.assertEqual((status, said["ok"], said["message"]), (200, True, "Removed 2 from this page; nothing changed on GitHub"))
        self.assertEqual(self.shown(kit)["prs"], [])
        self.assertEqual(self.restarted(kit, [node(215), node(216)]), [], "a reload, a restart: still empty")
        kit.github.answers[("api", "graphql")] = found(node(215), node(216), node(217, merged="2026-10-07T15:30:00Z"))
        self.check(kit)
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [217], "a new merge shows")
        status, said = clear({"prs": [{"repo": "api", "pr": 217}, {"repo": "api", "pr": 999}]}, kit.state_dir)
        self.assertEqual((status, said["ok"], said["message"]), (404, False, "Removed 1 of 2 from this page; nothing changed on "
                                                                          "GitHub; api#999 is not a merged PR on this page"))
        self.assertEqual([(one["repo"], one["pr"], one["ok"]) for one in said["results"]], [("api", 217, True), ("api", 999, False)])
        self.assertEqual(self.shown(kit)["prs"], [])
        for wrong in ({}, {"prs": []}, {"prs": "api#215"}, {"prs": [{"repo": "api", "pr": "215"}]}, {"prs": ["api#215"]}):
            self.assertEqual(clear(wrong, kit.state_dir)[0], 400, wrong)
        self.assertEqual(self.writes(kit), [])

    def test_who_merged_it_says_you_for_your_login(self):
        kit = self.kit([node(215), node(216, mergedBy={"login": "me"}), node(217, mergedBy=None)])
        self.check(kit)
        self.assertEqual({pr["number"]: pr["byYou"] for pr in self.shown(kit)["prs"]}, {215: False, 216: True, 217: False})

    def test_merged_keep_0_reads_nothing_and_shows_nothing(self):
        kit = self.kit([node(215)])
        self.check(kit)
        kit.settings_now["merged_keep"] = 0
        calls = len(kit.github.calls)
        self.check(kit)
        self.assertEqual(kit.github.calls[calls:], [])
        self.assertEqual(self.shown(kit), {"prs": [], "mine": [], "keep": 0})
        self.assertFalse(os.path.exists(read.path(kit.state_dir)))

    def test_a_pr_still_open_on_the_cards_or_in_a_repo_no_longer_watched_is_not_shown(self):
        kit = self.kit([node(215), node(216)])
        self.check(kit)
        self.assertEqual([pr["number"] for pr in self.shown(kit, [{"name": "api", "prs": [{"number": 216}], "mine": []}])["prs"]],
                         [215], "the cards still have 216 open: not twice")
        kit.settings_now["repos"] = []
        self.assertEqual(self.shown(kit)["prs"], [])

    def test_the_branch_says_what_it_allows_there_deleted_a_fork_s_or_an_open_pr_on_it(self):
        gone = node(216, headRef=None)
        fork = node(217, isCrossRepository=True)
        kit = self.kit([node(215), gone, fork, node(218, branch="feature/base")])
        self.check(kit)
        open_repos = [{"name": "api", "prs": [{"number": 231, "base": "feature/base"}], "mine": []}]
        states = {pr["number"]: (pr["branchState"], pr["usedBy"]) for pr in self.shown(kit, open_repos)["prs"]}
        self.assertEqual(states, {215: ("there", []), 216: ("deleted", []), 217: ("fork", []), 218: ("used", [231])})
        yours = [{"name": "api", "prs": [], "mine": [{"number": 240, "base": "main", "branch": "feature/export"}]}]
        self.assertEqual(self.shown(kit, yours)["prs"][0]["usedBy"], [240], "your open PR opened from the same branch")

    def test_commits_pushed_after_the_merge_are_named_newest_first(self):
        history = {"nodes": [{"oid": "aaaaaaa111", "messageHeadline": "Fix the header"},
                             {"oid": "bbbbbbb222", "messageHeadline": "Rename"}, {"oid": "c0ffee1"}]}
        kit = self.kit([node(215, headRef={"target": {"oid": "aaaaaaa111", "history": history}})])
        self.check(kit)
        card = self.shown(kit)["prs"][0]
        self.assertEqual((card["newCommits"], card["moreCommits"]),
                         ([{"sha": "aaaaaaa", "title": "Fix the header"}, {"sha": "bbbbbbb", "title": "Rename"}], False))
        pushed_over = {"nodes": [{"oid": f"{n:07d}", "messageHeadline": str(n)} for n in range(read.HISTORY)]}
        self.assertEqual(read.commits(node(215, headRef={"target": {"oid": "0000000", "history": pushed_over}}))[1], True,
                         "its merged head not among them: more than these")

    def test_delete_makes_one_delete_call_to_that_ref_and_the_card_says_branch_deleted(self):
        kit = self.kit([node(215)], answers={BASED: [], OPENED_FROM: [], DELETE: {}})
        self.check(kit)
        status, said = kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)
        self.assertEqual((status, said), (200, {"ok": True, "message": "Deleted feature/export on GitHub"}))
        self.assertEqual(self.writes(kit), [DELETE])
        self.assertEqual(self.shown(kit)["prs"][0]["branchState"], "deleted")
        self.assertEqual(len(kit.lines), 1, "one line in actions.log")
        self.assertEqual(kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)[1]["ok"], True)
        self.assertEqual(self.writes(kit), [DELETE], "deleted once: never again")

    def test_a_branch_another_open_pr_is_on_or_a_fork_s_is_never_deleted(self):
        kit = self.kit([node(215), node(217, isCrossRepository=True)], answers={BASED: [{"number": 231}], OPENED_FROM: [], DELETE: {}})
        self.check(kit)
        status, said = kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)
        self.assertEqual((status, said["ok"]), (409, False))
        self.assertIn("#231 is open on feature/export", said["message"])
        self.assertEqual(kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 217}, kit.state_dir)[0], 409)
        kit.github.answers.update({BASED: [], OPENED_FROM: [{"number": 240}]})   # a new PR opened from the same branch
        status, said = kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)
        self.assertEqual((status, said["message"]), (409, "Not deleted: #240 is open on feature/export; GitHub would close it"))
        self.assertEqual(self.writes(kit), [])

    def test_delete_merged_branches_deletes_each_once_and_keeps_one_an_open_pr_is_on(self):
        """Item: "Delete merged branches…" deletes them, each as Delete remote branch does: one an open PR is on is
        kept; only on the Mac."""
        other = ("api", "-X", "DELETE", "repos/acme/api/git/refs/heads/feature/other")
        based_on_other = ("api", "repos/acme/api/pulls?state=open&base=feature%2Fother&per_page=10")
        on_other = {based_on_other: [{"number": 231}], other: {},
                    ("api", "repos/acme/api/pulls?state=open&head=acme:feature%2Fother&per_page=10"): []}
        kit = self.kit([node(215), node(216, branch="feature/other")], answers={BASED: [], OPENED_FROM: [], DELETE: {}, **on_other})
        self.check(kit)
        both = {"prs": [{"repo": "api", "pr": 215}, {"repo": "api", "pr": 216}, {"repo": "api", "pr": 215}]}
        status, said = kit.routes()["POST", api.BRANCHES](both, kit.state_dir)
        self.assertEqual((status, said["ok"], said["message"]),
                         (409, False, "Deleted 1 of 2 merged branches on GitHub; Not deleted: #231 is open on feature/other; "
                                      "GitHub would close it"), "each PR once")
        self.assertEqual(self.writes(kit), [DELETE], "only the branch no open PR is on")
        self.assertEqual({pr["number"]: pr["branchState"] for pr in self.shown(kit)["prs"]}, {215: "deleted", 216: "there"})
        kit.github.answers[based_on_other] = []                # #231 merged meanwhile
        status, said = kit.routes()["POST", api.BRANCHES]({"prs": [{"repo": "api", "pr": 216}]}, kit.state_dir)
        self.assertEqual((status, said["message"]), (200, "Deleted 1 merged branch on GitHub"))
        self.assertEqual(self.writes(kit), [DELETE, other])
        self.assertEqual(kit.routes()["POST", api.BRANCHES]({"prs": []}, kit.state_dir)[0], 400)
        self.assertIn(api.BRANCHES, api.LOCAL, "never from the phone")

    def test_a_refusal_is_one_line_on_the_card_and_one_errors_record(self):
        refused = RuntimeError("gh api: Cannot delete this protected branch (HTTP 422)")
        kit = self.kit([node(215)], answers={BASED: [], OPENED_FROM: [], DELETE: refused})
        self.check(kit)
        kit.reported.clear()
        status, said = kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)
        self.assertEqual((status, said["ok"]), (502, False))
        card = self.shown(kit)["prs"][0]
        self.assertEqual((card["branchState"], card["refused"]),
                         ("there", "gh api: Cannot delete this protected branch (HTTP 422)"))
        self.assertEqual([(kind, args[:2]) for kind, args, _ in kit.reported], [("report", (read.SOURCE, "error"))])
        self.assertEqual(self.writes(kit), [DELETE], "tried once")

    def test_a_branch_deleted_elsewhere_meanwhile_reads_as_deleted(self):
        kit = self.kit([node(215)], answers={BASED: [], OPENED_FROM: [], DELETE: RuntimeError("gh api: Reference does not exist (HTTP 422)")})
        self.check(kit)
        self.assertEqual(kit.routes()["POST", api.BRANCH]({"repo": "api", "pr": 215}, kit.state_dir)[0], 200)
        self.assertEqual(self.shown(kit)["prs"][0]["branchState"], "deleted")

    def test_a_failed_search_keeps_the_last_read_one_record_unless_the_check_says_it_already(self):
        kit = self.kit([node(215)])
        self.check(kit)
        kit.github.answers[("api", "graphql")] = RuntimeError("gh api graphql: Something went wrong while executing your query")
        kit.reported.clear()
        self.check(kit)
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [215], "as last read")
        self.assertEqual([kind for kind, _, _ in kit.reported], ["report"])
        kit.github.answers[("api", "graphql")] = RuntimeError("gh api graphql: dial tcp 10.0.0.1:443: i/o timeout")
        kit.reported.clear()
        self.check(kit)
        self.assertEqual(kit.reported, [], "out of reach: the check's chip says it, and nothing was read to recover")
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [215])
        kit.github.answers[("api", "graphql")] = found(node(215))
        self.check(kit)
        self.assertEqual([kind for kind, _, _ in kit.reported], ["recovered"], "every search answered")

    def test_a_repo_github_cannot_search_leaves_the_others_read_and_makes_no_record_of_its_own(self):
        web = {"name": "web", "repo": "acme/web", "host": "github.com", "me": "me"}
        asked = lambda repos: ("api", "graphql", "-f", f"query={read.QUERY}", "-f",
                               f"q={read.query(repos, '2026-10-06T16:00:00Z')}")
        refused = RuntimeError("gh api graphql: GraphQL: The listed users and repositories cannot be searched either "
                               "because the resources do not exist or you do not have permission to view them. (search)")
        kit = Kit(at=NOW, config={"repos": REPOS + [web], "merged_keep": 86400},
                  answers={asked(REPOS + [web]): refused, asked([web]): refused, asked(REPOS): found(node(215))}).plug(api)
        self.addCleanup(kit.close)
        self.check(kit)
        self.assertEqual([pr["number"] for pr in self.shown(kit)["prs"]], [215], "api's merged PR still shows")
        self.assertEqual(len(kit.github.calls), 3, "together, then each alone")
        self.assertEqual(kit.reported, [], "the check says the missing repo itself")

    def test_off_closes_its_record(self):
        kit = self.kit([node(215)])
        kit.settings_now["merged_keep"] = 0
        self.check(kit)
        self.assertEqual([(kind, args[:2]) for kind, args, _ in kit.reported], [("recovered", (read.SOURCE, read.FAILED))])


if __name__ == "__main__":
    unittest.main()
