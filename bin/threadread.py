#!/usr/bin/python3
"""A push the review answering your session reads counts as that head's review. The review that answers your session
(bin/threadreview.py) reads a push your session announces and records that reading as the private review of the head,
as a pass's end does (bin/selfreview.py: fixed, new and still open findings, by id; with the PR's Auto-fix on the
result goes to your session), in files of its own (readsnow.THREAD: <pr>.talk.start.json and <pr>.talk.new.json), so a
private review of the PR never deletes its draft, nor it theirs. While it reads, no private review of the PR starts
and the one queued for that head is not shown (bin/readsnow.py); once it records, the queued pass for that head leaves
the queue ("already read by the review answering your session"); ended with --none, nothing is recorded and that pass
runs as before.

    threadread.py start <repo> <pr>         the PR's head, the earlier findings, what to read and the file to write;
                                            exit 3 when it is not run in a review's window, a private review of the
                                            PR runs, its head is reviewed already, or the hook would refuse that file
                                            (bin/newerreview.py: a reopened window with a newer review running or
                                            run since)
    threadread.py end <repo> <pr> [--none]  that file read into the record (exit 1 and why when it does not read: fix
                                            it and run it again; 3 when the review moved meanwhile); --none: nothing
                                            recorded
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402
import newerreview  # noqa: E402
import prwatch  # noqa: E402
import readsnow  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import selfstart  # noqa: E402
import shortpass  # noqa: E402
from core.files import locked  # noqa: E402

READ = ("read: what the push changed since {over}, the head reviewed: git fetch origin, then git diff {over}..{head} "
        "(git range-diff after a rebase), and gh pr diff {pr} for the whole PR. Each earlier finding still there is the "
        "\"earlier\" of its finding, each one the push fixed goes in \"fixed\"; a new finding only on what the push "
        "changed")
TEXT = ("read: the title and description (gh pr view {pr}): they changed since the review of {head}, the code did not. "
        "Each earlier finding still there is the \"earlier\" of its finding (each one about the code is)")
READ_IN = "review answering your session"           # the record's readIn: who read the head
WHOLE = "read: the whole PR (gh pr diff {pr}): no review of it is recorded yet"
RUNS = "a private review of {name} runs now: it reads the push"


def start(config, repo, number):
    """`threadread.py start`: the reading of the PR's head begins, printed for the session; its exit code."""
    name, started = f"{repo['name']} PR {number}", selfreview.start_path(config, repo["name"], number, readsnow.THREAD)
    tmux = os.environ.get("PR_WATCH_BACKGROUND") or ""
    session = reviews.session_at(config, tmux) if tmux else None
    if not session:
        print(f"refused: {name}: a push is read here only by the review answering your session, in its window")
        return 3
    if runs(config, repo, number):
        print("refused: " + RUNS.format(name=name))
        return 3
    mine = newerreview.reopened_of(config, session, tmux)
    if mine and newerreview.replaced(config, mine):         # before any gh call: no wait to be told
        print("refused: " + newerreview.refusal(config, session, tmux))
        return 3
    code = selfstart.start_info(config, repo, number, who=readsnow.THREAD, more={
        "tmux": tmux, "session": session, "at": background.stamp(prwatch.clock())})
    draft = selfreview.draft_path(config, repo["name"], number, readsnow.THREAD)
    refused = code == 0 and (RUNS.format(name=name) if runs(config, repo, number)   # one started while gh answered
                             else newerreview.refusal(config, session, tmux, draft))  # the hook would refuse its file
    if refused:
        selfreview.drop(started, draft)
        print("refused: " + refused)
        return 3
    if code == 0:
        begun = readsnow.load(started, {})
        over, head = str(begun.get("over") or ""), str(begun.get("head"))
        print((TEXT if over and head.startswith(over) else READ if over else WHOLE).format(
            over=over[:7], head=head[:7], pr=int(number)))
        print(f"the findings file: {selfreview.FINDINGS_FILE}")
        command = " ".join(background.spelled(os.path.abspath(__file__))[:1])
        print(f"end: {command} end {repo['name']} {int(number)} records it as the review of that head (the private "
              f"review queued for it leaves the queue); stopped before: {command} end {repo['name']} {int(number)} "
              "--none")
    return code


def end(config, repo, number, none=False):
    """`threadread.py end`: the reading recorded as the review of its head (not with none), and the private review
    queued for that head off the queue. Returns (exit code, message)."""
    if not none and runs(config, repo, number):          # that pass records its own: never two records
        selfreview.end(config, repo, number, True, readsnow.THREAD)
        return 3, "nothing recorded: " + RUNS.format(name=f"{repo['name']} PR {number}")
    code, said = selfreview.end(config, repo, number, none, readsnow.THREAD, {"readIn": READ_IN}, READ_IN)
    if code == 0 and not none:
        said += "".join(f"; {line}" for line in drop_queued(config, repo["name"], number))
    return code, said


def runs(config, repo, number):
    """True while a private review of the PR runs (bin/readsnow.py)."""
    return readsnow.private_pass(readsnow.sessions_of(config), repo["name"], number) is not None


def drop_queued(config, repo_name, number):
    """The private reviews queued for the head (and title and description) the review answering your session recorded
    leave the queue, with one actions.log line. Returns that line, or nothing."""
    record, path = selfreview.read(config, repo_name, number) or {}, background.home(config, "queue.json")
    if not record.get("head") or not os.path.exists(path):
        return []
    read = record["head"], record.get("text")
    with locked(path):
        entries = background.load(path, [])
        kept = [entry for entry in entries if not (
            isinstance(entry, dict) and entry.get("private") and not shortpass.kind(entry)
            and (entry.get("repo"), str(entry.get("pr"))) == (repo_name, str(number))
            and readsnow.already_read(read, *readsnow.entry_reads(config, entry)))]
        if len(kept) == len(entries):
            return []
        prwatch.write_json(path, kept)
    line = f"{repo_name} PR {number}: private review not started: already read by the {READ_IN} at {read[0][:7]}"
    prwatch.log_action(config["state_dir"], line)
    return [line]


def main():
    args = sys.argv[1:]
    if not (len(args) in (3, 4) and args[0] in ("start", "end") and args[2].isdigit()
            and args[3:] in ([], ["--none"]) and not (args[0] == "start" and args[3:])):
        sys.exit(__doc__)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[1])
    if args[0] == "start":
        sys.exit(start(config, repo, int(args[2])))
    code, said = end(config, repo, int(args[2]), none=len(args) == 4)
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
