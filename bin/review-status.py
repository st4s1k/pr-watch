#!/usr/bin/env python3
"""Keeps the "reviewing" lock on a PR current while a review runs, with visible progress.

Usage (run in the background, keep the task id):
    review-status.py <repo> <pr> <marker-review-id> <status-file> [session-dir]
    review-status.py --final <repo> <pr> <marker-review-id> <status-file> [session-dir]

<repo>                  owner/repo, host/owner/repo, or a short name from config.json.

<status-file>           line 1: "<step number> <what is happening>", e.g. "3 reading the code, 9 of 19
                        files". Line 2, optional: what the pass is waiting for, shown as "Waiting for:". Rewrite it at every change; rm it to stop. The number picks the row of
                        REVIEW_STEPS marked working; rows before it are done, rows after it waiting.
<status-file>.interval  optional: seconds between heartbeats, overrides the computed value.
<status-file>.agents.json  optional: {"<agent label>": ["short name", "what it does"]}, written by the
                        session when it launches a workflow. Labels "verify:<lens>:<n>" and "critic"
                        get a description without an entry. Never put a finding's text here: the
                        body of a REQUEST_CHANGES reads as an objection.
[session-dir]           ~/.claude/projects/<project>/<session-id>. Gives two things:
                        - <session-dir>.jsonl, the session's own log: each review step shows how many
                          tool calls ("steps") it took, so a solo review shows movement too;
                        - <session-dir>/subagents/workflows: for the workflow runs attached to this
                          review only, one more table per phase ("k of n done").
<status-file>.workflows optional: one workflow run id (wf_…) per line, attached to this review. Other
                        workflows of the session are never shown.
The loop stops by itself when the PR closes or its lock is dismissed, so it can never write over the
finished table.

When to push:
  - within 15 s of a milestone: the status line changes, or a workflow check finishes;
  - otherwise on a heartbeat that refreshes the step counts:
    60 s, + 10 s per check running, + 30 s while a Maven build runs here, at most 180 s.
    More checks or a build means a longer step, so fewer refreshes are needed to show it moving.
Stops by itself when the PR is no longer OPEN. DRY_RUN=1 prints the body once and exits.

--final pushes the finished body once, every step done, prints the time it finished (UTC, for the
dismissal's message) and exits. Run it after stopping the loop and right before the lock is dismissed:
the lock is taken off in the last step, so the loop itself can never show that step done. The step
counts come from <status-file>.steps.json, which the loop keeps. FINAL=1 does the same (older callers).
"""
import glob
import json
import os
import subprocess
import sys
import time
from datetime import datetime, timezone

args = [arg for arg in sys.argv[1:] if arg != "--final"]
final = "--final" in sys.argv[1:] or os.environ.get("FINAL") == "1"
repo, pr, marker, status = args[0:4]
# <owner/repo> may also be a short name from config.json, or host/owner/repo; the host goes to gh via GH_HOST.
if repo.count("/") == 2:
    os.environ["GH_HOST"], repo = repo.split("/", 1)
else:
    try:
        sys.dont_write_bytecode = True                 # no __pycache__ next to the code
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import prwatch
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

REVIEW_STEPS = [
    ("Lock", "Holds the merge while the review runs"),
    ("Ticket", "Reads the story and its acceptance criteria"),
    ("Code", "Reads every changed file at the PR head"),
    ("Find", "Looks for problems and tries to disprove each one"),
    ("Comments", "Posts one comment per problem, on its line, with a fix"),
    ("Verdict", "Posts the verdict and takes the lock off"),
]
PHASE_NAMES = {"Find": "Looking for problems", "Verify": "Checking each finding", "Critic": "Looking for gaps"}


def count_tool_calls(lines):
    count = 0
    for line in lines:
        if '"tool_use"' not in line:
            continue
        try:
            content = (json.loads(line).get("message") or {}).get("content")
        except ValueError:
            continue
        if isinstance(content, list):
            count += sum(1 for block in content if isinstance(block, dict) and block.get("type") == "tool_use")
    return count


def steps(agent_file):
    try:
        with open(agent_file) as lines:
            return count_tool_calls(lines)
    except OSError:
        return 0


