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
    background.py review-now <repo> <pr> Review now: puts that PR in the queue for a full review, ahead of the PRs
                                         that only came in (several asks in press order), also with nothing new
                                         since its last pass (size, daily limit: each says at once
                                         why it does not start; the working hours and its repo's Auto review
                                         switch do not count: you asked), and starts it now when
                                         its queue has a free slot, no start runs and the watcher is not
                                         shut down (in Manual a queued PR waits for Check now). On a PR queued already it sends it to the
                                         front ("moved to the front"): its card's Go first. The dashboard's card
                                         has the same button.
    background.py review-mine <repo> <pr> the same for a private review of your own PR (My PRs, bin/selfreview.py:
                                         nothing goes to GitHub): a full review, also of a head reviewed, the size and
                                         daily limits (one queued already: sent to the front of yours, as Go
                                         first); the dashboard's My PRs page has the same button. With
                                         automatic review on, every PR of yours gets one by itself (a draft too),
                                         and again after each push (the watcher's check, decided as an event:
                                         bin/mineevent.py), once your pushes stop (the wait below, no threads read)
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
next tick (10 s) starts the pass (startsoon.due); in Manual, the next Check now. actions.log says when a wait
starts ("waits for the author: 2 of 3 comments unanswered") and ends ("all answered", "quiet 5 min", "waited 15 min").
A private review of your own PR from a push waits the same way until your pushes stop, threads or not (one running
goes on; the next waits); Review now does not wait.
At the end of each cycle, and after a repo's look when its queue has a free worker (bin/startsoon.py), tick():
  - a pass is over when its session runs `watch-prs.py end-pass` or `release` with its session id (the prompt asks
    for that on every stop). Its window stays open stay_open_minutes (default 30) for questions, then closes (a
    private review with nothing left to answer: at its next turn, bin/sessionend.py); a recheck you asked for there
    that still holds a claim then is ended as a Stop ends one;
  - a pass still running after session_minutes (default 30) is stopped ("stopped: over its 30 min limit"), and a
    session that ended before its pass did (Claude exited, or someone closed it) is "failed": either way its claim
    is released and its lock dismissed and folded away, so the PR is not left blocked (the lock stays when another
    session has claimed the PR since: that session's lock is the one on it). A pass stopped at its limit is put back
    in the queue once, behind the PRs that wait; stopped there a second time, it only notifies: Review now on its card,
    or its next event, starts another. A Stop you pressed, and a session that failed, are not tried again;
  - a pass Claude Code answers with the plan's limit ends at once, as a stop, and goes back in line with no try
    counted; nothing starts until the reset it read (bin/planlimit.py);
  - a pass with no claim 3 min after its start may be waiting for an answer (a question Claude Code asks before it
    works in a new folder): its card and a notification say so, once;
  - at the end of a pass (its release, a stop, a failure) and when its window closes, the session's own log (<claude
    config>/projects/<folder>/<session id>.jsonl) is read for steps Claude Code refused ("Permission to use Bash has
    been denied"): each one goes to errors.log once, as a warning with the command, so a gap in the list below is seen;
  - before a queued PR starts, its line is checked again (`watch-prs.py check <repo> <pr>`): a PR marked meanwhile
    at the same head with nothing new since (a pass that ended just after a check read the marks) does not start
    ("already reviewed at 7a39580", once in actions.log) and leaves the queue (not a Review now: bin/reviews/fullreview.py);
  - a push to the head a pass of that PR that runs now reads (its claim's head; a private review's, from its
    self-start; the answering review's, bin/readsnow.py) is never shown in the queue: "pushed 3404c3e: the running
    review already reads it". It stays in queue.json, so it runs after that pass only if that pass ends by itself
    with nothing recorded (self-end --none, end-pass --no-mark, threadread.py end --none); a pass that records
    drops it at its start; one stopped (Stop, its time limit twice) or that died takes it off with it (not tried
    again). A newer head is queued and shown, again after that pass;
  - queued PRs that no longer need a pass (marked, merged, closed) are dropped, and so is the whole queue while
    background sessions are off (automatic review off, auto_review.background false, tmux, claude or the skill missing);
  - two queues, PR reviews (other people's PRs) and My PRs (private reviews of yours), each run up to
    auto_review.at_once[prs|mine] passes side by side (1 to 8, default 1; a lower number stops none that runs): while a
    queue has a free slot, its smallest queued PR starts, unless one waited auto_review.max_wait (15 min) or longer
    (counted while it could start): those go first, oldest first; one queue never waits for the other. A repo with its
    own folder (repos[].folder) takes one pass at a time there (its other PRs wait for it; another repo's start), in its
    working hours, with automatic review and its repo on (a PR that waited for the hours is decided again then: size and
    daily limit, and counted). Those switches are read again from config.json at that moment, and once more just before
    the session starts (after the clone, the fetch and the check): one turned off meanwhile starts no pass, and the PR
    leaves the queue with one line ("not started: Auto review is off for web since 17:43"). A PR asked for with Review
    now starts while it is Only when you ask (you asked for it), whichever rule or switch says it. The session:
        tmux new-session -d -s pr-watch-<repo>-<pr> -c <folder> -e ... claude "<prompt>" --session-id <uuid>
            --name "review <repo> #<pr>" --permission-mode dontAsk [--model, --effort: its kind's, bin/reviews/models.py]
            --allowedTools <the fixed list: gh, git, reading files, the skill, pr-watch's scripts, the skills' helpers,
            writing only in tickets_dir and the session's own folder, rm only there>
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
    not logged in, or does not answer its login check in time (bin/health/login.py), is "not started", not left at its
    login screen. The session's prompt goes through a file, never on tmux's command line: bin/firstprompt.py.
    A PR that could not start stays queued and is tried again at the next cycle; each reason is said once
    (failing.json). A folder, clone or fetch that fails holds back only that repo's PRs: another repo's PR starts.
    A session's start that fails holds back only its own PR (tmux: command too long): the next PR starts; a login
    check that fails, or a second PR's start that fails the same way in the same cycle (tmux missing), fails for every
    PR, which waits for the next cycle (bin/startfail.py). One start at a time (start.lock): a cycle's (also after a repo's look), the
    tick's alone, or Review now's, which does not wait for the next cycle.
Between two cycles (Manual: a cycle only on Check now; after hours) the time keeper, `background.py timer` in tmux
session pr-watch-timer, does the same every minute (PR_WATCH_BEAT: other seconds) to the sessions: the time limit,
the close after the time open for questions, a session that ended. It ends when no session is left. A turn that
fails (a tmux call that hangs) is reported and the next one runs; the dashboard's health check starts a keeper that is
missing while sessions are left (revive_timer).
State in <state_dir>/background/: queue.json, sessions.json (one record per tmux session), failing.json (why the last
start failed: "" for every PR, "web#77" for one PR, else per repo), claude-login.json (a good login check, kept 10
min: bin/health/login.py), and a folder per session for the files of its pass (the status file of review-status.py).
Each start and end of a session, and why it ended, goes into <state_dir>/sessions.log (bin/reviews/history.py: the
Sessions sheet); each check looks for rogue sessions (bin/rogue.py). Actions go to actions.log: "web PR 77: background review started (tmux
pr-watch-web-77)", "... finished; ...", "... stopped: ...", "... failed: ...", "... asked for from the dashboard"
(Review now).
What fails also goes to errors.log (prwatch.report, source "background reviews": the dashboard's Errors panel), with a
fix hint: tmux, Claude Code or the skill missing while background sessions are wanted, a start that fails (not logged
in, tmux, a folder, clone or fetch), a pass stopped at its time limit, a session that died, a lock left on a PR, a
step Claude Code refused. Each is marked recovered when that works again: the missing tool is there (or background
sessions are off), a PR of that repo (any repo, for a start that failed for every PR) starts, that PR starts or
leaves the line (its own start), a pass of that repo finishes.
The paths in the session's command and prompt are quoted for a shell: the desktop app's have spaces
("/Applications/PR Watch.app/Contents/Resources/pr-watch", "~/.pr-watch").
PR_WATCH_TMUX and PR_WATCH_CLAUDE replace tmux and claude (the tests point one at nothing: a Mac without it);
PR_WATCH_NOW fixes the clock.
The queue, the starts and the sessions' turn live in bin/reviews/ (queue.py, queueorder.py, startstep.py,
startpick.py, launch.py, folders.py, passend.py, turn.py, ready.py); their old names here are bound to the app's Top
(bin/reviewstop.py). Here still: Stop and Close, Review now, reopening a closed session, the review timer, the listing
and the command line.
"""
import contextlib
import functools
import json
import os
import re
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autotakes  # noqa: E402
from core import home as homes, launchsettings, sessionenv, tmux, tools  # noqa: E402
from core.files import locked  # noqa: E402
import firstprompt  # noqa: E402
from health import api as health  # noqa: E402
import jobfiles  # noqa: E402
import jobwait  # noqa: E402
import localreview  # noqa: E402
import newerreview  # noqa: E402
import passfolder  # noqa: E402
from passnotes import tell  # noqa: E402  (what a turn said, told; other modules call it as background.tell)
import pausepass  # noqa: E402
import planlimit  # noqa: E402
import preparing  # noqa: E402
import prwatch  # noqa: E402
import queueplace  # noqa: E402
import readsnow  # noqa: E402
import refusals  # noqa: E402
import reviewowes  # noqa: E402
import reviewstop, reviewtools  # noqa: E402,E401
from reviews.api import reviewqueues as _reviewqueues  # noqa: E402
queue_of = _reviewqueues.queue_of
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
import sessionend  # noqa: E402
import shortpass  # noqa: E402
import startfail  # noqa: E402

# moved into bin/reviews/, kept here for their many callers (background.home(config, …) and the like)
home, load, session_name = reviews.home, reviews.load, reviews.session_name
SOURCE = refusals.SOURCE                               # in the Errors panel
PREFIX = health.TMUX_PREFIX                            # Claude Code's session list tells pr-watch's sessions by it
TIMER = reviews.TIMER                                  # the review timer's window (bin/reviews/records.py)
# the queue, the starts and the turn moved too (part 4 of the move-out): their old names, bound to the app's Top
# (bin/reviewstop.py) where they take it
MISSING, PROMPT, ASK_MINUTES = reviews.MISSING_TOOLS, reviews.REVIEW_PROMPT, reviews.ASK_MINUTES
skill_file, active, minutes, stamp = reviews.skill_path, reviews.sessions_on, reviews.minutes_of, reviews.record_stamp
by_author, noun, ahead, placed, in_line, reorder = (reviews.by_author, reviews.pass_noun, reviews.asked_ahead,
                                                    reviews.placed, reviews.in_line, reviews.reorder)
drop_copy, exclude_claude, spelled, folder_of, repo_of = (reviews.drop_copy, reviews.exclude_claude, reviews.spelled,
                                                          reviews.folder_of, reviews.repo_of)
(mended, queue, shown, drop_hidden, in_order, hurry, checkout, own_copy, trust, pane_path, session_env, start,
 prompt_of, tick, slots, start_next, start_decision, switched_off, nothing_new, claims_of, end_pass, ended, begun,
 settle, settle_one, refused, recheck_ended) = (functools.partial(found, reviewstop) for found in (
    reviews.say_mended, reviews.put_in_line, reviews.shown_in_line, reviews.drop_hidden, reviews.in_order, reviews.hurry,
    reviews.checkout, reviews.own_copy, reviews.trust_folder, reviews.pane_path, reviews.session_env,
    reviews.start_session, reviews.prompt_of, reviews.tick, reviews.slots, reviews.start_next, reviews.start_decision,
    reviews.switched_off, reviews.nothing_new, reviews.claims_of, reviews.end_pass, reviews.pass_ended,
    reviews.pass_begun, reviews.settle, reviews.settle_one, reviews.refused, reviews.recheck_ended))


# ---------- the review timer ----------

def keep_timer():
    """Starts the time keeper when it does not run (without it the watcher's cycles still keep the time). Called
    under the sessions lock: the keeper ends under it too, so it is never found running just before it ends. One an
    older version started on the default server would not see the sessions on pr-watch's own: it is replaced."""
    where = tmux.server_of(TIMER)
    if where == tmux.OLD_SERVER:
        tmux.run("kill-session", "-t", f"={TIMER}", server=tmux.OLD_SERVER)
    if where != tmux.SERVER:
        override = homes.explicit()   # core.home: `home` is the reviews folder below
        tmux.run("new-session", "-d", "-s", TIMER, *(["-e", f"PR_WATCH_CONFIG={override}"] if override else []),
                 "-e", f"PATH={pane_path(tools.find('claude') or '')}", "-e", sessionenv.NO_BYTECODE,
                 sys.executable, os.path.abspath(__file__), "timer")


def keep_time():
    """`background.py timer`, in tmux session pr-watch-timer: every minute what the end of a cycle does to the
    sessions (settle), also while no cycle runs. When no session is left it closes its own tmux session, under the
    lock, and so ends. A turn that fails is reported with its step and the next turn runs (a session whose turn
    fails, a tmux call that hangs past its 30 s, is kept by settle() for the next): in Manual or after hours
    no check would start the keeper again. A config.json that does not read: its last good settings."""
    import codeswap                                       # here: no other start of this file pays for update.py
    beat = float(os.environ.get("PR_WATCH_BEAT") or 60)
    failed_before = True                                  # a keeper before this one may have left its record open
    for _ in codeswap.turns(beat):                        # new code: it starts again on it before its next turn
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
                    tmux.kill(TIMER)                           # this process ends with it
                    return
                before = json.dumps(sessions, sort_keys=True)
                step = "keeping the sessions' time"
                said = closed + settle(config, sessions, prwatch.clock())
                if json.dumps(sessions, sort_keys=True) != before:
                    step = "writing the sessions"
                    save_sessions(config, sessions)
            step = "saying what it did"
            tell(config, said)
            if pausepass.landed(said):                    # a pause that waited for its step: its worker takes the next
                start_now(config)
            jobwait.ended(config)                         # a pass stopped or a session gone: a waiting update tries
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
    if not os.path.isdir(home(config)) or not tools.find("tmux") or not left():
        return None
    if tmux.server_of(TIMER) == tmux.SERVER and tmux.dead(TIMER) is None:  # the usual answer, before a turn's lock
        return None
    path = home(config, "sessions.json")
    with locked(path):                                    # the keeper ends under it: never seen just before it ends
        if not left():
            return None
        where = tmux.server_of(TIMER)
        if where == tmux.SERVER and tmux.dead(TIMER) is None:
            return None
        if where == tmux.SERVER:
            tmux.kill(TIMER)                                   # its window outlived it
        keep_timer()
    line = "background review timer was not running while sessions were open: the health check started it again"
    prwatch.log_action(config["state_dir"], line)
    prwatch.report(SOURCE, "warning", "The review timer had stopped while review sessions were open; the health "
                   "check started it again", fix_hint="Nothing to do; when it comes back, send the support bundle.",
                   state_dir=config["state_dir"])
    return line


# ---------- a closed session, opened again (Open terminal on a card whose window closed) ----------
# Each pass's session is kept per PR in past.json (its Claude Code session id, its folder, the head it read), the last
# PAST_KEPT of each. Open terminal on a PR whose window has closed starts its latest one again, `claude --resume <id>`
# in its own folder (a pass's worktree made again at the reviewed head), with the list and the hook it had, in tmux
# pr-watch-<repo>-<PR>-reopened (reopened.json). It closes stay_open_minutes after its last input. A newer pass is
# always a new session: the hook refuses any change from an older one (bin/newerreview.py).

PAST_KEPT = 5
PAST_KEYS = ("session", "name", "repo", "pr", "where", "copy", "private", "head", "queuedAt", "startedAt", "passEndedAt", "kind")


class Nothing(RuntimeError):
    """Nothing to reopen: the message says why, for the card."""


def save_sessions(config, sessions):
    """Each pass's record into past.json (what a reopen needs), then sessions.json: seen there, it is in past.json."""
    path = home(config, "past.json")
    with locked(path):
        past = load(path, {})
        before = json.dumps(past, sort_keys=True)
        for record in sessions.values():
            if not isinstance(record, dict) or not record.get("session") or not record.get("repo") \
                    or shortpass.kind(record):            # a short pass: Reopen stays on the PR's review
                continue
            key = f"{record['repo']}#{record['pr']}"
            kept = [old for old in past.get(key, []) if isinstance(old, dict)]
            old = next((old for old in kept if old.get("session") == record["session"]), {})
            kept = [other for other in kept if other is not old] + [dict(old, **{
                field: record[field] for field in PAST_KEYS if record.get(field) is not None})]
            past[key] = sorted(kept, key=lambda one: one.get("startedAt") or "")[-PAST_KEPT:]
        if json.dumps(past, sort_keys=True) != before:
            prwatch.write_json(path, past)
    prwatch.write_json(home(config, "sessions.json"), sessions)


def reopenable(config, record):
    """Why `record` (reviews.latest()) cannot be opened again, "" when it can."""
    if not record or not record.get("session"):
        return "no review session of this PR was recorded"
    if not health.transcript(record["session"]):
        return "Claude Code no longer has its session"
    if record.get("copy"):
        if not os.path.isdir(record["copy"]) \
                and not os.path.isdir(os.path.join(config["state_dir"], "checkouts", record["repo"], ".git")):
            return "its folder cannot be made again: pr-watch's copy of the repo is gone"
    elif not record.get("where") or not os.path.isdir(record["where"]):
        return f"its folder {record.get('where') or '(none recorded)'} is gone"
    return ""


def remake_copy(config, record, repo):
    """A pass's own folder, removed when its window closed, added again at the same path and the head it reviewed
    (else where a new pass's begins: bin/passfolder.py): Claude Code finds a session by its folder. True when it is
    there."""
    clone, path = os.path.join(config["state_dir"], "checkouts", record["repo"]), record["copy"]
    if os.path.isdir(path):
        return True
    if not passfolder.make(clone, repo, record["pr"], path, head=record.get("head")):
        return False
    trust(config, path)
    return True


def reopen(config, repo_name, number, now=None, first=None):
    """Open terminal on a PR whose pass's window has closed: its latest session started again, `claude --resume
    <id>` in its own folder, with the allowed list and the hook it had, in tmux reviews.reopened_name(). One already
    open of that session is used as it is; one of an older session (a newer pass ran since) is closed once the latest
    can start. Its record goes into reopened.json first (pending), so no start or sweep removes the folder it makes
    again; a fetch for that folder holds no lock. first: its first message (what your session said,
    bin/threadreview.py: the window answers your session). Returns the tmux name; raises Nothing saying why not."""
    now, name = now or prwatch.clock(), reviews.reopened_name(repo_name, number)
    path = home(config, "reopened.json")
    record = reviews.latest(config, repo_name, number)
    live = load(home(config, "sessions.json"), {}).get(session_name(repo_name, number))
    if isinstance(live, dict) and tmux.alive(session_name(repo_name, number)):
        raise Nothing("its review session runs now: Open terminal opens it")
    with locked(path):
        records = load(path, {})
        older = records.get(name) if isinstance(records.get(name), dict) else None
        if older and not older.get("pending") and tmux.alive(name) and record \
                and older.get("session") == record.get("session"):
            records[name]["lastInput"] = stamp(now)
            prwatch.write_json(path, records)
            return name
        if older and older.get("pending"):
            raise Nothing("it is being reopened already")
    if older and record and older.get("session") == record.get("session"):
        close_reopened(config, name, "its Claude Code ended")   # its window ended: made again below
        older = None
    why = reopenable(config, record)
    repo = repo_of(config, record) if record else None
    claude = tools.find("claude")
    if not why and repo is None:
        why = "its repo is no longer watched"
    if not why and not (claude and tools.find("tmux")):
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
        if record.get("copy") and not remake_copy(config, record, repo):
            raise Nothing("its folder cannot be made again (git worktree add failed)")
        if older:                                         # an older session: closed once the latest can start
            close_reopened(config, name, "replaced by a newer session")
        tmux.server_of(name) and tmux.kill(name)
        own = home(config, record.get("name") or session_name(repo_name, number))
        os.makedirs(own, exist_ok=True)
        private, here = bool(record.get("private")), jobfiles.link(config, record["session"])   # the version now
        flags, choice = reviews.model_chosen(config, reviews.ANSWERING if first else record.get("kind") or "full")
        listed = selftools.listed(config, repo["name"], spelled, here) if private \
            else reviewtools.allowed_tools(config, own, here, spelled) + reviewtools.launch_flags(config)
        listed += reviews.project_flags(record["where"])
        done = tmux.run(
            "new-session", "-d", "-s", name, "-c", record["where"],
            *session_env(name, claude, repo["host"], config["state_dir"]),
            *firstprompt.command(config, record["session"], claude, first), "--resume", record["session"],
            "--permission-mode", "dontAsk", *flags, *launchsettings.args(config["state_dir"], reviews.hook_settings(
                here), reviews.twinned(["--allowedTools", *listed], pane_path(claude)),
                record["where"]))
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
        records[name] = dict(fields, **choice, tmux=name, openedAt=stamp(now), lastInput=stamp(now),
                             **({"thread": True} if first else {}))
        prwatch.write_json(path, records)
        reviews.session_started(config, records[name], now, "reopened session")
    sessionend.forget(config, repo_name, number)          # reopened: its card no longer says it ended
    with locked(home(config, "sessions.json")):
        keep_timer()                                      # it closes the reopened window in time
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: review session {record['session'][:8]} "
                       f"reopened with its memory (tmux {name})")
    return name


def close_reopened(config, name, why="End session"):
    """Closes one reopened session now (Close on its card, or a newer session reopened in its place; why: said in
    sessions.log). True when there was one."""
    path = home(config, "reopened.json")
    with locked(path):
        records = load(path, {})
        record = records.pop(name, None)
        if record is not None:
            prwatch.write_json(path, records)
            reviews.session_ended(config, dict(record, tmux=name), why)   # under the lock: no check sees it halfway
    if record is None:
        return False
    tmux.kill(name)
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
    """Closes each reopened session stay_open_minutes after its last input (never while it owes your session an
    answer), or once Claude Code in it ended, and removes its folder; the threads' turn first (threadcarry.due():
    what your sessions and the reviews say). Returns what to log."""
    import threadcarry                                    # here, not at the top: it imports this module
    path, said = home(config, "reopened.json"), [(line, None) for line in threadcarry.due(config, now)]
    if not os.path.exists(path):
        return said
    stay = minutes(config, "stay_open_minutes") or prwatch.AUTO_DEFAULTS["stay_open_minutes"]   # 0: you opened it
    waiting = sessionend.waiting_short(config)            # a short pass in line closes an idle window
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
            if not (why := sessionend.reopened_why(config, record, tmux.alive(name), stay, now, waiting)):
                continue                                  # it stays
            reviews.session_ended(config, dict(record, tmux=name), why, now)
            if tmux.server_of(name):
                tmux.kill(name)
            del records[name]
            prwatch.write_json(path, records)
            drop_copy(config, record, reopened=True)
            said.append((f"{record.get('repo')} PR {record.get('pr')}: reopened review session closed"
                         f"{': ' + why if why.endswith(sessionend.WAITS) else ''} (tmux {name})", None))
    return said


def end_reopened(config, by):
    """Closes every reopened session now (`end-all`: the app's Quit, the uninstall)."""
    path = home(config, "reopened.json")
    if not os.path.exists(path):
        return []
    with locked(path):
        records = load(path, {})
        prwatch.write_json(path, {})
        for name, record in sorted(records.items()):
            reviews.session_ended(config, dict(record, tmux=name), f"End session from {by}")
    for name, record in sorted(records.items()):
        tmux.kill(name)
        drop_copy(config, record, reopened=True)
    return [f"{record.get('repo')} #{record.get('pr')}: reopened session closed" for record in records.values()]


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
            if close_reopened(config, reviews.reopened_name(repo_name, number), f"End session from {by}"):
                reviewowes.left(config, repo_name, number, by)   # what it owed your session then: not asked again
                return True, f"{repo_name} #{number}: reopened session closed"
            return False, f"{repo_name} #{number}: no background session"
        tmux.kill(name)
        save_sessions(config, sessions)
        reviews.session_ended(config, record, f"{'End session' if record.get('passEndedAt') else 'Stop'} from {by}")
    reviewowes.left(config, repo_name, number, by)        # what it owed your session then: not asked again
    refused(config, record)
    drop_copy(config, record)
    if record.get("passEndedAt"):
        note = recheck_ended(config, record)
        jobwait.ended(config)                             # its recheck is over: an update that waited for it tries now
        prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: " + (
            f"{noun(record)} session ended: closed from {by} (tmux {name})" if note is None
            else f"background review closed from {by} while a recheck ran (tmux {name}){note}"))
        return True, f"{repo_name} #{number}: session closed" + ("" if note is None else ", its recheck stopped" + note)
    running = readsnow.of_pass(config, record)   # before its claim goes
    note = end_pass(config, record, "stopped")
    pausepass.freed(config, record, by)                   # yours: its worker takes the next; an Update's: not now
    jobwait.ended(config)                                 # its status loop is stopped: an update that waited tries now
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {noun(record)} stopped from {by}{note}")
    for line, _ in drop_hidden(config, running, repo_name, number):
        prwatch.log_action(config["state_dir"], line)
    return True, f"{repo_name} #{number}: review stopped" + note


# ---------- Review now ----------

def review_now(config, repo, number, by="the dashboard", turn=None):
    """Review now (a card's button, `pr-watch-ctl.sh review-now`): one PR put in line for a full review
    (bin/reviews/fullreview.py; Comments only on a Not reviewed one: start-pass --full lowers it), ahead of the PRs that
    only came in (several asks in press order), also at a head reviewed before with nothing new since, within the
    size and daily limits (counted then). The
    working hours never hold it: you pressed it, so it starts now; one of its events that waits for them is taken
    into the ask. Returns (ok, message,
    start): start is True when its queue has a free slot, no start runs and the watcher is not shut down, so the
    caller runs start_now() instead of leaving the start to the next check. turn: the dashboard's, entered to put the PR in line: presses
    read GitHub side by side, then go in line in the order they came in. A PR in line already and not asked for (Go
    first on its card) is sent to the front: asked for from now, as a press, and said "moved to the front"."""
    turn = turn or contextlib.nullcontext()
    short = f"{repo['name']} #{number}"
    first = "the first check" if prwatch.interval_of(config) else "the first Check now"   # Manual: only Check now
    on, why = active(config, asked=True)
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
            return (True, *queueplace.fronted(queueplace.next_start(config, key, short, first), short))
        hurry(config, repo, number)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: background review asked for from {by}")
        return (True, *queueplace.next_start(config, key, short, first))
    if (found["queue"].get(key) or {}).get("why") == "auto":
        with turn:
            waiting = listing(config)["queue"].get(key)   # pressed twice: the first press moved it already
            if ahead(waiting):
                return True, f"{short} is queued already", False
            if waiting and waiting.get("why") == "auto":
                return hurried(waiting)
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "state,isDraft,author,additions,deletions", timeout=60)
    if pr["state"] != "OPEN" or pr["isDraft"] or pr["author"]["login"] == repo["me"]:
        what = pr["state"].lower() if pr["state"] != "OPEN" else "a draft" if pr["isDraft"] else "your own PR"
        return False, f"{short} is {what}: no review", False
    settings = prwatch.pr_settings(config, repo, pr["author"]["login"])
    lines = pr["additions"] + pr["deletions"]             # a full review reads the whole PR
    with turn:                                            # the daily limit, and the line, one press at a time
        waiting = listing(config)["queue"].get(key)       # put in line meanwhile: the same card on two pages, a push
        if ahead(waiting):
            return True, f"{short} is queued already", False
        if waiting and waiting.get("why") == "auto":
            return hurried(waiting)
        auto, text = prwatch.review_decision(config, repo, lines, hours=False, author=pr["author"]["login"],
                                             asked=True)          # you asked: Only when you ask does not count
        if not auto:
            return False, f"{short}: no review: {why_not(config, repo, lines, text)}", False
        queue(config, repo, number, lines, "auto", asked=True, full=True)
        prwatch.count_auto(config)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: background review asked for from {by}")
        return (True, *queueplace.next_start(config, key, short, first))


