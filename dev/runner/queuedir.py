#!/usr/bin/python3
"""queuedir.py: the queue as a folder of item files, one file per item (the maintainer, 2026-10-21: "queue as a
folder, ok"): dev/queue/<lane>/<name>.item, a finished one in dev/queue/done/<lane>/. The folder is the worktree of a
branch of its own, `queue` (no shared history with main, ignored by main: dev/.gitignore), so adding an item moves
main never: no release re-cuts or stops. One file per item: a push that lost rebases and goes again, no clash.

  queuedir.py ensure                          the worktree there; made from origin's `queue`, else a new empty branch
  queuedir.py sync                            files written by hand committed ("queue: added by hand: <names>"), the
                                              branch pulled and pushed
  queuedir.py done <lane> <name> <sha>        the item's file to done/<lane>/ with its line (tools: "Done: <sha>")
  queuedir.py remove <lane> <name> <word>     the file deleted; <word> (parked, dropped) starts the commit's line
  queuedir.py replace <lane> <name> <file>    the file's whole text replaced by <file>'s (a part built)

<name> is the file's name, with .item or not, or the item's title (its start). Every change is one commit on
`queue` pushed at once: 3 tries, each failure a line in queue.log."""
import contextlib
import datetime
import fcntl
import os
import re
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402
import queuefile  # noqa: E402
import records  # noqa: E402

BRANCH = "queue"
ROOT = os.path.join(paths.ROOT, BRANCH)             # the worktree: dev/queue
LANES = ("app", "bugs", "tools", "tests")
TRIES = 3                                           # a push that lost: pulled and pushed again this many times
DONE_WORD = {"tools": "Done"}                       # the line a finished item gets; the other lanes: "Shipped"


_held = False                                       # this process holds the lock already