class SessionLog:
    """Counts the session's own tool calls, reading only what was appended since the last look."""

    def __init__(self, path):
        self.path, self.offset, self.total = path, 0, 0

    def calls(self):
        if not self.path:
            return 0
        try:
            with open(self.path) as log:
                log.seek(self.offset)
                chunk = log.read()
        except OSError:
            return self.total
        complete = chunk[:chunk.rfind("\n") + 1]
        self.offset += len(complete.encode())
        self.total += count_tool_calls(complete.splitlines())
        return self.total


def read_status():
    """Line 1: "<step number> <what is happening>". Line 2, optional: what the pass is waiting for."""
    with open(status) as status_file:
        line = status_file.readline().strip().rstrip(".")
        waiting = status_file.readline().strip()
    number, _, detail = line.partition(" ")
    if number.isdigit() and 1 <= int(number) <= len(REVIEW_STEPS):
        return int(number), detail, waiting
    return None, line, waiting


DONE, WORKING, WAITING = "\U0001F7E2", "\U0001F7E1", "\u26AA"          # green, yellow, white circles
BAR_DONE, BAR_WORKING, BAR_WAITING = "\U0001F7E9", "\U0001F7E8", "\u2B1C"  # green, yellow, white squares


def coloured(text, colour):
    """Real coloured text: GitHub strips style/color HTML but renders math, and \\color works in math."""
    return f"$\\color{{{colour}}}{{\\textsf{{{text}}}}}$"


def steps_table(current, calls_at_start, calls_now):
    lines = ["| | Step | What it does | State |", "|---|---|---|---|"]
    for number, (name, what) in enumerate(REVIEW_STEPS, start=1):
        if number < current:
            began, ended = calls_at_start.get(number), calls_at_start.get(number + 1)
            state = (f"done, {plural(max(0, ended - began), 'step')}" if began is not None and ended is not None
                     else "done")
            lines.append(f"| {DONE} | {number}. {name} | {what} | {coloured(state, 'green')} |")
        elif number == current:
            began = calls_at_start.get(number)
            state = f"working, {plural(max(0, calls_now - began), 'step')}" if began is not None else "working"
            lines.append(f"| {WORKING} | **{number}. {name}** | **{what}** | {coloured(state, 'orange')} |")
        else:
            lines.append(f"| {WAITING} | {number}. {name} | {what} | {coloured('waiting', 'gray')} |")
    return "\n".join(lines)


def headline(current, detail, waiting=""):
    wait_line = f"\n\n\u23F3 **Waiting for:** {waiting}" if waiting else ""
    if current is None:
        return f"### {WORKING} reviewing: {detail}{wait_line}"
    name = REVIEW_STEPS[current - 1][0]
    bar = BAR_DONE * (current - 1) + BAR_WORKING + BAR_WAITING * (len(REVIEW_STEPS) - current)
    return f"### {WORKING} reviewing: step {current} of {len(REVIEW_STEPS)}, {name}\n\n{bar} {detail}{wait_line}"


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
    total_steps = sum(steps(agent["file"]) for agent in group)
    done = sum(agent["done"] for agent in group)
    marker = DONE if done == len(group) else WORKING
    if label.startswith("verify:") and label.count(":") == 1:
        lens = names.get(f"find:{label.split(':')[1]}", [label.split(":")[1]])[0]
        found = len(group)
        what = f"Tries to disprove the {found} finding{'s' if found > 1 else ''} of the {lens} check"
        state = f"done, {total_steps} steps" if done == found else f"{done} of {found} done, {total_steps} steps"
        return f"| {marker} | {cell(lens)} | {cell(what)} | {coloured(state, 'green' if done == found else 'orange')} |"
    name, what = describe(label, names)
    state = f"{'done' if done else 'working'}, {total_steps} steps"
    return f"| {marker} | {cell(name)} | {cell(what)} | {coloured(state, 'green' if done else 'orange')} |"


def heartbeat(running):
    try:
        with open(status + ".interval") as override:
            return int(override.read().strip())
    except (OSError, ValueError):
        pass
    build = subprocess.run(["pgrep", "-f", "plexus.classworlds|surefirebooter"], capture_output=True).returncode == 0
    return min(180, 60 + 10 * running + (30 if build else 0))


