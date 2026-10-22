"""The queue: the PRs that wait for a review pass (<state_dir>/background/queue.json). An event of the watcher's check
puts its PR in line (queue()): a newer event of the same PR replaces its entry, one decided "notify only" takes it off.
One of the author's own (a push, a reply, a resolve) waits while some of the reviewer's comments on it are open and
unanswered, and a private review from a push of yours waits until your pushes stop; settle_waits() ends each wait. A
push to the head the running pass of that PR reads is kept, never shown (shown()), and leaves with that pass when it is
stopped or dies (drop_hidden()). Its order: queueorder.py; its starts: startstep.py. The settings, the watcher's marks
and Review now's full review are the top's (top.py)."""
from __future__ import annotations

import os
import re
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, List, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import parse_stamp  # noqa: E402
from core.files import locked, write_json  # noqa: E402
from core.log import log_action, one_line  # noqa: E402
from myprs import api as myprs  # noqa: E402
from reviews import passstates, queueorder, readsnow, records  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from reviews.top import Reads, Said, Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

PUSH_TO = re.compile(r": pushed [0-9a-f]+ -> ([0-9a-f]{7,40})$")   # an event line's push: the head it pushed
THREADS = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { isResolved comments(first: 100) { nodes { author { login } } } } } } } }"""


def queue(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int, lines: Any, why: Optional[str],
          retried: bool = False, asked: bool = False, event: Optional[str] = None, private: bool = False,
          pushed: bool = False, head: Optional[str] = None, text: Optional[str] = None, short_pass: Any = None,
          text_only: bool = False, full: bool = False, kept: Optional[Dict[str, Any]] = None) -> List[Said]:
    """Puts one PR in line for a background pass: why "auto" (decided and counted) or "hours" (it came outside the
    working hours; decided when they start). A newer event of the same PR replaces its entry; one with why None
    (notify only: over the size, the daily limit, its repo off) takes it off the queue. asked: Review now (first; full:
    its full review, bin/reviews/fullreview.py); retried: its pass stopped at its time limit, this its one more try (last).
    event: its line in `watch-prs.py check`; one of the author's (a push, a reply, a resolve), with some of the
    reviewer's comments open and unanswered, waits for the author (the entry's "wait", the top's quiet_until()): one
    threads read, none when the PR's mark says none of them was open. A Review now in line stays one. private: a
    private review of your own PR (My PRs, bin/selfreview.py); pushed: its event is a push of yours, and the pass waits
    until your pushes stop (the entry's "wait" with "pushes"). head, text: the head (and for a private review the
    title-and-description hash) it is for; an event line's push names its head. A push to the head the pass of that
    PR that runs now reads is kept, never shown (shown(): it runs only if that pass records nothing). short_pass: a
    short pass (bin/shortpass.py: {kind: its data}; {kind: True} with why None to take one off), an entry of its own
    next to the PR's review. text_only: a private pass on the title and description alone (bin/myprs/textpass.py),
    unless its entry in line reads more. kept: the place in line of a pass the plan's limit stopped (the top's
    kept_place()). Returns what to log: a wait that starts, or ends at this event, or that the running pass reads it."""
    path = records.home(config, "queue.json")
    if not why and not os.path.exists(path):
        return []
    tag, counts, said = f"{repo['name']} PR {number}", None, []
    moved = PUSH_TO.search(event or "")
    head = head or (moved.group(1) if moved else None)
    read = bool(why and moved and not (asked or retried)) \
        and readsnow.already_read(readsnow.reads_now(top, config, repo["name"], number), head)
    if read and head:                                     # no wait for the author either: it shows only if that
        said.append((f"{tag}: pushed {head[:7]}: the running review already reads it", None))   # pass records nothing
    if why == "auto" and event and not (read or retried or asked) and top.quiet_minutes(config) and by_author(event):
        try:
            counts = open_comments(top, repo, number) if marked_open(top, config, repo, number) else (0, 0)
        except Exception as failure:                      # not read: it starts at once, as with none open
            log_action(config["state_dir"], f"{tag}: review threads not read, no wait for the author: "
                                            f"{one_line(failure, 120)}")
    with locked(path):
        entries = records.load(path, [])
        old = [entry for entry in entries if (entry.get("repo"), entry.get("pr")) == (repo["name"], number)
               and shortpasses.kind(entry) == shortpasses.kind(short_pass)]
        entries = [entry for entry in entries if entry not in old]
        if why and any(entry.get("why") == "auto" for entry in old):
            why = "auto"                                  # counted once already
        pressed = next((entry for entry in old if entry.get("asked")), None)
        waited = next((entry["wait"] for entry in old if isinstance(entry.get("wait"), dict)), None)
        since = next((entry.get("since") or entry.get("at") for entry in old if entry.get("since") or entry.get("at")),
                     (kept or {}).get("since"))           # its first time in line: what max_wait counts from
        if why:
            at = (kept or {}).get("at") or stamp(top.clock())
            front, rank = False, next((entry["placed"] for entry in old if queueorder.placed(entry)),
                                      (kept or {}).get("placed"))   # your order: kept across its newer events;
            if asked or retried:                          # a Review now pressed now: to the very front
                rank = None
            if pressed and not retried:                   # Review now: still first, in press order, no wait
                asked, at, counts, front = True, pressed.get("at") or at, None, bool(pressed.get("front"))
                full = full or top.full_review(pressed)
            short = shortpasses.data(short_pass)
            entry: Dict[str, Any] = {
                "repo": repo["name"], "pr": number, "lines": lines, "why": why, "at": at,
                "since": since if since and not retried else at,
                **({"retried": True} if retried else {}), **({"asked": True} if asked else {}),
                **({"front": True} if front else {}), **({top.FULL_REVIEW: True} if full else {}),
                **({"placed": rank} if rank is not None else {}), **({"private": True} if private else {}),
                **({myprs.TEXT_ONLY: True} if text_only and all(e.get(myprs.TEXT_ONLY) for e in old) else {}),
                **({str(shortpasses.kind(short_pass)): short} if short else {}),
                **({"head": head} if head else {}), **({"text": text} if head and text else {})}
            if pushed and not asked and not retried and top.quiet_minutes(config):   # you push: one pass once you
                entry["wait"] = {"since": (waited or {}).get("since") or at, "pushes": True}   # stop, at the latest
                if not waited:                                                               # 3 x quiet after the first
                    said.append((f"{tag}: private review waits until you stop pushing", None))
            elif counts and counts[0]:                    # the author is working through the comments: a new
                entry["wait"] = {"since": (waited or {}).get("since") or at,   # event, and the cap stays
                                 "unanswered": counts[0], "open": counts[1]}
                if not waited:
                    said.append((f"{tag}: background review waits for the author: {counts[0]} of {counts[1]} "
                                 "comments unanswered", None))
            elif waited and counts:
                said.append((f"{tag}: background review waits no more: all answered", None))
            entries.append(entry)
        if old or why:
            write_json(path, entries)
    if shortpasses.kind(short_pass):                      # a short pass in line, or off it: a line of its table
        passstates.short(config["state_dir"], repo["name"], number, str(shortpasses.kind(short_pass)),
                         "queued" if why else "dropped", passstates.APP, why=why or "")
    return said


def by_author(event: str) -> bool:
    """True for an event line of the author's making: a push, a reply, a resolve (not a new PR)."""
    reason = event.split("): ", 1)[-1]
    return reason.startswith(("pushed ", "new replies or reviews from ")) or " resolved " in reason


