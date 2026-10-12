#!/usr/bin/python3
"""The one command both sides of a finding's thread answer with (bin/thread/): the Claude session on your PR's branch,
and the session of its private review.

    threadreply.py <repo> <pr> <id>[,<id>…]|all "<text>" [--diff <file> | --folder <path>]
    pr-watch-ctl.sh reply …                       the same, as the messages pr-watch sends to your session say it

A diff goes as a file (--diff -: from stdin, as in `git diff --staged | … --diff -`), never in the text: it is kept
beside the text, given to the other side with it, and its card shows it as one line, "staged diff · 2 files, +6 −0",
that opens to it. Your side's reply about findings names where its fix is (bin/fixplace.py): the diff, or the folder
--folder names, or for a reply that says fixed with neither, the folder the command runs in. That folder is checked
now, and kept with the reply: the review reads only that (bin/localreview.py). A folder that cannot hold the fix is
refused: "Say where the fix is: --folder <your worktree> or --diff <file>".

Run in a window pr-watch started (PR_WATCH_BACKGROUND: its review sessions), it is the review's answer and goes to
your session; anywhere else it is your session's and goes to the review, named on the card by the session that ran
it (bin/caller.py), never by the one PR Watch told, and the review's answer goes back to that session
(bin/threadsender.py). Either way it is kept under each id it names, shown under each finding on the PR's My PRs card,
and given at once (bin/threadcarry.py, in a process of its own), not at the timer's next turn. Its ids: findings of the
PR's private review, also one a pass has since recorded fixed (its answer about it still goes); "all": every open one.
Your side may also name a check of the PR failing now (check:<name>, as PR Watch's message about it says): its word,
"noted, no change: not this PR", is kept under the check and shown under it on the card, and goes to no review (none
answers a check); its ack and its owner stay as they are. The review may also name a teammate's comment pr-watch asked
it to read (c<id>, fixed locally by your session: bin/teamcarry.py), its answer carried and not drawn on the card; your
session's word on a comment goes with the comment command (bin/commentreport.py). Exit 1 and why when the PR or an id is
not known, the diff does not read or is empty, or the folder cannot hold the fix, for your side's session while a
session Auto-fix started has the PR (bin/takeover.py: it is taken), and for a PR merged or closed (bin/closedpr.py:
your side's session is told where the ticket's open items are).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import caller  # noqa: E402
import closedpr  # noqa: E402
import devtell  # noqa: E402
import findingwords  # noqa: E402
import fixplace  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import checktell  # noqa: E402
import takeover  # noqa: E402
import threadcarry  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

GOES = {thread.REVIEW: "sent to {other}: pr-watch brings it to the Claude session on the PR's branch",
        thread.YOU: "sent to the review: pr-watch types it into its window, and brings its answer here"}
KEPT = "kept under {checks} on the PR's My PRs card; no review answers a check, so it goes nowhere else"


def ids_in(review, part):
    """The ids of a private review's "findings" or of its "fixed" (the earlier ones a pass recorded fixed)."""
    return [str(item.get("id")) for item in (review or {}).get(part) or [] if isinstance(item, dict)]


def split_ids(said, failing=()):
    """The ids of "f1, f3" as said; a failing check's id said whole stays one, commas and all (failing: those ids;
    a matrix job's "check:test (ubuntu-latest, 3.12)")."""
    if said in failing:
        return [said]
    return [one for one in (part.strip() for part in said.split(",")) if one]


def kept_as(review, one, record, failing=()):
    """The id `one` is kept under: a finding's own (a fixed one too: a pass may record it fixed before the review
    answers your session's message about it), a check failing now (failing: their ids, check:<name>), or the label of
    the teammate's comment thread it names ("c" and the id of any comment in it; record: the PR's comments as read,
    teamcomments.found(), None: none taken); None when not known."""
    if one in ids_in(review, "findings") + ids_in(review, "fixed") + list(failing):
        return one
    found = teamcomments.named(record, one) if one.startswith("c") else None
    return teamcomments.label(found) if found else None


