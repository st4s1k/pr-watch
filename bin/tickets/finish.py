"""After its PR merges, PR Watch's session on the ticket finishes the delivery (Settings › Automation › Finish in Jira,
on by default): the PR's description made true, the QA note in the story's status comment (the pr-implement skill's
"After the merge"); the ticket's moves in Jira are PR Watch's (move.py). This keeps who owes it: <state_dir>/tickets/finish.json, {KEY: {"story",
"repo", "since": the step "pr"'s time, "merged": {"number", "sha", "at"} once PR Watch saw the merge, "told" when its
session got the word, "resumed" when a session that had ended was started again for it, "over" once given up, "pr"
the number of the PR it was given up on, "closed" when that PR closed without a merge}}.
owe() adds each ticket at step "pr"; follow() looks for its merge, whatever the switch (Jira moves follow it), tells the
story's session once ("merged-<KEY>"), or starts again, once, the session that ended on that ticket (the next check
tells it); the session's `step <KEY> done` drops the entry (its merge stays in merges.json: merges()). mergedend.py and subtasks.py leave the session and the story alone while owed() holds. A session that
did not say done within LIMIT of the word (of the merge seen, when it could not be told) is one error in Errors, and
the entry is over: the session ends as before. So is the entry of a PR closed without a merge.
A story built as itself gets an entry too once all its subtasks merged (_finish_stories), so its key finishes.
Read back: a ticket that left you (stopped) or is Done in Jira, with no entry, gets one with "back": it is looked at
(GitHub's answer kept as "pr") and never told, so a merge nobody saw still counts; the PR of a ticket whose steps ran
under the story's key is found whatever the story's last "pr" step says. A story built as itself whose subtasks are
all Done in Jira and each merged or over is "delivered" (delivered.py): {"merged": [numbers], "closed": [numbers]}.
A merge older than STALE (a PR merged before this was on), or seen while the switch is off, is not finished."""
from __future__ import annotations

import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import delivered, fields, flow, pick, prs, read, start, starts, work  # noqa: E402

FILE = "finish.json"
LEDGER = "merges.json"                                 # {KEY: {"story", "merged" or "pr", "closed"}} of each entry `step <KEY> done` dropped
NONE = {"state": "none"}                               # GitHub's answer for a ticket with no PR of yours
LIMIT = timedelta(hours=2)                             # the session's time to say done once told
STALE = timedelta(days=1)                              # a merge older than this was before the switch: not finished
MERGED = ("PR Watch: {key}'s PR #{number} merged{sha}. Finish the delivery now by the pr-implement skill's \"After "
          "the merge\"; then `step {key} done`.")
LATE = "{key}: its session did not finish the delivery after PR #{number} merged"


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """{KEY: entry} as kept, {} before the first."""
    return files.read_json(path(state_dir))


def _ledger(state_dir: str) -> str:
    return os.path.join(os.path.dirname(path(state_dir)), LEDGER)


def entries(state_dir: str) -> dict:
    """{KEY: entry} of every ticket PR Watch looked at: the entries kept and the ones `step <KEY> done` dropped (the
    ledger, which keeps only their story, PR and merge)."""
    return {**files.read_json(_ledger(state_dir)), **kept(state_dir)}


def merges(state_dir: str) -> dict:
    """{KEY: {"story", "merged": {"number", "sha", "at"}}} of every ticket PR Watch saw merge: the entries kept and
    those `step <KEY> done` dropped (the ledger), so a story's count of merged PRs stays when its subtasks are done."""
    return {key: entry for key, entry in entries(state_dir).items() if entry.get("merged")}


def number(entry: dict) -> int | None:
    """The number of the PR an entry saw merge, or was given up on; None for a closed one or none seen."""
    return (entry.get("merged") or {}).get("number") or (None if entry.get("closed") else entry.get("pr"))


def _drop(state_dir: str, key: str, entry: dict) -> None:
    """The entry of a ticket whose session said done goes; its merge or PR stays in the ledger (entries())."""
    if entry.get("merged") or entry.get("pr"):
        ledger = _ledger(state_dir)
        with files.locked(ledger):
            kept_of = {name: entry[name] for name in ("merged", "pr", "closed") if entry.get(name)}
            files.write_json(ledger, {**files.read_json(ledger), key: {"story": entry.get("story"), **kept_of}})
    _change(state_dir, key, None)


