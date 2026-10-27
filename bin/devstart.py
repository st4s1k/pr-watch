#!/usr/bin/python3
"""Auto-fix starts the ticket's dev session itself when none exists. With a PR's Auto-fix on, open findings (none gone
to you) or a teammate's comment, and no Claude session on its ticket (bin/ticketsession.py) for 10 min
(bin/devsession/claimwait.py: a session may claim it first, "Start a new one" ends the wait), or one of yours there that is gone
or has not answered for 10 min (bin/takeover.py: it takes the PR from it), PR Watch starts one: Claude Code in a
worktree of its own of the PR's branch (<state_dir>/checkouts/.dev/<repo>-<PR>, of PR Watch's own clone, never your
checkout), in a window on PR Watch's tmux server, the open findings in its first prompt, named with the story's label
("UPL-018 · Auto-fix": bin/tickets/ticketlabels.py), else its key. It follows PR Watch's own fix skill (skills/pr-fix), never
your own skills: it debates the findings with the review, fixes and pushes per Auto-fix's rules, in don't-ask mode
with a list fixed at its start (bin/fixtools.py: the repo's build and test commands, git add, commit --amend, the push
with a lease); it becomes the ticket's session (bin/health/ counts it as yours: its window's name is no review's).
Auto-fix off starts nothing. While the PR's story builds by itself, the session is that PR's own fix session alone
(bin/fixsession.py: "ABC-121 · Fixing #199").

The card says "Auto-fix: started ABC-123's session · fixing f1, f2" with Open terminal; one that took the PR from
yours, "PR Watch's own session fixes this: no session of yours answered in 10 min". A start that cannot be made
(no clone of the repo, AT_ONCE of them running or starting, the branch gone, Claude Code not logged in, the pr-fix
skill not installed, a session that ends at once) is a call (bin/needsyou.py): an amber "needs your call" with the
reason, tried again at the next check. While your own checkout has work not on GitHub on the branch of a PR of the
ticket, the start is held (bin/devsession/fixhold.py): a call that says why, and the next turn after it is cleared starts it. A
start that finds a session of yours on the ticket by then (or Auto-fix off) stops quietly. How a session it started ends
(its window gone, or its work done: its push seen and its replies posted, or the PR given back to you) is
bin/devend.py's. Its worktree stays while the PR is open (a next start takes it up, staged work and all) and goes once
the PR is merged or closed.

- due(): the turn (bin/threadcarry.py's): the ends (bin/devend.py), then a PR that wants a session gets a start, claimed
  once per ticket and repo (bin/devsession/tiekey.py), in a process of its own (a fetch and a worktree take seconds to minutes).
- run(): the start (bin/devhands.py: its git, tmux and login steps); card(): the telling line's words;
  call(): the needs-your-call; window(): Open terminal's; drop(): merged or closed.

Kept in <state_dir>/devstarts.json: {ticket in a repo (bin/devsession/tiekey.py): {"pr": "<repo>#<PR>", "ticket", "state":
"starting" | "started" | "failed" | "held" | "ended", "at", "why", "because": why it took the PR from yours, "tmux",
"session", "name", "where", "ids": what it told, "gone": PR merged/closed, "done": {"why", "at"}: its work done
(bin/devend.py), "fix", "story", "toldPush": a PR's own fix session's (bin/fixsession.py)}}.

    devstart.py run <repo> <pr> <state folder>

Why: the maintainer (2026-10-07), on a card with Auto-fix on and a grey "No Claude session on <branch>: the next one
you open there is told at its first prompt", nothing happening: "also again unclear ... autofix is on, no terminal
session, no communication seems to be going on", then "queue it".
"""
import os
import sys
import traceback
import uuid
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
from devsession.api import claimwait  # noqa: E402
import devhands  # noqa: E402
import devtell  # noqa: E402
from devsession.api import fixhold  # noqa: E402
import fixsession  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
from tickets.api import ticketlabels  # noqa: E402
import ticketsession  # noqa: E402
from devsession.api import tiekey  # noqa: E402
from core import checkround, files, tmux, usagewait  # noqa: E402
from health import api as health  # noqa: E402
from settle import api as settle  # noqa: E402
from tickets import api as tickets  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
FILE = "devstarts.json"                                # in the state folder
AT_ONCE = 3                                            # sessions Auto-fix started that run at once
CALLS = {"failed": "Auto-fix could not start {label}'s session: {why}",   # call()'s words, by the start's state
         "held": fixhold.START}
