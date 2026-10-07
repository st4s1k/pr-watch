"""The short passes' commands, as `watch-prs.py` runs them (bin/shortpass.py). Each takes <repo> <pr> <session> first;
an end makes the session's pass over, as release does.

    conflict-start, conflict-end [--none]    a conflict pass (bin/conflicts.py)
    checks-start, checks-log <run>, checks-artifact <run> <name>, checks-end [--none]
                                             a failing-check pass (bin/checkpass.py, bin/checkread.py)
"""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import prwatch  # noqa: E402

ARTIFACT = re.compile(r"[\w][\w .-]*")                 # an artifact's name: a folder of the session's own
END = lambda args: len(args) == 3 or (len(args) == 4 and args[3] == "--none")
COMMANDS = {                                           # each command: its kind, what follows <session>, its check
    "conflict-start": ("conflict", "", lambda args: len(args) == 3),
    "conflict-end": ("conflict", " [--none]", END),
    "checks-start": ("checks", "", lambda args: len(args) == 3),
    "checks-log": ("checks", " <run>", lambda args: len(args) == 4 and args[3].isdigit()),
    "checks-artifact": ("checks", " <run> <name>",
                        lambda args: len(args) == 5 and args[3].isdigit() and bool(ARTIFACT.fullmatch(args[4]))),
    "checks-end": ("checks", " [--none]", END),
}


def main(config, action, args, pr_args, session_arg):
    """Runs one command and exits with its code. pr_args(config, args) -> (repo, number), session_arg(text) -> the
    session id: watch-prs.py's own checks."""
    kind, more, fits = COMMANDS[action]
    if not fits(args):
        sys.exit(f"usage: watch-prs.py {action} <repo> <pr> <session>{more}")
    repo, number = pr_args(config, args)
    session = session_arg(args[2])
    own = background.home(config, background.session_name(repo["name"], number))
    code, message = RUNS[kind](config, action, args, repo, number, session, own)
    if message:
        print(message)
    if code == 0 and action.endswith("-start"):
        background.begun(config, session)
    if code == 0 and action.endswith("-end"):
        background.ended(config, session)
    sys.exit(code)


def conflict(config, action, args, repo, number, session, own):
    import conflicts
    private = conflicts.record(config, repo["name"], number).get("author") == repo["me"]   # yours: nothing on GitHub
    if action == "conflict-start":
        os.makedirs(own, exist_ok=True)
        return conflicts.start_info(config, repo, number, own), ""
    try:
        return conflicts.end(config, repo, number, own, private, none=len(args) == 4)
    except Exception as failure:                          # gh: the comment was not posted
        return 1, f"not posted: {prwatch.one_line(failure, 200)}"


def checks(config, action, args, repo, number, session, own):
    import checkpass
    import checkread
    from failingchecks import api as failingchecks
    try:
        if action == "checks-start":
            os.makedirs(own, exist_ok=True)
            return checkpass.start_info(config, repo, number, own, folder(config, repo, number, session)), ""
        if action == "checks-log":
            return 0, checkread.failed_log(repo, int(args[3]))
        if action == "checks-artifact":
            return 0, "\n".join(checkread.download(repo, int(args[3]), args[4], os.path.join(own, "artifacts", args[4]))
                                ) or "the artifact has no files"
        private = bool(failingchecks.of(config["state_dir"], repo["name"], number).get("mine"))   # yours: the card
        return checkpass.end(config, repo, number, own, private, none=len(args) == 4)
    except Exception as failure:                          # gh: not read, or not posted
        return 1, f"{action} failed: {prwatch.one_line(failure, 200)}"


RUNS = {"conflict": conflict, "checks": checks}      # each kind: its commands' runner


def folder(config, repo, number, session):
    """The folder a failing-check pass works in: its own copy of pr-watch's clone, or the clone; never yours."""
    record = background.load(background.home(config, "sessions.json"), {}).get(
        background.session_name(repo["name"], number)) or {}
    found = background.folder_of(config, record) if record.get("session") == session and record.get("checks") else None
    return found if found and found != repo.get("folder") else os.path.join(config["state_dir"], "checkouts",
                                                                           repo["name"])
