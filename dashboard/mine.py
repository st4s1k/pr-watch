"""My PRs on the server: the cards, from the cards the watcher's check read (bin/cardread.py).

The check is the one place that decides: a PR of yours that needs a private review (new, or pushed or edited since
its last one) is queued by that same check, right after it wrote the cards (bin/mineevent.py), so until then its card
says "Starts by itself", never Review now. In Manual only Check now checks, so Review now stays.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import autofix  # noqa: E402
import autohandled  # noqa: E402
import checkpass  # noqa: E402
import conflicts  # noqa: E402
import findingwords  # noqa: E402
import localreview  # noqa: E402
import mergefacts  # noqa: E402
import presence  # noqa: E402
import minereview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import rebase  # noqa: E402
import rebaseresults  # noqa: E402
import rebasestack  # noqa: E402
import recency  # noqa: E402
import selfmark  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
import sessionend  # noqa: E402
import shortpass  # noqa: E402
import threadcard  # noqa: E402
import threadcarry  # noqa: E402
from automerge import api as automerge  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402


def hands_over(config, active, in_manual=False):
    """True when the checks queue your PRs' private reviews by themselves: automatic review starts sessions (active:
    background.active()) and My PRs' Auto review is on (bin/minereview.py), the watcher is not shut down and not in
    Manual (there only Check now checks; a check_interval that is not a number: nothing is checked), and the
    dashboard is no dry run (DRY_RUN=1). in_manual: in Manual too, where Check now's check queues them."""
    if os.environ.get("DRY_RUN") == "1":
        return False
    try:
        manual = not prwatch.check_interval_now(config)
    except (TypeError, ValueError):
        return False
    return bool(active) and minereview.on(config) and (in_manual or not manual) and not prwatch.off_state(config)


def handed(read):
    """True for a repo whose cards the last check read well, not kept from before."""
    return not read.get("error") and not read.get("stale")


def starts_by_itself(config, repo, pr, hands):
    """True for a card the check that read it queues at its end (hands: hands_over()): its head not seen yet
    (selfnews.unseen), within its switches and limits, or outside the working hours (it waits for them)."""
    return bool(hands and repo and selfnews.unseen(config, repo["name"], pr["number"], pr["head"])
                and autohandled.allowed(config, repo, dict(pr, author=repo["me"])))   # your own rules


def title_switches(config):
    """My PRs' flow, as the page reads it: Auto review, Enable Auto-fix, Enable Auto-push and Merge."""
    return {"autoFix": {"on": findingwords.auto_fix(config)}, "autoPush": {"on": fixpush.enabled(config)},
            "mineReview": {"on": minereview.on(config)}, "autoMerge": {"on": automerge.on(config)}}


