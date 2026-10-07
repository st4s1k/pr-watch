#!/usr/bin/python3
"""Auto-push (bin/fixpush/): once every finding of your PR's private review is settled (fixed and checked by the
review on the staged change, or agreed not a problem), with Enable Auto-push and the PR's Auto-fix and Auto-push on,
pr-watch tells your session one command (offer(), from the threads' turn: bin/threadcarry.py), and your session runs
it once the tests it ran for the fixes pass:

    pushfixes.py <repo> <pr>
    pr-watch-ctl.sh push-fixes <repo> <pr>        the same, as pr-watch's message to your session says it

It commits exactly the change the review read before the push (bin/localreview.py: the same patch id), in one commit
(the ticket key when the branch has one, then "Review fixes: f1, f3", each finding's few words in the body), and
pushes it to the PR's branch: never a force push, one push per round. It refuses, and the card says why, when
Enable Auto-push, the PR's Auto-fix or its Auto-push is off (the push is yours then), something is open or waits for
your call, the checkout has commits since the head reviewed or changes the review did not read (yours to sort out: it
needs your call), the branch on GitHub moved since the review read it (the next review reads it), or a commit hook
changed the commit. Nothing is written before every check passed; a commit or push that fails leaves the checkout as it was (the
commit undone, the change staged). Run in a window pr-watch started (a review's), it refuses: the push is your
session's.
"""
import os
import shlex
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autofix  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import findingwords  # noqa: E402
import localreview  # noqa: E402
import needsyou  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketkey  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

SOURCE = "my PRs"                                      # in the Errors panel
WRITES = {"GIT_TERMINAL_PROMPT": "0"}                  # a push that wants a password fails, never waits for one
MOVED = ("[rejected]", "fetch first", "non-fast-forward")   # git's words for a branch that moved
MOVED_WHY = "the branch moved on GitHub since the review read it: the next review reads it"


class Held(Exception):
    """Why the push did not happen; needs: only the person can clear it (changes that are not the fixes, …); tree: it
    is in the checkout, so once it is cleared there your session is told to push again (offer())."""

    def __init__(self, why, needs=False, tree=False):
        super().__init__(why)
        self.needs, self.tree = needs, tree


def command(repo_name, number):
    """The command as your session runs it."""
    return f"{shlex.quote(devtell.CTL)} push-fixes {repo_name} {int(number)}"


def active(config, repo_name, number):
    """True when your session pushes the settled fixes itself: Enable Auto-push on, the PR's Auto-fix, and its
    Auto-push."""
    return shows(config, repo_name, number) and fixpush.on(config["state_dir"], repo_name, number)


def shows(config, repo_name, number):
    """True when the PR's card shows its Auto-push switch: Enable Auto-push on and the PR's Auto-fix on."""
    return fixpush.enabled(config) and autofix.active(config, repo_name, number)


def settled(config, repo_name, number, record):
    """(the ids fixed locally, None) when every finding is settled and the review read the work at its head, else
    ([], why not)."""
    if not localreview.current(record):
        return [], "the review has not read the local work at the head it reviewed"
    calls = settle.calls(record.get("findings") or [], settle.of(config["state_dir"], repo_name, number))
    if calls:
        return [], f"{', '.join(calls)} wait{'s' if len(calls) == 1 else ''} for your call on the My PRs card"
    left = [str(item.get("id")) for item in findingwords.open_findings(record)]
    if left:
        return [], f"{', '.join(left)} still open"
    fixed = [str(item.get("id")) for item in record.get("findings") or []
             if isinstance(item, dict) and item.get("mark") == selfreview.LOCALLY]
    return (fixed, None) if fixed else ([], "nothing fixed locally to push")


def held_now(config, repo_name, number, record):
    """The push held for the work the review read now, at its head, or None."""
    hold, record = fixpush.of(config["state_dir"], repo_name, number).get("held") or {}, record or {}
    local = record.get("local") or {}
    return hold if hold and hold.get("patch") == local.get("patch") and hold.get("head") == record.get("head") \
        else None


def pushable(config, repo_name, number, record):
    """The ids your session may push now: its Auto-push on, every finding settled, no push of this work held;
    else []."""
    if not active(config, repo_name, number):
        return []
    ids, why = settled(config, repo_name, number, record or {})
    return [] if why or held_now(config, repo_name, number, record) else ids


def told(repo_name, number, ids):
    """What tells your session to push them: the one command, and when to run it (the threads and the hook say it)."""
    return fixpush.offer(ids, command(repo_name, number))