STARTING = timedelta(minutes=20)                       # a start not done by then is over (its process died)
INTRO = ("pr-watch started this session for {label}: Auto-fix is on for {repo} #{pr} and {why}. "
         "You work in a worktree of {branch} made for you ({where}), never the person's own checkout; they may watch "
         "here (Open terminal on the PR's My PRs card). {role} Fix, answer and push with the {skill} skill, pr-watch's "
         "own rules: never the person's own skills or workflow, which are tied to their folders. This session runs in "
         "don't-ask mode, its list fixed at its start: what is not on it is refused, and nothing waits for the person "
         "(the skill's \"Your commands\"). pr-watch's folder, $PRW in that skill: {prw}")
ROLE = ("From now on you are {label}'s dev session in {repo}: pr-watch tells you about every PR of it in {repo}, and a "
        "message about another PR of it names a worktree made for that PR: work on it there.")


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return tiekey.read(path(config))


def change(config, ticket, value):
    tiekey.put(path(config), ticket, value)


def stamp(now):
    return now.strftime(prwatch.STAMP)


def window_name(repo_name, number):
    return f"{devhands.PREFIX}{repo_name}-{int(number)}"


def label_of(ticket, repo_name, number):
    """The ticket's name in the words: the PR's own key for a PR's own fix session (bin/fixsession.py), else its story,
    else the PR."""
    return (ticket.get("fix") and ticket.get("own")) or ticket["ticket"] or f"{repo_name} #{int(number)}"


def session_name(config, label):
    """The name of the session it starts: the story's label (bin/tickets/ticketlabels.py), else `label` (label_of()); a
    session named for another story is never the ticket's (bin/ticketsession.py)."""
    labels = ticketlabels.of(config, label)
    return f"{labels[0] if labels else label} · Auto-fix"


# ---------- the turn ----------

def claim(config, ticket, pr_key, label, now, need, held=None):
    """The ticket's start, claimed once: "claimed" when none of it runs, starts (one STARTING old is over) or ended
    (unless it takes the PR from yours: need["takes"], or is a Fully automatic PR's fix session started again:
    need["again"]), its last failure was before the last check started, and fewer than AT_ONCE others run or start;
    "full" when that many do (the caller keeps it as a failed start: tried again at the next check); "held" when it
    would be claimed but your checkout holds a PR of the ticket (`held`: why, bin/devsession/fixhold.py), kept as a held start (a
    call; the next turn looks again), the first time for that why; else None."""
    with files.locked(path(config)):
        data = read(config)
        kept = data.get(ticket) or {}
        if health.live(kept) is not False or kept.get("state") == "ended" and not (need["takes"] or need.get("again")) \
                or waits(config, kept, now):
            return None
        if held:
            return hold(config, data, ticket, pr_key, label, held, now)
        if sum(health.live(one) is not False or waits(config, one, now) and one.get("state") == "starting"
               for other, one in data.items() if other != ticket) >= AT_ONCE:
            return "full"
        files.write_json(path(config), {**data, ticket: {"pr": pr_key, "ticket": label, "state": "starting",
                                                         "at": stamp(now), **({"because": need["why"], "said": need[
                                                             "said"]} if need["takes"] else {})}})
    return "claimed"


def hold(config, data, ticket, pr_key, label, why, now):
    """claim()'s held start, under its lock (data: the records read), written only when its why is new. Returns "held"
    then (the caller logs it and notifies its call), else None."""
    if (data.get(ticket) or {}).get("state") == "held" and data[ticket].get("why") == why:
        return None
    files.write_json(path(config), {**data, ticket: {"pr": pr_key, "ticket": label, "state": "held",
                                                     "at": stamp(now), "why": why}})
    return "held"


def waits(config, kept, now):
    """True while a start of the ticket is under way (less than STARTING old: a session's own wait), or failed since
    the last check started (tried again at the next check: core/checkround.py)."""
    starting = kept.get("state") == "starting" and now < prwatch.parse_stamp(kept["at"]) + STARTING
    return starting or kept.get("state") == "failed" and not checkround.due(config["state_dir"], kept.get("at"))


def due(config, now, found, look=None, start=None):
    """The turn: each PR whose ticket wants a session (takeover.need()) gets a start claimed for the ticket, in a
    process of its own (start(repo, pr), else spawn()); a call that no longer stands goes. found(): Claude Code's
    session list (None: no list on this Mac, nothing starts). Returns what to log; a failure is a warning."""
    import devend                                         # here: it imports this module
    from devsession import stale                          # here: it imports devend
    try:
        return devend.due(config, now, found) + stale.due(config, now, found) + starts(config, now, found, look, start)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", "Auto-fix could not start the dev sessions it owes: "
                       + prwatch.one_line(failure, 200), detail=traceback.format_exc(), state_dir=config["state_dir"])
        return []


