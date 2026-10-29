#!/usr/bin/python3
"""pr-watch carries each PR's threads (bin/thread/) to the side it is for, so no side watches anything: what your
session says (bin/threadreply.py) goes to the review (bin/threadreview.py), and what the review says, a private review's
result and a mark you set on the card go to the PR's ticket's Claude session through Claude Code's messaging
(bin/devsession/devsession.py, bin/devtell.py). With the PR's Auto-fix on (bin/myprs/): the open findings when a session is
first told (or you turn it on), then each new message. Off: only the findings you send from the card (Send to my
session) and the review's answers to what your session said. The one told is the session of the PR's ticket, the same
for all its PRs in the repo (bin/ticketsession.py); the review's answer to a reply goes back to the session that sent it
(bin/threadsender.py).

- due(): the turn (the review timer's, and the dashboard's read): a PR with a message not given yet, something owed
  (Stop telling, a Send), a question a closed window of its review owed (bin/reviewowes.py: its session reopened)
  or, with its Auto-fix on, a session on its ticket to tell gets one run, claimed once. First,
  a PR whose findings are all settled and whose fixes your side staged, with its Auto-push on, is pushed by PR Watch in
  the PR's one commit (bin/pushfixes.py: push_settled()), and a teammate's new comment goes to your side (bin/teamcarry.py). A PR with its
  Auto-fix on and nobody on its ticket gets its session started
  (bin/devstart.py).
- What pr-watch says by itself, a private review's result, a mark you set on the card and your pick for a finding
  gone to you, is a message of the thread like any other (bin/threadsays.py); so is its rebase of the PR, or its skip
  (bin/rebasetell.py).
- plan(): what goes to your side, as a plain function; run(): the run; spawn() starts it in a process of its own,
  pressed() at once after a press on the card.
- forget(): the threads, debates, Auto-fix, telling, Auto-push, calls and worktrees of PRs merged or closed go, and a
  ticket's checkout once all its PRs are (bin/ticketcheckouts.py).

    threadcarry.py run <repo> <pr>
"""
import functools
import os
import subprocess
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import messenger  # noqa: E402
import answerclock  # noqa: E402
from myprs import api as myprs  # noqa: E402
from checksession import api as checksession  # noqa: E402
from tickets.api import ticketauto  # noqa: E402
from devsession.api import claimwait  # noqa: E402
import devcheckouts  # noqa: E402
import ticketcheckouts  # noqa: E402
import devintro  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import handchange  # noqa: E402
from health import api as health  # noqa: E402
import needsyou  # noqa: E402
import oneturn  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import pushfixes  # noqa: E402
import reviewowes  # noqa: E402
import selfreview  # noqa: E402
import teamcarry  # noqa: E402
import tellcard  # noqa: E402
import threadreview  # noqa: E402
import threadsender  # noqa: E402
import ticketsession  # noqa: E402
import waitmark  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from netpause import api as netpause  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel


def keys(config, fixing, tells):
    """The PRs whose threads may have something to carry: a thread kept, the PR's Auto-fix on, something owed, or a
    message that did not go (held())."""
    owed = {key for key, tell in tells.items() if tell.get("owed") or tell.get("findings") or held(tell)}
    return sorted(set(thread.read(config["state_dir"])) | set(fixing) | owed)


def claimable(entry, now):
    return not entry.get("giving") or now >= prwatch.parse_stamp(entry["giving"]) + thread.AGAIN


def due(config, now, start=None, found=None, look=None, start_dev=None):
    """_due(), by one caller at a time (the page's builds and the timer would each end the same session, and log it).
    The other gets []."""
    with oneturn.alone(config, "due") as mine:
        return _due(config, now, start, found, look, start_dev) if mine else []


