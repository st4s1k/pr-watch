"""When a PR of yours is ready, on its head, and what is missing when it is not. The maintainer, 2026-10-19: "the
question is when it is really ready, when there are no comments, no gaps, no dependencies, nothing to discuss with
the architect, everything is green and it satisfies everything". Seven points, in this order:
1 the private review read this head and nothing of it is open; 2 every teammate comment is answered and read;
3 every criterion is met (out of scope does not count); 4 nothing to wait for: no wait mark, the PR it builds on is
merged; 5 no question open to anyone (a question for others that blocks its ticket: bin/tickets/questions.py);
6 every required check is green, the head is not behind main and has no conflict; 7 nothing waits for your call. of() reads the facts the card already has (bin/mergefacts.py) and answers for the card's first
line, the closed row and the menu-bar panel: the words and who must act, a session by its short name, never "you"
for what a session owns. An approval is not a point: a push dismisses it, and asking for it is the teammates' step."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from myprs import criteria, decisioncheck  # noqa: E402

Facts = Dict[str, Any]
Item = Dict[str, Any]
YOU = "you"
FIXED = ("done", "fixed locally")                      # selfreview's marks of a fix
ACTS = {"findings": "Send to my session", "gap": "Send to my session", "comments": "Send to my session",
        "local": "Push", "draft": "Mark it ready on GitHub", "failing": "Re-run", "conflict": "Rebase now",
        "rebased": "Push", "behind": "Rebase now", "calls": "Answer it in its box",
        "afterClosed": "Clear", "go": "Clear"}         # what a point of yours asks you to do; a wait on you: its what


def plural(count: int, one: str, many: Optional[str] = None) -> str:
    return f"{count} {one if count == 1 else many or one + 's'}"


def item(point: int, kind: str, say: str, owner: str, named: bool = True) -> Item:
    """One missing point: its words end with the owner (" · Fixing #107") unless they already name them."""
    return {"point": point, "kind": kind, "say": f"{say} · {owner}" if named else say, "owner": owner}


def review(facts: Facts, record: Optional[Dict[str, Any]], gaps: Dict[str, str], who: Dict[str, Any]) -> List[Item]:
    """Point 1: the private review runs, did not read this head, or leaves findings (those of a criterion are said
    once, as the gap, those gone to you once, as your call) or fixes only in your checkout."""
    if facts.get("reviewing"):
        return [item(1, "reviewing", "Private review runs", "the review", False)]
    if not facts.get("current"):
        return [item(1, "unreviewed", "No private review of this head", "the review", False)]
    sent = {str(one) for one in facts.get("callIds") or []}   # gone to you: your call (point 7), not the fixer's
    left = [one for one in (record or {}).get("findings") or []
            if isinstance(one, dict) and not one.get("mark") and str(one.get("id")) not in sent
            and (one.get("where") or one.get("ac") not in gaps)]
    found = [dict(item(1, "findings", plural(len(left), "finding"), who["fixer"]), n=len(left))] if left else []
    if facts.get("local"):
        found.append(item(1, "local", "Fixes not pushed", who.get("pusher", YOU)))
    return found


def comments(facts: Facts, who: Dict[str, Any]) -> List[Item]:
    """Point 2: a teammate's thread still open, and each teammate who has yet to read your "not changed" reply."""
    found = []
    if facts.get("comments") and facts.get("local"):   # fixed and staged: only the push is left
        found.append(dict(item(2, "comments", f"{plural(facts['comments'], 'comment')} fixed, "
                               f"{'waits' if facts['comments'] == 1 else 'wait'} for the push", who.get("pusher", YOU)),
                          act="Push"))
    elif facts.get("comments"):
        found.append(dict(item(2, "comments", f"{plural(facts['comments'], 'comment')} open", who["fixer"]),
                          n=facts["comments"]))
    for login in facts.get("readers") or []:
        found.append(item(2, "readers", f"Waits for {login} to read your reply", login, False))
    return found


def fixed_where(record: Optional[Dict[str, Any]], about: List[Dict[str, Any]]) -> str:
    """Where the fixes of a criterion's findings are: not pushed yet, or in the head's short sha."""
    if any(one.get("mark") == "fixed locally" for one in about):
        return "fixed, not pushed yet"
    head = str((record or {}).get("head") or "")[:7]
    return f"fixed in {head}" if head else "fixed"


