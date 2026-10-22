#!/usr/bin/python3
"""A session answers what PR Watch told it, beside a reply (bin/threadreply.py):

    pr-watch-ctl.sh ack <repo> <pr> [<id>[,<id>...]|all]                taking it: "API-12 is on it · 3 min"
    pr-watch-ctl.sh not-mine <repo> <pr> "<why>" [<id>[,<id>...]|all]   not its PR: its words on the items, in amber

Ids: findings ("f1") and failing checks ("check:test") told to the PR's session, its open findings, and the
teammates' comments told to it that wait for its word ("c14701", as the message named it). None or "all": those still
open (bin/owners.py open_now(): no finding fixed, marked or settled, no check that passes again; a comment with no
word of the session yet); an item answered and settled keeps its answer. A not-mine with nothing open still refuses
the PR, on every known id. Either stops the clock (bin/answerclock.py).
After not-mine nothing more about the PR goes to that session, PR Watch never picks it for the PR again, and the card
asks you where the items go. The session is the one that runs the command (bin/core/caller.py), and the card names it;
only the session PR Watch told, or the ticket's own, may answer (another claims the PR first); while a session
Auto-fix started has the PR's ticket, another is told it is taken (bin/takeover.py). Exit 1 and why from a terminal,
from another session, for an unknown PR or id, for none or "all" when nothing is open, and for a PR merged or closed
(bin/closedpr.py: it says where the ticket's open items are).

Why: the maintainer (2026-10-08), on a PR whose findings went to a session that said only in its own window that
another session already had them and it would not act on them: PR Watch kept showing them told. Then (2026-10-09), a
session told a teammate's comment acked it with no id: the ack named two findings fixed an hour before, never the
comment, and the card looked stuck.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from handed import api as handed  # noqa: E402
from health import api as health  # noqa: E402
import closedpr  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import owners  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import ticketsession  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

NO_SESSION = "run it from the Claude session PR Watch told: no Claude session runs this command"


def known(config, repo_name, number):
    """The ids a session may answer: those told to it, the open findings, then the comments told that wait for its
    word."""
    told = list((thread.of(config["state_dir"], repo_name, number).get("told") or {}))
    found = [str(item.get("id")) for item in findingwords.open_findings(selfreview.read(config, repo_name, number))]
    return told + [one for one in found + list(teamcomments.waiting(config["state_dir"], repo_name, number))
                   if one not in told]


def listed(config, repo_name, number):
    """What a refusal names: the known ids, then the PR's open handed changes (change-done may name them)."""
    open_changes = [one for one, change in handed.of(config["state_dir"], repo_name, number).items()
                    if not change.get("done") and not change.get("closed")]
    return known(config, repo_name, number) + open_changes


def still_open(config, repo_name, number, every):
    """Of the known ids (every), the ones open now: what none or "all" answers."""
    now = owners.open_now(config, repo_name, number) | set(teamcomments.waiting(config["state_dir"], repo_name, number))
    return [one for one in every if one in now]


def ids_of(config, repo_name, number, said, word=thread.ACK):
    """The ids `said` names ("f1,check:test,c14701"; "all" or "": the open ones, [] when none is; for not-mine then
    every known one), or None with an unknown one."""
    every = known(config, repo_name, number)
    if said in ("", "all"):
        return still_open(config, repo_name, number, every) or (every if word == thread.NOT_MINE else [])
    named = [one.strip() for one in said.split(",") if one.strip()]
    return named if named and all(one in every for one in named) else None


def answer(config, repo_name, number, word, said, why, who, now=None):
    """(exit code, what to print): the word kept on each item; not-mine also refuses the PR (devtell.refuse())."""
    if not who:
        return 1, NO_SESSION
    taken = takeover.refusal(config, repo_name, number, who["session"])
    if taken:                                             # a session Auto-fix started took it: one writer on a branch
        return 1, taken
    if not devtell.told_it(config, repo_name, number, who["session"]) \
            and not ticketsession.keeps(config, repo_name, number, who["session"]):
        return 1, f"PR Watch told another session about {repo_name} #{number}, not this one: claim it first " \
                  f"({devtell.ctl('claim', repo_name, number)})"
    ids = ids_of(config, repo_name, number, said, word)
    if not ids:                                           # nothing open: an ack of a clean report is no error
        code, refusal = (1, f"nothing told by that name ({said})") if ids is None else \
            (0 if word == thread.ACK else 1, "nothing open, no ack needed")
        return code, f"{repo_name} #{number}: {refusal}; known: {', '.join(listed(config, repo_name, number)) or 'none'}"
    if word == thread.NOT_MINE and not why.strip():
        return 1, "say why it is not yours, in one line: the person reads it on the card"
    now = now or prwatch.clock()
    thread.answer(config["state_dir"], repo_name, number, ids, word, who["name"], who["session"], now, why)
    if word == thread.NOT_MINE:
        devtell.refuse(config, repo_name, number, who, now, why, ids, word)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {who['name']} said {word} on "
                                            f"{', '.join(ids)}" + (f": {prwatch.one_line(why, 160)}" if why else ""))
    return 0, (f"{', '.join(ids)}: yours; the card says you are on it" if word == thread.ACK else
               f"{', '.join(ids)}: not yours; PR Watch tells you nothing more about #{number} and asks the person "
               "where they go")


def main():
    args = sys.argv[1:]
    word = {"ack": thread.ACK, "not-mine": thread.NOT_MINE}.get(args[0] if args else "")
    takes = (3, 4) if word == thread.ACK else (4, 5)
    if not word or len(args) not in takes or not args[2].isdigit():
        sys.exit(__doc__)
    why, said = ("", (args[3:] or [""])[0]) if word == thread.ACK else (args[3], (args[4:] or [""])[0])
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[1])
    closedpr.refuse(config, repo, int(args[2]))
    code, printed = answer(config, repo["name"], int(args[2]), word, said, why, caller.who(health))
    print(printed)
    sys.exit(code)


if __name__ == "__main__":
    main()
