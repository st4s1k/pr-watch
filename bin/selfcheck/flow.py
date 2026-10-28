"""The self-check's flow rules, read from the move log (state-machine.log) and the tables' own columns
(core/statemachine.py as_json()): a key in a state past its limit (late), a step expected and not come (missed), a kept
PR or ticket step that GitHub or Jira contradicts (truth). The same rules and words as the dev side's flow watch
(dev/runner/ts/flow.ts, flowtruth.ts), by wall time: the app keeps no note of the Mac's sleep. Pure: lines and
tables in, problems out. A move is {"at", "table", "key", "from", "to", "by", "refused", "why"}; a side
{"table", "key", "state", "since", "facts", "source", "says"}."""
from __future__ import annotations

import re
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from selfcheck.rules import Problem, minutes_since, problem  # noqa: E402

Move = Dict[str, Any]
Side = Dict[str, Any]
Tables = List[Dict[str, Any]]

MOVE = re.compile(r"^(\S+) (would refuse |refused )?(\S+) (\S+): ([^→]+) → ([^→ ]+(?: [^→ ]+)*?) by (\S+) v(\d+)(?: · (.*))?$")
WAITS = re.compile(r"(^| · )waits for \S")             # a merge's why when the ticket's other PR is still open
DAY = 24 * 60                                          # minutes: moves are looked at for a day
FRESH = 10                                             # minutes a file, or a kept state, may be young or old
WORDS = {"merged": "merged", "gone": "not open", "open": "open", "conflicts": "conflicts with main",
         "failing": "a check failing"}


def at(text: Any) -> Optional[datetime]:
    """A stamp as the app's files write it, or None."""
    try:
        return clock.parse_stamp(text)
    except (TypeError, ValueError):
        return None


def moves(lines: List[str]) -> List[Move]:
    """The moves on the log's lines; a flag line ("<word> in <state>") or anything else is left out."""
    found = []
    for line in lines:
        said = MOVE.match(line.strip())
        if said and at(said[1]) is not None:
            found.append({"at": said[1], "table": said[3], "key": said[4], "from": said[5], "to": said[6],
                          "by": said[7], "refused": (said[2] or "").strip(), "why": said[9] or ""})
    return found


def kept(move: Move) -> bool:
    return move["refused"] != "refused"                # a refused move did not happen; a "would refuse" one did


def table_of(tables: Tables, name: str) -> Dict[str, Any]:
    return next((one for one in tables if one["name"] == name), {})


def word(table: Dict[str, Any], state: str) -> str:
    return (table.get("labels") or {}).get(state, state)


def spent(minutes: float) -> str:
    whole = int(minutes)
    return f"{whole} min" if whole < 60 else f"{whole // 60} h" + (f" {whole % 60} min" if whole % 60 else "")


def late(found: List[Move], tables: Tables, now: datetime) -> List[Problem]:
    """Each key whose last kept move put it in a state it stays in past that state's limit, within the day."""
    last = {(move["table"], move["key"]): move for move in found if kept(move)}
    shown = []
    for move in last.values():
        table = table_of(tables, move["table"])
        limit, minutes = (table.get("limits") or {}).get(move["to"]), minutes_since(move["at"], now)
        if limit is None or minutes is None or minutes <= limit or minutes > DAY:
            continue
        owner = ((table.get("owners") or {}).get(move["to"]) or [""])[0]
        shown.append(problem("late", f"{move['table']} {move['key']} in {word(table, move['to'])}", move["at"],
                             f"{spent(minutes)}, limit {limit} min" + (f", owner {owner}" if owner else "")))
    return shown


def named(why: str, keys: set) -> List[str]:
    """The keys a move's why names: its words that are a key somewhere in the log."""
    return [one for one in re.split(r"[\s,;()]+", why) if one in keys]


