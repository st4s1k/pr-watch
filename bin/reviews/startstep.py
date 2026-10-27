"""The start step, at the end of each check of the watcher and after a repo's look (startsoon.py): the sessions' turn
(turn.py), then, unless the network or Claude's plan limit pauses everything, the next queued PRs start, as many as
each queue has free workers (start_next()): its folder fetched (folders.py), its line checked again (startpick.py),
the switches read again, its session started (launch.py). A start that fails holds back only what it fails for: a
repo's folder, clone or fetch that repo's PRs, a session's start its own PR, a login check every PR (the top's
start_round(), bin/startfail.py). One start at a time (start.lock)."""
from __future__ import annotations

import json
import os
import sys
import uuid
from datetime import datetime
from typing import Any, Collection, Dict, List, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import tools  # noqa: E402
from core.files import locked, write_json  # noqa: E402
from netpause import api as netpause  # noqa: E402
from reviews import (folders, history, jobfiles, launch, passend, passstates, queue, ready, readsnow, records,  # noqa: E402
                     rogue, startpick, startsoon, turn, usagehold)
from reviews.top import Said, Top  # noqa: E402
from settings import api as settings  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

Slots = Tuple[Dict[str, int], Dict[str, str], Set[str]]   # ({queue: busy}, {folder: "web#77"}, {"web#77", …})


def tick(top: Top, config: Dict[str, Any], needs: Dict[str, Collection[int]], now: Optional[datetime] = None,
         fresh: Optional[Set[Any]] = None, skip: Collection[str] = ()) -> List[Said]:
    """One turn, at the end of a watcher cycle (also after a repo's look: startsoon.py). needs: {repo name: {PR numbers
    that need a pass}} for the repos checked (one whose check failed keeps its queue). fresh: the cycle's {(repo, PR)}
    queued in it (queue.settle_waits()); None: the start step alone. skip: repos left out. Returns what to log."""
    now = now or top.clock()
    ready.lacking(top, config)
    said = queue.settle_waits(top, config, now, fresh)
    path = records.home(config, "sessions.json")
    with locked(path):
        sessions = records.load(path, {})
        before = json.dumps(sessions, sort_keys=True)
        # without tmux nothing can be told about them
        said += turn.settle(top, config, sessions, now) if tools.find("tmux") else []
        if json.dumps(sessions, sort_keys=True) != before:
            top.save_sessions(config, sessions)
        said += top.settle_reopened(config, now) if tools.find("tmux") else []
        reopened = records.load(records.home(config, "reopened.json"), {})   # the links of the sessions gone, the
        jobfiles.prune(config, [*sessions.values(), *reopened.values()], now)   # versions kept
        if (sessions or reopened) and tools.find("tmux"):
            top.keep_timer()
    if fresh is not None and (sessions or reopened or ready.active(config)[0]):
        rogue.check(top, config, now)                     # a check's: sessions.log kept true, rogue sessions said
    if netpause.on(config["state_dir"]) or top.plan_holds(config, now):   # no network, or Claude's plan limit:
        return said                                       # nothing starts until the pause ends, or the reset
    with locked(records.home(config, "start")):           # one start at a time: a cycle's, or Review now's
        startsoon.stepped(config)                         # a worker freed before this is this step's to fill
        return said + start_next(top, top.reread(config), needs, now, skip)   # the switches as they are now


def folder_of(config: Dict[str, Any], record: Dict[str, Any]) -> str:
    """The folder a running pass works in: its own (folders.own_copy()), else the one it started in (a record from
    before "where": its repo's folder, or pr-watch's clone)."""
    if record.get("copy") or record.get("where"):
        return record.get("copy") or record["where"]
    repo = next((repo for repo in config["repos"] if repo["name"] == record.get("repo")), {})
    return repo.get("folder") or os.path.join(config["state_dir"], "checkouts", str(record.get("repo")))


