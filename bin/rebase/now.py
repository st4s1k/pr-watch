"""Rebase now and Rebase all behind: the steps of Auto-rebase (auto.py, steps.py) once, for the PRs you pressed them on
(a My PRs card, its heading, the menu-bar panel), whatever the switches, the working hours or Manual say.

press(host, config, request, sessions): the dashboard's {"action": "rebase-now", "prs": ["api#199", …]}.
  "ask": true: what each would do, read from GitHub now, for the dialog that asks first: the branch and its head, main
  and how far the branch is behind it, the approvals a push may drop, the check that runs first, the PRs of yours built
  on it that follow (stack.py); a PR it would not rebase is named with why (not yours or not open, a fork's, on
  another base, its private review runs now). A PR left behind by pr-watch's push of the PR it is built on moves
  onto that push.
  Else: starts the run in a process of its own and answers at once (refused while another Rebase now runs).
The run (bin/rebasenow.py api#199 web#3, which calls run()): waits for the watcher's rebases to end (auto.turn), then
one PR after another, each read again from GitHub: one on main already is left alone, else steps.rebase_one and
outcome.record, as the switch's own (the card shows the result, a skip is a warning in Errors); after a push, the PRs
of yours built on it follow it, whatever the switches say. sessions(): the review sessions that run now (the top's
bin/background.py listing()["sessions"]). <state_dir>/rebase/now.json: {"pid", "running": the keys not done yet,
"summary": {"at", "text", "prs"}}; state() gives "running" only while that process lives."""
from __future__ import annotations

import os
import subprocess
import sys
import threading
import traceback
from typing import Any, Callable, Dict, List, Set

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, git, github, reviewdecision  # noqa: E402
from core.clock import STAMP  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import auto, clone, outcome, results, stack, steps  # noqa: E402

NOW = "now.json"
PRESSES = threading.Lock()                             # the server's presses one at a time: one run's pid is kept
MOST = 20                                              # PRs in one press
ENTRY = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "rebasenow.py")   # the run's script
Sessions = Callable[[], Dict[str, Any]]                # the review sessions that run now, by "<repo>#<PR>"


def now_path(config):
    return os.path.join(config["state_dir"], results.FOLDER, NOW)


def alive(pid):
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, TypeError, ValueError):
        return False


def state(host: Host, config: Dict[str, Any]) -> Dict[str, Any]:
    """{"running": ["api#199", …] (while its process lives), "summary": the last run's, or None}, for the page."""
    data = files.read_own(now_path(config), host.report, state_dir=config["state_dir"])
    running = data.get("running") if alive(data.get("pid")) else []
    return {"running": [str(key) for key in running or []], "summary": data.get("summary")}


def write(host, config, **changes):
    data = files.read_own(now_path(config), host.report, state_dir=config["state_dir"])
    os.makedirs(os.path.dirname(now_path(config)), exist_ok=True)
    files.write_json(now_path(config), dict(data, **changes))


def parse(config, keys):
    """[(repo entry, number)] of the keys "api#199" that name a watched repo; at most MOST."""
    repos, found = {repo["name"]: repo for repo in config["repos"]}, []
    for key in [str(key) for key in keys or []][:MOST]:
        name, _, number = key.rpartition("#")
        if name in repos and number.isdigit() and (repos[name], int(number)) not in found:
            found.append((repos[name], int(number)))
    return found


def view(host, repo, number):
    return host.github.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                          "state,author,headRefOid,headRefName,baseRefName,isCrossRepository,latestReviews,"
                          "reviews") or {}


def refusal(repo, pr, base, busy, push=None):
    """Why Rebase now leaves this PR alone, or None. push: pr-watch's push of the PR it is built on, which may have
    left it behind (stack.py): then its base may be another branch."""
    wrong = github.login_problem(repo["host"], repo["me"], "pushed")   # gh would push as someone else
    if wrong:
        return wrong
    if (pr.get("author") or {}).get("login") != repo["me"] or pr.get("state") != "OPEN":
        return "not one of your open PRs"
    if pr.get("isCrossRepository"):
        return "its branch is in a fork"
    if pr.get("baseRefName") != base and not push:
        return f"its base is {pr.get('baseRefName')}, not {base}"
    return "its private review runs now: rebase it once that is done" if busy else None