def missed(found: List[Move], tables: Tables, now: datetime) -> List[Problem]:
    """Each kept move (its key not moved on since) that expects a later move that did not come in its time. The one
    that came: of the same key, of a key the first move's why names, or one whose why names the first move's key,
    after the key's previous move; any of the expected state's several (split by |). A move whose why says "waits
    for <key>" expects nothing: the merge of a ticket's last open PR carries the expects."""
    keys = {move["key"] for move in found}
    shown = []
    for i, move in enumerate(found):
        minutes = minutes_since(move["at"], now)
        skipped = not kept(move) or WAITS.search(move["why"]) or minutes is None or minutes > DAY
        if skipped:
            continue
        here = (move["table"], move["key"])
        same = [n for n, other in enumerate(found) if kept(other) and (other["table"], other["key"]) == here]
        if any(n > i for n in same):
            continue                                   # its key moved on: nothing more is expected
        before = max((n for n in same if n < i), default=-1)
        counts = [other for n, other in enumerate(found) if n > before and n != i and kept(other)]
        table, names = table_of(tables, move["table"]), named(move["why"], keys)
        for target, state, wait in (table.get("expects") or {}).get(move["to"]) or []:
            states = state.split("|")
            came = any(n["table"] == target and n["to"] in states
                       and (n["key"] == move["key"] or n["key"] in names or move["key"] in named(n["why"], keys))
                       for n in counts)
            if came or minutes <= wait:
                continue
            shown_key = next((one for one in names if any(n["table"] == target and n["key"] == one for n in found)),
                             move["key"])
            shown.append(problem("missed", f"{shown_key} {move['table']} {word(table, move['to'])}", move["at"],
                                 f"no {target} {word(table_of(tables, target), states[0])} after {wait} min"))
    return shown


def fresh(text: Any, now: datetime) -> bool:
    when = at(text)
    return when is not None and (now - when) <= timedelta(minutes=FRESH)


def kept_in(states: Any, table: str) -> List[Dict[str, str]]:
    """The keys a table keeps a state for in its states file: [{"key", "state", "since"}]."""
    entries = ((states or {}).get(table) or {}).items() if isinstance(states, dict) else []
    return [{"key": key, "state": entry["state"], "since": str(entry.get("at") or "")}
            for key, entry in entries if isinstance(entry, dict) and isinstance(entry.get("state"), str)]


def mine_of(cards: Any, repo: str) -> Optional[List[Dict[str, Any]]]:
    """The open PRs of yours the cards list for `repo`; None when the repo is missing or failed."""
    found = (cards.get("repos") or {}).get(repo)
    mine = found.get("mine") if isinstance(found, dict) and not found.get("error") else None
    return mine if isinstance(mine, list) else None


def pr_sides(cards: Any, merged: Any, states: Any, now: datetime) -> List[Side]:
    """The kept PRs against the cards (dashboard-cards.json), the merged list and the kept states; a PR whose repo is
    unknown (the cards old, the repo missing or failed) has no facts."""
    old = not isinstance(cards, dict) or not fresh(cards.get("fetchedAt"), now)
    done = merged if not old and isinstance(merged, dict) else {}
    sides = []
    for one in kept_in(states, "pr"):
        repo, _, number = one["key"].partition("#")
        mine = None if old else mine_of(cards, repo)
        card = next((c for c in mine if str(c.get("number")) == number), None) if mine is not None else None
        facts: List[str] = []
        if card:
            facts = ["open"] + (["conflicts"] if card.get("mergeable") == "CONFLICTING" else []) \
                + (["failing"] if (card.get("ci") or {}).get("state") == "red" else [])
        elif mine is not None:
            facts = ["merged" if one["key"] in done else "gone"]
        sides.append(dict(one, table="pr", facts=facts, source="GitHub", says=""))
    return sides


def ticket_sides(read: Any, states: Any, now: datetime) -> List[Side]:
    """The kept ticket steps against the Jira rows (tickets/read.json); no facts for a step with no row, or old rows."""
    rows = read.get("rows") if isinstance(read, dict) and fresh(read.get("at"), now) else None
    sides = []
    for one in kept_in(states, "step"):
        row = next((r for r in rows or [] if isinstance(r, dict) and r.get("key") == one["key"]), {})
        sides.append(dict(one, table="step", facts=[row["category"]] if isinstance(row.get("category"), str) else [],
                          source="Jira", says=str(row.get("status") or row.get("category") or "")))
    return sides


def truth(sides: List[Side], tables: Tables, now: datetime) -> List[Problem]:
    """Each side whose facts the table's truth column does not allow for its state (a state not in it is not
    checked). A state kept under 10 minutes ago is left: it stands for the dev watch's second look."""
    shown = []
    for side in sides:
        table = table_of(tables, side["table"])
        allowed = (table.get("truth") or {}).get(side["state"])
        bad = [fact for fact in side["facts"] if fact not in allowed] if allowed else []
        if not bad or fresh(side["since"], now):
            continue
        says = side["says"] if side["source"] == "Jira" else " and ".join(WORDS.get(str(fact), str(fact)) for fact in bad)
        shown.append(problem("truth", f"{side['key']}: the app says {word(table, side['state'])}", side["since"] or None,
                             f"{side['source']} says {says}"))
    return shown
