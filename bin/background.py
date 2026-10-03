#!/usr/bin/env python3
"""Background review sessions: while automatic review is on, the watcher starts Claude Code by itself for each PR
that needs a review pass, inside tmux (it survives a dashboard restart, and `tmux -L pr-watch attach`
works: pr-watch's own tmux server, never yours).

Usage:
    background.py active                 "on" (exit 0), or "off: <why>" (exit 1): automatic review off, background
                                         sessions off (auto_review.background), tmux, Claude Code or the pr-review
                                         skill not installed
    background.py list                   the sessions and the PRs waiting for one
    background.py stop <repo> <pr>       Stop: ends a running pass now: closes its tmux session, releases its claim and
                                         dismisses its "reviewing" lock (only ours, and only while gh posts as "me").
                                         On a finished pass it is Close: the window closes now, not 30 min later
                                         (a recheck you asked for there that holds a claim is ended as by Stop).
    background.py close <repo> <pr>      the same
    background.py review-now <repo> <pr> Review now: puts that PR in the queue for a pass, ahead of the PRs that only
                                         came in (several asks in press order), decided as its event would be
                                         (nothing new since its last pass, size, daily limit: each says at once
                                         why it does not start; the working hours and its repo's Auto review
                                         switch do not count: you asked), and starts it now when
                                         its queue has a free slot, no start runs and the watcher is not
                                         shut down (in Manual a queued PR waits for Check now). On a PR queued already it sends it to the
                                         front ("moved to the front"): its card's Go first. The dashboard's card
                                         has the same button.
    background.py review-mine <repo> <pr> the same for a private review of your own PR (My PRs, bin/selfreview.py:
                                         nothing goes to GitHub): a head not reviewed in private yet, the size and
                                         daily limits (one queued already: sent to the front of yours, as Go
                                         first); the dashboard's My PRs page has the same button. With
                                         automatic review on, every PR of yours gets one by itself (a draft too),
                                         and again after each push (the watcher's check, decided as an event:
                                         pushed_mine), once your pushes stop (the wait below, no threads read)
    background.py order <repo> <pr> [<repo> <pr> ...]
                                         your own order of the queue (the dashboard's drag, Move up / down): the
                                         PRs named go in that order, each group apart (the passes on other people's
                                         PRs, your private reviews); a PR that comes in later goes after them (Review
                                         now and Go first still go to the very front); `order reset`: back to the
                                         automatic order
    background.py end-all [--by <who>]   every session, as Stop or Close, and the timer (uninstall.sh, the app's
                                         Quit: nothing closes them later)
    background.py timer                  the time keeper (below); the watcher starts it
    background.py why                    the sessions' PreToolUse hook: reads the call on stdin and refuses (exit 2)
                                         a Bash call whose description has no " — to <why>"

The watcher (pr-watchd.py) queues each new event decided "review: auto", and, while background sessions are on, each
one outside the working hours (automatic review is only paused then: those get their pass when the hours start).
A newer event of a queued PR that is neither (over max_lines, the daily limit, its repo off) takes it off the queue.
A queued PR starts at once, unless its author is working through the reviewer's comments: an event that is not a
new PR, while some of the reviewer's review threads on it are open and unanswered (no reply since the reviewer's
comment, not resolved), waits for the author. The wait ends at the first of: all of them answered or resolved (read
once per check), auto_review.quiet_minutes (default 5; 0: never wait) with no new event (each new one starts that
again), or 3 x quiet_minutes after the wait started, so a burst of events gets one pass over all of it. Review now,
and the one more try after a time limit, do not wait. When the wait's time ends between two checks, the watcher's
next tick (10 s) starts the pass (prwatch.quiet_due); in Manual, the next Check now. actions.log says when a wait
starts ("waits for the author: 2 of 3 comments unanswered") and ends ("all answered", "quiet 5 min", "waited 15 min").
A private review of your own PR from a push waits the same way until your pushes stop, threads or not (one running
goes on; the next waits); Review now does not wait.
At the end of each cycle, tick():
  - a pass is over when its session runs `watch-prs.py end-pass` or `release` with its session id (the prompt asks
    for that on every stop). Its window stays open stay_open_minutes (default 30) for questions, then its tmux session closes;
    a pass you asked for in that window (a recheck) that still holds a claim then is ended as a Stop ends one;
  - a pass still running after session_minutes (default 30) is stopped ("stopped: over its 30 min limit"), and a
    session that ended before its pass did (Claude exited, or someone closed it) is "failed": either way its claim
    is released and its lock dismissed and folded away, so the PR is not left blocked (the lock stays when another
    session has claimed the PR since: that session's lock is the one on it). A pass stopped at its limit is put back
    in the queue once, behind the PRs that wait; stopped there a second time, it only notifies: Review now on its card,
    or its next event, starts another. A Stop you pressed, and a session that failed, are not tried again;
  - a pass with no claim 3 min after its start may be waiting for an answer (a question Claude Code asks before it
    works in a new folder): its card and a notification say so, once;
  - at the end of a pass (its release, a stop, a failure) and when its window closes, the session's own log
    (<claude config>/projects/<folder>/<session id>.jsonl) is read for steps Claude Code refused ("Permission to use
    Bash has been denied"): each one goes to errors.log once, as a warning with the command, so a gap in the list
    below is seen;
  - before a queued PR starts, its line is checked again (`watch-prs.py check <repo> <pr>`): a PR marked meanwhile
    at the same head with nothing new since (a pass that ended just after a check read the marks) does not start
    ("already reviewed at 7a39580", once in actions.log) and leaves the queue;
  - a push to the head a pass of that PR that runs now reads (its claim's head; a private review's, from its
    self-start) is never shown in the queue: "pushed 3404c3e: the running review already reads it". It stays in
    queue.json, so it runs after that pass only if that pass ends by itself with nothing recorded (self-end --none,
    end-pass --no-mark); a pass that records drops it at its start; one stopped (Stop, its time limit twice) or that
    died takes it off with it (not tried again). A newer head is queued and shown, again after that pass;
  - queued PRs that no longer need a pass (marked, merged, closed) are dropped, and so is the whole queue while
    background sessions are off (automatic review off, auto_review.background false, tmux, claude or the skill
    missing);
  - two queues, PR reviews (other people's PRs) and My PRs (private reviews of yours), each run up to
    auto_review.at_once[prs|mine] passes side by side (1 to 4, default 1; a lower number stops none that runs): while
    a queue has a free slot, its smallest queued PR starts, unless one waited auto_review.max_wait (15 min) or longer
    (counted while it could start): those go first, oldest first; one queue never waits for the other. A repo with
    its own folder (repos[].folder) takes one pass at a time there (its other PRs wait for it; another repo's start),
    in its working hours, with automatic review and its repo on
    (a PR that waited for the hours is decided again then: size and daily limit, and counted). Those switches are
    read again from config.json at that moment, and once more just before the session starts (after the clone,
    the fetch and the check): one turned off meanwhile starts no pass, and the PR leaves the queue with one line
    ("not started: Auto review is off for web since 17:43"). A PR asked for with Review now starts with its repo's
    Auto review off (you asked for it); automatic review off stops it too. The session:
        tmux new-session -d -s pr-watch-<repo>-<pr> -c <folder> -e ... claude "<prompt>" --session-id <uuid>
            --name "review <repo> #<pr>" --permission-mode dontAsk [--model <auto_review.model>]
            [--effort <auto_review.effort>] --allowedTools <the fixed list: gh, git,
            reading files, the skill, pr-watch's scripts, the skills' helpers, writing only in tickets_dir and the
            session's own folder, rm only there>
    (dontAsk: what is not on the list is refused, nothing waits for a person; so is a compound command, and the
    prompt says to run one plain command per call) --settings <one PreToolUse hook, `background.py why`: a Bash
    call whose description has no " — to <why>" is refused with what to add; pr-watch's own scripts and the skills'
    helpers need none. Passed for this session only, never written into ~/.claude/settings.json>, in repos[].folder, else in
    <state_dir>/checkouts/<repo>, a clone pr-watch keeps (gh repo clone the first time; marked trusted for Claude
    Code in ~/.claude.json, so the first review there does not stop at "Is this a project you trust?"), never a
    folder of yours it was not given. A pass in pr-watch's own clone runs in a worktree of it of its own
    (checkouts/.passes/<repo>-<PR>, own_copy()), so passes side by side never share a folder; removed when its
    session closes. Before each start `git fetch origin` there, so the pass compares with today's main; the first
    clone and the fetch run outside the lock, so a release or a Stop does not wait for them. A Claude Code that is
    not logged in (`claude auth status`) is "not started", not left at its login screen.
    A PR that could not start stays queued and is tried again at the next cycle; each reason is said once
    (failing.json). A folder, clone or fetch that fails holds back only that repo's PRs: another repo's PR starts;
    a start that fails for every PR (not logged in, tmux) waits for the next cycle. One start at a time (start.lock):
    a cycle's, or Review now's, which does not wait for the next cycle.
Between two cycles (Manual: a cycle only on Check now; after hours) the time keeper, `background.py timer` in tmux
session pr-watch-timer, does the same every minute (PR_WATCH_BEAT: other seconds) to the sessions: the time limit,
the close after the time open for questions, a session that ended. It ends when no session is left. A turn that
fails (a tmux call that hangs) is reported and the next one runs; the dashboard's health check starts a keeper that is
missing while sessions are left (revive_timer).
State in <state_dir>/background/: queue.json, sessions.json (one record per tmux session), failing.json (why the
last start failed: "" for every PR, else per repo), and a folder per session for the files of its pass (the
status file of review-status.py). Actions go to actions.log:
"web PR 77: background review started (tmux pr-watch-web-77)", "... finished; ...", "... stopped: ...", "... failed: ...",
"... asked for from the dashboard" (Review now).
What fails also goes to errors.log (prwatch.report, source "background reviews": the dashboard's Errors panel), with a
fix hint: tmux, Claude Code or the skill missing while background sessions are wanted, a start that fails (not logged
in, tmux, a folder, clone or fetch), a pass stopped at its time limit, a session that died, a lock left on a PR, a
step Claude Code refused. Each
is marked recovered when that works again: the missing tool is there (or background sessions are off), a PR of that
repo (any repo, for a start that failed for every PR) starts, a pass of that repo finishes.
The paths in the session's command and prompt are quoted for a shell: the desktop app's have spaces
("/Applications/PR Watch.app/Contents/Resources/pr-watch", "~/Library/Application Support/PR Watch/state").
PR_WATCH_TMUX and PR_WATCH_CLAUDE replace tmux and claude (the tests point one at nothing: a Mac without it);
PR_WATCH_NOW fixes the clock.
"""
import contextlib
import fcntl
import glob
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import time
import traceback
import uuid
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import conflicts  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import refs  # noqa: E402
import selfreview  # noqa: E402

SOURCE = "background reviews"                          # in the Errors panel
PREFIX = "pr-watch-"
TIMER = PREFIX + "timer"                               # a review session's name always ends in -<pr>
NO_BYTECODE = "PYTHONDONTWRITEBYTECODE=1"              # the scripts a session runs write no __pycache__ into the app
SERVER = "pr-watch"                                    # tmux -L: pr-watch's own tmux server, never the one you use
OLD_SERVER = "default"                                 # where a version before SERVER started its sessions
ASK_MINUTES = 3                                        # no claim this long after the start: it may wait for an answer
TOOL_DIRS = ("/opt/homebrew/bin", "/usr/local/bin", os.path.join(os.path.expanduser("~"), ".local", "bin"))
WATCH = os.path.join(HERE, "watch-prs.py")
PROMPT = """Review PR {pr} of {full} ({url}) with the pr-review skill: one pass, then stop. pr-watch started this \
session in the background (tmux session {name}); its session id is {session}.
It runs in don't-ask mode: a Bash call that is not one plain command is refused. So each call is one command with \
its values written in: no ;, &&, $(...) or VAR=value (the skill's "In a background session" has each step).
{why}
pr-watch's scripts, written exactly so in each call: {watch}, {review_status} and {refs}.
Start the pass in one call: {watch} start-pass {repo} {pr} {session} (it claims the head, posts the lock, starts \
the status loop and prints what the pass needs; exit 3: another session has it, or the PR is not for a pass: stop, \
nothing was posted). Its "review level" and "verdict" lines say what this pass may post: keep to them.
End it in one call: {watch} end-pass {repo} {pr} {session} <the head start-pass printed> [--verdict \
approve|request|comment, as its verdict line says] [--note <triage note file>] (the lock off, the verdict, the note, \
the mark and the release).
Every early stop ends the pass too, even one before start-pass: after it, end-pass with --no-mark; before it, \
{watch} release {repo} {pr} {session}. That tells pr-watch the pass is over.
Write files only in {tickets} (the review record) and {own} (the status file, {status}, and any other file of \
this pass).
The pass has {limit} minutes; then pr-watch stops this session.
When it is done, say so in one line and wait: the person may attach (tmux -L pr-watch attach -t {name}) and ask \
questions. \
This window closes {stay} minutes after the release."""


WHY_LINE = ("Every Bash description is \"<what it does> — to <why>\", the why being what you want to know, never what \
you found: \"Read the error handler at the PR head — to see how errors map to HTTP status\". They show on the PR \
under \"What the review did\"; a description without \" — to <why>\" is refused. pr-watch's scripts need none.")
OWN_STEPS = ("watch-prs.py", "review-status.py", "refs.py", "config.sh", "channel.py")   # pr-watch's own: a description needs no why


DIED = "{tag}: {what} failed: the session ended before its pass did"         # what: noun(), "private review" too
OVER = "{tag}: {what} stopped: over its {limit} min limit"
OVER_HINT = "{off} {then} If reviews need longer: ⚙ Settings → Time limit per pass."
CAME_OFF = "Its claim and lock came off."                   # a private review has neither: it posts nothing
POSTED_NOTHING = "Nothing was posted on GitHub."
COPIES = ".passes"                                         # checkouts/.passes/: each pass's own folder (own_copy())
PRIVATE = ".private"                                       # where a version before COPIES put the private reviews' ones
SCREEN_LINES = 40                                          # what a session that died keeps of its screen
DENIED = re.compile(r"Permission to use \w+\b[^\n]*?has been denied")   # Claude Code's whole answer to a refused step
REFUSED_HINT = ("The session went on without it, or found another way. pr-watch's list of what a background review "
                "may run lacks this step: Copy details and send it to whoever keeps your pr-watch.")
MISSING = {                                            # why active() is off -> the fix, while the sessions are wanted
    "tmux is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to tmux (brew install tmux). Or "
                             "turn off Review in the background in ⚙ Settings: a session you open follows the events.",
    "Claude Code is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to Claude Code. Or turn "
                                    "Automatic review off.",
    "the pr-review skill is not installed": "Install it: ⚙ Settings → Re-run setup → Extras, Install the review skills. "
                                            "Without it a pass would have no rules to follow.",
}


def tool(name):
    """tmux or claude: $PR_WATCH_TMUX / $PR_WATCH_CLAUDE when set, else the one on PATH, else Homebrew's places and
    ~/.local/bin (a launchd PATH lacks them). None when not installed."""
    given = os.environ.get(f"PR_WATCH_{name.upper()}")
    if given:
        return given if os.access(given, os.X_OK) else None
    found = shutil.which(name)
    if found:
        return found
    return next((os.path.join(folder, name) for folder in TOOL_DIRS if os.access(os.path.join(folder, name), os.X_OK)),
                None)


def skill_file():
    """The pr-review skill a background session is told to use (./install.sh --skills installs it)."""
    return os.path.join(os.path.expanduser("~"), ".claude", "skills", "pr-review", "SKILL.md")


def active(config):
    """(True, None) while the watcher starts review sessions itself, else (False, why)."""
    settings = config["auto_review"]
    if not settings.get("enabled", True):
        return False, "automatic review is off"
    if not settings.get("background", True):
        return False, "background sessions are off"
    for name, what in (("tmux", "tmux"), ("claude", "Claude Code")):
        if not tool(name):
            return False, f"{what} is not installed"
    if not os.path.isfile(skill_file()):                 # without it the pass would have no rules to follow
        return False, "the pr-review skill is not installed"
    return True, None


def minutes(config, key):
    try:
        return max(0, int(config["auto_review"].get(key)))
    except (TypeError, ValueError):
        return prwatch.AUTO_DEFAULTS[key]


def session_name(repo_name, number):
    return f"{PREFIX}{repo_name}-{int(number)}"


# ---------- files ----------

def home(config, *parts):
    return os.path.join(config["state_dir"], "background", *parts)


