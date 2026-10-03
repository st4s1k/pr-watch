"""Rebase now and Rebase all behind: the steps of Auto-rebase (bin/rebase.py) once, for the PRs you pressed them on (a
My PRs card, its heading, the menu-bar panel), whatever the switches, the working hours or Manual say.

press(config, request): the dashboard's {"action": "rebase-now", "prs": ["api#199", …]}.
  "ask": true: what each would do, read from GitHub now, for the dialog that asks first: the branch and its head, main
  and how far the branch is behind it, the approvals a push may drop, the check that runs first; a PR it would not
  rebase is named with why (not yours or not open, a fork's, on another base, its private review runs now).
  Else: starts the run in a process of its own and answers at once (refused while another Rebase now runs).
The run (bin/rebasenow.py api#199 web#3): waits for the watcher's rebases to end (rebase.turn), then one PR after
another, each read again from GitHub: one on main already is left alone, else rebase.rebase_one and rebase.record, as
the switch's own (the card shows the result, a skip is a warning in Errors). <state_dir>/rebase/now.json:
{"pid", "running": the keys not done yet, "summary": {"at", "text", "prs"}}; state() gives "running" only while that
process lives."""
import os
import subprocess
import sys
import threading
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import rebase  # noqa: E402

NOW = "now.json"
PRESSES = threading.Lock()                             # the server's presses one at a time: one run's pid is kept
MOST = 20                                              # PRs in one press


def now_path(config):
    return os.path.join(config["state_dir"], rebase.FOLDER, NOW)


def alive(pid):
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, TypeError, ValueError):
        return False


def state(config):
    """{"running": ["api#199", …] (while its process lives), "summary": the last run's, or None}, for the page."""
    data = prwatch.read_state(now_path(config), state_dir=config["state_dir"])
    running = data.get("running") if alive(data.get("pid")) else []
    return {"running": [str(key) for key in running or []], "summary": data.get("summary")}


def write(config, **changes):
    data = prwatch.read_state(now_path(config), state_dir=config["state_dir"])
    os.makedirs(os.path.dirname(now_path(config)), exist_ok=True)
    prwatch.write_json(now_path(config), dict(data, **changes))


def parse(config, keys):
    """[(repo entry, number)] of the keys "api#199" that name a watched repo; at most MOST."""
    repos, found = {repo["name"]: repo for repo in config["repos"]}, []
    for key in [str(key) for key in keys or []][:MOST]:
        name, _, number = key.rpartition("#")
        if name in repos and number.isdigit() and (repos[name], int(number)) not in found:
            found.append((repos[name], int(number)))
    return found


def view(repo, number):
    return prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                      "state,author,headRefOid,headRefName,baseRefName,isCrossRepository,latestReviews") or {}


def refusal(repo, pr, base, busy):
    """Why Rebase now leaves this PR alone, or None."""
    wrong = prwatch.login_problem(repo["host"], repo["me"], "pushed")   # gh would push as someone else
    if wrong:
        return wrong
    if (pr.get("author") or {}).get("login") != repo["me"] or pr.get("state") != "OPEN":
        return "not one of your open PRs"
    if pr.get("isCrossRepository"):
        return "its branch is in a fork"
    if pr.get("baseRefName") != base:
        return f"its base is {pr.get('baseRefName')}, not {base}"
    return "its private review runs now: rebase it once that is done" if busy else None


def busy_numbers(config, name):
    import background                                  # the sessions that run now
    return rebase.busy(background.listing(config)["sessions"], name)


def facts(config, repo, number):
    """What Rebase now would do to one PR, for the dialog; a str: why it would not."""
    pr, base = view(repo, number), rebase.default_branch(repo)
    why = refusal(repo, pr, base, number in busy_numbers(config, repo["name"]))
    if why:
        return why
    main = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/branches/{base}", "--jq", "{sha: .commit.sha}")["sha"]
    behind = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/compare/{main}...{pr['headRefOid']}?per_page=1",
                        "--jq", "{behind: .behind_by}")["behind"]
    approvals = sorted({(r.get("author") or {}).get("login") for r in pr.get("latestReviews") or []
                        if r.get("state") == "APPROVED"} - {None})
    return {"key": f"{repo['name']}#{number}", "repo": repo["name"], "number": number, "branch": pr["headRefName"],
            "head": pr["headRefOid"][:7], "base": base, "main": main[:7], "behind": int(behind or 0),
            "approvals": approvals, "check": rebase.check_command(repo)}


