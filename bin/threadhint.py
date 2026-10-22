#!/usr/bin/python3
"""What a Claude session in your repo hears when its PR's own Auto-fix is on and pr-watch has not told it yet
(through Claude Code's messaging: bin/devtell.py): pr-watch's one hook in ~/.claude/settings.json
(bin/session-start.sh) runs this at a session's start and at each prompt, and prints the PR's open findings with the
command that answers them, as devtell's first message says it; once every finding is settled, with Enable Auto-push
and the PR's Auto-push on, and its checkout clear, the word to push them in the PR's one commit (bin/pushfixes.py), as
pr-watch's message says it. Nothing to set: the session's folder gives the repo (its git origin, a watched repo,
with "Show waiting PRs when you start Claude" on) and its branch the PR (the head branch its private review read).
Once per review head per session (the push: once per work the review read; heard.json in the state folder); a
session on another branch, or in another folder, hears nothing, and so does one that is not the PR's ticket's own
session (the first to hear becomes it: bin/ticketsession.py). After PR Watch's own session pushed the PR, any session
of yours on the branch whose checkout lacks that push first hears to pull it, once (bin/pullnote.py). With Enable
Auto-fix off, or the PR's own off, nobody hears anything (pr-watch tells your sessions nothing by itself).

It answers within LIMIT s: Claude Code holds the prompt until it ends, and a message from another session too, so a
read that stalls (a GitHub read, a lock) is left for that prompt, the next one tries again, and Errors says so once
per folder (bin/errors/: a count). Seen 2026-10-16: a ticket's session sat in "running UserPromptSubmit hook · 2m
19s" and PR Watch's send of your answer to it timed out.

    threadhint.py <session id> <folder>    prints the findings, or nothing
"""
import json
import os
import re
import sys
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
from devsession.api import devsession  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from core import files  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

HEARD = "heard.json"                                   # in the state folder: {"<repo>#<PR> <head>": {session: when}},
#                                                        and "<repo>#<PR>@pull <sha>" for the note to pull
FROM = " (from pr-watch's hook)"
LIMIT = 4                                              # s the hook may take: Claude Code waits on it at each prompt
SOURCE = "Claude sessions"                             # the Errors panel's source of a hook out of time


def pr_on_branch(config, repo, branch, fixing):
    """(number, its private review) of the PR of `repo` whose own Auto-fix is on (fixing: myprs.auto_fixes()) and whose
    head branch is `branch`, or None."""
    for key in fixing:
        name, number = thread.pr_of(key)
        review = selfreview.read(config, name, number) if name == repo["name"] else None
        if review and review.get("branch") == branch:
            return number, review
    return None


def first_time(config, key, session, now):
    """True the first time this session hears of this review head; the heard list keeps only the heads asked of."""
    path = os.path.join(config["state_dir"], HEARD)
    with files.locked(path):
        heard = read(path)
        if session in heard.get(key, {}):
            return False
        pr = key.split(" ")[0]                            # an older head of the same PR: heard no more
        heard = {kept: value for kept, value in heard.items() if isinstance(value, dict)
                 and (kept == key or kept.split(" ")[0] != pr)}
        heard.setdefault(key, {})[session] = now.strftime(prwatch.STAMP)
        prwatch.write_json(path, heard)
    return True


def read(path):
    try:
        with open(path) as source:
            data = json.load(source)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def line(config, session, folder, now=None):
    """The findings for this session in `folder`, or "" (nothing open on its branch, or heard already). No PR's
    Auto-fix on: no git call (every prompt of every session asks)."""
    fixing = myprs.auto_fixes(config) if myprs.auto_fix_enabled(config) else {}
    if not fixing:
        return ""
    repo = prwatch.session_repo(config, folder)
    branch = devsession.branch_of(folder) if repo else ""
    found = pr_on_branch(config, repo, branch, fixing) if branch else None
    if not found:
        return ""
    import pullnote                                       # here, as pushfixes: most prompts need none of it
    number, review = found
    now, key = now or prwatch.clock(), thread.key_of(repo["name"], number)
    pull = pullnote.line(config, repo["name"], number, review, session, folder,
                         lambda sha: first_time(config, f"{key}@pull {sha}", session, now))
    said = told(config, repo, number, review, session, folder, branch, now, key)
    return "\n\n".join(one + FROM for one in (pull, said) if one)


def told(config, repo, number, review, session, folder, branch, now, key):
    """line()'s findings, or the word to push, for a session on the PR's branch; "" when it has nothing to hear."""
    import pushfixes                                      # here: its import is heavy, and most prompts need none of it
    if devtell.told_it(config, repo["name"], number, session):
        return ""                                         # pr-watch's messages reach it: the push's too
    if devtell.stopped_for(devtell.of(config, repo["name"], number), session):
        return ""                                         # you stopped telling it (Stop telling on the card)
    if not ticketsession.hears(config, repo["name"], number, review, session, now):
        return ""                                         # another session is the ticket's own
    if not findingwords.open_findings(settle.work(review, settle.of(config["state_dir"], repo["name"], number))):
        ids = pushfixes.ready(config, repo["name"], number, review, now)   # all settled: the push, once per work read
        return pushfixes.hint(config, repo["name"], number, review, ids) if ids and first_time(
            config, f"{key} {review.get('head')} push {review['local']['patch']}", session, now) else ""
    if not first_time(config, f"{key} {review.get('head')}", session, now):
        return ""
    if health.messaging(session):                       # pr-watch tells it each new message from now on
        devtell.heard(config, repo["name"], number, session, now)
    review = settle.work(review, settle.of(config["state_dir"], repo["name"], number))   # no finding gone to you
    import devcheckouts                                   # here, as pushfixes: only a first hearing needs them
    import devintro
    here = {"session": session, "cwd": folder, "repo": repo["name"], "branch": branch}   # on the PR's branch
    return devtell.first(repo["name"], number, review, branch, True,
                         push=pushfixes.active(config, repo["name"], number),
                         intro=devintro.lines(config, repo["name"], number, review, here),
                         fixer=devcheckouts.fixer(config, repo["name"], number, here))


def within(work, limit=None):
    """work()'s answer ("" when it raised), or None when it takes longer than `limit` s (LIMIT): it is left running,
    unwaited, and ends with the hook's process."""
    said = []

    def run():
        try:
            said.append(work())
        except (Exception, SystemExit):                   # SystemExit: no config yet
            said.append("")
    worker = threading.Thread(target=run, daemon=True)
    worker.start()
    worker.join(LIMIT if limit is None else limit)
    return said[0] if said else None


def out_of_time(config, folder):
    """Errors records the hook that ran out of time, once per folder."""
    prwatch.report(SOURCE, "warning", f"pr-watch's prompt hook took over {LIMIT} s in {folder}: its findings were left "
                   "for that prompt", fix_hint="The next prompt tries again. A slow GitHub or git read, or a file "
                   "another process holds, stalls it.", state_dir=config["state_dir"], group=f"prompt hook {folder}")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    session = re.sub(r"[^A-Za-z0-9._-]", "_", sys.argv[1])[:128]
    try:                                                  # every prompt of every session runs it: silent on any failure
        config = prwatch.load()
        said = within(lambda: line(config, session, sys.argv[2]) or "")
        if said is None:
            out_of_time(config, sys.argv[2])
    except (Exception, SystemExit):                       # SystemExit: no config yet
        return
    if said:
        print(said)


if __name__ == "__main__":
    main()
