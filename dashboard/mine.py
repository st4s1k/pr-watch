"""My PRs on the server: the cards, from the cards the watcher's check read (bin/cardread.py).

The check is the one place that decides: a PR of yours that needs a private review (new, or pushed or edited since
its last one, or its ticket changed in Jira since or a reference repo changed a file it read: "changedSince",
bin/selfticket.py, bin/selfrefs.py) is queued by that same check,
right after it wrote the cards (bin/mineevent.py), so until then its card says "Starts by itself", never Review now.
In Manual only Check now checks, so Review now stays.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
from myprs import api as myprs  # noqa: E402
import autohandled  # noqa: E402
import checkpass  # noqa: E402
from health import api as health  # noqa: E402
import localreview  # noqa: E402
import mergefacts  # noqa: E402
import minereview  # noqa: E402
import needsyou  # noqa: E402
import ownerclash  # noqa: E402
import owners  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
from rebase import api as rebase  # noqa: E402
from cards.api import recency  # noqa: E402
import selfmark  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
import sessionlive  # noqa: E402
import sessionend  # noqa: E402
import shortpass  # noqa: E402
import threadcard  # noqa: E402
import threadsays  # noqa: E402
import waitmark  # noqa: E402
from automerge import api as automerge  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from handed import api as handedchanges  # noqa: E402
import solveconflict  # noqa: E402
import ticketfacts  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from tickets import api as tickets  # noqa: E402
from waits import api as waits  # noqa: E402


ON_IT = ("telling", "no messaging", "started")           # the states of the session told that are on the PR (ui/minemove/)
NOT_ON_IT = ("failed", "not delivered", "not reached", "held")   # its last message did not reach it, or it waits for you
CHECK_OWNERS = ("on it", "sent", "stuck", "approval")    # the owners of a failing check that are a session at work


def hands_over(config, active):
    """True when the checks queue your PRs' private reviews by themselves: automatic review starts sessions (active:
    background.active()) and My PRs' Auto review is on (bin/minereview.py), the watcher is not shut down and not in
    Manual (there only Check now checks; a check_interval that is not a number: nothing is checked), and the
    dashboard is no dry run (DRY_RUN=1)."""
    if os.environ.get("DRY_RUN") == "1":
        return False
    try:
        manual = not prwatch.check_interval_now(config)
    except (TypeError, ValueError):
        return False
    return bool(active) and minereview.on(config) and not manual and not prwatch.off_state(config)


def handed(read):
    """True for a repo whose cards the last check read well, not kept from before."""
    return not read.get("error") and not read.get("stale")


def starts_by_itself(config, repo, pr, hands):
    """True for a card the check that read it queues at its end (hands: hands_over()): its head not seen yet
    (selfnews.unseen), within its switches and limits, or outside the working hours (it waits for them)."""
    return bool(hands and repo and selfnews.unseen(config, repo["name"], pr["number"], pr["head"])
                and autohandled.allowed(config, repo, dict(pr, author=repo["me"])))   # your own rules


def title_switches(config):
    """My PRs' flow, as the page reads it: Private review, Auto-fix, Auto-push and Auto-merge."""
    return {"autoFix": {"on": myprs.auto_fix_enabled(config)}, "autoPush": {"on": fixpush.enabled(config)},
            "mineReview": {"on": minereview.on(config)}, "autoMerge": {"on": automerge.on(config)}}


def ticket_of(pr):
    """The ticket a PR names: the first key of its branch, else of its title (bin/ticketfacts.py); None for none. My PRs
    groups its cards by it."""
    return next(iter(ticketfacts.named("branch", pr.get("branch")) + ticketfacts.named("title", pr.get("title"))), None)


def deciders(state_dir, key):
    """Who decides each question for others that blocks the PR's ticket (My PRs' Ready point 5); none with no ticket.
    The review's own (an architecture against a decision) counts there already, from its verdict."""
    return [one["role"] for one in tickets.blocking_questions(state_dir, key) if one.get("by") != "review"] if key else []


