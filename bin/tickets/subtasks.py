"""A story's subtasks, one at a time: PR Watch's session on a story does the subtasks you pressed Start on in order,
one draft PR each (Start on another one waits: start.py). After each check of the watcher (follow()), the story's
ticket is done with once its draft PR is open, merged or closed (prs.py), or once it left you before the push (left.py,
its "stopped"); while its session still builds, before its PR, the others wait. Then the first of those that wait
(order.py: what each needs first, then blockers, then Jira's rank), then, inside the working hours, of the story's To Do subtasks of an
active sprint assigned to you since (assigned_since(): "the next check takes it"), that is still a To Do ticket of
yours that nobody is on starts, in a worktree of its own at origin's main (bin/ticketstart.py). A new session takes it,
as the guard's limits name one ticket's key, folder and branch: the one before ends first (one session at a time per
story). The PR still open is kept in its start ("afterPr": its number and branch, "linked" when Jira says the next one
depends on it or is blocked by it), so its session bases its own on that PR's branch when it needs its code, else on
main. One that may not start any more drops out, with
why in actions.log; so do all of them once the story is someone else's (family.held()): the session running goes on to
its PR, the next one never starts. While one of yours waits (waits()), mergedend.py leaves the session to this. A
ticket whose PR merged, with its session owing the delivery after the merge (finish.owed()), holds the next one back
until its `step <KEY> done`."""
from __future__ import annotations

import sys
from typing import Callable

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import (clonefiles, family, finish, order, pick, prs, read, repoclues, search, stalled, start, starts,  # noqa: E402
                     storystart, triage, who, work)

SAID = {"open": "its PR #{number} is open", "merged": "its PR #{number} merged", "closed": "its PR #{number} closed"}
OPEN = "open"                                          # prs.newest()'s state of a PR still open


def pr_of(config: dict, state_dir: str, record: dict, reads: prs.Reads) -> dict | None:
    """prs.newest()'s answer on the PR of the record's ticket, from this check's looks at GitHub (reads); None
    before its step "pr", once it stopped, or with its repo no longer watched. At step "done" (the delivery after the
    merge) its time is no longer the PR's: any PR of the key counts."""
    said = work.record(state_dir, record["key"])
    if said.get("step") not in (work.PUSH, work.DONE) or said.get("stopped"):
        return None
    repo = pick.watched(config, record.get("repo"))
    since = "" if said["step"] == work.DONE else said.get("stepAt") or ""
    return reads.newest(repo, record["key"], since) if repo else None


def pr_over(config: dict, state_dir: str, record: dict, reads: prs.Reads) -> dict | None:
    """pr_of()'s PR once it merged or closed (prs.over()), else None. mergedend.py reads it."""
    return prs.over(pr_of(config, state_dir, record, reads))


def over(config: dict, state_dir: str, record: dict, reads: prs.Reads) -> tuple:
    """(why the story is done with the record's ticket, so its next subtask may start ("ABC-11: its PR #201 is
    open"), its PR while still open or None); ("", None) while its session still builds. reads: this check's looks at
    GitHub."""
    said, key = work.record(state_dir, record["key"]), record["key"]
    if said.get("stopped"):
        return f"{key}: {said['stopped']}", None
    found = pr_of(config, state_dir, record, reads)
    if not found or found["state"] not in SAID:
        return "", None
    return f"{key}: {SAID[found['state']].format(number=found['number'])}", found if found["state"] == OPEN else None


def after_pr(record: dict, opened: dict | None, row: dict) -> dict:
    """{"afterPr": {"number", "branch", "linked"}} for the next subtask's start while the PR before it is open, {}
    once it is not; linked: Jira says the next one depends on the record's ticket or is blocked by it."""
    if not opened:
        return {}
    return {"afterPr": {"number": opened["number"], "branch": opened["branch"],
                        "linked": record["key"] in search.needs(row)}}


def refusal(host: Host, config: dict, state_dir: str, found: dict, key: str, rows: list, held: str = "",
            again: bool = False) -> tuple:
    """(row, "") for a waiting ticket that may start now, else (row or None, why not). held: why its story starts
    nothing (family.held()), "" while it may. again: it was left at its plan (stalled.py): it is started already, so
    its own PR and branch do not count."""
    row = next((one for one in rows if one.get("key") == key), None)
    if held:
        return row, held[0].lower() + held[1:]
    if not row:
        return None, "no longer among your open tickets"
    if row.get("category") != search.TODO and not again:
        return row, f"not in To Do: it is {row.get('status') or 'started'}"
    return row, start.nobody_on(host, config, state_dir, found, key, row, skip=start.OWN if again else ())


def assigned_since(kept: dict, story: str, record: dict, worked: set, state_dir: str) -> list:
    """The story's To Do subtasks of yours in an active sprint that no session of PR Watch's had and none waits for:
    assigned to you since its start (storystart.todo()), in rank order; [] for a ticket with no subtasks. A backlog
    one waits for its sprint, as Plan's do."""
    _, left = family.of(kept, story)
    active = [row for row in left if (row.get("sprint") or {}).get("state") == "active"]
    return order.ordered(storystart.todo(record, active, worked), kept.get("rows") or [], triage.after(state_dir))