class locked:
    """One writer at a time: the watcher, the dashboard's Stop and a session's release all change these files."""

    def __init__(self, path):
        self.lock_path = path + ".lock"

    def __enter__(self):
        os.makedirs(os.path.dirname(self.lock_path), exist_ok=True)
        self.handle = open(self.lock_path, "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)
        return self

    def __exit__(self, *exc):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()


def load(path, default):
    try:
        with open(path) as source:
            data = json.load(source)
        return data if isinstance(data, type(default)) else default
    except (OSError, ValueError):
        return default


def stamp(moment):
    return moment.strftime(prwatch.STAMP)


# ---------- tmux ----------

def tmux(*args, server=SERVER):
    """One tmux call on pr-watch's own server (-L), run from your home folder. Never the default server: a server
    pr-watch starts is the app's in macOS's eyes, so what your own tmux sessions on it changed in an app was said
    to be PR Watch's ("prevented from modifying apps"); and its folder is never the app's."""
    found = tool("tmux")
    if not found:
        return subprocess.CompletedProcess(args, 127, "", "tmux is not installed")
    return subprocess.run([found, "-L", server, *args], capture_output=True, text=True, timeout=30,
                          cwd=os.path.expanduser("~"))     # -L always: in a pane, a bare call goes to the pane's $TMUX


def server_of(name):
    """The server a session runs on: SERVER, OLD_SERVER (a version before SERVER started it there), or None when it
    runs on neither."""
    for server in (SERVER, OLD_SERVER):
        if tmux("has-session", "-t", f"={name}", server=server).returncode == 0:
            return server
    return None


def dead(name, server=SERVER):
    """How the command of a session ended ("exited with status 1", "was stopped by signal kill"; its window stays:
    start() turns remain-on-exit on), or None while it runs."""
    found = tmux("display-message", "-p", "-t", f"={name}:", "#{pane_dead}|#{pane_dead_status}|#{pane_dead_signal}",
                 server=server)
    flag, status, signal = (found.stdout.strip().split("|") + ["", "", ""])[:3]
    if found.returncode != 0 or flag != "1":
        return None
    return f"exited with status {status}" if status else f"was stopped by signal {signal}" if signal else "ended"


def alive(name):
    server = server_of(name)
    return server is not None and dead(name, server) is None


def last_screen(config, name, server, how):
    """Why a session ended, as far as tmux tells it: how (dead()) and the last SCREEN_LINES lines of its screen (its
    window kept them; a run of empty lines as one), else what each server listed when the session was gone. Kept in
    <state_dir>/background/<name>/last-screen.txt for the error's details."""
    if server:
        shown = tmux("capture-pane", "-p", "-t", f"={name}:", "-S", f"-{SCREEN_LINES}", server=server).stdout
        lines = []
        for line in shown.strip("\n").split("\n") if shown.strip() else []:
            if line.strip() or (lines and lines[-1]):
                lines.append(line.rstrip())
        lines = lines[-SCREEN_LINES:]
        text = f"Claude Code {how} (tmux -L {server}). " + (
            "The last lines of its screen:\n" + "\n".join(lines) if lines else "Its screen was empty.")
    else:
        listed = []
        for where in (SERVER, OLD_SERVER):
            found = tmux("list-sessions", "-F", "#{session_name}", server=where)
            names = found.stdout.split() if found.returncode == 0 else []
            listed.append(f"tmux -L {where} list-sessions: " + (", ".join(names) or "none"))
        text = (f"The session was gone: no tmux server had {name} (it was closed, or its server ended). "
                + "; ".join(listed) + ".")
    path = home(config, name, "last-screen.txt")
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text + "\n")
    except OSError:
        pass
    return text


def kill(name):
    tmux("kill-session", "-t", f"={name}")
    if tmux("has-session", "-t", f"={name}", server=OLD_SERVER).returncode == 0:   # an older version started it
        tmux("kill-session", "-t", f"={name}", server=OLD_SERVER)


def attach_command(name, server=SERVER):
    return f"tmux -L {server} attach -t {name}"


# ---------- the queue: PRs waiting for a background pass ----------

PUSH_TO = re.compile(r": pushed [0-9a-f]+ -> ([0-9a-f]{7,40})$")   # an event line's push: the head it pushed


def queue(config, repo, number, lines, why, retried=False, asked=False, event=None, private=False, pushed=False,
          head=None, text=None, conflict=None):
    """Puts one PR in line for a background pass: why "auto" (decided and counted) or "hours" (it came outside the
    working hours; decided when they start). A newer event of the same PR replaces its entry; one with why None
    (notify only: over the size, the daily limit, its repo off) takes it off the queue. asked: Review now (it goes
    first); retried: its pass was stopped at its time limit, and this is its one more try (behind the others).
    event: its line in `watch-prs.py check`; one of the author's (a push, a reply, a resolve), with some of the
    reviewer's comments open and unanswered, waits for the author (the entry's "wait", prwatch.quiet_until): one
    threads read, none when the PR's mark says none of them was open. A Review now in line stays one. private: a
    private review of your own PR (My PRs, bin/selfreview.py); pushed: its event is a push of yours, and the pass waits
    until your pushes stop (the entry's "wait" with "pushes", prwatch.quiet_until). head, text: the head (and for a
    private review the title-and-description hash) it is for; an event line's push names its head. A push to the
    head the pass of that PR that runs now reads is kept, never shown (shown(): it runs only if that pass records
    nothing). conflict: a conflict pass (bin/conflicts.py: {head, main, files, after}; True with why None to take one
    off), an entry of its own next to the PR's review. Returns what to log: a wait that starts, or ends at this event,
    or that the running pass reads it."""
    path = home(config, "queue.json")
    if not why and not os.path.exists(path):
        return []
    tag, counts, said = f"{repo['name']} PR {number}", None, []
    moved = PUSH_TO.search(event or "")
    head = head or (moved.group(1) if moved else None)
    read = bool(why and moved and not (asked or retried)) and already_read(reads_now(config, repo["name"], number), head)
    if read:                                              # no wait for the author either: it shows only if that
        said.append((f"{tag}: pushed {head[:7]}: the running review already reads it", None))   # pass records nothing
    if why == "auto" and event and not (read or retried or asked) and prwatch.quiet_minutes(config) and by_author(event):
        try:
            counts = open_comments(repo, number) if marked_open(config, repo, number) else (0, 0)
        except Exception as failure:                      # not read: it starts at once, as with none open
            prwatch.log_action(config["state_dir"], f"{tag}: review threads not read, no wait for the author: "
                                                    f"{prwatch.one_line(failure, 120)}")
    with locked(path):
        entries = load(path, [])
        old = [entry for entry in entries if (entry.get("repo"), entry.get("pr")) == (repo["name"], number)
               and bool(entry.get("conflict")) == bool(conflict)]
        entries = [entry for entry in entries if entry not in old]
        if why and any(entry.get("why") == "auto" for entry in old):
            why = "auto"                                  # counted once already
        pressed = next((entry for entry in old if entry.get("asked")), None)
        waited = next((entry["wait"] for entry in old if isinstance(entry.get("wait"), dict)), None)
        since = next((entry.get("since") or entry.get("at") for entry in old if entry.get("since") or entry.get("at")),
                     None)                                # its first time in line: what max_wait counts from
        if why:
            at = stamp(prwatch.clock())
            front, rank = False, next((entry["placed"] for entry in old if placed(entry)), None)   # your order:
            if asked or retried:                          # kept across its newer events; a Review now pressed
                rank = None                               # now: to the very front
            if pressed and not retried:                   # Review now: still first, in press order, no wait
                asked, at, counts, front = True, pressed.get("at") or at, None, bool(pressed.get("front"))
            entry = dict({"repo": repo["name"], "pr": number, "lines": lines, "why": why, "at": at,
                          "since": since if since and not retried else at},
                         **({"retried": True} if retried else {}), **({"asked": True} if asked else {}),
                         **({"front": True} if front else {}),
                         **({"placed": rank} if rank is not None else {}),
                         **({"private": True} if private else {}),
                         **({"conflict": conflict} if isinstance(conflict, dict) else {}),
                         **({"head": head} if head else {}), **({"text": text} if head and text else {}))
            if pushed and not asked and not retried and prwatch.quiet_minutes(config):   # you push: one pass once
                entry["wait"] = {"since": (waited or {}).get("since") or at, "pushes": True}  # you stop, at the latest
                if not waited:                                                              # 3 x quiet after the first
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
            prwatch.write_json(path, entries)
    return said


def by_author(event):
    """True for an event line of the author's making: a push, a reply, a resolve (not a new PR)."""
    reason = event.split("): ", 1)[-1]
    return reason.startswith(("pushed ", "new replies or reviews from ")) or " resolved " in reason


def marked_open(config, repo, number):
    """False when the PR's mark (its last pass) says none of the reviewer's comments on it was open: only a pass
    adds them, and a resolve only takes them away, so nothing needs reading. True otherwise (no mark, an old one)."""
    seen = load(prwatch.review_state_file(config, repo), {}).get(str(number)) or {}
    return (seen.get("threads") or {}).get("open") != 0


