"""Step 5 of the watcher's check (bin/pr-watchd.py), after its reads and the review starts: your own PRs' automatic
steps, repo by repo: Auto-rebase (bin/rebase/: each PR of yours behind main rebased and pushed, one at a time,
never one a private review runs on now), then Merge (bin/automerge/: each one ready merged), then Ask again after
fixes (bin/reviewask/: whoever lost an approval or a change request to a push asked again), then Solve conflicts by
itself (bin/solveconflict.py: each PR of yours in conflict with main gets a conflict session, once per main and head).
Each only while its
switch is on (as config.json says now), all inside the working hours (automatic work), not shut down (also asked
before each repo and each rebase), in a repo whose look worked and where gh posts as you. Never stops the cycle: a
failure is one error record. Each push or skip of Auto-rebase goes to the PR's ticket's session in one line
(bin/rebasetell.py, hooked here)."""
import os
import sys
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import prwatch  # noqa: E402
from automerge import api as automerge  # noqa: E402
from rebase import api as rebase  # noqa: E402
from reviewask import api as reviewask  # noqa: E402
import fixmove  # noqa: E402
import rebasetell  # noqa: E402
import solveconflict  # noqa: E402
from checksession import api as checksession  # noqa: E402
from conflictsession import api as conflictsession  # noqa: E402
import stackhand  # noqa: E402

fixmove.register(prwatch.HOST)                         # first: the fix session's worktree follows a push
rebasetell.register(prwatch.HOST)                      # each push or skip: one line to the PR's ticket's session
stackhand.register(prwatch.HOST)                       # a stacked move's conflict: a change for the PR's session

FIX_HINTS = {"auto-rebase": "Nothing was pushed. It is tried again at the next check.",
             "auto-merge": "Nothing was merged. It is tried again at the next check.",
             "ask-again": "Nobody more was asked. It is tried again at the next check.",
             "solve-conflicts": "Nothing was handed. It is tried again at the next check."}


def run(config, rebases, ran_ok, full_list, stop, swapped):
    """rebases: {repo name: (repo, [the look's "# mine" PRs])}; ran_ok: the steps that worked in this check;
    full_list: the repos whose PR list came back full; stop(): shut down meanwhile; swapped(): ends the cycle when
    the code was swapped under it (codeswap.end_if_swapped)."""
    if stop():
        return
    settings = prwatch.reread(config)
    rebasing, merging, asking, solving = steps(settings)
    hours = prwatch.working_hours(settings, prwatch.clock().astimezone())
    if not (rebasing or merging or asking or solving) or not hours["active"]:
        return
    listing = background.listing(config)
    import cardread                                    # the cards this check wrote: Merge's and Ask again's facts
    cards = cardread.load(config)["repos"]
    watched = {entry["name"] for entry in settings["repos"]}   # as now: a repo taken out meanwhile is left alone
    for repo in config["repos"]:                       # each repo read in full: its PRs no longer open are forgotten
        name = repo["name"]
        if {f"{name} watch", f"{name} login"} - ran_ok or name not in watched or stop():   # gh posts as another
            continue
        if rebasing:
            guarded(settings, "auto-rebase", name, swapped,
                    lambda: rebase_repo(settings, repo, rebases, listing, stop, name not in full_list))
        if merging and not stop():
            guarded(settings, "auto-merge", name, swapped, lambda: merge_repo(settings, repo, cards.get(name), listing))
        if asking and not stop():
            guarded(settings, "ask-again", name, swapped, lambda: ask_repo(settings, repo, cards.get(name)))
        if not stop():                                 # also with the switch off: a session's end is tidied
            guarded(settings, "solve-conflicts", name, swapped, lambda: solve_repo(settings, repo, cards.get(name)))


def steps(settings):
    """(Auto-rebase on, Merge on, Ask again after fixes on, Solve conflicts by itself on), as config.json says now."""
    return rebase.on(settings), automerge.on(settings), reviewask.again_on(settings), solveconflict.on(settings)


def guarded(settings, source, name, swapped, step):
    """One repo's step; a failure is one error record of `source`, the other steps and repos go on."""
    try:
        step()
    except Exception as failure:
        swapped()
        prwatch.report(source, "error", f"{name}: {source} failed: {prwatch.one_line(failure)}",
                       detail=traceback.format_exc(), fix_hint=FIX_HINTS[source], state_dir=settings["state_dir"],
                       at=prwatch.clock().strftime(prwatch.STAMP), repo=name)


def rebase_repo(settings, repo, rebases, listing, stop, forget):
    from myprs.api import selfcarry                    # its private review after a push: loaded only by this step
    mine = rebases.get(repo["name"], (repo, []))[1]
    rebase.run_repo(prwatch.HOST, settings, repo, mine, selfcarry.review_after_rebase,
                    rebase.busy(listing["sessions"], repo["name"]), stop=stop, forget=forget)


def merge_repo(settings, repo, cards, listing):
    """Merge in one repo, from the cards this check read of it (none, or kept from an earlier check: nothing)."""
    if not read_cards(cards):
        return
    import mergefacts
    prs = [mergefacts.read(settings, repo, pr, listing) for pr in cards.get("mine") or []]
    automerge.run(prwatch.HOST, settings, repo, prs, cards.get("branch"))


def read_cards(cards):
    """The repo's cards this check read: none when it has none, or only kept from an earlier check."""
    return cards if cards and not cards.get("error") and not cards.get("stale") else None


def merged_now(records, repo, pr):
    """True when Merge merged this head of the PR at this check: the cards still list it open."""
    tried = records.get(f"{repo['name']}#{pr['number']}") or {}
    return bool(tried.get("merged")) and tried.get("head") == pr.get("head")


def ask_repo(settings, repo, cards):
    """Ask again after fixes in one repo, from the cards this check read of it, but a PR Merge merged meanwhile."""
    if not read_cards(cards):
        return
    import mergefacts
    records = automerge.records(settings["state_dir"])
    prs = [mergefacts.asking(settings, repo, pr) for pr in cards.get("mine") or [] if not merged_now(records, repo, pr)]
    reviewask.again(prwatch.HOST, settings, repo, prs)


def solve_repo(settings, repo, cards):
    """The conflict and check sessions of one repo tidied, and Solve conflicts by itself (when its switch is on), from
    the cards this check read of it (none, or kept: nothing)."""
    if not read_cards(cards):
        return
    mine = cards.get("mine") or []
    numbers = [pr["number"] for pr in mine]
    conflictsession.tidy(settings, repo["name"], numbers, prwatch.clock())
    checksession.tidy(settings, repo["name"], numbers, prwatch.clock())
    for pr in mine:
        solveconflict.by_itself(settings, repo["name"], pr)