def ids_of(review, said, record, failing=()):
    """The ids `said` names ("f1,f3", "c14628", "check:test", or "all": the open findings), each as kept_as() keeps it,
    or None with an unknown one."""
    if said == "all":
        return [str(item.get("id")) for item in findingwords.open_findings(review)] or None
    named = [kept_as(review, one, record, failing) for one in split_ids(said, failing)]
    return list(dict.fromkeys(named)) if named and all(named) else None


def nameable(record, sender):
    """The PR's comments as read (record) that the sender may name: the review's, about a comment pr-watch asked it to
    read; None from your side, whose word on a comment goes with the comment command."""
    return record if sender == thread.REVIEW else None


def checks_named(config, repo_name, number, sender):
    """The checks of the PR failing now that the sender may name (check:<name>): your side's; none from the review,
    which never answers a check."""
    if sender != thread.YOU:
        return []
    return [thread.check_id(name) for name in checktell.failing_names(config, repo_name, number)]


def refusal(repo_name, number, review, said, record, sender, failing=()):
    """Why `said` is refused: the ids not known, then the known ones; a teammate's comment named from your side points
    to the comment command instead. record: the PR's comments as read; failing: the checks your side may name."""
    taken = nameable(record, sender)
    unknown = [one for one in split_ids(said, failing) if not kept_as(review, one, taken, failing)] or [said]
    comments = [one for one in unknown if sender == thread.YOU and kept_as({}, one, record)]
    if comments:
        return (f"{repo_name} #{number}: nothing sent: {', '.join(comments)} names a teammate's comment; say your "
                f"word on it with {devtell.comment_command(repo_name, number)} <c-id> fixed|\"your call\"|"
                f"\"not changed\" \"<why>\"")
    known, fixed = ", ".join(ids_in(review, "findings")), ", ".join(ids_in(review, "fixed"))
    labels = teamcomments.labels(taken)
    checks = sender == thread.YOU and (failing or any(thread.is_check(one) for one in unknown))
    what = "finding" + (" or comment" if labels else "") + (" or failing check" if checks else "")
    return (f"{repo_name} #{number}: no {what} {', '.join(unknown)}; its findings: {known or 'none'}"
            + (f"; fixed: {fixed}" if fixed else "") + (f"; teammates' comments: {labels}" if labels else "")
            + (f"; failing checks: {', '.join(failing) or 'none'}" if checks else ""))


def split_option(args, name):
    """(the arguments without "<name> <value>", that value: None without one, "" when it is not given)."""
    if name not in args:
        return args, None
    at = args.index(name)
    return args[:at] + args[at + 2:], (args[at + 1:at + 2] or [""])[0]


def read_diff(path):
    """The diff in `path` ("-": stdin), or None when it does not read."""
    try:
        if path == "-":                                  # bytes: a diff of a file in another encoding still reads
            return sys.stdin.buffer.read().decode("utf-8", "replace")
        with open(path, encoding="utf-8", errors="replace") as source:
            return source.read()
    except OSError:
        return None


def checks_only(said, failing=()):
    """True when `said` names only checks: it needs no private review, and nothing goes to the review, so no run is
    started for it."""
    named = split_ids(said, failing)
    return said != "all" and bool(named) and all(thread.is_check(one) for one in named)


def named(config, repo_name, number, session):
    """Your side's name under its reply: the session it came from, else the one pr-watch tells about the PR."""
    if session:
        return session.get("name") or devtell.UNNAMED
    return devtell.who(config, repo_name, number)


