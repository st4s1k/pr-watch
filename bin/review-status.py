#!/usr/bin/env python3
"""Keeps the "reviewing" lock on a PR current while a review runs, with visible progress.

Usage (run in the background, keep the task id):
    review-status.py <repo> <pr> <marker-review-id> <status-file> [session-dir]
    review-status.py --final <repo> <pr> <marker-review-id> <status-file> [session-dir]

<marker-review-id>      the lock's review id; "-" for a pass without a lock (a private review, a lock already off):
                        the loop only keeps the card's counts (steps.json), reads and posts nothing, --final only
                        saves the card's finished steps.

<repo>                  owner/repo, host/owner/repo, or a short name from config.json.

<status-file>           line 1: "<step number> <what is happening>", e.g. "3 reading the code, 9 of 19
                        files". Line 2, optional: what the pass is waiting for, shown as "Waiting for:". Rewrite it
                        at every change; rm it to stop. The number picks the step of REVIEW_STEPS the stepper marks
                        now; steps before it are done, steps after it to come.
<status-file>.interval  optional: seconds between heartbeats, overrides the computed value.
<status-file>.skipped.json  optional: the steps the pass skips from its start, with why (bin/reviews/steps.py).
<status-file>.agents.json  optional: {"<agent label>": ["short name", "what it does"]}, written by the
                        session when it launches a workflow. Labels "verify:<lens>:<n>" and "critic"
                        get a description without an entry. Never put a finding's text here: the
                        body of a REQUEST_CHANGES reads as an objection.
<status-file>.plan.json  written by review-plan.py (bin/reviews/lockqa.py): the questions the review asks, its broad
                        search and its limits, the lock's fold "What the review checked".
[session-dir]           ~/.claude/projects/<project>/<session-id>. Gives two things:
                        - <session-dir>.jsonl, the session's own log: each review step shows how many
                          tool calls ("actions") it took, so a solo review shows movement too, and the card's
                          "What it did" lists them per step (repo-relative paths only; pr-watch's own
                          bookkeeping one row per step; never a finding or this Mac's paths);
                        - <session-dir>/subagents/workflows: for the workflow runs attached to this
                          review only, one more table per phase ("k of n done").
<status-file>.workflows optional: one workflow run id (wf_…) per line, attached to this review. Other
                        workflows of the session are never shown.
The loop stops by itself when the PR closes or merges, or its lock is dismissed, so it can never write over the
finished status. A read of the PR's state that gets no answer (a network blip) is tried again at the next heartbeat,
never an end; three in a row go to errors.log. A session gone quiet ends the loop too: when its log (its helpers' logs,
the status file) has not moved for auto_review.session_minutes (twice that in a background session, whose timer
stops it first; a Mac asleep counts as one minute), the loop takes the lock off as Stop does (dismissed, the claim
released and folded away by `watch-prs.py release`), removes the status file and reports it.

When to push:
  - within 5 s of a new step;
  - within 15 s of another milestone: the rest of the status line changes, or a workflow check finishes;
  - within 5 s of a new action in the running step, but at most once every 20 s for that alone;
  - otherwise on a heartbeat that refreshes the "Updated" time:
    60 s, + 10 s per check running, + 30 s while a build of any tool runs here (bin/guard/buildprocs.py), at most 180 s.
    More checks or a build means a longer step, so fewer refreshes are needed to show it moving.
The loop looks every 5 s (PR_WATCH_STATUS_POLL: other seconds; local files only) and writes each step's count and
the rows of the card's "What it did" into <status-file>.steps.json ("shown") as soon as they change: the dashboard's
card follows them (bin/reviews/passcard.py; the lock's body: bin/reviews/lockbody.py).
Stops by itself when the PR is CLOSED or MERGED. DRY_RUN=1 prints the body once and exits.

--final pushes the finished body once, every step done, one line and the stepper with the fold of what it checked, prints the
time it finished and exits. The line names the commit reviewed and the open comments, from <status-file>.pass.json.
Run it after stopping the loop and right before the lock is dismissed: the lock is taken off in the last step, so the
loop itself can never show that step done. The step counts come from <status-file>.steps.json, which the loop keeps;
the card's finished steps go there too ("finished", not with DRY_RUN=1). FINAL=1 does the same (older callers).
"""
import glob
import os
import sys
import time
from datetime import datetime, timezone