THREADS = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { isResolved comments(first: 100) { nodes { author { login } } } } } } } }"""


def open_comments(repo, number):
    """(unanswered, open): the reviewer's review threads on a PR that are not resolved, and how many of them nobody
    has answered (their last comment is the reviewer's own). Raises when gh fails."""
    owner, name = repo["repo"].split("/")
    unanswered, count, after = 0, 0, None
    for _ in range(30):
        page = prwatch.gh(repo["host"], "api", "graphql", "-f", f"query={THREADS}", "-f", f"owner={owner}",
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


def settle_waits(config, now, fresh):
    """The PRs in line that wait for their author: the wait ends when its time is over (quiet_minutes with no new
    event, or 3 x quiet_minutes after it started) or it is not wanted any more (quiet_minutes 0, Review now); fresh
    (a cycle: the PRs whose event it queued, read already) also reads the others' threads once, and ends the wait of
    one whose comments are all answered or resolved. None (the start step alone): no read. Returns what to log."""
    path = home(config, "queue.json")
    waiting = [entry for entry in load(path, []) if isinstance(entry.get("wait"), dict)]
    by_name, quiet, changes, said = {repo["name"]: repo for repo in config["repos"]}, prwatch.quiet_minutes(config), {}, []
    for entry in waiting:
        key, tag = (entry.get("repo"), entry.get("pr"), entry.get("at"), bool(entry.get("conflict"))), \
            f"{entry.get('repo')} PR {entry.get('pr')}"
        end = prwatch.quiet_until(config, entry)
        if end is None:
            changes[key] = None
        elif end <= now:
            capped = end == prwatch.parse_stamp(entry["wait"]["since"]) + timedelta(minutes=3 * quiet)
            changes[key] = None
            said.append((f"{tag}: {noun(entry)} waits no more: "
                         + (f"waited {3 * quiet} min" if capped else f"quiet {quiet} min"), None))
        elif fresh is not None and key[:2] not in fresh and key[0] in by_name and not entry["wait"].get("pushes"):
            try:
                unanswered, count = open_comments(by_name[key[0]], key[1])
            except Exception:                             # it waits on; the next check reads again
                continue
            if unanswered:
                changes[key] = dict(entry["wait"], unanswered=unanswered, open=count)
            else:
                changes[key] = None
                said.append((f"{tag}: background review waits no more: all answered", None))
    if changes:
        with locked(path):
            entries = load(path, [])
            for entry in entries:                         # not one replaced by a newer event meanwhile
                key = (entry.get("repo"), entry.get("pr"), entry.get("at"), bool(entry.get("conflict")))
                if key in changes:
                    entry.pop("wait", None)
                    if changes[key]:
                        entry["wait"] = changes[key]
            prwatch.write_json(path, entries)
    return said


def start_decision(config, repo, entry, now):
    """"start", "wait" (outside the working hours, unless you asked for it with Review now) or "drop" (automatic
    review is off for its repo, unless you asked for it with Review now; or a PR that waited for the hours is over
    the size or daily limit now: it was notified)."""
    local, asked = now.astimezone(), entry.get("asked")      # Review now: you asked for it, the hours never hold it
    if entry.get("why") == "auto":
        if not repo.get("auto_review", True) and not asked:
            return "drop"
        return "start" if asked or prwatch.working_hours(config, local)["active"] else "wait"
    auto, text = prwatch.review_decision(config, dict(repo, auto_review=True) if asked else repo,
                                         entry.get("lines"), now=local, hours=not asked)
    return "start" if auto else "wait" if text.startswith(prwatch.OUTSIDE) else "drop"


# ---------- one session ----------

def checkout(config, repo):
    """The folder a session for this repo runs in, fetched: its repos[].folder, else <state_dir>/checkouts/<name>, a
    clone pr-watch keeps (gh repo clone the first time, without file contents until they are read). The fetch moves
    only origin's branches, so the pass diffs against today's main; it never touches the files or your branches."""
    if repo.get("folder"):
        if not os.path.isdir(repo["folder"]):
            raise RuntimeError(f"folder {repo['folder']} not found")
        where = repo["folder"]
    else:
        where = os.path.join(config["state_dir"], "checkouts", repo["name"])
        if not os.path.exists(os.path.join(where, ".git")):
            shutil.rmtree(where, ignore_errors=True)      # a clone that broke off halfway
            os.makedirs(os.path.dirname(where), exist_ok=True)
            prwatch.gh_text(repo["host"], "repo", "clone", repo["repo"], where, "--", "--filter=blob:none", "--quiet",
                            timeout=600)
        trust(config, where)
        exclude_claude(where)
    refs.ask_origin(where, refs.fetchable(where), "fetch", "--quiet", "origin")
    return where


def own_copy(config, repo, entry, where, session):
    """A pass's own folder: a worktree of pr-watch's clone `where`, at the clone's commit, one per PR
    (<state_dir>/checkouts/.passes/<repo>-<PR>, made again for each pass), so passes on several PRs of one repo
    (side by side: auto_review.at_once) never share a folder, also while their windows stay open for questions. While
    a reopened session works in that folder (reopen(): Claude Code finds a session by its folder), the new pass gets
    <repo>-<PR>-<first 8 of its session id>. drop_copy() removes it when its session closes. None: the session runs in `where` (a folder of yours,
    repos[].folder: pr-watch adds nothing to your repos, so it takes one pass at a time; a clone with no commit yet,
    or a git that fails: one pass at a time there too)."""
    if repo.get("folder"):
        return None
    path = os.path.join(config["state_dir"], "checkouts", COPIES, f"{repo['name']}-{int(entry['pr'])}")
    if path in held_copies(config):
        path += f"-{session[:8]}"
    drop_copy(config, {"repo": repo["name"], "copy": path})   # its last pass's, if left: start() closes that window
    try:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        made = subprocess.run(["git", "-C", where, "worktree", "add", "--quiet", "--detach", path, "HEAD"],
                              capture_output=True, text=True, timeout=300).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        made = False
    if not made:
        shutil.rmtree(path, ignore_errors=True)
        return None
    trust(config, path)
    return path


def sweep_copies(config, sessions):
    """Removes the passes' own folders no session record names (one left when its record was lost; an older
    version's in checkouts/.private)."""
    named = {record.get("copy") for record in sessions.values() if isinstance(record, dict)} | held_copies(config)
    for kept in (COPIES, PRIVATE):
        folder = os.path.join(config["state_dir"], "checkouts", kept)
        for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
            path = os.path.join(folder, name)
            if path not in named:                         # <repo>-<PR>-<session>, or an older version's <repo>-<PR>
                drop_copy(config, {"repo": re.sub(r"-\d+(?:-[0-9a-f]{8})?$", "", name), "copy": path})


def drop_copy(config, record, reopened=False):
    """Removes a pass's own folder (own_copy(), record["copy"]) once its session is closed; never one a reopened
    session works in (reopen()), but by that session's own close (reopened)."""
    path = (record or {}).get("copy")
    if not path or os.path.dirname(path) not in [os.path.join(config["state_dir"], "checkouts", kept)
                                                 for kept in (COPIES, PRIVATE)]:
        return                                            # only a folder own_copy() made
    if not reopened and path in held_copies(config):
        return
    clone = os.path.join(config["state_dir"], "checkouts", record["repo"])
    try:
        subprocess.run(["git", "-C", clone, "worktree", "remove", "--force", path], capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        pass
    shutil.rmtree(path, ignore_errors=True)               # also when git could not remove it: prune forgets it then
    try:
        subprocess.run(["git", "-C", clone, "worktree", "prune"], capture_output=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        pass


def exclude_claude(where):
    """Puts `.claude/` in the copy's .git/info/exclude, once: what a review session leaves there (Claude Code's own
    folder) can never be staged. Only in pr-watch's own copies; a folder of yours is left as it is."""
    path = os.path.join(where, ".git", "info", "exclude")
    try:
        with open(path) as source:
            text = source.read()
    except FileNotFoundError:
        text = ""
    if ".claude/" in text.split("\n"):
        return
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "a") as out:
        out.write(("\n" if text and not text.endswith("\n") else "") + ".claude/\n")


def trust(config, where):
    """Marks one of pr-watch's own copies trusted for Claude Code, so the first review there does not stop at "Is this
    a project you created or one you trust?" and wait for an answer nobody gives. pr-watch made the copy itself from
    a watched repo; a folder of yours (repos[].folder) keeps the question. Claude Code keeps the answer per folder in
    ~/.claude.json (projects[<folder>].hasTrustDialogAccepted): every other key stays, a copy of the file goes to
    <state_dir>/backups/ before the first change, and the file is replaced in one step. One that does not read is
    left alone and reported: the session then asks, as before."""
    path = os.path.join(os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~"), ".claude.json")
    folder = os.path.realpath(where)
    try:
        with open(path) as found:
            data = json.load(found)
    except FileNotFoundError:
        data = None
    except (OSError, ValueError) as failure:
        prwatch.report(SOURCE, "warning", f"{folder} not marked trusted for Claude Code: {path} does not read",
                       detail=prwatch.one_line(failure, 300), state_dir=config["state_dir"],
                       fix_hint="The first review there asks \"Is this a project you trust?\": answer it once "
                                "(Open terminal on its card), or fix the file.")
        return
    if data is not None and not isinstance(data, dict):
        return
    if (((data or {}).get("projects") or {}).get(folder) or {}).get("hasTrustDialogAccepted") is True:
        return
    if data is not None:
        backups = os.path.join(config["state_dir"], "backups")
        os.makedirs(backups, exist_ok=True)
        shutil.copy2(path, os.path.join(backups, f".claude.json.{stamp(prwatch.clock())}"))
    data = data or {}
    data.setdefault("projects", {}).setdefault(folder, {})["hasTrustDialogAccepted"] = True
    with open(path + ".pr-watch.tmp", "w") as out:
        json.dump(data, out, indent=2)
    if os.path.exists(path):
        shutil.copymode(path, path + ".pr-watch.tmp")
    os.replace(path + ".pr-watch.tmp", path)


def spelled(path):
    """A path as a command starts with it: as is, or, with a space in it (the desktop app's), in single quotes as
    the prompt gives it and in double quotes as a session may write it: either form is on the list."""
    quoted = shlex.quote(path)
    return [path] if quoted == path else [quoted, f'"{path}"']


def allowed_tools(config, own, here):
    """The fixed list a session may use without asking: the skill, reading files, gh, git, pr-watch's own scripts (in
    `here`, its link's bin: jobfiles.link()), the skills' helpers (also as ~/.claude/skills/..., as the skills write
    them), writing only in the review record folder (tickets_dir) and the session's own folder, and rm only there."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob", "TaskStop", "Bash(gh *)", "Bash(git *)"]
            + [f"Bash({start} *)" for path in jobfiles.scripts(here) + [f"{skills}/pr-review/config.sh"] for start in spelled(path)]
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"]
            + [f"Bash({folder}/jira-ticket/*)" for folder in (skills, "~/.claude/skills")]
            + [f"Bash(rm {start}/*)" for start in spelled(own)]
            + [f"Edit(/{config['tickets_dir']}/**)", f"Edit(/{own}/**)"])      # "//path": an absolute path


def why_refusal(call):
    """Why a session's tool call is refused, "" when it may run: a Bash call whose description has no " — to <why>".
    None needed where the table on the PR never shows the description: pr-watch's own scripts, the skills' helpers,
    rm in its own folder, a post on GitHub and the setup lookups (fixed words, bookkeeping), and a helper agent's call
    (the table shows the agent's own description)."""
    if not isinstance(call, dict) or call.get("tool_name") != "Bash" or not isinstance(call.get("tool_input"), dict) \
            or call.get("agent_id"):
        return ""
    command, said = str(call["tool_input"].get("command") or ""), str(call["tool_input"].get("description") or "")
    try:
        first = shlex.split(command)[0] if command.strip() else ""
    except ValueError:                                    # an unclosed quote: Claude Code refuses it anyway
        first = command.split()[0] if command.split() else ""
    if first == "rm" or os.path.basename(first) in OWN_STEPS or "/skills/jira-ticket/" in first \
            or prwatch.gh_writes(command) or re.match(r"\s*gh\s+(?:repo\s+view|auth)\b", command):
        return ""
    what, *why = prwatch.WHY.split(said.strip(), 1)
    return "" if what.strip() and why and why[0].strip().lower() != "to" else prwatch.WHY_REFUSED


def hook_settings(here):
    """--settings for a session: its PreToolUse hook (`background.py why`, in `here`), for this session only: on Bash
    (a why in each description) and on every edit (no change while a newer review of its PR runs: newer_refusal())."""
    hook = {"type": "command", "command": shlex.quote(os.path.join(here, "background.py")) + " why"}
    return json.dumps({"hooks": {"PreToolUse": [{"matcher": "|".join(("Bash",) + EDITS), "hooks": [hook]}]}})


def pane_path(claude):
    """PATH inside the session: claude's and gh's folders first, then the watcher's, then the usual places."""
    folders = [os.path.dirname(claude), os.path.dirname(prwatch.gh_path())] + os.environ.get("PATH", "").split(":") \
        + ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]
    return ":".join(dict.fromkeys(folder for folder in folders if folder))


def start(config, repo, entry, where, now, session=None):
    """Starts the tmux session for one queued PR in `where` (checkout()), as Claude Code session `session` (a new id
    when None). Returns its record; raises RuntimeError saying why it could not."""
    number, name = int(entry["pr"]), session_name(repo["name"], entry["pr"])
    own = home(config, name)
    os.makedirs(own, exist_ok=True)
    for left in glob.glob(os.path.join(own, "status*")):   # a new pass: the last pass's status and step counts go
        os.remove(left)
    session, claude = session or str(uuid.uuid4()), tool("claude")
    try:
        logged_in = subprocess.run([claude, "auth", "status"], capture_output=True, timeout=30).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        logged_in = False
    if not logged_in:                                     # else it would wait at its login screen
        raise RuntimeError("Claude Code is not logged in (claude auth login)")
    limit, stay = minutes(config, "session_minutes"), minutes(config, "stay_open_minutes")
    if server_of(name):                                   # an older window of this PR, still open for questions
        kill(name)
    private = bool(entry.get("private"))                  # your own PR: nothing goes to GitHub
    conflict = entry.get("conflict") if isinstance(entry.get("conflict"), dict) else None   # conflicts.py's short pass
    here = jobfiles.link(config, session)                 # its scripts: the version installed now, through an update
    prompt = conflicts.prompt(config, repo, number, session, name, own, private, limit, stay, here) if conflict \
        else selfreview.prompt(config, repo, number, session, name, limit, stay, here) if private \
        else prompt_of(config, repo, number, session, own, here)
    tools = conflicts.allowed_tools(own, spelled, here) if conflict \
        else selfreview.allowed_tools(config, repo["name"], spelled, here) if private else allowed_tools(config, own, here)
    done = tmux("new-session", "-d", "-s", name, "-c", where, "-e", f"PR_WATCH_BACKGROUND={name}",
                "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}", "-e", f"PATH={pane_path(claude)}", "-e", NO_BYTECODE,
                claude, prompt, "--session-id", session,
                "--name", f"{'conflict pass' if conflict else 'private review' if private else 'review'} {repo['name']} #{number}",
                "--permission-mode", "dontAsk", "--settings", hook_settings(here), *chosen(config), "--allowedTools", *tools,
                *(["--disallowedTools", *selfreview.denied_tools()] if private and not conflict else []),
                ";", "set-option", "-w", "-t", f"={name}:", "remain-on-exit", "on")   # in the same call: before
    # claude can end; a session that ends keeps its last screen and exit status for settle() (last_screen())
    if done.returncode != 0:
        raise RuntimeError("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    return dict({"name": name, "repo": repo["name"], "pr": number, "session": session, "startedAt": stamp(now),
                 "limit": limit, "stay": stay, "lines": entry.get("lines"), "where": where},
                **({"retried": True} if entry.get("retried") else {}),   # its second try, after its time limit
                **({"asked": True} if entry.get("asked") else {}),       # Review now: its retry too, repo off or not
                **({"private": True} if private else {}),                # My PRs: no claim, no lock
                **({"conflict": conflict} if conflict else {}))          # a conflict pass: no claim, no lock


def chosen(config):
    """--model and --effort, each only when Settings chose one (empty: Claude Code's own)."""
    settings, given = config["auto_review"], []
    for key in ("model", "effort"):
        value = str(settings.get(key) or "").strip()
        if value:
            given += [f"--{key}", value]
    return given


def prompt_of(config, repo, number, session, own, here):
    """The session's prompt, its scripts in `here`. A path with a space (the desktop app's) is quoted as in a shell,
    the scripts' as the list spells them (spelled()): a session that writes them as given is not refused."""
    watch, review_status, refs_py = (shlex.quote(path) for path in jobfiles.scripts(here))
    return PROMPT.format(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), session=session,
                         name=session_name(repo["name"], number), repo=repo["name"], watch=watch,
                         review_status=review_status, refs=refs_py, tickets=shlex.quote(config["tickets_dir"]),
                         own=shlex.quote(own), status=shlex.quote(own) + "/status", why=WHY_LINE,
                         limit=minutes(config, "session_minutes"), stay=minutes(config, "stay_open_minutes"))


def keep_timer():
    """Starts the time keeper when it does not run (without it the watcher's cycles still keep the time). Called
    under the sessions lock: the keeper ends under it too, so it is never found running just before it ends. One an
    older version started on the default server would not see the sessions on pr-watch's own: it is replaced."""
    where = server_of(TIMER)
    if where == OLD_SERVER:
        tmux("kill-session", "-t", f"={TIMER}", server=OLD_SERVER)
    if where != SERVER:
        tmux("new-session", "-d", "-s", TIMER, "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}",
             "-e", f"PATH={pane_path(tool('claude') or '')}", "-e", NO_BYTECODE, sys.executable, os.path.abspath(__file__),
             "timer")


def claims_of(config, session):
    """The claim files of one session."""
    folder = prwatch.claims_dir(config)
    paths = [os.path.join(folder, name) for name in sorted(os.listdir(folder))] if os.path.isdir(folder) else []
    return [path for path in paths if load(path, {}).get("session") == session]


def release_claims(config, session):
    """Drops the claims of one session (what `watch-prs.py release` does, for a session that can no longer)."""
    with locked(prwatch.claims_dir(config)):              # the lock watch-prs.py claim and release take
        for path in claims_of(config, session):
            os.remove(path)


def drop_lock(repo, number, why):
    """Dismisses our "reviewing" locks on one PR: a pass that was stopped leaves its lock, and it blocks the merge.
    Nothing while gh posts as someone else. Returns "" when done, else why not."""
    problem = prwatch.login_problem(repo["host"], repo["me"], "dismissed")
    if problem:
        return problem
    reviews = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100", timeout=60) or []
    locks = [review for review in reviews if review["user"]["login"] == repo["me"]
             and review["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(review)]
    failures = prwatch.dismiss_reviews(repo, number, locks, f"Lock off: the review pass was {why}; it no longer holds the merge.")
    return "; ".join(failures)


def end_pass(config, record, why):
    """After a pass was stopped or its session died: its claim released, its lock dismissed and folded away (as the
    skill's own end would). Not the lock when another session has claimed the PR since (e.g. one you opened after
    this one died): that session's lock is the one on it. A private review has none of these: nothing to do.
    Returns a note for the log ("" when all worked). A conflict pass holds none either."""
    if record.get("private") or record.get("conflict"):
        return ""
    release_claims(config, record["session"])
    other = prwatch.live_claims(config).get((record["repo"], int(record["pr"])))
    if other:
        return f" (lock kept: session {str(other.get('session'))[:8]} reviews it)"
    status = home(config, record["name"], "status")      # the same file for every pass on the PR: not before this
    prwatch.stop_status_loops(status)                     # start-pass's loop is detached: tmux going does not stop it
    try:
        os.remove(status)
    except OSError:
        pass
    repo = repo_of(config, record)
    if repo is None:
        return ""
    try:
        problem = drop_lock(repo, record["pr"], why)
    except Exception as failure:
        problem = prwatch.one_line(failure, 160)
    if problem:                                           # it blocks the merge until someone dismisses it
        prwatch.report(SOURCE, "error", f"{repo['name']} PR {record['pr']}: reviewing lock not dismissed: {problem}",
                       fix_hint=f"It blocks the merge: dismiss that review on the PR (the link), as {repo['me']}.",
                       link=prwatch.pr_url(repo, int(record["pr"])), state_dir=config["state_dir"], repo=repo["name"])
        return f" (lock not dismissed: {problem})"
    problem = prwatch.fold_finished(repo, int(record["pr"]), SOURCE, config["state_dir"])[1]
    return f" ({problem})" if problem else ""


def repo_of(config, record):
    """The config's entry of a session's repo, or None (removed from the config since)."""
    return next((entry for entry in config["repos"] if entry["name"] == record["repo"]), None)


def ended(config, session, now=None, head=None):
    """`watch-prs.py release` calls this: when `session` is a background session, its pass is over, and its window
    stays open for questions. head: the one its claim held (what a reopened session says it reviewed)."""
    path = home(config, "sessions.json")
    if not os.path.exists(path + ".lock"):               # no background session was ever started here
        return
    with locked(path):
        sessions = load(path, {})
        for record in sessions.values():
            if record.get("session") == session and not record.get("passEndedAt"):
                record["passEndedAt"] = stamp(now or prwatch.clock())
                if head:
                    record["head"] = head
                save_sessions(config, sessions)
                return


def begun(config, session):
    """`watch-prs.py self-start` calls this: a private pass has begun (it holds no claim to say so)."""
    path = home(config, "sessions.json")
    if not os.path.exists(path + ".lock"):
        return
    with locked(path):
        sessions = load(path, {})
        for record in sessions.values():
            if record.get("session") == session and not record.get("begun"):
                record["begun"] = stamp(prwatch.clock())
                if record.get("conflict"):                # conflicts.py: no head of a private review to read
                    save_sessions(config, sessions)
                    return
                read = load(selfreview.start_path(config, record["repo"], record["pr"]), {})   # self-start's, just
                record.update({key: read[key] for key in ("head", "text") if read.get(key)})  # written: what it reads
                save_sessions(config, sessions)
                return


def reads_now(config, repo_name, number, sessions=None, claims=None):
    """(head, text): what the pass of this PR that runs now reads, (None, None) when none runs or it has not read the
    PR yet. A private review: the head and the title-and-description hash its self-start read (begun()); someone
    else's PR: the head of its live claim (start-pass's, or a pass by hand), text None."""
    sessions = load(home(config, "sessions.json"), {}) if sessions is None else sessions
    for record in sessions.values():
        if isinstance(record, dict) and record.get("private") and not record.get("passEndedAt") \
                and not record.get("conflict") \
                and record.get("repo") == repo_name and str(record.get("pr")) == str(number):
            return record.get("head"), record.get("text")
    claims = prwatch.live_claims(config) if claims is None else claims
    claim = claims.get((repo_name, int(number))) if str(number).isdigit() else None
    return (claim or {}).get("head"), None


def already_read(running, head, text=None):
    """True when the pass that runs now (reads_now()) reads `head` (whole, or its first 7) and, for a private review,
    the same title and description (`text`): a queue entry for them would only be dropped at its start."""
    have, read = running
    return bool(have and head and len(head) >= 7 and have.startswith(head) and (not text or read == text))


def entry_reads(config, entry):
    """(head, text) a queue entry is for: its own (kept since this rule), else for a private review from before it the
    newest the watcher put in line (the record's pushSeen and textSeen, or the head first seen); else (None, None)."""
    if entry.get("head"):
        return entry["head"], entry.get("text")
    if not entry.get("private"):
        return None, None
    record = selfreview.read(config, entry.get("repo"), entry.get("pr")) or {}
    if record.get("head"):
        return record.get("pushSeen") or record["head"], record.get("textSeen")
    return load(selfreview.seen_path(config, entry.get("repo"), entry.get("pr")), {}).get("head"), None


def shown(config, entry, sessions, claims, repos):
    """False for a queue entry nobody needs to see: one for the head (and text) the pass of its PR that runs now reads
    (it runs after that pass only if the pass ends by itself with nothing recorded; a Stop or a death drops it:
    drop_hidden()), or one for the head that PR is reviewed at already
    (its start drops it). A Review now or a retry is always shown."""
    if entry.get("asked") or entry.get("retried") or entry.get("conflict"):
        return True
    head, text = entry_reads(config, entry)
    if already_read(reads_now(config, entry.get("repo"), entry.get("pr"), sessions, claims), head, text):
        return False
    if not entry.get("head"):
        return True
    if entry.get("private"):
        done = selfreview.read(config, entry.get("repo"), entry.get("pr")) or {}
        return not already_read((done.get("head"), done.get("text")), head, text)
    repo = repos.get(entry.get("repo"))
    done = (load(prwatch.review_state_file(config, repo), {}).get(str(entry.get("pr"))) or {}) if repo else {}
    return not already_read((done.get("head"), None), head)


def drop_hidden(config, running, repo_name, number):
    """A pass that was stopped (Stop, its time limit twice) or died is not tried again: the entry hidden behind it
    (shown(): for the head it read, `running` from reads_now() before its end) leaves the queue with it. Returns
    what to log."""
    path = home(config, "queue.json")
    if not running[0] or not os.path.exists(path):
        return []
    with locked(path):
        entries = load(path, [])
        kept = [entry for entry in entries if (entry.get("repo"), str(entry.get("pr"))) != (repo_name, str(number))
                or entry.get("asked") or entry.get("retried") or entry.get("conflict")
                or not already_read(running, *entry_reads(config, entry))]
        if len(kept) == len(entries):
            return []
        prwatch.write_json(path, kept)
    return [(f"{repo_name} PR {number}: its push of {running[0][:7]} leaves the queue with the stopped review", None)]


def noun(entry):
    """How actions.log names a pass: "private review" for your own PR (My PRs), else "background review"."""
    return "conflict pass" if entry.get("conflict") else "private review" if entry.get("private") \
        else "background review"


# ---------- each watcher cycle ----------

def tick(config, needs, now=None, fresh=None):
    """One turn, at the end of a watcher cycle. needs: {repo name: {PR numbers that need a pass}} for the repos
    checked in this cycle (a repo whose check failed keeps its queue). fresh: a cycle's {(repo name, PR number)}
    queued in it (settle_waits); None: the start step alone. Returns [(actions.log line, notification or None)]."""
    now = now or prwatch.clock()
    lacking(config)
    said = settle_waits(config, now, fresh)
    path = home(config, "sessions.json")
    with locked(path):
        sessions = load(path, {})
        before = json.dumps(sessions, sort_keys=True)
        said += settle(config, sessions, now) if tool("tmux") else []  # without tmux nothing can be told about them
        if json.dumps(sessions, sort_keys=True) != before:
            save_sessions(config, sessions)
        said += settle_reopened(config, now) if tool("tmux") else []
        reopened = load(home(config, "reopened.json"), {})    # the links of the sessions gone, the versions kept
        jobfiles.prune(config, [*sessions.values(), *reopened.values()], now)
        if (sessions or reopened) and tool("tmux"):
            keep_timer()
    with locked(home(config, "start")):                   # one start at a time: a cycle's, or Review now's; the
        return said + start_next(prwatch.reread(config), needs, now)   # switches as they are now, not at the check's start


def queue_of(entry):
    """The queue a pass or a queued PR is in: "mine" (a private review of your own PR), else "prs"."""
    return "mine" if entry.get("private") else "prs"


def folder_of(config, record):
    """The folder a running pass works in: its own (own_copy()), else the one it started in (a record from before
    "where": its repo's folder, or pr-watch's clone)."""
    if record.get("copy") or record.get("where"):
        return record.get("copy") or record["where"]
    repo = next((repo for repo in config["repos"] if repo["name"] == record.get("repo")), {})
    return repo.get("folder") or os.path.join(config["state_dir"], "checkouts", str(record.get("repo")))


def slots(config, sessions):
    """The passes that run now: ({queue: how many}, {the folder each works in: "web#77"}, {"web#77", ...}). A queue
    starts another while it has fewer than prwatch.at_once() (each queue apart: a private review never waits for
    someone else's PR, nor the other way round); a folder in use (your repos[].folder, or pr-watch's clone when no
    worktree of it could be made) takes no second pass, and a PR whose pass runs no second one."""
    busy, folders, runs = dict.fromkeys(prwatch.AT_ONCE_QUEUES, 0), {}, set()
    for record in sessions.values():
        if isinstance(record, dict) and not record.get("passEndedAt"):
            busy[queue_of(record)] += 1
            folders[folder_of(config, record)] = f"{record.get('repo')}#{record.get('pr')}"
            runs.add(folders[folder_of(config, record)])
    for name, record in load(home(config, "reopened.json"), {}).items():   # your folder: a reopened session holds it
        if isinstance(record, dict) and channel.holds(config, name, record.get("session")):
            continue                                      # too, but not one that only answers on its channel
        repo = repo_of(config, record) if isinstance(record, dict) else None
        if repo and repo.get("folder") and record.get("where") == repo["folder"]:
            folders.setdefault(repo["folder"], f"{record.get('repo')}#{record.get('pr')}")
    return busy, folders, runs


def start_next(config, needs, now):
    """tick()'s start: the next queued PRs, as many as each queue has free slots. Returns what to log."""
    path, said = home(config, "sessions.json"), []
    failing = load(home(config, "failing.json"), {})
    known, skip = dict(failing), set()
    while True:
        busy, folders, runs = slots(config, load(path, {}))   # again after each start: config too (reread below)
        full = {queue for queue, count in busy.items() if count >= prwatch.at_once(config, queue)}
        picked = take_next(config, needs, now, pick=len(full) < len(busy), skip=skip, said=said, full=full,
                           folders=folders, runs=runs)
        if picked is None:
            break
        repo, entry = picked
        if entry.get("conflict"):                         # it reads only what conflict-start prints: pr-watch's own
            repo = dict(repo, folder="")                  # clone, never your folder
        tag = f"{repo['name']} PR {entry['pr']}"
        try:
            where = checkout(config, repo)                # a first clone or a fetch takes a while: not under the
                                                          # sessions lock (a release or a Stop does not wait)
        except Exception as failure:                      # this repo's folder, clone or fetch: another repo goes on
            skip.add(repo["name"])
            said += not_started(config, failing, repo, entry, failure, now)
            continue
        if prwatch.off_state(config):                     # Shut down during the clone or fetch: it stays in
            break                                         # line, nothing starts
        try:                                              # marked while it waited (a pass that ended just
            line = conflicts.still_due(prwatch.reread(config), repo, entry) if entry.get("conflict") \
                else private_line(config, repo, entry["pr"]) if entry.get("private") \
                else waiting_line(repo, entry["pr"])      # after a check read the marks): no second pass
        except Exception as failure:
            skip.add(repo["name"])
            said += not_started(config, failing, repo, entry, failure, now)
            continue
        started_again(config, failing, repo["name"])
        if line is None:
            queue(config, repo, entry["pr"], None, None, conflict=bool(entry.get("conflict")))
            said.append((f"{tag}: {noun(entry)} not started: " + ("the conflict changed or is gone, or its "
                         "suggestions are off" if entry.get("conflict") else nothing_new(config, repo, entry['pr'], entry)),
                         None))
            continue
        config, now_repo = prwatch.reread(config, repo)   # the clone, the fetch and the check took a while
        if now_repo and entry.get("conflict"):
            now_repo = dict(now_repo, folder="")
        why = switched_off(config, now_repo, entry, prwatch.clock())
        if why is None:                                   # outside the hours or shut down now: it waits
            break
        if why:
            queue(config, repo, entry["pr"], None, None, conflict=bool(entry.get("conflict")))
            said.append((f"{tag}: {noun(entry)} not started: {why}", None))
            continue
        repo = now_repo
        sweep_copies(config, load(path, {}))             # starts take turns (start.lock): none is made meanwhile
        session = str(uuid.uuid4())                       # its folder is named after it
        copy = own_copy(config, repo, entry, where, session)
        if copy is None and where in slots(config, load(path, {}))[1]:   # no worktree: the clone is in use
            skip.add(repo["name"])                        # its PRs wait for it; another repo's start
            continue
        try:
            with locked(path):
                sessions = load(path, {})
                left = sessions.get(session_name(repo["name"], entry["pr"]))   # its older window: start() closes it
                record = start(config, repo, entry, copy or where, now, session)
                if copy:
                    record["copy"] = copy
                sessions[record["name"]] = record
                save_sessions(config, sessions)
                keep_timer()
        except Exception as failure:                      # not logged in, tmux: no PR starts before the next cycle
            drop_copy(config, {"repo": repo["name"], "copy": copy})
            said += not_started(config, failing, repo, entry, failure, now, every=True)
            break
        if (left or {}).get("copy") != copy:              # the same PR's folder: own_copy() made it again
            drop_copy(config, left)
        started_again(config, failing, "")
        queue(config, repo, entry["pr"], None, None, conflict=bool(entry.get("conflict")))   # started: off the queue
        if entry.get("why") == "hours":                   # decided now, so counted now
            prwatch.count_auto(config)
        said.append((f"{tag}: {noun(entry)} started (tmux {record['name']})", None))
    if not load(home(config, "queue.json"), []):
        failing = {}                                      # nothing waits: a failure that comes back is said again
    if failing != known:
        prwatch.write_json(home(config, "failing.json"), failing)
    return said


def switched_off(config, repo, entry, now):
    """The switches read again just before a pass starts (config: config.json as it is now; repo: its entry there,
    or None): "" when it starts; a reason when it leaves the line (automatic review off, its repo's Auto review off
    unless you asked for it with Review now, the repo no longer watched); None when it stays in line (outside the
    working hours unless you asked for it with Review now, Shut down)."""
    if repo is None:
        return "its repo is no longer watched"
    on, why = active(config)
    if not on:
        return why + (off_since(config, "auto_review.enabled") if why == "automatic review is off" else "")
    if not repo.get("auto_review", True) and not entry.get("asked"):
        return f"Auto review is off for {repo['name']}" + off_since(config, f"repos.{repo['name']}.auto_review")
    if prwatch.off_state(config) or (
            not entry.get("asked") and not prwatch.working_hours(config, now.astimezone())["active"]):
        return None
    return ""


def off_since(config, key):
    """" since 17:43": when settings.log last says `key` went off; "" when it does not say."""
    try:
        with open(os.path.join(config["state_dir"], prwatch.SETTINGS_LOG)) as log:
            lines = log.read().splitlines()
    except OSError:
        return ""
    line = next((line for line in reversed(lines) if key in line), "")
    if f"{key}: true → false" not in line:
        return ""
    try:
        return f" since {prwatch.when(line.split(' ', 1)[0], datetime.now(timezone.utc))}"   # the log's own clock
    except ValueError:
        return ""


def not_started(config, failing, repo, entry, failure, now, every=False):
    """A start that failed: the PR stays in line for the next cycle. In errors.log at each try; said once per reason
    (failing[key]; key: the repo's name for its folder, clone or fetch, "" with `every`, a start that fails for every
    PR: not logged in, tmux)."""
    tag, short = f"{repo['name']} PR {entry['pr']}", f"{repo['name']} #{entry['pr']}"
    why, key = prwatch.one_line(failure, 200), "" if every else repo["name"]
    prwatch.report(SOURCE, "error" if every else "warning", start_failure(key, why), detail=f"{tag}: {failure}",
                   fix_hint=start_hint(config, repo, why, every), link=prwatch.pr_url(repo, int(entry["pr"])),
                   state_dir=config["state_dir"], repo=key or None, recovers=True)
    if (failing.get(key) or {}).get("why") == why:
        return []
    failing[key] = {"why": why, "since": stamp(now)}
    return [(f"{tag}: background review not started: {why}; it waits, tried again at each check",
             None if every else f"{short}: review not started: {why}")]   # an error: report() announced it


def start_failure(key, why):
    """The Errors panel's message for a start that failed: of one repo (key: its name), or of every PR (key "")."""
    return f"{key}: background reviews not started: {why}" if key else f"Background reviews not started: {why}"


def start_hint(config, repo, why, every):
    """What to do about a start that failed, for the Errors panel."""
    waits = "The PRs wait and are tried again at each check."
    if every and "not logged in" in why:
        return f"Log Claude Code in: claude auth login in a terminal (⚙ Settings → Re-run setup → Check). {waits}"
    if every and why.startswith("tmux"):
        return f"Check that tmux starts a session: tmux new-session in a terminal says why. {waits}"
    if every:
        return waits
    if repo.get("folder") and not os.path.isdir(repo["folder"]):
        return (f"Set the local folder of {repo['name']} in ⚙ Settings → Repos to your clone of it, or empty it: a "
                f"clone pr-watch keeps is used then. {waits}")
    where = repo.get("folder") or os.path.join(config["state_dir"], "checkouts", repo["name"])
    return f"Check that gh can read {repo['repo']} and that git fetch origin works in {where}. {waits}"


def started_again(config, failing, key):
    """A start that got past what failed before (failing[key]): said no more, marked recovered in errors.log."""
    old = failing.pop(key, None)
    if old:
        mended(config, start_failure(key, old.get("why")), key or None)


# ---------- the Errors panel ----------

def lacking(config):
    """While automatic review and background sessions are on: tmux, Claude Code or the pr-review skill missing is in
    errors.log (the Errors panel), at each cycle; marked recovered once it is there, or the sessions are off."""
    settings = config["auto_review"]
    wanted = settings.get("enabled", True) and settings.get("background", True)
    why = active(config)[1]
    for missing, hint in MISSING.items():
        message = f"Background reviews cannot start: {missing}"
        if wanted and why == missing:
            prwatch.report(SOURCE, "warning", message, fix_hint=hint, state_dir=config["state_dir"], recovers=True)
        else:
            mended(config, message)


def mended(config, message, repo=None):
    """`message` of SOURCE (about `repo`) works again: its record in errors.log marked recovered, when it is open
    (so a cycle in which everything works writes nothing there)."""
    key = prwatch.error_key(SOURCE, prwatch.one_line(prwatch.redact(str(message))), repo)
    if any(record.get("key") == key and not record.get("recoveredAt")
           for record in prwatch.read_errors(config["state_dir"])):
        prwatch.recovered(SOURCE, message, state_dir=config["state_dir"], repo=repo)


def take_next(config, needs, now, pick=True, skip=(), said=None, full=(), folders=(), runs=()):
    """The queue's turn: the PRs that no longer need a pass dropped (all of them while background sessions are off),
    and with `pick` the next one to start, in_order(); not of a queue in `full` (its slots all busy: slots()), not
    of a repo in `skip`, nor of a repo whose own folder (repos[].folder) is in `folders` (a pass works there), nor
    one in `runs` ("web#77": its pass runs; it starts again after it).
    Returns (repo, entry), or None. It
    stays on the queue until it has started. said: gets an actions.log line for each PR dropped because a switch is
    off (automatic review, background sessions, its repo's Auto review)."""
    path = home(config, "queue.json")
    picked, said = None, [] if said is None else said
    with locked(path):
        entries = load(path, [])
        count = len(entries)
        by_name = {repo["name"]: repo for repo in config["repos"]}
        on, why = active(config)                          # off: what waits is dropped (a session you open follows)
        if not on:
            said += [(f"{entry.get('repo')} PR {entry.get('pr')}: background review not started: {why}"
                      f"{off_since(config, 'auto_review.enabled') if why == 'automatic review is off' else ''}", None)
                     for entry in entries]
        entries = [entry for entry in entries if on and entry.get("repo") in by_name   # your own PR's private review
                   and (entry["repo"] not in needs or entry.get("pr") in needs[entry["repo"]] or entry.get("private")
                        or entry.get("conflict"))]   # a conflict pass: the conflict check keeps it (conflicts.py)
        if pick and on:
            claims = prwatch.live_claims(config, now)
            windows = {name for name, record in load(home(config, "sessions.json"), {}).items()   # a review's window
                       if not (isinstance(record, dict) and record.get("conflict"))} \
                | set(load(home(config, "reopened.json"), {}))
            for entry in in_order(entries, config, now):
                if entry["repo"] in skip or queue_of(entry) in full or f"{entry['repo']}#{entry['pr']}" in runs \
                        or (by_name[entry["repo"]].get("folder") in folders and not entry.get("conflict")):
                    continue
                if entry.get("conflict") and (session_name(entry["repo"], entry["pr"]) in windows
                                              or reopened_name(entry["repo"], entry["pr"]) in windows):
                    continue                              # the review's window, open for questions: after it closes
                quiet = prwatch.quiet_until(config, entry)
                if quiet and quiet > now:                 # it waits for its author: a burst of events, one pass
                    continue
                repo = by_name[entry["repo"]]
                decision = start_decision(config, repo, entry, now)
                if decision == "drop":
                    entries.remove(entry)
                    if entry.get("why") == "auto":            # its repo's Auto review is off
                        name = repo["name"]
                        since = off_since(config, f"repos.{name}.auto_review")
                        said.append((f"{name} PR {entry['pr']}: background review not started: Auto review is off "
                                     f"for {name}{since}", None))
                if decision == "start" and (repo["name"], entry["pr"]) not in claims:   # claimed: reviewed by hand
                    picked = (repo, entry)
                    break
        if len(entries) != count:
            prwatch.write_json(path, entries)
    return picked


def in_order(entries, config=None, now=None):
    """The queue's order: the passes on other people's PRs, then your private reviews (My PRs), each queue in its
    own order (each has its own slots: slots()): the ones asked for with Review now first, in the order they were asked for (a tie:
    the one put in line first; a retry only when Go first sent it there), then the ones you placed (the dashboard's
    drag: reorder()) in your order, then the ones that waited auto_review.max_wait or longer (prwatch.overdue), oldest
    first, so smaller ones cannot keep a big one waiting, then smallest first, a retry after its time limit last.
    Without config: no wait counts."""
    def line(group):
        asked = sorted((e for e in group if ahead(e)), key=lambda e: e.get("at") or "")
        asked += sorted((e for e in group if placed(e)), key=lambda e: e["placed"])
        late = {id(e): prwatch.overdue(config, e, now or prwatch.clock()) for e in group} if config else {}
        old = sorted((e for e in group if e not in asked and late.get(id(e))),   # a tie (the hours began): smallest
                     key=lambda e: (late[id(e)], e.get("lines") or 0, e.get("at") or ""))
        return asked + old + sorted((e for e in group if e not in asked and e not in old),
                                    key=lambda e: (bool(e.get("retried")), e.get("lines") or 0, e.get("at") or ""))
    return [e for private in (False, True) for conflict in (False, True)   # conflict passes after the full reviews
            for e in line([e for e in entries if bool(e.get("private")) == private
                           and bool(e.get("conflict")) == conflict])]


def settle(config, sessions, now):
    """Each session's turn: a finished pass stays open for questions, then closes; a pass over its time limit is
    stopped; a session that ended before its pass did is cleaned up; a pass with no claim ASK_MINUTES after its start
    may be waiting for an answer. A record that cannot be read (written by hand) is dropped. A session whose turn
    fails otherwise (a tmux call that hangs) is reported and kept as it is for the next turn, the others' turns
    done. Changes `sessions`; returns what to log."""
    said = []
    for name in sorted(sessions):
        try:
            said += settle_one(config, sessions, name, now)
        except (KeyError, TypeError, ValueError, AttributeError) as failure:
            if isinstance(sessions[name], dict):
                drop_copy(config, sessions[name])
            del sessions[name]
            said.append((f"background session {name}: record dropped, it cannot be read "
                         f"({prwatch.one_line(failure, 80)})", None))
        except Exception as failure:
            prwatch.report(SOURCE, "warning", f"{TURN_FAILED} {name}; it is tried again at the next turn",
                           detail=f"{prwatch.one_line(failure, 200)}\n{traceback.format_exc()}",
                           fix_hint="Nothing to do when it passes; when it stays, send the support bundle.",
                           state_dir=config["state_dir"])
    return said


TURN_FAILED = "A turn failed for background session"


def settle_one(config, sessions, name, now):
    """settle() for one session: what to log."""
    record = sessions[name]
    tag, short = f"{record['repo']} PR {record['pr']}", f"{record['repo']} #{record['pr']}"
    what, private = noun(record), bool(record.get("private"))
    server = server_of(name)
    how = dead(name, server) if server else None         # its command ended; its window kept its screen
    up = server is not None and how is None
    if record.get("passEndedAt"):
        said = []
        if not record.get("told"):
            said.append((f"{tag}: {noun(record)} finished; tmux {name} stays open {record['stay']} min for "
                         "questions", None))
            record["told"] = True
            refused(config, record)
            for message in (DIED, OVER):                  # the passes of this repo work again
                for kind in ("background review", "private review", "conflict pass"):
                    mended(config, message.format(tag=tag, what=kind, limit=record["limit"]), record["repo"])
        if not up or now >= prwatch.parse_stamp(record["passEndedAt"]) + timedelta(minutes=int(record["stay"])) \
                and not channel.holds(config, name, record.get("session")):   # the other side of an open channel stays
            if server:                                    # also a window whose Claude Code has ended
                kill(name)
            refused(config, record)                       # also what it was asked while open for questions
            note = recheck_ended(config, record)
            if note is not None:
                said.append((f"{tag}: background review closed while a recheck ran (tmux {name}){note}", None))
            drop_copy(config, record)
            del sessions[name]
        return said
    if not up:
        screen = last_screen(config, name, server, how)
        if server:
            kill(name)
        running = reads_now(config, record.get("repo"), record.get("pr"), {name: record})   # before its claim goes
        note = end_pass(config, record, "ended")
        refused(config, record)
        drop_copy(config, record)
        del sessions[name]
        died = DIED.format(tag=tag, what=what)
        failed(config, record, "error", died, f"tmux {name}{note}\n{screen}",
               f"{POSTED_NOTHING} A new conflict (main or the PR moved) starts another. Why it ended: in the details."
               if record.get("conflict") else
               f"{POSTED_NOTHING} Review now on its My PRs card starts it again. Why it ended: in the details."
               if private else
               f"{CAME_OFF} Its next event or Review now on its card starts a new pass. Why it ended: in the "
               "details; or run claude in the repo's folder: Claude Code may be logged out, or stop at a question.")
        return [(f"{died} (tmux {name}){note}", None)] \
            + drop_hidden(config, running, record.get("repo"), record.get("pr"))   # an error: report() announced it
    if now >= prwatch.parse_stamp(record["startedAt"]) + timedelta(minutes=int(record["limit"])):
        kill(name)
        running = reads_now(config, record.get("repo"), record.get("pr"), {name: record})   # before its claim goes
        note = end_pass(config, record, "stopped")
        refused(config, record)
        drop_copy(config, record)
        del sessions[name]
        repo = repo_of(config, record)
        again = repo is not None and not record.get("retried")   # once: a second stop there only notifies
        if not again:
            then, more = ("It stopped there twice: Review now on its My PRs card starts a new pass." if private else
                          "It stopped there twice: Review now on its card, or its next event, starts a new pass."), \
                " again, not tried again"
        elif prwatch.interval_of(config):
            then, more = "It is tried once more by itself.", "; it gets one more try"
        else:                                             # Manual: only Check now starts what waits
            then, more = "It is tried once more at the next Check now.", "; one more try at the next Check now"
        if again:
            queue(config, repo, int(record["pr"]), record.get("lines"), "auto", retried=True,
                  asked=bool(record.get("asked")), private=bool(record.get("private")), conflict=record.get("conflict"))
        over = OVER.format(tag=tag, what=what, limit=record["limit"])
        failed(config, record, "warning", over, f"tmux {name}{note}",
               OVER_HINT.format(off=POSTED_NOTHING if private or record.get("conflict") else CAME_OFF, then=then))
        return [(f"{over} (tmux {name}){note}"
                 + ("; queued again, once" if again else "; stopped there twice, not tried again"),
                 f"{short}: review stopped after {record['limit']} min{more}")] \
            + ([] if again else drop_hidden(config, running, record.get("repo"), record.get("pr")))
    held = claims_of(config, record["session"])
    if held and load(held[0], {}).get("head"):            # the head it reviews: a reopened session says so
        record["head"] = load(held[0], {})["head"]
    if record.get("begun") or held:                       # a private pass holds no claim
        record.pop("asking", None)
    elif not record.get("asking") and now >= prwatch.parse_stamp(record["startedAt"]) + timedelta(minutes=ASK_MINUTES):
        record["asking"] = stamp(now)                     # e.g. Claude Code asks whether you trust a new folder
        return [(f"{tag}: {what} may be waiting for your answer; {'not begun' if private else 'no claim'} "
                 f"{ASK_MINUTES} min after its start (tmux {name})", f"{short}: the review may be waiting for your answer")]
    return []


def refused(config, record):
    """The steps Claude Code refused in this session (its don't-ask mode), each in errors.log once: a warning with the
    command, so a gap in allowed_tools() is seen. Read from the session's own log at the end of its pass and when its
    window closes, never while it runs; record["refused"] keeps what was said."""
    path = transcript(record["session"])
    said = record.get("refused") or []
    steps = refused_steps(path) if path else []
    new = [what for what in steps if what not in said]
    if path and not steps:                             # a pass in this repo with no refusal: the old ones close
        prwatch.recovered(SOURCE, f"Background review of {record['repo']} #", state_dir=config["state_dir"],
                          prefix=True, repo=record["repo"])
    if not new:
        return
    record["refused"] = said + new
    repo = repo_of(config, record)
    for what in new:
        prwatch.report(SOURCE, "warning", f"Background review of {record['repo']} #{record['pr']}: a step was refused: "
                       f"{prwatch.one_line(what, 120)}", detail=what, fix_hint=REFUSED_HINT,
                       link=prwatch.pr_url(repo, int(record["pr"])) if repo else None, state_dir=config["state_dir"],
                       repo=record["repo"])


def transcript(session):
    """The log Claude Code keeps of one session, <its config folder>/projects/<folder>/<session id>.jsonl, or None."""
    base = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    found = glob.glob(os.path.join(glob.escape(base), "projects", "*", glob.escape(f"{session}.jsonl")))
    return found[0] if found else None


def refused_steps(path):
    """What Claude Code refused in one session's log, in order, each once: the Bash command, else "<tool> <file>"."""
    asked, found = {}, []
    try:
        with open(path, errors="replace") as log:
            for line in log:
                if '"tool_use"' not in line and '"tool_result"' not in line:
                    continue
                try:
                    content = (json.loads(line).get("message") or {}).get("content")
                except (ValueError, AttributeError):
                    continue
                for block in content if isinstance(content, list) else []:
                    if not isinstance(block, dict):
                        continue
                    given = block.get("input") if isinstance(block.get("input"), dict) else {}
                    if block.get("type") == "tool_use":
                        asked[block.get("id")] = given.get("command") if block.get("name") == "Bash" else \
                            f"{block.get('name')} {given.get('file_path') or given.get('path') or ''}".strip()
                    elif block.get("type") == "tool_result" and DENIED.match(text_of(block.get("content")).strip()):
                        what = asked.get(block.get("tool_use_id"))
                        if what and what not in found:
                            found.append(what)
    except OSError:
        return []
    return found


def text_of(content):
    """A tool result's text: a string, or a list of text blocks."""
    if isinstance(content, list):
        return " ".join(block.get("text") or "" for block in content if isinstance(block, dict))
    return content if isinstance(content, str) else ""


def failed(config, record, severity, message, detail, hint):
    """A pass that ended badly, in errors.log (the Errors panel): marked recovered when a pass of its repo finishes."""
    repo = repo_of(config, record)
    prwatch.report(SOURCE, severity, message, detail=detail, fix_hint=hint, state_dir=config["state_dir"],
                   link=prwatch.pr_url(repo, int(record["pr"])) if repo else None, repo=record["repo"])


def recheck_ended(config, record):
    """A finished pass's window that closed while a pass you asked for there (a recheck) still held a claim: that
    claim released and its lock dismissed, as Stop does, so the PR is not left blocked. None when no recheck ran,
    else end_pass()'s note."""
    if not claims_of(config, record["session"]):
        return None
    return end_pass(config, record, "closed")


def keep_time():
    """`background.py timer`, in tmux session pr-watch-timer: every minute what the end of a cycle does to the
    sessions (settle), also while no cycle runs. When no session is left it closes its own tmux session, under the
    lock, and so ends. A turn that fails is reported with its step and the next turn runs (a session whose turn
    fails, a tmux call that hangs past its 30 s, is kept by settle() for the next): in Manual or after hours
    no check would start the keeper again. A config.json that does not read: its last good settings."""
    beat = float(os.environ.get("PR_WATCH_BEAT") or 60)
    failed_before = True                                  # a keeper before this one may have left its record open
    while True:
        time.sleep(beat)
        step, config = "reading the settings", None
        try:
            try:
                config = prwatch.load()                   # a change in Settings counts from the next turn
            except (ValueError, TypeError, AttributeError):
                config = prwatch.last_good()              # a typo in config.json: the time limits still hold
            path = home(config, "sessions.json")
            if not os.path.isdir(home(config)):           # uninstall --purge
                return
            with locked(path):
                step = "reading the sessions"
                sessions = load(path, {})
                step = "closing the reopened sessions"
                closed = settle_reopened(config, prwatch.clock())
                if not sessions and not load(home(config, "reopened.json"), {}):
                    tell(config, closed)
                    step = "ending itself"
                    prwatch.recovered(SOURCE, TIMER_FAILED, state_dir=config["state_dir"], prefix=True)
                    kill(TIMER)                           # this process ends with it
                    return
                before = json.dumps(sessions, sort_keys=True)
                step = "keeping the sessions' time"
                said = closed + settle(config, sessions, prwatch.clock())
                if json.dumps(sessions, sort_keys=True) != before:
                    step = "writing the sessions"
                    save_sessions(config, sessions)
            step = "saying what it did"
            tell(config, said)
            if failed_before:
                prwatch.recovered(SOURCE, TIMER_FAILED, state_dir=config["state_dir"], prefix=True)
                failed_before = False
        except Exception as failure:
            failed_before = True
            prwatch.report(SOURCE, "warning", f"{TIMER_FAILED} while {step}; it goes on",
                           detail=f"{prwatch.one_line(failure, 200)}\n{traceback.format_exc()}",
                           fix_hint="Nothing to do when it passes; when it stays, send the support bundle.",
                           state_dir=(config or {}).get("state_dir"), recovers=True)


TIMER_FAILED = "The review timer's turn failed"


def revive_timer(config):
    """The dashboard's health check: a time keeper missing (or ended in its window) while sessions are left is
    started again, and that is said in actions.log and errors.log. Returns the line said, or None."""
    left = lambda: load(home(config, "sessions.json"), {}) or load(home(config, "reopened.json"), {})   # noqa: E731
    if not os.path.isdir(home(config)) or not tool("tmux") or not left():
        return None
    if server_of(TIMER) == SERVER and dead(TIMER) is None:  # the usual answer, without waiting for a turn's lock
        return None
    path = home(config, "sessions.json")
    with locked(path):                                    # the keeper ends under it: never seen just before it ends
        if not left():
            return None
        where = server_of(TIMER)
        if where == SERVER and dead(TIMER) is None:
            return None
        if where == SERVER:
            kill(TIMER)                                   # its window outlived it
        keep_timer()
    line = "background review timer was not running while sessions were open: the health check started it again"
    prwatch.log_action(config["state_dir"], line)
    prwatch.report(SOURCE, "warning", "The review timer had stopped while review sessions were open; the health "
                   "check started it again", fix_hint="Nothing to do; when it comes back, send the support bundle.",
                   state_dir=config["state_dir"])
    return line


def tell(config, said):
    """What tick() or settle() said: each line in actions.log, each note a notification (a click opens the PR). What
    failed is in errors.log already (prwatch.report, where it was found), and an error there was announced by
    report() itself: its line has no note, so it is not said twice."""
    quiet = not prwatch.notifications_on(config) or prwatch.after_hours(config)   # none outside the working hours
    for line, note in said:
        prwatch.log_action(config["state_dir"], line)
        found = prwatch.PR_LINE.match(line)
        if note and found and not quiet:
            repo = next((entry for entry in config["repos"] if entry["name"] == found.group("name")), None)
            prwatch.notify(config, note, url=prwatch.pr_url(repo, int(found.group("number"))) if repo else None,
                           group=f"{found.group('name')}#{found.group('number')}", subtitle="Background review")


# ---------- a closed session, opened again (Open terminal on a card whose window closed) ----------
# Each pass's session is kept per PR in past.json (its Claude Code session id, its folder, the head it read), the last
# PAST_KEPT of each. Open terminal on a PR whose window has closed starts its latest one again, `claude --resume <id>`
# in its own folder (a pass's worktree made again at the reviewed head), with the list and the hook it had, in tmux
# pr-watch-<repo>-<PR>-reopened (reopened.json). It closes stay_open_minutes after its last input. A newer pass is
# always a new session: the hook refuses any change from an older one (newer_refusal()).

PAST_KEPT = 5
PAST_KEYS = ("session", "name", "repo", "pr", "where", "copy", "private", "head", "startedAt", "passEndedAt")
REOPENED = "-reopened"


class Nothing(RuntimeError):
    """Nothing to reopen: the message says why, for the card."""


def save_sessions(config, sessions):
    """sessions.json, and each record into past.json (what a reopen needs once its window has closed)."""
    prwatch.write_json(home(config, "sessions.json"), sessions)
    path = home(config, "past.json")
    with locked(path):
        past = load(path, {})
        before = json.dumps(past, sort_keys=True)
        for record in sessions.values():
            if not isinstance(record, dict) or not record.get("session") or not record.get("repo") \
                    or record.get("conflict"):            # a conflict pass: Reopen stays on the PR's review
                continue
            key = f"{record['repo']}#{record['pr']}"
            kept = [old for old in past.get(key, []) if isinstance(old, dict)]
            old = next((old for old in kept if old.get("session") == record["session"]), {})
            kept = [other for other in kept if other is not old] + [dict(old, **{
                field: record[field] for field in PAST_KEYS if record.get(field) is not None})]
            past[key] = sorted(kept, key=lambda one: one.get("startedAt") or "")[-PAST_KEPT:]
        if json.dumps(past, sort_keys=True) != before:
            prwatch.write_json(path, past)


def latest(config, repo_name, number):
    """The PR's latest pass's session (past.json), or None."""
    kept = load(home(config, "past.json"), {}).get(f"{repo_name}#{int(number)}") or []
    return kept[-1] if kept and isinstance(kept[-1], dict) else None


def reopened_name(repo_name, number):
    return session_name(repo_name, number) + REOPENED


def held_copies(config):
    """The pass folders reopened sessions work in: no sweep or close of their pass removes them."""
    return {record.get("copy") for record in load(home(config, "reopened.json"), {}).values()
            if isinstance(record, dict) and record.get("copy")}


def reopenable(config, record):
    """Why `record` (latest()) cannot be opened again, "" when it can."""
    if not record or not record.get("session"):
        return "no review session of this PR was recorded"
    if not transcript(record["session"]):
        return "Claude Code no longer has its session"
    if record.get("copy"):
        if not os.path.isdir(record["copy"]) \
                and not os.path.isdir(os.path.join(config["state_dir"], "checkouts", record["repo"], ".git")):
            return "its folder cannot be made again: pr-watch's copy of the repo is gone"
    elif not record.get("where") or not os.path.isdir(record["where"]):
        return f"its folder {record.get('where') or '(none recorded)'} is gone"
    return ""


def remake_copy(config, record):
    """A pass's own folder, removed when its window closed, added again at the same path and the head it reviewed
    (fetched when the clone lacks it; else at the clone's commit, as the pass's own began): Claude Code finds a
    session by its folder. True when it is there."""
    clone, path = os.path.join(config["state_dir"], "checkouts", record["repo"]), record["copy"]
    if os.path.isdir(path):
        return True

    def git(*args):
        try:
            return subprocess.run(["git", "-C", clone, *args], capture_output=True, text=True, timeout=120).returncode == 0
        except (OSError, subprocess.TimeoutExpired):
            return False
    git("worktree", "prune")
    head = record.get("head") or "HEAD"
    made = git("worktree", "add", "--quiet", "--detach", path, head) \
        or (head != "HEAD" and git("fetch", "--quiet", "origin", head)
            and git("worktree", "add", "--quiet", "--detach", path, head)) \
        or (head != "HEAD" and git("worktree", "add", "--quiet", "--detach", path, "HEAD"))   # as its pass began
    if not made:
        shutil.rmtree(path, ignore_errors=True)
        return False
    trust(config, path)
    return True


def reopen(config, repo_name, number, now=None, first=None):
    """Open terminal on a PR whose pass's window has closed: its latest session started again, `claude --resume
    <id>` in its own folder, with the allowed list and the hook it had, in tmux reopened_name(). One already open of
    that session is used as it is; one of an older session (a newer pass ran since) is closed once the latest can
    start. Its record goes into reopened.json first (pending), so no start or sweep removes the folder it makes again;
    a fetch for that folder holds no lock. first: its first message (Open channel's join line). A session an open
    channel has as its other side (join_channel(), also a new one) is used as it is. Returns the tmux name; raises
    Nothing saying why not."""
    now, name = now or prwatch.clock(), reopened_name(repo_name, number)
    path = home(config, "reopened.json")
    record = latest(config, repo_name, number)
    live = load(home(config, "sessions.json"), {}).get(session_name(repo_name, number))
    if isinstance(live, dict) and alive(session_name(repo_name, number)):
        raise Nothing("its review session runs now: Open terminal opens it")
    with locked(path):
        records = load(path, {})
        older = records.get(name) if isinstance(records.get(name), dict) else None
        if older and not older.get("pending") and alive(name) \
                and (record and older.get("session") == record.get("session")
                     or channel.holds(config, name, older.get("session"))):
            records[name]["lastInput"] = stamp(now)
            prwatch.write_json(path, records)
            return name
        if older and older.get("pending"):
            raise Nothing("it is being reopened already")
    if older and record and older.get("session") == record.get("session"):
        close_reopened(config, name)                      # its window ended: made again below
        older = None
    why = reopenable(config, record)
    repo = repo_of(config, record) if record else None
    claude = tool("claude")
    if not why and repo is None:
        why = "its repo is no longer watched"
    if not why and not (claude and tool("tmux")):
        why = "tmux or Claude Code is not installed"
    if why:
        raise Nothing(why)
    fields = {field: record[field] for field in PAST_KEYS if record.get(field) is not None}
    key = name + ".next"                                  # held while it is made: no sweep removes its folder
    with locked(path):
        records = load(path, {})
        records[key] = dict(fields, pending=True, openedAt=stamp(now))
        prwatch.write_json(path, records)
    try:
        if record.get("copy") and not remake_copy(config, record):
            raise Nothing("its folder cannot be made again (git worktree add failed)")
        if older:                                         # an older session: closed once the latest can start
            close_reopened(config, name)
        if server_of(name):
            kill(name)
        own = home(config, record.get("name") or session_name(repo_name, number))
        os.makedirs(own, exist_ok=True)
        private, here = bool(record.get("private")), jobfiles.link(config, record["session"])   # the version now
        tools = selfreview.allowed_tools(config, repo["name"], spelled, here) if private else allowed_tools(config, own, here)
        done = tmux("new-session", "-d", "-s", name, "-c", record["where"], "-e", f"PR_WATCH_BACKGROUND={name}",
                    "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}", "-e", f"PATH={pane_path(claude)}",
                    "-e", NO_BYTECODE, claude, *([first] if first else []), "--resume", record["session"],
                    "--permission-mode", "dontAsk",
                    "--settings", hook_settings(here), *chosen(config), "--allowedTools", *tools,
                    *(["--disallowedTools", *selfreview.denied_tools()] if private else []))
        if done.returncode != 0:
            raise Nothing("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    except BaseException:
        with locked(path):
            records = load(path, {})
            records.pop(key, None)
            prwatch.write_json(path, records)
        drop_copy(config, record)                         # made again for nothing (none holds it now)
        raise
    with locked(path):
        records = load(path, {})
        records.pop(key, None)
        records[name] = dict(fields, tmux=name, openedAt=stamp(now), lastInput=stamp(now))
        prwatch.write_json(path, records)
    with locked(home(config, "sessions.json")):
        keep_timer()                                      # it closes the reopened window in time
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: review session {record['session'][:8]} "
                       f"reopened with its memory (tmux {name})")
    return name


def close_reopened(config, name):
    """Closes one reopened session now (Close on its card, or a newer session reopened in its place). True when
    there was one."""
    path = home(config, "reopened.json")
    with locked(path):
        records = load(path, {})
        record = records.pop(name, None)
        if record is not None:
            prwatch.write_json(path, records)
    if record is None:
        return False
    kill(name)
    drop_copy(config, record, reopened=True)
    return True


def touched(config, name, now=None):
    """Input in a reopened session's terminal: its close counts from now."""
    path = home(config, "reopened.json")
    if not os.path.exists(path):
        return
    with locked(path):
        records = load(path, {})
        if name in records:
            records[name]["lastInput"] = stamp(now or prwatch.clock())
            prwatch.write_json(path, records)


def settle_reopened(config, now):
    """Closes each reopened session stay_open_minutes after its last input (never while an open channel has it as its
    other side), or once Claude Code in it ended, and removes its folder; the channels' turn first
    (settle_channels()). Returns what to log."""
    path, said = home(config, "reopened.json"), settle_channels(config, now)
    if not os.path.exists(path):
        return said
    stay = minutes(config, "stay_open_minutes") or prwatch.AUTO_DEFAULTS["stay_open_minutes"]   # 0: you opened it
    with locked(path):
        records = load(path, {})
        for name, record in sorted(records.items()):
            if isinstance(record, dict) and record.get("pending"):   # being made (reopen()): its folder stays
                try:
                    if now < prwatch.parse_stamp(record["openedAt"]) + timedelta(minutes=10):
                        continue
                except (KeyError, TypeError, ValueError, AttributeError):
                    pass
                del records[name]                         # one whose reopen died halfway
                prwatch.write_json(path, records)
                continue
            try:
                last = prwatch.parse_stamp(record.get("lastInput") or record["openedAt"])
            except (KeyError, TypeError, ValueError, AttributeError):
                last = None
            if (channel.holds(config, name, record.get("session")) or last and now < last + timedelta(minutes=stay)) \
                    and alive(name):
                continue                                  # the other side of an open channel stays
            if server_of(name):
                kill(name)
            del records[name]
            prwatch.write_json(path, records)
            drop_copy(config, record, reopened=True)
            said.append((f"{record.get('repo')} PR {record.get('pr')}: reopened review session closed (tmux {name})",
                         None))
    return said


def end_reopened(config):
    """Closes every reopened session now (`end-all`: the app's Quit, the uninstall)."""
    path = home(config, "reopened.json")
    if not os.path.exists(path):
        return []
    with locked(path):
        records = load(path, {})
        prwatch.write_json(path, {})
    for name, record in sorted(records.items()):
        kill(name)
        drop_copy(config, record, reopened=True)
    return [f"{record.get('repo')} #{record.get('pr')}: reopened session closed" for record in records.values()]


# ---------- Open channel on a My PRs card: the review joins as the other side (bin/channel.py) ----------

JOIN = ("{line} · You are the review of {repo} #{pr}: answer questions about your findings and what was done about "
        "them; change nothing in the repo. Watch the channel with Monitor running: {watch} {file}")
FRESH = (" · Your findings are in {record}; read the PR with gh pr view {pr} and gh pr diff {pr}. This is a new session: "
         "the review's own could not be opened again ({why}).")


def join_text(config, record):
    """What the review's session gets: the join line with its alias, who it is, and its watch (channel.py watch, on
    its list)."""
    watch = " ".join(spelled(os.path.join(HERE, "channel.py"))[:1])
    return JOIN.format(line=channel.join_line(record["name"], channel.ALIAS), repo=record["repo"], pr=record["pr"],
                       watch=f"{watch} watch", file=shlex.quote(record["file"]))


def type_into(name, text):
    """Types one line into a tmux session and sends it. True when tmux took it."""
    return tmux("send-keys", "-t", f"={name}:", "-l", text).returncode == 0 \
        and tmux("send-keys", "-t", f"={name}:", "Enter").returncode == 0


def join_channel(config, repo_name, number, now=None):
    """The review of a PR joins its channel (channel.open_channel()) as its other side: typed into its session while
    its window is open (a pass's, or a reopened one), else its latest session reopened with its memory (reopen(),
    the join as its first message), else a new session with the review's record and the PR's diff. Records who
    joined on the channel (and its session id: a new pass in that tmux name is not it); returns (how, tmux, why,
    session): how "open session", "reopened", "fresh" or None (why)."""
    record = channel.opened(config, repo_name, number)
    if not record or record.get("closing"):
        return None, None, "the channel is closed"
    text = join_text(config, record)
    for name in (session_name(repo_name, number), reopened_name(repo_name, number)):
        live = load(home(config, "sessions.json"), {}).get(name) if name == session_name(repo_name, number) \
            else load(home(config, "reopened.json"), {}).get(name)
        if isinstance(live, dict) and not live.get("pending") and alive(name):
            if name == session_name(repo_name, number) and not live.get("passEndedAt"):
                how = (None, None, "its review runs now")
            elif type_into(name, text):
                how = ("open session", name, None, live.get("session"))
            else:
                how = (None, None, "tmux did not take the join line")
            how += (None,) * (4 - len(how))
            channel.joined(config, repo_name, number, *how)
            return how
    try:
        name = reopen(config, repo_name, number, now, first=text)
        how = ("reopened", name, None, session_at(config, name))
    except Nothing as why:
        try:
            name = fresh_session(config, repo_name, number, text + FRESH.format(
                record=shlex.quote(selfreview.record_path(config, repo_name, number)), pr=int(number), why=why), now)
            how = ("fresh", name, str(why), session_at(config, name))
        except Exception as failure:
            how = (None, None, f"{why}; a new session did not start either: {prwatch.one_line(failure, 200)}")
    except Exception as failure:
        how = (None, None, f"its session did not reopen: {prwatch.one_line(failure, 200)}")
    how += (None,) * (4 - len(how))
    channel.joined(config, repo_name, number, *how)
    return how


def session_at(config, name):
    """The Claude Code session id of the review session in tmux `name` (sessions.json, else reopened.json), or None."""
    for kept in ("sessions.json", "reopened.json"):
        record = load(home(config, kept), {}).get(name)
        if isinstance(record, dict) and record.get("session"):
            return record["session"]
    return None


def fresh_session(config, repo_name, number, prompt, now=None):
    """A new session for a channel when the review's own cannot be opened again: in the repo's folder (yours, or
    pr-watch's copy), with a private review's list, as reopened_name() (reopened.json, fresh): it closes as a
    reopened one does. Returns its tmux name; raises RuntimeError saying why not."""
    now, name = now or prwatch.clock(), reopened_name(repo_name, number)
    repo, claude = next((entry for entry in config["repos"] if entry["name"] == repo_name), None), tool("claude")
    if repo is None:
        raise RuntimeError("its repo is no longer watched")
    if not (claude and tool("tmux")):
        raise RuntimeError("tmux or Claude Code is not installed")
    where = checkout(config, repo)
    if server_of(name):
        close_reopened(config, name) or kill(name)
    session = str(uuid.uuid4())
    here = jobfiles.link(config, session)
    done = tmux("new-session", "-d", "-s", name, "-c", where, "-e", f"PR_WATCH_BACKGROUND={name}",
                "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}", "-e", f"PATH={pane_path(claude)}", "-e", NO_BYTECODE,
                claude, prompt, "--session-id", session, "--name", f"review {repo_name} #{int(number)} · channel",
                "--permission-mode", "dontAsk", "--settings", hook_settings(here), *chosen(config),
                "--allowedTools", *selfreview.allowed_tools(config, repo_name, spelled, here),
                "--disallowedTools", *selfreview.denied_tools())
    if done.returncode != 0:
        raise RuntimeError("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    path = home(config, "reopened.json")
    with locked(path):
        records = load(path, {})
        records[name] = {"session": session, "name": session_name(repo_name, number), "repo": repo_name,
                         "pr": int(number), "where": where, "private": True, "fresh": True, "tmux": name,
                         "openedAt": stamp(now), "lastInput": stamp(now)}
        prwatch.write_json(path, records)
    with locked(home(config, "sessions.json")):
        keep_timer()
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: a new review session joined its channel "
                                            f"(tmux {name})")
    return name


def settle_channels(config, now, gone=()):
    """The channels' turn (channel.due()): a quiet one or one whose PR is gone (gone: "<repo>#<PR>" keys) is closed,
    and a closed one's session closes with it (a pass's window: at its next turn, its time to stay being over).
    Returns what to log."""
    said = []
    try:
        removed = channel.due(config, now, gone)
    except Exception as failure:                          # a channel must never stop the sessions' turn
        prwatch.report(SOURCE, "warning", f"The channels' turn failed: {prwatch.one_line(failure, 200)}",
                       detail=traceback.format_exc(), state_dir=config["state_dir"])
        return said
    for record in removed:
        tmux_name = record.get("tmux") or ""
        if tmux_name.endswith(REOPENED) and close_reopened(config, tmux_name):
            said.append((f"{record['repo']} PR {record['pr']}: its channel {record['name']} closed, and the review "
                         f"session that answered on it (tmux {tmux_name})", None))
    return said


def channel_write(config, call):
    """True for an edit of a channel file Open channel wrote (<state_dir>/channels/CHANNEL-REVIEW-*.md): a session
    answering on its channel changes nothing of the PR, so a newer review never refuses it."""
    if not isinstance(call, dict) or call.get("tool_name") not in EDITS or not isinstance(call.get("tool_input"), dict):
        return False
    path = os.path.realpath(str(call["tool_input"].get("file_path") or ""))
    return os.path.dirname(path) == os.path.realpath(channel.folder(config)) \
        and re.fullmatch(r"CHANNEL-REVIEW-[^/]+\.md", os.path.basename(path)) is not None


def reopened_of(config, repo_name, number):
    """The reopened session of this PR that runs, or None."""
    record = load(home(config, "reopened.json"), {}).get(reopened_name(repo_name, number))
    return record if isinstance(record, dict) and alive(reopened_name(repo_name, number)) else None


READ_GIT = {"log", "show", "diff", "status", "blame", "rev-parse", "ls-files", "ls-tree", "grep", "cat-file",
            "range-diff", "merge-base", "describe", "shortlog", "rev-list", "name-rev", "reflog", "fetch", "help",
            "version", "for-each-ref", "show-ref", "whatchanged", "diff-tree", "diff-files", "diff-index"}
EDITS = ("Edit", "Write", "MultiEdit", "NotebookEdit")
GH_READS, GH_READ_VERBS = {"auth", "search", "help", "version", "browse"}, {"view", "diff", "checks", "list", "status"}


def changes(call):
    """True for a tool call that changes something: Edit and Write, a gh call that posts or edits (gh api with
    fields, gh pr review, comment, edit, …), a git command other than reading, rm, and pr-watch's own write steps
    (watch-prs.py, review-status.py). Reading stays allowed."""
    if not isinstance(call, dict):
        return False
    if call.get("tool_name") in EDITS:
        return True
    if call.get("tool_name") != "Bash" or not isinstance(call.get("tool_input"), dict):
        return False
    command = str(call["tool_input"].get("command") or "")
    try:
        words = shlex.split(command)
    except ValueError:
        words = command.split()
    if not words:
        return False
    first = os.path.basename(words[0])
    if first in ("rm", "watch-prs.py", "review-status.py", "mv", "cp", "tee", "touch", "mkdir"):
        return True
    if first == "gh":                                     # gh api: only one that posts; gh pr review, comment, …
        if words[1:2] == ["api"]:
            return bool(prwatch.gh_writes(command) or re.search(r"--method[\s=]+(?:POST|PATCH|PUT|DELETE)\b", command, re.I))
        return not (words[1:2] and words[1] in GH_READS or words[2:3] and words[2] in GH_READ_VERBS)
    if first == "git":
        rest = words[1:]
        while rest and rest[0].startswith("-"):           # -C <folder>, -c <key=value>, --no-pager
            rest = rest[2:] if rest[0] in ("-C", "-c") else rest[1:]
        return bool(rest) and rest[0] not in READ_GIT
    return False


def newer_refusal(config, session, tmux_name=None):
    """The hook's answer to a change from a reopened session (reopened.json, by its tmux name or its session id) while
    a newer review of its PR runs, is queued or ran since: what to say, "" when none. A pass's own session, also in
    its window open for questions, is never refused: it is the newest of its PR until it closes."""
    reopened = [record for key, record in load(home(config, "reopened.json"), {}).items() if isinstance(record, dict)
                and (key == tmux_name or (session and record.get("session") == session))]
    if not reopened:
        return ""
    mine = reopened[0]
    key = (mine.get("repo"), str(mine.get("pr")))
    newer = None
    for record in load(home(config, "sessions.json"), {}).values():
        if isinstance(record, dict) and (record.get("repo"), str(record.get("pr"))) == key \
                and record.get("session") != mine.get("session") and not record.get("conflict"):
            newer = (record.get("head"), record.get("startedAt"), "is running since")
    if newer is None:
        waiting = [entry for entry in load(home(config, "queue.json"), [])
                   if isinstance(entry, dict) and (entry.get("repo"), str(entry.get("pr"))) == key
                   and not entry.get("conflict")]
        if waiting:
            newer = (waiting[0].get("head"), waiting[0].get("at"), "is queued since")
    if newer is None:
        last = latest(config, mine.get("repo"), mine.get("pr")) if str(mine.get("pr")).isdigit() else None
        if last and last.get("session") != mine.get("session"):
            newer = (last.get("head"), last.get("passEndedAt") or last.get("startedAt"), "ran at")
    if newer is None:
        return ""
    head, since, how = newer
    try:
        since = f" {how} {prwatch.when(since)}" if since else f" {how.rsplit(' ', 1)[0]}"
    except (TypeError, ValueError):
        since = f" {how.rsplit(' ', 1)[0]}"
    old = (mine.get("head") or "")[:7] or "an older head"
    return (f"A newer review of this PR{f' ({head[:7]})' if head else ''}{since}. This session is about {old}: "
            "nothing it changes now. Close this terminal and reopen it to get the new one.")


def note_of(record, head_now, pushes):
    """The terminal's top line for a session: "Review of 1a2b3c4 · the PR is now at 5d6e7f8 (2 pushes since)" when
    the PR moved since, "Review of 1a2b3c4" when not, "" when its head is not known."""
    head = (record or {}).get("head") or ""
    if not head:
        return ""
    if not head_now or head_now.startswith(head[:7]) or head.startswith(head_now[:7]):
        return f"Review of {head[:7]}"
    count = f" ({pushes} push{'es' if pushes != 1 else ''} since)" if pushes else ""
    return f"Review of {head[:7]} · the PR is now at {head_now[:7]}{count}"


# ---------- Stop and Close ----------

def end(config, repo_name, number, by="the dashboard"):
    """Stop (a running pass: its session closed, its claim released, its lock dismissed) or End session (a finished
    pass: its window closed now; a recheck running there is ended as by Stop). Returns (ok, message)."""
    name, path = session_name(repo_name, number), home(config, "sessions.json")
    with locked(path):
        sessions = load(path, {})
        record = sessions.pop(name, None)
        if record is None:
            if close_reopened(config, reopened_name(repo_name, number)):
                return True, f"{repo_name} #{number}: reopened session closed"
            return False, f"{repo_name} #{number}: no background session"
        kill(name)
        save_sessions(config, sessions)
    refused(config, record)
    drop_copy(config, record)
    if record.get("passEndedAt"):
        note = recheck_ended(config, record)
        if note is None:
            return True, f"{repo_name} #{number}: session closed"
        prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: background review closed from {by} while a "
                           f"recheck ran (tmux {name}){note}")
        return True, f"{repo_name} #{number}: session closed, its recheck stopped" + note
    running = reads_now(config, repo_name, number, {name: record})   # before its claim goes
    note = end_pass(config, record, "stopped")
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {noun(record)} stopped from {by}{note}")
    for line, _ in drop_hidden(config, running, repo_name, number):
        prwatch.log_action(config["state_dir"], line)
    return True, f"{repo_name} #{number}: review stopped" + note


# ---------- Review now ----------

def review_now(config, repo, number, by="the dashboard", turn=None):
    """Review now (a card's button, `pr-watch-ctl.sh review-now`): one PR put in line for a background pass, ahead of
    the PRs that only came in (several asks in press order), decided as its event would be but at any hour: one
    with something new since its last pass (`watch-prs.py check` on that PR; none: it answers at once and queues
    nothing), then within the size and daily limits (counted then). The
    working hours never hold it: you pressed it, so it starts now; one of its events that waits for them is taken
    into the ask. Returns (ok, message,
    start): start is True when its queue has a free slot, no start runs and the watcher is not shut down, so the
    caller runs start_now() instead of leaving the start to the next check. turn: the dashboard's, entered to put the PR in line: presses
    read GitHub side by side, then go in line in the order they came in. A PR in line already and not asked for (Go
    first on its card) is sent to the front: asked for from now, as a press, and said "moved to the front"."""
    turn = turn or contextlib.nullcontext()
    short = f"{repo['name']} #{number}"
    first = "the first check" if prwatch.interval_of(config) else "the first Check now"   # Manual: only Check now
    on, why = active(config)
    if not on:
        return False, f"{short}: background reviews are off ({why})", False
    found, key = listing(config), f"{repo['name']}#{number}"
    if (found["sessions"].get(key) or {}).get("phase") == "reviewing":
        return False, f"{short}: its review runs already", False
    hours = prwatch.working_hours(config, prwatch.clock().astimezone())["active"]
    if ahead(found["queue"].get(key)):
        return True, f"{short} is queued already", False
    claim = prwatch.live_claims(config).get((repo["name"], number))
    if claim:
        return False, f"{short}: session {str(claim.get('session'))[:8]} reviews it now", False
    def hurried(waiting):
        # in line and counted: Go first sends it to the front; one waiting for its author: Review now does not
        # wait (one that waits for the hours is decided below, as a new ask, and counted then)
        if in_line(waiting, hours):
            hurry(config, repo, number, front=True)
            prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: background review sent to the "
                                                    f"front from {by}")
            return (True, *fronted(next_start(config, key, short, first), short))
        hurry(config, repo, number)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: background review asked for from {by}")
        return (True, *next_start(config, key, short, first))
    if (found["queue"].get(key) or {}).get("why") == "auto":
        with turn:
            waiting = listing(config)["queue"].get(key)   # pressed twice: the first press moved it already
            if ahead(waiting):
                return True, f"{short} is queued already", False
            if waiting and waiting.get("why") == "auto":
                return hurried(waiting)
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "state,isDraft,author",
                    timeout=60)
    if pr["state"] != "OPEN" or pr["isDraft"] or pr["author"]["login"] == repo["me"]:
        what = pr["state"].lower() if pr["state"] != "OPEN" else "a draft" if pr["isDraft"] else "your own PR"
        return False, f"{short} is {what}: no review", False
    settings = prwatch.pr_settings(config, repo, pr["author"]["login"])
    if settings["review_level"] == "none":
        return False, f"{short} is Not reviewed ({settings['why']['review_level']}, ⚙ Settings → Rules): no review", False
    line = waiting_line(repo, number)                     # e.g. a card still in Your turn after its pass
    if line is None:
        head = (load(prwatch.review_state_file(config, repo), {}).get(str(number)) or {}).get("head")
        return False, f"{short}: nothing new since the last pass" + (f" at {head[:7]}" if head else ""), False
    lines = prwatch.lines_in(line)
    with turn:                                            # the daily limit, and the line, one press at a time
        waiting = listing(config)["queue"].get(key)       # put in line meanwhile: the same card on two pages, a push
        if ahead(waiting):
            return True, f"{short} is queued already", False
        if waiting and waiting.get("why") == "auto":
            return hurried(waiting)
        auto, text = prwatch.review_decision(config, dict(repo, auto_review=True), lines, hours=False)   # you asked:
        if not auto:                                                                    # its repo's switch does not count
            return False, f"{short}: no review: {why_not(config, repo, lines, text)}", False
        queue(config, repo, number, lines, "auto", asked=True)
        prwatch.count_auto(config)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: background review asked for from {by}")
        return (True, *next_start(config, key, short, first))


def reviewed_at(config, repo, number, pr):
    """The head of the last private review of this PR when it is the PR's head and of its title and description as
    they are (gh's headRefOid, title, body), else None."""
    record = selfreview.read(config, repo["name"], number)
    return record["head"] if selfreview.current(record, pr["headRefOid"], selfreview.text_hash(pr)) else None


def review_mine(config, repo, number, by="the dashboard", turn=None):
    """Review now on the My PRs page (`pr-watch-ctl.sh review-mine`): a private review of your own PR put in line
    (bin/selfreview.py: nothing goes to GitHub), as Review now puts another's: ahead of your PRs that only came
    in, in the My PRs queue (its own slots: slots()), a head not reviewed in private yet, within the size and
    daily limits (counted then); the working hours never hold it. One in line already and not asked for (Go first on
    its card) is sent to the front of your private reviews. Returns (ok, message, start), as review_now()."""
    turn = turn or contextlib.nullcontext()
    short = f"{repo['name']} #{number}"
    first = "the first check" if prwatch.interval_of(config) else "the first Check now"
    on, why = active(config)
    if not on:
        return False, f"{short}: private reviews run in the background, and those are off ({why})", False
    found, key = listing(config), f"{repo['name']}#{number}"
    if (found["sessions"].get(key) or {}).get("phase") == "reviewing":
        return False, f"{short}: its review runs already", False
    hours = prwatch.working_hours(config, prwatch.clock().astimezone())["active"]
    if ahead(found["queue"].get(key)):
        return True, f"{short} is queued already", False
    if in_line(found["queue"].get(key), hours):           # Go first: in line already, sent to the front
        with turn:
            waiting = listing(config)["queue"].get(key)
            if ahead(waiting):
                return True, f"{short} is queued already", False
            if in_line(waiting, hours):
                hurry(config, repo, number, front=True)
                prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review sent to the "
                                                        f"front from {by}")
                return (True, *fronted(next_start(config, key, short, first), short))
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "state,author,headRefOid,title,body,additions,deletions", timeout=60)
    if pr["state"] != "OPEN" or (pr.get("author") or {}).get("login") != repo["me"]:
        what = pr["state"].lower() if pr["state"] != "OPEN" else "not yours"
        return False, f"{short} is {what}: no private review", False
    done = reviewed_at(config, repo, number, pr)
    if done:
        return False, (f"{short}: already reviewed at {done[:7]}; a new push or an edit of its description gets a "
                       "new review"), False
    lines = pr["additions"] + pr["deletions"]
    with turn:                                            # the daily limit, and the line, one press at a time
        waiting = listing(config)["queue"].get(key)
        if waiting and (in_line(waiting, hours) or waiting.get("why") == "auto"):
            hurry(config, repo, number)
            return (True, *next_start(config, key, short, first))
        auto, text = prwatch.review_decision(config, dict(repo, auto_review=True), lines, hours=False)
        if not auto:
            return False, f"{short}: no review: {why_not(config, repo, lines, text)}", False
        queue(config, repo, number, lines, "auto", asked=True, private=True)
        prwatch.count_auto(config)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review asked for from {by}")
        return (True, *next_start(config, key, short, first))


