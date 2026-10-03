#!/usr/bin/env python3
"""Keeps the "reviewing" lock on a PR current while a review runs, with visible progress.

Usage (run in the background, keep the task id):
    review-status.py <repo> <pr> <marker-review-id> <status-file> [session-dir]
    review-status.py --final <repo> <pr> <marker-review-id> <status-file> [session-dir]

<marker-review-id>      the lock's review id; "-" for a pass without a lock (a Comments-only pass an older version
                        started): the loop only keeps the card's counts (steps.json) and posts nothing, --final
                        posts nothing.

<repo>                  owner/repo, host/owner/repo, or a short name from config.json.

<status-file>           line 1: "<step number> <what is happening>", e.g. "3 reading the code, 9 of 19
                        files". Line 2, optional: what the pass is waiting for, shown as "Waiting for:". Rewrite it
                        at every change; rm it to stop. The number picks the row of REVIEW_STEPS marked working;
                        rows before it are done, rows after it waiting.
<status-file>.interval  optional: seconds between heartbeats, overrides the computed value.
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
The loop looks every 5 s (PR_WATCH_STATUS_POLL: other seconds; local files only) and writes the running step's
count into <status-file>.steps.json ("shown") as soon as it changes: the dashboard's card follows it as it changes.
Stops by itself when the PR is CLOSED or MERGED. DRY_RUN=1 prints the body once and exits.

--final pushes the finished body once, every step done, one line with the rest folded, prints the time it
finished and exits. Run it after stopping the loop and right before the lock is dismissed:
the lock is taken off in the last step, so the loop itself can never show that step done. The step
counts come from <status-file>.steps.json, which the loop keeps. FINAL=1 does the same (older callers).
"""
import glob
import json
import os
import re
import subprocess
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
import prwatch  # noqa: E402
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

REVIEW_STEPS = prwatch.REVIEW_STEPS
PHASE_NAMES = {"Find": "Looking for problems", "Verify": "Checking each finding", "Critic": "Looking for gaps"}


def tool_calls(lines, seen=None, refused=None):
    """[(tool name, its input, the session's folder, its id)] of every tool call in these log lines, each once (a
    call's line can be written again: it is known by its id). The ids of the calls the session's why hook refused
    (background.py why) go into `refused`: they never ran."""
    seen = set() if seen is None else seen
    refused = set() if refused is None else refused
    calls, said = [], prwatch.WHY_ASKED                   # words json writes as they are: no dash in them
    for line in lines:
        if '"tool_use"' not in line and said not in line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        content = (row.get("message") or {}).get("content")
        for block in content if isinstance(content, list) else []:
            if isinstance(block, dict) and block.get("type") == "tool_result":
                text = json.dumps(block.get("content"))
                if said in text and (block.get("is_error") or "PreToolUse" in text):   # the hook's refusal
                    refused.add(block.get("tool_use_id"))
            if isinstance(block, dict) and block.get("type") == "tool_use":
                if block.get("id") is not None and block["id"] in seen:
                    continue
                seen.add(block.get("id"))
                calls.append((block.get("name") or "", block.get("input") or {}, row.get("cwd") or "", block.get("id")))
    return calls


def count_tool_calls(lines):
    return len(tool_calls(lines))


def agent_calls(agent_file):
    try:
        with open(agent_file) as lines:
            return count_tool_calls(lines)
    except OSError:
        return 0


class SessionLog:
    """The session's own tool calls (`listed`), reading only what was appended since the last look."""

    def __init__(self, path):
        self.path, self.offset, self.listed, self.seen, self.refused = path, 0, [], set(), set()

    def calls(self):
        if not self.path:
            return 0
        try:
            with open(self.path, errors="replace") as log:
                log.seek(self.offset)
                chunk = log.read()
        except OSError:
            return len(self.listed)
        complete = chunk[:chunk.rfind("\n") + 1]
        self.offset += len(complete.encode())
        self.listed += tool_calls(complete.splitlines(), self.seen, self.refused)
        return len(self.listed)


# ---------- what the review did: every action of the pass, in plain words, per step ----------
BOOK = "bookkeeping"
HOME = os.path.expanduser("~").rstrip("/")
USER = os.path.basename(HOME)
TICKET_FILE = re.compile(r"/([A-Z][A-Z0-9]+-\d+)\.xml$")
PASS_END = re.compile(r"watch-prs\.py['\"]?\s+(?:release|end-pass)\b|review-status\.py['\"]?\s+--final\b")
FINDING_CHECK = re.compile(r"\b(?:verify|verifies|disprove|finding|critic)", re.I)
VERDICT = re.compile(r"\b(?:bugs?|buggy|broken|breaks|leaks?|leaking|wrong|incorrect|missing|vulnerab\w*|unsafe|insecure"
                     r"|flaw\w*)\b", re.I)             # a suspicion said as a fact: only a verified comment says it
