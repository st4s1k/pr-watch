"""Auto-rebase: a PR of yours that fell behind main is rebased on main and pushed, by the watcher's check (one at a
time, after its GitHub reads), while Auto-rebase is on (auto_rebase.on, off by default: the switch next to "My PRs",
one for every repo; a repos[].auto_rebase.on an earlier version wrote is ignored). Every check while it is on rebases
each PR of yours that is behind main, also one that was behind already. Rebase now (bin/rebasenow.py)
runs the same steps once, whatever the switches say (not bin/rebasemerged.py's); one run at a time (turn()).

Only a PR of yours whose base is the default branch, from a branch of the same repo (a fork's is left alone),
never while a private review of it runs; the PRs of yours built on one it pushed follow it (bin/rebasestack.py), and
one left on the branch of a PR that merged gets the default branch as its base first (bin/rebasemerged.py).
Each one, in a worktree of pr-watch's own clone (never your checkout), at <state_dir>/checkouts/.rebase/<repo>-<PR>,
removed after:
  1. your own checkout (repos[].folder) has unpushed commits on the branch or uncommitted changes in it: skipped
     (bin/localbranch.py);
  2. a commit on the branch by someone else: skipped;
  3. git rebase on origin/<main>: a conflict is skipped (the files named);
  4. the repo's check command (repos[].auto_rebase.check, run with sh in the worktree; empty: none): a failure is
     skipped, its last lines kept for the card's details;
  5. push with --force-with-lease=<branch>:<the head it read>: a push made meanwhile is never overwritten (skipped,
     "pushed meanwhile"); then your local branch, when it sits clean at the old head, moves to the new one;
  6. one PR comment, for the PR's readers only (bin/rebasewords.py): the main it is on and why (the PR whose merge
     moved it, with the new head and the old one; the PR it was built on that merged; or the PR it is built on that
     was rebased, and what that one is on now), whether the changes stayed the same (the files whose patches
     changed: git range-diff) and the check, when one ran;
  7. its private review (bin/selfreview.py), when it was of the head the rebase read: patches unchanged, the record
     moves to the new head (findings and marks kept, their lines moved with main's changes: carried over), so the
     watcher's next check sees the head it expects and queues nothing; patches changed (or not compared), the record
     keeps what the rebase did, and the private review the push gets reads only what changed.
One try per (main head, PR head) pair: a skip is tried again only when either moves. Each push and each skip is one
line in actions.log, a skip also one warning in errors.log. The result per PR is in <state_dir>/rebase/<repo>.json
(bin/rebaseresults.py): the My PRs card shows it.
"""
import contextlib
import fcntl
import json
import os
import re
import shutil
import signal
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import localbranch  # noqa: E402
import prwatch  # noqa: E402
import rangediff  # noqa: E402
import rebaseresults  # noqa: E402
import rebasewords  # noqa: E402

COPIES = ".rebase"                                     # <state_dir>/checkouts/.rebase/<repo>-<PR>: one rebase's worktree
CHECK_SECONDS = int(os.environ.get("PR_WATCH_REBASE_CHECK_SECONDS") or 1800)   # the check command at most
TAIL = 20                                              # the check's last lines kept for the card's details
SOURCE = "auto-rebase"                                 # its records in errors.log
AUTH = {}                                              # git's environment for the clone: gh as the credential helper


def on(config):
    """Auto-rebase on: the switch at the right of My PRs' title, for every repo."""
    return bool((config.get("auto_rebase") or {}).get("on"))


@contextlib.contextmanager
def turn(config, wait):
    """One rebase run at a time on this Mac (the watcher's, a Rebase now): held, or None when another runs and `wait`
    is False."""
    folder = os.path.join(config["state_dir"], rebaseresults.FOLDER)
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, ".turn"), "w") as held:
        try:
            fcntl.flock(held, fcntl.LOCK_EX | (0 if wait else fcntl.LOCK_NB))
        except BlockingIOError:
            yield None
            return
        yield held