def pushed_mine(config, repo, number, head, lines, text=None):
    """The watcher saw `head` on a PR of yours: one never reviewed in private (a new PR, or one open before), one
    reviewed before at another head (a push) or with another title or description (`text`, selfreview.text_hash(): an
    edit, taken as a push) goes in line (with automatic review on), decided as an event: the
    working hours, the size and daily limits, its repo's Auto review, counted when it is decided "auto". Once per
    head; one never reviewed whose private review runs or was asked for (Review now) is left as it is, one in line
    already takes the new head as a push. Returns what to log."""
    if not active(config)[0]:
        return []
    what = selfreview.news(config, repo, number, head, text)
    if not what:
        return []
    key, tag = f"{repo['name']}#{number}", f"{repo['name']} PR {number}"
    event = "title or description edited" if what == "edited" else f"pushed {head[:7]}"
    if what == "new":
        found = listing(config)
        waiting = found["queue"].get(key)
        if (waiting or {}).get("asked") or (found["sessions"].get(key) or {}).get("phase") == "reviewing":
            return []
        event = event if waiting else "new PR"
    read = already_read(reads_now(config, repo["name"], number), head, text)   # kept, never shown (shown()): it
    auto, words = prwatch.review_decision(config, repo, lines)                 # runs only if that pass records nothing
    if auto:
        prwatch.count_auto(config)
        said = queue(config, repo, number, lines, "auto", private=True, pushed=True, head=head, text=text)
        return [(f"{tag}: {event}: " + ("the running review already reads it" if read else "private review queued"),
                 None)] + said
    if words.startswith(prwatch.OUTSIDE):                 # a push at 07:58 and one at 08:02: one pass
        queue(config, repo, number, lines, "hours", private=True, pushed=True, head=head, text=text)
        return [(f"{tag}: {event}: private review when the working hours start", None)]
    return [(f"{tag}: {event}: no private review: {why_not(config, repo, lines, words)}", None)]


