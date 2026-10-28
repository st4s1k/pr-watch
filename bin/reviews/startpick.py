"""Which queued PR starts next (take_next()), and the checks just before it does: its author's switches and the
working hours (start_decision(), switched_off(): read again from config.json then), and whether it still needs a
pass (waiting_line(): the watcher's own check of that PR; private_line(): a private review's; nothing_new(): why one
does not). The switches' rules, the decisions and your private reviews' records are the top's (top.py)."""
from __future__ import annotations

import re
import subprocess
import sys
from datetime import datetime
from typing import Any, Collection, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.files import locked, write_json  # noqa: E402
from core.log import one_line  # noqa: E402
from reviews import passstates, queueorder, ready, records, sessionend, switchoff  # noqa: E402
from reviews.top import Said, Top  # noqa: E402
from settings import api as settings  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

Picked = Tuple[Dict[str, Any], Dict[str, Any]]         # (the repo's entry in the config, the queue entry)
AUTO_REVIEW_KEY = str(settings.switch_row("auto_review").key)   # the switch's key in settings.log


def take_next(top: Top, config: Dict[str, Any], needs: Dict[str, Collection[int]], now: datetime, pick: bool = True,
              skip: Collection[str] = (), said: Optional[List[Said]] = None, full: Collection[str] = (),
              folders: Collection[str] = (), runs: Collection[str] = ()) -> Optional[Picked]:
    """The queue's turn: the PRs that no longer need a pass dropped (all of them while background sessions are off), and
    with `pick` the next one to start, in the queue's order; not of a queue in `full` (its slots all busy:
    startstep.slots()), not of a repo in `skip`, nor a PR in it ("web#77": its own start failed), nor of a repo whose
    own folder (repos[].folder) is in `folders` (a pass works there), nor one in `runs` ("web#77": its pass runs; it
    starts again after it). Returns (repo, entry), or None. It stays on the queue until it has started. said: gets an
    actions.log line for each PR dropped because a switch is off (automatic review, background sessions, its repo's
    Auto review)."""
    path = records.home(config, "queue.json")
    picked, said = None, [] if said is None else said
    with locked(path):
        entries = records.load(path, [])
        count = len(entries)
        by_name = {repo["name"]: repo for repo in config["repos"]}
        (on, why), asks = ready.active(config), ready.active(config, asked=True)[0]   # off: what waits is dropped
        dropped = [entry for entry in entries if not on and not (asks and entry.get("asked"))]   # but a Review now while asks
        said += [(f"{entry.get('repo')} PR {entry.get('pr')}: background review not started: {why}"   # (a session you open follows)
                  f"{switchoff.since(config, AUTO_REVIEW_KEY) if why == 'automatic review is off' else ''}", None)
                 for entry in dropped]
        entries = [entry for entry in entries if entry not in dropped and entry.get("repo") in by_name   # your own PR's private review
                   and (entry["repo"] not in needs or entry.get("pr") in needs[entry["repo"]] or entry.get("private")
                        or shortpasses.kind(entry) or top.full_review(entry))]   # a short pass's own check, or due()
        if pick and asks:
            claims = top.live_claims(config, now)
            sessions = records.load(records.home(config, "sessions.json"), {})
            reopened = records.load(records.home(config, "reopened.json"), {})
            for entry in queueorder.in_order(top, entries, config, now):
                key = top.pr_key(entry["repo"], entry["pr"])   # a PR whose own start failed is in skip too
                if entry["repo"] in skip or key in skip or top.queue_of(entry) in full or key in runs \
                        or (by_name[entry["repo"]].get("folder") in folders and not shortpasses.kind(entry)):
                    continue
                if shortpasses.kind(entry) and sessionend.window_of(sessions, reopened, entry):
                    kind = shortpasses.module(entry)      # a window still up (idle ones closed at this turn, close_why())
                    gone = kind.still_due(config, by_name[entry["repo"]], entry) is None   # waits for it, unless done
                    passstates.short(config["state_dir"], entry["repo"], entry["pr"], str(shortpasses.kind(entry)),
                                     "dropped" if gone else "waits", passstates.APP, why=kind.GONE if gone else "")
                    if gone:
                        entries.remove(entry)
                        said.append((f"{entry['repo']} PR {entry['pr']}: {kind.NOUN} not started: {kind.GONE}", None))
                    continue
                quiet = top.quiet_until(config, entry)
                if quiet and quiet > now:                 # it waits for its author: a burst of events, one pass
                    continue
                repo = by_name[entry["repo"]]
                decision = start_decision(top, config, repo, entry, now)
                if decision == "drop":
                    entries.remove(entry)
                    if entry.get("why") == "auto":            # a switch off decides for its author
                        said.append((f"{repo['name']} PR {entry['pr']}: background review not started: "
                                     f"{top.switch_reason(config, repo, entry)}", None))
                if decision == "start" and (repo["name"], entry["pr"]) not in claims:   # claimed: reviewed by hand
                    picked = (repo, entry)
                    break
        if len(entries) != count:
            write_json(path, entries)
    return picked


