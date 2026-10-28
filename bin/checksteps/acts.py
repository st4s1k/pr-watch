"""What each switch did in the check, or waits for, one line per PR it moved (the act step's lines): read from the
files the switches keep, the records written at or after the check's start. A new switch is a new row of SWITCHES."""
import sys
from typing import Any, Callable, Dict, List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from automerge import api as automerge  # noqa: E402
from checksteps.changes import line  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from rebase import api as rebase  # noqa: E402
from settings import api as settings  # noqa: E402

Line = Dict[str, Any]
Said = Tuple[str, bool]


def named(key: str) -> str:
    """"api#12" -> "api #12"."""
    return key.replace("#", " #")


def rebases(host: Any, config: Dict[str, Any], since: str, listing: Dict[str, Any]) -> List[Said]:
    found: List[Said] = []
    for repo in config.get("repos") or []:
        for number, result in sorted(rebase.results(host, config, repo["name"]).items()):
            if (result.get("at") or "") < since:
                continue
            if result.get("state") == "rebased":
                found.append((f"{repo['name']} #{number} pushed {(result.get('newHead') or '')[:7]}", False))
            elif result.get("state") == "skipped":
                found.append((f"{repo['name']} #{number} skipped: {result.get('why') or result.get('text') or ''}", True))
    return found


def reviews(host: Any, config: Dict[str, Any], since: str, listing: Dict[str, Any]) -> List[Said]:
    started = [named(key) for key, one in sorted((listing.get("sessions") or {}).items())
               if (one.get("startedAt") or "") >= since]
    waiting = len(listing.get("queue") or {})
    said = ", ".join(started) + " started" if started else ""
    return [(" · ".join(part for part in (said, f"{waiting} in line" if waiting else "") if part), False)] \
        if started or waiting else []


def merges(host: Any, config: Dict[str, Any], since: str, listing: Dict[str, Any]) -> List[Said]:
    found: List[Said] = []
    for key, tried in sorted(automerge.records(config["state_dir"]).items()):
        if (tried.get("at") or "") < since:
            continue
        if tried.get("merged"):
            found.append((f"{named(key)} merged · {tried.get('method')}", False))
        elif tried.get("refused"):
            found.append((f"{named(key)} not merged: {tried['refused']}", True))
    return found


def pushes(host: Any, config: Dict[str, Any], since: str, listing: Dict[str, Any]) -> List[Said]:
    found: List[Said] = []
    for key, entry in sorted(fixpush.read(config["state_dir"]).items()):
        if ((entry.get("pushed") or {}).get("at") or "") >= since and entry.get("pushed"):
            found.append((f"{named(key)} pushed {entry['pushed']['sha'][:7]}", False))
        if ((entry.get("held") or {}).get("at") or "") >= since and entry.get("held"):
            found.append((f"{named(key)} waits: {entry['held']['why']}", True))
    return found


# (the switch's name, what it did, what it says when it did nothing)
SWITCHES: Tuple[Tuple[str, Callable[..., List[Said]], str], ...] = (
    (settings.switch_name("auto_rebase"), rebases, "nothing to move"), ("Reviews", reviews, "nothing new"),
    (settings.switch_name("auto_merge"), merges, "nothing new"), (settings.switch_name("auto_push"), pushes, "nothing new"))


def lines(host: Any, config: Dict[str, Any], state_dir: str, since: str, listing: Dict[str, Any]) -> List[Line]:
    """One line per switch and PR: "Auto-rebase: api #12 pushed abc1234", amber for one that needs a look; a switch
    that did nothing says so. since: the check's start (a stamp); listing: the review sessions (background.listing)."""
    found = []
    for name, did, nothing in SWITCHES:
        said = did(host, dict(config, state_dir=state_dir), since, listing)
        found += [line(f"{name}: {text}", amber) for text, amber in said] or [line(f"{name}: {nothing}")]
    return found