def reviewed_at(config, repo, number, pr):
    """The head of the last private review of this PR when it is the PR's head and of its title and description as
    they are (gh's headRefOid, title, body), else None."""
    record = localreview.record_at(config, repo, number, pr["headRefOid"], selfreview.read(config, repo["name"], number))
    return record["head"] if selfreview.up_to_date(record, pr["headRefOid"], selfreview.text_hash(pr)) else None


def review_mine(config, repo, number, by="the dashboard", turn=None):
    """Review now on the My PRs page (`pr-watch-ctl.sh review-mine`): a private review of your own PR put in line
    (bin/selfreview.py: nothing goes to GitHub), as Review now puts another's: ahead of your PRs that only came in, in
    the My PRs queue (its own slots: slots()), a full review (bin/reviews/fullreview.py) also of a head reviewed before, within
    the size and daily limits (counted then); the working hours never hold it. One in line already and not asked for (Go
    first on its card) is sent to the front of your private reviews. Returns (ok, message, start), as review_now()."""
    turn = turn or contextlib.nullcontext()
    short = f"{repo['name']} #{number}"
    first = "the first check" if prwatch.interval_of(config) else "the first Check now"
    on, why = active(config, asked=True)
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
                return (True, *queueplace.fronted(queueplace.next_start(config, key, short, first), short))
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "state,author,headRefOid,additions,deletions", timeout=60)
    if pr["state"] != "OPEN" or (pr.get("author") or {}).get("login") != repo["me"]:
        what = pr["state"].lower() if pr["state"] != "OPEN" else "not yours"
        return False, f"{short} is {what}: no private review", False
    reading = readsnow.thread_reads(config, repo["name"], number)[0]   # bin/threadread.py
    if readsnow.already_read((reading, None), pr["headRefOid"]):
        return False, f"{short}: the review answering your session reads {reading[:7]} now; its result goes there", \
            False
    lines = pr["additions"] + pr["deletions"]
    with turn:                                            # the daily limit, and the line, one press at a time
        waiting = listing(config)["queue"].get(key)
        if waiting and (in_line(waiting, hours) or waiting.get("why") == "auto"):
            hurry(config, repo, number)
            return (True, *queueplace.next_start(config, key, short, first))
        auto, text = prwatch.review_decision(config, repo, lines, hours=False, author=repo["me"], asked=True)
        if not auto:
            return False, f"{short}: no review: {why_not(config, repo, lines, text)}", False
        queue(config, repo, number, lines, "auto", asked=True, private=True, full=True)
        prwatch.count_auto(config)
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review asked for from {by}")
        return (True, *queueplace.next_start(config, key, short, first))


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
    """reviews.pass_progress() of the pass `name` runs."""
    return reviews.pass_progress(home(config, name, "status"))