def cards(config, repos, sessions, past):
    """The My PRs page: your open PRs in the watched repos (read with the others, no GitHub call of its own), each
    with its private review (bin/selfreview.py: findings, fixed, marks), whether that review is of its head and of
    the title and description it read ("current"; "edited": of its head, but the watcher saw them changed since:
    the cards' read never reads the descriptions), its pass running or in line, "startsByItself" (the check that
    read it queues it: no Review now), its
    own Auto-fix switch (bin/myprs/; None while Auto-fix is off) the threads of its findings (dashboard/threadcard.py), where each finding's debate stands (bin/settle/: its
    line, and the card's top line), its Auto-push (bin/pushfixes.py: the switch, pushed or why not), what
    waits for your call (bin/needsyou.py: of the review of its head alone, and the comments left to you) and its
    teammates' open comments with your session's word on each and change requests ("fromReviewers":
    bin/teamcomments/, read by the check), Merge's line while it is on ("merge": bin/automerge/, its facts
    bin/mergefacts.py), its story's wait mark ("wait": bin/waitmark.py, its "after": the PR it merges after) and the changes the ticket's session handed its
    fix session ("handed": bin/handed/), and who a Solve gave its conflict ("solve": bin/solveconflict.py).
    Each card's state is kept for the state map (bin/tickets/prkeep.py).
    past(repo name, number): the card's closed session; activeAt: when the PR last moved (recency.py), the order within its group. Nothing of it is on
    GitHub."""
    found, hands = [], hands_over(config, sessions["active"])

    listed = health.once()                                # Claude Code's session list: once, and only if a card needs it
    by_name = {repo["name"]: repo for repo in config["repos"]}
    team = (teamcomments.found(config["state_dir"]), teamcomments.marked(config["state_dir"]),   # read once, not
            teamcomments.words(config["state_dir"]))                                       # per card
    merges = automerge.records(config["state_dir"]) if automerge.on(config) else {}
    rebased_since = automerge.compared(config["state_dir"]) if automerge.on(config) else {}   # approvals' compares
    marks = waits.read(config["state_dir"])
    fixers, clashes = ownerclash.fix_sessions(config), []
    for repo in repos:
        records = selfreview.records(config, repo["name"])
        rebased = rebase.results(prwatch.HOST, config, repo["name"])
        stack = [dict(pr, cross=pr.get("fork")) for pr in repo.get("mine") or []]   # as bin/rebase/ reads them
        for pr in repo.get("mine") or []:
            key, record = f"{repo['name']}#{pr['number']}", records.get(pr["number"])
            record = localreview.record_at(config, by_name.get(repo["name"]), pr["number"], pr["head"], record)
            conflict = rebase.conflict_card(prwatch.HOST, config, repo["name"], pr["number"], pr["head"])   # the conflict check's
            if conflict and not pr.get("behindMain"):    # trial merge: in conflict before GitHub says so
                pr = dict(pr, behindMain={"branch": conflict["branch"], "main": conflict["main"], "forked": None,
                                          "conflicts": True})
            pr = dict(pr, ci=checkpass.card(config, repo["name"], pr))   # what a failing-check pass found
            running, queued = sessions["sessions"].get(key), sessions["queue"].get(key)
            if running and running.get("asking"):
                running = sessionlive.unasked(running, listed())   # a window that shows work is not asking
            current = selfreview.up_to_date(record, pr["head"])
            push = pushfixes.card(config, repo["name"], pr["number"], record, pr["head"])
            queues = not (running or queued or current) and starts_by_itself(config, by_name.get(repo["name"]), pr,
                                                                             hands and handed(repo))
            debates = settle.card((record or {}).get("findings"), settle.of(config["state_dir"], repo["name"],
                                                                            pr["number"]))
            calls = needsyou.of(config, repo["name"], pr["number"], record, pr["head"], current, listed)
            reviewers = teamcomments.card(config["state_dir"], repo["name"], pr["number"], *team)
            wait = dict(waitmark.card(config, marks, repo["name"], pr["number"], records.get(pr["number"]) or pr),
                        after=waits.after_of(config["state_dir"], key))   # the PR it merges after
            thread, solve = threadcard.of(config, repo["name"], pr["number"], record, listed), solveconflict.card(
                config, repo["name"], pr)
            handed_now = listed_changes(handedchanges.card(config["state_dir"], repo["name"], pr["number"], pr["head"]),
                                        solve)
            unpushed = handedchanges.rebased(config["state_dir"], repo["name"], pr["number"], pr["head"], prwatch.clock())
            facts = mergefacts.of(pr, record, calls, reviewers, mergefacts.reviewing(sessions, key),
                                  mergefacts.rebased(rebased.get(pr["number"]), pr["head"]),
                                  waits.waits_for(wait["mark"]), automerge.same_as(rebased_since, key, pr["head"]),
                                  wait["after"])
            merge = automerge.line(config, merges, repo["name"], facts, repo.get("branch"))
            live = sessionlive.card(config, repo["name"], pr["number"], running, listed, prwatch.clock())
            fixing = next((one["name"] for one in live if one.get("fix")), None)
            who = ready_owners(config, repo["name"], thread, solve, bool(push["on"]), fixing)
            clashes += ownerclash.card_clashes(config, repo["name"], pr["number"], who["fixer"], thread, fixers)
            found.append(dict(pr, repo=repo["name"], conflict=conflict, review=record, background=running,
                              past=past(repo["name"], pr["number"]), queued=queued,
                              **shortpass.queued(sessions, key), stale=bool(repo.get("stale")),
                              current=current, edited=selfreview.edited(record, pr["head"]),
                              changedSince=myprs.changed_words(record) if selfreview.current(record, pr["head"])
                              else None,
                              startsByItself=queues,
                              rebase=rebase.result_card(rebased.get(pr["number"]), pr["head"]),
                              follows=follows(stack, pr["number"], rebased),
                              thread=thread, ready=myprs.ready(
                                  dict(facts, current=current, rebased=unpushed, callIds=[one["id"] for one in calls],
                                       waitsWhat=(wait["mark"] or {}).get("what"),
                                       questions=deciders(config["state_dir"], ticket_of(pr))),
                                  record, repo.get("branch"), stack, who,
                                  [one for one in handed_now if not one["done"] and not one["closed"]], merge),
                              settle=pushfixes.top(debates, push, open_on_card(facts, handed_now, conflict)), fixPush=push,
                              calls=calls, merge=merge,
                              autoFix=myprs.auto_fix_switch(config, repo["name"], pr["number"]),
                              activeAt=recency.last(pr), fromReviewers=reviewers, wait=wait, ticket=ticket_of(pr),
                              handed=handed_now,
                              solve=solve, unpushed=unpushed,
                              live=live))
    tickets.keep_pr_states(config["state_dir"], found, {repo["name"]: repo.get("fetchedAt") for repo in repos})
    ownerclash.report_cards(prwatch.HOST, config, clashes, [repo["name"] for repo in repos])
    return found