def lock_dismissed():
    """True once the marker review is dismissed: the pass is over, never write over its final table."""
    state = subprocess.run(["gh", "api", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "--jq", ".state"],
                           capture_output=True, text=True).stdout.strip()
    return state == "DISMISSED"


def pr_open():
    state = subprocess.run(["gh", "pr", "view", pr, "-R", repo, "--json", "state", "-q", ".state"],
                           capture_output=True, text=True).stdout.strip()
    return state == "OPEN"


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


def save_starts(starts):
    try:
        with open(status + ".steps.json", "w") as out:
            json.dump({"log": transcript, "starts": starts}, out)
    except OSError:
        pass


def plural(count, word):
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def final_body(moment):
    began = load_starts()
    calls_now = SessionLog(transcript).calls()
    try:
        current, _, _ = read_status()       # the step the session is on now, even if the loop missed it
        if current is not None and current not in began:
            began[current] = calls_now
    except OSError:
        pass
    rows = ["| | Step | What it does | State |", "|---|---|---|---|"]
    first_seen = min(began, default=len(REVIEW_STEPS) + 1)
    for number, (name, what) in enumerate(REVIEW_STEPS, start=1):
        start = began.get(number)
        later = [step for step in began if step > number]
        end = began[min(later)] if later else calls_now
        if start is not None:
            state = f"done, {plural(max(0, end - start), 'step')}"
        elif number < first_seen:
            state = "done"          # happened before the loop started
        else:
            state = "skipped"       # this pass never entered the step
        rows.append(f"| {DONE if state != 'skipped' else WAITING} | {number}. {name} | {what} | "
                    f"{coloured(state, 'green' if state != 'skipped' else 'gray')} |")
    skipped = sum("skipped" in row for row in rows)
    title = (f"all {len(REVIEW_STEPS)} steps done" if not skipped
             else f"{len(REVIEW_STEPS) - skipped} steps done, {skipped} skipped")
    bar = "".join(BAR_WAITING if "skipped" in row else BAR_DONE for row in rows[2:])
    return (f"### {DONE} reviewed: {title}\n\n{bar}\n\n"
            + "\n".join(rows) + f"\n\nFinished {clock(moment)}.")


if final:
    moment = datetime.now(timezone.utc)
    body = final_body(moment)
    if dry_run:
        print(body)
    elif pr_open():
        subprocess.run(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f", f"body={body}"],
                       capture_output=True)
        print(f"final status pushed; finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    sys.exit(0)

session_log = SessionLog(transcript)
calls_at_start = load_starts()                  # a restarted loop keeps the counts of the steps before it
last_key, next_at = None, 0.0
while os.path.exists(status):
    try:
        current, detail, waiting = read_status()
    except OSError:
        break
    calls_now = session_log.calls()
    if current is not None and current not in calls_at_start:
        for number in range(current, len(REVIEW_STEPS) + 1):
            calls_at_start.pop(number + 1, None)
        calls_at_start[current] = calls_now
        save_starts(calls_at_start)
    workflows, running, milestone = workflow_tables()
    now = time.time()
    if (current, detail, waiting, milestone) != last_key or now >= next_at:
        body = headline(current, detail, waiting)
        if current is not None:
            body += "\n\n" + steps_table(current, calls_at_start, calls_now)
        if workflows:
            name = REVIEW_STEPS[current - 1][0] if current is not None else "Current step"
            body += f"\n\n#### {name}, in detail\n\n" + workflows
        body += f"\n\nUpdated {clock()}."
        wait = heartbeat(running)
        if dry_run:
            print(body)
            print(f"(next heartbeat {wait}s, running={running})")
            break
        if not pr_open():
            print(f"PR {pr} is not open, stopping")
            break
        if lock_dismissed():
            print(f"lock {marker} is dismissed, stopping")
            break
        if not os.path.exists(status):
            break
        subprocess.run(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f", f"body={body}"],
                       capture_output=True)
        print(f"{datetime.now(timezone.utc):%H:%M:%S} pushed, running={running}, next heartbeat {wait}s", flush=True)
        last_key, next_at = (current, detail, waiting, milestone), now + wait
    time.sleep(15)
print("status loop stopped")
