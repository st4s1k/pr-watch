"""A state that waits for you reminds you once (state machine, step 5 part 5): Plan ready, Stopped, Asks you, Not yours
(a ticket's), Waits for GitHub, Your call, Held and Merge refused (a PR's). At each check, the kept stamp of the state
decides: waited the setting's hours (config.json `tickets.remind_hours`, 4 by default, 1 to 168 (flow.py)) and not reminded for
this stay, one notice, by the app's rule (Notifications switch, working hours), and the stay's stamp is kept in the
entry as "reminded"; a state left before the hours never reminds, a later stay in it is a new one, and a notice the rule
held back is tried at the next check. The state map says it ("reminded 17:05") beside the state. No timer: the stamps
are the clock. The stay begins at the entry's last move (a flag, `ask`, only bumps `at`). A stay over STALE_DAYS
past its due time is let go, so a state kept for months does not speak; those between the hours and that all speak
at the first check after the update. Never raises: a failure is one line in state-machine.log."""
from __future__ import annotations

import sys
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log, pagelink, statemachine  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import flow, flowtables, prkeep, prstates, states  # noqa: E402

STALE_DAYS = 7
# (the kept file's path from the state folder, the table, the states of it that wait for you)
WAITS = ((states.path, states.SESSION, ("stopped",)),
         (states.path, states.STEP, ("planned", "left")),
         (states.path, flowtables.QUESTION, tuple(flowtables.IN)),
         (prkeep.path, prstates.PR, ("Waits for GitHub", "Your call", "Held", "Merge refused")))
TEXT = "{key} waits for you · {name} for {hours} h."


def hours(config: Dict[str, Any]) -> int:
    """The hours a state waits before it reminds: a value that is no number is the default, one out of range the
    nearest end."""
    given = flow.number(flow.block(config).get(flow.REMIND))
    return min(max(int(given), flow.REMIND_HOURS[0]), flow.REMIND_HOURS[1]) if given is not None else flow.DEFAULTS[flow.REMIND]


def name(table: statemachine.Table, state: str) -> str:
    """A waiting state as the cards say it: the question table's is "Asks you"."""
    return "Asks you" if table is flowtables.QUESTION else statemachine.label(table, state)


def stay(entry: Dict[str, Any]) -> Optional[str]:
    """When the entry's stay in its state began: its last move's time (flag() moves `at` without a move), else `at`."""
    moves = entry.get("moves") or []
    return (moves[-1].get("at") if moves else None) or entry.get("at")


def of_entry(entry: Dict[str, Any], now: str, after: int) -> Optional[int]:
    """The whole hours the entry's state has waited when its reminder is due at `now` (waited `after` hours, not
    reminded for this stay, not stale), else None."""
    began = stay(entry)
    waited = clock.since(began, clock.parse_stamp(now))
    if waited is None or waited < after * 3600 or waited > after * 3600 + STALE_DAYS * 86400 \
            or entry.get("reminded") == began:
        return None
    return int(waited // 3600)


def words(entry: Dict[str, Any]) -> str:
    """What the state map says beside a state whose stay was reminded: "reminded 17:05" in local time, else ""."""
    if entry.get("reminded") != stay(entry) or not entry.get("remindedAt"):
        return ""
    return "reminded " + clock.parse_stamp(entry["remindedAt"]).astimezone().strftime("%H:%M")


def _kept(path: str, table: statemachine.Table, key: str, entry: Dict[str, Any], now: str) -> None:
    """The stay's reminder written in the entry, when it is still in the state it was read in."""
    with files.locked(path):
        data = files.read_json(path)
        now_entry = (data.get(table.name) or {}).get(key) or {}
        if now_entry.get("state") == entry["state"] and stay(now_entry) == stay(entry):
            kept = {**now_entry, "reminded": stay(entry), "remindedAt": now}
            files.write_json(path, {**data, table.name: {**data[table.name], key: kept}})


def _card(table: statemachine.Table, key: str) -> Optional[str]:
    """The route the notice opens: a PR's card on My PRs; a ticket has none."""
    repo, _, number = key.partition("#")
    return pagelink.card(repo, number, mine=True) if table is prstates.PR and number.isdigit() else None


def remind(host: Host, config: Dict[str, Any], state_dir: str, found: Tuple[Any, statemachine.Table, tuple],
           now: str) -> None:
    """One kept file's table: each entry in a state that waits for you, due, told once."""
    path_of, table, waiting = found
    path = path_of(state_dir)
    for key, entry in (files.read_json(path).get(table.name) or {}).items():
        late = entry.get("state") in waiting and of_entry(entry, now, hours(config))
        if not late:
            continue
        told = host.notify(config, TEXT.format(key=key, name=name(table, entry["state"]), hours=late),
                           group=f"remind {table.name} {key}", card=_card(table, key), at=clock.parse_stamp(now))
        if told is not None:                           # None: the rule held it back (hours, switch); next check
            _kept(path, table, key, entry, now)
            log.log_action(state_dir, f"{table.name} {key}: reminded in {entry['state']} after {late} h",
                           name=statemachine.LOG)


def due(host: Host, config: Dict[str, Any], state_dir: str, now: Optional[str] = None) -> None:
    """The check's turn: every waiting state's reminder that is due. `now`: a stamp (the clock's when None)."""
    now = now or clock.now()
    for found in WAITS:
        try:
            remind(host, config, state_dir, found, now)
        except Exception as failure:                   # a full disk, a broken file: the other tables go on
            log.log_action(state_dir, f"{found[1].name}: could not remind: {log.one_line(failure)}",
                           name=statemachine.LOG)