def check_command(repo):
    return str((repo.get("auto_rebase") or {}).get("check") or "").strip()


def git(where, *args, env=None, timeout=300):
    """(return code, output, error) of one git command in `where`."""
    try:
        done = subprocess.run(["git", "-C", where, *args], capture_output=True, text=True, timeout=timeout,
                              env=dict(os.environ, **AUTH, **(env or {})))
    except subprocess.TimeoutExpired:
        return 124, "", f"git {args[0]} took over {timeout} s"
    return done.returncode, done.stdout.strip(), done.stderr.strip()


def must(where, *args, env=None):
    code, out, err = git(where, *args, env=env)
    if code:
        raise RuntimeError(f"git {args[0]}: {prwatch.one_line(err or out, 200)}")
    return out


def auth(where, repo):
    """git's environment in pr-watch's clone: an https origin gets gh as its credential helper (for the push, and for
    the file contents its partial clone fetches as a rebase reads them), as the updater's fetch does."""
    url = git(where, "remote", "get-url", "origin")[1]
    if not url.startswith("https://"):
        return {}
    return {"GH_HOST": repo["host"], "GIT_CONFIG_COUNT": "2", "GIT_CONFIG_KEY_0": "credential.helper",
            "GIT_CONFIG_VALUE_0": "", "GIT_CONFIG_KEY_1": "credential.helper",
            "GIT_CONFIG_VALUE_1": "!gh auth git-credential"}


def run_check(command, where):
    """(failed, output) of the repo's check command, run with sh in `where`; one that runs past CHECK_SECONDS is
    stopped with everything it started (its own process group)."""
    proc = subprocess.Popen(["/bin/sh", "-c", command], cwd=where, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True, start_new_session=True)
    try:
        output = proc.communicate(timeout=CHECK_SECONDS)[0]
        return proc.returncode != 0, output
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except OSError:
            pass
        output = proc.communicate()[0]
        return True, f"{output or ''}\nstopped after {CHECK_SECONDS // 60} min"


def committer(where, repo):
    """The committer the rebased commits get: your own git identity, else your login (a Mac without one)."""
    if git(where, "config", "user.email")[1]:
        return {}
    host = repo.get("host") or "github.com"
    return {"GIT_COMMITTER_NAME": repo["me"], "GIT_COMMITTER_EMAIL": f"{repo['me']}@users.noreply.{host}"}


def foreign(repo, number):
    """The logins (or emails) of commits on the PR by someone else: a commit whose GitHub author is another login, or
    one with no GitHub author whose email none of your commits there has."""
    commits = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/commits?per_page=100") or []
    people = [((c.get("author") or {}).get("login"), ((c.get("commit") or {}).get("author") or {}).get("email"))
              for c in commits if isinstance(c, dict)]
    mine = {email for login, email in people if login == repo["me"] and email}
    return sorted({login or email for login, email in people
                   if (login and login != repo["me"]) or (not login and mine and email not in mine)})


