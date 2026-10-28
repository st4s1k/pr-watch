#!/usr/bin/python3
"""A change the ticket's session hands the PR's fix session, through PR Watch (bin/handed/):

    pr-watch-ctl.sh change <repo> <pr> "<what>" [--why <link or a few words>] [--finding <id>]    hands it; prints its id (h1)
    pr-watch-ctl.sh change-done <repo> <pr> <h-id> "<what you did>" [--folder <path> | --diff <file>|-]

change: the session that runs it (the ticket's, or any) hands the PR's fix session a change to make, as an architect's
answer asks; the fix session is told it as a message of the PR's threads (kind "change"), with Auto-fix on or off, and
the change shows on the PR's My PRs card as an open item of that session. --finding f1 says the change is that open
finding's fix: it then shows in the finding's details, not as a row of its own; a "what" that names the AC of an open
finding ("With the AC 9 fix, …") rides with it too. change-done: the fix session staged it,
in the folder --folder names, or the diff --diff sends, or with neither the folder the command runs in, checked now
as a teammate's comment's fix is (bin/fixplace.py); it goes to the review as "fixed locally" with that place, so the
review reads that local work again, and with Auto-push on PR Watch pushes it with the findings' fixes once everything
is settled and the fix session said `fixes-staged` (bin/pushready.py, bin/apppush/): a change not done holds the push.
Run in a window pr-watch started for a review, both refuse. Exit 1 and why for a PR that is not one of your open PRs, a change it does not
know, and for a session while one Auto-fix started has the PR (bin/takeover.py).

Why: the maintainer, 2026-10-16, on a fix session that staged an architect's answer the story's session sent it, its
tests green, then waited: PR Watch's word to push came only after a finding or a teammate's comment was settled, and a
word relayed by another session rightly did not move it. Since 2026-10-27 no word to push is sent: PR Watch pushes.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import commentreport  # noqa: E402
import devtell  # noqa: E402
import fixplace  # noqa: E402
import handgrants  # noqa: E402
import localreview  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import threadcarry  # noqa: E402
from handed import api as handed  # noqa: E402
from myprs import api as myprs  # noqa: E402
from thread import api as thread  # noqa: E402

TERMINAL = "a terminal"                                # who handed it, when no Claude session ran the command
HANDED = "{id} · {by} hands you a change{why}{with_}:\n{what}"
AC_WORDS = re.compile(r"(?i)\bAC[\s#:-]*(\d[\w.]*)")       # "the AC 9 fix": the criterion a hand names
READ_IT = ("fixed locally, a change {by} handed (not one of your findings, and with no id to answer: only the fix "
           "session answers it): {what}. Done: {did}. It is staged with the rest: read the local work again before "
           "PR Watch pushes it. Your read is all PR Watch waits for: send no reply and no \"ready to push\" "
           "(there is no id to send it with); only a finding you raise on that work is told.")
DONE = "{id}: done, staged · on its My PRs card; the review reads your local work again"
DONE_ON_THE_PR = "{id}: done, on the PR at {head} · on its My PRs card"
NOT_MINE = "{repo} #{pr}: not one of your open PRs at the last check"


def rides(what, open_findings):
    """The id of the first open finding about the criterion `what` names ("the AC 9 fix"), else ""."""
    named = AC_WORDS.search(what)
    label = named.group(1).rstrip(".") if named else None
    return next((one["id"] for one in open_findings if label and myprs.criteria_label(one.get("ac")) == label), "")


def hand(config, repo_name, number, what, why, by, now=None, finding=None):
    """The change kept as open and told to the PR's fix session: (exit code, what to print). `finding`: the open
    finding it is the fix of (none: the one `what` names by its AC, if any)."""
    what, why, now = " ".join(str(what).split()), " ".join(str(why or "").split()), now or prwatch.clock()
    if not what:
        return 1, "say what to change"
    card = commentreport.card_pr(config, repo_name, number)
    if not card:
        return 1, NOT_MINE.format(repo=repo_name, pr=int(number))
    review = selfreview.read(config, repo_name, number) or {}
    open_findings = [one for one in review.get("findings") or [] if not one.get("mark")]
    if finding and finding not in [one["id"] for one in open_findings]:
        return 1, (f"{repo_name} #{int(number)}: no open finding {finding}; its open findings: "
                   f"{', '.join(one['id'] for one in open_findings) or 'none'}")
    finding = finding or rides(what, open_findings)
    change_id = handed.add(config["state_dir"], repo_name, number, what, why, by, now.strftime(prwatch.STAMP),
                           finding=finding)
    handed.replace_moves(config["state_dir"], repo_name, number, change_id)
    branch = card.get("branch") or review.get("branch")
    handgrants.grant(config, repo_name, number, what, branch)    # before the message: the session may run it when it reads it
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [change_id],
               HANDED.format(id=change_id, by=by, why=f" ({why})" if why else "",
                          with_=f" with {finding}" if finding else "", what=what), now,
               kind=thread.CHANGE, who=by)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {by} handed {change_id} to "
                                            f"{devtell.who(config, repo_name, number)}: {prwatch.one_line(what, 160)}")
    with_finding = f" · with {finding}" if finding else ""
    return 0, f"{change_id}: handed to the PR's fix session{with_finding} · on its My PRs card until it is done"


def ask_review(config, repo_name, number, now):
    """Each change done on the head the PR's private review is at, the review not asked yet at that head: told to the
    review as "fixed locally", with its folder or diff, so it reads that local work before the push (one done while
    the review was behind waits for it to reach that head). Returns how many."""
    review = selfreview.read(config, repo_name, number) or {}
    asks = handed.unasked(config["state_dir"], repo_name, number, review.get("head")) if review else []
    for change_id, change in asks:
        done = change["done"]
        thread.say(config["state_dir"], repo_name, number, thread.YOU, thread.REVIEW, [], READ_IT.format(
            by=change.get("by"), what=change.get("what"), did=done.get("did")), now,
            who=devtell.who(config, repo_name, number), diff=done.get("diff") or "", folder=done.get("folder") or "")
        handed.mark(config["state_dir"], repo_name, number, change_id, asked=review["head"], diff=None)
    return len(asks)


def ask_reviews(config, now, numbers):
    """The carry's turn: ask_review() for each PR of `numbers` [(repo name, number)]. Returns how many."""
    return sum(ask_review(config, repo_name, number, now) for repo_name, number in numbers if repo_name)


