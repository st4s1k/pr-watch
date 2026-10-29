"""A pass the Usage tab's limits hold (the host's pass.start point, asked through the top's usage_held()): it stays in
line, and its card says which limit holds it and until when. The answer is kept per PR as its `usage` hold in the held
record (bin/reviews/held.py), read again at every start step (check() sets or clears it) and shown by
background.listing() as the entry's usageWait while it is the hold in force (bin/reviews/heldcard.py)."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import held  # noqa: E402
from reviews.top import Top  # noqa: E402

REASON = "usage"
PROMPT = "Use the pr-review skill on {repo} PR {number}"   # what a session of yours is told to run for a held pass
PRIVATE_PROMPT = "Use the pr-review skill in private mode on my own PR {repo} PR {number}"   # ... for your own PR's private review


def check(top: Top, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any],
          now: datetime) -> Optional[Dict[str, Any]]:
    """The hold in force on this queued pass now ({"reason", "since", "until", ...}: the Usage tab's limit or
    another that ends later), or None; the limit of the Usage tab kept for the card either way."""
    number = int(entry["pr"])
    kind = top.pass_kind(config, repo["name"], number, entry,
                         top.private_kind(top.private_review(config, repo["name"], number), entry))
    key = top.pr_key(repo["name"], number)
    found = top.usage_held(config, kind, now)
    keep(config, key, found and dict(found, private=bool(entry.get("private"))), now)
    return held.in_force(config, key, now)


def keep(config: Dict[str, Any], key: str, found: Optional[Dict[str, Any]], now: datetime) -> None:
    """The Usage tab's hold of the PR `key` ("web#77") kept as `found` ({"limit", "until", "private"}), or cleared
    when `found` is None."""
    if found:
        held.hold(config, key, REASON, found["until"], now, limit=found["limit"], private=bool(found.get("private")))
    else:
        held.end(config, key, REASON)


def wait(key: str, found: Dict[str, Any]) -> Dict[str, Any]:
    """{"usageWait": {"limit", "until", "prompt"}}, the card's part for the usage hold `found` on the PR `key` (heldcard.of());
    "prompt" is the line a session of yours runs for it (Copy as prompt, Open in my session)."""
    repo, _, number = key.partition("#")
    prompt = PRIVATE_PROMPT if found.get("private") else PROMPT
    return {"usageWait": {"limit": found["limit"], "until": found["until"],
                          "prompt": prompt.format(repo=repo, number=number)}}