def cleared(config, repo_name, number, record):
    """A push held by the checkout (changes that are not the fixes, commits since, another branch) whose checkout is
    clear now: the hold goes, and your session is told again. Holds that wait for a new review stay."""
    hold = held_now(config, repo_name, number, record)
    if not hold or not hold.get("tree"):
        return
    try:
        check_tree(record)
    except Held:
        return
    fixpush.change(config["state_dir"], repo_name, number, {"held": None, "offered": None})


def offer(config, repo_name, number, now):
    """The threads' turn: once every finding of the PR is settled, your session is told the one command that pushes
    them, once per work the review read (its patch id), again once a hold in the checkout is cleared. True when it
    was told now; never raises (the turn goes on)."""
    try:
        record = selfreview.read(config, repo_name, number) or {}
        if active(config, repo_name, number) and localreview.current(record):
            cleared(config, repo_name, number, record)
        ids = pushable(config, repo_name, number, record)
        if not ids or not fixpush.offered(config["state_dir"], repo_name, number, record["local"]["patch"]):
            return False
        thread.say(config["state_dir"], repo_name, number, thread.PR_WATCH, thread.YOU, ids,
                   told(repo_name, number, ids), now, kind=thread.PUSH)
        return True
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: your session was not told to push the settled "
                       f"fixes: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"], repo=repo_name)
        return False


def card(config, repo_name, number, record, head):
    """The My PRs card's part: {"on": the PR's Auto-push (None while Enable Auto-push or its Auto-fix is off: no
    switch), "ready": your session may push them now (pushable()), "line": fixpush.shown() (pushed, or why not)}."""
    on = fixpush.on(config["state_dir"], repo_name, number) if shows(config, repo_name, number) else None
    return {"on": on, "ready": bool(pushable(config, repo_name, number, record or {})),
            "line": fixpush.shown(fixpush.of(config["state_dir"], repo_name, number), record, head)}


def top(debates, push):
    """The card's debates (settle's card()) with its first line saying your session pushes them while it may
    (push: card()'s), not "ready to push", which asks your push."""
    return dict(debates, top=fixpush.READY) if push["ready"] else debates


def git(folder, *args):
    """(return code, output, its error on one line) of one git command in your checkout."""
    done = prwatch.outside(["git", "-C", folder, *args], timeout=300, env=dict(os.environ, **WRITES))
    return done.returncode, (done.stdout or "").strip(), prwatch.one_line(done.stderr or done.stdout, 300)


def patch_of(folder, *args):
    """The patch id of `git diff <args>` in the checkout, as the review's read takes it ("" for no change)."""
    code, diff = localreview.git(folder, *localreview.DIFF, *args)
    return "" if code else localreview.patch_id(folder, diff)


def github_pr(repo, number):
    """The PR as GitHub has it now (its state, its head's sha and repo)."""
    return prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{int(number)}") or {}


def in_the_way(folder, head, local):
    """Held, naming the files whose change is not the one the review read."""
    code, diff = localreview.git(folder, *localreview.DIFF, head)
    found = {} if code else localreview.changed_lines(diff)
    read = local.get("lines") or {}
    names = sorted(name for name in set(found) | set(read) if found.get(name) != read.get(name))
    return Held("changes the review did not read are in " + (", ".join(names) if names else folder)
                + ": put them away or commit them yourself, or let the review read them", needs=True, tree=True)


def check_tree(record):
    """The checkout on the PR's branch at the head reviewed, its change the one the review read. Raises Held."""
    local, head, branch = record["local"], record["head"], record.get("branch") or ""
    folder = local.get("folder") or ""
    if devsession.branch_of(folder) != branch:
        raise Held(f"{folder} is not on the PR's branch {branch} any more", needs=True, tree=True)
    if git(folder, "rev-parse", "HEAD")[1] != head:
        raise Held(f"{folder} has commits since {head[:7]}, the head reviewed: push or undo them yourself", needs=True,
                   tree=True)
    if patch_of(folder, head) != local["patch"]:
        raise in_the_way(folder, head, local)


def check_github(repo, number, head, github):
    """The PR open on GitHub, its branch in the repo watched (not a fork's), where the review read it. Raises Held."""
    try:
        pull = github(repo, number)
    except RuntimeError as failure:
        raise Held(f"GitHub did not say where the branch is: {prwatch.one_line(failure, 200)}") from None
    there = pull.get("head") or {}
    if pull.get("state") != "open":
        raise Held(f"the PR is {pull.get('state') or 'not open'} on GitHub: there is nothing to push to")
    if str((there.get("repo") or {}).get("full_name") or "").lower() != repo["repo"].lower():
        raise Held("the PR's branch is in a fork: the push is yours", needs=True)
    if there.get("sha") != head:
        raise Held(MOVED_WHY)


def undo(folder, head):
    """The commit undone, its change staged again: the checkout as it was."""
    git(folder, "reset", "-q", "--soft", head)


