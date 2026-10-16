"""Jira through PR Watch's guard: a Jira write refused, by its skill's scripts, curl, wget or acli; a ticket's
session comments and moves only in its ticket's family; a session with no ticket never writes; a read goes.
Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import api  # noqa: E402
from guard.tests.fixtures import JIRA, OWN, Fixture  # noqa: E402


class JiraRules(Fixture, unittest.TestCase):

    def test_a_jira_write_is_refused(self):
        skill = "~/.claude/skills/jira-ticket"
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-12 c.md",
                      f"python3 {skill}/jira-create.py acme.atlassian.net b.md --project ABC --type Task --like ABC-1",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12 31",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 put d.json",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment -d @c.json",
                      "curl -XPUT https://acme.atlassian.net/rest/api/3/issue/ABC-12 --data-binary @f.json",
                      "curl --json @t.json https://jira.example.com/rest/api/2/issue/ABC-12/transitions",
                      "wget --post-data='{}' https://acme.atlassian.net/rest/api/3/issue",
                      "acli jira workitem transition --key ABC-12 --status Done",
                      "acli jira workitem comment create --key ABC-12 --body x"], JIRA)
        self.refused(["curl -s -X POST https://acme.atlassian.net/rest/api/3/issue -d @t.json",
                      "curl -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment "
                      "https://acme.atlassian.net/rest/api/3/search -d @c.json"], JIRA)
        self.refused([f"{skill}/jira-sync.sh ABC-12", f"{skill}/jira-changes.py --mark ABC-12"],
                     "PR Watch's guard: this session never syncs tickets: that writes your user's ticket folders. "
                     "Use jira-fetch.sh.")

    def test_a_ticket_s_session_comments_and_moves_in_its_ticket_s_family_only(self):
        """The maintainer, 2026-10-16: "yes change guard": the session on ABC-12 (story ABC-1, subtasks ABC-11 and
        ABC-12) posts its comments and moves its tickets; another key and every other Jira write stay refused."""
        self.limits["jira_keys"] = ["ABC-12", "ABC-1", "ABC-11"]
        skill = "~/.claude/skills/jira-ticket"
        self.allowed([f"{skill}/jira-comment.py acme.atlassian.net ABC-1 {self.ticket}/q.md",
                      f"python3 {skill}/jira-comment.py acme.atlassian.net ABC-11 c.md --reply-to 10042",
                      f"{skill}/jira-comment.py acme.atlassian.net abc-12 c.md --update 10043",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-11 31"])
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-13 c.md"],
                     "PR Watch's guard: this session writes to Jira only on its ticket, its story and the story's "
                     "subtasks (ABC-12, ABC-1, ABC-11), not on ABC-13.")
        self.assertIn("not on XYZ-1", self.bash(f"{skill}/jira-transition.py acme.atlassian.net XYZ-1 31"))
        self.refused([f"python3 {skill}/jira-create.py acme.atlassian.net b.md --project ABC --type Task --like ABC-1",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 put d.json",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment -d @c.json",
                      "wget --post-data='{}' https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment",
                      "acli jira workitem comment create --key ABC-12 --body x"], JIRA)
        self.refused([f"{skill}/jira-sync.sh ABC-12"])

    def test_a_session_with_no_ticket_never_comments_on_jira(self):
        """Auto-fix and the reviews hold no ticket's family: "never writes to Jira" as before."""
        skill = "~/.claude/skills/jira-ticket"
        self.assertNotIn("jira_keys", api.limits([self.work], branches=[OWN], jira_site="acme.atlassian.net"))
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-12 c.md",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12 31"], JIRA)

    def test_a_jira_read_goes(self):
        skill = "~/.claude/skills/jira-ticket"
        self.allowed([f"{skill}/jira-fetch.sh ABC-12 {self.ticket}/ABC-12.xml",
                      f"{skill}/jira-render.py {self.ticket}/ABC-12.xml --comments",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 get {self.ticket}/d.json",
                      f"{skill}/jira-changes.py ABC-12",
                      "curl -s https://acme.atlassian.net/rest/api/3/issue/ABC-12",
                      "curl -s -G --data-urlencode 'jql=assignee=currentUser()' "
                      "https://acme.atlassian.net/rest/api/3/search",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/search/jql -d @query.json",
                      "acli jira workitem view ABC-12"])
