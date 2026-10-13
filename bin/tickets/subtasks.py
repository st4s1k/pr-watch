"""A story's subtasks, one at a time: PR Watch's session on a story does the subtasks you pressed Start on in order,
one draft PR each (Start on another one waits: start.py). After each check of the watcher (follow()), the story's
ticket is over once its PR merged or closed (prs.py), or once it left you before the push (left.py, its "stopped").
Then the first of those that wait (order.py: blockers first, then Jira's rank) that is still a To Do ticket of yours
that nobody is on starts in the story's worktree. A new session takes it, as the guard's limits name one ticket's key
and folder: the one before ends first. One that may not start any more drops out, with why in actions.log."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import clonefiles, order, pick, prs, read, search, start, starts, who, work  # noqa: E402

SAID = {"merged": "its PR #{number} merged", "closed": "its PR #{number} closed"}


def over(host: Host, config: dict, state_dir: str, record: dict) -> str:
    """Why the record's ticket is over, so the story's next subtask may start ("ABC-11: its PR #201 merged"); "" while
    it is not."""
    said, key = work.record(state_dir, record["key"]), record["key"]
    if said.get("stopped"):
        return f"{key}: {said['stopped']}"
    if said.get("step") != "pr":
        return ""
    repo = pick.watched(config, record.get("repo"))
    found = prs.over(host, repo, key, said.get("stepAt") or "") if repo else None
    return f"{key}: {SAID[found['state']].format(number=found['number'])}" if found else ""


def refusal(host: Host, config: dict, state_dir: str, found: dict, key: str, rows: list) -> tuple:
    """(row, "") for a waiting ticket that may start now, else (row or None, why not)."""
    row = next((one for one in rows if one.get("key") == key), None)
    if not row:
        return None, "no longer among your open tickets"
    if row.get("category") != search.TODO:
        return row, f"not in To Do: it is {row.get('status') or 'started'}"
    return row, start.nobody_on(host, config, state_dir, found, key, row)


def take_next(host: Host, config: dict, state_dir: str, story: str, record: dict, on: Callable[[dict], dict],
              acts: start.Acts, why: str) -> None:
    """The first waiting subtask that may start takes the story's worktree; those that may not drop out."""
    rows = read.kept(state_dir).get("rows") or []
    found, waiting = who.facts(state_dir, on(config)), order.ordered(record["waiting"], rows)
    watched = [repo["name"] for repo in config.get("repos") or []]
    chosen, dropped = None, []
    for key in waiting:
        row, said = refusal(host, config, state_dir, found, key, rows)
        if said:
            dropped.append((key, said))
            continue
        try:
            repo, because = pick.pick(watched, row, rows, found, clonefiles.lister(state_dir))
        except ValueError as failure:
            dropped.append((key, str(failure)))
            continue
        planned = record.get("byPlan") or []             # the ones My tickets' Plan put in line
        chosen = {"key": key, "title": row.get("title") or "", "repo": repo, "why": because, "state": "starting",
                  "at": host.clock().strftime(clock.STAMP), "after": record["key"], **start.sprint_of(row),
                  **({"auto": start.BY_PLAN} if key in planned else {})}
        rest = waiting[waiting.index(key) + 1:]
        chosen.update({"waiting": rest} if rest else {})
        chosen.update({"byPlan": [one for one in planned if one in rest]} if set(planned) & set(rest) else {})
        break
    if not starts.settle(state_dir, story, record, chosen or {name: value for name, value in record.items()
                                                              if name not in ("waiting", "byPlan")}):
        return                                            # changed meanwhile: the next check looks again
    for key, said in dropped:
        host.log(state_dir, f"{key}: no longer waits for PR Watch's session on {story}: {said}")
    if not chosen:
        return
    if record.get("state") == "started":
        acts.close(config, record, f"{why}; {chosen['key']} is next")
    acts.launch(config, story)
    host.log(state_dir, f"{chosen['key']}: {why}, so PR Watch's session on {story} takes it, in {chosen['repo']} "
                        f"({chosen['why']})")


def follow(host: Host, state_dir: str, on: Callable[[dict], dict], acts: start.Acts) -> None:
    """After each check: the sessions that ended (start.sweep()), then each story whose ticket is over takes its next
    subtask. on(config): who is on each ticket from the dashboard's side, asked only when one may start."""
    start.sweep(host, state_dir, acts)
    config = start.config_of(host, state_dir)
    for story, record in starts.kept(state_dir).items():
        if record.get("waiting") and record.get("key") and record.get("state") != "starting":
            why = over(host, config, state_dir, record)
            if why:
                take_next(host, config, state_dir, story, record, on, acts, why)
