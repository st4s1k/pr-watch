"""What a failing-check pass reads about each failing check, read in code so the session does not spend its turns on
it (bin/checkpass.py; `watch-prs.py checks-start`, `checks-log`, `checks-artifact`). Per check, from GitHub Actions:
its job's attempts and the workflow's other runs on the same commit (red, then green on the same commit: a flaky
check; another's PR innocent, your PR's still yours to fix: FLAKY), its failed log (its error lines and its end),
main's recent runs of the same workflow, every attempt of each (the same failure there: not the PR's own doing; a run
whose newest attempt is queued may have failed before) and the run's artifacts (a scan's findings may be only in its
report). A check that is not an Actions job (a commit status from another CI) has only its page. On the session's
asking (READS): a workflow's last runs on every branch (`checks-runs`: does it fail on other PRs too, does it ever
pass), a run's summary (`checks-summary`: its jobs, failed steps and annotations), a run's failed log
(`checks-log`: short, or with --whole the whole log in a file of the session's own folder; a run with no failed log,
its whole log: a timing test's number is read on main's green runs too) and an artifact's files (`checks-artifact`:
in the session's own folder, a Trivy report's findings listed).
Nothing is written on GitHub."""
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import github, log  # noqa: E402
from failingchecks import scanreport  # noqa: E402

JOB = re.compile(r"/actions/runs/(\d+)(?:/job/(\d+))?")   # a check run's Details: the run, its job
GREEN = ("success", "neutral", "skipped")
ERRORS = re.compile(r"error|fail|exception|assert|fatal|panic|segfault|timed? ?out|CVE-\d", re.I)
PREFIX = re.compile(r"^[^\t]*\t[^\t]*\t")              # gh run view --log: "<job>\t<step>\t" before each line
STAMPED = re.compile(r"^\d{4}-\d\d-\d\dT[\d:.]+Z ?")
ERROR_LINES, LAST_LINES, LINE_CHARS = 40, 80, 300
MAIN_RUNS, RUNS, ANNOTATIONS = 10, 15, 20
NO_FAILED_LOG = "has no failed log: its whole log"   # what checks-log gives of a green run
FLAKY = {False: "Green as well as red on this same commit: a flaky check, not the PR. Say so; no code change.",
         True: "Green as well as red on this same commit: a flaky test, still yours to fix: name the fix (a wait, a "
               "timeout, the test's own data), in this PR or in its own small PR to rebase this one on."}   # by mine


def ids(url):
    """(run, job) of a check's Details on GitHub Actions; (None, None) for another CI's."""
    found = JOB.search(str(url or ""))
    return (int(found.group(1)), int(found.group(2)) if found.group(2) else None) if found else (None, None)


def api(repo, path):
    return github.gh(repo["host"], "api", f"repos/{repo['repo']}/{path}", timeout=60) or {}


def result(one):
    """A run's, an attempt's, a job's or a step's result: its conclusion, or its status while it has none (queued,
    in_progress)."""
    return str(one.get("conclusion") or one.get("status"))


def attempts(repo, run, name):
    """[(attempt, conclusion)] of the job `name` in each attempt of the run, oldest first."""
    count = int(api(repo, f"actions/runs/{run}").get("run_attempt") or 1)
    found = []
    for attempt in range(1, count + 1):
        jobs = api(repo, f"actions/runs/{run}/attempts/{attempt}/jobs?per_page=100").get("jobs") or []
        found += [(attempt, result(job)) for job in jobs if job.get("name") == name]
    return found


def same_commit(repo, run_info, name):
    """[(run, conclusion)] of the job `name` in the workflow's other runs on the same commit for the same event (a
    push run tests the branch alone, a pull_request run its merge with main: not the same test). A run without that
    job is left out."""
    runs = api(repo, f"actions/runs?head_sha={run_info.get('head_sha')}&per_page=30").get("workflow_runs") or []
    found = []
    for other in runs:
        if (other.get("workflow_id"), other.get("event")) != (run_info.get("workflow_id"), run_info.get("event")) \
                or other.get("id") == run_info.get("id"):
            continue
        jobs = api(repo, f"actions/runs/{other['id']}/jobs?per_page=100").get("jobs") or []
        found += [(other["id"], result(job)) for job in jobs if job.get("name") == name]
    return found