args = [arg for arg in sys.argv[1:] if arg != "--final"]
final = "--final" in sys.argv[1:] or os.environ.get("FINAL") == "1"
repo, pr, marker, status = args[0:4]
no_lock = marker == "-"                                 # a pass without a lock on the PR: the card's counts only
# <owner/repo> may also be a short name from config.json, or host/owner/repo; the host goes to gh via GH_HOST.
sys.dont_write_bytecode = True                         # no __pycache__ next to the code
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guard.api import buildprocs  # noqa: E402
from guard.api import macwait  # noqa: E402
import prwatch  # noqa: E402
from refs import api as refs  # noqa: E402
from reviews import api as reviews  # noqa: E402
if repo.count("/") == 2:
    os.environ["GH_HOST"], repo = repo.split("/", 1)
else:
    try:
        _config = prwatch.load()
        _match = next((r for r in _config["repos"] if repo in (r["name"], r["repo"])), None)
        if _match:
            os.environ["GH_HOST"], repo = _match["host"], _match["repo"]
    except SystemExit:                                  # no config: plain gh defaults
        pass
session_dir = args[4].rstrip("/") if len(args) > 4 else None
if session_dir and session_dir.endswith("subagents/workflows"):
    session_dir = os.path.dirname(os.path.dirname(session_dir))
wf_dir = os.path.join(session_dir, "subagents", "workflows") if session_dir else None
transcript = session_dir + ".jsonl" if session_dir else None
dry_run = os.environ.get("DRY_RUN") == "1"

POLL = max(0.05, float(os.environ.get("PR_WATCH_STATUS_POLL") or 5))   # seconds between two looks at the local files
MILESTONE_PUSH = 15                                    # a detail, waiting or workflow change pushes at most this often
COUNT_PUSH = 20                                        # a count that moved, alone, pushes the lock at most this often


def reference_sources():
    """What the last sync recorded of each reference repo (no network), for the lock's step 3; [] without a config."""
    try:
        return refs.status(prwatch.load())
    except (SystemExit, OSError, KeyError):
        return []


def state_folder():
    """The state folder, or None without a config."""
    try:
        return prwatch.load()["state_dir"]
    except (SystemExit, OSError, KeyError):
        return None


def heartbeat(running):
    try:
        with open(status + ".interval") as override:
            return int(override.read().strip())
    except (OSError, ValueError):
        pass
    build = bool(buildprocs.running(buildprocs.listing(), held=macwait.holding(state_folder())))
    return min(180, 60 + 10 * running + (30 if build else 0))


def lock_dismissed():
    """True once the marker review is dismissed: the pass is over, never write over its finished status."""
    state = prwatch.outside(["gh", "api", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "--jq", ".state"],
                            timeout=60).stdout.strip()
    return state == "DISMISSED"


ENDED = ("CLOSED", "MERGED")
SOURCE = "review passes"
MISSES = 3                                              # unanswered reads in a row before one goes to errors.log
LONGEST_LOOK = 60                                       # a look later than this counts as this: the Mac slept, not the session


def pr_state():
    """"OPEN", "CLOSED" or "MERGED"; "" when gh gave no answer (the network, a timeout): that is not an end. Seen: one
    Wi-Fi blip ended the loop, the lock stayed at its last "Updated", and the finished status said "skipped"."""
    return prwatch.outside(["gh", "pr", "view", pr, "-R", repo, "--json", "state", "-q", ".state"],
                           timeout=60).stdout.strip()


def where():
    """"api PR 215" for the records, and the PR's link."""
    name = reviews.pass_record(status).get("repo") or repo
    return f"{name} PR {pr}", f"https://{os.environ.get('GH_HOST') or 'github.com'}/{repo}/pull/{pr}", name


