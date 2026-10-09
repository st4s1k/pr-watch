"""The short pass on the title and description of a PR of yours (bin/selfreview.py), when only they changed since its
private review, at the same head: the code was read at that head already, so the pass reads the new text against that
review, checks the claims it makes (the tests and commits it names, the ticket's acceptance criteria it says are met),
marks the earlier findings about the text fixed or still open, and may add findings about the text only. The code's
findings stay as they are. A push still gets a review of the code (a recheck after the first: bin/selfrecheck.py): one
that comes before this pass starts makes its queue entry one (background.queue()), one that comes after makes
self-start refuse it and queue that review in its place (refusal(), instead()). The prompt's own self-start command
carries FLAG, so a reopened session's is short too."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

KEY = "textOnly"                                       # its queue entry, its session's record, self-start's file
FLAG = "--text"                                        # self-start's: the prompt's own command says the kind
ONLY_TEXT = ("this pass reads only the title and description: each finding has \"where\" (\"description\" or "
             "\"title\"), never a file")             # self-end's refusal of one with a file
LONGEST = 6000                                         # of the description self-start prints
KIND = {                                               # its prompt's own parts (selfreview.PROMPT, selfreview.KINDS)
    "task": "Check the title and description of your own PR {pr} of {full} ({url}) in private mode: a short pass on "
            "its text, then stop; not a review of its code.",
    "flag": f" {FLAG}",
    "prints": "the head, the new title and description, the ticket, the earlier findings and the file to write",
    "read": "Only the title or description changed since the last private review, at the same head: the code was "
            "reviewed at that head, and its findings stay as they are (pr-watch keeps them). Read the new text "
            "against that review and check each claim it makes against the PR at that head: the tests it names (they "
            "exist and test what it says), the commits it names, the ticket's acceptance criteria it says are met "
            "(the table of its criteria self-start prints, else the ticket's files in tickets_dir, read only), what it "
            "says the change does or risks. Read only what a claim needs: no skill, no review of the code.",
    "rule": " Here every finding is about the title or description: name each earlier one still there as the "
            "\"earlier\" of its finding and each one the edit fixed in \"fixed\"; self-end refuses a finding with a "
            "file. No \"acs\": the table of the criteria stays as it is.",
}


def refusal(record: Optional[Dict[str, Any]], pr: Dict[str, Any]) -> Optional[str]:
    """Why self-start refuses this pass, else None: it reads only the text, so the head must be the one reviewed."""
    head, now = str((record or {}).get("head") or ""), str(pr.get("headRefOid") or "")
    if not head:
        return "never reviewed in private: its first review reads the whole PR"
    if not now.startswith(head):
        return (f"the head moved from {head[:7]} to {now[:7]} since the last review: the push gets a review of its "
                "code, not this short pass on the text")
    return None


def instead(queue: Callable[..., Any], config: Dict[str, Any], repo: Dict[str, Any], number: int, pr: Dict[str, Any],
            text: str) -> Any:
    """A pass refused (refusal()): the private review of the PR's code as it is goes in line in its place, not counted
    again (its event was), after the same wait as a push. A push the watcher saw already would else be lost: its
    entry left the queue when this pass started. queue: the top's background.queue(), given what it gives."""
    return queue(config, repo, number, pr["additions"] + pr["deletions"], "auto", private=True, pushed=True,
                 head=pr["headRefOid"], text=text)


def is_text(item: Optional[Dict[str, Any]]) -> bool:
    return bool((item or {}).get("where"))


def start_lines(record: Dict[str, Any], pr: Dict[str, Any], line_of: Callable[[Dict[str, Any]], str]) -> List[str]:
    """What self-start prints for this pass, after the PR's head and ticket: the new text and the code's findings,
    kept (for reference). line_of: one finding's line."""
    body = str(pr.get("body") or "").replace("\r\n", "\n").strip()
    lines = [f"title: {pr.get('title') or ''}", "description:" + (f"\n{body[:LONGEST]}" if body else " (empty)")
             + (f"\n… cut at {LONGEST} characters: gh pr view shows the rest" if len(body) > LONGEST else "")]
    findings = record.get("findings") or []
    code = [item for item in findings if not is_text(item)]
    lines.append(f"the code, reviewed at {str(record.get('head'))[:7]}: "
                 + ("its findings stay as they are (pr-watch keeps them; for reference, never name them):" if code
                    else "no findings"))
    return lines + [line_of(item) for item in code]


def kept(earlier: Dict[Any, Dict[str, Any]]) -> List[Dict[str, Any]]:
    """The code's earlier findings, as they are: still there at the same head (no pass read the code again)."""
    return [dict(item, since="earlier") for item in earlier.values() if not is_text(item)]
