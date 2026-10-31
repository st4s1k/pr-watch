"""What the Jira move tests share (test_move.py): Jira's statuses and transitions as fakes, the story's status comment,
and a ticket's workflow as a stateful fake."""
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from tickets import move, search  # noqa: E402
from tickets.tests.startfixtures import row  # noqa: E402

IN_REVIEW = {"fields": {"status": {"name": "In Review", "statusCategory": {"key": "indeterminate"}}}}
TO_DO = {"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}}}}
DONE = {"fields": {"status": {"name": "Closed", "statusCategory": {"key": "done"}}}}


def to(name, number, category="indeterminate"):
    return {"id": str(number), "to": {"name": name, "statusCategory": {"key": category}}}


OFFERED = {"transitions": [to("Blocked", 11), to("In Progress", 21), to("Pending", 41), to("Closed", 51, "done"),
                           to("Ready to Test", 61)]}
SUB = dict(parent="ABC-1", subtask=True)
STORY = row("ABC-1", "In Progress", "indeterminate", parent=None)


def answers(key, status=IN_REVIEW, offered=OFFERED, comments=()):
    return {move.issue(key): status, move.issue(key) + "/transitions": offered,
            move.issue(key) + "/comment": {"total": len(comments), "comments": list(comments)}}


def status_comment(can_test=None):
    """The story's status comment in Jira's format, its For QA part saying "Can QA test it: <can_test>" (None: no For
    QA part)."""
    def block(kind, *parts, **attrs):
        return dict({"type": kind, "content": list(parts)}, **({"attrs": attrs} if attrs else {}))
    text = [block("heading", {"type": "text", "text": "Summary"}, level=4),
            block("paragraph", {"type": "text", "text": "Orders keep their notes."})]
    if can_test:
        text += [block("heading", {"type": "text", "text": "For QA"}, level=4),
                 block("paragraph", {"type": "text", "text": "Can QA test it:", "marks": [{"type": "strong"}]},
                       {"type": "text", "text": f" {can_test}. Only test code changes."})]
    return {"id": "100", "created": "2026-10-06T09:00:00.000+0000", "body": block("doc", *text, version=1)}


class Workflow:
    """A ticket's Jira workflow as a stateful fake: `edges` {status: [to(...)]}, `at` where the ticket is, `samples`
    {status: key of another ticket in it}. Its answers (core/fakes.Jira's functions): the ticket's status, its
    transitions (a POST moves it), the search for samples, each sample's transitions."""

    def __init__(self, key, at, edges, samples):
        self.key, self.at, self.edges, self.samples = key, at, edges, samples

    def status(self, name):
        category = next((one["to"]["statusCategory"]["key"] for edges in self.edges.values() for one in edges
                         if one["to"]["name"] == name), "indeterminate")
        return {"name": name, "statusCategory": {"key": category}}

    def answers(self):
        found = {move.issue(self.key): lambda body: {"fields": {"status": self.status(self.at),
                                                                   "issuetype": {"name": "Sub-task"},
                                                                   "project": {"key": "ABC"}}},
                 move.issue(self.key) + "/transitions": self.transitions, search.SEARCH: self.search}
        for name, sample in self.samples.items():
            found[move.issue(sample) + "/transitions"] = lambda body, name=name: {"transitions": self.edges[name]}
        return found

    def transitions(self, body):
        if body is None:
            return {"transitions": self.edges[self.at]}
        self.at = next(one["to"]["name"] for edges in self.edges.values() for one in edges
                       if one["id"] == body["transition"]["id"])
        return {}

    def search(self, body):
        return {"issues": [{"key": sample, "fields": {"status": {"name": name}}}
                           for name, sample in self.samples.items()], "isLast": True}