def ahead(entry):
    """True for a line entry asked for (Review now, Go first) that goes ahead of the ones that only came in: a retry
    after its time limit only when Go first sent it to the front (else it waits last, and Go first can move it); not
    one you placed in your own order since (reorder(): yours wins, and Go first can send it to the front again)."""
    return bool(entry) and bool(entry.get("asked")) and bool(entry.get("front") or not entry.get("retried")) \
        and "placed" not in entry


def placed(entry):
    """True for a line entry you put in your own order (reorder()): its "placed" is its rank there."""
    return isinstance(entry.get("placed"), int) and not isinstance(entry.get("placed"), bool)


def reorder(config, keys, by="you"):
    """Your own order of the queue (the dashboard's drag, Move up / down): keys, "web#78" each, in the order you want
    them. Each one queued gets its rank ("placed"), each group apart (the others' PRs, your private reviews: one never
    goes into the other); a queued PR not named loses its rank and goes after the placed ones, as a PR that comes in
    later does. A Review now or Go first on a placed PR takes it out of your order, to the very front (hurry()).
    keys None: back to the automatic order. Returns (ok, message); actions.log gets one line."""
    path = home(config, "queue.json")
    with locked(path):
        entries = load(path, [])
        queued = {f"{entry.get('repo')}#{entry.get('pr')}": entry for entry in entries if not entry.get("conflict")}
        if keys is None:
            changed = [entry for entry in entries if "placed" in entry]
            for entry in changed:
                entry.pop("placed")
            if changed:
                prwatch.write_json(path, entries)
            said = "queue back to the automatic order"
        else:
            wanted = [key for key in dict.fromkeys(keys) if key in queued]
            if not wanted:
                return False, "Nothing of that is queued now."
            for entry in entries:
                entry.pop("placed", None)
            for rank, key in enumerate(wanted):
                queued[key]["placed"] = rank
            prwatch.write_json(path, entries)
            said = "queue reordered by you: " + ", ".join(key.replace("#", " #") for key in wanted)
    prwatch.log_action(config["state_dir"], f"{said} (from {by})")
    return True, said[0].upper() + said[1:]