def facts(host, config, repo, number, listed, sessions):
    """What Rebase now would do to one PR, for the dialog; a str: why it would not. listed: {repo name: your open PRs
    there}, read once per repo. A PR left behind by pr-watch's push of the PR it is built on: onto that push
    ("builtOn")."""
    pr, base = view(host, repo, number), clone.default_branch(host, repo)
    push = under(host, config, repo, number, pr, base, listed)
    why = refusal(repo, pr, base, number in auto.busy(sessions(), repo["name"]), push)
    if why:
        return why
    main = push["newHead"] if push else host.github.gh(repo["host"], "api", f"repos/{repo['repo']}/branches/{base}",
                                                       "--jq", "{sha: .commit.sha}")["sha"]
    behind = host.github.gh(repo["host"], "api",
                            f"repos/{repo['repo']}/compare/{main}...{pr['headRefOid']}?per_page=1",
                            "--jq", "{behind: .behind_by}")["behind"]
    approved: Set[Any] = {(r.get("author") or {}).get("login") for r in reviewdecision.latest(pr)
                          if r.get("state") == "APPROVED"}
    approvals = sorted(approved - {None})
    return {"key": f"{repo['name']}#{number}", "repo": repo["name"], "number": number, "branch": pr["headRefName"],
            "head": pr["headRefOid"][:7], "base": pr["baseRefName"], "main": main[:7], "behind": int(behind or 0),
            "builtOn": push["number"] if push else None,
            "approvals": approvals, "check": steps.check_command(repo),
            "follow": [{"key": f"{repo['name']}#{other['number']}", "branch": other["branch"]}
                       for other in stack.built_on(mine(host, repo, listed), pr["headRefName"])]}


def under(host, config, repo, number, pr, base, listed):
    """pr-watch's push of the PR this one is built on, when it may have left this one behind, else None."""
    if pr.get("baseRefName") == base:
        return None
    built = mine(host, repo, listed)
    me = next((other for other in built if other["number"] == number), None)
    return stack.waits_on(built, me, results.results(host, config, repo["name"])) if me else None


def mine(host, repo, listed):
    """Your open PRs in the repo, read once per press; none when GitHub does not answer (the run reads them again)."""
    if repo["name"] not in listed:
        try:
            listed[repo["name"]] = stack.yours(host, repo)
        except Exception:
            listed[repo["name"]] = []
    return listed[repo["name"]]


def press(host: Host, config: Dict[str, Any], request: Dict[str, Any], sessions: Sessions) -> Dict[str, Any]:
    """The answer to a press: {"ok", "message"}, with "prs" and "refused" for "ask"."""
    asked = parse(config, request.get("prs"))
    if not asked:
        return {"ok": False, "message": "which PR?"}
    if not request.get("ask"):
        with PRESSES:
            if state(host, config)["running"]:
                return {"ok": False, "message": "a Rebase now runs already: its results show on the cards"}
            return start(host, config, [f"{repo['name']}#{number}" for repo, number in asked])
    if state(host, config)["running"]:
        return {"ok": False, "message": "a Rebase now runs already: its results show on the cards"}
    found, refused, listed = [], [], {}
    for repo, number in asked:
        try:
            fact = facts(host, config, repo, number, listed, sessions)
        except Exception as failure:
            fact = f"not read from GitHub: {one_line(failure, 160)}"
        if isinstance(fact, str):
            refused.append(f"{repo['name']} #{number}: {fact}")
        else:
            found.append(fact)
    return {"ok": bool(found), "prs": found, "refused": refused,
            "message": "; ".join(refused) if refused else f"{len(found)} to rebase"}


def start(host, config, keys):
    with open(os.path.join(config["state_dir"], "rebase-now.log"), "a") as out:
        proc = subprocess.Popen([sys.executable, ENTRY, *keys], stdin=subprocess.DEVNULL,
                                stdout=out, stderr=out, start_new_session=True)
    write(host, config, pid=proc.pid, running=keys)
    return {"ok": True, "message": f"Rebasing {', '.join(key.replace('#', ' #') for key in keys)}…"}


