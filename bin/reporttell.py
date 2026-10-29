#!/usr/bin/python3
"""A report a private review files (`pr-watch-ctl.sh report`, bin/errors/ctl.py) reaches the PR's story's session
only (ticketsession.above()), in one line from a fixed template (devtell.reported()): "<KEY> review of #<n> reported:
<its text> (record <id>)". Nothing further up gets it: the story's session passes on what is PR Watch's. It is sent
through the one door (bin/reviews/tell.py), the record its mark, in a process of its own (`reporttell.py run …`), so
the review's command does not wait for it. A report from any other session (a public review, a session of yours, a
terminal), or from a review of a PR whose story has no session, stays a record only. The send is said in actions.log;
a held or failed one in Errors (devtell.report_told()).

Why: the maintainer, 2026-10-16: "issues can arise in review, so if implementation is leader, review sessions should
communicate it the issues", "and it in return communicates issues to you", "what can be automated should be
automated". A private review's report about refused commands went nowhere a session reads, and the ticket's session
relayed it by hand. Then, 2026-10-19: "it's a hierarchy", "you know only down to who you can reach ... review is out
of your reach on hierarchy": the report stops at the story's session.
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
from devsession.api import devsession  # noqa: E402
import devtell  # noqa: E402
from health import api as health  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402

POINT = "report.filed"                                 # the host's point (bin/errors/ctl.py fires it)
KEPT = (reviews.SESSIONS, "reopened.json")              # where a review window's record is (bin/reviews/records.py)
WHAT = "the review's report"                           # what it was told, in actions.log
FAILED = "The report stays in Errors; Copy it to the session by hand."


def review_of(config, background):
    """(repo name, PR number) of the private review running in tmux window `background`, or None: no window, or one
    of a public review (another's PR) or of something else."""
    for kept in KEPT if background else ():
        record = reviews.load(reviews.home(config, kept), {}).get(background)
        if isinstance(record, dict) and record.get("private") and record.get("repo") and record.get("pr"):
            return record["repo"], int(record["pr"])
    return None


def targets(config, repo_name, number, found):
    """[target {name, session, cwd}] of a report on the PR: its story's session (ticketsession.above()), cwd from the
    sessions that run; [] when the story has no session. found: health.sessions()."""
    own = ticketsession.above(config, repo_name, number)
    if not own:
        return []
    running = devsession.by_id(found).get(own["session"]) or {}
    return [dict(running, **own, cwd=running.get("cwd") or "")]


def tell(config, background, record_id, text, send=None, found=None):
    """The report's line to the story's session (targets()), when `background` is a private review's window.
    send(config, target, text) -> (status, notice): the one door's messenger when not given; found: health.sessions()
    when not given. Returns the names told."""
    review = review_of(config, background)
    if not review:
        return []
    repo_name, number = review
    found = health.sessions() if found is None else found
    hands = reviews.TellHands(send, found)
    ticket = ticketsession.of_pr(config, repo_name, number, selfreview.read(config, repo_name, number))["ticket"]
    told = []
    for target in targets(config, repo_name, number, found or []):
        record = {"name": target.get("name"), "session": target.get("session"), "where": target.get("cwd"),
                  "tmux": target.get("tmux"), "key": f"{repo_name} #{number}", "what": WHAT}
        status, notice = reviews.tell(config, record, devtell.reported(ticket or repo_name, number, text, record_id),
                                      f"(record {record_id})", hands)
        devtell.report_told(config, repo_name, number, target.get("name"), WHAT, status, notice, failed=FAILED,
                            group="report", logged=False)
        told.append(target.get("name"))
    return told


def filed(config, record, text, background):
    """The hook: a private review's report is told in a process of its own; any other stays a record only. Never
    raises: the record is written already."""
    try:
        if review_of(config, background):
            devhands.spawn(os.path.abspath(__file__), config["state_dir"], background, record["id"], text)
    except Exception as failure:
        prwatch.report(devtell.SOURCE, "warning", f"a review's report (record {record.get('id')}) was not told to the "
                       f"ticket's session: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])


def register(host):
    """Hooks filed() to the host's report.filed point (pr-watch-ctl.sh report: bin/errorsctl.py)."""
    host.on(POINT, filed)


def main():
    """`reporttell.py run <window> <record id> <text> <state_dir>`: tell() for a config that keeps that state folder."""
    args = sys.argv[1:]
    if len(args) != 5 or args[0] != "run":
        sys.exit(__doc__)
    config = prwatch.load()
    if devhands.same_state(config, args[4]):
        tell(config, args[1], args[2], args[3])


if __name__ == "__main__":
    main()
