"""Re-run on a failing check's row of a My PRs card, on the server (action()): `gh run rerun <run> --failed` for the
check's GitHub Actions run (bin/checktell.py's rerun()), on the PR's head as the last check read it, kept in the PR's
failing-checks record as a re-run "by": "you" ("reruns", bin/failingchecks/), which the card reads (bin/checkpass.py
card(): "re-running · started 01:20" until the check reports). A second press while it runs does nothing; a check that
is no Actions run has no Re-run. From the phone too: it tells no session.
The maintainer, 2026-10-13: "I think your picks are reasonable" (queue Re-run, from the accepted card picture)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import checktell  # noqa: E402
import minethread  # noqa: E402
import prwatch  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402

ACTIONS = ("check-rerun",)


def action(config, repos, request, remote, now=None):
    """Re-run of request's "check" on a PR of yours of the last read (repos): (HTTP code, its answer)."""
    try:
        repo, number, pr = minethread.yours(config, repos, request)
    except minethread.Refused as refused:
        return 400, {"ok": False, "message": str(refused)}
    name, now = str(request.get("check") or ""), now or prwatch.clock()
    where = f"{repo['name']} #{number}"
    check = next((one for one in (pr.get("ci") or {}).get("failing") or [] if one.get("name") == name), None)
    if check is None:
        return 400, {"ok": False, "message": f"{where}: {name or 'which check?'} does not fail now"}
    run = checktell.run_of(check.get("url"))
    if not run:
        return 400, {"ok": False, "message": f"{where}: {name} is not a GitHub Actions run: re-run it where it runs"}
    head, state_dir = str(pr.get("head") or "")[:7], config["state_dir"]
    kept = failingchecks.of(state_dir, repo["name"], number)
    before = checktell.rerun_of(kept, name, head)
    if before and before.get("ok") and str(check.get("at") or "") <= before["at"]:
        return 200, {"ok": True, "message": f"{where}: {name} re-runs already"}   # it has not reported since
    ok, why = checktell.rerun(repo, run)
    reruns = dict(kept.get("reruns") or {}, **{name: {"head": head, "at": now.strftime(prwatch.STAMP), "run": run,
                                                      "ok": ok, "why": why, "by": "you"}})
    failingchecks.change(state_dir, repo["name"], number, {"reruns": reruns})
    return (200, {"ok": True, "message": f"{where}: {name}'s failed jobs run again"}) if ok \
        else (400, {"ok": False, "message": f"{where}: {name} not re-run: {why}"})
