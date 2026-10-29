"""One repo's read of GitHub for a check: its look (`watch-prs.py check <repo>`, the PRs that need a pass), then its
cards (bin/cardread.py). The watcher reads REPOS_AT_ONCE repos side by side, each one on a thread of its own: run() does
the repo's reads and touches nothing shared, and each() gives the answers back in the order of the repos, so the
watcher's own work on them (events, health, the cards' file) stays on its main thread, one repo after another."""
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cardread  # noqa: E402
import prwatch  # noqa: E402
from core import github  # noqa: E402

REPOS_AT_ONCE = 4
REPO_SECONDS = float(os.environ.get("PR_WATCH_REPO_TIMEOUT") or 4 * 60)   # one repo's read at most, well under the stuck
#                                                      watch's 10 min (stuckwatch/guard.py LIMIT): a stuck one fails alone
CALL_LINE = "# call "                                  # a look's line with one gh call (core/github.py)


def lines_of(stdout, reported):
    """The PR lines of a look's output ("PR 12 (40 lines): pushed a -> b"). On a full PR list the lines of `reported`
    (the repo's lines of the check before) for the PRs it left out stay: they are not news again once back."""
    lines, listed = [], None
    for line in stdout.splitlines():
        if line.startswith("# listed "):
            listed = {int(number) for number in line.split()[2:]}
        elif line.strip() and not line.startswith("#"):
            lines.append(line)
    if listed is not None:
        lines += [line for line in reported if line.startswith("PR ") and int(line.split()[1]) not in listed
                  and line not in lines]
    return lines


def look(repo):
    """The repo's look: its output; raises what it met. A host out of reach earlier in this check fails at once."""
    prwatch.reach(repo["host"])
    run = prwatch.outside([sys.executable, os.path.join(HERE, "watch-prs.py"), "check", repo["name"]],
                          timeout=REPO_SECONDS, env=dict(os.environ, PR_WATCH_COUNT="1", PR_WATCH_GIVE_UP="1"))
    if run.returncode == 124:                          # stuck: this repo fails, the next ones are still checked
        raise RuntimeError(f"reading {repo['name']} took over {round(REPO_SECONDS / 60)} min: stopped, "
                           "tried again at the next check")
    if run.returncode != 0:                            # the last line of its traceback says what gh answered
        text = cardread.look_failure(run.stderr)
        prwatch.give_up(repo["host"], text)            # its own calls gave up on the host: the other repos' too
        raise RuntimeError(text)
    return run.stdout


def run(repo, reported, before, state_dir, dry_run):
    """Reads one repo, on this thread: {"stdout": its look's output, "cards" (None in a dry run), "lookError" and
    "cardsError" (the exception, else None), "calls": every gh call it made, in start order, "start", "end"}. reported:
    the repo's lines of the check before; before: the cards of the check before ({repo name: cards})."""
    calls = []
    found = {"stdout": "", "cards": None, "lookError": None, "cardsError": None, "calls": calls, "start": github.stamp()}
    github.record_into(calls)
    try:
        began = cardread.stamp()
        try:
            found["stdout"] = look(repo)
            lines = found["stdout"].splitlines()
            calls += [json.loads(line[len(CALL_LINE):]) for line in lines if line.startswith(CALL_LINE)]
            for line in lines:                         # a read of the look's that gave up on the host: the cards' calls
                if line.startswith("# unreachable "):  # and the other repos' give up too, at once
                    host, error = line.split(" ", 3)[2:]
                    prwatch.give_up(host, error)
        except Exception as failure:
            found["lookError"] = failure
        if not (found["lookError"] or dry_run):
            try:
                found["cards"] = cardread.read_one(
                    repo, cardread.reasons(lines_of(found["stdout"], reported)), before.get(repo["name"]), state_dir,
                    cardread.looked(began, lines), calls)
            except Exception as failure:
                found["cardsError"] = failure
    finally:
        github.record_into(None)
    calls.sort(key=lambda call: call["start"])
    return dict(found, end=github.stamp())


def each(repos, read):
    """(repo, read(repo)) for each repo, in their order, REPOS_AT_ONCE of them read side by side. Close it (contextlib.closing) to
    stop: the repos not started never start."""
    pool = ThreadPoolExecutor(max_workers=REPOS_AT_ONCE)
    try:
        asked = [(repo, pool.submit(read, repo)) for repo in repos]
        for repo, answer in asked:
            yield repo, answer.result()
    finally:
        pool.shutdown(cancel_futures=True)

