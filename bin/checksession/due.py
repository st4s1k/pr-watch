"""The threads' turn for your PRs' red required checks (bin/threadcarry.py's due()). For each check of a PR of yours
with Check pass on (investigate_checks):

  1. not re-run at this head yet (by PR Watch or by your press): PR Watch runs its failed jobs once (`gh run rerun`);
     a check with no GitHub Actions run, or a rerun GitHub refused, goes on to 3;
  2. re-run and not failed since: it waits for the rerun (green: it left "failing", nothing is left to do);
  3. still red after the rerun: its check session starts (start.claim): one per PR, once per head and check (its rerun
     entry keeps "session"), never while another job holds the PR's branch.
Nothing goes to a session that is already working: a check session is a session of its own."""
import functools
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from branchhold import api as branchhold  # noqa: E402
from checksession import checktell, record, start  # noqa: E402
from core.clock import STAMP  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from settings import api as settings  # noqa: E402

SETTING = "investigate_checks"                         # Check pass: its switch


def rerun_once(repo, kept, check, head, now, rerun_it):
    """The check's one rerun at this head, as the record keeps it: {head, at, run, ok, why}. None when it had one."""
    if checktell.rerun_of(kept, check["name"], head):
        return None
    run = checktell.run_of(check.get("url"))
    ok, why = (rerun_it or checktell.rerun)(repo, run) if run else (False, "not a GitHub Actions run")
    return {"head": head, "at": now.strftime(STAMP), "run": run, "ok": ok, "why": why}


def blocked(config, repo_name, number, name, head, reruns, now):
    """True when no check session may start for this check now: it had its session at this head (its rerun entry says
    so; one that waited for the branch tries again), one is on the PR, or another job holds the branch."""
    kept = record.of(config["state_dir"], repo_name, number)
    waits = kept.get("key") == f"{head}@{name}" and kept.get("state") == "waits"
    if (reruns.get(name) or {}).get("session") and not waits:
        return True
    return bool(record.on_it(config["state_dir"], repo_name, number, now)) \
        or branchhold.holder(config["state_dir"], repo_name, number, now) not in ("", start.JOB)


def due(top, config, now, rerun_it=None, claim=None):
    """The turn: each red required check rerun once, then the first still red given its session (by claim, start.claim
    on `top`). Returns what to log."""
    claim = claim or functools.partial(start.claim, top)
    said = []
    for repo in config.get("repos") or []:
        for key, kept in failingchecks.read(config["state_dir"], repo["name"]).items():
            if key.isdigit() and kept.get("mine") and settings.pr_settings(config, repo, repo["me"])[SETTING]:
                said += turn(config, repo, int(key), kept, now, rerun_it, claim)
    return said


def turn(config, repo, number, kept, now, rerun_it, claim):
    """One PR's required checks: all rerun once, then the first one still red after its rerun starts a session (one
    per PR). Returns what to log."""
    said, head, reruns = [], str(kept.get("head") or ""), dict(kept.get("reruns") or {})
    checks = [check for check in failingchecks.required(kept.get("failing")) if check.get("name")]
    for check in checks:
        made = rerun_once(repo, kept, check, head, now, rerun_it)
        if made:
            reruns[check["name"]] = made
            said.append(f"{repo['name']} PR {number}: {check['name']} " + (
                "is run again" if made["ok"] else f"not run again: {made['why']}"))
    if reruns != (kept.get("reruns") or {}):
        failingchecks.change(config["state_dir"], repo["name"], number, {"reruns": reruns})
    for check in checks:
        name = check["name"]
        if checktell.reran_since(reruns, check, head) \
                or blocked(config, repo["name"], number, name, head, reruns, now):
            continue
        claim(config, repo["name"], number, f"{head}@{name}", name, now)
        reruns[name] = dict(reruns[name], session=True)   # this head's session for this check: never a second
        failingchecks.change(config["state_dir"], repo["name"], number, {"reruns": reruns})
        said.append(f"{repo['name']} PR {number}: {name} is still red after its rerun: it goes to a check session")
        break
    return said
