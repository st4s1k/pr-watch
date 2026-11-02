#!/usr/bin/python3
"""What PR Watch's own session on a ticket says about it (skills/pr-implement), kept in the ticket's folder
(bin/tickets/work.py) for its row and card on My tickets:

    pr-watch-ctl.sh step <KEY> read|plan|planned|build|test|pr|done   the step it starts
    pr-watch-ctl.sh ask <KEY> "<question>" [--recommended "<answer>" [--why "<line>"]] ["<question>" ...]
                                                                  the round's questions for you, each with the answer it
                                                                  recommends; it then waits for your answer
    pr-watch-ctl.sh unask <KEY> "<why>"                           it takes its open question back, answered elsewhere
    pr-watch-ctl.sh repo <KEY> <repo>                             your user named another watched repo: PR Watch ends
                                                                  this session and starts one there (tickets/repomove.py)
    pr-watch-ctl.sh question <KEY> --for <role> --blocks <what|none> --file <json> [--pr <repo>#<PR>]
                                                                  a question for someone else, in parts (the skill's
                                                                  "A question for someone else"); go on with what it
                                                                  does not block. --pr: a PR's fix session asks, and
                                                                  hears the answer itself
    pr-watch-ctl.sh decided <KEY> <id> "<what it read>"           the answer to that question read: one line

Prints what was kept or done; a key, a step, a question, a why or a repo that is not one, or unask with no open
question: exit 2 and why. So too a step or ask the ticket's table of states has no row for from where the ticket is
("<KEY> is in build: plan is not a step from there"): exit 2 and that line, nothing kept. A ticket your user claimed
(pr-watch-ctl.sh claim-ticket): exit 3, nothing kept, and the words that tell the session to stop there. So too
for `step <KEY> pr` on a ticket that left your user since the start, reassigned, Done or out of its sprint: Jira is
asked first, and the session stops before the push.

Why: the maintainer (2026-10-09): "I want a feature to start implementing it, so it will be really like ticket
workflow, from PR Watch, another universal skill like pr-fix inspired by ticket-workflow".
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import clock  # noqa: E402
import prwatch  # noqa: E402
import ticketchatmirror  # noqa: E402
from ticketchat import api as ticketchat  # noqa: E402
from tickets import api as tickets  # noqa: E402

SAID = {"step": lambda key, words: f"{key}: step {words}",
        "ask": lambda key, words: f"{key}: asked; wait for the answer, PR Watch brings it",
        "unask": lambda key, words: f"{key}: question taken back",
        "decided": lambda key, words: f"{key}: kept what you read of {words}"}
QUESTION = "question"                                  # a question for others: its flags, then a file of its parts
FLAGS = ("--for", "--blocks", "--file")                # each needed; "--pr" too from a PR's fix session
PR = re.compile(r"([\w.-]+)#(\d+)")
MOVED = "Moved to {repo}: its session starts there."   # the chat's line after a move that worked
REPO = "repo"                                          # the move to the repo your user named
CLAIMED = 3                                            # the exit of a ticket your user claimed: the session stops
STOP = ("Stop: your user claimed {key} ({by}). Run nothing more for it: leave your branch, your folder and the plan as "
        "they are. PR Watch shows the ticket as theirs.")
LEFT = ("Stop: {key} is no longer your user's to push: {why}. Push nothing and run nothing more for it: leave your "
        "branch, your folder and the plan as they are. PR Watch shows why on its row.")


def shown(state_dir, command, key, words, show):
    """The ticket's chat shows what the session said (`show`: ticketchatmirror.show's shape; it never raises): its ask, its
    question taken back, its plan, the build's start and its draft PR."""
    if command == "ask":
        show(state_dir, key, "ask", words if isinstance(words, str) else tickets.round_of(words)[0])
    elif command == QUESTION:
        show(state_dir, key, "ask", words["title"], label=f"Question for the {words['role']}")
    elif command == "unask":
        show(state_dir, key, "status", f"It took back its question: {words}", who="app")
    elif (command, words) == ("step", "planned"):
        show(state_dir, key, "plan", ticketchat.plan_text(state_dir, key), label=f"The plan · {key}")
    elif (command, words) == ("step", "build"):
        show(state_dir, key, "status", "Building: the plan is approved.", who="app")
    elif (command, words) == ("step", tickets.PUSH):
        show(state_dir, key, "pr-ready", "It opens its PR.")


