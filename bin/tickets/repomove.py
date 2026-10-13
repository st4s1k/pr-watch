"""`pr-watch-ctl.sh repo <KEY> <repo>` (bin/ticketctl.py): PR Watch's own session on a ticket, once your user named
another watched repo for it, has PR Watch move it there. The story's start turns "starting" again in that repo, its
why "you named <repo>", and keeps in "from" what ends the old session: its repo, window, worktree and id. Build it said
before goes, with the plan it said yes to; so does the subtask before ("after"), whose worktree it was. The ticket's
folder stays, its notes and your instructions; its plan, step, question and answer go (work.moved()). Then the start
is launched as Start's (`acts.launch`): bin/ticketstart.py ends the old session, removes its worktree when it holds
no work of its own, and starts the new one in <repo>-<STORY>, its first prompt a Resume that says why it moved.
Refused with why: no session of PR Watch's on the ticket, a repo not watched, the same repo, a ticket whose draft PR is
open. A ticket you claimed raises claims.Claimed: nothing moves.

Why: the maintainer, 2026-10-13: a ticket's session found the wrong repo and asked; the answer "restart it on
trading" led nowhere, as the session cannot leave its worktree, Resume keeps the repo and Start picks it again."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import claims, keys, read, start, starts, work  # noqa: E402

NAMED = "you named {repo}"                             # the start's why, the card's Repo line
MOVES = ("{key}: PR Watch moves its session to {repo}. This session ends now and a new one starts there: run nothing "
         "more.")
LEFT = ("repo", "tmux", "where", "session")             # the old session's, for the start to end it ("from")
DROPPED = ("build", "held", "after", "error", "session", "name", "tmux", "where", "kind", "model", "effort")


def move(host: Host, state_dir: str, acts: start.Acts, key: str, repo: str) -> str:
    """PR Watch's session on ticket `key` moves to the watched repo `repo`: MOVES' words once its start is launched.
    ValueError with why when refused; claims.Claimed for a ticket you claimed."""
    story = read.story_of(state_dir, keys.checked(key))
    claims.hold(state_dir, key, story)
    story, record = starts.of(state_dir, key, story)
    if not record or record.get("state") != "started":
        raise ValueError(f"PR Watch's session is not on {key}")
    watched = [one["name"] for one in start.config_of(host, state_dir).get("repos") or []]
    if repo not in watched:
        raise ValueError(f"{repo} is not watched by PR Watch: {', '.join(watched)}")
    if repo == record.get("repo"):
        raise ValueError(f"{key} is in {repo} already")
    if starts.drafted(work.record(state_dir, key)):
        raise ValueError(f"its PR is open in {record.get('repo')}: it stays there")
    moving = {name: value for name, value in record.items() if name not in DROPPED}
    moving.update(state="starting", repo=repo, why=NAMED.format(repo=repo), at=host.clock().strftime(clock.STAMP),
                  **{"from": {name: record.get(name) for name in LEFT}})
    if not starts.settle(state_dir, story, record, moving):
        raise ValueError(f"PR Watch's session on {key} changed meanwhile: run it again")
    work.moved(state_dir, key)
    acts.launch(start.config_of(host, state_dir), story)
    host.log(state_dir, f"{key}: you named {repo}: PR Watch moves its session there from {record.get('repo')}")
    return MOVES.format(key=key, repo=repo)