def cards(config, repos, sessions, past):
    """The My PRs page: your open PRs in the watched repos (read with the others, no GitHub call of its own), each
    with its private review (bin/selfreview.py: findings, fixed, marks), whether that review is of its head and of
    the title and description it read ("current"; "edited": of its head, but the watcher saw them changed since:
    the cards' read never reads the descriptions), its pass running or in line, "startsByItself" (the check that
    read it queues it: no Review now), "nextCheckQueues" (the same, also in Manual at Check now's check: its stage
    line's Next check), "autoHandled" (automatic review takes it by itself: bin/autohandled.py), its
    own Auto-fix switch (bin/autofix.py; None while Enable Auto-fix is off) the threads of its findings (dashboard/threadcard.py), where each finding's debate stands (bin/settle/: its
    line, and the card's top line), its Auto-push (bin/pushfixes.py: the switch, pushed or why not), what
    waits for your call (bin/needsyou.py: of the review of its head alone, and the comments left to you) and its
    teammates' open comments with your session's word on each and change requests ("fromReviewers":
    bin/teamcomments/, read by the check), and Merge's line while it is on ("merge": bin/automerge/, its facts
    bin/mergefacts.py). past(repo name, number): the card's
    closed session; activeAt: when the PR last moved (recency.py), the order within its group. Nothing of it is on
    GitHub."""
    found, hands, kept, today = [], hands_over(config, sessions["active"]), {}, prwatch.auto_today(config)
    checked = hands_over(config, sessions["active"], in_manual=True)   # the next check queues them, Check now's in Manual

    def listed():                                         # Claude Code's session list: once, and only if a card needs it
        if "sessions" not in kept:
            kept["sessions"] = presence.sessions()
        return kept["sessions"]
    by_name = {repo["name"]: repo for repo in config["repos"]}
    team = (teamcomments.found(config["state_dir"]), teamcomments.marked(config["state_dir"]),   # read once, not
            teamcomments.words(config["state_dir"]))                                       # per card
    merges = automerge.records(config["state_dir"]) if automerge.on(config) else {}
    for repo in repos:
        records = selfreview.records(config, repo["name"])
        rebased = rebaseresults.results(config, repo["name"])
        stack = [dict(pr, cross=pr.get("fork")) for pr in repo.get("mine") or []]   # as rebasestack reads them
        me = (by_name.get(repo["name"]) or {}).get("me")   # your login: in config.json's repo, not in the cards' list
        for pr in repo.get("mine") or []:
            key, record = f"{repo['name']}#{pr['number']}", records.get(pr["number"])
            record = localreview.record_at(config, by_name.get(repo["name"]), pr["number"], pr["head"], record)
            conflict = conflicts.card(config, repo["name"], pr["number"], pr["head"])   # the conflict check's
            if conflict and not pr.get("behindMain"):    # trial merge: in conflict before GitHub says so
                pr = dict(pr, behindMain={"branch": conflict["branch"], "main": conflict["main"], "forked": None,
                                          "conflicts": True})
            pr = dict(pr, ci=checkpass.card(config, repo["name"], pr))   # what a failing-check pass found
            running, queued = sessions["sessions"].get(key), sessions["queue"].get(key)
            current = selfreview.current(record, pr["head"]) and not selfreview.edited(record, pr["head"])
            push = pushfixes.card(config, repo["name"], pr["number"], record, pr["head"])
            queues = not (running or queued or current) and starts_by_itself(config, by_name.get(repo["name"]), pr,
                                                                             checked and handed(repo))
            debates = settle.card((record or {}).get("findings"), settle.of(config["state_dir"], repo["name"],
                                                                            pr["number"]))
            calls = needsyou.of(config, repo["name"], pr["number"], record, pr["head"], current)
            reviewers = teamcomments.card(config["state_dir"], repo["name"], pr["number"], *team)
            facts = mergefacts.of(pr, record, calls, reviewers, mergefacts.reviewing(sessions, key),
                                  mergefacts.rebased(rebased.get(pr["number"]), pr["head"]))
            found.append(dict(pr, repo=repo["name"], conflict=conflict, review=record, background=running,
                              past=past(repo["name"], pr["number"]), queued=queued,
                              **shortpass.queued(sessions, key), stale=bool(repo.get("stale")),
                              current=current, edited=selfreview.edited(record, pr["head"]),
                              startsByItself=queues and hands, nextCheckQueues=queues,
                              rebase=rebase.card(rebased.get(pr["number"]), pr["head"]),
                              follows=follows(stack, pr["number"], rebased),
                              thread=threadcard.of(config, repo["name"], pr["number"], record, listed),
                              settle=pushfixes.top(debates, push), fixPush=push,
                              calls=calls, merge=automerge.line(config, merges, repo["name"], facts, repo.get("branch")),
                              autoFix=autofix.card(config, repo["name"], pr["number"]), activeAt=recency.last(pr),
                              autoHandled=autohandled.handled(config, by_name.get(repo["name"]), dict(pr, author=me),
                                                              sessions["active"], mine=True, done_today=today),
                              fromReviewers=reviewers))
    return found


def follows(stack, number, rebased):
    """The PR this one is built on, when pr-watch's push of it may have left this one behind (Rebase now on its card
    moves it: bin/rebasestack.py), else None."""
    push = rebasestack.waits_on(stack, next(pr for pr in stack if pr["number"] == number), rebased)
    return push["number"] if push else None


def mark_finding(config, request):
    """mark-finding: a finding's box on its card (selfmark.mark(), by hand: final), your session told
    (threadcarry.marked(), with the PR's Auto-fix on), and its finished review's window ended when that left nothing
    open (sessionend.now()); a pick for a finding gone to you: pick_fix(). (ok, message)."""
    name, number, finding = str(request.get("repo") or ""), request.get("pr"), str(request.get("id") or "")
    if not any(repo["name"] == name for repo in config["repos"]) or not isinstance(number, int):
        return False, "which PR?"
    if request.get("mark") in settle.PICKS:
        return pick_fix(config, name, number, finding, settle.PICKS[request["mark"]])
    ok, message = selfmark.mark(config, name, number, finding, request.get("mark"), by_hand=True)
    if ok:
        threadcarry.marked(config, name, number, finding, request.get("mark"))
        sessionend.now(config, name, number)              # its last open finding: the review's window ends now
    return ok, message


def pick_fix(config, name, number, finding, side):
    """Your pick for a finding the review and your session did not agree on: that side's fix is agreed (bin/settle/),
    and your session told to build it (threadcarry.picked(), also with the PR's Auto-fix off). (ok, message)."""
    ok, message = settle.pick(config["state_dir"], name, number, finding, side, prwatch.clock())
    if ok:
        threadcarry.picked(config, name, number, finding, side,
                           (settle.of(config["state_dir"], name, number).get(finding) or {}).get("fix"))
    return ok, f"{name} #{number}: {message}"