def one(host, config, repo, number, prepared, listed, sessions, review):
    """(state, text) of one PR: "rebased" or "skipped" (outcome.record keeps it for the card), "current" (on main
    already, or on the PR it is built on), "left" (not rebased: why). prepared: {repo name: (its clone, main)}, so a
    Rebase all fetches each repo once; listed: {repo name: your open PRs there}."""
    pr, base = view(host, repo, number), clone.default_branch(host, repo)
    push = under(host, config, repo, number, pr, base, listed)
    why = refusal(repo, pr, base, number in auto.busy(sessions(), repo["name"]), push)
    if why:
        return "left", why
    if repo["name"] not in prepared:
        prepared[repo["name"]] = clone.prepare(host, config, repo, base)
    (where, main), head = prepared[repo["name"]], pr["headRefOid"]
    git.use(where, repo)                               # this repo's push credential (another repo's may be set)
    if git.run(where, "cat-file", "-e", f"{head}^{{commit}}")[0]:
        return "left", "its head is not fetched yet: try again in a minute"
    if push:
        return built_on(host, config, repo, where, number, pr, push, review)
    if outcome.on_main(host, config, repo, where, number, main, head):
        return "current", f"already on {base}"
    result = steps.rebase_one(host, config, repo, where, {"number": number, "head": head, "branch": pr["headRefName"]},
                              base, main, review)
    outcome.record(host, config, repo, number, head, result)
    return result["state"], result["text"]


def built_on(host, config, repo, where, number, pr, push, review):
    """(state, text) of a PR moved onto pr-watch's push of the PR it is built on (stack.py)."""
    me = {"number": number, "head": pr["headRefOid"], "base": pr["baseRefName"], "branch": pr["headRefName"]}
    last = results.results(host, config, repo["name"]).get(number) or {}
    upstream = stack.left_behind(host, config, repo, where, me, push, last)
    if not upstream:
        return "current", f"nothing to move onto #{push['number']}'s rebased head"
    _, result, _ = stack.move(host, config, repo, where, me, push, upstream, review)
    return result["state"], result["text"]


def follow(host, config, repo, number, prepared, sessions, review):
    """[(key, (state, text))] of the PRs of yours built on the one just pushed (or found on main already: one left
    behind before), moved after it."""
    moved = stack.follow(host, config, repo, prepared[repo["name"]][0], stack.yours(host, repo), review,
                         auto.busy(sessions(), repo["name"]), roots={number})
    return [(f"{repo['name']}#{other}", (result["state"], result["text"])) for other, result, _ in moved]


def summary(done):
    """"2 rebased, 1 skipped: conflicts with main in a.txt (api #147)"; one PR: its own line."""
    if len(done) == 1:
        key, (_, text) = done[0]
        return f"{key.replace('#', ' #')}: {text}"
    rebased = sum(1 for _, (kind, _) in done if kind == "rebased")
    others = [f"{text.removeprefix('not rebased: ')} ({key.replace('#', ' #')})" for key, (kind, text) in done
              if kind != "rebased"]
    return f"{rebased} rebased" + (f", {len(others)} not: {'; '.join(others)}" if others else "")


def guarded(host, config, repo, key, work, what, hint):
    """work()'s [(key, (state, text))], or, when it fails, one "left" entry for `key` and an error record."""
    try:
        return work()
    except Exception as failure:
        host.report(outcome.SOURCE, "error", f"{key}: {what}: {one_line(failure)}",
                    detail=traceback.format_exc(), fix_hint=hint, state_dir=config["state_dir"], repo=repo["name"])
        return [(key, ("left", f"{what}: {one_line(failure, 200)}"))]


def run(host: Host, config: Dict[str, Any], keys: List[str], sessions: Sessions, review: steps.Review) -> None:
    """The run of one press, in its own process (bin/rebasenow.py). review: what becomes of a PR's private review
    after its push (bin/selfcarry.py's review_after_rebase())."""
    asked, done, prepared, listed = parse(config, keys), [], {}, {}
    with auto.turn(config, wait=True):
        for repo, number in asked:
            key = f"{repo['name']}#{number}"
            done += guarded(host, config, repo, key,
                            lambda: [(key, one(host, config, repo, number, prepared, listed, sessions, review))],
                            "Rebase now failed", "Nothing was pushed. Press Rebase now again.")
            if done[-1][1][0] in ("rebased", "current"):
                done += guarded(host, config, repo, key,
                                lambda: follow(host, config, repo, number, prepared, sessions, review),
                                "the PRs built on it did not follow", "Its own push stands. Auto-rebase moves the "
                                "PRs built on it at its next check while it is on; else Copy as prompt on their cards.")
            write(host, config, running=[k for k in keys if k not in {d[0] for d in done}])
    text = summary(done) if done else "nothing to rebase"
    host.log(config["state_dir"], f"Rebase now: {text}")
    write(host, config, pid=None, running=[], summary={"at": host.clock().strftime(STAMP), "text": text,
                                                  "prs": [key for key, _ in done]})