def marked_open(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int) -> bool:
    """False when the PR's mark (its last pass) says none of the reviewer's comments on it was open: only a pass
    adds them, and a resolve only takes them away, so nothing needs reading. True otherwise (no mark, an old one)."""
    seen = records.load(top.review_state_file(config, repo), {}).get(str(number)) or {}
    return (seen.get("threads") or {}).get("open") != 0


def open_comments(top: Top, repo: Dict[str, Any], number: int) -> Tuple[int, int]:
    """(unanswered, open): the reviewer's review threads on a PR that are not resolved, and how many of them nobody
    has answered (their last comment is the reviewer's own). Raises when gh fails."""
    owner, name = repo["repo"].split("/")
    unanswered, count, after = 0, 0, None
    for _ in range(30):
        page = top.gh(repo["host"], "api", "graphql", "-f", f"query={THREADS}", "-f", f"owner={owner}",
                      "-f", f"name={name}", "-F", f"number={number}", *(["-f", f"after={after}"] if after else []),
                      timeout=60)
        threads = page["data"]["repository"]["pullRequest"]["reviewThreads"]
        for thread in threads["nodes"]:
            who = [(comment.get("author") or {}).get("login") for comment in thread["comments"]["nodes"]]
            if who and who[0] == repo["me"] and not thread["isResolved"]:
                count += 1
                unanswered += who[-1] == repo["me"]
        if not threads["pageInfo"]["hasNextPage"]:
            break
        after = threads["pageInfo"]["endCursor"]
    return unanswered, count


