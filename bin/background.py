#!/usr/bin/env python3
"""Background review sessions: while automatic review is on, the watcher starts Claude Code by itself for each PR
that needs a review pass, one at a time, inside tmux (it survives a dashboard restart, and `tmux attach` works).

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
    background.py end-all                every session, as Stop or Close (uninstall.sh: nothing closes them later)
    background.py timer                  the time keeper (below); the watcher starts it

The watcher (pr-watchd.py) queues each new event decided "review: auto", and, while background sessions are on, each
one outside the working hours (automatic review is only paused then: those get their pass when the hours start).
A newer event of a queued PR that is neither (over max_lines, the daily limit, its repo off) takes it off the queue.
At the end of each cycle, tick():
  - a pass is over when its session runs `watch-prs.py release` with its session id (the prompt asks for that on
    every stop). Its window stays open stay_open_minutes (default 30) for questions, then its tmux session closes;
    a pass you asked for in that window (a recheck) that still holds a claim then is ended as a Stop ends one;
  - a pass still running after session_minutes (default 30) is stopped ("stopped: over its 30 min limit"), and a
    session that ended before its pass did (Claude exited, or someone closed it) is "failed": either way its claim
    is released and its lock dismissed, so the PR is not left blocked (the lock stays when another session has
    claimed the PR since: that session's lock is the one on it);
  - a pass with no claim 3 min after its start may be waiting for an answer (a question Claude Code asks before it
    works in a new folder): its card and a notification say so, once;
  - queued PRs that no longer need a pass (marked, merged, closed) are dropped, and so is the whole queue while
    background sessions are off (automatic review off, auto_review.background false, tmux, claude or the skill
    missing);
  - when no pass runs, the smallest queued PR starts, in its working hours, with automatic review and its repo on
    (a PR that waited for the hours is decided again then: size and daily limit, and counted). The session:
        tmux new-session -d -s pr-watch-<repo>-<pr> -c <folder> -e ... claude "<prompt>" --session-id <uuid>
            --name "review <repo> #<pr>" --permission-mode dontAsk --allowedTools <the fixed list: gh, git,
            reading files, the skill, pr-watch's scripts, writing only in tickets_dir and the session's own folder>
    (dontAsk: what is not on the list is refused, nothing waits for a person), in repos[].folder, else in
    <state_dir>/checkouts/<repo>, a clone pr-watch keeps (gh repo clone the first time; marked trusted for Claude
    Code in ~/.claude.json, so the first review there does not stop at "Is this a project you trust?"), never a
    folder of yours it was not given. Before each start `git fetch origin` there, so the pass compares with today's main; the first
    clone and the fetch run outside the lock, so a release or a Stop does not wait for them. A Claude Code that is
    not logged in (`claude auth status`) is "not started", not left at its login screen.
    A PR that could not start stays in line and is tried again at the next cycle; each reason is said once
    (failing.json). A folder, clone or fetch that fails holds back only that repo's PRs: another repo's PR starts;
    a start that fails for every PR (not logged in, tmux) waits for the next cycle.
Between two cycles (Manual: a cycle only on Check now; a pause) the time keeper, `background.py timer` in tmux
session pr-watch-timer, does the same every minute (PR_WATCH_BEAT: other seconds) to the sessions: the time limit,
the close after the time open for questions, a session that ended. It ends when no session is left.
State in <state_dir>/background/: queue.json, sessions.json (one record per tmux session), failing.json (why the
last start failed: "" for every PR, else per repo), and a folder per session for the files of its pass (the
status file of review-status.py). Actions go to actions.log:
"web PR 77: background review started (tmux pr-watch-web-77)", "... finished; ...", "... stopped: ...", "... failed: ...".
What fails also goes to errors.log (prwatch.report, source "background reviews": the dashboard's Errors panel), with a
fix hint: tmux, Claude Code or the skill missing while background sessions are wanted, a start that fails (not logged
in, tmux, a folder, clone or fetch), a pass stopped at its time limit, a session that died, a lock left on a PR. Each
is marked recovered when that works again: the missing tool is there (or background sessions are off), a PR of that
repo (any repo, for a start that failed for every PR) starts, a pass of that repo finishes.
The paths in the session's command and prompt are quoted for a shell: the desktop app's have spaces
("/Applications/PR Watch.app/Contents/Resources/pr-watch", "~/Library/Application Support/PR Watch/state").
PR_WATCH_TMUX and PR_WATCH_CLAUDE replace tmux and claude (the tests point one at nothing: a Mac without it);
PR_WATCH_NOW fixes the clock.
"""
import fcntl
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import time
import uuid
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
import refs  # noqa: E402