WHY = prwatch.WHY                                      # "<what it does> — to <why>", as the skill asks
TICKET_WHY = "to know what the PR must do"
BOOK_WHY = "to keep the lock and the status current"
LOCAL_PATH = re.compile(r"(?:~|/(?:Users|home|private|var|tmp|Applications|Volumes|opt|Library))/[^\s'\"`,;)]*")
MAX_ROWS = 15
BODY_LIMIT = 60000                                     # GitHub refuses a review body over 65536 characters
POLL = max(0.05, float(os.environ.get("PR_WATCH_STATUS_POLL") or 5))   # seconds between two looks at the local files
MILESTONE_PUSH = 15                                    # a detail, waiting or workflow change pushes at most this often
COUNT_PUSH = 20                                        # a count that moved, alone, pushes the lock at most this often
_TOPLEVEL = {}


def checkout_root(folder):
    """The top of the git checkout a session runs in (its folder itself when it is none); never the home folder or
    one above it, where every path of this Mac would look repo-relative."""
    folder = os.path.normpath(folder or "/")
    if folder not in _TOPLEVEL:
        found = prwatch.outside(["git", "-C", folder, "rev-parse", "--show-toplevel"], timeout=30)
        top = found.stdout.strip() if found.returncode == 0 and found.stdout.strip() else folder
        _TOPLEVEL[folder] = None if (HOME + "/").startswith(top.rstrip("/") + "/") else top
    return _TOPLEVEL[folder]


def repo_path(path, roots):
    """A path inside the checkout, repo-relative; None for any other (it would name this Mac's folders)."""
    path = os.path.normpath(str(path or ""))
    for root in roots:
        if path.startswith(root.rstrip("/") + "/"):
            return path[len(root.rstrip("/")) + 1:]
    return None


def plain(said, roots):
    """The session's own words for a command, with this Mac's paths and user name taken out."""
    if not said:
        return ""
    said = LOCAL_PATH.sub(lambda found: repo_path(found.group(0).replace("~", HOME, 1), roots) or "a local file", said)
    if len(USER) > 2:
        said = re.sub(re.escape(USER), "…", said, flags=re.I)
    said = " ".join(said.split())[:90]
    return said[:1].lower() + said[1:]


def described(said, roots):
    """(what it did, why) from the session's "<what it does> — to <why>": the why is what the review wanted to know,
    dropped when it reads as a verdict (an old description has none: an empty why)."""
    what, why = (WHY.split(said, 1) + [""])[:2]
    why = "" if VERDICT.search(why) else why
    return plain(what, roots), plain(why, roots)


def posted(command):
    """What a command that writes on GitHub posted, in fixed words (never the text it posted: a finding's text
    belongs on its line)."""
    if "event=APPROVE" in command:
        return "approve the PR"
    if "/replies" in command:
        return "reply to a comment"
    if re.search(r"\bresolve\b|resolveReviewThread", command):
        return "resolve a thread"
    if re.search(r"-X\s*DELETE", command):
        return "delete an old comment"
    if re.search(r"issues/\d+/comments", command):
        return "post the triage note"
    if re.search(r"pulls/\d+/reviews\b", command):
        return "post the review with its comments"
    if re.search(r"pulls/\d+/comments", command):
        return "post a comment on a line"
    return None


def action(name, given, roots):
    """(kind, what it did, why) for one tool call; the why is "" when nothing says it. Kinds: read, search, check,
    post, helper, ticket, and BOOK for pr-watch's own bookkeeping (setup lookups, claim, lock, status, review notes,
    end of pass)."""
    kind, what, *why = act(name, given, roots)
    return kind, what, BOOK_WHY if kind == BOOK else (why[0] if why else "")