def _owes(state_dir: str, story: str, record: dict, ticket: str, done: set) -> dict | None:
    """The entry ticket `ticket` of the story's session gets, or None: at step "pr", the PR is looked for from that
    step on ("since"); with no step of its own (its session said them under the story's key) while the story's own
    step is "pr", whenever it opened; a ticket that left you or is Done in Jira, a read back ("back"), never told."""
    own = work.record(state_dir, ticket)
    sharing = ticket != story and not own.get("step")   # the story's PR step is its
    said = work.record(state_dir, story) if sharing else own
    entry = {"story": story, "repo": record.get("repo"), "since": ""}
    if starts.drafted(said):
        return {**entry, "since": "" if sharing else said.get("stepAt") or ""}
    if own.get("step") != work.DONE and (own.get("stopped") or ticket in done):
        return {**entry, "back": True}
    return None


def owe(state_dir: str) -> None:
    """Each ticket of a story's session that is at step "pr" gets an entry, once; it stays after the story moves on
    (so does one that left you or is Done in Jira, as a read back: _owes()). A story built as itself owes through its
    "subtasks", not through its own key."""
    found, done = {}, read.done_keys(state_dir)
    for story, record in starts.kept(state_dir).items():
        if not isinstance(record, dict) or not record.get("key"):
            continue
        key, subtasks = record["key"], record.get("subtasks") or []
        for ticket in subtasks if subtasks and key == story else [key]:
            if found.get(ticket) is None and (entry := _owes(state_dir, story, record, ticket, done)):
                found[ticket] = entry
    gone = files.read_json(_ledger(state_dir))
    with files.locked(path(state_dir)):
        data = kept(state_dir)
        added = {key: entry for key, entry in found.items() if key not in data and key not in gone}
        if added:
            files.write_json(path(state_dir), {**data, **added})


def owed(config: dict, state_dir: str, key: str) -> bool:
    """True while the session owes `step <KEY> done` after the merge: PR Watch saw the merge, the switch is on, the
    entry is not over and the step is not done."""
    entry = kept(state_dir).get(key) or {}
    return bool(flow.finishes(config) and entry.get("merged") and not entry.get("over")
                and work.record(state_dir, key).get("step") != work.DONE)


def follow(host: Host, state_dir: str, on, acts: start.Acts, reads: prs.Reads) -> None:
    """After each check: each ticket owed (owe()) is looked for its PR's merge, whatever Finish in Jira says (Jira
    moves follow the merge: move.py); with Finish in Jira on, its session finishes the delivery (see the module);
    `on(config)`: who is on each ticket, as start.start() asks."""
    config = start.config_of(host, state_dir)
    owe(state_dir)
    for key, entry in kept(state_dir).items():
        if entry.get("over") or (entry.get("delivered") and not entry.get("merged")):
            continue
        if entry.get("back"):                             # a read back: its PR is kept, nobody is told
            _look(host, state_dir, config, reads, key, entry)
        elif work.record(state_dir, key).get("step") == work.DONE:
            _drop(state_dir, key, entry)
        else:
            entry = entry if entry.get("merged") else _look(host, state_dir, config, reads, key, entry)
            if entry and flow.finishes(config):
                _tell(host, state_dir, config, on, acts, key, entry)
            elif entry:                                   # seen with the switch off: Jira moves have it, no session is told
                _change(state_dir, key, {"over": True})
    _finish_stories(state_dir)


def _finish_stories(state_dir: str) -> None:
    """A story built as itself whose subtasks' PRs all merged (each merged in finish.json, or done) gets an entry of its
    own with the last merge, once; a story whose own PR step already gave it an entry gets the merge added to it. Its key
    sat at step "pr" with no merge of its own, so it never finished. The next check tells its session, and `step <STORY>
    done` is accepted. And once every subtask is Done in Jira and merged or over, the story is "delivered" (_deliver())."""
    data, held = kept(state_dir), entries(state_dir)
    done = read.done_keys(state_dir)
    for story, record in starts.kept(state_dir).items():
        subtasks = (record.get("subtasks") or []) if isinstance(record, dict) else []
        if not subtasks or record.get("key") != story:
            continue
        if not (data.get(story) or {}).get("merged") and starts.drafted(work.record(state_dir, story)):
            _merged_last(state_dir, story, record, subtasks, data)
        if not (data.get(story) or {}).get("delivered") and (found := delivered.numbers(subtasks, held, done, number)):
            _keep(state_dir, story, record, {"delivered": found})