def press(config, request):
    """The answer to a press: {"ok", "message"}, with "prs" and "refused" for "ask"."""
    asked = parse(config, request.get("prs"))
    if not asked:
        return {"ok": False, "message": "which PR?"}
    if not request.get("ask"):
        with PRESSES:
            if state(config)["running"]:
                return {"ok": False, "message": "a Rebase now runs already: its results show on the cards"}
            return start(config, [f"{repo['name']}#{number}" for repo, number in asked])
    if state(config)["running"]:
        return {"ok": False, "message": "a Rebase now runs already: its results show on the cards"}
    found, refused = [], []
    for repo, number in asked:
        try:
            fact = facts(config, repo, number)
        except Exception as failure:
            fact = f"not read from GitHub: {prwatch.one_line(failure, 160)}"
        if isinstance(fact, str):
            refused.append(f"{repo['name']} #{number}: {fact}")
        else:
            found.append(fact)
    return {"ok": bool(found), "prs": found, "refused": refused,
            "message": "; ".join(refused) if refused else f"{len(found)} to rebase"}


def start(config, keys):
    with open(os.path.join(config["state_dir"], "rebase-now.log"), "a") as out:
        proc = subprocess.Popen([sys.executable, os.path.abspath(__file__), *keys], stdin=subprocess.DEVNULL,
                                stdout=out, stderr=out, start_new_session=True)
    write(config, pid=proc.pid, running=keys)
    return {"ok": True, "message": f"Rebasing {', '.join(key.replace('#', ' #') for key in keys)}…"}


def one(config, repo, number, prepared):
    """(state, text) of one PR: "rebased" or "skipped" (rebase.record keeps it for the card), "left" (not rebased:
    why). prepared: {repo name: (its clone, main)}, so a Rebase all fetches each repo once."""
    pr, base = view(repo, number), rebase.default_branch(repo)
    why = refusal(repo, pr, base, number in busy_numbers(config, repo["name"]))
    if why:
        return "left", why
    if repo["name"] not in prepared:
        prepared[repo["name"]] = rebase.prepare(config, repo, base)
    (where, main), head = prepared[repo["name"]], pr["headRefOid"]
    rebase.AUTH.clear()                                # this repo's push credential (another repo's may be set)
    rebase.AUTH.update(rebase.auth(where, repo))
    if rebase.git(where, "cat-file", "-e", f"{head}^{{commit}}")[0]:
        return "left", "its head is not fetched yet: try again in a minute"
    if rebase.on_main(config, repo, where, number, main, head):
        return "left", f"already on {base}"
    result = rebase.rebase_one(config, repo, where, {"number": number, "head": head, "branch": pr["headRefName"]},
                               base, main)
    rebase.record(config, repo, number, head, result)
    return result["state"], result["text"]


def summary(done):
    """"2 rebased, 1 skipped: conflicts with main in a.txt (api #147)"; one PR: its own line."""
    if len(done) == 1:
        key, (_, text) = done[0]
        return f"{key.replace('#', ' #')}: {text}"
    rebased = sum(1 for _, (kind, _) in done if kind == "rebased")
    others = [f"{text.removeprefix('not rebased: ')} ({key.replace('#', ' #')})" for key, (kind, text) in done
              if kind != "rebased"]
    return f"{rebased} rebased" + (f", {len(others)} not: {'; '.join(others)}" if others else "")


def run(config, keys):
    """The run of one press, in its own process."""
    asked, done, prepared = parse(config, keys), [], {}
    with rebase.turn(config, wait=True):
        for repo, number in asked:
            key = f"{repo['name']}#{number}"
            try:
                done.append((key, one(config, repo, number, prepared)))
            except Exception as failure:
                done.append((key, ("left", f"failed: {prwatch.one_line(failure, 200)}")))
                prwatch.report(rebase.SOURCE, "error", f"{key}: Rebase now failed: {prwatch.one_line(failure)}",
                               detail=traceback.format_exc(), fix_hint="Nothing was pushed. Press Rebase now again.",
                               state_dir=config["state_dir"], repo=repo["name"])
            write(config, running=[k for k in keys if k not in {d[0] for d in done}])
    text = summary(done) if done else "nothing to rebase"
    prwatch.log_action(config["state_dir"], f"Rebase now: {text}")
    write(config, pid=None, running=[], summary={"at": prwatch.clock().strftime(prwatch.STAMP), "text": text,
                                                  "prs": [key for key, _ in done]})


if __name__ == "__main__":
    run(prwatch.load(), sys.argv[1:])