def reply(config, repo_name, number, said, text, sender, now=None, diff=None, session=None, folder=None, here=None):
    """Keeps the message, with its diff (None: none came) or the folder of its fix (fixplace.place(): folder, its
    --folder, None: none; here: the folder the command runs in, None: run from code), and starts its run: (exit code,
    what to print). session: the Claude session that ran the command ({"session", "name", …}: caller.who()), None from
    a terminal: the session pr-watch tells about the PR is named for it. The review's answer keeps the session of the
    reply it answers (thread.asker()): it goes back there."""
    review = selfreview.read(config, repo_name, number)
    record = teamcomments.found(config["state_dir"]).get(thread.key_of(repo_name, number))
    failing = checks_named(config, repo_name, number, sender)
    ids = ids_of(review, said, nameable(record, sender), failing)
    if not review and not checks_only(said, failing):   # a check's word needs no review
        return 1, f"{repo_name} #{number}: no private review of it is recorded"
    taken = sender == thread.YOU and session and takeover.refusal(config, repo_name, number, session.get("session"))
    if taken:
        return 1, taken
    if ids is None:
        return 1, refusal(repo_name, number, review, said, record, sender, failing)
    if not text.strip():
        return 1, "say something: the text is empty"
    if diff is not None and not diff.strip():
        return 1, "the diff is empty: stage the change first, or leave --diff out"
    to = thread.YOU if sender == thread.REVIEW else thread.REVIEW
    asker = thread.asker(thread.of(config["state_dir"], repo_name, number), ids) if sender == thread.REVIEW else None
    who = "review" if sender == thread.REVIEW else named(config, repo_name, number, session)
    checks, findings = [one for one in ids if thread.is_check(one)], [one for one in ids if not thread.is_check(one)]
    kept, why = fixplace.place(config, repo_name, review, text, diff, folder, here) \
        if findings and sender == thread.YOU else ("", "")
    if why:
        return 1, f"{repo_name} #{number}: nothing sent: {why}"
    for about, side, where in ((findings, to, kept), (checks, thread.PR_WATCH, "")):   # a check's word: the card's
        if about:
            thread.say(config["state_dir"], repo_name, number, sender, side, about, text, now or prwatch.clock(),
                       who=who, diff=diff or "", session=(session or {}).get("session") or "", goes_to=asker or "",
                       folder=where)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: {who} on {', '.join(ids)}: "
                                            f"{prwatch.one_line(text, 160)}")
    other = health.named(asker) if asker else ""        # the session the answer goes back to, by its name now
    printed = ([GOES[sender].format(other=other or devtell.who(config, repo_name, number))] if findings else []) \
        + ([KEPT.format(checks=", ".join(checks))] if checks else [])
    return 0, "; ".join(printed)


def main():
    args, diff_file = split_option(sys.argv[1:], "--diff")
    args, folder = split_option(args, "--folder")
    if len(args) != 4 or not args[1].isdigit() or "" in (diff_file, folder) or None not in (diff_file, folder):
        sys.exit(__doc__)                                 # one place for the fix: a diff or a folder
    diff = None if diff_file is None else read_diff(diff_file)
    if diff_file is not None and diff is None:
        print(f"the diff does not read: {diff_file}")
        sys.exit(1)
    config = prwatch.load()
    repo = prwatch.find_repo(config, args[0])
    sender = thread.REVIEW if os.environ.get("PR_WATCH_BACKGROUND") else thread.YOU
    closedpr.refuse(config, repo, int(args[1]), others=sender == thread.YOU)
    session = caller.who() if sender == thread.YOU else None
    code, said = reply(config, repo["name"], int(args[1]), args[2], args[3], sender, diff=diff, session=session,
                       folder=folder, here=os.getcwd())
    print(said)
    if code == 0 and not checks_only(args[2], checks_named(config, repo["name"], int(args[1]), sender)) \
            and thread.claim(config["state_dir"], repo["name"], int(args[1]), prwatch.clock()):
        threadcarry.spawn(repo["name"], int(args[1]))     # given now; one run already on it: the next turn gives it
    sys.exit(code)


if __name__ == "__main__":
    main()
