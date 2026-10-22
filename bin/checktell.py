#!/usr/bin/python3
"""A failing check of your PR has an owner. With the PR's Auto-fix on, when the failing-check pass has read it
(bin/checkpass.py's end):

- judged flaky or infra (its verdict's first part says so, not "not flaky") and a GitHub Actions run: PR Watch
  re-runs its failed jobs, once per head (`gh run rerun <run> --failed`); the card says "Judged flaky · PR Watch ran it again at
  14:50 · running";
- else, or the re-run could not start, or it failed again (again(), at the turn): it goes to the PR's session as a
  message of its threads (thread.CHECK, carried with the PR's Auto-fix on, bin/threadcarry.py), item
  "check:<name>", which the session answers with ack or not-mine (bin/answers.py) and the clock watches
  (bin/answerclock.py); a required one is the session's to fix, whoever broke it (WHOSE). A new failure of your PR
  gets a new pass (bin/checkpass.py); one after PR Watch's re-run goes to the session once, from again() or from
  that pass's end, whichever comes first (told_already()). resend(): a check you move to another session on the
  card goes to it the same way.

Kept in the PR's failing-checks record (bin/failingchecks/): "reruns": {check name: {head, at, run, ok, why, told:
the failure again() told}}.

Why: the maintainer (2026-10-08), on #89 whose failing check was judged flaky and nobody re-ran it: "I see yellow
and red, and I don't see anybody fixing it".
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from myprs import api as myprs  # noqa: E402
import prwatch  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from thread import api as thread  # noqa: E402

FLAKY = re.compile(r"\b(?:flaky|infra)\b", re.I)         # the verdict's words (bin/checkpass.py's prompt asks for them)
NOT = re.compile(r"\b(?:not|never)\b", re.I)           # "not flaky", "never flaky"
FIRST = re.compile(r"[:;,.—–]| - ")                   # the verdict's first part: "flaky: …", "the PR, not flaky: …"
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


def flaky(verdict):
    """True when the verdict's first part says flaky or infra: "Flaky: green and red …", "Infra: the runner died", never "the PR, not flaky: …" or
    "slower since 4055370 (850 → 5090 ms), never flaky: …"."""
    first = FIRST.split(str(verdict or ""), 1)[0]
    return bool(FLAKY.search(first)) and not NOT.search(first)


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
        prwatch.gh_text(repo["host"], "run", "rerun", str(run), "--failed", "-R", repo["repo"], timeout=60)
        return True, ""
    except RuntimeError as failure:
        return False, prwatch.one_line(failure, 160)


def message(repo_name, number, name, check, one, head):
    import devtell                                        # here: devtell reaches the session list, this needs only words
    read = READ.format(verdict=one["verdict"], details=one.get("details") or "") if one.get("verdict") else ""
    return TELL.format(name=name, required=" (required)" if check.get("required") else "", head=head,
                       whose=WHOSE[bool(check.get("required"))], read=read,
                       ack=devtell.ctl("ack", repo_name, number), not_mine=devtell.ctl("not-mine", repo_name, number),
                       item=thread.check_id(name))


def tell(config, repo_name, number, name, check, one, head, now, fresh=True):
    """The check goes to the PR's session as a message of its threads. fresh: a new failure, so your session's word on
    an earlier one no longer shows under it (thread.anew()); False: the same failure moved to another session."""
    if fresh:
        thread.anew(config["state_dir"], repo_name, number, [thread.check_id(name)], now)
    thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, [thread.check_id(name)],
               message(repo_name, number, name, check, one, head), now, kind=thread.CHECK, who="PR Watch")


def found(config, repo, number, head, read, now=None, rerun_it=None):
    """The pass's end for your PR: with its Auto-fix on, each check it read (read: {name: {verdict, details}}) re-run
    once when flaky, else told to your side. Returns (what to log, True when a re-run went to GitHub)."""
    state_dir, now = config["state_dir"], now or prwatch.clock()
    if not myprs.auto_fix_on(config, repo["name"], number):
        return [], False
    kept = failingchecks.of(state_dir, repo["name"], number)
    failing = {check.get("name"): check for check in kept.get("failing") or []}
    reruns, said, reran = dict(kept.get("reruns") or {}), [], False
    for name, one in read.items():
        if told_already(kept, name, head):
            continue
        check = failing.get(name) or {}
        run = run_of(check.get("url"))
        if flaky(one.get("verdict")) and run and (reruns.get(name) or {}).get("head") != head:
            ok, why = (rerun_it or rerun)(repo, run)
            reruns[name] = {"head": head, "at": now.strftime(prwatch.STAMP), "run": run, "ok": ok, "why": why}
            said.append(f"{repo['name']} PR {number}: {name} judged flaky, " + ("re-ran its failed jobs" if ok
                                                                              else f"its re-run failed: {why}"))
            reran = reran or ok
            if ok:
                continue
        tell(config, repo["name"], number, name, check, one, head, now)
        said.append(f"{repo['name']} PR {number}: {name}'s failure goes to its session")
    if reruns != (kept.get("reruns") or {}):
        failingchecks.change(state_dir, repo["name"], number, {"reruns": reruns})
    return said, reran


def again(config, now):
    """The turn: a check PR Watch re-ran that failed again at the same head (it ended after the re-run) goes to the
    PR's session, once. Returns what to log."""
    said = []
    for repo in config.get("repos") or []:
        for key, kept in failingchecks.read(config["state_dir"], repo["name"]).items():
            if not key.isdigit() or not kept.get("mine") or not myprs.auto_fix_on(config, repo["name"], int(key)):
                continue
            failing, found = {check.get("name"): check for check in kept.get("failing") or []}, kept.get("found") or {}
            reruns = dict(kept.get("reruns") or {})
            for name, one in reruns.items():
                check = failing.get(name) or {}
                if one.get("head") != kept.get("head") or not one.get("ok") or one.get("told") \
                        or str(check.get("at") or "") <= one["at"] \
                        or str((found.get(name) or {}).get("failed") or "") >= str(check.get("at")):
                    continue                           # not failed since its re-run, told, or a pass read it (told)
                reading = dict(found.get(name) or {}, verdict="failed again after PR Watch's re-run of the flaky check")
                tell(config, repo["name"], int(key), name, check, reading, kept["head"], now)
                reruns[name] = dict(one, told=check["at"])   # the failure told: its pass's end does not tell it
                said.append(f"{repo['name']} PR {key}: {name} failed again after its re-run: it goes to its session")
            if reruns != (kept.get("reruns") or {}):
                failingchecks.change(config["state_dir"], repo["name"], int(key), {"reruns": reruns})
    return said


def resend(config, repo_name, number, ids, now=None):
    """Checks you moved to another session on the card ("check:<name>" ids) go to it, with the pass's reading."""
    kept = failingchecks.of(config["state_dir"], repo_name, number)
    failing, found = {check.get("name"): check for check in kept.get("failing") or []}, kept.get("found") or {}
    for name in (one[len(thread.check_id("")):] for one in ids if thread.is_check(one)):
        if name in failing:
            tell(config, repo_name, number, name, failing[name], found.get(name) or {}, kept.get("head") or "",
                 now or prwatch.clock(), fresh=False)


def told_already(kept, name, head):
    """True when again() told the session the very failure the pass read (its re-run's "told", the found "failed"):
    a later failure on the same head is told again."""
    told = (rerun_of(kept, name, head) or {}).get("told")
    return bool(told) and told == ((kept.get("found") or {}).get(name) or {}).get("failed")


def rerun_of(kept, name, head):
    """The re-run PR Watch made of the check at this head, or None: {head, at, run, ok, why}."""
    one = (kept.get("reruns") or {}).get(name) or {}
    return one if one.get("head") == head else None