def commit_and_push(config, repo, number, record, ids):
    """The one commit of exactly the change the review read, and its plain push; its sha. Raises Held."""
    local, head, branch = record["local"], record["head"], record.get("branch") or ""
    folder, patch = local["folder"], local["patch"]
    entries = settle.of(config["state_dir"], repo["name"], number)
    problems = {str(item.get("id")): item.get("problem") for item in record.get("findings") or []
                if isinstance(item, dict)}
    fixes = [(one, (entries.get(one) or {}).get("fix") or problems.get(one)) for one in ids]
    code, _, why = git(folder, "add", "-u")            # what the review read, unstaged parts too: nothing else
    if code or patch_of(folder, "--cached", head) != patch:
        raise Held(f"the staged change is not the one the review read{': ' + why if code else ''}", needs=True)
    key = (ticketkey.keys("branch", branch) or [""])[0]
    code, _, why = git(folder, "commit", "-q", "-m", fixpush.message(key, fixes))
    if code:
        raise Held(f"the commit failed: {why}", needs=True)
    sha = git(folder, "rev-parse", "HEAD")[1]
    if patch_of(folder, head, sha) != patch:
        undo(folder, head)
        raise Held("a commit hook changed the commit: it is not the change the review read (undone, the change staged)",
                   needs=True)
    url = git(folder, "remote", "get-url", "--push", "origin")[1]
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith(("/", "file://")):
        undo(folder, head)
        raise Held("push skipped: origin is not a local folder (test sandbox)")
    code, out, why = git(folder, "push", "--porcelain", "origin", f"HEAD:refs/heads/{branch}")
    if code:
        undo(folder, head)
        moved = any(word in f"{out}\n{why}" for word in MOVED)
        raise Held(MOVED_WHY if moved else f"the push failed: {why}", needs=not moved)
    return sha


def run(config, repo_name, number, now=None, github=github_pr):
    """`pushfixes.py <repo> <pr>`: (exit code, what to print)."""
    now, state_dir = now or prwatch.clock(), config["state_dir"]
    repo = next((entry for entry in config["repos"] if entry["name"] == repo_name), None)
    if not repo:
        return 1, f"{repo_name} #{number}: not a watched repo"
    if not fixpush.enabled(config):                   # the offer forgotten: on again, your session is told again
        fixpush.change(state_dir, repo_name, number, {"offered": None})
        return 1, f"{repo_name} #{number}: not pushed: {fixpush.ENABLE_OFF}, so the push is your user's"
    if not active(config, repo_name, number):
        return 1, (f"{repo_name} #{number}: not pushed: its Auto-fix or its Auto-push is off on its My PRs card, "
                   "so the push is your user's")
    record = selfreview.read(config, repo_name, number) or {}
    ids, why = settled(config, repo_name, number, record)
    if why:
        return 1, f"{repo_name} #{number}: not pushed: {why}"
    try:
        check_tree(record)
        check_github(repo, number, record["head"], github)
        sha = commit_and_push(config, repo, number, record, ids)
    except Held as held:
        fixpush.change(state_dir, repo_name, number, {"held": {
            "why": str(held), "needs": held.needs, "tree": held.tree, "patch": record["local"]["patch"],
            "head": record["head"], "at": fixpush.stamp(now)}})
        prwatch.log_action(state_dir, f"{repo_name} PR {number}: the review fixes {', '.join(ids)} not pushed: {held}")
        if held.needs:
            needsyou.announce(config, repo_name, number)
        return 1, f"{repo_name} #{number}: not pushed: {held}"
    fixpush.change(state_dir, repo_name, number, {"pushed": {"sha": sha, "ids": ids, "from": record["head"],
                                                             "at": fixpush.stamp(now)}, "held": None})
    prwatch.log_action(state_dir, f"{repo_name} PR {number}: pushed {sha[:7]} to {record.get('branch')}, the review "
                                  f"fixes {', '.join(ids)}: exactly the change its review read before the push")
    localreview.landed(config, repo, number, sha)     # the review moves to it now: its fixes done, no new pass
    return 0, f"{repo_name} #{number}: pushed {sha[:7]} to {record.get('branch')} · fixes {', '.join(ids)}"


def main():
    args = sys.argv[1:]
    if len(args) != 2 or not args[1].isdigit():
        sys.exit(__doc__)
    if os.environ.get("PR_WATCH_BACKGROUND"):
        sys.exit("pr-watch: the push is the session's on the PR's branch, not the review's")
    config = prwatch.load()
    code, said = run(config, prwatch.find_repo(config, args[0])["name"], int(args[1]))
    print(said)
    sys.exit(code)


if __name__ == "__main__":
    main()