def starts(config, now, found, look, start):
    """due()'s starts, the PRs whose Auto-fix is on in turn. Returns what to log."""
    import devend                                         # here: it imports this module
    said, holds = [], {}
    for key in sorted(myprs.auto_fixes(config)):
        repo_name, number = thread.pr_of(key)
        listed = found() if repo_name and myprs.auto_fix_on(config, repo_name, number) else None
        if listed is None:                                # off, or no session list on this Mac
            continue
        review = selfreview.read(config, repo_name, number) or {}
        ticket = ticketsession.of_pr(config, repo_name, number, review)
        if not ticket["key"]:                             # Jira still asked for the story
            continue
        if tickets.start_record(config["state_dir"], ticket["ticket"]).get("state") == "starting":
            continue                                      # My tickets is starting its session
        label = label_of(ticket, repo_name, number)
        chosen = ticketsession.chosen(config, repo_name, number, review, listed, look, now)
        need = takeover.need(config, repo_name, number, review, chosen, ticket["key"],
                             read(config).get(ticket["key"]) or {}, now, listed)
        if not need or not need["wait"]:
            claimwait.clear(config, ticket["key"])
        if need and need["wait"] and not claimwait.ready(config, ticket["key"], now):   # one may claim it first
            continue
        if need and prwatch.HOST.held(config, usagewait.AUTOFIX, now):   # a limit of the Usage tab: nothing is claimed,
            continue                                      # the next check asks again
        if need and ticket["key"] not in holds:          # your work not on GitHub: once per ticket a turn
            holds[ticket["key"]] = fixhold.first(config, takeover.prs_of(config, ticket["key"]))
        held = need and holds[ticket["key"]]
        claimed = claim(config, ticket["key"], key, label, now, need, held) if need else \
            forgive(config, ticket["key"], key)
        if claimed == "full" and devend.free_place(config, now, listed):   # an idle session gives up its place
            claimed = claim(config, ticket["key"], key, label, now, need, held)
        if claimed == "held":
            said.append(f"{repo_name} #{number}: Auto-fix holds {label}'s session: {held}")
            import needsyou                               # here: it reads this module
            needsyou.announce(config, repo_name, number)
        elif claimed == "full":
            failed(config, ticket["key"], key, label, f"{AT_ONCE} sessions Auto-fix started run already: end one, or "
                   + ("give the PR a session of yours on its card" if ticket.get("fix") else
                      f"open one yourself on {label}"), now, repo_name, number)
        elif claimed:
            (start or (lambda *pr: spawn(config, *pr)))(repo_name, number)
            said.append(f"{repo_name} #{number}: Auto-fix starts {label}'s session ({need['why']})")
    return said


def forgive(config, ticket, pr_key):
    """A failed or held start of this PR's that no longer stands (a session came, Auto-fix went off, nothing left
    open) goes: its call with it."""
    kept = read(config).get(ticket) or {}
    if kept.get("state") in CALLS and kept.get("pr") == pr_key:
        change(config, ticket, None)


def spawn(config, repo_name, number):
    """This script's run, in a process of its own that outlives the turn (devhands.spawn())."""
    devhands.spawn(os.path.abspath(__file__), config["state_dir"], repo_name, str(int(number)))


# ---------- the start ----------

