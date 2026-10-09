"""A PR's mark: what is news since the last review pass, and what a pass's end records (bin/watch-prs.py).

News since the mark (`check`): someone other than the reviewer commented, replied or reviewed after it. An approval
with no text and no inline comments is not news (silent()): nothing in it asks anything; nor is one GitHub dismissed
since (a PR whose base merged is retargeted, its approvals dismissed). Seen: another reviewer's bare approval started
a second pass that found nothing new, and the card sat in Your turn with "<them> replied" and Review now, waiting on
nothing. That pass had found the record of the head and stopped as a duplicate: start-pass says what such a pass is
for (since_line()). A review found silent is kept in the mark ("silent": its ids), so it is asked about once, not at
every check: a review sent never gains inline comments later.

A pass that ran to its end records its mark (`end-pass`), also when it found nothing new: the mark's time moves, so
what that pass read is no longer news. --no-mark is for an early stop (a gate, an error) only: end-pass refuses it
after a finished pass's steps (no_mark_refused()). A mark with no verdict at the head the earlier mark holds keeps
that mark's findings (carried()): the pass found nothing new.

Each read of GitHub here goes through the `gh` its caller gives (watch-prs.py: prwatch.gh): gh(host, *args)."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, Mapping, MutableMapping, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import steps  # noqa: E402

FINDINGS = ("ready", "held", "clean")                  # what a mark says its pass found (watch-prs.py mark)
Noted = MutableMapping[str, Tuple[str, List[Any]]]     # {PR number: (the mark's time, [silent review ids])}


def wordless(review: Mapping[str, Any]) -> bool:
    """An approval with no text, also one dismissed since: a dismissal keeps the body and drops the state."""
    return review.get("state") in ("APPROVED", "DISMISSED") and not (review.get("body") or "").strip()


def silent(gh: Callable[..., Any], repo: Mapping[str, Any], number: int, review: Mapping[str, Any]) -> bool:
    """True for an approval with no text and no inline comments: not news. Its comments are asked by the review's id:
    a comment drafted before the mark and sent with the approval after it keeps its drafting time."""
    return wordless(review) and not gh(
        repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews/{review['id']}/comments?per_page=1")


def others_since(gh: Callable[..., Any], repo: Mapping[str, Any], number: int, seen: Mapping[str, Any],
                 reviews: Sequence[Mapping[str, Any]], noted: Noted) -> List[str]:
    """Names of people other than the reviewer who commented, replied or reviewed after the mark `seen`; a silent
    approval does not count. The ones found silent now go into `noted` ({PR number: (the mark's time, [ids])}), for
    keep_silent() to save; the ones the mark keeps are not asked again."""
    who, since, known, found = set(), seen["at"], set(seen.get("silent") or []), []
    for path in (f"repos/{repo['repo']}/issues/{number}/comments?since={since}&per_page=100",
                 f"repos/{repo['repo']}/pulls/{number}/comments?since={since}&per_page=100"):
        for comment in gh(repo["host"], "api", path) or []:
            if comment["user"]["login"] != repo["me"] and comment["created_at"] > since:
                who.add(comment["user"]["login"])
    for review in reviews:
        if review["user"]["login"] == repo["me"] or (review.get("submitted_at") or "") <= since \
                or review["id"] in known:
            continue
        if silent(gh, repo, number, review):
            found.append(review["id"])
        else:
            who.add(review["user"]["login"])
    if found:
        noted[str(number)] = (since, found)
    return sorted(who)


def keep_silent(state: Mapping[str, Any], noted: Noted) -> None:
    """Saves into the marks (`state`, the review state file's) the reviews others_since found silent, on a mark not
    made again meanwhile."""
    for number, (at, found) in noted.items():
        entry = state.get(number)
        if entry and entry.get("at") == at:
            entry["silent"] = sorted(set(entry.get("silent") or []) | set(found))


def since_line(mark: Optional[Mapping[str, Any]], head: str) -> Optional[str]:
    """start-pass's line when the PR's head is the one its mark holds: pr-watch started the pass for what came after
    that mark (a reply, a review, a resolved thread), so the record of the head does not make it a duplicate."""
    if not mark or mark.get("head") != head:
        return None
    return (f"since: {head[:7]} was reviewed at {mark.get('at')}; this pass is for what came since (a reply, a review, "
            "a resolved thread), not a duplicate: read that, then end as usual, also when it asks for nothing "
            "(end-pass marks it, so it is not news again; --no-mark is for an early stop only)")


def step_of(status: str) -> Optional[int]:
    """The step a pass's status file is at; None without the file or a step in it."""
    try:
        return steps.read(status)[0]
    except OSError:
        return None


def no_mark_refused(verdict: Optional[str], note: Optional[str], status: Optional[str]) -> Optional[str]:
    """Why end-pass refuses --no-mark, or None (an early stop). A verdict, a triage note or the status at the last
    step (Verdict) end a pass that ran: its mark records it, also when it found nothing new. status: the pass's own
    status file, or None."""
    if verdict != "none":
        return f"--verdict {verdict} ends a pass that ran to its end"
    if note:
        return "a triage note ends a pass that ran to its end"
    last = len(steps.REVIEW_STEPS)
    if status and step_of(status) == last:
        return f"its status is at step {last}, {steps.REVIEW_STEPS[-1][0]}: its steps are done"
    return None


def carried(earlier: Optional[Mapping[str, Any]], head: str, verdict: Optional[str]) -> Dict[str, Any]:
    """What a new mark at `head` keeps of the earlier one: with no verdict at that same head the pass found nothing
    new, so what the earlier pass found stands (ready for approval, held for the update, clean); else nothing.
    verdict None: a mark by hand, which keeps nothing."""
    earlier = earlier or {}
    if verdict != "none" or earlier.get("head") != head:
        return {}
    return {key: earlier[key] for key in FINDINGS if earlier.get(key)}