SOURCE = "background reviews"                          # in the Errors panel
PREFIX = "pr-watch-"
TIMER = PREFIX + "timer"                               # a review session's name always ends in -<pr>
ASK_MINUTES = 3                                        # no claim this long after the start: it may wait for an answer
TOOL_DIRS = ("/opt/homebrew/bin", "/usr/local/bin", os.path.join(os.path.expanduser("~"), ".local", "bin"))
WATCH = os.path.join(HERE, "watch-prs.py")
PROMPT = """Review PR {pr} of {full} ({url}) with the pr-review skill: one pass, then stop. pr-watch started this \
session in the background (tmux session {name}); its session id is {session}.
Claim the pass before the lock: {watch} claim {repo} {pr} <head> {session} (exit 3: another session has it: stop).
After the pass: {watch} mark {repo} {pr} <head the pass read>, then {watch} release {repo} {pr} {session}.
Release also on every early stop, even one before the claim: that tells pr-watch the pass is over.
Write files only in {tickets} (the review record) and {own} (the status file and any other file of this pass).
The pass has {limit} minutes; then pr-watch stops this session.
When it is done, say so in one line and wait: the person may attach (tmux attach -t {name}) and ask questions. \
This window closes {stay} minutes after the release."""


DIED = "{tag}: background review failed: the session ended before its pass did"
OVER = "{tag}: background review stopped: over its {limit} min limit"
MISSING = {                                            # why active() is off -> the fix, while the sessions are wanted
    "tmux is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to tmux (brew install tmux). Or "
                             "turn off Review in the background in ⚙ Settings: a session you open follows the events.",
    "Claude Code is not installed": "Install it: ⚙ Settings → Re-run setup → Check, Fix next to Claude Code. Or turn "
                                    "Automatic review off.",
    "the pr-review skill is not installed": "Link it: ⚙ Settings → Re-run setup → Extras, Install the review skills. "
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
    """The pr-review skill a background session is told to use (./install.sh --skills links it)."""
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

def tmux(*args):
    found = tool("tmux")
    if not found:
        return subprocess.CompletedProcess(args, 127, "", "tmux is not installed")
    return subprocess.run([found, *args], capture_output=True, text=True, timeout=30)


def alive(name):
    return tmux("has-session", "-t", f"={name}").returncode == 0


def kill(name):
    tmux("kill-session", "-t", f"={name}")


# ---------- the queue: PRs waiting for a background pass ----------

def queue(config, repo, number, lines, why):
    """Puts one PR in line for a background pass: why "auto" (decided and counted) or "hours" (it came outside the
    working hours; decided when they start). A newer event of the same PR replaces its entry; one with why None
    (notify only: over the size, the daily limit, its repo off) takes it off the queue."""
    path = home(config, "queue.json")
    if not why and not os.path.exists(path):
        return
    with locked(path):
        entries = load(path, [])
        old = [entry for entry in entries if (entry.get("repo"), entry.get("pr")) == (repo["name"], number)]
        entries = [entry for entry in entries if entry not in old]
        if why and any(entry.get("why") == "auto" for entry in old):
            why = "auto"                                  # counted once already
        if why:
            entries.append({"repo": repo["name"], "pr": number, "lines": lines, "why": why, "at": stamp(prwatch.clock())})
        if old or why:
            prwatch.write_json(path, entries)


def start_decision(config, repo, entry, now):
    """"start", "wait" (outside the working hours) or "drop" (automatic review is off for its repo; or a PR that
    waited for the hours is over the size or daily limit now: it was notified)."""
    local = now.astimezone()
    if entry.get("why") == "auto":
        if not repo.get("auto_review", True):
            return "drop"
        return "start" if prwatch.working_hours(config, local)["active"] else "wait"
    auto, text = prwatch.review_decision(config, repo, entry.get("lines"), now=local)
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
    refs.ask_origin(where, refs.fetchable(where), "fetch", "--quiet", "origin")
    return where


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
                                "(tmux attach), or fix the file.")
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