def act(name, given, roots):
    """(kind, what it did) or (kind, what it did, why) for one tool call."""
    if name in ("Read", "NotebookRead"):
        path = str(given.get("file_path") or given.get("notebook_path") or "")
        key = TICKET_FILE.search(path)
        if key:
            return "ticket", f"read the ticket {key.group(1)}", TICKET_WHY
        inside = repo_path(path, roots)
        if inside:
            return "read", f"read `{inside}`"
        if "/tool-results/" in path:
            return "check", "read a long command output again"
        return BOOK, "review notes"
    if name in ("Grep", "Glob"):
        pattern, folder = str(given.get("pattern") or ""), given.get("path") or ""
        where = repo_path(folder, roots) if folder else ""
        if where is None and os.path.normpath(folder) not in roots or LOCAL_PATH.search(pattern) or HOME in pattern:
            return BOOK, "review notes"
        verb = "searched the code for" if name == "Grep" else "looked for files named"
        return "search", f'{verb} "{pattern[:60]}"' + (f" in {where}" if where else "")
    if name in ("Agent", "Task"):
        said = str(given.get("description") or "").strip()
        if not said or FINDING_CHECK.search(said):
            return "helper", "a helper agent: checks one finding" if said else "a helper agent"
        what, why = described(said, roots)
        return "helper", "a helper agent: " + what, why
    if name == "Workflow":
        return "helper", "a workflow of helper agents"
    if name == "Skill":
        if "jira" in str(given.get("skill")):
            return "ticket", "used the jira-ticket skill", TICKET_WHY
        return BOOK, "session"
    if name in ("WebFetch", "WebSearch"):
        return "check", "looked something up on the web"
    if name != "Bash":
        return BOOK, "status" if name in ("Write", "Edit", "MultiEdit", "TaskStop") else "session"
    command, said = str(given.get("command") or ""), str(given.get("description") or "").strip()
    for pattern, what in ((r"watch-prs\.py['\"]?\s+start-pass\b", "start of pass"),
                          (r"watch-prs\.py['\"]?\s+claim\b", "claim"),
                          (r"watch-prs\.py['\"]?\s+(?:release|mark|end-pass)\b", "end of pass"),
                          (r"watch-prs\.py['\"]?\s+(?:hide|tidy)\b|/dismissals|minimizeComment|REQUEST_CHANGES",
                           "lock"),
                          (r"review-status\.py|^\s*rm\s|\.workflows\b|\.agents\.json", "status"),
                          (r"config\.sh|gh\s+repo\s+view|gh\s+auth\b", "setup")):
        if re.search(pattern, command):
            return BOOK, what
    if re.search(r"watch-prs\.py['\"]?\s+threads\b", command):
        return "check", "read the review threads"
    if re.search(r"watch-prs\.py['\"]?\s+resolve\b", command) or prwatch.gh_writes(command):
        return "post", posted(command) or "post on the PR"
    if said and FINDING_CHECK.search(said):
        return "check", "checked a finding"               # the session's words may carry the finding: not shown
    if said:
        return "check", *described(said, roots)
    if re.search(r"gh pr diff|git diff", command):
        return "check", "read the diff"
    if "gh pr checks" in command:
        return "check", "read the CI checks"
    return "check", "ran a command"


def pass_start(calls, before):
    """Where this pass began in the session log, before its loop started at `before`: the pr-review skill loaded, or
    else its first settings lookup, or else its start-pass, claim or lock; never before the last pass that ended in the session.
    A session a person opened holds their own work too, and may review one PR after another."""
    command = lambda index: str(calls[index][1].get("command") or "") if calls[index][0] == "Bash" else ""
    anchor = next((index for index in range(before - 1, -1, -1)
                   if re.search(r"watch-prs\.py['\"]?\s+(?:claim|start-pass)\b|REQUEST_CHANGES", command(index))), None)
    if anchor is None:
        return before
    ended = max((index + 1 for index in range(anchor) if PASS_END.search(command(index))), default=0)
    skill = [index for index in range(ended, anchor)
             if calls[index][0] == "Skill" and "pr-review" in str(calls[index][1].get("skill"))]
    lookup = [index for index in range(ended, anchor) if re.search(r"config\.sh", command(index))]
    if skill:
        return skill[-1]
    return lookup[0] if lookup else anchor


def per_step(calls, starts, refused=()):
    """{step: [(kind, what it did, why)]}: each call in the step it happened in, but the `refused` ones (they never
    ran). Step 1 begins where the pass did (the loop starts after the lock, so it never saw step 1 begin); a call in a
    step the status never named counts in the step before it."""
    begins = dict(starts)
    begins[1] = pass_start(calls, min(begins.values(), default=len(calls)))
    order = sorted(begins)
    roots = {root for root in {checkout_root(folder) for _, _, folder, _ in calls if folder} if root}
    steps = {number: [] for number in begins}
    for index, (name, given, _, key) in enumerate(calls):
        if index < begins[1] or key in refused:
            continue
        step = max(number for number in order if index >= begins[number] or number == 1)
        steps[step].append(action(name, given, roots))
    if not steps[1]:
        del steps[1]                        # no claim or lock in the log before the loop: step 1 is not known
    return steps


