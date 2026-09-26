#!/usr/bin/env python3
"""The reference repos (config "reference_repos": local git folders, e.g. an architecture repo or a shared library),
read at their latest main: fetched first, then read from origin/<default branch>, never from the folder's own files.
Nothing here pulls, checks out, resets or writes a file there: a fetch moves only origin/<default branch>, never the
work tree, the index, HEAD, a local branch, another remote branch, origin/HEAD, a tag or FETCH_HEAD. The person may
have their own work in those folders.

Usage:
    refs.py sync [--json]            git fetch every repo's default branch at once (each call to origin 60 s at
                                     most) and record, in <state_dir>/refs.json, when, and the commit
                                     origin/<default branch> is at: "the commit read". A failed fetch is recorded with its message; the last good one
                                     stays the commit read. Exit 1 when one failed
    refs.py status [--json]          per repo: the last fetch, the commit read, the last failure (no network)
    refs.py ls <repo> [<dir>]        a folder's names at the commit read ("/" after a folder)
    refs.py show <repo> <path>       one file at the commit read
    refs.py grep [<option>...] <pattern> [<repo>] [-- <path>...]
                                     git grep at the commit read, in one repo or all: "<repo>:<path>:<line>:<text>".
                                     Options (-i, -w, -l, -E, -C 2, -e <pattern> ...) go before the pattern.
                                     Exit 1: no match
    refs.py permalink <repo> <path> [<line>|<from>-<to>]
                                     the web link to that file (or folder) at the commit read, on github.com or an
                                     Enterprise host (from origin's URL), for a comment or an answer

<repo> is the folder's name as status prints it (its last part, or more of its path when two folders share it:
team1/platform) or its path. The default branch is origin's HEAD, else main, else master.
A read notes on stderr when the repo was never fetched here, its last sync failed, or is over an hour old.

Environment: PR_WATCH_LOCAL_REMOTES_ONLY=1 fetches only from a remote that is a local folder (the test sandbox);
PR_WATCH_NOW fixes the clock and PR_WATCH_FETCH_TIMEOUT the 60 s (tests).
"""
import fcntl
import json
import os
import re
import signal
import subprocess
import sys
import urllib.parse
from concurrent.futures import ThreadPoolExecutor
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

STATE_FILE = "refs.json"
SOURCE = "reference repos"                             # in the Errors panel
FETCH_TIMEOUT = int(os.environ.get("PR_WATCH_FETCH_TIMEOUT") or 60)
OLD = timedelta(hours=1)                                # a read notes a last fetch older than this
# origin's default branch, asked of origin: the branch its HEAD names, and whether it has main or master
ASK_HEAD = ("ls-remote", "--symref", "origin", "HEAD", "refs/heads/main", "refs/heads/master")
# only the default branch, into refs/remotes/origin/<it> (the refspec is added): never another branch (a big library
# has many, a shallow folder would take their history), a local branch (--refmap= ignores the folder's own
# remote.origin.fetch, which may name one), a tag, a submodule or FETCH_HEAD (the person may merge theirs)
FETCH = ("fetch", "--quiet", "--no-tags", "--no-recurse-submodules", "--refmap=", "--no-write-fetch-head", "origin")
GH_HELPER = ("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential")
LINES = re.compile(r"(\d+)(?:-L?(\d+))?")
# grep options whose value may be the next word (-A 3); -e takes the pattern the same way
VALUED = ("-A", "-B", "-C", "-m", "--after-context", "--before-context", "--context", "--max-count", "--max-depth")


