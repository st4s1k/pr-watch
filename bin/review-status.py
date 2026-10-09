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
                        at every change; rm it to stop. The number picks the row of REVIEW_STEPS marked working;
                        rows before it are done, rows after it waiting.
<status-file>.interval  optional: seconds between heartbeats, overrides the computed value.
<status-file>.skipped.json  optional: the steps the pass skips from its start, with why (bin/reviewsteps.py).
<status-file>.agents.json  optional: {"<agent label>": ["short name", "what it does"]}, written by the
                        session when it launches a workflow. Labels "verify:<lens>:<n>" and "critic"
                        get a description without an entry. Never put a finding's text here: the
                        body of a REQUEST_CHANGES reads as an objection.
[session-dir]           ~/.claude/projects/<project>/<session-id>. Gives two things:
                        - <session-dir>.jsonl, the session's own log: each review step shows how many
                          tool calls ("actions") it took, so a solo review shows movement too, and a folded
                          "What the review did" lists them per step (repo-relative paths only; pr-watch's own
                          bookkeeping one row per step; never a finding or this Mac's paths);
                        - <session-dir>/subagents/workflows: for the workflow runs attached to this
                          review only, one more table per phase ("k of n done").
<status-file>.workflows optional: one workflow run id (wf_…) per line, attached to this review. Other
                        workflows of the session are never shown.
The loop stops by itself when the PR closes or merges, or its lock is dismissed, so it can never write over the
finished table. A read of the PR's state that gets no answer (a network blip) is tried again at the next heartbeat,
never an end; three in a row go to errors.log. A session gone quiet ends the loop too: when its log (its helpers' logs,
the status file) has not moved for auto_review.session_minutes (twice that in a background session, whose timer
stops it first; a Mac asleep counts as one minute), the loop takes the lock off as Stop does (dismissed, the claim
released and folded away by `watch-prs.py release`), removes the status file and reports it.

When to push:
  - within 5 s of a new step;
  - within 15 s of another milestone: the rest of the status line changes, or a workflow check finishes;
  - within 5 s of a new action in the running step, but at most once every 20 s for that alone;
  - otherwise on a heartbeat that refreshes the "Updated" time:
    60 s, + 10 s per check running, + 30 s while a Maven build runs here, at most 180 s.
    More checks or a build means a longer step, so fewer refreshes are needed to show it moving.
The loop looks every 5 s (PR_WATCH_STATUS_POLL: other seconds; local files only) and writes each step's count and
the rows of "What the review did" into <status-file>.steps.json ("shown") as soon as they change: the dashboard's
card follows them (bin/passcard.py).
Stops by itself when the PR is CLOSED or MERGED. DRY_RUN=1 prints the body once and exits.

--final pushes the finished body once, every step done, one line with the rest folded, prints the time it
finished and exits. Run it after stopping the loop and right before the lock is dismissed:
the lock is taken off in the last step, so the loop itself can never show that step done. The step
counts come from <status-file>.steps.json, which the loop keeps; the card's finished steps go there too
("finished", not with DRY_RUN=1). FINAL=1 does the same (older callers).
"""
import glob
import json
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
import passloop  # noqa: E402
import prwatch  # noqa: E402
import reviewsteps  # noqa: E402
from reviewsteps import REVIEW_STEPS, DONE, WORKING, coloured, plural  # noqa: E402
from reviewactions import (MAX_ROWS, SessionLog, actions_fold, card_did, count_tool_calls, counts,  # noqa: E402
                           finished_did, fold, per_step)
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

PHASE_NAMES = {"Find": "Looking for problems", "Verify": "Checking each finding", "Critic": "Looking for gaps"}


def agent_calls(agent_file):
    try:
        with open(agent_file) as lines:
            return count_tool_calls(lines)
    except OSError:
        return 0


BODY_LIMIT = 60000                                     # GitHub refuses a review body over 65536 characters
POLL = max(0.05, float(os.environ.get("PR_WATCH_STATUS_POLL") or 5))   # seconds between two looks at the local files
MILESTONE_PUSH = 15                                    # a detail, waiting or workflow change pushes at most this often
COUNT_PUSH = 20                                        # a count that moved, alone, pushes the lock at most this often


def within_limit(build):
    """build(limit) at the most rows per step that keeps the body within GitHub's size limit."""
    for limit in (MAX_ROWS, 6, 1):
        body = build(limit)
        if len(body) <= BODY_LIMIT:
            return body
    return body


def attached_runs():
    """Workflow runs attached to THIS review: one run id (wf_…) or run directory per line in
    <status-file>.workflows. Nothing attached, nothing shown — a build running in the same session must
    never leak onto someone's PR (seen on two PRs, 2026-09-25)."""
    try:
        with open(status + ".workflows") as runs:
            return {os.path.basename(line.strip().rstrip("/")) for line in runs if line.strip()}
    except OSError:
        return set()


def running_workflows():
    runs = attached_runs()
    if not wf_dir or not runs:
        return
    for journal in sorted(glob.glob(os.path.join(wf_dir, "*", "journal.jsonl"))):
        if os.path.basename(os.path.dirname(journal)) not in runs:
            continue
        agents = {}
        with open(journal) as lines:
            for line in lines:
                try:
                    event = json.loads(line)
                except ValueError:
                    continue
                key = event.get("key")
                if event.get("type") == "started" and key:
                    agents[key] = {"label": event.get("label", "?"), "phase": event.get("phase") or "Work",
                                   "file": os.path.join(os.path.dirname(journal), f"agent-{event.get('agentId')}.jsonl"),
                                   "done": False}
                elif key in agents:
                    agents[key]["done"] = True
        if agents and not all(agent["done"] for agent in agents.values()):
            yield list(agents.values())


def agent_names():
    try:
        with open(status + ".agents.json") as names:
            return json.load(names)
    except (OSError, ValueError):
        return {}


def describe(label, names):
    """Returns (short name, what it does) for an agent label."""
    if label in names:
        name, what = names[label]
        return name, what
    parts = label.split(":")
    if parts[0] == "verify" and len(parts) == 3:
        lens = names.get(f"find:{parts[1]}", [parts[1]])[0]
        return f"{lens} #{parts[2]}", f"Tries to disprove finding {parts[2]} of the {lens} check"
    if label == "critic":
        return "gaps", "Looks for what the other checks missed"
    return parts[-1], ""


def cell(text):
    return str(text).replace("|", "/").replace("\n", " ")


def workflow_tables():
    """Returns (markdown, checks running, milestone key) for the workflows still running.
    Phases still running come first and open; finished phases are folded into <details>."""
    running_parts, finished_parts, running, milestone = [], [], 0, []
    names = agent_names()
    for agents in running_workflows():
        phases = {}
        for agent in agents:
            phases.setdefault(agent["phase"], []).append(agent)
        for phase, members in phases.items():
            done = sum(agent["done"] for agent in members)
            running += len(members) - done
            milestone.append((phase, done, len(members)))
            title = f"{PHASE_NAMES.get(phase, phase)}: {done} of {len(members)} done"
            every_agent = table([(agent["label"], [agent]) for agent in members], names)
            if done == len(members):
                # Folded, so it can list every agent.
                finished_parts.append(f"<details><summary>{DONE} {title}</summary>\n\n{every_agent}\n\n</details>")
                continue
            rows = grouped(members)
            if len(rows) == len(members):
                running_parts.append(f"**{WORKING} {title}**\n\n{every_agent}")
                continue
            # Open while it runs, so it shows one row per finder, with every agent in a fold under it.
            running_parts.append(f"**{WORKING} {title}**\n\n{table(rows, names)}\n\n"
                                 f"<details><summary>All {len(members)} checks</summary>\n\n{every_agent}\n\n</details>")
    return "\n\n".join(running_parts + finished_parts), running, tuple(milestone)


def table(rows, names):
    return "\n".join(["| | Check | What it does | State |", "|---|---|---|---|"]
                     + [row(label, group, names) for label, group in rows])


def grouped(members):
    """One row per agent, except "verify:<lens>:<n>" agents, which share one row per lens."""
    rows = {}
    for agent in members:
        parts = agent["label"].split(":")
        label = f"verify:{parts[1]}" if parts[0] == "verify" and len(parts) == 3 else agent["label"]
        rows.setdefault(label, []).append(agent)
    return list(rows.items())


def row(label, group, names):
    total = sum(agent_calls(agent["file"]) for agent in group)
    done = sum(agent["done"] for agent in group)
    marker = DONE if done == len(group) else WORKING
    if label.startswith("verify:") and label.count(":") == 1:
        lens = names.get(f"find:{label.split(':')[1]}", [label.split(":")[1]])[0]
        found = len(group)
        what = f"Tries to disprove the {found} finding{'s' if found > 1 else ''} of the {lens} check"
        state = (f"done, {plural(total, 'action')}" if done == found
                 else f"{done} of {found} done, {plural(total, 'action')}")
        return f"| {marker} | {cell(lens)} | {cell(what)} | {coloured(state, 'green' if done == found else 'orange')} |"
    name, what = describe(label, names)
    state = f"{'done' if done else 'working'}, {plural(total, 'action')}"
    return f"| {marker} | {cell(name)} | {cell(what)} | {coloured(state, 'green' if done else 'orange')} |"


def heartbeat(running):
    try:
        with open(status + ".interval") as override:
            return int(override.read().strip())
    except (OSError, ValueError):
        pass
    build = prwatch.outside(["pgrep", "-f", "plexus.classworlds|surefirebooter"], timeout=20).returncode == 0
    return min(180, 60 + 10 * running + (30 if build else 0))


def lock_dismissed():
    """True once the marker review is dismissed: the pass is over, never write over its final table."""
    state = prwatch.outside(["gh", "api", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "--jq", ".state"],
                            timeout=60).stdout.strip()
    return state == "DISMISSED"


ENDED = ("CLOSED", "MERGED")
SOURCE = "review passes"
MISSES = 3                                              # unanswered reads in a row before one goes to errors.log
LONGEST_LOOK = 60                                       # a look later than this counts as this: the Mac slept, not the session


def pr_state():
    """"OPEN", "CLOSED" or "MERGED"; "" when gh gave no answer (the network, a timeout): that is not an end. Seen: one
    Wi-Fi blip ended the loop, the lock stayed at its last "Updated", and the finished table said "skipped"."""
    return prwatch.outside(["gh", "pr", "view", pr, "-R", repo, "--json", "state", "-q", ".state"],
                           timeout=60).stdout.strip()


def where():
    """"api PR 215" for the records, and the PR's link."""
    name = passloop.pass_record(status).get("repo") or repo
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
    session = passloop.pass_record(status).get("session")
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


def clock(moment=None):
    """"08:57 UTC (11:57 GMT+3)": UTC, the time every reader of the PR shares (the dashboard reads the "Updated HH:MM
    UTC" part back), then the same moment on this Mac's clock. UTC alone when the Mac runs on UTC."""
    moment = moment or datetime.now(timezone.utc)
    local = moment.astimezone()
    minutes = int(local.utcoffset().total_seconds() // 60)
    if not minutes:
        return f"{moment:%H:%M} UTC"
    hours, rest = divmod(abs(minutes), 60)
    return f"{moment:%H:%M} UTC ({local:%H:%M} GMT{'+' if minutes > 0 else '-'}{hours}{f':{rest:02d}' if rest else ''})"


def load_starts():
    """{step: tool calls when it began} from <status-file>.steps.json, only when it belongs to this session's log: a
    new pass on the same PR reuses the pass folder, and its counts start again from 0. Seen: "working, -41 steps"
    when a new pass read the step starts the previous pass had saved."""
    try:
        with open(status + ".steps.json") as starts:
            saved = json.load(starts)
    except (OSError, ValueError):
        return {}
    if not isinstance(saved, dict) or "starts" not in saved or (transcript and saved.get("log") != transcript):
        return {}
    return {int(step): calls for step, calls in saved["starts"].items()}


def save_starts(starts, shown=None, finished=None):
    """`shown`: {step, actions, counts, did} the running lock shows now; the dashboard's reviewing card reads it, so the
    page and the lock count the same. `finished`: the card's steps once the pass ended (reviewsteps.finished_card(),
    with "did": every row, finished_did()), kept until the next pass on the PR (start-pass, self-start)."""
    try:                                    # whole or not at all: the dashboard reads it at each change
        with open(status + ".steps.json.tmp", "w") as out:
            json.dump(dict({"log": transcript, "starts": starts}, **({"shown": shown} if shown else {}),
                           **({"finished": finished} if finished else {})), out)
        os.replace(status + ".steps.json.tmp", status + ".steps.json")
    except OSError:
        pass


def final_steps():
    """(actions per step, where each step began) of the pass that ends: the loop's saved starts, the session's log."""
    began = load_starts()
    saved = bool(began)                     # no saved step starts: which step an action was in is not known
    log = SessionLog(transcript)
    calls_now = log.calls()
    try:
        current, _, _ = reviewsteps.read(status)   # the step the session is on now, even if the loop missed it
        if current is not None and current not in began:
            began[current] = calls_now
    except OSError:
        pass
    return (per_step(log.listed, began, log.refused) if transcript and saved else {}), began


def final_body(moment, steps, began):
    """One line, the rest folded: the steps table, and under it the folded "What the review did"."""
    table, skipped = reviewsteps.final_table(steps, began, reviewsteps.skipped(status))
    total = sum(len(done) for done in steps.values())
    summary = f"<b>Steps and what the review did</b> ({plural(total, 'action')})" if total else "<b>Steps</b>"
    head = f"### {DONE} reviewed: {reviewsteps.done_words(skipped)} · Finished {clock(moment)}\n\n"
    return within_limit(lambda limit: head + fold(summary, table + (f"\n\n{actions_fold(steps, None, limit)}"
                                                                    if total else "")))


if final:
    moment = datetime.now(timezone.utc)
    steps, began = final_steps()
    body = final_body(moment, steps, began)
    if not dry_run:                                     # the card's finished steps, also with no lock to update
        save_starts(began, finished=dict(reviewsteps.finished_card(counts(steps), began, reviewsteps.skipped(status)),
                                         did=finished_did(steps)))
    if dry_run:
        print(body)
    elif no_lock:
        print(f"no lock to update (a private review, or one with its lock off); finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    elif pr_state() not in ENDED:                       # no answer: try the push all the same
        prwatch.outside(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f", f"body={body}"],
                        timeout=120)
        print(f"final status pushed; finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    sys.exit(0)

session_log, skips = SessionLog(transcript), reviewsteps.skipped(status)
calls_at_start = load_starts()                  # a restarted loop keeps the counts of the steps before it
last_key, next_at, last_push, pushed_shown, saved_shown, tables_at = None, 0.0, None, None, False, 0.0
limit = quiet_limit()
quiet, looked, last_moved, misses, retry_at = 0.0, prwatch.clock().timestamp(), activity(), 0, 0.0
while os.path.exists(status):
    try:
        current, detail, waiting = reviewsteps.read(status)
    except OSError:
        break
    calls_now = session_log.calls()
    if current is not None and current not in calls_at_start:
        for number in range(current, len(REVIEW_STEPS) + 1):
            calls_at_start.pop(number + 1, None)
        calls_at_start[current] = calls_now
        saved_shown = False
    steps = (per_step(session_log.listed, {step: at for step, at in calls_at_start.items() if step <= current},
                      session_log.refused)
             if transcript and current is not None and current in calls_at_start else {})
    shown = {"step": current, "actions": len(steps.get(current, [])), "counts": counts(steps),
             "did": card_did(steps)} if steps else None
    if current is not None and (saved_shown is False or shown != saved_shown):   # the card follows every action
        save_starts(calls_at_start, shown)
        saved_shown = shown
    if time.monotonic() >= tables_at:                   # every agent log read whole: not at every look
        workflows, running, milestone = workflow_tables()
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

        def running_body(limit):
            body = reviewsteps.headline(current, detail, waiting, skips)
            if current is not None:
                body += "\n\n" + reviewsteps.steps_table(current, steps, skips)
                done = actions_fold(steps, current, limit)
                body += f"\n\n{done}" if done else ""
            if workflows:
                name = REVIEW_STEPS[current - 1][0] if current is not None else "Current step"
                body += f"\n\n#### {name}, in detail\n\n" + workflows
            return body + f"\n\nUpdated {clock()}."
        body = within_limit(running_body)
        if current is not None:
            save_starts(calls_at_start, shown)          # the card's "changed at" moves with every push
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