def cell_text(text):
    """Text for a table cell that renders as written: a backslash or pipe cannot break the row, HTML or math cannot
    start, and "@Transactional" is no mention of a GitHub user."""
    return (str(text).replace("\\", "\\\\").replace("|", "\\|").replace("<", "&lt;").replace(">", "&gt;")
            .replace("$", "&#36;").replace("@", "@\u2060").replace("\n", " "))


def actions_table(done, limit):
    """One step's actions: "What it did | Why | ×", repeats of the same what and why merged, pr-watch's bookkeeping
    one row, at most `limit` rows then "and N more". The × column adds up to the step's count. No row of the review's
    own with a why (an older pass, a step of only bookkeeping): no Why column, so its heading never squeezes."""
    rows, book = {}, {}
    for kind, text, why in done:
        if kind == BOOK:
            book[text] = book.get(text, 0) + 1
        else:
            rows[(text, why)] = rows.get((text, why), 0) + 1
    whys = any(why for _, why in rows)
    row = lambda text, why, count: f"| {text} | {why} | {count} |" if whys else f"| {text} | {count} |"
    lines = ["| What it did | Why | × |", "|---|---|---|"] if whys else ["| What it did | × |", "|---|---|"]
    listed = list(rows.items())
    shown = listed if len(listed) <= limit else listed[:max(0, limit - 1)]
    lines += [row(cell_text(text), cell_text(why), count) for (text, why), count in shown]
    rest = listed[len(shown):]
    if rest:
        lines.append(row(f"and {len(rest)} more", "…", sum(count for _, count in rest)))
    if book:
        lines.append(row(f"pr-watch bookkeeping ({', '.join(book)})", BOOK_WHY, sum(book.values())))
    return "\n".join(lines)


def fold(summary, inner, is_open=False):
    """A fold GitHub keeps: each level indented with <dl><dd> (a quote block greys the text), a <br> gap first."""
    return (f"<details{' open' if is_open else ''}><summary>{summary}</summary>\n<dl><dd>\n<br>\n\n{inner}\n\n"
            f"</dd></dl>\n</details>")


def step_state(number, steps, current):
    """The words of a step's state: "done, 11 actions", "working, 6 actions so far"."""
    count = len(steps.get(number, []))
    if number == current:
        return f"working, {plural(count, 'action')} so far"
    return f"done, {plural(count, 'action')}"


def actions_fold(steps, current=None, limit=MAX_ROWS):
    """The folded "What the review did": one fold per step that had actions, the running step's open."""
    parts = []
    for number, (name, _) in enumerate(REVIEW_STEPS, start=1):
        if not steps.get(number):
            continue
        state = coloured(step_state(number, steps, current), "orange" if number == current else "green")
        parts.append(fold(f"<b>{number}. {name}</b> · {state}", actions_table(steps[number], limit),
                          is_open=number == current))
    total = sum(len(done) for done in steps.values())
    return fold(f"<b>What the review did</b> ({plural(total, 'action')})", "\n\n".join(parts)) if parts else ""


def within_limit(build):
    """build(limit) at the most rows per step that keeps the body within GitHub's size limit."""
    for limit in (MAX_ROWS, 6, 1):
        body = build(limit)
        if len(body) <= BODY_LIMIT:
            return body
    return body


def read_status():
    """Line 1: "<step number> <what is happening>". Line 2, optional: what the pass is waiting for."""
    return prwatch.read_review_status(status)


DONE, WORKING, WAITING = "\U0001F7E2", "\U0001F7E1", "\u26AA"          # green, yellow, white circles
BAR_DONE, BAR_WORKING, BAR_WAITING = "\U0001F7E9", "\U0001F7E8", "\u2B1C"  # green, yellow, white squares


def coloured(text, colour):
    """Real coloured text: GitHub strips style/color HTML but renders math, and \\color works in math."""
    return f"$\\color{{{colour}}}{{\\textsf{{{text}}}}}$"


