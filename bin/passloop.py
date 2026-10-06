"""A review pass's status file and the loop that keeps its lock and its card current (review-status.py): begun with the
pass (start-pass; self-start for a private review, with no lock), its finished steps saved at its end (--final),
stopped with it. What the status file and its sidecars say: bin/reviewsteps.py; what the card shows of them:
bin/passcard.py."""
import glob
import json
import os
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import reviewsteps  # noqa: E402

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "review-status.py")
SIDECARS = (".pass.json", ".steps.json", reviewsteps.SKIPPED, ".workflows", ".agents.json", ".interval", ".log")
NO_LOCK = "-"                                          # no lock on the PR: the loop keeps the card's counts only


def status_path(config, repo_name, number):
    """A pass's status file: the one a background session's prompt names, also for a pass a person runs."""
    import background                                     # here, not at the top: background imports this module
    return background.home(config, background.session_name(repo_name, number), "status")


def status_line(status):
    """What start-pass and self-start print of it, for the session."""
    return f"status file: {status} (line 1 \"<step> <what is happening>\", rewritten at every change)"


def session_folder(session):
    """~/.claude/projects/<project>/<session>: its .jsonl log gives the lock its action counts. None when not found."""
    found = sorted(glob.glob(os.path.join(os.path.expanduser("~"), ".claude", "projects", "*", f"{session}.jsonl")))
    return found[-1][:-len(".jsonl")] if found else None


def status_args(repo, number, marker, status, folder):
    return [f"{repo['host']}/{repo['repo']}", str(number), str(marker), status] + ([folder] if folder else [])


def remove(*paths):
    for path in paths:
        try:
            os.remove(path)
        except OSError:
            pass


def pass_record(status):
    """What the pass's start kept of it ({session, repo, pr, marker, ...}: begin()), or {} (a loop a session
    started)."""
    try:
        with open(status + ".pass.json") as source:
            record = json.load(source)
        return record if isinstance(record, dict) else {}
    except (OSError, ValueError):
        return {}


def begin(config, repo, number, session, marker, skips, record):
    """A pass's first status and its loop, an older pass's on the PR gone first (its loop, status and sidecars): the
    first step it does not skip (`skips`: {step name: {"short", "why"}}), the loop detached, and <status>.pass.json
    (`record` with the marker, the loop's pid and the session's folder). Returns (status file, the loop's line)."""
    status = status_path(config, repo["name"], number)
    prwatch.stop_status_loops(status)                    # an older pass's loop on this file, if one was left
    remove(status, *(status + suffix for suffix in SIDECARS))
    reviewsteps.begin(status, skips)
    folder = session_folder(session)
    try:
        with open(status + ".log", "a") as log:
            loop = subprocess.Popen([sys.executable, SCRIPT] + status_args(repo, number, marker, status, folder),
                                    stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                    start_new_session=True)
        running, pid = f"running (pid {loop.pid})" + ("" if folder else ", without action counts: no log of this "
                                                                       "session in ~/.claude/projects"), loop.pid
    except OSError as failure:
        running, pid = f"not started: {prwatch.one_line(failure)}", None
    prwatch.write_json(status + ".pass.json", dict(record, marker=marker, pid=pid, sessionDir=folder))
    return status, running


def finish(repo, number, marker, status, folder):
    """review-status.py --final: the finished lock pushed and the card's finished steps saved (with NO_LOCK, the steps
    only). Returns its last line; raises RuntimeError with what failed."""
    final = subprocess.run([sys.executable, SCRIPT, "--final"] + status_args(repo, number, marker, status, folder),
                           capture_output=True, text=True, timeout=180)
    said = (final.stdout.strip() or final.stderr.strip()).splitlines()
    if final.returncode or not said:
        raise RuntimeError(said[-1] if said else "the PR is not open")
    return said[-1]


def keep_steps(repo, number, status, folder):
    """--final with no lock: the card's finished steps saved. Returns what it said, or why not (never raises: nothing
    on GitHub waits for it)."""
    try:
        return finish(repo, number, NO_LOCK, status, folder)
    except Exception as failure:
        return f"steps not kept: {prwatch.one_line(failure)}"


def end_private(config, repo, number):
    """A private review's end (self-end): its loop stopped, its finished steps saved for the card, its status file
    gone. Returns what --final said, or why it did not (never raises: the findings are what matters)."""
    status = status_path(config, repo["name"], number)
    if not os.path.exists(status):
        return "no status file: no steps to keep"
    prwatch.stop_status_loops(status)
    said = keep_steps(repo, number, status, pass_record(status).get("sessionDir"))
    remove(status, status + reviewsteps.SKIPPED)
    return said


def stop(status):
    """A pass stopped before its end (Stop, its time limit, its session gone): its loop stopped and its status file
    gone, so its card shows no step."""
    prwatch.stop_status_loops(status)
    remove(status)