def slots(top: Top, config: Dict[str, Any], sessions: Dict[str, Any]) -> Slots:
    """The passes that run now: ({queue: how many}, {the folder each works in: "web#77"}, {"web#77", ...}). A queue
    starts another while it has fewer than the top's at_once() (each queue apart: a private review never waits for
    someone else's PR, nor the other way round); a folder in use (your repos[].folder, or pr-watch's clone when no
    worktree of it could be made) takes no second pass, and a PR whose pass runs no second one."""
    busy: Dict[str, int] = dict.fromkeys(settings.AT_ONCE_QUEUES, 0)
    taken: Dict[str, str] = {}
    runs: Set[str] = set()
    for record in sessions.values():
        if isinstance(record, dict) and not record.get("passEndedAt"):
            busy[top.queue_of(record)] += 0 if top.paused(record) else 1   # paused: its PR and folder, no worker
            taken[folder_of(config, record)] = f"{record.get('repo')}#{record.get('pr')}"
            runs.add(taken[folder_of(config, record)])
    runs |= readsnow.thread_busy(top, config)             # the review answering your session reads a push of it
    for record in records.load(records.home(config, "reopened.json"), {}).values():   # your folder: a reopened
        if isinstance(record, dict) and (record.get("thread") or record.get("talk")):   # session holds it too, but
            continue                                      # not one that only answers your session ("talk": an older
        repo = passend.repo_of(config, record) if isinstance(record, dict) else None   # copy's flag)
        if repo and repo.get("folder") and record.get("where") == repo["folder"]:
            taken.setdefault(repo["folder"], f"{record.get('repo')}#{record.get('pr')}")
    return busy, taken, runs