def steps_table(current, steps):
    """The six steps while a pass runs; `steps`: per_step() of the session log so far ({} without one)."""
    lines = ["| | Step | What it does | State |", "|---|---|---|---|"]
    for number, (name, what) in enumerate(REVIEW_STEPS, start=1):
        if number < current:
            state = step_state(number, steps, current) if number in steps else "done"
            lines.append(f"| {DONE} | {number}. {name} | {what} | {coloured(state, 'green')} |")
        elif number == current:
            state = step_state(number, steps, current) if number in steps else "working"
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


def pass_record():
    """What start-pass kept of this pass ({session, repo, pr, marker, ...}), or {} for a loop a session started."""
    try:
        with open(status + ".pass.json") as source:
            record = json.load(source)
        return record if isinstance(record, dict) else {}
    except (OSError, ValueError):
        return {}


def where():
    """"api PR 215" for the records, and the PR's link."""
    name = pass_record().get("repo") or repo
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
    session = pass_record().get("session")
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


def save_starts(starts, shown=None):
    """`shown`: {step, actions} the running lock shows now; the dashboard's reviewing card reads it, so the page and
    the lock count the same."""
    try:                                    # whole or not at all: the dashboard reads it at each change
        with open(status + ".steps.json.tmp", "w") as out:
            json.dump(dict({"log": transcript, "starts": starts}, **({"shown": shown} if shown else {})), out)
        os.replace(status + ".steps.json.tmp", status + ".steps.json")
    except OSError:
        pass


def plural(count, word):
    return f"{count} {word}" if count == 1 else f"{count} {word}s"


def final_body(moment):
    """One line, the rest folded: the steps table, and under it the folded "What the review did"."""
    began = load_starts()
    saved = bool(began)                     # no saved step starts: which step an action was in is not known
    log = SessionLog(transcript)
    calls_now = log.calls()
    try:
        current, _, _ = read_status()       # the step the session is on now, even if the loop missed it
        if current is not None and current not in began:
            began[current] = calls_now
    except OSError:
        pass
    first_seen = min(began, default=len(REVIEW_STEPS) + 1)
    steps = per_step(log.listed, began, log.refused) if transcript and saved else {}
    rows = ["| | Step | What it does | State |", "|---|---|---|---|"]
    for number, (name, what) in enumerate(REVIEW_STEPS, start=1):
        if number in steps:
            state = step_state(number, steps, None)
        elif number < first_seen or number in began:
            state = "done"          # happened before the loop started, or no session log to count in
        else:
            state = "skipped"       # this pass never entered the step
        rows.append(f"| {DONE if state != 'skipped' else WAITING} | {number}. {name} | {what} | "
                    f"{coloured(state, 'green' if state != 'skipped' else 'gray')} |")
    skipped = sum("skipped" in row for row in rows)
    title = (f"all {len(REVIEW_STEPS)} steps done" if not skipped
             else f"{len(REVIEW_STEPS) - skipped} steps done, {skipped} skipped")
    total = sum(len(done) for done in steps.values())
    summary = f"<b>Steps and what the review did</b> ({plural(total, 'action')})" if total else "<b>Steps</b>"
    return within_limit(lambda limit: f"### {DONE} reviewed: {title} · Finished {clock(moment)}\n\n" + fold(
        summary, "\n".join(rows) + (f"\n\n{actions_fold(steps, None, limit)}" if total else "")))


if final:
    moment = datetime.now(timezone.utc)
    body = final_body(moment)
    if dry_run:
        print(body)
    elif no_lock:
        print(f"no lock to update (a pass an older version started); finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    elif pr_state() not in ENDED:                       # no answer: try the push all the same
        prwatch.outside(["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{pr}/reviews/{marker}", "-f", f"body={body}"],
                        timeout=120)
        print(f"final status pushed; finished {moment:%Y-%m-%dT%H:%M:%SZ}")
    sys.exit(0)

session_log = SessionLog(transcript)
calls_at_start = load_starts()                  # a restarted loop keeps the counts of the steps before it
last_key, next_at, last_push, pushed_shown, saved_shown, tables_at = None, 0.0, None, None, False, 0.0
limit = quiet_limit()
quiet, looked, last_moved, misses, retry_at = 0.0, prwatch.clock().timestamp(), activity(), 0, 0.0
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
        saved_shown = False
    steps = (per_step(session_log.listed, {step: at for step, at in calls_at_start.items() if step <= current},
                      session_log.refused)
             if transcript and current is not None and current in calls_at_start else {})
    shown = {"step": current, "actions": len(steps.get(current, []))} if steps else None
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
            body = headline(current, detail, waiting)
            if current is not None:
                body += "\n\n" + steps_table(current, steps)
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
        state = pr_state()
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
