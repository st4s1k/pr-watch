#!/usr/bin/python3
"""After the push Auto-push asked for: your session posts the replies it drafted to the teammates' comments that push
fixed, as pr-watch's message after the push says (bin/pushseen.py):

    postreplies.py <repo> <pr>
    pr-watch-ctl.sh post-replies <repo> <pr>     the same, as pr-watch's message to your session says it

Each goes through Post's path (bin/teamcomments/post.py): once, in your user's name, as a reply in the comment's
thread; one that timed out is not posted again until the next read shows it did not land; the comment counts as
answered at once. Each thread is read again on GitHub first: one where a reply of yours is there already gets nothing.
The replies of comments said fixed whose fix that push carried, and with Post every reply on (Settings › Automation) the
"not changed" ones once no push is due (nothing fixed waits to be pushed: they go up with the fixes' replies after
it, or at once when there is none): such a comment then holds Merge until its author reads your reply
(bin/teamcomments/readback.py). Off, a "not changed" reply waits for your user's Post on the card. It refuses while
Push in My PRs' flow, the PR's Auto-fix or its Auto-push is off (Post is your user's then), and in a window pr-watch
started (a review's). pr-watch never resolves a thread; your session follows its own rules.
Exit 1 when one failed to post (GitHub refused it, or it may not have landed); 0 when nothing was left to post.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import pushfixes  # noqa: E402
import selfreview  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

BY = "your session, after its push"                    # who posted it, in actions.log
DONE = (200, 409)                                      # posted, or nothing left to post (a reply of yours is there)


def push_due(config, repo_name, number):
    """True while a fix waits for your session's push: a finding of the PR's private review fixed in your checkout, or
    a teammate's comment said fixed and not pushed."""
    record = selfreview.read(config, repo_name, number) or {}
    local = any(isinstance(item, dict) and item.get("mark") == selfreview.LOCALLY
                for item in record.get("findings") or [])
    return local or bool(teamcomments.flow(config["state_dir"], repo_name, number, record.get("head"))["fixed"])


def unchanged_too(config, repo_name, number):
    """True when the "not changed" replies go up now: Post every reply on, and no push due."""
    return teamcomments.every_reply(config) and not push_due(config, repo_name, number)


def run(config, repo_name, number, host=None):
    """Posts each reply your session drafted to a comment its push fixed, and with Post every reply on and no push
    due each "not changed" one too: (exit code, what to print, a line each)."""
    host, state_dir = host or prwatch.HOST, config["state_dir"]
    why = pushfixes.off(config, repo_name, number)
    if why:
        return 1, f"{repo_name} #{number}: not posted: {why}, so Post on its My PRs card is your user's"
    drafted = teamcomments.replies(state_dir, repo_name, number, unchanged_too(config, repo_name, number))
    if not drafted:
        return 0, f"{repo_name} #{number}: no reply to post: none drafted to a comment a push of yours fixed"
    lines, code = [], 0
    for one in drafted:
        status, answer = teamcomments.reply(host, state_dir, thread.key_of(repo_name, number), one, by=BY)
        lines.append(f"{teamcomments.label(one)}: {answer['message']}")
        code = code or (0 if status in DONE else 1)
    return code, "\n".join(lines)


def main():
    args = sys.argv[1:]
    if len(args) != 2 or not args[1].isdigit():
        sys.exit(__doc__)
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit("pr-watch: the replies are the session's on the PR's branch, not the review's")
    config = prwatch.load()
    code, said = run(config, prwatch.find_repo(config, args[0])["name"], int(args[1]))
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