def line_map(where, old, new, path, line):
    """Where line `line` of `path` at `old` is at `new` (git diff -U0 between them: main's changes moved it); a line
    main changed itself goes to the start of that change."""
    code, out, _ = git(where, "diff", "-U0", "--no-color", "--no-ext-diff", old, new, "--", path, timeout=60)
    if code:
        return line
    shift = 0
    for found in re.finditer(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", out, re.M):
        a, b, c, d = (int(found.group(n)) if found.group(n) is not None else 1 for n in (1, 2, 3, 4))
        if (b and line < a) or (not b and line <= a):
            break
        if b and line < a + b:
            return max(c, 1)
        shift = (c + d if d else c + 1) - (a + b if b else a + 1)
    return line + shift


def after_merge(where, main):
    """Why main is where it is ("#12 merged"), from its commit's subject, or None."""
    subject = git(where, "log", "-1", "--format=%s", main)[1]
    found = re.search(r"\(#(\d+)\)\s*$", subject) or re.search(r"Merge pull request #(\d+)", subject)
    return f"#{found.group(1)} merged" if found else None


def push(where, branch, head, repo):
    """(ok, why) of the push with lease; the credential is gh's, as the updater's fetch."""
    url = git(where, "remote", "get-url", "origin")[1]
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith(("/", "file://")):
        return False, "push skipped: origin is not a local folder (test sandbox)"
    code, out, err = git(where, "push", "--porcelain", f"--force-with-lease=refs/heads/{branch}:{head}",
                         "origin", f"HEAD:refs/heads/{branch}", timeout=300)
    if code == 0:
        return True, ""
    text = err + "\n" + out
    if "remote rejected" not in text and ("stale info" in text or "fetch first" in text or "[rejected]" in text):
        return False, "lease"                         # the branch is not at the head it read: someone pushed
    return False, prwatch.one_line(err or out, 300)


def card(result, head):
    """What Auto-rebase did to this PR at its head, for its card: a push that made this head, or a skip of this head;
    None for anything older or a PR already on main."""
    if not isinstance(result, dict) or not head:
        return None
    if result.get("state") == "rebased" and result.get("newHead") == head:
        return {key: result.get(key) for key in ("state", "text", "at", "main", "base", "head", "newHead", "detail")}
    if result.get("state") == "skipped" and result.get("head") == head:
        return {key: result.get(key) for key in ("state", "why", "text", "at", "main", "base", "detail", "files")}
    return None


def started(main, head, base, upstream=None, parent=None):
    """A PR's result before its rebase did anything (rebaseresults' fields)."""
    return {"main": main, "head": head, "base": base, "at": prwatch.clock().strftime(prwatch.STAMP),
            "newHead": None, "patches": None, "check": None, "detail": None, "upstream": upstream, "parent": parent}


def skipped(result, why, text, detail=None):
    """`result` as a skip: red on the card, "not rebased: <text>"."""
    return dict(result, state="skipped", why=why, text=f"not rebased: {text}", detail=detail)


def ready(config, repo, where, number, main, head, busy):
    """True when the PR may be tried now: not tried at this (main head, PR head), no private review of it runs, and
    its head is fetched (else the next check)."""
    return rebaseresults.due(config, repo["name"], number, main, head) and number not in busy \
        and not git(where, "cat-file", "-e", f"{head}^{{commit}}")[0]


def rebase_one(config, repo, where, pr, base, main, upstream=None, parent=None):
    """Rebases one PR of yours (pr: {number, head, branch}) on `main` (the sha of origin/<base>) and pushes it; with
    `upstream`, only its own commits after that one (git rebase --onto). parent: why a PR built on another moved, for
    its comment ({"kind": "merged"|"moved", "number", …}: rebasewords.NOTES). Returns its result."""
    number, head, branch = pr["number"], pr["head"], pr["branch"]
    result = started(main, head, base, upstream, parent)

    def skip(why, text, detail=None):
        return skipped(result, why, text, detail)
    problem = localbranch.problem(repo, where, branch, head)
    if problem:
        return skip(*problem)
    others = foreign(repo, number)
    if others:
        return skip("foreign", f"the branch has commits by {', '.join(others[:3])}")
    copy = os.path.join(config["state_dir"], "checkouts", COPIES, f"{repo['name']}-{int(number)}")
    drop(where, copy)
    os.makedirs(os.path.dirname(copy), exist_ok=True)
    try:
        must(where, "worktree", "add", "--quiet", "--detach", copy, head)
        env = committer(copy, repo)
        old_base = result["oldBase"] = upstream or must(copy, "merge-base", head, main)
        code, out, err = git(copy, "rebase", "--quiet", *(("--onto", main, upstream) if upstream else (main,)), env=env)
        if code:
            files = git(copy, "diff", "--name-only", "--diff-filter=U")[1].split()
            git(copy, "rebase", "--abort")
            if not files:                             # not a conflict: signing, a hook, a fetch that failed
                return skip("rebase", f"the rebase failed: {prwatch.one_line(err or out, 200)}",
                            detail=prwatch.one_line(err or out, 600))
            return dict(skip("conflicts", f"conflicts with {base} in {', '.join(files[:5])}"), files=files[:20])
        new = must(copy, "rev-parse", "HEAD")
        check = check_command(repo)
        if check:
            failed, output = run_check(check, copy)
            if failed:
                tail = "\n".join(output.strip().splitlines()[-TAIL:])
                return skip("check", f"the check failed ({check})", detail=tail or None)
        same, changed = rangediff.compare(git, copy, old_base, head, main, new)
        result.update(newHead=new, patches=same, changedFiles=changed, check="passed" if check else None,
                      after=None if parent else after_merge(copy, main))
        ok, why = push(copy, branch, head, repo)
        if not ok:
            return skip("lease", "pushed meanwhile: the branch moved on GitHub, nothing was overwritten") \
                if why == "lease" else skip("push", f"the push failed: {why}")
        result = dict(result, state="rebased", why=None, local=localbranch.follow(repo, branch, head, new))
        try:
            rebasewords.comment(repo, number, result, check)
        except Exception as failure:                  # pushed: the comment is only a note
            result["detail"] = f"the PR comment was not posted: {prwatch.one_line(failure, 200)}"
        try:
            result["review"] = private_review(config, repo, where, number, result)
        except Exception as failure:                  # pushed: the push gets its private review as any push
            result["detail"] = f"the private review was not carried over: {prwatch.one_line(failure, 200)}"
        return dict(result, text=rebasewords.card_text(result))
    finally:
        drop(where, copy)


def private_review(config, repo, where, number, result):
    """Its private review after the push (step 7): "carried" when the record moved to the new head, "rebased" when it
    keeps what the rebase did for the next pass, None when there was none of the head the rebase read."""
    import selfcarry
    old, new = result["head"], result["newHead"]
    if result["patches"]:
        moved = selfcarry.carry(config, repo, number, old, new, result["main"], result["base"],
                                 lambda path, line: line_map(where, old, new, path, line))
        return "carried" if moved else None
    return "rebased" if selfcarry.rebased(config, repo, number, result) else None


def drop(where, copy):
    git(where, "worktree", "remove", "--force", copy, timeout=60)
    shutil.rmtree(copy, ignore_errors=True)
    git(where, "worktree", "prune", timeout=60)


def busy(sessions, repo_name):
    """The PR numbers of that repo a review pass runs on now (background.listing()["sessions"])."""
    return {int(key.split("#")[1]) for key, record in sessions.items() if key.split("#")[0] == repo_name
            and isinstance(record, dict) and record.get("phase") == "reviewing"}


def pushable(pr):
    """A PR of yours pr-watch may push: its branch is in this repo, not a fork's."""
    return not pr.get("cross") and bool(pr.get("branch"))


def run_repo(config, repo, mine, busy=(), stop=lambda: False, forget=True):
    """The rebases of one repo: mine: [{number, head, base, branch, cross}] (the watcher's "# mine" lines: all your
    open PRs there); busy: the PR numbers a private review runs on now (tried at a later check); stop(): True once
    the watcher is shut down meanwhile (no further PR starts); forget: drop the results of PRs not in `mine` (not when
    the PR list came back full). Returns the actions.log lines it wrote."""
    if forget:
        rebaseresults.forget_closed(config, repo["name"], {int(pr["number"]) for pr in mine})
    import rebasemerged                                # they build on this module: loaded when they are used
    import rebasestack
    mine = list(filter(pushable, mine))
    if not mine:
        return []
    base = default_branch(repo)
    candidates = [pr for pr in mine if pr.get("base") == base]
    stranded = rebasemerged.stranded(repo, mine, base, busy)
    if not candidates and not stranded and not rebasestack.waiting(config, repo, mine):
        return []
    with turn(config, wait=False) as held:         # None: a Rebase now runs
        return run_turn(config, repo, mine, candidates, stranded, base, busy, stop) if held else []


def default_branch(repo):
    return prwatch.gh_text(repo["host"], "api", f"repos/{repo['repo']}", "--jq", ".default_branch") or "main"


def prepare(config, repo, base):
    """(pr-watch's own clone of the repo, fetched, never yours; the sha of origin/<base> there)."""
    import background                                  # its clone (checkout()); loaded only when there is work
    where = background.checkout(config, dict(repo, folder=""))
    AUTH.clear()
    AUTH.update(auth(where, repo))
    return where, must(where, "rev-parse", f"refs/remotes/origin/{base}")


def on_main(config, repo, where, number, main, head):
    """True when the PR's head has main in it already (kept as "current", unless its own push made that head)."""
    if git(where, "merge-base", "--is-ancestor", main, head)[0]:
        return False
    note_current(config, repo["name"], number, main, head)
    return True


def note_current(config, repo_name, number, main, head):
    """Keeps "current": nothing to do for this PR head on `main`; never over what its card shows for that head."""
    if card(rebaseresults.results(config, repo_name).get(int(number)), head) is None:
        rebaseresults.save(config, repo_name, number, {"state": "current", "main": main, "head": head,
                                         "at": prwatch.clock().strftime(prwatch.STAMP)})


def record(config, repo, number, head, result):
    """Keeps a result for the card, its actions.log line and, for a skip, its warning in Errors; returns the line."""
    rebaseresults.save(config, repo["name"], number, result)
    tag = f"{repo['name']} PR {number}"
    if result["state"] == "rebased":
        line = f"{tag}: {result['text']}, pushed {head[:7]} -> {result['newHead'][:7]}"
    else:
        line = f"{tag}: {result['text']}"
        stacked = (result.get("parent") or {}).get("kind") == "moved"   # on another PR: the conflict pass reads main
        moves = "the PR it is built on is rebased again" if stacked else "main moves"
        prwatch.report(SOURCE, "warning", f"{repo['name']} #{number}: {result['text']}", detail=result.get("detail"),
                       fix_hint=("Nothing was pushed. Its My PRs card shows a suggested resolution once the "
                                 "conflict pass has run (Settings → Reviews: Suggest how to resolve conflicts with "
                                 "main). " if result.get("why") == "conflicts" and not stacked
                                 else "Nothing was pushed. ")
                                + "Copy as prompt on its My PRs card gives the branch's state as text; it is tried "
                                f"again by itself once {moves} or the branch moves.",
                       link=prwatch.pr_url(repo, number), state_dir=config["state_dir"], repo=repo["name"])
    prwatch.log_action(config["state_dir"], line)
    return line


def run_turn(config, repo, mine, candidates, stranded, base, busy, stop):
    import rebasemerged                                # they build on this module: loaded when they are used
    import rebasestack
    where, main = prepare(config, repo, base)
    said = rebasemerged.run(config, repo, where, stranded, base, main, busy, stop)
    for pr in candidates:
        number, head = int(pr["number"]), pr["head"]
        if stop():
            break
        last = rebaseresults.results(config, repo["name"]).get(number) or {}
        replaced = last.get("state") == "rebased" and last.get("head") == head   # a Rebase now just pushed it
        if replaced or not ready(config, repo, where, number, main, head, busy):
            continue
        if on_main(config, repo, where, number, main, head):
            continue
        said.append(record(config, repo, number, head, rebase_one(config, repo, where, dict(pr, number=number), base, main)))
    return said + [line for _, _, line in rebasestack.follow(config, repo, where, mine, busy, stop) if line]
