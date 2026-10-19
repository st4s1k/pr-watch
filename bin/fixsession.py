#!/usr/bin/python3
"""A PR's own fix session, in My tickets' automatic flow. While a story builds by itself (Build by itself on and PR
Watch's own session on the story: tickets.builds_by_itself()), each PR of it is a ticket of its own for its sessions
(bin/ticketsession.py of_pr(): kept under "<repo>#<PR>"). Its findings, teammates' comments and failing checks go to a
fix session of that PR alone: Auto-fix starts it once it has work, with no wait for a claim (bin/takeover.py), in the
PR's own worktree, named "<the PR's key> · Fixing #<PR>" (name()). The story's implementing session ("<STORY> ·
Implementing") is never picked for a PR, and hears one line each time a fix session of its story pushes (due(),
tell()). A fix session runs until its PR is merged or closed (bin/devend.py). With Build by itself off, the ticket's
session gets them, as before.

    fixsession.py run <repo> <pr> <story> <fix session's name> <sha> <state folder>

Why: the maintainer, 2026-10-16, on a story whose implementing session fixed #107 to #111 while it built the next
subtask, and missed the maintainer's answer: "right now they all send prfix to the implementation session, not each
own's sessions", "this happens in automatic flow, when a whole ticket implements itself", "name sessions something
explicit, like review-<subtask key> (the subtask), or give it a better prefix I don't care but this is the idea", and
"implementation just has to delegate better".
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import prwatch  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from thread import api as thread  # noqa: E402
from tickets import api as tickets  # noqa: E402

FIXING = "{key} · Fixing #{pr}"                        # its session's name
PUSHED = ("{name} pushed {sha} to {repo} #{pr}{ids}. Nothing for you to do: it fixes that PR on its own, and you go "
          "on building.")                              # the one line the story's implementing session hears
ROLE = ("From now on you are the fix session of {repo} #{pr} alone: pr-watch tells you about this PR only. {story}'s "
        "implementing session builds the rest of the story; leave its other branches to it.")   # its first prompt's


def automatic(config, story):
    """True while the story's PRs each get a fix session of their own (tickets.builds_by_itself())."""
    return tickets.builds_by_itself(config, story)


def name(key, number):
    """The fix session's name: "ABC-121 · Fixing #199"."""
    return FIXING.format(key=key, pr=int(number))


def started(ticket, repo_name, number):
    """(its role in its first prompt, its name) of the fix session of a PR (ticket: ticketsession.of_pr()'s, "fix")."""
    return ROLE.format(repo=repo_name, pr=int(number), story=ticket["ticket"]), name(ticket["own"], number)


def marks(ticket):
    """What bin/devstart.py's record of a started session keeps of a PR's own fix session: "fix" and its "story"; {}
    for any other."""
    return {"fix": True, "story": ticket["ticket"]} if ticket.get("fix") else {}


def push_of(config, kept):
    """The push seen on the PR of the fix session `kept` (bin/devstart.py's record), {} when none."""
    return fixpush.of(config["state_dir"], *thread.pr_of(kept["pr"])).get("pushed") or {}


def due(config, kept, start=None):
    """True when the fix session `kept` (with its "story") pushed since its story's implementing session last heard:
    its one line is then sent, in a process of its own (start(args), else spawn()): a send takes up to 2 min, never
    the turn's. The caller marks the push told ("toldPush")."""
    push = push_of(config, kept)
    if push.get("own") != kept.get("session") or not push.get("sha") or push["sha"] == kept.get("toldPush"):
        return False
    repo_name, number = thread.pr_of(kept["pr"])
    args = (repo_name, str(int(number)), kept.get("story") or "", kept.get("name") or "", push["sha"])
    (start or (lambda *given: devhands.spawn(os.path.abspath(__file__), config["state_dir"], *given)))(*args)
    return True


def tell(config, repo_name, number, story, fixer, sha, send=None):
    """The story's implementing session hears the push `sha` of the fix session `fixer` on the PR, in one line, once;
    a story session that does not run is not told. In actions.log either way. send(config, record, text): the
    implementing session's own telling (ticketstart.Acts().tell), when not given."""
    record = tickets.start_record(config["state_dir"], story)
    if record.get("state") != "started" or not record.get("session"):
        said = f"{story}'s session does not run: not told"
    else:
        ids = (fixpush.of(config["state_dir"], repo_name, number).get("pushed") or {}).get("ids") or []
        text = PUSHED.format(name=fixer, sha=sha[:7], repo=repo_name, pr=int(number),
                             ids=f" (fixes {', '.join(ids)})" if ids else "")
        if send is None:
            import ticketstart                            # here: it starts the ticket's sessions, a big import
            send = ticketstart.Acts().tell
        status, notice = send(config, record, text)
        said = f"{record.get('name')} told ({status}" + (f": {prwatch.one_line(notice, 120)})" if notice else ")")
    prwatch.log_action(config["state_dir"], f"{repo_name} #{int(number)}: {fixer} pushed {sha[:7]}; {said}")
    return said


def main():
    args = sys.argv[1:]
    if len(args) != 7 or args[0] != "run" or not args[2].isdigit():
        sys.exit("fixsession.py run <repo> <pr> <story> <fix session's name> <sha> <state folder>")
    config = prwatch.load()
    if devhands.same_state(config, args[6]):
        tell(config, args[1], int(args[2]), args[3], args[4], args[5])


if __name__ == "__main__":
    main()