def _due(config, now, start=None, found=None, look=None, start_dev=None):
    """The turn: each PR with something to carry gets one run, claimed once: in a process of its own (start(repo, pr),
    else spawn()) when it has something slow to do (a message for the review, one for a session on the ticket, or the
    review's answer going back to the session that sent the reply: bin/threadsender.py), else here (what nobody takes
    is passed). The ticket's sessions are looked for (git) only while the one told no longer runs or is no longer the
    ticket's own. A message sent long enough ago is delivered or not (devtell.settle()).
    First, Auto-fix's starts of a session for a ticket nobody is on (bin/devstart.py; start_dev(repo, pr), else its
    spawn()). Returns what to log; a failure is one warning, never the turn's. Paused for the network (bin/netpause/):
    nothing, no message sent, no session started, until the pause ends."""
    if netpause.on(config["state_dir"]):
        return []
    said = []
    sessions = health.once(found)                         # Claude Code's list, once a turn, only if needed; None: none
    waits = functools.lru_cache(None)(lambda: prwatch.HOST.held(config, reviews.ANSWERING, now))   # asked at most once

    def takes(repo_name, number):                         # a message for your side would go now
        there = ticket_sessions(config, repo_name, number, sessions(), look)   # first: a stop may follow a new id
        return bool(tellable(devtell.of(config, repo_name, number), there))
    try:
        devtell.settle(config, now)
        said += checksession.due(config, now)             # a red required check: run again once, then its check session
        said += answerclock.due(config, now, sessions)    # no answer in 10 min: a nudge; in 20: red, a notification
        said += devstart.due(config, now, sessions, look, start_dev)   # nobody on the ticket: Auto-fix starts one
        for key in myprs.auto_fixes(config):              # all settled and staged: PR Watch pushes them
            pushfixes.push_settled(config, *thread.pr_of(key), now)
        teamcarry.due(config, now, takes)                 # a teammate's new comment: to your side, Auto-fix on
        handchange.ask_reviews(config, now, map(thread.pr_of, myprs.auto_fixes(config)))   # a change done, read
        fixing, tells, threads = myprs.auto_fixes(config), devtell.read(config), thread.read(config["state_dir"])
        for key in keys(config, fixing, tells):
            repo_name, number = thread.pr_of(key)
            entry, tell = threads.get(key) or {}, tells.get(key) or {}
            if repo_name is None or not claimable(entry, now):
                continue
            tell = retried(config, repo_name, number, tell, sessions)
            auto = myprs.auto_fix_on(config, repo_name, number, fixing)
            to_review = (thread.due(entry, thread.REVIEW)[0]   # or what a window owed when it ended
                         or reviewowes.unheard(config, repo_name, number, entry, now)) \
                and not threadreview.busy(config, repo_name, number)
            to_review = to_review and not waits()          # the review answering your session waits for a Usage tab limit;
            to_you = [] if held(tell) else thread.due(entry, thread.YOU)[0]   # what goes to your own session does not
            owed = bool(to_review or to_you or tell.get("owed") or tell.get("findings"))
            told = (tell.get("told") or {}).get("session")
            if not owed and (not auto or told in {one["session"] for one in sessions() or []}
                             and ticketsession.keeps(config, repo_name, number, told)):
                continue
            there = ticket_sessions(config, repo_name, number, sessions(), look)
            planned = plan(config, repo_name, number, tell, to_you, there) \
                or threadsender.split(to_you, sessions(), tell, tellable(tell, there))[0]   # answers going back
            if not (owed or planned) or not thread.claim(config["state_dir"], repo_name, number, now):
                continue
            if planned or to_review:
                (start or spawn)(repo_name, number)
            else:                                         # nothing slow, and never the review's side: the turn may
                said += run(config, repo_name, number, now, found=sessions(), look=look, review=False)   # hold a lock
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"pr-watch could not carry what your sessions and the reviews say: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])
    return said


def plan(config, repo_name, number, tell, to_you, sessions):
    """What goes to your side now, or None: (the session, what it is told in a few words, the message, the part of the
    telling it settles: "findings", "owed" or None, the finding ids it tells, True when it carries the messages for your
    side: they are given only then). In order: the findings a press owes (Send, or the PR's Auto-fix turned on), the
    line owed to one you stopped telling, then with the PR's Auto-fix on the open findings for a session told the first
    time, else the new messages for your side (with Auto-fix off only the review's answers and a debate's end or your
    pick: thread.ASKED); the messages wait for the next run behind the first three. Besides the stop's own line, none
    of it goes to a session you stopped telling or that said the PR is not its (tellable()): the findings owed
    meanwhile are dropped. A finding gone to you is never told as work to do (bin/settle/). A session not told about
    the PR before reads why it is its own and where to fix it (introduce()); PR Watch's own fixer, only the words it
    may run (devcheckouts.fixer()). sessions: ticket_sessions()'s, the ticket's own first. Writes and sends nothing."""
    (auto, push), told = switches(config, repo_name, number), (tell.get("told") or {}).get("session")
    review = settle.work(selfreview.read(config, repo_name, number), settle.of(config["state_dir"], repo_name, number))
    branch = review.get("branch") or ""
    target = tellable(tell, sessions)
    fixer = devcheckouts.fixer(config, repo_name, number, target)
    if tell.get("findings") and target:
        ids, intro = list(tell["findings"]), introduce(config, repo_name, number, review, target, tell)
        return target, ", ".join(ids), devtell.first(repo_name, number, review, branch, auto, ids, push, intro,
                                                     fixer), "findings", ids, False
    if tell.get("owed") == "stop":
        gone = next((one for one in sessions if one["session"] == tell.get("stopped") and one["messaging"]), None)
        return (gone, "stopped telling", devtell.stopped(repo_name, number, branch), "owed", [], False) if gone \
            else None
    if not target:
        return None
    ids = [str(item.get("id")) for item in findingwords.open_findings(review)]
    if auto and told != target["session"] and ids:
        intro = introduce(config, repo_name, number, review, target, tell)
        return target, ", ".join(ids), devtell.first(repo_name, number, review, branch, auto, push=push, intro=intro,
                                                     fixer=fixer), None, ids, False
    items = [one for one in to_you if auto or one.get("kind") in thread.ASKED]
    if not items:
        return None
    ids = sorted({one for item in items if item.get("kind") in (thread.RESULT, thread.CHECK)
                  for one in item.get("ids") or []})
    return (target, prwatch.short_line(" · ".join(one["text"] for one in items), 120),
            devtell.carried(repo_name, number, branch, items, auto, push,
                            introduce(config, repo_name, number, review, target, tell), fixer), None, ids, True)