def round_of(words):
    """The questions of `ask`'s words: a list of {"question", "recommended", "why"}. A text starts a question,
    --recommended and --why take the next word for the question before. None for words that fit no round."""
    asked, at = [], 0
    while at < len(words):
        if words[at] in ("--recommended", "--why"):
            if not asked or at + 1 == len(words):
                return None
            asked[-1][words[at][2:]] = words[at + 1]
            at += 2
        else:
            asked.append({"question": words[at]})
            at += 1
    return asked or None


def run(state_dir, args, at, acts=None, show=ticketchatmirror.show):
    """(exit code, what to print) for step, ask, unask or repo and their two arguments. acts: what starts the moved session
    (bin/ticketstart.py's ACTS by default); show: puts what it said in the ticket's chat too."""
    if args[:1] == [QUESTION]:
        return question(state_dir, args[1:], at, show)
    if args[:1] == ["ask"] and len(args) > 3:           # a round: several questions or a recommended answer
        rounds = round_of(args[2:])
        args = ["ask", args[1], rounds] if rounds else []
    if args[:1] == ["decided"]:                          # its key, the question's id and what it read
        args = ["decided", args[1], args[2:]] if len(args) == 4 else []
    if len(args) != 3 or args[0] not in (*SAID, REPO):
        return 2, __doc__
    command, key, words = args
    try:
        if command == "decided":
            tickets.decided(state_dir, key, words[0], words[1], at)
            return 0, SAID[command](key, words[0])
        if command == REPO:
            said = tickets.move_repo(prwatch.HOST, state_dir, acts or ticket_acts(), key, words)
            show(state_dir, key, "status", MOVED.format(repo=words), who="app")
            return 0, said
        if (command, words) == ("step", tickets.PUSH):
            tickets.before_push(prwatch.HOST, state_dir, key)
        getattr(tickets, command)(state_dir, key, words, at)
    except ValueError as wrong:
        return 2, str(wrong)
    except tickets.Claimed as claimed:
        return CLAIMED, STOP.format(key=claimed.key, by=claimed.claim.get("by") or "a terminal")
    except tickets.Left as left:
        return CLAIMED, LEFT.format(key=left.key, why=left.why)
    shown(state_dir, command, key, words, show)
    return 0, SAID[command](key, words)


def question(state_dir, args, at, show):
    """(exit code, what to print) for `question <KEY> --for <role> --blocks <what|none> --file <json> [--pr
    <repo>#<PR>]`: the question kept (tickets.question()), or 2 and why for a flag missing or a file whose parts break
    a rule."""
    flags = dict(zip(args[1::2], args[2::2]))
    pr = PR.fullmatch(flags.pop("--pr", "")) if len(args) == 9 else None
    if len(args) not in (7, 9) or set(flags) != set(FLAGS) or len(args) == 9 and not pr:
        return 2, __doc__
    key, role = args[0], flags["--for"]
    by = {"by": "fix", "repo": pr.group(1), "pr": int(pr.group(2))} if pr else {}
    try:
        with open(flags["--file"], encoding="utf-8") as source:
            parts = json.load(source)
        asked = tickets.question(state_dir, key, role, flags["--blocks"], parts, at, **by)
    except (OSError, ValueError) as wrong:               # json's errors are ValueErrors too
        return 2, str(wrong)
    except tickets.Claimed as claimed:
        return CLAIMED, STOP.format(key=claimed.key, by=claimed.claim.get("by") or "a terminal")
    shown(state_dir, QUESTION, key, {"title": parts["title"], "role": role}, show)
    return 0, f"{key}: asked the {role} ({asked}); go on with what it does not block"


def ticket_acts():
    """What a start of PR Watch's session does (bin/ticketstart.py): imported here, as only the move needs it."""
    import ticketstart
    return ticketstart.ACTS


def main():
    code, said = run(prwatch.load()["state_dir"], sys.argv[1:], clock.clock())
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