def flaky(tried, others):
    """True when the job went green as well as red on the same commit (its attempts, or another run of the same
    workflow and event): a flaky check."""
    said = [conclusion for _, conclusion in tried + others]
    return any(c in GREEN for c in said) and any(c not in GREEN for c in said)


def trimmed(text):
    """A failed log, short: its error lines (ERROR_LINES at most) and its last LAST_LINES lines, each cut to
    LINE_CHARS, without gh's job and step columns and the time stamps."""
    lines = [STAMPED.sub("", PREFIX.sub("", line))[:LINE_CHARS] for line in str(text or "").splitlines()]
    errors = [line for line in lines if ERRORS.search(line)]
    return (f"--- its error lines ({min(len(errors), ERROR_LINES)} of {len(errors)})\n"
            + "\n".join(errors[:ERROR_LINES])
            + f"\n--- its last {min(len(lines), LAST_LINES)} of {len(lines)} lines\n" + "\n".join(lines[-LAST_LINES:]))


def log_text(repo, run, job=None, which="--log-failed", attempt=None):
    """A run's (or one job's) failed log as gh prints it, its newest attempt's or `attempt`'s; which="--log": its whole
    log."""
    return github.gh_text(repo["host"], "run", "view", str(run), "-R", repo["repo"],
                           *(["--job", str(job)] if job else []), *(["--attempt", str(attempt)] if attempt else []),
                           which, timeout=120)


def run_log(repo, run, attempt=None):
    """(checks-log's log of a run, True when it is the whole log): its failed log; a run that has none (one of main's
    green runs, whose number a timing test's verdict compares: "slower since <commit>"), its whole log."""
    text = log_text(repo, run, attempt=attempt)
    return (text, False) if text.strip() else (log_text(repo, run, which="--log", attempt=attempt), True)


def failed_log(repo, run, job=None):
    return trimmed(log_text(repo, run, job))


def log_name(run, attempt=None):
    return f"run {run}" + (f" attempt {attempt}" if attempt else "")


def whole_log(repo, run, own, attempt=None):
    """checks-log <run> --whole: the run's whole failed log (a green run's whole log), as gh prints it (its job, step
    and time columns too), saved in the session's own folder, where Read and grep work on it (a session that saved it
    with > or asked gh with --repo was refused); says where it is."""
    text, whole = run_log(repo, run, attempt)
    path = os.path.join(own, "logs", f"run-{run}" + (f"-attempt-{attempt}" if attempt else "") + ".log")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as out:
        out.write(text + "\n")
    return (f"{log_name(run, attempt)} {NO_FAILED_LOG}" if whole else f"{log_name(run, attempt)}'s whole failed log") \
        + f" ({len(text.splitlines())} lines) is in {path}: Read and grep it there."


def short_log(repo, run, attempt=None):
    """checks-log <run> without --whole: its log, short (trimmed()); a green run's says so first."""
    text, whole = run_log(repo, run, attempt)
    return (f"--- {log_name(run, attempt)} {NO_FAILED_LOG}, short\n" if whole else "") + trimmed(text)


def log_args(args):
    """checks-log's arguments after <session>, `<run> [--attempt <n>] [--whole]`: (run, attempt or None, whole), or
    None when they do not fit (ARGS: bin/shortpasses/ refuses them). An attempt before a run's newest: a run whose
    newest attempt is still queued has no log of its own yet."""
    given = list(args[:-1] if list(args[-1:]) == ["--whole"] else args)
    attempt = given[2] if len(given) == 3 and given[1] == "--attempt" and given[2].isdigit() else ""
    fits = given[:1] and given[0].isdigit() and (len(given) == 1 or int(attempt or 0) > 0)
    return (int(given[0]), int(attempt) if attempt else None, len(given) < len(args)) if fits else None