def allowed_tools(config, own):
    """The fixed list a session may use without asking: the skill, reading files, gh, git, pr-watch's own scripts,
    and writing only in the review record folder (tickets_dir) and the session's own folder."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    scripts = [os.path.join(HERE, name) for name in ("watch-prs.py", "review-status.py", "refs.py")]
    return (["Skill", "Read", "Grep", "Glob", "TaskStop", "Bash(gh *)", "Bash(git *)"]
            + [f"Bash({start} *)" for path in scripts + [f"{skills}/pr-review/config.sh"] for start in spelled(path)]
            + [f"Bash({skills}/jira-ticket/*)",
               f"Edit(/{config['tickets_dir']}/**)", f"Edit(/{own}/**)"])      # "//path": an absolute path


def pane_path(claude):
    """PATH inside the session: claude's and gh's folders first, then the watcher's, then the usual places."""
    folders = [os.path.dirname(claude), os.path.dirname(prwatch.gh_path())] + os.environ.get("PATH", "").split(":") \
        + ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"]
    return ":".join(dict.fromkeys(folder for folder in folders if folder))


def start(config, repo, entry, where, now):
    """Starts the tmux session for one queued PR in `where` (checkout()). Returns its record; raises RuntimeError
    saying why it could not."""
    number, name = int(entry["pr"]), session_name(repo["name"], entry["pr"])
    own = home(config, name)
    os.makedirs(own, exist_ok=True)
    session, claude = str(uuid.uuid4()), tool("claude")
    try:
        logged_in = subprocess.run([claude, "auth", "status"], capture_output=True, timeout=30).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        logged_in = False
    if not logged_in:                                     # else it would wait at its login screen
        raise RuntimeError("Claude Code is not logged in (claude auth login)")
    limit, stay = minutes(config, "session_minutes"), minutes(config, "stay_open_minutes")
    prompt = PROMPT.format(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), name=name, session=session,
                           watch=shlex.quote(WATCH), repo=repo["name"], tickets=shlex.quote(config["tickets_dir"]),
                           own=shlex.quote(own), limit=limit, stay=stay)   # a path with a space: quoted, as in a shell
    if alive(name):                                       # an older window of this PR, still open for questions
        kill(name)
    done = tmux("new-session", "-d", "-s", name, "-c", where, "-e", f"PR_WATCH_BACKGROUND={name}",
                "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}", "-e", f"PATH={pane_path(claude)}",
                claude, prompt, "--session-id", session, "--name", f"review {repo['name']} #{number}",
                "--permission-mode", "dontAsk", "--allowedTools", *allowed_tools(config, own))
    if done.returncode != 0:
        raise RuntimeError("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    return {"name": name, "repo": repo["name"], "pr": number, "session": session, "startedAt": stamp(now),
            "limit": limit, "stay": stay}


def keep_timer():
    """Starts the time keeper when it does not run (without it the watcher's cycles still keep the time). Called
    under the sessions lock: the keeper ends under it too, so it is never found running just before it ends."""
    if not alive(TIMER):
        tmux("new-session", "-d", "-s", TIMER, "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}",
             "-e", f"PATH={pane_path(tool('claude') or '')}", sys.executable, os.path.abspath(__file__), "timer")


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
    failures = prwatch.dismiss_reviews(repo, number, locks, f"review pass {why} {stamp(prwatch.clock())}")
    return "; ".join(failures)


def end_pass(config, record, why):
    """After a pass was stopped or its session died: its claim released, its lock dismissed. Not the lock when another
    session has claimed the PR since (e.g. one you opened after this one died): that session's lock is the one on
    it. Returns a note for the log ("" when both worked)."""
    release_claims(config, record["session"])
    other = prwatch.live_claims(config).get((record["repo"], int(record["pr"])))
    if other:
        return f" (lock kept: session {str(other.get('session'))[:8]} reviews it)"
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
    return f" (lock not dismissed: {problem})" if problem else ""


