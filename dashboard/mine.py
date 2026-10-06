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
import background  # noqa: E402
import channel  # noqa: E402
import channelsend  # noqa: E402
import channelsides  # noqa: E402
import channeltalk  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import conflicts  # noqa: E402
import localreview  # noqa: E402
import minereview  # noqa: E402
import prwatch  # noqa: E402
import rebase  # noqa: E402
import rebaseresults  # noqa: E402
import rebasestack  # noqa: E402
import recency  # noqa: E402
import selfmark  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
import sessionend  # noqa: E402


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
    if not (hands and repo and selfnews.unseen(config, repo["name"], pr["number"], pr["head"])):
        return False
    auto, words = prwatch.review_decision(config, repo, pr.get("lines"))
    return auto or words.startswith(prwatch.OUTSIDE)


def cards(config, repos, sessions, past):
    """The My PRs page: your open PRs in the watched repos (read with the others, no GitHub call of its own), each
    with its private review (bin/selfreview.py: findings, fixed, marks), whether that review is of its head and of
    the title and description it read ("current"; "edited": of its head, but the watcher saw them changed since:
    the cards' read never reads the descriptions), its pass running or in line, "startsByItself" (the check that
    read it queues it: no Review now), and its own Auto-fix switch (bin/autofix.py; None while Enable Auto-fix is
    off). past(repo name, number): the card's closed session; activeAt: when the PR last moved (recency.py), the
    order within its group. Nothing of it is on GitHub."""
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
                                                 (record or {}).get("branch")),
                              autoFix=autofix.card(config, repo["name"], pr["number"]), activeAt=recency.last(pr)))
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
