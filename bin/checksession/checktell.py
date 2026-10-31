"""A failing check of your PR: its Actions run, PR Watch's one rerun of it (due.py's turn, or your press on the card:
dashboard/checkrerun.py), and the message a press of yours sends to a session (resend()). Nothing else tells a check to
a session: a required check still red after the rerun gets its own check session (bin/checksession/).

Kept in the PR's failing-checks record (bin/failingchecks/): "reruns": {check name: {head, at, run, ok, why, by}}.

Why: the maintainer (2026-10-08), on #89 whose failing check was judged flaky and nobody re-ran it: "I see yellow
and red, and I don't see anybody fixing it"; (2026-10-27) "Yes to both": a check goes to its own session, not into a
running one.
"""
import os
import re
import shlex
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))   # bin/
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.clock import clock  # noqa: E402
from core.github import gh_text  # noqa: E402
from core.log import one_line  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from reviews import api as reviews  # noqa: E402
from thread import api as thread  # noqa: E402

RUN = re.compile(r"/actions/runs/(\d+)")               # a check's Details link of a GitHub Actions run
TELL = ("{name} failed{required} at {head}.{read}\n\n{whose} Say first whether you take it, one command: {ack} {item}, "
        "or {not_mine} \"<why>\" {item}.")
READ = " The failing-check pass read it: {verdict}\n\n{details}"   # none for a check no pass read (one not required)
WHOSE = {   # by whether GitHub requires the check; required: the ticket-workflow skill's rule (2026-10-08)
    True: "A red required check is yours to fix, whoever broke it: in this checkout (run the repo's tests and stage "
          "it, git add), or in its own small PR to rebase this one on. Never only re-run and wait.",
    False: "Not required: it does not block the merge, and the PR is never split over it. If the PR's code broke it, "
           "fix it in this checkout, run the repo's tests and stage it (git add).",
}


def failing_names(config, repo_name, number):
    """The names of the PR's checks failing now, as the last check read them."""
    kept = failingchecks.of(config["state_dir"], repo_name, number)
    return [check["name"] for check in kept.get("failing") or [] if check.get("name")]


def run_of(url):
    """The Actions run id in a check's Details link, or None (another CI's check)."""
    found = RUN.search(str(url or ""))
    return found.group(1) if found else None


def rerun(repo, run):
    """(True, "") when GitHub took the re-run of the run's failed jobs, else (False, why)."""
    try:
        gh_text(repo["host"], "run", "rerun", str(run), "--failed", "-R", repo["repo"], timeout=60)
        return True, ""
    except RuntimeError as failure:
        return False, one_line(failure, 160)


def ctl(word, repo_name, number):
    """A pr-watch-ctl.sh command about one PR as a session runs it: `<pr-watch-ctl.sh> <word> <repo> <pr>` (the one
    place that spells it: bin/devtell.py's ctl is this)."""
    return f"{shlex.quote(reviews.ctl_script(HERE))} {word} {repo_name} {int(number)}"


def message(repo_name, number, name, check, one, head):
    read = READ.format(verdict=one["verdict"], details=one.get("details") or "") if one.get("verdict") else ""
    return TELL.format(name=name, required=" (required)" if check.get("required") else "", head=head,
                       whose=WHOSE[bool(check.get("required"))], read=read,
                       ack=ctl("ack", repo_name, number), not_mine=ctl("not-mine", repo_name, number),
                       item=thread.check_id(name))


def tell(config, repo_name, number, name, check, one, head, now, fresh=True):
    """The check goes to the PR's session as a message of its threads. fresh: a new failure, so your session's word on
    an earlier one no longer shows under it (thread.anew()); False: the same failure moved to another session."""
    if fresh:
        thread.anew(config["state_dir"], repo_name, number, [thread.check_id(name)], now)
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [thread.check_id(name)],
               message(repo_name, number, name, check, one, head), now, kind=thread.CHECK, who="PR Watch")


def resend(config, repo_name, number, ids, now=None):
    """Checks you moved to another session on the card ("check:<name>" ids) go to it, with the pass's reading."""
    kept = failingchecks.of(config["state_dir"], repo_name, number)
    failing, found = {check.get("name"): check for check in kept.get("failing") or []}, kept.get("found") or {}
    for name in (one[len(thread.check_id("")):] for one in ids if thread.is_check(one)):
        if name in failing:
            tell(config, repo_name, number, name, failing[name], found.get(name) or {}, kept.get("head") or "",
                 now or clock(), fresh=False)


def rerun_of(kept, name, head):
    """The re-run PR Watch made of the check at this head, or None: {head, at, run, ok, why}."""
    one = (kept.get("reruns") or {}).get(name) or {}
    return one if one.get("head") == head else None


def reran_since(reruns, check, head):
    """True when a re-run of the check at this head went to GitHub and the check has not failed since (reruns: the
    record's "reruns"): it waits for the re-run."""
    rerun = rerun_of({"reruns": reruns}, check["name"], head)
    return bool(rerun and rerun.get("ok") and str(check.get("at") or "") <= rerun["at"])