def unchanged(config, repo_name, number, review, diff, folder):
    """True when the work the fix session names is the one the review last read (the same patch at the head it
    reviewed): a change done with no new code has nothing to read."""
    if not localreview.current(review) or not (diff or folder):
        return False
    message = {"diff": diff} if diff else {"folder": folder}
    place, _ = localreview.in_place(config, repo_name, f"{repo_name} #{number}", review, message)
    if not place:
        return False
    folder_of, work = place[0], place[1]
    return localreview.patch_id(localreview.HERE if folder_of == localreview.SENT else folder_of, work) \
        == review["local"]["patch"]


def on_the_pr(config, repo_name, number, review, head, diff, folder):
    """True when the work the fix session names has nothing beyond the PR's head: its folder holds no change against
    it. A diff sent, or no folder named, says nothing of that."""
    if diff or not folder or not head:
        return False
    place, _ = localreview.in_place(config, repo_name, f"{repo_name} #{number}", {**review, "head": head},
                                    {"folder": folder})
    return bool(place) and not place[1].strip()


def finish(config, repo_name, number, change_id, did, now=None, session=None, diff=None, folder=None, here=None):
    """The fix session's word that it staged the change, where, told to the review: (exit code, what to print).
    session, diff, folder, here: as commentreport.report() takes them."""
    state_dir, now = config["state_dir"], now or prwatch.clock()
    taken = session and takeover.refusal(config, repo_name, number, session)
    if taken:
        return 1, taken
    if not did.strip():
        return 1, "say what you did, in one line"
    if fixplace.empty(diff):
        return 1, fixplace.EMPTY
    changes = handed.of(state_dir, repo_name, number)
    if change_id not in changes:
        return 1, f"{repo_name} #{number}: no handed change {change_id}; its changes: {', '.join(changes) or 'none'}"
    review, pr = selfreview.read(config, repo_name, number) or {}, commentreport.card_pr(config, repo_name, number)
    head = pr.get("head") or review.get("head")
    kept, refused = commentreport.fix_place(config, repo_name, head, review, pr.get("branch") or review.get("branch"),
                                            diff, folder, here)
    if refused:
        return 1, f"{repo_name} #{number}: nothing sent: {refused}"
    handed.done(state_dir, repo_name, number, change_id, " ".join(did.split()), now.strftime(prwatch.STAMP), head,
                folder=kept, diff=diff, rebased=handed.local_sha(changes[change_id].get("what"), kept, head))
    if unchanged(config, repo_name, number, review, diff, kept):
        handed.mark(state_dir, repo_name, number, change_id, read=now.strftime(prwatch.STAMP))
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: {devtell.who(config, repo_name, number)} did "
                                  f"{change_id}: {prwatch.one_line(did, 160)}")
    ask_review(config, repo_name, number, now)            # the review reads it before the fix session pushes it
    if on_the_pr(config, repo_name, number, review, head, diff, kept):
        return 0, DONE_ON_THE_PR.format(id=change_id, head=head[:7])
    return 0, DONE.format(id=change_id)


def parsed(args):
    """("change"|"change-done", the other arguments, --why, --diff's file, --folder, --finding) or None for a usage
    error."""
    if not args or args[0] not in ("change", "change-done"):
        return None
    word, rest = args[0], args[1:]
    rest, why = fixplace.split_option(rest, "--why")
    rest, finding = fixplace.split_option(rest, "--finding")
    split = fixplace.split(rest) if word == "change-done" else (rest, None, None)
    if not split or "" in (why, finding) or (word == "change-done" and (why, finding) != (None, None)):
        return None
    rest, diff_file, folder = split
    if len(rest) != (3 if word == "change" else 4) or not rest[1].isdigit():
        return None
    return word, rest, why, diff_file, folder, finding


def main():
    found = parsed(sys.argv[1:])
    if not found:
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: a handed change is between the ticket's sessions, not the review's")
    word, args, why, diff_file, folder, finding = found
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    session = caller.who(health)
    number = int(args[1])
    if word == "change":
        code, said = hand(config, repo["name"], number, args[2], why, (session or {}).get("name") or TERMINAL,
                          finding=finding)
    else:
        code, said = finish(config, repo["name"], number, args[2], args[3], session=(session or {}).get("session"),
                            diff=fixplace.diff_named(diff_file), folder=folder, here=os.getcwd())
    print(said)
    if code == 0 and thread.claim(config["state_dir"], repo["name"], number, prwatch.clock()):
        threadcarry.spawn(repo["name"], number)          # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