def in_line(entry, hours):
    """True for a line entry that Review now leaves as it is: asked for already, or decided and not waiting for its
    author (hours: in the working hours). One that waits for them is not: the press takes it into the ask."""
    return bool(entry) and not entry.get("quietUntil") and (bool(entry.get("asked"))
                                                            or entry.get("why") == "auto" and hours)


def next_start(config, key, short, first):
    """Review now's (message, start) for a PR just put in line: its place there, in press order behind the PRs
    asked for before it (Review now on several cards)."""
    if prwatch.off_state(config):
        return f"{short} is queued: its review starts at {first} after you power the watcher on", False
    found = listing(config)
    mine = found["queue"].get(key) or {}
    place, queue = mine.get("place") or 1, queue_of(mine)   # its place counts in its own queue
    ahead = [other.replace("#", " #") for other, entry in found["queue"].items()
             if entry.get("place") == place - 1 and queue_of(entry) == queue]
    if mine.get("folderBusy"):                            # your folder takes one pass at a time
        return (f"{short} is queued: it starts at {first} after {mine['folderBusy'].replace('#', ' #')}, which works "
                f"in {key.split('#')[0]}'s own folder"), False
    free = found["atOnce"][queue] - len(found["runs"][queue])   # its queue's slots that no pass takes
    start = free > 0 and not starting(config)             # starting: another PR's clone or fetch runs
    if place <= free and start:
        return f"{short}: review starting in the background", True
    if place > 1 and ahead:
        return f"{short} is {ordinal(place)} in the queue: it starts at {first} after {ahead[0]}", start
    if free <= 0:
        runs = "the review that runs now" if found["atOnce"][queue] == 1 else \
            f"one of the {found['atOnce'][queue]} reviews that run now"
        return f"{short} is first in the queue: it starts at {first} after {runs}", False
    return f"{short} is first in the queue: it starts at {first} after the review starting now", False


