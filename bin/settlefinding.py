#!/usr/bin/python3
"""The review's verdict on your session's answer about one finding of your PR's private review (bin/settle/): the
better fix wins, whoever proposed it, and each round must bring something new.

    settlefinding.py <repo> <pr> <id> agreed "<the fix in a few words>" [--fix "<snippet>"]
    settlefinding.py <repo> <pr> <id> "not a problem" "<why>"
    settlefinding.py <repo> <pr> <id> "left as is" "<what stays open>"
    settlefinding.py <repo> <pr> <id> round|repeated "<the review's position>" "<your session's position>"

agreed: your session builds, tests and stages it (--fix: its snippet replaces the review's on the card); the review
reads the staged change and marks it fixed locally (bin/selfmark.py, after bin/localreview.py's read). "not a
problem" and "left as is" mark the finding too (a fallback taken is never fixed); a round or an agreed fix after them
takes that mark off. round: no agreement yet; a repeated position or the third round sends the finding to the person
("your call", both positions on the card, one notification: bin/needsyou.py), and your session hears it leaves the
finding alone. A finding marked by the person on the card, gone to them or picked by them takes no verdict. Exit 1
and why.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import selfmark  # noqa: E402
import selfreview  # noqa: E402
import threadcarry  # noqa: E402
from core.files import locked  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

MARKS = {settle.NOT_A_PROBLEM: "not relevant", settle.LEFT: selfreview.LEFT}   # the verdicts that mark the finding
YOUR_CALL = ("{id} goes to the person ({why}): review: {review} · you: {session}. Leave it until they pick on the "
             "My PRs card; pr-watch tells you what they pick.")


def replace_fix(config, repo_name, number, finding, snippet):
    """The agreed fix's snippet in place of the review's, in the record: the card, Copy as prompt and what pr-watch
    tells your session show the fix both took."""
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        record = selfreview.read(config, repo_name, number) or {}
        for item in record.get("findings") or []:
            if item.get("id") == finding:
                item["fix"] = selfreview.text(snippet, 4000)
        prwatch.write_json(path, record)


def record_verdict(config, repo_name, number, finding, verdict, texts, snippet="", now=None):
    """Records the verdict; marks the finding when it settles it, takes the review's own mark off when it opens the
    debate again (a round, or an agreed fix after "not a problem"), puts an agreed snippet in place of the review's
    fix, and tells your session when the finding goes to the person: (exit code, what to print, True when your
    session has a message)."""
    review = selfreview.read(config, repo_name, number)
    found = next((item for item in (review or {}).get("findings") or [] if item.get("id") == finding), None)
    if not found:
        return 1, f"{repo_name} #{number}: no finding {finding} in its private review", False
    if found.get("markBy") == "you":
        return 1, f"{repo_name} #{number}: {finding} was marked {found.get('mark')} on the card by the person: final", \
            False
    now = now or prwatch.clock()
    ok, said = settle.settle(config["state_dir"], repo_name, number, finding, verdict, texts, now)
    if not ok:
        return 1, f"{repo_name} #{number}: {said}", False
    if verdict in MARKS or found.get("mark") in MARKS.values():   # settled now, or open again
        marked, why = selfmark.mark(config, repo_name, number, finding, MARKS.get(verdict, ""),
                                    texts[0] if verdict in MARKS else "")
        if not marked:
            return 1, why, False
    localreview.note_verdict(config, repo_name, number, finding, verdict != settle.AGREED)   # after a read of your work
    if verdict == settle.AGREED and snippet.strip():
        replace_fix(config, repo_name, number, finding, snippet)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: the review settled {said}")
    entry = settle.of(config["state_dir"], repo_name, number).get(finding) or {}
    if entry.get("state") != settle.YOUR_CALL:
        return 0, f"{repo_name} #{number}: {said}", False
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [finding],
               YOUR_CALL.format(id=finding, **{key: entry.get(key) for key in ("why", "review", "session")}), now,
               kind=thread.SETTLE)
    needsyou.announce(config, repo_name, number)        # one notification: it waits for your call
    return 0, f"{repo_name} #{number}: {said}: it is the person's call now, answer it no more", True


def main():
    args, snippet = sys.argv[1:], ""
    if len(args) >= 2 and args[-2] == "--fix":
        args, snippet = args[:-2], args[-1]
    if len(args) < 5 or not args[1].isdigit() or args[3] not in settle.VERDICTS:
        sys.exit(__doc__)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    code, said, tell = record_verdict(config, repo["name"], int(args[1]), args[2], args[3], args[4:], snippet)
    print(said)
    if tell and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