def _merged_last(state_dir: str, story: str, record: dict, subtasks: list, data: dict) -> None:
    """The story's entry with the last merge of its subtasks, when each of them merged or is done."""
    merged = [data[key]["merged"] for key in subtasks if (data.get(key) or {}).get("merged")]
    if merged and all((data.get(key) or {}).get("merged") or work.record(state_dir, key).get("step") == work.DONE
                      for key in subtasks):
        _keep(state_dir, story, record, {"merged": max(reversed(merged), key=lambda one: one["at"])})


def _keep(state_dir: str, story: str, record: dict, change: dict) -> None:
    """`change` added to the story's own entry, made as owe() makes it when there is none."""
    since = work.record(state_dir, story).get("stepAt") or ""
    with files.locked(path(state_dir)):
        held = kept(state_dir)
        files.write_json(path(state_dir), {**held, story: {
            **(held.get(story) or {"story": story, "repo": record.get("repo"), "since": since}), **change}})


def _change(state_dir: str, key: str, change: dict | None) -> None:
    """`change` added to the key's entry, or None: the entry dropped."""
    with files.locked(path(state_dir)):
        data = kept(state_dir)
        if change is None:
            data.pop(key, None)
        elif key in data:
            data[key] = {**data[key], **change}
        files.write_json(path(state_dir), data)


def _look(host: Host, state_dir: str, config: dict, reads: prs.Reads, key: str, entry: dict) -> dict | None:
    """The entry with its "merged" once the ticket's PR merged, as GitHub says (kept with the time PR Watch saw it),
    else None. One merged before STALE, closed without a merge, or in a repo no longer watched is over, with the PR's
    number as "pr" ("closed" for a closed one). A read back (entry "back") is over at the first answer: with the number
    of a PR merged at any age, or none."""
    repo = pick.watched(config, entry.get("repo"))
    back = bool(entry.get("back"))
    found = reads.newest(repo, key, entry.get("since") or "", NONE if back else None) if repo else None
    if repo and (not found or found["state"] == "open"):
        return None
    if not found or found["state"] == NONE["state"]:
        _change(state_dir, key, {"over": True})
        return None
    if found["state"] != "merged":
        _change(state_dir, key, {"over": True, "pr": found["number"], "closed": True})
        return None
    now = host.clock()
    try:
        old = now - clock.parse_stamp(found.get("mergedAt") or "") > STALE
    except ValueError:
        old = False
    if old or back:
        _change(state_dir, key, {"over": True, "pr": found["number"]})
        return None
    seen = {"number": found["number"], "sha": found.get("sha") or "", "at": now.strftime(clock.STAMP)}
    _change(state_dir, key, {"merged": seen})
    return {**entry, "merged": seen}


def _tell(host: Host, state_dir: str, config: dict, on, acts: start.Acts, key: str, entry: dict) -> None:
    """The merge is known: the story's session is told once, one that ended on this ticket is started again once, and
    one that never says done is one error."""
    merged, now = entry["merged"], host.clock()
    story = entry.get("story") or key
    record = starts.kept(state_dir).get(story) or {}
    if now - clock.parse_stamp(entry.get("told") or merged["at"]) >= LIMIT:
        _late(host, state_dir, key, merged)               # told, or not reachable at all, for too long
    elif entry.get("told"):
        return
    elif record.get("state") == "started":
        _send(host, state_dir, config, acts, key, entry, record)
    elif record.get("state") == "ended" and record.get("key") == key and not record.get("byYou") \
            and not entry.get("resumed"):
        if start.start(host, state_dir, on, acts, key, auto=start.FINISH)[0] == 200:
            _change(state_dir, key, {"resumed": now.strftime(clock.STAMP)})


def _send(host: Host, state_dir: str, config: dict, acts: start.Acts, key: str, entry: dict, record: dict) -> None:
    merged = entry["merged"]
    sha = f" ({merged['sha'][:7]})" if merged.get("sha") else ""
    status, _ = acts.tell(config, record, MERGED.format(key=key, number=merged["number"], sha=sha),
                          once=f"merged-{key}")
    if status in start.TOLD:                              # held for your approval counts: the word is with the session
        _change(state_dir, key, {"told": host.clock().strftime(clock.STAMP)})
        host.log(state_dir, f"{key}: PR #{merged['number']} merged: its session was told to finish the delivery")


def _late(host: Host, state_dir: str, key: str, merged: dict) -> None:
    _change(state_dir, key, {"over": True})
    host.report(start.SOURCE, "warning", LATE.format(key=key, number=merged["number"]), state_dir=state_dir,
                fix_hint="Open its session and ask it to finish the delivery by the pr-implement skill's \"After "
                "the merge\".", group=f"finish {key}")
