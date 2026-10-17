#!/usr/bin/python3
"""After pr-watch pushes a rebase of a PR of yours (Auto-rebase, Rebase now, a PR built on another moved with it, one
whose base PR merged: bin/rebase/), skips one, or only sets its base after the PR below merged, the PR's ticket's
session hears it in one line (bin/ticketsession.py), so it never rebases the same branch at once: ticket-workflow
rebases only when Auto-rebase is off or pr-watch skipped the PR. The host's rebase.done point brings each result; the
plugin words it (session_line()).

The line is a message of the PR's thread from pr-watch (thread.REBASE), carried as any other (bin/threadcarry.py):
only with the PR's Auto-fix on (Auto-fix's rule: off, pr-watch tells nothing by itself), never to a session you
stopped telling or that said the PR is not its, nowhere when the ticket has no session. It asks no answer
(devtell.carried()): no ack, no clock. A skip is not told while PR Watch's own fixer has the ticket (Auto-fix started
it): its skill, pr-fix, never rebases on main. Nor a skip for a conflict with main while "Solve conflicts by itself"
is on (solveconflict.py hands the conflict to the session in Solve's own message). One line per (main head, PR head)
and outcome, as Auto-rebase tries once: a push after a skip at the same heads (Rebase now) is told; tell.json's "rebase" keeps the last one said.

Why: a ticket's session, 2026-10-13: Auto-rebase and its own rebase raced twice for one branch, and its push lost the
lease, because nothing told it pr-watch had done it.
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devtell  # noqa: E402
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
import solveconflict  # noqa: E402
from rebase import api as rebase  # noqa: E402
from thread import api as thread  # noqa: E402
import ticketsession  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
POINT = "rebase.done"                                  # the host's point (bin/rebase/outcome.py fires it)
SAID = "rebase"                                        # tell.json: the last line said, by its heads and outcome


def outcome(result):
    """What a line is said once for: the (main head, PR head) pair and what became of it."""
    return f"{result.get('main')}@{result.get('head')}:{result.get('state')}:{result.get('why') or ''}"


def fixer_skip(config, repo_name, number, result):
    """True for a skip while PR Watch's own fixer has the PR's ticket: nothing in it is the fixer's to do."""
    return result.get("state") == "skipped" and \
        (ticketsession.current(config, repo_name, number) or {}).get("claimed") == ticketsession.STARTED


def conflict_solved(config, result):
    """True for a skip for a conflict with main while Solve by itself is on: Solve's message tells the session. A
    conflict with the PR it is built on (a parent that moved or was fixed) is not Solve's."""
    return result.get("state") == "skipped" and result.get("why") == "conflicts" \
        and (result.get("parent") or {}).get("kind") not in rebase.STACKED and solveconflict.on(config)


def tell(config, repo, number, result, now):
    """The hook: the result's line in the PR's thread for its ticket's session, with the PR's Auto-fix on, once per
    outcome(). Never raises: the rebase is done and kept already."""
    try:
        repo_name, text = repo["name"], rebase.session_line(result, rebase.on(config))
        if not text or not myprs.auto_fix_on(config, repo_name, number) \
                or fixer_skip(config, repo_name, number, result) or conflict_solved(config, result):
            return
        if devtell.of(config, repo_name, number).get(SAID) == outcome(result):
            return
        devtell.change(config, repo_name, number, {SAID: outcome(result)})
        thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [], text, now,
                   kind=thread.REBASE)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo.get('name')} #{number}: the rebase was not told to the PR's "
                       f"session: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])


def register(host):
    """Hooks tell() to the host's rebase.done point (in the watcher's step that rebases, bin/minesteps.py, and Rebase
    now's run, bin/rebasenow.py)."""
    host.on(POINT, lambda config, repo, number, result: tell(config, repo, number, result, host.clock()))
