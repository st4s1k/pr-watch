"""A pass the Usage tab's limits hold (the host's pass.start point, asked through the top's usage_held()): it stays in
line, and its card says which limit holds it and until when. The answer is kept per PR in <state_dir>/background/
usageheld.json, {"web#77": {"limit", "until"}}, read again at every start step (check() sets or clears it) and shown
by background.listing() as the entry's usageWait while its time is not over."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.files import locked, write_json  # noqa: E402
from reviews import records  # noqa: E402
from reviews.top import Top  # noqa: E402

FILE = "usageheld.json"
PROMPT = "Use the pr-review skill on {repo} PR {number}"   # what a session of yours is told to run for a held pass
PRIVATE_PROMPT = "Use the pr-review skill in private mode on my own PR {repo} PR {number}"   # ... for your own PR's private review


def check(top: Top, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any],
          now: datetime) -> Optional[Dict[str, str]]:
    """The limit that holds this queued pass now, {"limit", "until"}, or None; kept for the card either way."""
    number = int(entry["pr"])
    kind = top.pass_kind(config, repo["name"], number, entry,
                         top.private_kind(top.private_review(config, repo["name"], number), entry))
    found = top.usage_held(config, kind, now)
    keep(config, top.pr_key(repo["name"], number), found and dict(found, private=bool(entry.get("private"))))
    return found


def keep(config: Dict[str, Any], key: str, found: Optional[Mapping[str, Any]]) -> None:
    """The hold of the PR `key` ("web#77") kept, or cleared when `found` is None."""
    path = records.home(config, FILE)
    with locked(path):
        held = records.load(path, {})
        if held.get(key) != found and (found or key in held):
            write_json(path, {**{name: one for name, one in held.items() if name != key}, **({key: found} if found else {})})


def of(config: Dict[str, Any], key: str, now: datetime) -> Dict[str, Any]:
    """{"usageWait": {"limit", "until"}} while a limit holds the PR `key` and its time is not over, else {}: a queue
    entry's part (background.listing()); "prompt" is the line a session of yours runs for it (Copy as prompt, Open in
    my session)."""
    found = records.load(records.home(config, FILE), {}).get(key)
    if not found or found["until"] <= now.strftime(clock.STAMP):
        return {}
    repo, _, number = key.partition("#")
    prompt = PRIVATE_PROMPT if found.get("private") else PROMPT
    return {"usageWait": dict({name: value for name, value in found.items() if name != "private"},
                              prompt=prompt.format(repo=repo, number=number))}
