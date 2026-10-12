"""The branches on origin that name your tickets' keys (branches.py): looked for at the check after each Jira read that
worked, in every watched repo, page by page; a key named on its own in any case; a repo that fails keeps what it had
and is reported unless the check says it; no repo or no ticket asks nothing. On the test kit, the fake GitHub;
seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, branches, read  # noqa: E402

REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com"}, {"name": "web", "repo": "acme/web", "host": "github.com"}]
ASK = ("api", "graphql", "-f", f"query={branches.QUERY}", "-f")


def asked(owner_name, after=None):
    owner, name = owner_name.split("/")
    return ASK + (f"owner={owner}", "-f", f"name={name}") + (("-f", f"after={after}") if after else ())


def page(*names, after=None):
    return {"data": {"repository": {"refs": {"pageInfo": {"hasNextPage": bool(after), "endCursor": after},
                                             "nodes": [{"name": name} for name in names]}}}}


class Branches(unittest.TestCase):

    def kit(self, answers, repos=REPOS):
        kit = Kit(config={"repos": repos}, answers=answers).plug(api)
        self.addCleanup(kit.close)
        return kit

    def jira_read(self, kit, at, *keys):
        files.write_json(read.path(kit.state_dir), {"at": at, "rows": [{"key": key} for key in keys]})

    def check(self, kit):
        kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())
        return branches.kept(kit.state_dir)

    def test_after_a_jira_read_every_repo_is_read_page_by_page(self):
        kit = self.kit({asked("acme/api"): page("main", "feature/abc-7-cancel", after="c1"),
                        asked("acme/api", "c1"): page("ABC-70-other", "ABC-8"),
                        asked("acme/web"): page("abc-8-ui")})
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7", "ABC-8", "ABC-9")
        self.assertEqual(self.check(kit), {"ABC-7": [{"repo": "api", "branch": "feature/abc-7-cancel"}],
                                           "ABC-8": [{"repo": "api", "branch": "ABC-8"}, {"repo": "web", "branch": "abc-8-ui"}]})
        self.assertEqual(len(kit.github.calls), 3, "two pages of api, one of web")
        self.assertEqual(files.read_json(branches.path(kit.state_dir))["read"], "2026-10-06T09:55:00Z")

    def test_only_a_new_jira_read_looks_again(self):
        kit = self.kit({asked("acme/api"): page("abc-7"), asked("acme/web"): page()})
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7")
        self.check(kit)
        self.check(kit)
        self.assertEqual(len(kit.github.calls), 2, "the same read: no second look")
        self.jira_read(kit, "2026-10-06T10:00:00Z", "ABC-7")
        kit.github.answers[asked("acme/api")] = page("main")
        self.assertEqual(self.check(kit), {}, "the branch is gone")
        self.assertEqual(len(kit.github.calls), 4)

    def test_a_repo_that_fails_keeps_its_branches_and_only_its_own_failures_are_reported(self):
        kit = self.kit({asked("acme/api"): page("abc-7-a"), asked("acme/web"): page("abc-7-b")})
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7")
        self.check(kit)
        kit.github.answers[asked("acme/web")] = RuntimeError("gh api graphql: HTTP 500: Something went wrong")
        kit.github.answers[asked("acme/api")] = page("main")
        self.jira_read(kit, "2026-10-06T10:00:00Z", "ABC-7")
        self.assertEqual(self.check(kit), {"ABC-7": [{"repo": "web", "branch": "abc-7-b"}]}, "web keeps what it had")
        reported = [args for kind, args, _ in kit.reported if kind == "report"]
        self.assertEqual([args[:2] for args in reported], [("My tickets", "warning")])
        self.assertIn("web: ", reported[0][2])
        healed = len([1 for kind, _, _ in kit.reported if kind == "recovered"])   # the first look's
        for at, said in (("2026-10-06T10:05:00Z", "dial tcp: lookup api.github.com: no such host"),
                         ("2026-10-06T10:06:00Z", "HTTP 403: API rate limit exceeded for user"),
                         ("2026-10-06T10:07:00Z", "HTTP 401: Bad credentials")):
            kit.github.answers[asked("acme/web")] = RuntimeError(f"gh api graphql: {said}")
            self.jira_read(kit, at, "ABC-7")
            self.check(kit)
        self.assertEqual(len([1 for kind, _, _ in kit.reported if kind == "report"]), 1,
                         "the check's chip says the network, the rate limit and the login")
        self.assertEqual(len([1 for kind, _, _ in kit.reported if kind == "recovered"]), healed,
                         "not working again while a repo still fails")
        kit.github.answers[asked("acme/web")] = page()
        self.jira_read(kit, "2026-10-06T10:10:00Z", "ABC-7")
        self.assertEqual(self.check(kit), {})
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "recovered"][-1],
                         ("My tickets", branches.FAILED))

    def test_a_full_disk_is_reported_and_the_check_goes_on(self):
        kit = self.kit({asked("acme/api"): page("abc-7"), asked("acme/web"): page()})
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7")
        folder = os.path.dirname(branches.path(kit.state_dir))
        os.chmod(folder, 0o500)
        self.addCleanup(os.chmod, folder, 0o700)
        self.assertEqual(self.check(kit), {}, "nothing kept")
        self.assertEqual(branches.fresh(kit, kit.config(), kit.state_dir),
                         {"ABC-7": [{"repo": "api", "branch": "abc-7"}]}, "what it found, though not kept")
        self.assertEqual([args[:2] for kind, args, _ in kit.reported if kind == "report"][0], ("My tickets", "error"))

    def test_no_repo_or_no_ticket_asks_nothing(self):
        kit = self.kit({}, repos=[])
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7")
        self.assertEqual((self.check(kit), kit.github.calls, kit.reported), ({}, [], []))
        kit = self.kit({})
        self.jira_read(kit, "2026-10-06T09:55:00Z")
        self.assertEqual((self.check(kit), kit.github.calls, kit.reported), ({}, [], []))
        self.assertFalse(os.path.exists(branches.path(kit.state_dir)))

    def test_a_done_ticket_is_never_looked_for_and_its_branches_go(self):
        kit = self.kit({asked("acme/api"): page("abc-7", "abc-8"), asked("acme/web"): page()})
        self.jira_read(kit, "2026-10-06T09:55:00Z", "ABC-7", "ABC-8")
        self.check(kit)
        files.write_json(read.path(kit.state_dir), {"at": "2026-10-06T10:00:00Z", "rows": [
            {"key": "ABC-7", "category": "done"}, {"key": "ABC-8"}]})
        self.assertEqual(self.check(kit), {"ABC-8": [{"repo": "api", "branch": "abc-8"}]})
        files.write_json(read.path(kit.state_dir), {"at": "2026-10-06T10:05:00Z", "rows": [
            {"key": "ABC-7", "category": "done"}, {"key": "ABC-8", "category": "done"}]})
        self.assertEqual((self.check(kit), len(kit.github.calls)), ({}, 4), "all Done: nothing asked, the old ones go")

    def test_a_repo_with_endless_pages_is_cut_at_its_limit(self):
        kit = self.kit({asked("acme/api"): page("abc-7", after="c1"), asked("acme/api", "c1"): page("abc-7", after="c1")},
                       repos=REPOS[:1])
        self.assertEqual(len(branches.names(kit, REPOS[0])), branches.PAGES)
        self.assertEqual(len(kit.github.calls), branches.PAGES)

    def test_a_branch_names_a_key_on_its_own_in_any_case(self):
        names = ["ABC-123-void", "feature/abc-123", "abc-123", "ABC-1230-other", "XABC-123", "fix_ABC-123.b", "main"]
        self.assertEqual(branches.naming("ABC-123", names),
                         ["ABC-123-void", "feature/abc-123", "abc-123", "fix_ABC-123.b"])


if __name__ == "__main__":
    unittest.main()