def run(config, repo_name, number, now=None, hands=None):
    """The start of the PR's ticket's session, claimed by due(): (True, what it did) or (False, why). A why is kept
    as the ticket's failed start: a call on the card, notified once; what broke unforeseen is also a warning in
    Errors. Its record is written only while the claim is still this run's."""
    hands = hands or devhands.Hands()
    review = selfreview.read(config, repo_name, number) or {}
    ticket, key = ticketsession.of_pr(config, repo_name, number, review), thread.key_of(repo_name, number)
    label, ids = label_of(ticket, repo_name, number), takeover.open_ids(config, repo_name, number, review)
    labels = takeover.comments(config, repo_name, number)
    claimed = (read(config).get(ticket["key"]) or {}) if ticket["key"] else {}
    if claimed.get("state") != "starting" or claimed.get("pr") != key:
        return False, "not claimed"
    handed = takeover.changes(config, repo_name, number)   # a change handed to it: Solve's conflict among them
    if not ids and not labels and not handed and not (ticket.get("fix") and takeover.checks(config, repo_name, number)):
        settle_claim(config, ticket["key"], claimed, None)   # all settled meanwhile: nothing to start
        return False, "nothing to fix"
    try:
        where, session, name = begin(config, repo_name, number, review, ticket, claimed, label, ids, labels,
                                     now or prwatch.clock(), hands)
    except Exception as failure:
        refused = isinstance(failure, devhands.Refused)
        why = str(failure) if refused else f"it broke: {prwatch.one_line(failure, 160)}"
        if not refused:
            prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: Auto-fix's start of {label}'s session broke: "
                           f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                           state_dir=config["state_dir"], repo=repo_name)
        return failed(config, ticket["key"], key, label, why, now or prwatch.clock(), repo_name, number, claimed) \
            if why else (False, "no longer wanted")
    settle_claim(config, ticket["key"], claimed, {**claimed, "state": "started", "session": session, "name": name,
                                                  "at": stamp(now or prwatch.clock()), "where": where,
                                                  "tmux": window_name(repo_name, number), "ids": ids + labels,
                                                  **fixsession.marks(ticket)})
    because = claimed.get("because") or takeover.NOBODY
    prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: Auto-fix started {label}'s session in {where} "
                                            f"(tmux {window_name(repo_name, number)}, {because}), told "
                                            f"{', '.join(ids + labels)}")
    return True, f"started {label}'s session"


def settle_claim(config, ticket, claimed, value):
    """The ticket's record set to `value` (None: none) while it is still the claim `claimed`; True when it was."""
    with files.locked(path(config)):
        data = read(config)
        if data.get(ticket) != claimed:
            return False
        data.pop(ticket, None)
        files.write_json(path(config), {**data, **({ticket: value} if value else {})})
    return True


def begin(config, repo_name, number, review, of, claimed, label, ids, labels, now, hands):
    """The steps of a start, cheapest first: (its folder, its session id, its name). Raises Refused with why (an
    empty why: no longer wanted, the claim gone); the findings it was to carry are untold again when its window did not
    start. One that takes the PR from a session of yours takes its ticket (bin/takeover.py: handover()). of: the PR's
    ticket (ticketsession.of_pr())."""
    import handgrants                                     # here: it imports this module
    import pushfixes                                      # here: it imports needsyou, which reads this module
    ticket, (role, name) = of["key"], fixsession.started(config, of, repo_name, number) if of.get("fix") else (
        ROLE.format(label=label, repo=repo_name), session_name(config, label))
    branch, repo = devhands.branch_of(review), devhands.watched(config, repo_name)
    hands.ready(config, now)
    where = hands.worktree(config, repo, number, branch)
    session = str(uuid.uuid4())
    text = INTRO.format(label=label, repo=repo_name, pr=int(number), why=claimed.get("said") or takeover.NOBODY,
                        branch=branch, where=where, role=role, skill=devhands.SKILL, prw=prwatch.REPO_DIR) + "\n\n" + \
        takeover.first(repo_name, number, settle.work(review, settle.of(config["state_dir"], repo_name, number)),
                       branch, ids, labels, push=pushfixes.active(config, repo_name, number))
    own = ticketsession.read(config).get(ticket) or {}
    if read(config).get(ticket) != claimed or not myprs.auto_fix_on(config, repo_name, number) \
            or not takeover.stands(config, repo_name, number, own, claimed, now):
        settle_claim(config, ticket, claimed, None)    # meanwhile: claimed again, off, or a session of yours on it
        raise devhands.Refused("")
    told = {"session": session, "name": name, "cwd": where, "repo": repo_name}   # before it starts: the hook at its
    devtell.remember(config, repo_name, number, told, now, f"its first prompt: {', '.join(ids)}", "prompt", ids=ids)
    handgrants.lend_open(config, repo_name, number, session)    # the open hands lend it their commands too
    limits = devhands.pr_limits(config, where, branch, session)
    try:                                                                         # first prompt then adds nothing
        hands.launch(config, repo, window_name(repo_name, number), where, session, name, text, limits,
                     rules=devhands.pr_rules(config, where, limits))
    except Exception:
        untell(config, repo_name, number, session, ids)
        raise
    takeover.handover(config, ticket, {"session": session, "name": name}, claimed.get("because") or takeover.NOBODY,
                      now)
    if of.get("fix"):                                     # the story's session hears it started, and hands it the PR
        fixsession.begun(config, of, repo_name, number, name)
    return where, session, name


def untell(config, repo_name, number, session, ids):
    """The findings a start told `session` did not reach a session after all: Send is back for them."""
    if (devtell.of(config, repo_name, number).get("told") or {}).get("session") == session:
        devtell.change(config, repo_name, number, {"told": None})
    thread.untold(config["state_dir"], repo_name, number, ids)