def criteria_gaps(facts: Facts, record: Optional[Dict[str, Any]], who: Dict[str, Any]) -> List[Item]:
    """Point 3: each criterion of the ticket partly met or missed, once the review read this head. One whose findings
    about the code are all fixed waits for the next review to confirm it: nobody's move, so no owner."""
    if not facts.get("current"):
        return []
    findings = [one for one in (record or {}).get("findings") or [] if isinstance(one, dict)]
    found = []
    for ac, verdict in criteria.gaps((record or {}).get("acs") or []).items():
        about = criteria.about_code([one for one in findings if one.get("ac") == ac])
        if about and all(one.get("mark") in FIXED for one in about):
            found.append(dict(item(3, "fixed", f"AC {ac} {fixed_where(record, about)} · the next review confirms", "", False),
                              ac=ac))
        else:
            found.append(dict(item(3, "gap", f"AC {ac} {verdict}", who["fixer"]), ac=ac))
    return found


def waits(facts: Facts, main: Optional[str], stack: List[Dict[str, Any]]) -> List[Item]:
    """Point 4: it is a draft, the story waits for someone (its wait mark; on you, "you" by waits.waits_for(): your go,
    its what, "waitsWhat", what you do), it merges after another PR of its ticket ("after": bin/waits/after.py; that
    one closed unmerged: yours, to clear), or the PR is built on another PR of yours not merged."""
    found = [item(4, "draft", "It is a draft", YOU)] if facts.get("draft") else []
    if facts.get("waitsFor") == YOU:
        go = item(4, "go", "Your go", YOU, False)
        found.append(dict(go, act=facts["waitsWhat"]) if facts.get("waitsWhat") else go)
    elif facts.get("waitsFor"):
        found.append(item(4, "wait", f"Waits for {facts['waitsFor']}", str(facts["waitsFor"]), False))
    after = facts.get("after")
    if after:
        found.append(item(4, "afterClosed", f"{after['pr']} closed unmerged", YOU) if after.get("closed")
                     else item(4, "after", f"Waits for {after['pr']} to merge", after["pr"], False))
    under = next((pr for pr in stack if pr.get("branch") == facts.get("base")), None) if facts.get("base") != main else None
    if under and under.get("number") != facts.get("number"):
        found.append(item(4, "base", f"Waits for #{under['number']} to merge", f"#{under['number']}", False))
    return found


def asks(facts: Facts, record: Optional[Dict[str, Any]]) -> List[Item]:
    """Point 5: the questions for others that block the PR's ticket ("questions": who decides each), owned by them;
    and each decision of the story the review found the newer architecture against (its "decisions" verdicts:
    bin/myprs/decisioncheck.py), the architect's to settle."""
    roles = list(dict.fromkeys(f"the {role}" for role in facts.get("questions") or []))
    count = len(facts.get("questions") or [])
    say = "Waits for a decision" if count == 1 else f"{count} wait for a decision"
    found = [item(5, "questions", f"{say} · {', '.join(roles)}", ", ".join(roles), False)] if count else []
    against = decisioncheck.against(record) if facts.get("current") else []
    if against:
        found.append(item(5, "against", f"The architecture now differs from {plural(len(against), 'decision')}",
                          "the architect"))
    return found


def checks(facts: Facts, who: Dict[str, Any]) -> List[Item]:
    """Point 6: a required check that fails (its session's name, else the fixer's), one that still runs (GitHub's),
    a conflict with its base branch (solved by the fix session and not pushed yet: its), else a head that lacks main's commits (the rebase's owner: PR Watch while Auto-rebase is on)."""
    ci, found = facts.get("ci") or {}, []
    for check in ci.get("failing") or []:
        if check.get("required"):
            owner = (who.get("checks") or {}).get(check["name"]) or who["fixer"]
            found.append(item(6, "failing", f"{check['name']} failed", owner))
    for check in ci.get("runningChecks") or []:
        if check.get("required"):
            found.append(item(6, "running", f"{check['name']} running", "GitHub", False))
    if (facts.get("behindMain") or {}).get("conflicts") or facts.get("mergeable") == "CONFLICTING":
        branch = (facts.get("behindMain") or {}).get("branch") or "main"
        if facts.get("rebased"):                           # handed/rebased.py: the fix session's, waiting for its build
            found.append(item(6, "rebased", "Conflict solved, not pushed yet", who["fixer"]))
        else:
            found.append(item(6, "conflict", f"Conflicts with {branch}", who["conflict"]))
    elif (facts.get("behindMain") or {}).get("branch") or (facts.get("staleMain") or {}).get("state") == "red" \
            or (facts.get("behind") or 0) > 0:
        found.append(item(6, "behind", "Behind main", who["rebase"]))
    return found