def introduce(config, repo_name, number, review, target, tell):
    """Under a message's first line, for a session not told about the PR before: why the PR is its own and where to
    fix it (bin/devintro.py); "" for the one told last, once a message reached it (tell: the PR's telling)."""
    return "" if devtell.reached(tell, target["session"]) else devintro.lines(config, repo_name, number, review, target)


def switches(config, repo_name, number):
    """(the PR's Auto-fix on, PR Watch pushes the settled fixes: its Auto-push on too)."""
    auto = myprs.auto_fix_on(config, repo_name, number)
    return auto, auto and pushfixes.active(config, repo_name, number)


def carried_text(config, repo_name, number):
    """text(messages, row): the threads' messages for your side as one message to the session `row`
    (devtell.carried()), in the words of the PR's switches and of the session (devcheckouts.fixer())."""
    (auto, push), branch = switches(config, repo_name, number), selfreview.read(config, repo_name, number).get("branch")
    return lambda messages, row: devtell.carried(repo_name, number, branch or "", messages, auto, push,
                                                 fixer=devcheckouts.fixer(config, repo_name, number, row))


def reachable(sessions):
    """The ticket's own session when Claude Code's messaging reaches it, else None (the hook's way, at its next
    prompt). sessions: ticket_sessions()'s."""
    return sessions[0] if sessions and sessions[0]["messaging"] else None


def tellable(tell, sessions):
    """reachable(), unless it is the one you stopped telling or one that said the PR is not its: what pr-watch says,
    by itself or for a Send, goes to it."""
    target = reachable(sessions)
    return target if target and not devtell.stopped_for(tell, target["session"]) \
        and not devtell.refused(tell, target["session"]) else None


def held(tell):
    """True while the last message to your session did not go: what is for it waits for Tell again (no new try each
    turn) or for retried(), never dropped."""
    return (tell.get("told") or {}).get("status") in messenger.MISSED


def retried(config, repo_name, number, tell, listed):
    """A message that did not go goes again at the next look once its cause is past: the ticket's session is another
    one now (the card's name menu, a claim), or, for one not reached, another process of its session runs (a resumed
    session), never the one it missed. A send with no answer in time is never sent again (bin/reviews/tell.py).
    Its telling starts again as Tell again starts it, the open findings first (with the PR's Auto-fix on); a Send press
    it carried is owed again. Else it waits for Tell again: no new try each turn.
    Returns the telling. listed(): Claude Code's session list, read only when needed."""
    told = tell.get("told") or {}
    if told.get("status") not in messenger.MISSED:
        return tell
    kept = ticketsession.current(config, repo_name, number)
    moved = bool(kept) and kept["session"] != told.get("session")
    if not moved and told.get("status") == messenger.UNREACHED:
        row = health.newest(told.get("session"), listed())
        moved = bool(row) and row["pid"] != told.get("pid")
    if not moved:
        return tell
    devtell.change(config, repo_name, number, {"told": None})
    if told.get("pressed"):                               # a Send press: yours, owed again
        tellcard.owe(config, repo_name, number, told.get("ids") or [])
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: what did not reach "
                                            f"{told.get('name') or 'its session'} goes again")
    return devtell.of(config, repo_name, number)