def log_read(repo, args, own):
    """checks-log <run> [--attempt <n>]: a run's failed log, short; with --whole after it, the whole log in a file."""
    run, attempt, whole = log_args(args)                 # type: ignore[misc]  (ARGS refused the rest)
    return whole_log(repo, run, own, attempt) if whole else short_log(repo, run, attempt)


def outcome(repo, one):
    """A run's result; a run tried more than once, every attempt's, oldest first: "attempt 1 failure, attempt 2
    failure, attempt 3 queued". GitHub lists a run by its newest attempt, so a run that failed twice and waits for a
    third read "queued" alone."""
    count = int(one.get("run_attempt") or 1)
    said = [result(api(repo, f"actions/runs/{one['id']}/attempts/{number}")) for number in range(1, count)]
    return ", ".join(f"attempt {number} {each}" for number, each in enumerate(said + [result(one)], 1)) if said \
        else result(one)


def run_line(repo, one, *fields):
    """A run in one line: its id, day, its `fields` (head_branch, event), commit and outcome()."""
    said = [f"run {one.get('id')}", str(one.get("created_at") or "")[:10], *(str(one.get(field)) for field in fields),
            str(one.get("head_sha") or "")[:7], outcome(repo, one)]
    return "  " + " · ".join(said)


def main_runs(repo, workflow, branch):
    """main's last MAIN_RUNS runs of the workflow, one line each, newest first. Why every attempt (outcome()): a pass
    read main's run as "still queued" while its attempts 1 and 2 had failed."""
    runs = api(repo, f"actions/workflows/{workflow}/runs?branch={branch}&per_page={MAIN_RUNS}").get(
        "workflow_runs") or []
    return [run_line(repo, one) for one in runs]


def workflow_file(run_info):
    """What checks-runs takes for the run's workflow: its file's name (code-quality.yml) when it is the repo's own, else
    its id (a dynamic run's path, CodeQL's, or another repo's required workflow, `…/x.yml@refs/heads/main`)."""
    path = str(run_info.get("path") or "")
    own = path.startswith(".github/workflows/") and "@" not in path
    return os.path.basename(path) if own else str(run_info.get("workflow_id") or "")


def workflow_runs(repo, workflow):
    """checks-runs: the workflow's (its file's name or its id) last RUNS runs on every branch, newest first."""
    runs = api(repo, f"actions/workflows/{workflow}/runs?per_page={RUNS}").get("workflow_runs") or []
    return "\n".join([f"{workflow}: its last {len(runs)} runs on every branch, newest first"]
                     + [run_line(repo, one, "head_branch", "event") for one in runs])


def annotations(repo, job):
    """A job's annotations (a lint's file, line and message), ANNOTATIONS at most, each cut to LINE_CHARS."""
    found = api(repo, f"check-runs/{job}/annotations?per_page={ANNOTATIONS}")   # a list
    return [f"    {one.get('annotation_level')} · {one.get('path')}:{one.get('start_line')} · "
            f"{log.one_line(one.get('message'), LINE_CHARS)}" for one in (found if isinstance(found, list) else [])]


def summary(repo, run):
    """checks-summary: a run as gh run view shows it: its workflow, branch, event, commit and result, then each job's
    result; a job that is not green also its steps that are not and its annotations."""
    info = api(repo, f"actions/runs/{run}")
    said = [f"workflow {info.get('name')} ({workflow_file(info)})",
            run_line(repo, info, "head_branch", "event").strip()]
    for job in api(repo, f"actions/runs/{run}/jobs?per_page=100").get("jobs") or []:
        said.append(f"job {job.get('name')} · {result(job)}")
        if result(job) not in GREEN:
            said += [f"  step {step.get('number')} {step.get('name')} · {result(step)}"
                     for step in job.get("steps") or [] if result(step) not in GREEN]
            said += annotations(repo, job.get("id"))
    return "\n".join(said)


