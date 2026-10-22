"""The private review found the newer architecture against a decision of the story (its "decisions" verdict
"against": bin/myprs/decisioncheck.py): a question for the architect on My tickets, once per decision, kept on the
story. Its answer becomes a decision that settles the old one (questions.answer(), decisions.add()), and the next
review reads only the new one. Asked at each check of your PRs' tickets (bin/selfticket.py)."""
from __future__ import annotations

import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from tickets import decisions, questions  # noqa: E402

ARCHITECT = "architect"
SHORT = 8                                              # words of each side in its title: one sentence of 25 at most
BLOCKS = "The merge: the review says not ready."


def link_of(verdict: dict, decision: dict) -> str:
    """The verdict's link to the architecture when it is one, else the decision's."""
    link = str(verdict.get("link") or "").strip()
    return link if decisions.LINK.fullmatch(link) else decision["link"]


def parts(verdict: dict, decision: dict, repo: str, pr: int) -> dict:
    """The question's parts: what the architecture says now against what the thread agreed."""
    says, agreed = decisions.first(str(verdict.get("says") or "")), decisions.first(decision["text"])
    return {"title": f"Architecture now says {decisions.first(says, SHORT)}, the thread agreed "
                     f"{decisions.first(agreed, SHORT)}: which holds?",
            "why": "The architecture changed after the decision, and the two disagree.",
            "case": f"PR #{int(pr)} in {repo} follows the decision of {decision['at'][:10]}.",
            "rules": [{"name": "The architecture now", "link": link_of(verdict, decision), "says": f"{says}."},
                      {"name": f"Decision {decision['id']}", "link": decision["link"], "says": f"{agreed}."}],
            "today": "The code follows the decision.",
            "choices": ["The decision holds: the architecture is updated.", "The architecture holds: the PR changes."],
            "pick": "a", "pickWhy": "the PR follows it today.",
            "checked": "The story's decisions and the architecture at its newest commit."}


def against(state_dir: str, key: str, repo: str, pr: int, verdicts: list, at: datetime) -> list:
    """Each "against" verdict of the review of a PR of ticket `key` asked of the architect, on the story, once per
    decision: the ids of the questions asked now. ValueError for words that break a part's rule."""
    story = decisions.story(state_dir, key)
    kept = {one["id"]: one for one in decisions.standing(state_dir, key)}
    asked = {one.get("decision") for one in questions.kept(state_dir, story)}
    found = []
    for verdict in verdicts or []:
        decision = kept.get(verdict.get("id"))
        if verdict.get("verdict") == "against" and decision and decision["id"] not in asked:
            found.append(questions.ask(state_dir, story, ARCHITECT, BLOCKS, parts(verdict, decision, repo, pr), at,
                                       "review", repo, pr, decision=decision["id"]))
            asked.add(decision["id"])
    return found