def ordinal(number):
    return f"{number}{'th' if 11 <= number % 100 <= 13 else {1: 'st', 2: 'nd', 3: 'rd'}.get(number % 10, 'th')}"


def fronted(said, short):
    """next_start()'s (message, start) for a PR Go first sent to the front: "web #78 moved to the front; it is 2nd
    in the queue: it starts at the first check after web #77"."""
    message, start = said
    rest = message[len(short):]
    if rest.startswith(" is "):                           # "web #78 is 2nd in the queue: it starts ..."
        return f"{short} moved to the front; it{rest}", start
    return f"{short} moved to the front: {rest.lstrip(': ')}", start


def hurry(config, repo, number, front=False):
    """Review now on a PR that waits for its author: its entry is asked for (in line with the other asks, no wait), and stays
    counted as it was. front: Go first on a PR in line (the entry says so: its card's line, and a retry goes first too)."""
    path = home(config, "queue.json")
    with locked(path):
        entries = load(path, [])
        mine = [entry for entry in entries if (entry.get("repo"), entry.get("pr")) == (repo["name"], number)
                and not entry.get("conflict")]            # a conflict pass keeps its place
        for entry in mine:                                # to the end: asked in the same second, press order holds
            entry.update(asked=True, at=stamp(prwatch.clock()), **({"front": True} if front else {}))
            entry.pop("placed", None)                     # out of your order: to the very front
        prwatch.write_json(path, [entry for entry in entries if entry not in mine] + mine)