def waits_for_fixer(config, repo_name, number, to_you):
    """True when a change handed for a story's PR that builds by itself has no fix session to take it yet: it waits for
    that session (the story's implementing session is never told it) instead of being passed."""
    return any(one.get("kind") == thread.CHANGE for one in to_you) and bool(
        ticketsession.of_pr(config, repo_name, number, selfreview.read(config, repo_name, number)).get("fix"))


def your_side(config, repo_name, number, to_you, now, sessions, send=None, found=()):
    """What plan() says goes to your side; what it cannot give (nobody there to take it) is passed, but while the
    ticket's session is one Auto-fix started that is not seen running yet (it waits for it). First, the review's
    answers to a reply of another session than the one told go back to it (bin/threadsender.py; found: Claude Code's
    session list); one whose send failed goes with the rest. To a session Auto-fix started, a message first names the
    PR's worktree, made for it when there is none (bin/devcheckouts.py). Returns (what to log, True when its messages
    are passed: given, or nobody to take them, except a handed change for a fix session still to come; False when they wait: behind another message, or its send failed)."""
    tell = devtell.of(config, repo_name, number)
    target = tellable(tell, sessions)
    groups, rest = threadsender.split(to_you, found, tell, target)
    if groups:
        failed = threadsender.give(config, repo_name, number, groups, carried_text(config, repo_name, number), target,
                                   send)
        to_you = [one for one in to_you if one in rest or one in failed]
    planned = plan(config, repo_name, number, tell, to_you, sessions)
    settles = {planned[3]} if planned else {"findings", "owed"}
    if "findings" in settles and tell.get("findings"):
        tellcard.owe(config, repo_name, number, tell["findings"], paid=True)
    if "owed" in settles and tell.get("owed"):
        devtell.change(config, repo_name, number, {"owed": None})
    if not planned:
        return [], not (ticketsession.unseen(config, repo_name, number)
                        or waits_for_fixer(config, repo_name, number, to_you))
    target, what, text, settles, ids, carries = planned
    if settles != "owed":                                 # not Stop telling's line: PR Watch's own gets its folder
        text = devcheckouts.with_folder(config, repo_name, number, target, text, now)
    log, mark = devtell.size(target["session"]), reviews.mark_of(text)
    status, notice = deliver(config, repo_name, number, target, text, (mark, what), send, found or None)
    devtell.record_told(config, repo_name, number, target, now, what, status, notice, log, ids, settles == "findings",
                        mark)
    if ids and status in devtell.TOOK and devcheckouts.fixer(config, repo_name, number, target):
        branchhold.take(config["state_dir"], repo_name, number, "fixes", now)   # given back by its fixes-staged
    return [], carries and status not in messenger.MISSED


def deliver(config, repo_name, number, target, text, marked, send=None, found=None):
    """(status, notice) of `text` to the session `target` through the one door (bin/reviews/tell.py), carrying
    marked = (mark, what) for the session's log and actions.log: a send with no answer in time ends as "unknown",
    not sent again (devtell.settle() reads the log later). found: Claude Code's session list, read by the door when not given."""
    mark, what = marked
    hands = reviews.TellHands(send, found)
    record = {"name": target.get("name"), "session": target.get("session"), "where": target.get("cwd"),
              "tmux": target.get("tmux"), "key": f"{repo_name} #{number}", "what": what}
    status, notice = reviews.tell(config, record, text, mark, hands)
    return (status, messenger.GONE) if status == messenger.UNREACHED else (status, notice)


def review_side(config, repo_name, number, now, hands=None):
    """The messages for the review not given yet, unless a pass of the PR runs (it answers once it ends), and before
    them the questions a window of the review owed when it ended (bin/reviewowes.py): given (bin/threadreview.py), and
    why nobody took them kept for the card. Returns what to log."""
    state_dir = config["state_dir"]
    entry = thread.of(state_dir, repo_name, number)
    (messages, end), owed = thread.due(entry, thread.REVIEW), reviewowes.unheard(config, repo_name, number, entry, now)
    if not (messages or owed) or threadreview.busy(config, repo_name, number) \
            or prwatch.HOST.held(config, reviews.ANSWERING, now):   # a Usage tab limit: given once it lifts
        return []
    said, why = threadreview.give(config, repo_name, number, owed + messages, now, hands)
    if owed:
        thread.asked_again(state_dir, repo_name, number, now)
    thread.given(state_dir, repo_name, number, thread.REVIEW, end)
    thread.nobody(state_dir, repo_name, number, why)
    return said


