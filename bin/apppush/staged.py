#!/usr/bin/python3
"""The fix session's word that it staged every fix, through PR Watch (bin/apppush/):

    pr-watch-ctl.sh fixes-staged <repo> <pr> [--note <file>] [--folder <path> | --diff <file>|-]

It says where the staged work is (the folder --folder names, the diff --diff sends, or with neither the folder the
command runs in: bin/fixplace.py) and, in --note, the PR comment to post with the push (a file, a few lines). The review
reads that work again; once it did and every finding and comment is settled, PR Watch folds it into the PR's one commit,
pushes with a lease on the head reviewed and posts the note and the replies the session wrote (bin/apppush/push.py).
The session pushes nothing and is told nothing more. Run in a window PR Watch started for a review, it refuses. Exit 1 and
why for a PR that is not one of your open PRs, an empty diff, a place that cannot hold the fix, and for a session while one
Auto-fix started has the PR (bin/takeover.py).

Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes": a push word read one way stalled a PR (2026-10-20), and a change
sent under another PR's ids never got its word (2026-10-27)."""
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import closedpr  # noqa: E402
import commentreport  # noqa: E402
import devtell  # noqa: E402
import fixplace  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import threadcarry  # noqa: E402
from branchhold import api as branchhold  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from thread import api as thread  # noqa: E402

SAID = "Fixes staged: {where}. The review reads them; PR Watch pushes once it did and all is settled."
STAGED = "staged · PR Watch pushes once the review read it"
OFF = "staged · {why}: the fixes stay staged for your push"
NOT_MINE = "{repo} #{pr}: not one of your open PRs at the last check"


def stage(config, repo_name, number, note, now=None, session=None, diff=None, folder=None, here=None, by=None,
          job="fixes"):
    """The fixes kept as staged, told to the review as read-this, the branch given back: (exit code, what to print).
    note: the PR comment to post with the push ("" for none). session, diff, folder, here: as handchange.finish() takes
    them; by: the session's name; job: the one that held the branch and gives it back (a check session's, not the
    fix session's)."""
    state_dir, now = config["state_dir"], now or prwatch.clock()
    taken = session and takeover.refusal(config, repo_name, number, session)
    if taken:
        return 1, taken
    if fixplace.empty(diff):
        return 1, fixplace.EMPTY
    review, pr = selfreview.read(config, repo_name, number) or {}, commentreport.card_pr(config, repo_name, number)
    if not pr:
        return 1, NOT_MINE.format(repo=repo_name, pr=int(number))
    kept, refused = commentreport.fix_place(config, repo_name, pr.get("head") or review.get("head"), review,
                                            pr.get("branch") or review.get("branch"), diff, folder, here)
    if refused:
        return 1, f"{repo_name} #{number}: nothing sent: {refused}"
    who = by or devtell.who(config, repo_name, number)
    fixpush.change(state_dir, repo_name, number, {"staged": {
        "folder": kept, "diff": diff or "", "note": note.strip(), "at": fixpush.stamp(now)}})
    thread.say(state_dir, repo_name, number, thread.YOU, thread.REVIEW, [], SAID.format(
        where="in " + kept if kept else "as the diff sent"), now, who=who, diff=diff or "", folder=kept)
    branchhold.give(state_dir, repo_name, number, job)
    branchhold.take(state_dir, repo_name, number, "push", now)   # kept until the push or its refusal: no rebase between
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: {who} staged the fixes")
    off = pushfixes.off(config, repo_name, number)
    return 0, OFF.format(why=off) if off else STAGED


def main():
    args, diff_file, folder = fixplace.split(sys.argv[1:]) or (None, None, None)
    args, note_file = fixplace.split_option(args or [], "--note")
    if len(args) != 2 or not args[1].isdigit() or note_file == "":
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: staged fixes are the fix session's word, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    closedpr.refuse(config, repo, int(args[1]))
    note = ""
    if note_file:
        with open(note_file, encoding="utf-8", errors="replace") as source:
            note = source.read()
    caller_session = caller.who(health) or {}
    code, said = stage(config, repo["name"], int(args[1]), note, session=caller_session.get("session"),
                       diff=fixplace.diff_named(diff_file), folder=folder, here=os.getcwd(),
                       by=caller_session.get("name"))
    print(said)
    if code == 0 and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given to the review now; one run already on it: the next turn does
    sys.exit(code)


if __name__ == "__main__":
    main()