def waiting_line(repo, number):
    """The PR's line in `watch-prs.py check` ("PR 215 (2 lines): new PR by lena: ..."): it needs a pass (new, a
    push, a reply or review, a resolved comment), or None. Raises RuntimeError when
    the check fails."""
    run = subprocess.run([sys.executable, WATCH, "check", repo["name"], str(number)], capture_output=True, text=True,
                         timeout=120)
    if run.returncode != 0:                               # the last line of its traceback says what gh answered
        last = (run.stderr.strip().splitlines() or ["watch-prs.py check failed"])[-1]
        raise RuntimeError(prwatch.one_line(re.sub(r"^\w*(Error|Exception): ", "", last), 200))
    return next((line for line in run.stdout.splitlines() if line.startswith(f"PR {number} ")), None)


def nothing_new(config, repo, number, entry=None):
    """Why a PR in line needs no pass any more: "already reviewed at 7a39580, nothing new since" when it is marked at
    its head (a private review: its record), else (closed, a draft, gh not answering) "it needs no review now"."""
    if (entry or {}).get("private"):
        head = (selfreview.read(config, repo["name"], number) or {}).get("head")
    else:
        head = (load(prwatch.review_state_file(config, repo), {}).get(str(number)) or {}).get("head")
    try:
        now = head and prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                                  "headRefOid", timeout=60)["headRefOid"]
    except Exception:
        now = None
    return f"already reviewed at {head[:7]}, nothing new since" if head and head == now else "it needs no review now"


def private_line(config, repo, number):
    """A private review's check before it starts: "PR 199 (40 lines)" while it is an open PR of yours (a draft too)
    whose head was not reviewed in private yet; else None. Raises RuntimeError when gh fails."""
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "state,author,headRefOid,title,body,additions,deletions", timeout=60)
    if pr["state"] != "OPEN" or (pr.get("author") or {}).get("login") != repo["me"]:
        return None
    if reviewed_at(config, repo, number, pr):
        return None
    return f"PR {number} ({pr['additions'] + pr['deletions']} lines)"


def starting(config):
    """True while a start runs, a cycle's or Review now's: it holds start.lock, through a first clone or a fetch."""
    with open(home(config, "start.lock"), "w") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
    return False


def why_not(config, repo, lines, text):
    """A decision that does not review ("notify only (...)"), in plain words for Review now."""
    settings = config["auto_review"]
    if text.startswith("notify only (over "):
        return f"it has {lines} lines, over automatic review's limit of {int(settings['max_lines'])} (⚙ Settings)"
    if text.startswith("notify only (daily limit "):
        return f"today's automatic reviews are done: the daily limit is {int(settings['max_per_day'])} (⚙ Settings)"
    if text == "notify only (repo off)":
        return f"automatic review is off for {repo['name']} (its Auto review switch)"
    return text


def start_now(config):
    """The start step alone, now (after Review now): what the end of a cycle does to the sessions and the line, with
    no repo checked, so nothing is dropped from the line. What it says goes to actions.log and the notifications."""
    tell(config, tick(config, {}))


# ---------- what the dashboard shows ----------

def progress(config, name):
    """What a running pass's lock says, read here from the files it is made of (review-status.py): {step, of, name,
    detail, waiting, actions (the running step's count the lock shows, or None), changedAt (when the status file or
    the lock last changed here)}; None before the pass wrote its status file, or while it is half written."""
    status = home(config, name, "status")
    try:                                                  # written while read, or gone at a new pass: nothing shown
        step, detail, waiting = prwatch.read_review_status(status)
        changed = os.path.getmtime(status)
        shown = load(status + ".steps.json", {}).get("shown")
        if isinstance(shown, dict):
            changed = max(changed, os.path.getmtime(status + ".steps.json"))
    except (OSError, ValueError):
        return None
    if step is None and not detail:
        return None
    actions = shown.get("actions") if isinstance(shown, dict) and step is not None and shown.get("step") == step else None
    return {"step": step, "of": len(prwatch.REVIEW_STEPS), "name": prwatch.REVIEW_STEPS[step - 1][0] if step else None,
            "detail": detail[:120], "waiting": waiting[:120] or None,
            "actions": actions if isinstance(actions, int) else None,
            "changedAt": stamp(datetime.fromtimestamp(changed, timezone.utc))}


def listing(config):
    """{"active", "why", "failing": {why, since} while no PR can start (not logged in, tmux) else None,
    "sessions": {"web#77": {name, phase "reviewing"|"open", startedAt, endedAt (its pass's end, or None), endsAt,
    closesAt, asking (since when it may wait for an answer, or None), attach, progress (a running pass's
    progress()), begun (a running private review's self-start: only then)}}, "queue": {"web#78": {why "auto"|"hours",
    at, retried (its one more try after its time limit: only then), asked (Review now: only then), front (Go first
    sent it to the front from its place in line: only then),
    placed (you put it in your own order: only then), order (its index in the queue's order, waiting ones too: only
    while you placed any), place
    (1 = next to start in its own queue, PR reviews or My PRs, among the ones that may start now: only for those),
    quietUntil, unanswered, open (while it waits
    for its author: when it starts at the latest, and the reviewer's comments unanswered and open; only then),
    pushes (a private review that waits until your pushes stop: only then), folderBusy ("web#77": the pass that works
    in its repo's own folder, repos[].folder, which takes one at a time: only then)}}, "running": ["web#77"] (the passes that
    run), "runs": {"prs": [...], "mine": [...]} (the same per queue), "atOnce": {"prs": 2, "mine": 1} (how many of
    each run side by side)}: the files as the last turn (a cycle, the time keeper) left them; never an entry for the
    head a running pass reads, or one reviewed already (shown())."""
    sessions = {}
    for name, record in load(home(config, "sessions.json"), {}).items():
        try:
            started, done = prwatch.parse_stamp(record["startedAt"]), record.get("passEndedAt")
            sessions[f"{record['repo']}#{record['pr']}"] = {
                "name": name, "phase": "open" if done else "reviewing", "startedAt": record["startedAt"], "endedAt": done,
                "endsAt": None if done else stamp(started + timedelta(minutes=int(record["limit"]))),
                "closesAt": stamp(prwatch.parse_stamp(done) + timedelta(minutes=int(record["stay"]))) if done else None,
                "asking": None if done else record.get("asking"), "attach": attach_command(name),
                "session": record.get("session"),
                "progress": None if done else progress(config, name),
                **({"begun": record["begun"]} if record.get("begun") and not done else {}),
                **({"private": True} if record.get("private") else {}),
                **({"conflict": True} if record.get("conflict") else {})}
        except (KeyError, TypeError, ValueError):         # a record written by hand: the watcher's next turn drops it
            continue
    waiting, apart, places = {}, {}, dict.fromkeys(prwatch.AT_ONCE_QUEUES, 0)
    hours = prwatch.working_hours(config, prwatch.clock().astimezone())["active"]   # outside them only asks start
    by_name, claims = {repo["name"]: repo for repo in config["repos"]}, prwatch.live_claims(config)
    records = load(home(config, "sessions.json"), {})
    folders = slots(config, records)[1]                   # a folder of yours: one pass at a time
    running = sorted(key for key, entry in sessions.items() if entry["phase"] == "reviewing")   # again only after it
    entries = [entry for entry in in_order(load(home(config, "queue.json"), []), config)   # none for the head a
               if shown(config, entry, records, claims, by_name)]   # pass reads now, or one reviewed already
    ordered = any(placed(entry) for entry in entries)     # your order: each one's index in it, for the page
    for index, entry in enumerate(entries):
        quiet = prwatch.quiet_until(config, entry)
        quiet = quiet if quiet and quiet > prwatch.clock() else None
        repo = by_name.get(entry.get("repo")) or {}
        key = f"{entry['repo']}#{entry['pr']}"
        if entry.get("conflict"):                         # a conflict pass: apart, never the card's Review now or
            apart[key] = {"why": entry.get("why"), "at": entry.get("at"), "conflict": True,   # Go first
                          **({"private": True} if entry.get("private") else {}),
                          **({"retried": True} if entry.get("retried") else {})}
            continue
        folder = folders.get(repo.get("folder")) if repo.get("folder") else None   # the pass in your folder
        ready = (entry.get("why") == "auto" and hours or entry.get("asked")) and not quiet and (repo.get("auto_review", True) or entry.get("asked")) \
            and bool(repo) and not folder and key not in running \
            and (entry["repo"], entry.get("pr")) not in claims   # may start at the next free turn
        if ready:
            places[queue_of(entry)] += 1
        late = ready and prwatch.overdue(config, entry, prwatch.clock())   # goes first: waited max_wait or longer
        waiting[key] = dict(
            {"why": entry.get("why"), "at": entry.get("at")}, **({"retried": True} if entry.get("retried") else {}),
            **({"asked": True} if entry.get("asked") else {}), **({"front": True} if entry.get("front") else {}),
            **({"place": places[queue_of(entry)]} if ready else {}),
            **({"placed": True} if placed(entry) else {}), **({"order": index} if ordered else {}),
            **({"private": True} if entry.get("private") else {}),
            **({"waitingSince": stamp(late)} if late else {}),
            **({"quietUntil": stamp(quiet), "unanswered": entry["wait"].get("unanswered"),
                "open": entry["wait"].get("open")} if quiet else {}),
            **({"pushes": True} if quiet and entry["wait"].get("pushes") else {}),
            **({"folderBusy": folder} if folder and not quiet else {}))
    on, why = active(config)
    failing = load(home(config, "failing.json"), {}).get("") if on else None
    runs = {queue: [key for key in running if queue_of(sessions[key]) == queue] for queue in prwatch.AT_ONCE_QUEUES}
    return {"active": on, "why": why, "failing": failing, "sessions": sessions, "queue": waiting, "conflicts": apart,
            "running": running,
            "runs": runs, "atOnce": {queue: prwatch.at_once(config, queue) for queue in prwatch.AT_ONCE_QUEUES}}


def hhmm(text):
    return prwatch.parse_stamp(text).astimezone().strftime("%H:%M")


def main():
    args = sys.argv[1:]
    if not args or args[0] not in ("active", "list", "stop", "close", "review-now", "review-mine", "end-all", "timer",
                                   "why", "order"):
        sys.exit(__doc__)
    if args[0] == "why":                                  # Claude Code's hook: exit 2 refuses, stderr says why
        try:
            call = json.load(sys.stdin)
            refused = why_refusal(call)
        except ValueError:
            call, refused = None, ""                      # never block a session on a call it cannot read
        if not refused and changes(call) and os.environ.get("PR_WATCH_CONFIG"):
            try:                                          # the newer session wins: no change from an older one
                config = prwatch.load()
                refused = "" if channel_write(config, call) else \
                    newer_refusal(config, call.get("session_id"), os.environ.get("PR_WATCH_BACKGROUND"))
            except Exception:                             # settings that do not read: never block on them
                refused = ""
        if refused:
            print(refused, file=sys.stderr)
            sys.exit(2)
        return
    if args[0] == "timer":
        keep_time()
        return
    config = prwatch.load()
    if args[0] == "active":
        on, why = active(config)
        print("on" if on else f"off: {why}")
        sys.exit(0 if on else 1)
    if args[0] == "list":
        found = listing(config)
        print("Background review sessions: " + ("on (tmux)" if found["active"] else f"off ({found['why']})"))
        for key, entry in sorted(found["sessions"].items()):
            when = (f"reviewing since {hhmm(entry['startedAt'])}" if entry["phase"] == "reviewing"
                    else f"done, open for questions until {hhmm(entry['closesAt'])}")
            if entry["asking"]:
                when += ", may be waiting for your answer"
            print(f"  {key}: {'private, ' if entry.get('private') else ''}{when} ({entry['attach']})")
        for key, entry in sorted(found["queue"].items()):
            print(f"  {key}: waiting" + (" for the working hours" if entry["why"] == "hours" else "")
                  + ((f" until you stop pushing, starts {hhmm(entry['quietUntil'])} if no new push"
                      if entry.get("pushes") else
                      f" for the author ({entry['unanswered']} of {entry['open']} comments unanswered), until "
                      f"{hhmm(entry['quietUntil'])} at the latest") if entry.get("quietUntil") else "")
                  + (", its one more try after its time limit" if entry.get("retried") else ""))
        return
    if args[0] == "order":
        pairs = args[1:]
        if pairs == ["reset"]:
            ok, message = reorder(config, None, by="the terminal")
        elif pairs and len(pairs) % 2 == 0 and all(re.fullmatch(r"\d+", n) for n in pairs[1::2]):
            ok, message = reorder(config, [f"{prwatch.find_repo(config, name)['name']}#{n}"
                                           for name, n in zip(pairs[::2], pairs[1::2])], by="the terminal")
        else:
            sys.exit("usage: background.py order <repo> <pr> [<repo> <pr> ...] | order reset")
        print(message, file=sys.stdout if ok else sys.stderr)
        sys.exit(0 if ok else 1)
    if args[0] == "end-all":
        for record in sorted(load(home(config, "sessions.json"), {}).values(), key=lambda r: r.get("name") or ""):
            print(end(config, record["repo"], record["pr"], by=args[2] if args[1:2] == ["--by"] and args[2:] else
                      "the uninstall")[1])
        for line in end_reopened(config):
            print(line)
        kill(TIMER)
        return
    if len(args) != 3 or not re.fullmatch(r"\d+", args[2]):
        sys.exit(f"usage: background.py {args[0]} <repo> <pr>")
    repo, start_it = prwatch.find_repo(config, args[1]), False
    if args[0] in ("review-now", "review-mine"):
        try:
            ok, message, start_it = (review_mine if args[0] == "review-mine" else review_now)(
                config, repo, int(args[2]), by="the terminal")
        except RuntimeError as failure:                   # gh could not read the PR, or the check failed
            ok, message = False, f"{repo['name']} #{args[2]}: {prwatch.one_line(failure, 200)}"
    else:
        ok, message = end(config, repo["name"], int(args[2]), by="the terminal")
    print(message, file=sys.stdout if ok else sys.stderr)
    if start_it:
        start_now(config)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