def settle_waits(top: Top, config: Dict[str, Any], now: datetime, fresh: Optional[Set[Any]]) -> List[Said]:
    """The PRs in line that wait for their author: the wait ends when its time is over (quiet_minutes with no new
    event, or 3 x quiet_minutes after it started) or it is not wanted any more (quiet_minutes 0, Review now); fresh
    (a cycle: the PRs whose event it queued, read already) also reads the others' threads once, and ends the wait of
    one whose comments are all answered or resolved. None (the start step alone): no read. Returns what to log."""
    path = records.home(config, "queue.json")
    waiting = [entry for entry in records.load(path, []) if isinstance(entry.get("wait"), dict)]
    by_name, quiet = {repo["name"]: repo for repo in config["repos"]}, top.quiet_minutes(config)
    changes: Dict[Tuple[Any, ...], Optional[Dict[str, Any]]] = {}
    said: List[Said] = []
    for entry in waiting:
        key, tag = (entry.get("repo"), entry.get("pr"), entry.get("at"), shortpasses.kind(entry)), \
            f"{entry.get('repo')} PR {entry.get('pr')}"
        end = top.quiet_until(config, entry)
        if end is None:
            changes[key] = None
        elif end <= now:
            capped = end == parse_stamp(entry["wait"]["since"]) + timedelta(minutes=3 * quiet)
            changes[key] = None
            said.append((f"{tag}: {noun(entry)} waits no more: "
                         + (f"waited {3 * quiet} min" if capped else f"quiet {quiet} min"), None))
        elif fresh is not None and key[:2] not in fresh and key[0] in by_name and not entry["wait"].get("pushes"):
            try:
                unanswered, count = open_comments(top, by_name[key[0]], key[1])
            except Exception:                             # it waits on; the next check reads again
                continue
            if unanswered:
                changes[key] = dict(entry["wait"], unanswered=unanswered, open=count)
            else:
                changes[key] = None
                said.append((f"{tag}: background review waits no more: all answered", None))
    if changes:
        with locked(path):
            entries = records.load(path, [])
            for entry in entries:                         # not one replaced by a newer event meanwhile
                key = (entry.get("repo"), entry.get("pr"), entry.get("at"), shortpasses.kind(entry))
                if key in changes:
                    entry.pop("wait", None)
                    if changes[key]:
                        entry["wait"] = changes[key]
            write_json(path, entries)
    return said


def shown(top: Top, config: Dict[str, Any], entry: Dict[str, Any], sessions: Dict[str, Any],
          claims: Dict[Tuple[Any, int], Any], repos: Dict[str, Dict[str, Any]]) -> bool:
    """False for a queue entry nobody needs to see: one for the head (and text) the pass of its PR that runs now reads
    (it runs after that pass only if the pass ends by itself with nothing recorded; a Stop or a death drops it:
    drop_hidden()), or one for the head that PR is reviewed at already (its start drops it). A Review now or a retry
    is always shown."""
    if entry.get("asked") or entry.get("retried") or shortpasses.kind(entry):
        return True
    head, text = readsnow.entry_reads(top, config, entry)
    if readsnow.already_read(readsnow.reads_now(top, config, entry.get("repo"), entry.get("pr"), sessions, claims),
                             head, text):
        return False
    if not entry.get("head"):
        return True
    if entry.get("private"):
        done = top.private_review(config, entry.get("repo"), entry.get("pr")) or {}
        return not readsnow.already_read((done.get("head"), done.get("text")), head, text)
    repo = repos.get(entry.get("repo") or "")
    done = (records.load(top.review_state_file(config, repo), {}).get(str(entry.get("pr"))) or {}) if repo else {}
    return not readsnow.already_read((done.get("head"), None), head)


def drop_hidden(top: Top, config: Dict[str, Any], running: Reads, repo_name: Optional[str],
                number: Any) -> List[Said]:
    """A pass that was stopped (Stop, its time limit twice) or died is not tried again: the entry hidden behind it
    (shown(): for the head it read, `running` from readsnow.reads_now() before its end) leaves the queue with it.
    Returns what to log."""
    path = records.home(config, "queue.json")
    if not running[0] or not os.path.exists(path):
        return []
    with locked(path):
        entries = records.load(path, [])
        kept = [entry for entry in entries if (entry.get("repo"), str(entry.get("pr"))) != (repo_name, str(number))
                or entry.get("asked") or entry.get("retried") or shortpasses.kind(entry)
                or not readsnow.already_read(running, *readsnow.entry_reads(top, config, entry))]
        if len(kept) == len(entries):
            return []
        write_json(path, kept)
    return [(f"{repo_name} PR {number}: its push of {running[0][:7]} leaves the queue with the stopped review", None)]


def noun(entry: Dict[str, Any]) -> str:
    """How actions.log names a pass: "private review" for your own PR (My PRs), else "background review"."""
    return shortpasses.noun(entry) or ("private review" if entry.get("private") else "background review")
