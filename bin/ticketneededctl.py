#!/usr/bin/python3
"""A ticket's session says a ticket is needed (pr-watch-ctl.sh ticket-needed), for My tickets (bin/newticket/needed.py):

    pr-watch-ctl.sh ticket-needed <KEY> --what "<one line>" --why "<one line>"

The ask shows on the story's row as "A ticket is needed"; your user opens the New ticket chat from it. The session never
drafts, creates or edits a ticket: it goes on with its own work and hears the new key once it is created
(bin/neededtell.py). The story comes from the kept read, the session from Claude Code's environment, the notes from the end
of the ticket's notes.md, a pasted secret cut. Exit 2 with the usage on bad words."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from core import clock  # noqa: E402
from newticket import api as newticket  # noqa: E402
import prwatch  # noqa: E402
import ticketchatmirror  # noqa: E402
from tickets import api as tickets  # noqa: E402

USAGE = 'usage: pr-watch-ctl.sh ticket-needed <KEY> --what "<one line>" --why "<one line>"'
TAIL = 3000                                            # characters of the ticket's notes the ask keeps
SAID = ("{key}: a ticket is needed; it shows on My tickets. Go on with your own work: PR Watch tells you its key once "
        "it is created.")


def notes_of(state_dir: str, key: str) -> str:
    """The last TAIL characters of the ticket's notes, a pasted secret cut; "" with none."""
    try:
        with open(os.path.join(tickets.folder(state_dir, key), "notes.md"), encoding="utf-8", errors="replace") as source:
            return newticket.clean_notes(source.read()[-TAIL:])[0]
    except OSError:
        return ""


def run(state_dir: str, args: list, environ, at: str, show=ticketchatmirror.show) -> tuple:
    """(exit code, what to print) for `<KEY> --what <line> --why <line>`; `show` puts the ask in the ticket's chat too."""
    given = dict(zip(args[1::2], args[2::2]))
    if len(args) != 5 or sorted(given) != ["--what", "--why"] or not newticket.KEY.fullmatch(args[0]):
        return 2, USAGE
    key = args[0]
    try:
        found, again = newticket.ask(state_dir, key, tickets.story_of(state_dir, key) or key, given["--what"], given["--why"],
                                            environ.get("CLAUDE_CODE_SESSION_ID", ""), notes_of(state_dir, key), at)
    except ValueError as wrong:
        return 2, f"{wrong}\n{USAGE}"
    prwatch.log_action(state_dir, f"{key} says a ticket is needed ({found['id']}){' again' if again else ''}")
    if not again:
        show(state_dir, key, "ticket-needed", f"What: {found['what']}\nWhy: {found['why']}", label="A ticket is needed", id=found["id"])
    return 0, SAID.format(key=key) + (" (asked again)" if again else "")


def main():
    code, said = run(prwatch.load()["state_dir"], sys.argv[1:], os.environ, clock.clock().strftime(clock.STAMP))
    print(said, file=sys.stderr if code else sys.stdout)
    sys.exit(code)


if __name__ == "__main__":
    main()