def start_decision(top: Top, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any],
                   now: datetime) -> str:
    """"start", "wait" (outside the working hours, but a Review now) or "drop" (a switch off decides for its author:
    the top's switch_off(); or a PR that waited for the hours is over the size or daily limit now: it was notified)."""
    local, asked = now.astimezone(), entry.get("asked")      # Review now: you asked for it, the hours never hold it
    if entry.get("why") == "auto":
        if top.switch_off(config, repo, entry):          # its author's rules: a switch off decides
            return "drop"
        return "start" if asked or top.working_hours(config, local)["active"] else "wait"
    auto, text = top.review_decision(config, repo, entry.get("lines"), now=local, hours=not asked,
                                     author=top.switch_author(config, repo, entry), asked=bool(asked))
    return "start" if auto else "wait" if text.startswith(top.OUTSIDE) else "drop"


def switched_off(top: Top, config: Dict[str, Any], repo: Optional[Dict[str, Any]], entry: Dict[str, Any],
                 now: datetime) -> Optional[str]:
    """The switches read again just before a pass starts (config: config.json as it is now; repo: its entry there,
    or None): "" when it starts; a reason when it leaves the line (its rules say Only when you ask, or for a private
    review My PRs' Auto review is off, and you did not ask for it with Review now; the repo no longer watched);
    None when it stays in line (outside the working hours unless you asked for it with Review now, Shut down)."""
    if repo is None:
        return "its repo is no longer watched"
    on, why = ready.active(config, asked=bool(entry.get("asked")))
    if not on:
        return str(why) + (switchoff.since(config, AUTO_REVIEW_KEY) if why == "automatic review is off" else "")
    if top.switch_off(config, repo, entry):              # its author's rules: a switch off decides
        return top.switch_reason(config, repo, entry)
    if top.mine_off(config, entry):
        return top.MINE_OFF + switchoff.since(config, top.MINE_KEY)
    if top.off_state(config) or (
            not entry.get("asked") and not top.working_hours(config, now.astimezone())["active"]):
        return None
    return ""


def waiting_line(top: Top, repo: Dict[str, Any], number: int) -> Optional[str]:
    """The PR's line in `watch-prs.py check` ("PR 215 (2 lines): new PR by lena: ..."): it needs a pass (new, a push, a
    reply or review, a resolved comment), or None. Raises RuntimeError when the check fails."""
    run = subprocess.run([sys.executable, top.WATCH, "check", repo["name"], str(number)], capture_output=True,
                         text=True, timeout=120)
    if run.returncode != 0:                               # the last line of its traceback says what gh answered
        last = (run.stderr.strip().splitlines() or ["watch-prs.py check failed"])[-1]
        raise RuntimeError(one_line(re.sub(r"^\w*(Error|Exception): ", "", last), 200))
    return next((line for line in run.stdout.splitlines() if line.startswith(f"PR {number} ")), None)


def nothing_new(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int,
                entry: Optional[Dict[str, Any]] = None) -> str:
    """Why a PR in line needs no pass any more: "already reviewed at 7a39580, nothing new since" when it is marked at
    its head (a private review: its record), else (closed, a draft, gh not answering) "it needs no review now"; a
    Review now's (the top's full_due()) needs none only when it is no PR to review any more."""
    if top.full_review(entry or {}):
        return "it is closed, a draft or not one to review now"
    if (entry or {}).get("private"):
        head = (top.private_review(config, repo["name"], number) or {}).get("head")
    else:
        head = (records.load(top.review_state_file(config, repo), {}).get(str(number)) or {}).get("head")
    try:
        now = head and top.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                              "headRefOid", timeout=60)["headRefOid"]
    except Exception:
        now = None
    return f"already reviewed at {head[:7]}, nothing new since" if head and head == now else "it needs no review now"


def private_line(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int) -> Optional[str]:
    """A private review's check before it starts: "PR 199 (40 lines)" while it is an open PR of yours (a draft too)
    whose head was not reviewed in private yet; else None. Raises RuntimeError when gh fails."""
    pr = top.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                "state,author,headRefOid,title,body,additions,deletions", timeout=60)
    if pr["state"] != "OPEN" or (pr.get("author") or {}).get("login") != repo["me"]:
        return None
    if top.reviewed_at(config, repo, number, pr):
        return None
    return f"PR {number} ({pr['additions'] + pr['deletions']} lines)"