def failed(config, ticket, pr_key, label, why, now, repo_name, number, claimed=None):
    """A start that could not be made: kept as the ticket's failed start (while `claimed` is still its claim, when
    given), in actions.log, notified once as a call."""
    import needsyou                                       # here: it reads this module
    value = {"pr": pr_key, "ticket": label, "state": "failed", "at": stamp(now), "why": why}
    if claimed is not None and not settle_claim(config, ticket, claimed, value):
        return False, why
    if claimed is None:
        change(config, ticket, value)
    prwatch.log_action(config["state_dir"], f"{repo_name} #{number}: Auto-fix could not start {label}'s session: {why}")
    needsyou.announce(config, repo_name, number)
    return False, why


# ---------- the card ----------

def of_ticket(config, repo_name, number, review):
    """The PR's ticket's start, or {}."""
    ticket = ticketsession.of_pr(config, repo_name, number, review)
    return (read(config).get(ticket["key"]) or {}) if ticket["key"] else {}


LOST_LINE = ("ended", "telling", "no messaging")        # lines that would hide the session that lives


def card(config, repo_name, number, review, tell, ids):
    """The telling line (tellcard.card()'s `tell`) with what Auto-fix's start did for the PR's ticket: "starting" or
    "start failed" with why while nobody is on the ticket; "started" with what it fixes (`ids`) while nobody is, or
    while it is the one told, and while its window lives whatever the ticket's session line says (ended, or another
    session told); else `tell` as it is (Stop telling's words, another session's)."""
    kept = of_ticket(config, repo_name, number, review)
    state, shown, live = kept.get("state"), tell.get("state"), health.live(kept)
    if shown == "none" and state in ("starting", "failed"):
        return dict(tell, state="start failed" if state == "failed" else "starting", why=kept.get("why"))
    if live is not False and shown == "telling" and tell.get("session") == kept["session"]:
        return dict(tell, state="started", ids=ids, because=kept.get("because"))
    own_end = shown == "ended" and (tell.get("ended") or {}).get("name") == kept.get("name")   # its own end: a window stuck at a prompt is not it running
    if live is not False and (shown == "none" or shown in LOST_LINE and not own_end and tmux.alive(kept["tmux"])):   # it lives: its line and terminal stay
        return dict(tell, state="started", ids=ids, because=kept.get("because"), session=kept["session"],
                    name=kept.get("name"), tmux=kept["tmux"])
    return tell


def call(config, repo_name, number):
    """[{"key", "id", "text"}]: the call of a start that failed or is held for this PR, while its Auto-fix is on."""
    if not myprs.auto_fix_on(config, repo_name, number):
        return []
    key = thread.key_of(repo_name, number)
    return [{"key": f"start:{ticket}:{kept.get('why')}", "id": "", "text": CALLS[kept["state"]].format(
        label=kept.get("ticket"), why=kept.get("why"))}
            for ticket, kept in read(config).items() if kept.get("pr") == key and kept.get("state") in CALLS]


def window(config, repo_name, number):
    """Open terminal's session for the PR: {"name", "session", "attach"} of the one Auto-fix started for its ticket
    while its window runs, else None."""
    kept = of_ticket(config, repo_name, number, selfreview.read(config, repo_name, number))
    if health.live(kept) is False or not tmux.alive(kept["tmux"]):
        return None
    return {"name": kept["tmux"], "session": kept["session"], "attach": tmux.attach_command(kept["tmux"])}


# ---------- merged or closed ----------

def drop(config, keys):
    """The starts and worktrees of PRs merged or closed ("<repo>#<PR>") go; a session that still runs is the ticket's
    (its other PRs): it stays, and its worktree goes once it ends (bin/devend.py)."""
    starts_of = {kept.get("pr"): (ticket, kept) for ticket, kept in read(config).items()}
    for key in keys:
        ticket, kept = starts_of.get(key, (None, {}))
        if kept.get("state") == "started":                # word: a dead one too, devend.ended() closes its window and grants
            change(config, ticket, dict(kept, gone=True))
            continue
        devhands.drop_worktree(config, *thread.pr_of(key))
        if ticket:
            change(config, ticket, None)


def main():
    args = sys.argv[1:]
    if len(args) != 4 or args[0] != "run" or not args[2].isdigit():
        sys.exit(__doc__)
    config = prwatch.load()
    if devhands.same_state(config, args[3]):
        run(config, args[1], int(args[2]))


if __name__ == "__main__":
    main()