def activity():
    """What moves while the session works: its log, its helpers' logs and the status file (size and time each)."""
    paths = [status] + ([transcript] + glob.glob(os.path.join(session_dir, "subagents", "**", "*.jsonl"),
                                                 recursive=True) if session_dir else [])
    seen = []
    for path in paths:
        try:
            found = os.stat(path)
            seen.append((path, found.st_size, found.st_mtime_ns))
        except OSError:
            pass
    return seen


def quiet_limit():
    """auto_review.session_minutes: a session whose log has not moved that long is gone (closed mid-pass). Twice that
    in a background session: its timer stops it at its limit first (and tries it once more); this is only the net."""
    try:
        minutes = max(1, int(prwatch.settings_or_defaults()["auto_review"].get("session_minutes")))
    except (TypeError, ValueError, KeyError, SystemExit):
        minutes = prwatch.AUTO_DEFAULTS["session_minutes"]
    return minutes * (2 if os.environ.get("PR_WATCH_BACKGROUND") else 1)


def give_up(minutes):
    """The session went quiet: take the lock off as Stop does, so the PR is not held by a review nobody runs. Seen: a
    pass run by hand whose session closed kept refreshing its lock until the author pushed."""
    what, link, name = where()
    why = f"its session did nothing for {minutes} min"
    problem = ""
    if not no_lock:
        done = prwatch.outside(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}/dismissals",
                                "-f", "event=DISMISS", "-f",
                                f"message=Lock off: the review pass ended ({why}); it no longer holds the merge."],
                               timeout=60)
        problem = "" if done.returncode == 0 else prwatch.one_line(done.stderr or done.stdout or "no answer", 160)
    try:
        os.remove(status)                               # the card and "a review is running" end with it
    except OSError:
        pass
    session = reviews.pass_record(status).get("session")
    if session:                                         # the claim, the watcher told, the dismissed lock folded away
        released = prwatch.outside([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                                                 "watch-prs.py"), "release", name, str(pr), session],
                                   timeout=120)
        print(released.stdout.strip(), flush=True)
    if problem:
        prwatch.report(SOURCE, "error", f"{what}: reviewing lock not dismissed: {problem}",
                       fix_hint="It blocks the merge: dismiss that review on the PR (the link).", link=link, repo=name)
    prwatch.report(SOURCE, "warning", f"{what}: the review session did nothing for {minutes} min: its pass ended"
                   + ("" if no_lock else (", lock not taken off" if problem else ", lock taken off")),
                   fix_hint="Review now on its card starts another pass.", link=link, repo=name)
    print(f"{why}: the pass ended" + ("" if no_lock else f", lock {marker} " + (f"not dismissed: {problem}" if problem
                                                                                  else "dismissed")), flush=True)


