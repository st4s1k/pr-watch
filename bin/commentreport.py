#!/usr/bin/python3
"""Your session's word on a teammate's comment on your PR (bin/teamcomments/), one per comment, as pr-watch's message
about the comment asks:

    commentreport.py <repo> <pr> <c-id> fixed|"your call"|"not changed" "<why, one line>" [--reply "<the reply>"]
                     [--folder <path> | --diff <file>|-]
    pr-watch-ctl.sh comment …                    the same, as the messages pr-watch sends to your session say it

fixed: changed in your checkout and staged, not committed or pushed yet, in the folder --folder names, or the diff
--diff sends (a file, "-": stdin), or with neither the folder the command runs in: checked now as a finding's reply's
is (bin/fixplace.py), and refused at once when it cannot hold the fix: "Say where the fix is: --folder <your worktree>
or --diff <file>"; your call: only your user can decide it, say why; not changed: say why. --reply (optional): your
reply to the teammate, shown under the comment until a reply of yours is on GitHub: your user's Post on the My PRs
card posts it there, or, with the PR's Auto-push on, your session once its push is seen (bin/postreplies.py): a
fix's, and with Post every reply on (Settings › Automation) a "not changed" one too, posted now when no push is due.
The word shows under the comment on its card, and "your call" needs your user's call (bin/needsyou.py: the card,
Needs you, the menu bar, one notification). A fix goes to the review as "fixed locally" with that folder or diff
(bin/teamcarry.py ask_review(): now, or once the review is at the PR's head), so it reads that local work again
(bin/localreview.py): PR Watch pushes it with the findings' fixes once everything is settled and your session said
`fixes-staged` (bin/pushready.py, bin/apppush/). Run
in a window pr-watch started (a review's), it refuses: the word is your session's. Exit 1 and why for a PR, a comment or
a word it does not know, and for a session while one Auto-fix started has the PR (bin/takeover.py: it is taken).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from health import api as health  # noqa: E402
import cardread  # noqa: E402
import devtell  # noqa: E402
import fixplace  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import postreplies  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import selfreview  # noqa: E402
import takeover  # noqa: E402
import teamcarry  # noqa: E402
import threadcarry  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

SAID = {teamcomments.FIXED: "{label}: fixed, staged · on its My PRs card; the review reads your local work again",
        teamcomments.CALL: "{label}: your user's call · on its My PRs card, as needs your call",
        teamcomments.UNCHANGED: "{label}: not changed · on its My PRs card"}
POST, AFTER_PUSH, NOW = "post", "after the push", "now"   # who posts the reply, and when: draft()
DRAFT = {POST: "; your reply waits there for your user's Post",
         AFTER_PUSH: "; PR Watch posts your reply once it pushed",
         NOW: "; your reply is posted now, as Post every reply is on:"}


def card_pr(config, repo_name, number):
    """The PR as the last check read it (bin/cardread.py): {"head" (the fix is staged on it), "branch", …}; {} when
    not read."""
    mine = (cardread.load(config)["repos"].get(repo_name) or {}).get("mine") or []
    return next((pr for pr in mine if pr.get("number") == int(number)), {})


def fix_place(config, repo_name, head, review, branch, diff, folder, here):
    """(the folder kept with a fix, "" for none; why it is refused, "" when it is not): fixplace.fixed() against the
    head the fix is staged on, the head reviewed or a newer one; nothing to check while that head is not known."""
    called = localreview.REVIEWED if head == review.get("head") else "the PR's head"
    return fixplace.fixed(config, repo_name, {"head": head, "branch": branch}, diff, folder, here, called) \
        if head else ("", "")


def draft(config, repo_name, number, state):
    """Who posts the reply drafted with a word, and when: with the PR's Auto-push on a fix's after its push, and with
    Post every reply on a "not changed" one with the fixes' replies after the push, or now when no push is due
    (bin/postreplies.py); else your user's Post."""
    if not pushfixes.active(config, repo_name, number) or state == teamcomments.CALL:
        return POST
    if state != teamcomments.UNCHANGED:
        return AFTER_PUSH
    if not teamcomments.every_reply(config):
        return POST
    return AFTER_PUSH if postreplies.push_due(config, repo_name, number) else NOW


def report(config, repo_name, number, name, state, why, reply="", now=None, session=None, diff=None, folder=None,
           here=None):
    """Keeps your session's word on one comment; a fix told to the review, with where it is, a call announced: (exit
    code, what to print). session: the id of the Claude session that ran the command, None from a terminal; diff:
    the diff it sent (None: none); folder: its --folder (None: none); here: the folder it runs in (None: run from
    code)."""
    state_dir, now = config["state_dir"], now or prwatch.clock()
    taken = session and takeover.refusal(config, repo_name, number, session)
    if taken:
        return 1, taken
    if state not in teamcomments.STATES:
        return 1, f"say {', '.join(repr(one) for one in teamcomments.STATES)}, not {state!r}"
    if not why.strip():
        return 1, "say why, in one line"
    if fixplace.empty(diff):
        return 1, fixplace.EMPTY
    key = thread.key_of(repo_name, number)
    record = teamcomments.found(state_dir).get(key)
    found = teamcomments.named(record, name)
    if not found:
        return 1, f"{repo_name} #{number}: no teammate's comment {name}; its comments: " \
            f"{teamcomments.labels(record) or 'none'}"
    label, review, who = teamcomments.label(found), selfreview.read(config, repo_name, number) or {}, \
        devtell.who(config, repo_name, number)
    pr = card_pr(config, repo_name, number)
    head = pr.get("head") or review.get("head")
    kept, refused = fix_place(config, repo_name, head, review, pr.get("branch") or review.get("branch"), diff, folder,
                              here) if state == teamcomments.FIXED else ("", "")
    if refused:
        return 1, f"{repo_name} #{number}: nothing sent: {refused}"
    teamcomments.say(state_dir, key, found["id"], state, " ".join(why.split()), reply.strip(),
                     now.strftime(prwatch.STAMP), head=head, seen=teamcomments.newest(found), folder=kept,
                     diff=diff if state == teamcomments.FIXED else None)
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: {who} on {found.get('by')}'s comment {label}: {state}: "
                                  f"{prwatch.one_line(why, 160)}")
    if state == teamcomments.FIXED:                   # the review reads it before PR Watch pushes it
        teamcarry.ask_review(config, repo_name, number, now)
    if state == teamcomments.CALL:
        needsyou.announce(config, repo_name, number)
    said = SAID[state].format(label=label)
    if not reply.strip():
        return 0, said
    when = draft(config, repo_name, number, state)
    if when != NOW:
        return 0, said + DRAFT[when]
    code, posted = postreplies.run(config, repo_name, number)
    return code, f"{said}{DRAFT[NOW]}\n{posted}"


def main():
    args, reply = fixplace.split_option(sys.argv[1:], "--reply")
    parsed = fixplace.split(args)                       # one place for the fix: a diff or a folder
    if not parsed or len(parsed[0]) != 5 or not parsed[0][1].isdigit() or reply == "":
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: the word on a teammate's comment is the session's on the PR's branch, not the review's")
    args, diff_file, folder = parsed
    diff = fixplace.diff_named(diff_file)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    code, said = report(config, repo["name"], int(args[1]), args[2], args[3], args[4], reply or "",
                        session=(caller.who(health) or {}).get("session"), diff=diff, folder=folder, here=os.getcwd())
    print(said)
    told = code == 0 and args[3] == teamcomments.FIXED
    if told and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))   # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
