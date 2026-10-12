"""git's tidy-up of PR Watch's own clone of a repo (<state_dir>/checkouts/<repo>), run only when nothing works in it:
git's own is off there (core/git.py's own_clone(), auto_gc_off()). A pass's start asks for it (bin/background.py's
start_next(), after the clone's fetch, before the pass's session starts). It runs under the watcher's check lock: the
check's own, or taken for the tidy-up when no check runs (a start after Review now, in another process; a check that
runs elsewhere may read the clone in its conflict check or Auto-rebase, so it waits for the next start). It runs when
no review session of the repo has a window (sessions.json, reopened.json: a finished pass's window may still answer
your session and search the history), no session Auto-fix or Start on My tickets started there starts or runs
(devstarts.json, tickets/starts.json), and no rebase runs (the rebases' turn, held while it tidies: none starts
meanwhile). A folder of yours (repos[].folder) is never touched. A tidy-up that fails is a warning in the Errors
panel; the repo's next pass start tries again.

Why: errors record d3d93ad04ec8 (2026-10-12): a pass's `git log -S` in a worktree of the clone fetched each old file
as it read it; one of those fetches started git's own tidy-up, which packed the clone again and wrote a new
commit-graph, and the next fetch stopped: "… is in the commit graph file but not in the object database"."""
import contextlib
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import git, runlocks  # noqa: E402
import prwatch  # noqa: E402
from rebase import api as rebase  # noqa: E402
import refusals  # noqa: E402
from reviews import api as reviews  # noqa: E402
from tickets import api as tickets  # noqa: E402

SOURCE = refusals.SOURCE                               # in the Errors panel, beside the passes' other records
RUNNING = ("starting", "started")                      # a session Auto-fix started that works in the clone


def users(config, repo_name, sessions):
    """What works in the repo's clone now: "<repo>#<PR>" of each review session with a window (`sessions`:
    sessions.json's records; reopened.json's read here); each session Auto-fix started that starts or runs
    (devstarts.json); each story's session Start started that starts or runs (tickets/starts.json)."""
    import devstart                                    # here: its import is heavy and reaches bin/background.py
    reopened = reviews.load(reviews.home(config, "reopened.json"), {})
    found = {f"{record['repo']}#{record.get('pr')}" for record in [*sessions.values(), *reopened.values()]
             if isinstance(record, dict) and record.get("repo") == repo_name}
    found |= {kept["pr"] for kept in devstart.read(config).values()
              if kept.get("state") in RUNNING and str(kept.get("pr") or "").split("#")[0] == repo_name}
    return found | set(tickets.working_in(config["state_dir"], repo_name))


def when_idle(config, repo_name, where, sessions):
    """Tidies PR Watch's clone `where` of the repo (git.tidy(): only when it is over git's own limits) when nothing
    works in it: no session (users()), no check in another process (the check's lock, this process's or taken here)
    and no rebase (the rebases' turn), both held meanwhile. True when it ran."""
    if where != git.clone_folder(config["state_dir"], repo_name) or users(config, repo_name, sessions):
        return False
    with contextlib.ExitStack() as holding:
        if not runlocks.ours(runlocks.CHECK) and not holding.enter_context(
                runlocks.held(config["state_dir"], runlocks.CHECK)):
            return False                               # a check runs in another process
        if holding.enter_context(rebase.turn(config, wait=False)) is None:
            return False
        try:
            git.tidy(where)
        except RuntimeError as failure:
            prwatch.report(SOURCE, "warning", f"git's tidy-up of PR Watch's clone of {repo_name} failed",
                           detail=prwatch.one_line(failure, 300), state_dir=config["state_dir"], repo=repo_name,
                           fix_hint="PR Watch tries again when the repo's next review starts.")
        return True