if final:
    moment = datetime.now(timezone.utc)
    steps, began = reviews.final_steps(status, transcript)
    record = reviews.pass_record(status)
    comments = record.get("comments")
    comments = comments if isinstance(comments, int) else None
    body = reviews.final_body(status, moment, steps, began, record.get("head"), comments, reference_sources())
    if not dry_run:                                     # the card's finished steps, also with no lock to update
        reviews.save_starts(status, transcript, began, finished=reviews.finished_steps(status, steps, began, comments))
    if dry_run:
        print(body)
    elif no_lock:
        print(f"no lock to update (a private review, or one with its lock off); finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    elif pr_state() not in ENDED:                       # no answer: try the push all the same
        pushed = prwatch.outside(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f",
                                  f"body={body}"], timeout=120)
        if pushed.returncode:                           # GitHub refused or never got it: the lock keeps its old body
            print(f"final status not pushed: {prwatch.one_line(pushed.stderr or pushed.stdout or pushed.returncode)}")
            sys.exit(1)
        print(f"final status pushed; finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    sys.exit(0)

session_log, skips = reviews.SessionLog(transcript), reviews.skipped_steps(status)
calls_at_start = reviews.load_starts(status, transcript)   # a restarted loop keeps the counts of the steps before it
last_key, next_at, last_push, pushed_shown, saved_shown, tables_at = None, 0.0, None, None, False, 0.0
limit = quiet_limit()
quiet, looked, last_moved, misses, retry_at = 0.0, prwatch.clock().timestamp(), activity(), 0, 0.0
while os.path.exists(status):
    try:
        current, detail, waiting = reviews.read_status(status)
    except OSError:
        break
    calls_now = session_log.calls()
    if current is not None and current not in calls_at_start:
        for number in range(current, len(reviews.REVIEW_STEPS) + 1):
            calls_at_start.pop(number + 1, None)
        calls_at_start[current] = calls_now
        saved_shown = False
    steps = (reviews.actions_per_step(session_log.listed, {step: at for step, at in calls_at_start.items()
                                                           if step <= current}, session_log.refused)
             if transcript and current is not None and current in calls_at_start else {})
    shown = reviews.lock_shows(current, steps)
    if current is not None and (saved_shown is False or shown != saved_shown):   # the card follows every action
        reviews.save_starts(status, transcript, calls_at_start, shown)
        saved_shown = shown
    if time.monotonic() >= tables_at:                   # every agent log read whole: not at every look
        workflows, running, milestone = reviews.workflow_tables(status, wf_dir)
        tables_at = time.monotonic() + MILESTONE_PUSH
    now = prwatch.clock().timestamp()
    moving = activity()
    quiet = 0.0 if moving != last_moved else quiet + min(max(0.0, now - looked), LONGEST_LOOK)
    looked, last_moved = now, moving
    if quiet >= limit * 60 and not dry_run:
        if misses >= MISSES:                            # the loop ends: that warning has nothing left to say
            prwatch.recovered(SOURCE, unread, repo=name)
        give_up(limit)
        break
    since = now - last_push if last_push is not None else None
    moved = (current, detail, waiting, milestone) != last_key
    if now >= retry_at and (since is None or (last_key and current != last_key[0]) or (moved and since >= MILESTONE_PUSH)
                            or now >= next_at or (shown != pushed_shown and since >= COUNT_PUSH)):
        body = reviews.running_body(current, detail, waiting, skips, reviews.load_plan(status), workflows,
                                    reviews.pass_minutes(status), reference_sources())
        if current is not None:
            reviews.save_starts(status, transcript, calls_at_start, shown)   # the card's "changed at" moves too
        wait = heartbeat(running)
        if dry_run:
            print(body)
            print(f"(next heartbeat {wait}s, running={running})")
            break
        state = "OPEN" if no_lock else pr_state()      # no lock: the card's counts only, no GitHub read
        what, link, name = where()
        unread = f"{what}: the review's lock is not refreshed: GitHub did not answer"
        if state and misses >= MISSES:                  # it answers again
            prwatch.recovered(SOURCE, unread, repo=name)
        if state in ENDED:
            print(f"PR {pr} is {state.lower()}, stopping")
            break
        if not state:                                   # a blip: the next heartbeat tries again
            misses += 1
            retry_at = now + wait
            print(f"{datetime.now(timezone.utc):%H:%M:%S} no answer from GitHub ({misses} in a row), "
                  f"next try in {wait}s", flush=True)
            if misses == MISSES:
                prwatch.report(SOURCE, "warning", unread, fix_hint="It tries again at each heartbeat; nothing to do "
                               "unless the network stays down.", link=link, repo=name)
            time.sleep(POLL)
            continue
        misses = 0
        if not no_lock and lock_dismissed():
            print(f"lock {marker} is dismissed, stopping")
            break
        if not os.path.exists(status):
            break
        if not no_lock:
            prwatch.outside(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f",
                             f"body={body}"], timeout=120)   # a stuck call never stops the loop
        print(f"{datetime.now(timezone.utc):%H:%M:%S} {'counted' if no_lock else 'pushed'}, running={running}, "
              f"next heartbeat {wait}s", flush=True)
        last_key, next_at, last_push, pushed_shown = (current, detail, waiting, milestone), now + wait, now, shown
    time.sleep(POLL)
print("status loop stopped")