def git(folder, *args, timeout=30, codes=(0,)):
    """Runs git in one reference folder: (exit code, output bytes). No terminal and no password prompt, so it never
    waits for a person; after `timeout` s it is stopped with what it started (ssh, the https helper). Raises
    RuntimeError, in git's own words, on an exit code not in `codes`."""
    proc = subprocess.Popen(["git", "-C", folder, *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, env=dict(os.environ, GIT_TERMINAL_PROMPT="0"),
                            start_new_session=True)
    try:
        out, err = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.communicate()
        raise RuntimeError(f"no answer in {timeout} s") from None
    if proc.returncode not in codes:
        raise RuntimeError(said(err.decode(errors="replace")) or "git failed")
    return proc.returncode, out


def text(folder, *args):
    return git(folder, *args)[1].decode(errors="replace").strip()


def has(folder, commit):
    """True when this commit (a sha or a ref) is in the folder."""
    return git(folder, "rev-parse", "--verify", "--quiet", commit + "^{commit}", codes=(0, 1))[0] == 0


def said(message):
    """git's message in plain words: its first line, without "fatal: " or "error: ", a long quoted path or URL cut
    in its middle so the reason after it stays."""
    for line in message.splitlines():
        line = re.sub(r"^(fatal|error): ", "", line.strip())
        line = re.sub(r"'([^']{16})[^']{25,}([^']{40})'", r"'\1…\2'", line)
        if line:
            return line[:200]
    return ""


# ---------- which repos, and what the last syncs recorded ----------

def folders(config):
    """{folder: its name}, each configured folder once: the same folder written twice (or through a link) would fetch
    into the same refs at the same time."""
    paths, seen = [], set()
    for path in config["reference_repos"]:
        if os.path.realpath(path) not in seen:
            seen.add(os.path.realpath(path))
            paths.append(os.path.normpath(path))
    return {path: name_of(path, paths) for path in paths}


def name_of(path, paths):
    """The folder's last part, or as many of its last parts as tell it from the others: team1/platform and
    team2/platform."""
    last = lambda folder, size: "/".join(folder.split("/")[-size:])   # noqa: E731
    for size in range(1, path.count("/") + 1):
        if not any(other != path and last(other, size) == last(path, size) for other in paths):
            return last(path, size)
    return path


def blank(path, name):
    return {"name": name, "path": path, "branch": None, "sha": None, "fetchedAt": None, "error": None,
            "failedAt": None}


def state_path(config):
    return os.path.join(config["state_dir"], STATE_FILE)


def saved(config):
    """{folder: record} as the last syncs left them."""
    try:
        with open(state_path(config)) as source:
            data = json.load(source)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def status(config):
    """One record per configured repo, as the last sync left it: {name, path, branch, sha (the commit read),
    fetchedAt (the last good fetch), error, failedAt (the last failed one)}. Reads no git and no network."""
    known = saved(config)
    return [{**blank(path, name), **known.get(path, {}), "name": name} for path, name in folders(config).items()]


def find(config, key):
    """(folder, name) of a configured repo, by its name or its path."""
    repos = folders(config)
    for path, name in repos.items():
        if key == name or os.path.normpath(os.path.expanduser(key)) == path:
            return path, name
    known = ", ".join(repos.values()) or "none (Settings → Reference repos)"
    raise RuntimeError(f"no reference repo {key}; known: {known}")


# ---------- sync ----------

def readable(path):
    """Raises when this folder cannot be read: not there, or not the top of a git repo (a folder inside another repo
    would read that repo)."""
    if not os.path.isdir(path):
        raise RuntimeError("folder not found")
    try:
        inside = text(path, "rev-parse", "--show-prefix")
    except RuntimeError:
        raise RuntimeError("not a git repository") from None
    if inside:
        raise RuntimeError(f"not the top of a git repository (it is {inside.rstrip('/')} inside one)")


def fetchable(path):
    """origin's URL; raises when there is none, or (the test sandbox) when it is not a local folder."""
    url = text(path, "remote", "get-url", "origin")      # where the fetch really goes (insteadOf applied)
    if os.environ.get("PR_WATCH_LOCAL_REMOTES_ONLY") == "1" and not url.startswith(("/", "file://")):
        raise RuntimeError("fetch skipped: origin is not a local folder (test sandbox)")
    return url


def ask_origin(path, url, *args):
    """git that talks to origin (ASK_HEAD, FETCH): its output. An https remote that finds no login is tried once more
    with gh as the credential helper, as the updater does. Raises "fetch failed: <why>"."""
    try:
        return git(path, *args, timeout=FETCH_TIMEOUT)[1]
    except RuntimeError as failure:
        if not url.startswith("https://"):
            raise RuntimeError(f"fetch failed: {failure}") from None
    try:
        return git(path, *GH_HELPER, *args, timeout=FETCH_TIMEOUT)[1]
    except RuntimeError as failure:
        raise RuntimeError(f"fetch failed: {failure}") from None


def origins_default(listed):
    """The default branch in origin's answer to ASK_HEAD: the branch its HEAD names, else main, else master. Asked of
    origin each time: a folder keeps the origin/HEAD it was cloned with (origin may have moved to another since) or
    has none (made with git init + remote add)."""
    head, names = None, set()
    for row in listed.decode(errors="replace").splitlines():   # "ref: refs/heads/<b>\tHEAD", then "<sha>\t<ref>"s
        value, _, name = row.partition("\t")
        if name == "HEAD" and value.startswith("ref: refs/heads/"):
            head = value[len("ref: refs/heads/"):]
        names.add(name)
    if head:
        return head
    for branch in ("main", "master"):
        if f"refs/heads/{branch}" in names:
            return branch
    raise RuntimeError("default branch unknown: origin has no HEAD, main or master")


def default_branch(path, recorded=None):
    """The branch the last sync recorded, else origin/HEAD's branch, else main, else master: the first one origin has
    here."""
    try:
        wanted = [text(path, "symbolic-ref", "--quiet", "refs/remotes/origin/HEAD")[len("refs/remotes/origin/"):]]
    except RuntimeError:                                   # a clone made without it, or a bare repo
        wanted = []
    for branch in ([recorded] if recorded else []) + wanted + ["main", "master"]:
        if has(path, f"refs/remotes/origin/{branch}"):
            return branch
    raise RuntimeError("origin has no main or master branch here")


def tip(path, branch):
    return text(path, "rev-parse", "--verify", f"refs/remotes/origin/{branch}^{{commit}}")


def sync_one(path, name, before):
    """Fetches one repo and returns its new record; its "error" says what went wrong, in words to show as they are.
    A failed fetch keeps the last good one as the commit read; a repo never fetched here reads what origin/<default
    branch> already has, if anything. A folder that cannot be read has no commit read."""
    now = prwatch.clock().strftime(prwatch.STAMP)
    try:
        readable(path)
    except (RuntimeError, OSError) as failure:
        return dict(blank(path, name), error=str(failure)[:200], failedAt=now)
    record = {**blank(path, name), **before, "name": name}
    try:
        url = fetchable(path)
        branch = origins_default(ask_origin(path, url, *ASK_HEAD))
        ask_origin(path, url, *FETCH, f"+refs/heads/{branch}:refs/remotes/origin/{branch}")
        return dict(record, branch=branch, sha=tip(path, branch), fetchedAt=now, error=None, failedAt=None)
    except (RuntimeError, OSError) as failure:
        record.update(error=str(failure)[:200], failedAt=now)
    if not record["sha"]:
        try:
            branch = default_branch(path)
            record.update(branch=branch, sha=tip(path, branch))
        except (RuntimeError, OSError):
            pass
    return record


def sync(config):
    """Fetches every reference repo at once, records the results in <state_dir>/refs.json and returns them (as
    status does). One sync at a time: a review pass and the dashboard's Fetch now wait for each other. A failed
    fetch also goes to errors.log (the dashboard's Errors panel), marked recovered once a fetch works again."""
    repos = folders(config)
    if not repos:
        return []
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(state_path(config) + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        known = saved(config)
        with ThreadPoolExecutor(max_workers=min(8, len(repos))) as pool:
            records = list(pool.map(lambda path: sync_one(path, repos[path], known.get(path, {})), repos))
        for record in records:                          # the Errors panel: each failure, and when it works again
            if record["error"]:                         # no commit to read at all is worse than an old one
                meanwhile = "Reviews read its last good fetch." if record["sha"] else "Reviews cannot read it."
                prwatch.report(SOURCE, "warning" if record["sha"] else "error",
                               f"{record['name']}: {record['error']}", detail=record["path"],
                               fix_hint=f"{meanwhile} Check the folder and its access to origin, then ⚙ Settings → "
                                        "Reference repos → Fetch now.", state_dir=config["state_dir"],
                               repo=record["name"], recovers=True)
            elif (known.get(record["path"]) or {}).get("error"):
                prwatch.recovered(SOURCE, f"{record['name']}: {known[record['path']]['error']}",
                                  state_dir=config["state_dir"], repo=record["name"])
        known.update({record["path"]: record for record in records})
        prwatch.write_json(state_path(config), known)
    return records


# ---------- reading at the commit read ----------

def commit_read(config, path, name):
    """(record, commit): the commit the last sync recorded, else what origin/<default branch> has here now. Raises
    when the folder cannot be read."""
    record = {**blank(path, name), **saved(config).get(path, {}), "name": name}
    try:
        readable(path)
    except RuntimeError as failure:
        raise RuntimeError(f"{name}: {failure}") from None
    if record["sha"] and has(path, record["sha"]):
        return record, record["sha"]
    try:
        record["branch"] = default_branch(path, record["branch"])
    except RuntimeError:
        raise RuntimeError(f"{name}: nothing fetched here yet; run refs.py sync") from None
    return record, tip(path, record["branch"])


def as_of(record):
    """"as of 2026-09-23 10:01 UTC" (its last good fetch), for what is read after a failed fetch."""
    stamp = record["fetchedAt"]
    return f"as of {stamp.replace('T', ' ')[:16]} UTC" if stamp else "as the folder has it (never fetched here)"


def ago(stamp, now):
    """"just now", "40 s ago", "5 min ago", "3 h ago", "2 d ago" (as the dashboard says it)."""
    seconds = max(0, int((now - prwatch.parse_stamp(stamp)).total_seconds()))
    if seconds < 10:
        return "just now"
    if seconds < 60:
        return f"{seconds} s ago"
    if seconds < 3600:
        return f"{round(seconds / 60)} min ago"
    return f"{round(seconds / 3600)} h ago" if seconds < 86400 else f"{round(seconds / 86400)} d ago"


def note(record, commit, now):
    """A line for stderr when what is read may not be the latest main, else None."""
    reading = f"reading {record['branch']} at {commit[:7]}"
    if record["error"]:
        return f"note: {record['name']}: {record['error']}; {reading} {as_of(record)}"
    if not record["fetchedAt"]:
        return f"note: {record['name']}: never fetched here; {reading} as the folder has it (refs.py sync fetches it)"
    if now - prwatch.parse_stamp(record["fetchedAt"]) > OLD:
        return f"note: {record['name']}: fetched {ago(record['fetchedAt'], now)}; refs.py sync reads the latest main"
    return None


def reading(config, key):
    """(folder, record, commit) of one repo, with the note on stderr when it is due."""
    path, name = find(config, key)
    record, commit = commit_read(config, path, name)
    warning = note(record, commit, prwatch.clock())
    if warning:
        print(warning, file=sys.stderr)
    return path, record, commit


def show(config, key, target):
    path, _, commit = reading(config, key)
    sys.stdout.buffer.write(git(path, "show", f"{commit}:{target.strip('/')}")[1])


def ls(config, key, folder=""):
    path, _, commit = reading(config, key)
    tree = f"{commit}:{folder.strip('/')}" if folder.strip("/") else commit
    for entry in git(path, "ls-tree", "-z", tree)[1].decode(errors="replace").split("\0"):
        if entry:
            info, name = entry.split("\t", 1)
            print(name + ("/" if info.split()[1] == "tree" else ""))


def grep(config, args):
    """git grep at the commit read, in one repo or all. Returns True when something matched."""
    paths = []
    if "--" in args:
        args, paths = args[:args.index("--")], args[args.index("--") + 1:]
    options, patterns = [], []
    while args and args[0].startswith("-"):
        option = args.pop(0)
        if option in ("-e", *VALUED) and args:
            (patterns if option == "-e" else options).extend([option, args.pop(0)])
        else:
            options.append(option)
    if not patterns and args:
        patterns = ["-e", args.pop(0)]
    if not patterns or len(args) > 1:
        raise RuntimeError("grep [<option>...] <pattern> [<repo>] [-- <path>...]")
    matched = False
    for key in args or list(folders(config)):
        try:
            path, record, commit = reading(config, key)
        except RuntimeError as failure:
            if args:
                raise
            print(f"refs.py: {failure}", file=sys.stderr)   # one repo that cannot be read: search the others
            continue
        code, out = git(path, "grep", "-n", "-I", *options, *patterns, commit, "--", *paths, codes=(0, 1))
        for line in out.decode(errors="replace").splitlines():   # "<commit>:<path>:<line>:<text>" -> "<repo>:..."
            print(record["name"] + line[len(commit):] if line.startswith(commit + ":") else line)
        matched = matched or code == 0
    return matched


def web_url(remote):
    """https://<host>/<owner>/<repo> for a GitHub remote URL (https, ssh or user@host:owner/repo), else None."""
    url = remote.strip()
    found = re.match(r"^(?:https?|ssh|git)://(?:[^@/]+@)?([^/:]+)(?::\d+)?/([^/]+/[^/]+?)(?:\.git)?/?$", url) \
        or re.match(r"^(?:[^@/]+@)?([^/:]+):(?!/)([^/]+/[^/]+?)(?:\.git)?/?$", url)
    return f"https://{found.group(1)}/{found.group(2)}" if found else None


def permalink(config, key, target, lines=None):
    """The web link to one file or folder at the commit read (a line or a range of lines on a file)."""
    path, record, commit = reading(config, key)
    remote = git(path, "config", "--get", "remote.origin.url", codes=(0, 1))[1].decode().strip()   # as written
    base = web_url(remote)
    if not base:
        raise RuntimeError(f"{record['name']}: origin ({remote or 'none'}) is not a GitHub URL")
    target = target.strip("/")
    kind = text(path, "cat-file", "-t", f"{commit}:{target}") if target else "tree"
    url = f"{base}/{'tree' if kind == 'tree' else 'blob'}/{commit}/{urllib.parse.quote(target)}"
    if lines:
        found = LINES.fullmatch(str(lines).lstrip("L"))
        if not found:
            raise RuntimeError(f"not a line or a range of lines: {lines}")
        url += f"#L{found.group(1)}" + (f"-L{found.group(2)}" if found.group(2) else "")
    return url


# ---------- the command ----------

def line(record, now):
    """"fetched 5 min ago · main at abc1234", as the dashboard's Settings says it."""
    at = f"{record['branch']} at {record['sha'][:7]}" if record["sha"] else ""
    if record["error"]:
        return record["error"] + (f" · reading {at} {as_of(record)}" if at else "")
    if not record["fetchedAt"]:
        return "not fetched yet"
    return f"fetched {ago(record['fetchedAt'], now)} · {at}"


def report(action, records):
    """sync: "<repo>: main at abc1234", or why its fetch failed; status: the Settings line and the folder."""
    if not records:
        print("no reference repos (Settings → Reference repos, or reference_repos in config.json)")
    now = prwatch.clock()
    for record in records:
        if action == "sync" and not record["error"]:
            print(f"{record['name']}: {record['branch']} at {record['sha'][:7]}")
        else:
            print(f"{record['name']}: {line(record, now)}" + (f"  ({record['path']})" if action == "status" else ""))


def main():
    args = sys.argv[1:]
    if not args or args[0] in ("-h", "--help"):
        sys.exit(__doc__)
    action, rest = args[0], args[1:]
    config = prwatch.load()
    try:
        if action in ("sync", "status"):
            records = sync(config) if action == "sync" else status(config)
            if "--json" in rest:
                print(json.dumps({"repos": records}, indent=1))
            else:
                report(action, records)
            sys.exit(1 if action == "sync" and any(record["error"] for record in records) else 0)
        elif action == "show" and len(rest) == 2:
            show(config, *rest)
        elif action == "ls" and len(rest) in (1, 2):
            ls(config, *rest)
        elif action == "grep":
            sys.exit(0 if grep(config, rest) else 1)
        elif action == "permalink" and len(rest) in (2, 3):
            print(permalink(config, *rest))
        else:
            sys.exit(__doc__)
    except RuntimeError as failure:
        sys.exit(f"refs.py: {failure}")


if __name__ == "__main__":
    main()