def repo_of(config, record):
    """The config's entry of a session's repo, or None (removed from the config since)."""
    return next((entry for entry in config["repos"] if entry["name"] == record["repo"]), None)


def ended(config, session, now=None):
    """`watch-prs.py release` calls this: when `session` is a background session, its pass is over, and its window
    stays open for questions."""
    path = home(config, "sessions.json")
    if not os.path.exists(path + ".lock"):               # no background session was ever started here
        return
    with locked(path):
        sessions = load(path, {})
        for record in sessions.values():
            if record.get("session") == session and not record.get("passEndedAt"):
                record["passEndedAt"] = stamp(now or prwatch.clock())
                prwatch.write_json(path, sessions)
                return


# ---------- each watcher cycle ----------

def tick(config, needs, now=None):
    """One turn, at the end of a watcher cycle. needs: {repo name: {PR numbers that need a pass}} for the repos
    checked in this cycle (a repo whose check failed keeps its queue). Returns [(actions.log line, notification or
    None)]."""
    now = now or prwatch.clock()
    lacking(config)
    path = home(config, "sessions.json")
    with locked(path):
        sessions = load(path, {})
        before = json.dumps(sessions, sort_keys=True)
        said = settle(config, sessions, now) if tool("tmux") else []   # without tmux nothing can be told about them
        if json.dumps(sessions, sort_keys=True) != before:
            prwatch.write_json(path, sessions)
        if sessions and tool("tmux"):
            keep_timer()
        running = any(not record.get("passEndedAt") for record in sessions.values())
    failing = load(home(config, "failing.json"), {})
    known, skip = dict(failing), set()
    while True:
        picked = take_next(config, needs, now, pick=not running, skip=skip)
        if picked is None:
            break
        repo, entry = picked
        tag = f"{repo['name']} PR {entry['pr']}"
        try:
            where = checkout(config, repo)                # a first clone or a fetch takes a while: not under the lock
        except Exception as failure:                      # this repo's folder, clone or fetch: another repo goes on
            skip.add(repo["name"])
            said += not_started(config, failing, repo, entry, failure, now)
            continue
        started_again(config, failing, repo["name"])
        try:
            with locked(path):
                sessions = load(path, {})
                record = start(config, repo, entry, where, now)
                sessions[record["name"]] = record
                prwatch.write_json(path, sessions)
                keep_timer()
        except Exception as failure:                      # not logged in, tmux: no PR starts before the next cycle
            said += not_started(config, failing, repo, entry, failure, now, every=True)
            break
        started_again(config, failing, "")
        queue(config, repo, entry["pr"], None, None)      # started: off the queue
        if entry.get("why") == "hours":                   # decided now, so counted now
            prwatch.count_auto(config)
        said.append((f"{tag}: background review started (tmux {record['name']})", None))
        break
    if not load(home(config, "queue.json"), []):
        failing = {}                                      # nothing waits: a failure that comes back is said again
    if failing != known:
        prwatch.write_json(home(config, "failing.json"), failing)
    return said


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


def take_next(config, needs, now, pick=True, skip=()):
    """The queue's turn: the PRs that no longer need a pass dropped (all of them while background sessions are off),
    and with `pick` the next one to start, smallest first, not of a repo in `skip`: (repo, entry), or None. It stays
    on the queue until it has started."""
    path = home(config, "queue.json")
    picked = None
    with locked(path):
        entries = load(path, [])
        count = len(entries)
        by_name = {repo["name"]: repo for repo in config["repos"]}
        on = active(config)[0]                            # off: what waits is dropped (a session you open follows)
        entries = [entry for entry in entries if on and entry.get("repo") in by_name
                   and (entry["repo"] not in needs or entry.get("pr") in needs[entry["repo"]])]
        if pick and on:
            claims = prwatch.live_claims(config, now)
            for entry in sorted(entries, key=lambda e: (e.get("lines") or 0, e.get("at") or "")):
                if entry["repo"] in skip:
                    continue
                repo = by_name[entry["repo"]]
                decision = start_decision(config, repo, entry, now)
                if decision == "drop":
                    entries.remove(entry)
                if decision == "start" and (repo["name"], entry["pr"]) not in claims:   # claimed: reviewed by hand
                    picked = (repo, entry)
                    break
        if len(entries) != count:
            prwatch.write_json(path, entries)
    return picked