def artifacts(repo, run):
    found = api(repo, f"actions/runs/{run}/artifacts?per_page=100").get("artifacts") or []
    return [f"{one['name']} ({one.get('size_in_bytes', 0)} bytes{', expired' if one.get('expired') else ''})"
            for one in found]


def check_text(repo, check, branch, mine=False):
    """What checks-start prints about one failing check (mine: of your PR, whose red check is yours to fix)."""
    name, url = check["name"], check.get("url")
    said = [f"=== {name} (required)" + (f" · {url}" if url else "")]   # only a required one gets a pass
    run, job = ids(url)
    if not run:
        return said + ["Not a GitHub Actions job: only its page (the link) says more.", ""]
    run_info = api(repo, f"actions/runs/{run}")
    tried, others = attempts(repo, run, name), same_commit(repo, run_info, name)
    said.append(f"workflow {run_info.get('name')} ({workflow_file(run_info)}) · run {run} · event "
                f"{run_info.get('event')} · attempts on this commit: "
                + (", ".join(f"{a} {c}" for a, c in tried) or "1")
                + (" · its other runs on this commit: " + ", ".join(f"{r} {c}" for r, c in others) if others else ""))
    if flaky(tried, others):
        said.append(FLAKY[mine])
    said.append(failed_log(repo, run, job))
    lines = main_runs(repo, run_info.get("workflow_id"), branch) if run_info.get("workflow_id") else []
    said += [f"--- main's last runs of {run_info.get('name')}, newest first, every attempt (a log: checks-log with its "
             "run, --attempt <n> for an earlier attempt; a green run's is its whole log)"] + (lines or ["  none"])
    found = artifacts(repo, run)
    said += [f"--- its artifacts (one's files: checks-artifact with run {run} and its name): "
             + (", ".join(found) if found else "none"), ""]
    return said


def download(repo, run, name, into):
    """An artifact of the run, downloaded into `into`; its files' paths."""
    os.makedirs(into, exist_ok=True)
    github.gh_text(repo["host"], "run", "download", str(run), "-R", repo["repo"], "-n", name, "-D", into, timeout=300)
    return [os.path.join(folder, file) for folder, _, names in os.walk(into) for file in sorted(names)]


def artifact_read(repo, args, own):
    """checks-artifact <run> <name>: the artifact in the session's own folder; each file's path and size, a Trivy
    report's findings too (scanreport.py)."""
    files = download(repo, int(args[0]), args[1], os.path.join(own, "artifacts", args[1]))
    return "\n".join(said for path in files for said in scanreport.described(path)) or "the artifact has no files"


READS = {   # the session's reads after checks-start, by command: what each prints from its arguments after <session>
    "checks-log": log_read,
    "checks-runs": lambda repo, args, own: workflow_runs(repo, args[0]),
    "checks-summary": lambda repo, args, own: summary(repo, int(args[0])),
    "checks-artifact": artifact_read,
}
ARTIFACT = re.compile(r"[\w][\w .-]*")                 # an artifact's name: a folder of the session's own
WORKFLOW = re.compile(r"[\w][\w.-]*")                  # a workflow's file name (code-quality.yml) or its id
ARGS = {   # each read's arguments for bin/shortpasses/: (its usage after <session>, its check of them all)
    "checks-log": (" <run> [--attempt <n>] [--whole]", lambda args: log_args(args[3:]) is not None),
    "checks-runs": (" <workflow>", lambda args: len(args) == 4 and bool(WORKFLOW.fullmatch(args[3]))),
    "checks-summary": (" <run>", lambda args: len(args) == 4 and args[3].isdigit()),
    "checks-artifact": (" <run> <name>",
                        lambda args: len(args) == 5 and args[3].isdigit() and bool(ARTIFACT.fullmatch(args[4]))),
}