def start_next(top: Top, config: Dict[str, Any], needs: Dict[str, Collection[int]], now: datetime,
               skip: Collection[str] = ()) -> List[Said]:
    """tick()'s start: the next queued PRs, as many as each queue has free slots. A session's start that fails holds
    back only its own PR (failing["web#77"], said as the round ends) and the next PR goes on; a login check that
    fails, or a second PR's that fails the same way in the same round (tmux missing), fails for every PR (failing[""])
    and ends the round (the top's start_round()). Returns what to log."""
    path, said = records.home(config, "sessions.json"), []
    failing = records.load(records.home(config, "failing.json"), {})
    known, held, failed = dict(failing), set(skip), top.start_round(config, failing, now)
    while True:
        busy, in_use, runs = slots(top, config, records.load(path, {}))   # again after each start: config too
        full = {queue for queue, count in busy.items() if count >= top.at_once(config, queue)}   # (reread below)
        if went_on := top.go_on_next(config, full, now):  # a paused pass whose turn came: first, in its session
            said += went_on
            continue
        picked = startpick.take_next(top, config, needs, now, pick=len(full) < len(busy), skip=held, said=said,
                                     full=full, folders=in_use, runs=runs)
        if picked is None:
            break
        repo, entry = picked
        if usagehold.check(top, config, repo, entry, now):   # a limit of the Usage tab holds this pass: it stays in
            held.add(top.pr_key(repo["name"], entry["pr"]))  # line, the next one may start
            continue
        if shortpasses.kind(entry):                       # a short pass works in pr-watch's own clone, never your
            repo = dict(repo, folder="")                  # folder
        tag = f"{repo['name']} PR {entry['pr']}"
        cloned = repo.get("folder") or os.path.exists(os.path.join(folders.clone_of(config, repo), ".git"))
        top.preparing_at(config, repo["name"], entry, top.FETCHING if cloned else top.CLONING)   # its card
        try:
            where = folders.checkout(top, config, repo)   # a first clone or a fetch takes a while: not under the
                                                          # sessions lock (a release or a Stop does not wait)
        except Exception as failure:                      # this repo's folder, clone or fetch: another repo goes on
            held.add(repo["name"])
            said += top.not_started(config, failing, repo, entry, failure, now)
            continue
        if top.off_state(config):                         # Shut down during the clone or fetch: it stays in
            break                                         # line, nothing starts
        try:                                              # marked while it waited (a pass that ended just
            line = shortpasses.module(entry).still_due(top.reread(config), repo, entry) if shortpasses.kind(entry) \
                else top.full_due(repo, entry["pr"], bool(entry.get("private"))) if top.full_review(entry) \
                else startpick.private_line(top, config, repo, entry["pr"]) if entry.get("private") \
                else startpick.waiting_line(top, repo, entry["pr"])   # after a check read the marks): no second pass
        except Exception as failure:
            held.add(repo["name"])
            said += top.not_started(config, failing, repo, entry, failure, now)
            continue
        top.started_again(config, failing, repo["name"])
        if line is None:
            queue.queue(top, config, repo, entry["pr"], None, None, short_pass=shortpasses.taken(entry))
            said.append((f"{tag}: {queue.noun(entry)} not started: "
                         + (shortpasses.module(entry).GONE if shortpasses.kind(entry)
                            else startpick.nothing_new(top, config, repo, entry['pr'], entry)), None))
            continue
        config, now_repo = top.reread_repo(config, repo)   # the clone, the fetch and the check took a while
        if now_repo and shortpasses.kind(entry):
            now_repo = dict(now_repo, folder="")
        why = startpick.switched_off(top, config, now_repo, entry, top.clock())
        if why is None:                                   # outside the hours or shut down now: it waits
            break
        if why:
            queue.queue(top, config, repo, entry["pr"], None, None, short_pass=shortpasses.taken(entry))
            said.append((f"{tag}: {queue.noun(entry)} not started: {why}", None))
            continue
        repo = now_repo or repo                           # its entry now: switched_off() said "" for no other
        folders.sweep_copies(config, records.load(path, {}))   # starts take turns (start.lock): none is made meanwhile
        top.tidy_clone(config, repo["name"], where, records.load(path, {}))   # git's tidy-up, nothing in the clone
        top.preparing_at(config, repo["name"], entry, top.STARTING)
        session = str(uuid.uuid4())                       # its folder is named after it
        copy = folders.own_copy(top, config, repo, entry, where, session)
        if copy is None and where in slots(top, config, records.load(path, {}))[1]:   # no worktree: the clone is in
            held.add(repo["name"])                        # use; its PRs wait for it; another repo's start
            continue
        try:
            with locked(path):
                sessions = records.load(path, {})
                left = sessions.get(records.name_in(sessions, repo["name"], entry["pr"]))   # its older window: start()
                record = launch.start(top, config, repo, entry, copy or where, now, session)   # closes it
                if copy:
                    record["copy"] = copy
                sessions[record["name"]] = record
                top.save_sessions(config, sessions)
                # its PR's older window, in sessions.log: "replaced by a newer review"
                history.started(config, record, now, top.job_of(config, record))
                top.keep_timer()
        except Exception as failure:                      # its own start (tmux: command too long): the next goes on
            folders.drop_copy(config, {"repo": repo["name"], "copy": copy})
            told, every = failed.start_failed(repo, entry, failure)
            said += told
            if every:                                     # not logged in, tmux: no PR starts before the next cycle
                break
            held.add(top.pr_key(repo["name"], entry["pr"]))
            continue
        if (left or {}).get("copy") != copy:              # the same PR's folder: own_copy() made it again
            folders.drop_copy(config, left)
        top.started_again(config, failing, "")
        top.started_again(config, failing, top.pr_key(repo["name"], entry["pr"]))
        if shortpasses.kind(entry):                       # before it leaves the line: it started, it was not dropped
            passstates.short(config["state_dir"], repo["name"], entry["pr"], str(shortpasses.kind(entry)), "running",
                             passstates.APP)
        # started: off the queue
        queue.queue(top, config, repo, entry["pr"], None, None, short_pass=shortpasses.taken(entry))
        if entry.get("why") == "hours":                   # decided now, so counted now
            top.count_auto(config)
        said.append((f"{tag}: {queue.noun(entry)} started (tmux {record['name']})", None))
    top.prepared(config)                                  # its card reads the rest from the pass
    said += failed.end()                                  # each PR held: said under its own key
    if not records.load(records.home(config, "queue.json"), []):
        failing = {}                                      # nothing waits: a failure that comes back is said again
    if failing != known:
        write_json(records.home(config, "failing.json"), failing)
    return said