@contextlib.contextmanager
def locked():
    """One change of the folder at a time on this Mac: the runner's sync and an agent's queue-add.py share the git index
    (a lock file in state/; a change inside another keeps the one lock)."""
    global _held
    if _held:
        yield
        return
    with open(paths.state("queue-folder.lock"), "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        _held = True
        try:
            yield
        finally:
            _held = False


def git(*args, folder=None):
    """git in <folder> (the queue worktree by default). Never in a folder that is no worktree of its own: git would go on
    in the clone around it and commit its files on main."""
    if folder is None and not os.path.exists(os.path.join(ROOT, ".git")):
        return subprocess.CompletedProcess(args, 1, "", f"{ROOT} is no git worktree")
    return subprocess.run(["git", "-C", folder or ROOT, *args], capture_output=True, text=True, stdin=subprocess.DEVNULL)


def say(line):
    """One line in queue.log, as the runners write theirs."""
    with open(paths.QUEUE_LOG, "a") as f:
        f.write(f"{datetime.datetime.now():%Y-%m-%d %H:%M} queue folder: {line}\n")


def slug(title):
    return records.slug(title) or "item"


def title_of(text):
    """An item file's bold title, one that runs onto its next line read whole; '' when it never closes."""
    m = re.match(queuefile.BOLD, " ".join(re.sub(r"^(- |\d+\. )", "", text.strip()).split()))
    return m.group(1) if m else ""


def make_branch():
    """The `queue` branch, new and empty: one commit on the empty tree, pushed. False when git said no."""
    tree = subprocess.run(["git", "-C", paths.REPO, "hash-object", "-t", "tree", "-w", "--stdin"], input="",
                          capture_output=True, text=True).stdout.strip()      # the empty tree
    made = subprocess.run(["git", "-C", paths.REPO, "commit-tree", tree, "-m", "queue: the item files"],
                          capture_output=True, text=True)
    if made.returncode:
        say(f"no new branch: {made.stderr.strip()}")
        return False
    return git("branch", BRANCH, made.stdout.strip(), folder=paths.REPO).returncode == 0


def ensure():
    """The worktree dev/queue on branch `queue`: there, or made from origin's branch, or from a new one pushed to
    origin. True when the folder works."""
    if os.path.exists(os.path.join(ROOT, ".git")):
        return True
    git("fetch", "-q", "origin", BRANCH, folder=paths.REPO)
    local = git("rev-parse", "-q", "--verify", f"refs/heads/{BRANCH}", folder=paths.REPO).returncode == 0
    remote = git("rev-parse", "-q", "--verify", f"refs/remotes/origin/{BRANCH}", folder=paths.REPO).returncode == 0
    if not local and remote:
        git("branch", "--track", BRANCH, f"origin/{BRANCH}", folder=paths.REPO)
    elif not local and not make_branch():
        return False
    os.makedirs(os.path.dirname(ROOT), exist_ok=True)
    aside = ROOT + ".before"                         # files written by hand before the worktree was there: put back after
    if os.path.isdir(ROOT):
        os.rename(ROOT, aside)
    added = git("worktree", "add", "-q", ROOT, BRANCH, folder=paths.REPO)
    if os.path.isdir(aside):
        if added.returncode:
            shutil.rmtree(ROOT, ignore_errors=True)
            os.rename(aside, ROOT)
        else:
            shutil.copytree(aside, ROOT, dirs_exist_ok=True)
            shutil.rmtree(aside)
    if added.returncode:
        say(f"no worktree at {ROOT}: {added.stderr.strip()}")
        return False
    if not remote:
        pushed = git("push", "-q", "-u", "origin", BRANCH)
        if pushed.returncode:
            say(f"the new branch was not pushed (offline?): {pushed.stderr.strip()}")
    return True


def folder(lane):
    return os.path.join(ROOT, lane)


def items_in(where):
    """[(name, text)] of the .item files of folder <where>, by name; name is the file's name without .item."""
    try:
        names = sorted(n for n in os.listdir(where) if n.endswith(".item") and not n.startswith("."))
    except OSError:
        return []
    return [(n[:-5], open(os.path.join(where, n)).read()) for n in names]


def items(lane):
    return items_in(folder(lane))


def find(lane, start):
    """The name of the lane's item whose file name is <start> (with .item or not), else whose whole title is it (its full
    stop or not), else whose title starts so; None."""
    start = re.sub(r"\.item$", "", start)
    found = items(lane)
    want = start.rstrip(".")
    for same in (lambda n, t: n == start, lambda n, t: title_of(t).rstrip(".") == want,
                 lambda n, t: title_of(t).rstrip(".").startswith(want)):    # the file's name, the whole title, a start
        for name, text in found:
            if same(name, text):
                return name
    return None


def write_whole(path, text):
    """<text> in <path> in one step: a reader (the runner's pass) never sees half of it."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = os.path.join(os.path.dirname(path), "." + os.path.basename(path) + ".tmp")
    with open(tmp, "w") as f:
        f.write(text.strip() + "\n")
    os.replace(tmp, path)


def add(lane, name, text):
    """<text> in a new file <name>.item, or <name>-2, -3 … when taken; the name it got."""
    stem, n = name, 1
    while os.path.exists(path_of(lane, stem)):
        n += 1
        stem = f"{name}-{n}"
    write_whole(path_of(lane, stem), text)
    return stem


def path_of(lane, name):
    return os.path.join(folder(lane), name + ".item")


def remove(lane, name):
    """The file deleted (git rm when it is tracked)."""
    if git("rm", "-q", "-f", "--", os.path.join(lane, name + ".item")).returncode:
        os.remove(path_of(lane, name))


def done(lane, name, line):
    """The file moved to done/<lane>/ with <line> at its end."""
    where = os.path.join(ROOT, "done", lane)
    os.makedirs(where, exist_ok=True)
    with open(path_of(lane, name)) as f:
        text = f.read()
    remove(lane, name)
    stem, n = name, 1
    while os.path.exists(os.path.join(where, stem + ".item")):         # a finished record is never written over
        n += 1
        stem = f"{name}-{n}"
    write_whole(os.path.join(where, stem + ".item"), text.rstrip("\n") + "\n" + line)


def replace(lane, name, text):
    write_whole(path_of(lane, name), text)


def pull_push():
    """The branch rebased on origin's and pushed: 3 tries. True when it went; false (said) when not."""
    why = ""
    for _ in range(TRIES):
        pulled = git("pull", "-q", "--rebase", "origin", BRANCH)
        if pulled.returncode and "couldn't find remote ref" not in pulled.stderr:
            git("rebase", "--abort")
            why = pulled.stderr.strip()
            say(f"pull failed: {why}")
            continue
        pushed = git("push", "-q", "origin", f"HEAD:{BRANCH}")
        if pushed.returncode == 0:
            return True
        why = pushed.stderr.strip()
        say(f"push failed: {why}")
    return False


def save(message):
    """Everything changed in the folder committed as one commit, then pulled and pushed. True when it is on origin."""
    with locked():
        git("add", "-A")
        if git("diff", "--cached", "--quiet").returncode:
            made = git("commit", "-q", "-m", message)
            if made.returncode:
                say(f"commit failed: {made.stderr.strip() or made.stdout.strip()}")
                return False
        return pull_push()


def by_hand():
    """The names of the .item files changed or new in the folder (not yet committed)."""
    lines = git("status", "--porcelain", "-uall").stdout.splitlines()
    return [os.path.basename(l[3:]) for l in lines if l.endswith(".item")]


def sync():
    with locked():
        names = by_hand()
        return save(f"queue: added by hand: {', '.join(names)}") if names else pull_push()


def title_in(lane, name):
    return title_of(open(path_of(lane, name)).read()) or name


def run(args):
    if args[:1] == ["ensure"] and len(args) == 1:
        return ensure()
    if not ensure():
        return False
    if args[:1] == ["sync"] and len(args) == 1:
        return sync()
    if len(args) != 4 or args[1] not in LANES:
        sys.exit(__doc__)
    how, lane, start, last = args
    with locked():
        name = find(lane, start)
        if not name:
            sys.exit(f"queuedir.py {how}: no {lane} item {start!r}")
        title = title_in(lane, name)
        if how == "done":
            done(lane, name, f"{DONE_WORD.get(lane, 'Shipped')}: {last}")
            return save(f"done: {title} ({last})")
        if how == "remove":
            remove(lane, name)
            return save(f"{last}: {title}")
        if how == "replace":
            with open(last) as f:
                replace(lane, name, f.read())
            return save(f"part: {title}")
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(0 if run(sys.argv[1:]) else 1)