def waits(kept: dict, story: str, record: dict, worked: set) -> bool:
    """Whether a subtask of yours will come after the story's session (mergedend.py ends it only when none will): one
    in its line ("waiting"), or one assigned to you since (storystart.todo()) that a check takes once its sprint is
    active and the working hours come. None comes once the story starts nothing (family.held()), but while it is not
    read yet (NOT_READ) one of yours still may: the next read tells whose it is."""
    held = family.held(kept).get(story) or ""
    if held and held != family.NOT_READ:
        return False
    _, left = family.of(kept, story, family.listed)    # opened() leaves a story not read yet out
    return bool(record.get("waiting") or storystart.todo(record, left, worked))


def take_next(host: Host, config: dict, state_dir: str, story: str, record: dict, on: Callable[[dict], dict],
              acts: start.Acts, why: str, later: list, opened: dict | None = None, again: list | tuple = ()) -> None:
    """The first waiting subtask that may start takes the story's session, else the first of `again` (left at its
    plan, stalled.ready()), else the first of `later` (assigned_since()); the waiting ones that may not drop out, the
    others stay as they are. opened: the record's ticket's PR while still open (over())."""
    kept = read.kept(state_dir)
    rows, held = kept.get("rows") or [], family.held(kept).get(story) or ""
    if held == family.NOT_READ:
        return                                            # the story is not read yet: the next read tells whose it is
    found, waiting = who.facts(state_dir, on(config)), order.ordered(record.get("waiting") or [], rows, triage.after(state_dir))
    watched = [repo["name"] for repo in config.get("repos") or []]
    chosen, dropped = None, []
    for key in [*waiting, *again, *later]:
        parked = stalled.stalled(state_dir, key, record)
        row, said = refusal(host, config, state_dir, found, key, rows, held, parked)
        if parked and not said and stalled.unmet(state_dir, key, row):
            continue                                      # a waiting one left at its plan, its sibling not done yet
        if said:
            dropped += [(key, said)] if key in waiting else []
            continue
        try:
            repo, because = pick.pick(watched, row, rows, found, clonefiles.lister(state_dir), pick.full_names(config),
                                       repoclues.merged(host, config), repoclues.holds(host, config))
        except ValueError as failure:
            dropped += [(key, str(failure))] if key in waiting else []
            continue
        planned = record.get("byPlan") or []             # the ones My tickets' Plan put in line
        chosen = {"key": key, "title": row.get("title") or "", "repo": repo, "why": because, "state": "starting",
                  "at": host.clock().strftime(clock.STAMP), "after": record["key"], **start.sprint_of(row),
                  **after_pr(record, opened, row), **({"auto": start.BY_PLAN} if key in planned else {}),
                  **{name: record[name] for name in start.STORY_CHOICE if name in record}}   # the story's, not the subtask's
        rest = waiting[waiting.index(key) + 1:] if key in waiting else []
        chosen.update({"waiting": rest} if rest else {})
        chosen.update({"byPlan": [one for one in planned if one in rest]} if set(planned) & set(rest) else {})
        break
    if not chosen and not dropped:                        # nothing may start yet: the record keeps why it is over,
        if record.get("over") != why and not opened:     # so later checks ask GitHub no more; a PR still open is
                                                          # asked again, as it may merge meanwhile
            starts.settle(state_dir, story, record, dict(record, over=why))
        return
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


def follow(host: Host, state_dir: str, on: Callable[[dict], dict], acts: start.Acts, working: bool = True,
           reads: prs.Reads | None = None) -> None:
    """After each check: the sessions that ended (start.sweep()), then each story done with its ticket (over()) takes
    its next subtask, one that waits, one left at its plan with no session (stalled.py) or, inside the working hours
    (working), one assigned to you since (assigned_since()). on(config): who is on each ticket from the dashboard's side, asked only when one may start;
    reads: this check's looks at GitHub (prs.Reads), shared with the steps after."""
    start.sweep(host, state_dir, acts)
    reads = reads or prs.Reads(host)
    config, kept, worked = start.config_of(host, state_dir), read.kept(state_dir), work.worked(state_dir)
    for story, record in starts.kept(state_dir).items():
        if not record.get("key") or record.get("state") == "starting":
            continue
        later = assigned_since(kept, story, record, worked, state_dir) if working else []
        again = stalled.ready(state_dir, kept, story, record)
        if record.get("waiting") or again or later:
            why, opened = (record["over"], None) if record.get("over") else over(config, state_dir, record, reads)
            if why and finish.owed(config, state_dir, record["key"]):
                continue                                  # its PR merged: its session finishes the delivery first
            if why:                                       # kept once over for good (take_next())
                take_next(host, config, state_dir, story, record, on, acts, why, later, opened, again)
