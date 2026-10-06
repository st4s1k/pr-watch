"""What the My PRs card says about each finding's debate (dashboard/mine.py), and how the review records each round
(bin/threadreview.py's rules): "debating · round 2", "agreed: <the fix> · fixed, checked by the review", "agreed: not
a problem (<why>)", "left as is: <what stays open>" or "your call" with both positions; the card's top line "all
agreed · ready to push" or "1 needs your call"."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from settle import record  # noqa: E402

LOCALLY = record.LOCALLY
FIXED = (LOCALLY, "done")                              # the review saw the fix: staged, or at a pushed head
YOURS = {"done": "done", "not relevant": "not a problem", LOCALLY: LOCALLY, record.LEFT: record.LEFT}
RULES = ("Each finding settles with that session: it takes your fix, or answers with a better one or with evidence. "
         "Check its answer as you checked the code; the better fix wins, whoever proposed it; give in only to evidence "
         "(your fix is wrong, or outside the ticket). Record each answer about a finding with one command: {settle} "
         "{repo} {pr} <id> agreed \"<the fix in a few words>\" (add --fix \"<snippet>\" when its fix replaces yours; "
         "it builds, tests and stages it: read the staged change, then mark it \"fixed locally\"), or \"not a "
         "problem\" \"<why>\", or \"left as is\" \"<what stays open>\" (a fallback taken: never fixed), or round "
         "\"<your position>\" \"<its position>\" (no agreement yet). Each round must bring something new: a fact, a "
         "test, a better fix. A position repeated (repeated \"<yours>\" \"<its>\") or {rounds} rounds go to the "
         "person as \"your call\", with both positions: answer that finding no more.")


def rules(settle, repo_name, number):
    """The review's rules for a debate, its command spelled as its allowed list spells it."""
    return RULES.format(settle=settle, repo=repo_name, pr=int(number), rounds=record.ROUNDS)


def agreed_fix(entry):
    """The words "agreed: <the fix> · " when the debate agreed on one, else nothing."""
    return f"agreed: {entry['fix']} · " if entry.get("state") == record.AGREED and entry.get("fix") else ""


LINES = (                                              # (applies(mark, finding, entry), kind, words): the first wins
    (lambda mark, item, entry: mark and item.get("markBy") == "you", "yours",
     lambda item, entry: f"your mark: {YOURS.get(item['mark'], item['mark'])}" + said_why(item)),
    (lambda mark, item, entry: mark in FIXED, "fixed",
     lambda item, entry: agreed_fix(entry) + "fixed, checked by the review"),
    (lambda mark, item, entry: mark == "not relevant", "settled",
     lambda item, entry: "agreed: not a problem" + said_why(item)),
    (lambda mark, item, entry: mark == record.LEFT, "left",
     lambda item, entry: f"left as is: {item.get('why') or 'what stays open was not said'}"),
    (lambda mark, item, entry: entry.get("state") == record.YOUR_CALL, "call",
     lambda item, entry: f"your call · {entry.get('why') or 'no agreement'}"),
    (lambda mark, item, entry: entry.get("state") == record.AGREED, "agreed",
     lambda item, entry: agreed_fix(entry) + ("you picked it, " if entry.get("by") == "you" else "")
     + "your session builds it"),
    (lambda mark, item, entry: entry.get("state") == record.DEBATING, "debating",
     lambda item, entry: f"debating · round {entry.get('round')}"),
)


def said_why(finding):
    return f" ({finding['why']})" if finding.get("why") else ""


def line(finding, entry):
    """The finding's state line on its card, or None: {"kind", "text"}, and for "your call" both positions ("review",
    "session")."""
    entry = entry or {}
    for applies, kind, words in LINES:
        if applies(finding.get("mark") or "", finding, entry):
            positions = {side: entry.get(side) or "" for side in record.SIDES} if kind == "call" else {}
            return {"kind": kind, "text": words(finding, entry), **positions}
    return None


def work(review, entries):
    """The review as pr-watch tells it to your session: without the findings gone to you (the person's, not work)."""
    yours = set(calls((review or {}).get("findings") or [], entries))
    return dict(review or {}, findings=[item for item in (review or {}).get("findings") or []
                                        if isinstance(item, dict) and str(item.get("id")) not in yours])


def calls(findings, entries):
    """The ids of the open findings gone to you."""
    return [str(item.get("id")) for item in findings
            if not item.get("mark") and (entries.get(str(item.get("id"))) or {}).get("state") == record.YOUR_CALL]


def top(findings, entries):
    """The card's first line when the debates decide it: "1 needs your call", "all agreed · ready to push" (nothing
    open, and a fix staged for your push), else "" (the card's own words)."""
    waiting = len(calls(findings, entries))
    if waiting:
        return f"{waiting} need{'s' if waiting == 1 else ''} your call"
    if not any(not item.get("mark") for item in findings) and any(item.get("mark") == LOCALLY for item in findings):
        return "all agreed · ready to push"
    return ""


def card(findings, entries):
    """The card's part: {"findings": {id: line()}, "top": top()}; findings: the review's, entries: record.of()'s."""
    findings = [item for item in findings or [] if isinstance(item, dict)]
    lines = {str(item.get("id")): line(item, entries.get(str(item.get("id")))) for item in findings}
    return {"findings": {key: value for key, value in lines.items() if value}, "top": top(findings, entries)}


def quiet(findings, entries):
    """The ids neither session works on any more (marked, or gone to you): nothing on the card waits for their
    answer."""
    return {str(item.get("id")) for item in findings or [] if isinstance(item, dict) and item.get("mark")} \
        | set(calls(findings or [], entries))