def settle(config, sessions, now):
    """Each session's turn: a finished pass stays open for questions, then closes; a pass over its time limit is
    stopped; a session that ended before its pass did is cleaned up; a pass with no claim ASK_MINUTES after its start
    may be waiting for an answer. A record that cannot be read (written by hand) is dropped. Changes `sessions`;
    returns what to log."""
    said = []
    for name in sorted(sessions):
        try:
            said += settle_one(config, sessions, name, now)
        except (KeyError, TypeError, ValueError, AttributeError) as failure:
            del sessions[name]
            said.append((f"background session {name}: record dropped, it cannot be read "
                         f"({prwatch.one_line(failure, 80)})", None))
    return said


def settle_one(config, sessions, name, now):
    """settle() for one session: what to log."""
    record = sessions[name]
    tag, short = f"{record['repo']} PR {record['pr']}", f"{record['repo']} #{record['pr']}"
    up = alive(name)
    if record.get("passEndedAt"):
        said = []
        if not record.get("told"):
            said.append((f"{tag}: background review finished; tmux {name} stays open {record['stay']} min for "
                         "questions", None))
            record["told"] = True
            for message in (DIED, OVER):                  # the passes of this repo work again
                mended(config, message.format(tag=tag, limit=record["limit"]), record["repo"])
        if not up or now >= prwatch.parse_stamp(record["passEndedAt"]) + timedelta(minutes=int(record["stay"])):
            if up:
                kill(name)
            note = recheck_ended(config, record)
            if note is not None:
                said.append((f"{tag}: background review closed while a recheck ran (tmux {name}){note}", None))
            del sessions[name]
        return said
    if not up:
        note = end_pass(config, record, "ended")
        del sessions[name]
        failed(config, record, "error", DIED.format(tag=tag), f"tmux {name}{note}",
               "Its claim and lock came off; its next event starts a new pass. To see why it ends, run claude in "
               "the repo's folder: Claude Code may be logged out, or stop at a question.")
        return [(f"{DIED.format(tag=tag)} (tmux {name}){note}", None)]   # an error: report() announced it
    if now >= prwatch.parse_stamp(record["startedAt"]) + timedelta(minutes=int(record["limit"])):
        kill(name)
        note = end_pass(config, record, "stopped")
        del sessions[name]
        failed(config, record, "warning", OVER.format(tag=tag, limit=record["limit"]), f"tmux {name}{note}",
               "Its claim and lock came off; its next event starts a new pass. If reviews need longer: ⚙ Settings → "
               "Time limit per pass.")
        return [(f"{OVER.format(tag=tag, limit=record['limit'])} (tmux {name}){note}",
                 f"{short}: review stopped after {record['limit']} min")]
    if claims_of(config, record["session"]):
        record.pop("asking", None)
    elif not record.get("asking") and now >= prwatch.parse_stamp(record["startedAt"]) + timedelta(minutes=ASK_MINUTES):
        record["asking"] = stamp(now)                     # e.g. Claude Code asks whether you trust a new folder
        return [(f"{tag}: background review may be waiting for your answer; no claim {ASK_MINUTES} min after its "
                 f"start (tmux {name})", f"{short}: the review may be waiting for your answer")]
    return []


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
    lock, and so ends."""
    beat = float(os.environ.get("PR_WATCH_BEAT") or 60)
    while True:
        time.sleep(beat)
        config = prwatch.load()                           # a change in Settings counts from the next turn
        path = home(config, "sessions.json")
        if not os.path.isdir(home(config)):               # uninstall --purge
            return
        with locked(path):
            sessions = load(path, {})
            if not sessions:
                kill(TIMER)                               # this process ends with it
                return
            before = json.dumps(sessions, sort_keys=True)
            said = settle(config, sessions, prwatch.clock())
            if json.dumps(sessions, sort_keys=True) != before:
                prwatch.write_json(path, sessions)
        tell(config, said)


def tell(config, said):
    """What tick() or settle() said: each line in actions.log, each note a notification (a click opens the PR). What
    failed is in errors.log already (prwatch.report, where it was found), and an error there was announced by
    report() itself: its line has no note, so it is not said twice."""
    quiet = not prwatch.notifications_on(config)
    for line, note in said:
        prwatch.log_action(config["state_dir"], line)
        found = prwatch.PR_LINE.match(line)
        if note and found and not quiet:
            repo = next((entry for entry in config["repos"] if entry["name"] == found.group("name")), None)
            prwatch.notify(config, note, url=prwatch.pr_url(repo, int(found.group("number"))) if repo else None,
                           group=f"{found.group('name')}#{found.group('number')}", subtitle="Background review")


# ---------- Stop and Close ----------

def end(config, repo_name, number, by="the dashboard"):
    """Stop (a running pass: its session closed, its claim released, its lock dismissed) or Close (a finished pass:
    its window closed now; a recheck running there is ended as by Stop). Returns (ok, message)."""
    name, path = session_name(repo_name, number), home(config, "sessions.json")
    with locked(path):
        sessions = load(path, {})
        record = sessions.pop(name, None)
        if record is None:
            return False, f"{repo_name} #{number}: no background session"
        kill(name)
        prwatch.write_json(path, sessions)
    if record.get("passEndedAt"):
        note = recheck_ended(config, record)
        if note is None:
            return True, f"{repo_name} #{number}: session closed"
        prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: background review closed from {by} while a "
                           f"recheck ran (tmux {name}){note}")
        return True, f"{repo_name} #{number}: session closed, its recheck stopped" + note
    note = end_pass(config, record, "stopped")
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: background review stopped from {by}{note}")
    return True, f"{repo_name} #{number}: review stopped" + note


# ---------- what the dashboard shows ----------

def listing(config):
    """{"active", "why", "failing": {why, since} while no PR can start (not logged in, tmux) else None,
    "sessions": {"web#77": {name, phase "reviewing"|"open", startedAt, endsAt, closesAt, asking (since when it may
    wait for an answer, or None), attach}}, "queue": {"web#78": {why "auto"|"hours", at}}}: the files as the last
    turn (a cycle, the time keeper) left them."""
    sessions = {}
    for name, record in load(home(config, "sessions.json"), {}).items():
        try:
            started, done = prwatch.parse_stamp(record["startedAt"]), record.get("passEndedAt")
            sessions[f"{record['repo']}#{record['pr']}"] = {
                "name": name, "phase": "open" if done else "reviewing", "startedAt": record["startedAt"],
                "endsAt": None if done else stamp(started + timedelta(minutes=int(record["limit"]))),
                "closesAt": stamp(prwatch.parse_stamp(done) + timedelta(minutes=int(record["stay"]))) if done else None,
                "asking": None if done else record.get("asking"), "attach": f"tmux attach -t {name}"}
        except (KeyError, TypeError, ValueError):         # a record written by hand: the watcher's next turn drops it
            continue
    waiting = {f"{entry['repo']}#{entry['pr']}": {"why": entry.get("why"), "at": entry.get("at")}
               for entry in load(home(config, "queue.json"), [])}
    on, why = active(config)
    failing = load(home(config, "failing.json"), {}).get("") if on else None
    return {"active": on, "why": why, "failing": failing, "sessions": sessions, "queue": waiting}


def hhmm(text):
    return prwatch.parse_stamp(text).astimezone().strftime("%H:%M")


def main():
    args = sys.argv[1:]
    if not args or args[0] not in ("active", "list", "stop", "close", "end-all", "timer"):
        sys.exit(__doc__)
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
            print(f"  {key}: {when} ({entry['attach']})")
        for key, entry in sorted(found["queue"].items()):
            print(f"  {key}: waiting" + (" for the working hours" if entry["why"] == "hours" else ""))
        return
    if args[0] == "end-all":
        for record in sorted(load(home(config, "sessions.json"), {}).values(), key=lambda r: r.get("name") or ""):
            print(end(config, record["repo"], record["pr"], by="the uninstall")[1])
        kill(TIMER)
        return
    if len(args) != 3 or not re.fullmatch(r"\d+", args[2]):
        sys.exit(f"usage: background.py {args[0]} <repo> <pr>")
    ok, message = end(config, prwatch.find_repo(config, args[1])["name"], int(args[2]), by="the terminal")
    print(message, file=sys.stdout if ok else sys.stderr)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
