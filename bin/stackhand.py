#!/usr/bin/python3
"""A PR of yours built on another that pr-watch could not move onto that one's new head, for a conflict (a stacked
move: bin/rebase/stack.py, after pr-watch's own rebase or a push of PR Watch's own fix session), is handed to the PR's
session as a change to make, as `pr-watch-ctl.sh change` hands one (bin/handchange.py): the ticket's session, or the
PR's fix session in the automatic flow, gets it at once, the card lists it as its open item, and it settles and is
pushed like any handed change. Only with the PR's Auto-fix on (the flow's rule: off, pr-watch hands nothing by
itself); once per (the new head it was to move onto, the PR's head). The skip itself is one line in actions.log and
on the card already (bin/rebase/outcome.py). The host's rebase.done point brings each result.

Why: 2026-10-16, a PR's fix session pushed its base PR on Auto-push's word; the four PRs on it were left behind, one
of them in conflict, and nothing said so: the ticket's session had to ask and rebase them by hand.
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
import handchange  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
from rebase import api as rebase  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
POINT = "rebase.done"                                  # the host's point (bin/rebase/outcome.py fires it)
SAID = "stackhand"                                     # tell.json: the (new head, PR head) last handed
BY = "PR Watch"                                        # who hands it, on the card and in the message
WHAT = ("Rebase this branch yourself onto {new}: PR Watch cannot, it conflicts in {files}. Run `git rebase --onto "
        "{main} {upstream}` (#{base} moved), resolve the conflicts as both sides mean them and run the tests.")
WHY = "#{base} was pushed to {new}"


def conflict(result):
    """True for a stacked move skipped for a conflict."""
    return result.get("state") == "skipped" and result.get("why") == "conflicts" \
        and (result.get("parent") or {}).get("kind") in rebase.STACKED and bool(result.get("upstream"))


def change(result):
    """(what, why) of the change for the PR's session."""
    base, new = result["parent"]["number"], result["main"][:7]
    return (WHAT.format(base=base, new=new, main=result["main"], upstream=result["upstream"],
                        files=", ".join(result.get("files") or [])),
            WHY.format(base=base, new=new))


def hand(config, repo, number, result, now):
    """The hook: a stacked conflict handed as a change, with the PR's Auto-fix on, once per (new head, PR head).
    Never raises: the skip is kept already."""
    try:
        repo_name, key = repo["name"], f"{result.get('main')}@{result.get('head')}"
        if not conflict(result) or not myprs.auto_fix_on(config, repo_name, number) \
                or devtell.of(config, repo_name, number).get(SAID) == key:
            return
        what, why = change(result)
        code, said = handchange.hand(config, repo_name, number, what, why, BY, now)
        if code:
            raise RuntimeError(said)
        devtell.change(config, repo_name, number, {SAID: key})
        rebase.stack_moved(config["state_dir"], repo_name, number, "handed", "app",
                           f"{repo_name}#{result['parent']['number']} moved · owner session")
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo.get('name')} #{number}: its conflict was not handed to the PR's "
                       f"session: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo.get("name"))


def register(host):
    """Hooks hand() to the host's rebase.done point (in the watcher's step that rebases, bin/minesteps.py, and Rebase
    now's run, bin/rebasenow.py)."""
    host.on(POINT, lambda config, repo, number, result: hand(config, repo, number, result, host.clock()))