def run(config, repo_name, number, now=None, send=None, hands=None, found=None, look=None, review=True):
    """One run for a PR's threads: the messages not given yet carried to each side (review: also to the review's side,
    which may open its session: never in a turn that holds the sessions' lock), each side's cursor past what it took
    (your side's stays while its message did not go: held()), then the claim goes, also when a step fails.
    Returns what to log."""
    now, state_dir = now or prwatch.clock(), config["state_dir"]
    stuck = held(devtell.of(config, repo_name, number))
    to_you, end = ([], 0) if stuck else thread.due(thread.of(state_dir, repo_name, number), thread.YOU)
    try:
        said = []
        if review:
            try:
                said = review_side(config, repo_name, number, now, hands)
            except Exception as failure:                  # your side still goes
                prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: your session's message did not reach the "
                               f"review: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                               state_dir=state_dir, repo=repo_name)
        found = health.sessions() if found is None else found
        there = ticket_sessions(config, repo_name, number, found, look)
        lines, passed = your_side(config, repo_name, number, to_you, now, there, send, found)
        if passed and not stuck:
            thread.given(state_dir, repo_name, number, thread.YOU, end)
        return said + lines
    finally:
        thread.release(state_dir, repo_name, number)


def ticket_sessions(config, repo_name, number, found, look=None):
    """The sessions a run may tell about the PR: its ticket's own first, then the others on the ticket (Stop telling's
    line may be owed to one); none while the ticket's own is gone (bin/ticketsession.py)."""
    review = selfreview.read(config, repo_name, number)
    return ticketsession.told(ticketsession.chosen(config, repo_name, number, review, found, look))


def forget(config, repos):
    """_forget(), by one caller at a time: the page's builds and the timer meet the same merged PR, and each logged it.
    The other gets []."""
    with oneturn.alone(config, "forget") as mine:
        return _forget(config, repos) if mine else []


def _forget(config, repos):
    """The threads, debates, Auto-fix switch and telling of your PRs no longer open (merged or closed) in a repo read
    well (repos: the last read's, each with "mine"), and the wait marks no open PR's story has (bin/waitmark.py). A new PR
    of yours is met first: Auto-fix and Auto-push on if its ticket is Fully automatic (bin/tickets/ticketauto.py). Returns the log."""
    well = [repo for repo in repos
            if not repo.get("error") and not repo.get("stale") and not repo.get("waiting") and "mine" in repo]
    ticketauto.meet(config, well)
    cleared = waitmark.forget(config, well if len(well) == len(repos) else None)
    read = {repo["name"]: {pr["number"] for pr in repo["mine"] or []} for repo in well}
    kept = set(thread.read(config["state_dir"])) | set(settle.read(config["state_dir"])) \
        | set(myprs.known_auto_fixes(config)) | set(devtell.read(config)) | set(fixpush.read(config["state_dir"]))
    gone = sorted(key for key, (repo_name, number) in ((key, thread.pr_of(key)) for key in kept)
                  if repo_name in read and number not in read[repo_name])
    cleared += ticketcheckouts.drop_done(config, repos)
    if not gone:
        return cleared
    thread.drop(config["state_dir"], gone)
    settle.drop(config["state_dir"], gone)
    myprs.drop_auto_fixes(config, gone)
    devtell.drop(config, gone)
    ticketsession.drop(config, gone)
    devstart.drop(config, gone)
    devcheckouts.drop(config, gone)
    claimwait.drop(config, gone)
    fixpush.drop(config["state_dir"], gone)
    branchhold.drop(config["state_dir"], gone)
    needsyou.drop(config, gone)
    return cleared + [f"{key}: merged or closed, its threads with your session dropped" for key in gone]


# ---------- a run now ----------

def logged(config, repo_name, number):
    """run(), its lines in actions.log; a failure is one warning in Errors (the next turn tries what is left)."""
    try:
        for line in run(config, repo_name, number):
            prwatch.log_action(config["state_dir"], line)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: pr-watch could not carry what your session and the "
                       f"review say: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo_name)


def pressed(config, repo_name, number):
    """A press on the card (Send, Stop telling, Tell again, another session for the ticket): a run now, claimed as the
    turn claims one (the dashboard runs it in a background thread); with one running, the next turn does it."""
    if thread.claim(config["state_dir"], repo_name, number, prwatch.clock()):
        logged(config, repo_name, number)


def spawn(repo_name, number):
    """This script's run, in a process of its own that outlives the turn (a send takes up to a minute or two)."""
    subprocess.Popen([sys.executable, "-B", os.path.abspath(__file__), "run", repo_name, str(int(number))], cwd=HERE,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     start_new_session=True)


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "run" or not args[2].isdigit():
        sys.exit(__doc__)
    logged(prwatch.load(), args[1], int(args[2]))


if __name__ == "__main__":
    main()
