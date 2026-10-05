"""My PRs on the server: the cards, and the private review a read of GitHub queues at once.

The page reads GitHub every 20 s; the watcher checks every interval from the end of its last check. A PR of yours
that needs a private review (new, or pushed since its last one) goes to the watcher's own decision
(bin/mineevent.py: once per head, the same switches, limits and wait) at the first read that sees it, so it is
queued at once and starts when a slot is free; the watcher's later sight of that head is nothing new. An edit of the
title or description stays the watcher's: this read never reads the descriptions. Not while shut down or in Manual:
there only Check now finds PRs.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import background  # noqa: E402
import channel  # noqa: E402
import channelsend  # noqa: E402
import channelsides  # noqa: E402
import channeltalk  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import conflicts  # noqa: E402
import localreview  # noqa: E402
import mineevent  # noqa: E402
import prwatch  # noqa: E402
import rebase  # noqa: E402
import rebaseresults  # noqa: E402
import rebasestack  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import sessionend  # noqa: E402


def hands_over(config, active):
    """True when a read may queue private reviews: automatic review starts sessions (active: background.active()),
    the watcher is not shut down and not in Manual (a check_interval that is not a number: the watcher checks
    nothing, nor does this), and the dashboard is no dry run (DRY_RUN=1)."""
    if os.environ.get("DRY_RUN") == "1":
        return False
    try:
        manual = not prwatch.check_interval_now(config)
    except (TypeError, ValueError):
        return False
    return bool(active) and not manual and not prwatch.off_state(config)


def hand_over(config, repos):
    """Each PR of yours in a read of GitHub (`repos`: the read's repos, each with "mine") to the watcher's decision,
    with the switches as config.json has them now. Returns what it said, actions.log's lines (background.tell)."""
    if not hands_over(config, background.active(config)[0]):
        return []
    said = []
    for read in repos:
        if not handed(read):
            continue
        settings, repo = prwatch.reread(config, {"name": read["name"]})
        for pr in read["mine"] if repo else []:
            said += mineevent.seen(settings, repo, pr["number"], pr["head"], pr["lines"])
    return said


def handed(read):
    """True for a repo of a read whose own PRs are handed over: read well now, not kept from before."""
    return bool(read.get("mine")) and not read.get("error") and not read.get("stale")


def starts_by_itself(config, repo, pr, hands):
    """True for a card the next read hands over and the decision queues (hands: hands_over()): its head not seen yet
    (selfreview.unseen), within its switches and limits, or outside the working hours (it waits for them)."""
    if not (hands and repo and selfreview.unseen(config, repo["name"], pr["number"], pr["head"])):
        return False
    auto, words = prwatch.review_decision(config, repo, pr.get("lines"))
    return auto or words.startswith(prwatch.OUTSIDE)


def cards(config, repos, sessions, past):
    """The My PRs page: your open PRs in the watched repos (read with the others, no GitHub call of its own), each
    with its private review (bin/selfreview.py: findings, fixed, marks), whether that review is of its head and of
    the title and description it read ("current"; "edited": of its head, but the watcher saw them changed since:
    this read never reads the descriptions), its pass running or in line, and "startsByItself" (the decision queues
    it at the next read: no Review now). past(repo name, number): the card's closed session. Nothing of it is on
    GitHub."""
    found, hands, listed = [], hands_over(config, sessions["active"]), channelsides.listing(config)
    watched = channelsides.watches(listed)
    by_name = {repo["name"]: repo for repo in config["repos"]}
    for repo in repos:
        records = selfreview.records(config, repo["name"])
        rebased = rebaseresults.results(config, repo["name"])
        stack = [dict(pr, cross=pr.get("fork")) for pr in repo.get("mine") or []]   # as rebasestack reads them
        for pr in repo.get("mine") or []:
            key, record = f"{repo['name']}#{pr['number']}", records.get(pr["number"])
            record = localreview.record_at(config, by_name.get(repo["name"]), pr["number"], pr["head"], record)
            conflict = conflicts.card(config, repo["name"], pr["number"], pr["head"])   # the conflict check's
            if conflict and not pr.get("behindMain"):    # trial merge: in conflict before GitHub says so
                pr = dict(pr, behindMain={"branch": conflict["branch"], "main": conflict["main"], "forked": None,
                                          "conflicts": True, "url": None})
            running, queued = sessions["sessions"].get(key), sessions["queue"].get(key)
            current = selfreview.current(record, pr["head"]) and not selfreview.edited(record, pr["head"])
            found.append(dict(pr, repo=repo["name"], conflict=conflict, review=record, background=running,
                              past=past(repo["name"], pr["number"]), queued=queued,
                              conflictQueued=sessions.get("conflicts", {}).get(key), stale=bool(repo.get("stale")),
                              current=current, edited=selfreview.edited(record, pr["head"]),
                              startsByItself=not (running or queued or current)
                              and starts_by_itself(config, by_name.get(repo["name"]), pr, hands and handed(repo)),
                              rebase=rebase.card(rebased.get(pr["number"]), pr["head"]),
                              follows=follows(stack, pr["number"], rebased),
                              channel=channel_of(config, repo["name"], pr["number"], listed, watched,
                                                 (record or {}).get("branch"))))
    return found


def follows(stack, number, rebased):
    """The PR this one is built on, when pr-watch's push of it may have left this one behind (Rebase now on its card
    moves it: bin/rebasestack.py), else None."""
    push = rebasestack.waits_on(stack, next(pr for pr in stack if pr["number"] == number), rebased)
    return push["number"] if push else None


def channel_of(config, repo_name, number, listed, watched=None, branch=None):
    """The card's channel (bin/channel.py), the findings sent to it that wait for an answer (bin/channelsend.py),
    with each side busy, idle or gone (bin/channelsides.py; listed: Claude Code's session list, watched: the channel
    files watched now, each read once for all cards), else whether the review's session that joined still runs (a new
    pass in its tmux name is another session); for a channel pr-watch carries, which session on the PR's branch it
    tells (bin/devtell.py; branch: the one its private review read)."""
    found = channel.state_of(config, repo_name, number)
    if found and not found.get("closed"):                # a closed one is a note: why, and who did not ack
        tmux, session = found.pop("tmux"), found.pop("session")
        if found.pop("carried") and not found.get("closing"):
            found["tell"] = devtell.card(config, repo_name, number, branch,
                                         devsession.on_branch(config, repo_name, branch, listed, {session}))
        found["sides"] = channelsides.of(config, repo_name, number, listed, watched)
        found["sent"] = channelsend.waiting(config, repo_name, number)   # Send to channel: not answered yet
        if found.get("joined") and not found["sides"]:
            found["answering"] = bool(tmux and session) and background.session_at(config, tmux) == session \
                and background.alive(tmux)
    elif found:
        found.pop("tmux"), found.pop("session")
    return found


def mark_finding(config, request):
    """mark-finding: a finding's box on its card (selfmark.mark(), by hand: final), and the PR's open channel told
    (channeltalk.marked()), and its finished review's window ended when that left nothing open (sessionend.now());
    (ok, message)."""
    name, number, finding = str(request.get("repo") or ""), request.get("pr"), str(request.get("id") or "")
    if not any(repo["name"] == name for repo in config["repos"]) or not isinstance(number, int):
        return False, "which PR?"
    ok, message = selfmark.mark(config, name, number, finding, request.get("mark"), by_hand=True)
    if ok:
        channeltalk.marked(config, name, number, finding, request.get("mark"))
        sessionend.now(config, name, number)              # its last open finding: the review's window ends now
    return ok, message
