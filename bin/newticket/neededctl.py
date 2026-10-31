"""A ticket's session says a ticket is needed (pr-watch-ctl.sh ticket-needed), for My tickets (bin/newticket/needed.py):

    pr-watch-ctl.sh ticket-needed <KEY> --what "<one line>" --why "<one line>"

The ask shows on the story's row as "A ticket is needed"; your user opens the New ticket chat from it. The session never
drafts, creates or edits a ticket: it goes on with its own work and hears the new key once it is created
(bin/neededtell.py). The story comes from the kept read, the session from Claude Code's environment, the notes from the end
of the ticket's notes.md, a pasted secret cut. Exit 2 with the usage on bad words.

    pr-watch-ctl.sh ticket-needed-done <KEY> <id> --why "<one line>"

The story's own session takes an ask back when the work went into a PR of its own ticket: the ask is "withdrawn" and leaves
My tickets at once; its why and who are in the action log. An ask of another story is refused and stays.

Why: the maintainer, 2026-10-29: a story's session opened a PR of the same ticket and said "ignore or dismiss
it on My tickets", but no session could take the ask back, so My tickets kept showing it."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import caller, clock, log  # noqa: E402
from health import api as health  # noqa: E402
from newticket import api as newticket  # noqa: E402
from tickets import api as tickets  # noqa: E402

USAGE = 'usage: pr-watch-ctl.sh ticket-needed <KEY> --what "<one line>" --why "<one line>"'
DONE_USAGE = 'usage: pr-watch-ctl.sh ticket-needed-done <KEY> <id> --why "<one line>"'
TAIL = 3000                                            # characters of the ticket's notes the ask keeps
SAID = ("{key}: a ticket is needed; it shows on My tickets. Go on with your own work: PR Watch tells you its key once "
        "it is created. Its id is {id}.")


def notes_of(state_dir: str, key: str) -> str:
    """The last TAIL characters of the ticket's notes, a pasted secret cut; "" with none."""
    try:
        with open(os.path.join(tickets.folder(state_dir, key), "notes.md"), encoding="utf-8", errors="replace") as source:
            return newticket.clean_notes(source.read()[-TAIL:])[0]
    except OSError:
        return ""


def waiting(state_dir: str, story: str) -> str:
    """One line, "<id> · <what>", for each ask of `story` that waits."""
    lines = [f"{one['id']} · {one['what']}" for one in newticket.needed.listed(state_dir)
             if one["story"] == story and one["state"] in newticket.needed.LIVE]
    return "\n".join(lines) or f"No ask of {story} waits."


def done(state_dir: str, args: list, by: str, at: str, show) -> tuple:
    """(exit code, what to print) for `<KEY> <id> --why <line>`: the ask of KEY's story is withdrawn."""
    if len(args) != 4 or args[2] != "--why" or not newticket.KEY.fullmatch(args[0]):
        return 2, DONE_USAGE
    key, ask_id, why = args[0], args[1], args[3]
    story = tickets.story_of(state_dir, key) or key
    try:
        newticket.withdraw(state_dir, ask_id, story, why, by, at)
    except ValueError as wrong:
        return 2, f"{wrong}\n{waiting(state_dir, story)}"
    log.log_action(state_dir, f"{key} took back its ticket ask ({ask_id}) by {by}: {why}")
    show(state_dir, key, "status", f"It took back its ask for a ticket: {why}", who="app")
    return 0, f"{key}: ask {ask_id} closed; it left My tickets."


def run(state_dir: str, args: list, environ, at: str, show, by: str = "a terminal") -> tuple:
    """(exit code, what to print) for `<KEY> --what <line> --why <line>`, or `done <KEY> <id> --why <line>`; `show` puts
    the ask in the ticket's chat too."""
    if args[:1] == ["done"]:
        return done(state_dir, args[1:], by, at, show)
    given = dict(zip(args[1::2], args[2::2]))
    if len(args) != 5 or sorted(given) != ["--what", "--why"] or not newticket.KEY.fullmatch(args[0]):
        return 2, USAGE
    key = args[0]
    try:
        found, again = newticket.ask(state_dir, key, tickets.story_of(state_dir, key) or key, given["--what"], given["--why"],
                                            environ.get("CLAUDE_CODE_SESSION_ID", ""), notes_of(state_dir, key), at)
    except ValueError as wrong:
        return 2, f"{wrong}\n{USAGE}"
    log.log_action(state_dir, f"{key} says a ticket is needed ({found['id']}){' again' if again else ''}")
    if not again:
        show(state_dir, key, "ticket-needed", f"What: {found['what']}\nWhy: {found['why']}", label="A ticket is needed", id=found["id"])
    return 0, SAID.format(key=key, id=found["id"]) + (" (asked again)" if again else "")


def main(state_dir: str, argv: list, show) -> int:
    """The command line (bin/ticketdraftctl.py needed): what run() says is printed, to stderr on a bad call; `show` is
    the top's (bin/ticketchatmirror.py). Returns the exit code."""
    by = (caller.who(health) or {}).get("name") or "a terminal"
    code, said = run(state_dir, argv, os.environ, clock.clock().strftime(clock.STAMP), show, by=by)
    print(said, file=sys.stderr if code else sys.stdout)
    return code
