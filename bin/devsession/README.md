# devsession

Your Claude sessions and PR Watch's own session on a ticket or a PR: the session list, a branch another worktree holds,
the wait for a claim, the hold over your own work, the line a session keeps and its Stop hook. It hooks nothing: the
top uses its modules.

- `devsession.py`: your Claude sessions, from Claude Code's own list: each one's repo, branch and last request.
- `branchholder.py`: a PR's branch that another worktree of PR Watch's clone has checked out.
- `claimwait.py`: nobody claimed it: the wait before PR Watch starts its own session.
- `fixhold.py`: PR Watch's own session never fixes over work of yours.
- `nowlines.py`: the line each PR Watch session keeps about itself.
- `nowhook.py`: the Stop hook of a PR Watch session's launch (its old path at the top of bin/ stays, for the sessions
  started before the move).
- `stale.py`: a session no record knows, on a closed ticket with its PR merged or closed, idle over an hour: ended.
- `sessiondoing.py`: what a session does right now, read from its log.
- `sessionnow.py`: `pr-watch-ctl.sh now`: the line a session sets about itself.
- `tellwords.py`: the words of PR Watch's message to a ticket's session for a teammate's comment, a comment after
  the merge and a change handed over.
- `ticketnames.py`: whether a session's name, branch or title names a ticket, or another one.
- `tiekey.py`: a ticket in a repo: the key its session is kept under.
- `top.py`: the shape of what `stale.py` takes of the top (below).

## What it takes

From the top, as a `Top` (`top.py`; the app's is `DEV_TOP` in `bin/devend.py`), `stale.py`'s `due(top, config, now, found)`
takes `starts` (the sessions Auto-fix started), `close` (a session ends), `watched` (the repo's entry) and `state` (the
PR's merged or closed word).

The top reaches a module by its name through `api.py` (`from devsession.api import devsession`; `bin/core/moved.py`)
until the api narrows to the few names they give.

The rest of the dev session (`bin/devstart.py`, `bin/devhands.py`, `bin/takeover.py` …) follows: it imports the threads
and My PRs, which import it back, a circle the move-out turns into hook points.