def may_start(config, entry, repo, key, *, hours, quiet, plan, folder, usage, in_pass, failed, claims):
    """True when the queued `entry` may start at the next free turn: asked for, or automatic inside the working hours
    (hours); not waiting for its author (quiet), Claude's plan limit (plan) or a Usage tab limit (usage); its repo
    watched with Auto review on; its own folder free (folder), its PR not running (in_pass) or failing to start
    (failed), nor claimed by hand (claims)."""
    return bool((entry.get("why") == "auto" and hours or entry.get("asked")) and not quiet and not plan and not usage
                and repo and not autotakes.off(config, repo, entry) and not folder and key not in in_pass
                and entry["repo"] not in failed and key not in failed
                and (entry["repo"], entry.get("pr")) not in claims)


def listing(config):
    """{"active", "asks" (a Review now runs: Only when you ask), "why", "failing": {why, since, pr} while none can start
    (not logged in, tmux; setupFixes: True when the setup fixes it: startfail.none_starts()) else None, "held": {"web#77": {why, since}}, each PR whose own start fails, "sessions": {"web#77": {name, phase "reviewing"|"open", queuedAt (when its PR went in line), startedAt, endedAt (its pass's end, or None), endsAt, closesAt (None while it owes: owes True, sessionend.pass_closing()),
    asking (since when it may wait for an answer, or None), attach, progress (a running pass's progress()), reviewed
    (an ended pass's steps: only then), begun (a running private review's self-start: only then)}}, "queue":
    {"web#78": {why "auto"|"hours", at, retried (its one more try after its time limit: only then), asked (Review
    now: only then), front (Go first sent it to the front from its place in line: only then), placed (you put it in
    your own order: only then), order (its index in the queue's order, waiting ones too: only while you placed any),
    place (1 = next to start in its own queue, PR reviews or My PRs, among the ones that may start now: only for
    those), quietUntil, unanswered, open (while it waits for its author: when it starts at the latest, and the
    reviewer's comments unanswered and open; only then), pushes (a private review that waits until your pushes stop:
    only then), windowOpen (a short pass's entry only: another pass's window has its PR's name; True: idle,
    it closes at the next turn; "open": someone has it open; "owes": it owes your session an answer; "asked": your
    session wrote to it; the pass starts after it closes), folderBusy ("web#77": the pass that works in its repo's
    own folder, repos[].folder, which takes one at a time: only then), preparing ({what, at}: while the start step gets its code, bin/preparing.py: only then),
    planUntil (Claude's plan limit holds every start until its reset, bin/planlimit.py: only then), usageWait ({limit,
    until}: a limit of Settings' Usage tab holds it, bin/reviews/usagehold.py: only then)}},
    "running": ["web#77"] (the passes that run), "runs": {"prs": [...], "mine": [...]} (the
    same per queue), "atOnce": {"prs": 2, "mine": 1} (how many of each run side by side)}: the files as the last
    turn (a cycle, the time keeper) left them; never an entry for the head a running pass reads, or one reviewed
    already (shown())."""
    sessions = {}
    for name, record in load(home(config, "sessions.json"), {}).items():
        try:
            prwatch.parse_stamp(record["startedAt"])      # a start that does not read: the record is left out
            done = record.get("passEndedAt")
            sessions[f"{record['repo']}#{record['pr']}"] = {
                "name": name, "phase": "open" if done else "reviewing", "startedAt": record["startedAt"], "endedAt": done,
                "endsAt": None if done else pausepass.ends_stamp(record, config), **pausepass.listed(record),
                **(sessionend.pass_closing(config, record) if done else {"closesAt": None}),   # owes: no time
                "asking": None if done else record.get("asking"), "attach": tmux.attach_command(name),
                "session": record.get("session"), "queuedAt": record.get("queuedAt"), **({"model": reviews.model_word(record)} if "model" in record else {}),
                "progress": None if done else progress(config, name),
                **({"reviewed": finished} if done and (finished := reviews.pass_reviewed(home(config, name, "status"), record)) else {}),
                **({"begun": record["begun"]} if record.get("begun") and not done else {}),
                **({"private": True} if record.get("private") else {}), **shortpass.taken(record)}
        except (KeyError, TypeError, ValueError):         # a record written by hand: the watcher's next turn drops it
            continue
    waiting, apart, places = {}, {kind: {} for kind in shortpass.kinds()}, dict.fromkeys(prwatch.AT_ONCE_QUEUES, 0)
    hours = prwatch.working_hours(config, prwatch.clock().astimezone())["active"]   # outside them only asks start
    plan = planlimit.until(config)                        # Claude's plan limit: nothing starts before its reset
    by_name, claims = {repo["name"]: repo for repo in config["repos"]}, prwatch.live_claims(config)
    records, failed = load(home(config, "sessions.json"), {}), load(home(config, "failing.json"), {})   # its start fails
    folders, in_pass = slots(config, records)[1:]        # a folder of yours: one pass at a time; in_pass: a PR whose
    running = sorted(key for key, entry in sessions.items() if entry["phase"] == "reviewing" and not entry.get("paused"))
    entries = [entry for entry in in_order(load(home(config, "queue.json"), []), config)   # none for the head a
               if shown(config, entry, records, claims, by_name)]   # pass reads now, or one reviewed already
    ordered = any(placed(entry) for entry in entries)     # your order: each one's index in it, for the page
    for index, entry in enumerate(entries):
        quiet = prwatch.quiet_until(config, entry)
        quiet = quiet if quiet and quiet > prwatch.clock() else None
        repo = by_name.get(entry.get("repo")) or {}
        key = f"{entry['repo']}#{entry['pr']}"
        if shortpass.kind(entry):                         # a short pass: apart, never the card's Review now or
            apart[shortpass.kind(entry)][key] = {"why": entry.get("why"), "at": entry.get("at"),   # Go first
                                                 **shortpass.taken(entry),
                                                 **({"windowOpen": w} if (w := sessionend.window_wait(config, records, entry)) else {}),
                                                 **({"private": True} if entry.get("private") else {}),
                                                 **({"retried": True} if entry.get("retried") else {})}
            continue
        folder = folders.get(repo.get("folder")) if repo.get("folder") else None   # the pass in your folder
        usage = reviews.usage_wait(config, key, prwatch.clock())   # a limit of the Usage tab holds it: usageWait
        ready = may_start(config, entry, repo, key, hours=hours, quiet=quiet, plan=plan, folder=folder, usage=usage,
                          in_pass=in_pass, failed=failed, claims=claims)
        if ready:
            places[queue_of(entry)] += 1
        late = ready and prwatch.overdue(config, entry, prwatch.clock())   # goes first: waited max_wait or longer
        waiting[key] = dict(
            {"why": entry.get("why"), "at": entry.get("at")}, **({"retried": True} if entry.get("retried") else {}),
            **({"asked": True} if entry.get("asked") else {}), **({"front": True} if entry.get("front") else {}),
            **({"place": places[queue_of(entry)]} if ready else {}),
            **({"placed": True} if placed(entry) else {}), **({"order": index} if ordered else {}),
            **({"private": True} if entry.get("private") else {}), **({"waitingSince": stamp(late)} if late else {}),
            **({"quietUntil": stamp(quiet), "unanswered": entry["wait"].get("unanswered"),
                "open": entry["wait"].get("open")} if quiet else {}),
            **({"pushes": True} if quiet and entry["wait"].get("pushes") else {}), **({"planUntil": plan} if plan else {}),
            **usage, **({"folderBusy": folder} if folder and not quiet else {}), **preparing.of(config, key))
    on, why = active(config)
    failing = startfail.none_starts(failed) if on else None
    holds = {key: found for key, found in failed.items() if startfail.one_pr(key)} if on else {}   # its own start
    runs = {queue: [key for key in running if queue_of(sessions[key]) == queue] for queue in prwatch.AT_ONCE_QUEUES}
    return {"active": on, "asks": active(config, asked=True)[0], "why": why, "failing": failing, "held": holds,
            "sessions": sessions,
            "queue": waiting, "running": running, **{shortpass.listed(kind): found for kind, found in apart.items()},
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
            refused = reviews.why_refusal(call)
        except ValueError:
            call, refused = None, ""                      # never block a session on a call it cannot read
        if not refused and reviews.call_changes(call) and os.environ.get("PR_WATCH_BACKGROUND"):
            try:                                          # the newer session wins: no change from an older one
                config = prwatch.load()
                refused = newerreview.refusal(config, call.get("session_id"), os.environ.get("PR_WATCH_BACKGROUND"),
                                              newerreview.edited_file(call))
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
            when = (f"reviewing since {hhmm(entry['startedAt'])}" if entry["phase"] == "reviewing" else "done, open "
                    + ("until it answers your session" if entry.get("owes") else f"for questions until {hhmm(entry['closesAt'])}"))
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
        by = args[2] if args[1:2] == ["--by"] and args[2:] else "the uninstall"
        for record in sorted(load(home(config, "sessions.json"), {}).values(), key=lambda r: r.get("name") or ""):
            print(end(config, record["repo"], record["pr"], by=by)[1])
        for line in end_reopened(config, by):
            print(line)
        tmux.kill(TIMER)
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