def open_on_card(facts, handed, conflict):
    """How many things besides the review's findings are open on a card: teammates' comments, handed changes not done
    or closed, a conflict with main. Any of them and the card is not "all agreed"."""
    stuck = (facts.get("behindMain") or {}).get("conflicts") or facts.get("mergeable") == "CONFLICTING" or conflict
    return int(facts.get("comments") or 0) + sum(1 for one in handed if not one["done"] and not one["closed"]) \
        + (1 if stuck else 0)


def listed_changes(handed, solve):
    """The handed changes the card lists. While a Solve is on the conflict, its open change is the conflict's row,
    not a row of its own: one piece of work, one row."""
    return [one for one in handed
            if not (solve and one["by"] == solveconflict.BY and not one["done"] and not one["closed"])]


def ready_owners(config, repo_name, thread, solve, push_on=False, live_fixer=None):
    """Who must act on what a PR of yours lacks to be ready (myprs.ready): the session told while it is on the PR
    ("fixer"), the session on each failing check ("checks": {name: who}), who resolves the conflict (its conflict session,
    else you), who rebases it (PR Watch while Auto-rebase is on, else the fixer) and whose push the fixes wait for
    ("pusher": the fixer while Auto-push is on, else you); "you" when no session is on it. live_fixer: the short name of
    the fix session that lives on the PR (its line, sessionlive.card()): it is the fixer whatever its last message said."""
    told = (thread or {}).get("tell") or {}
    fixer = "you"
    if told.get("state") in ON_IT and (told.get("told") or {}).get("status") not in NOT_ON_IT:
        fixer = owners.short(told["name"], repo_name) if told.get("name") else "the session Auto-fix started"
    on_checks = {key[len("check:"):]: one["who"] for key, one in ((thread or {}).get("owners") or {}).items()
                 if key.startswith("check:") and one.get("kind") in CHECK_OWNERS}
    fixer = live_fixer if fixer == "you" and live_fixer else fixer
    return {"fixer": fixer, "checks": on_checks,
            "conflict": owners.short(solve["who"], repo_name) if solve else "you",
            "rebase": "PR Watch" if rebase.on(config) else fixer, "pusher": fixer if push_on else "you"}


def follows(stack, number, rebased):
    """The PR this one is built on, when pr-watch's push of it may have left this one behind (Rebase now on its card
    moves it: bin/rebase/), else None."""
    push = rebase.waits_on(stack, next(pr for pr in stack if pr["number"] == number), rebased)
    return push["number"] if push else None


def mark_finding(config, request):
    """mark-finding: a finding's box on its card (selfmark.mark(), by hand: final), your session told
    (threadsays.marked(), with the PR's Auto-fix on), and its finished review's window ended when that left nothing
    open (sessionend.now()); a pick for a finding gone to you: pick_fix(). (ok, message)."""
    name, number, finding = str(request.get("repo") or ""), request.get("pr"), str(request.get("id") or "")
    if not any(repo["name"] == name for repo in config["repos"]) or not isinstance(number, int):
        return False, "which PR?"
    if request.get("mark") in settle.PICKS:
        return pick_fix(config, name, number, finding, settle.PICKS[request["mark"]])
    ok, message = selfmark.mark(config, name, number, finding, request.get("mark"), by_hand=True)
    if ok:
        threadsays.marked(config, name, number, finding, request.get("mark"))
        sessionend.now(config, name, number)              # its last open finding: the review's window ends now
    return ok, message


def pick_fix(config, name, number, finding, side):
    """Your pick for a finding the review and your session did not agree on: that side's fix is agreed (bin/settle/),
    and your session told to build it (threadsays.picked(), also with the PR's Auto-fix off). (ok, message)."""
    ok, message = settle.pick(config["state_dir"], name, number, finding, side, prwatch.clock())
    if ok:
        threadsays.picked(config, name, number, finding, side,
                          (settle.of(config["state_dir"], name, number).get(finding) or {}).get("fix"))
    return ok, f"{name} #{number}: {message}"