def left_by_merge(facts: Facts, main: Optional[str], stack: List[Dict[str, Any]]) -> bool:
    """It is built on a branch no open PR of yours has: the PR below merged, and PR Watch moves this one onto main."""
    base = facts.get("base")
    return bool(base and base != main and not any(pr.get("branch") == base for pr in stack))


def calls(facts: Facts) -> List[Item]:
    """Point 7: what waits for your call."""
    count = int(facts.get("calls") or 0)
    return [dict(item(7, "calls", f"{count} {'needs' if count == 1 else 'need'} your call", YOU), n=count)] if count else []


def beyond(facts: Facts, handed: List[Dict[str, Any]], merge: Optional[Dict[str, Any]]) -> List[Item]:
    """What the card lists beyond the seven points, each its own row: the changes handed to the fix session and not
    done (8), Merge's line when GitHub refuses or blocks it (9), the teammates' approval when none is given (10).
    They are not points: a PR with only these left is still "ready" for the points, and has them in its line."""
    found = [item(8, "change", str(one.get("what") or "").strip().split("\n")[0], str(one.get("by") or "its session"), False)
             for one in handed]
    if merge and merge.get("kind") in ("refused", "blocked"):
        found.append(item(9, "merge", str(merge["text"]), "GitHub", False))
    if facts.get("reviewDecision") != "APPROVED":
        found.append(dict(item(10, "approval", "a teammate's approval", "a teammate", False), short="an approval"))
    return found


def line(left: List[Item]) -> Dict[str, Any]:
    """The card's and the panel's one line: its state ("ready", "review": only a teammate's approval left, with or
    without checks still running, "not"), how many things are left (a point of several findings counts each) and its
    items, in the points' order. The browser only says it."""
    state = "ready" if not left else "review" if all(one["kind"] in ("approval", "running") for one in left) \
        and any(one["kind"] == "approval" for one in left) else "not"
    return {"state": state, "left": sum(one.get("n", 1) for one in left),
            "checks": any(one["kind"] == "running" for one in left), "items": left}


def of(facts: Facts, record: Optional[Dict[str, Any]], main: Optional[str], stack: List[Dict[str, Any]],
       who: Dict[str, Any], handed: Optional[List[Dict[str, Any]]] = None,
       merge: Optional[Dict[str, Any]] = None) -> Dict[str, Any]:
    """{"ready", "approval", "missing": [{"point", "kind", "say", "owner", "act"?}], "line", "headsUp"} for one PR of
    yours; "line": line() over the points, the handed changes not done ("handed": their "what" and "by"), Merge's
    refusal ("merge": its line) and the approval, which the card and the panel only say;
    "act": what you do, on a point that is yours; "headsUp": a line per decision the architecture has yet to catch up
    with (a doc lag: no point, the PR stays ready).
    facts: mergefacts.of() with "current" (the private review read this head and its title and description) and
    "callIds" (the ids of your calls: a finding among them is yours, not the fixer's) and "questions" (who decides each
    question for others that blocks its ticket);
    record: its private review; main: the repo's default branch; stack: the repo's PRs of yours ("number", "branch");
    who: {"fixer", "checks": {name: who}, "conflict", "rebase", "pusher": whose push the fixes wait for}, each already short, "you" when nobody is on it."""
    if who["conflict"] == YOU and who["rebase"] != YOU and left_by_merge(facts, main, stack):
        who = dict(who, conflict=who["rebase"])            # basemerged.py's move: PR Watch's, not yours
    gaps = criteria.gaps((record or {}).get("acs") or []) if facts.get("current") else {}
    missing = (review(facts, record, gaps, who) + comments(facts, who) + criteria_gaps(facts, record, who)
               + waits(facts, main, stack) + asks(facts, record) + checks(facts, who) + calls(facts))
    for one in missing:
        if one["owner"] == YOU:
            one.setdefault("act", ACTS[one["kind"]])
    return {"ready": not missing, "approval": facts.get("reviewDecision") == "APPROVED", "missing": missing,
            "line": line(sorted(missing, key=lambda one: one["point"]) + beyond(facts, handed or [], merge)),
            "headsUp": decisioncheck.lags(record) if facts.get("current") else []}
