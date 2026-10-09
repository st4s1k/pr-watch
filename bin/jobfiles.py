"""What a running job uses, and keeping it through an update (bin/update.py).

A job is a background session (bin/background.py) while its pass runs (a review, a private review, a short pass)
and a review pass run by hand (its status loop, bin/review-status.py). Job files
are what a job runs or reads: JOB_PATHS (the scripts, the skills, the hooks a session is given, the LaunchAgent);
the rest of a release is the app's: APP_PATHS (the app, the dashboard's pages, the docs). An update that changes no
job file installs also while jobs run: the dashboard reads the sessions again from their own files. One that
changes job files waits while a job runs, or, pressed, installs and keeps the version the jobs started on.

Each background session calls pr-watch's scripts through a link of its own (link()):
<state_dir>/jobs/<its Claude Code session id>/<the app's or the checkout's folder name>, to the copy installed when
it started. An update that installs while jobs run copies the old version into <state_dir>/app-old/<version>/ first
and points the running sessions' links at it (keep()); a session that starts later gets a link to the new one.
prune(), at each turn of the sessions, takes away the links of the sessions that are gone, then the kept copies no
link points at.
"""
import hashlib
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
import shortpass  # noqa: E402

JOB_PATHS = ("bin/", "skills/", "launchd/")
APP_PATHS = ("dashboard/", "presets/", "app/", "docs/", "tests/", ".github/", ".gitignore", "ARCHITECTURE.md",
             "CHANGELOG.md", "CLAUDE.md", "DECISIONS.md", "README.md", "WORK.md", "Install PR Watch.command",
             "config.example.json", "install.sh", "uninstall.sh", "support.json",
             "VERSION", "UPSTREAM", "skills.sha256")       # the last three: written into the app by bin/build-app.sh
WORDS = {"jobs": "review machinery (bin/, skills/)", "app": "app"}   # what a release changes, as the dialog says it
JOBS, KEPT = "jobs", "app-old"                         # in the state folder: the sessions' links, the kept versions
SETTLE = 600                                           # a link this young is never pruned: its session may be starting
SKIP = (".DS_Store", "__pycache__", ".git")


def group(path):
    """"jobs" or "app" for a path of a release (relative, "/" between folders); None for one neither list names."""
    found = [name for name, paths in (("jobs", JOB_PATHS), ("app", APP_PATHS))
             if any(path == known or known.endswith("/") and path.startswith(known) for known in paths)]
    return found[0] if len(found) == 1 else None


def groups(paths):
    """What the changed `paths` touch, ["jobs", "app"] or part of it; a path no list names counts as a job's."""
    touched = {group(path) or "jobs" for path in paths}
    return [name for name in WORDS if name in touched]


def hashes(root):
    """{relative path: SHA-256} of the files under a copy of pr-watch."""
    found = {}
    for folder, folders, files in os.walk(root):
        folders[:] = [name for name in folders if name not in SKIP]
        for name in files:
            if name in SKIP:
                continue
            path = os.path.join(folder, name)
            with open(path, "rb") as source:
                found[os.path.relpath(path, root).replace(os.sep, "/")] = hashlib.sha256(source.read()).hexdigest()
    return found


def changed(old_root, new_root):
    """The paths that differ between two copies of pr-watch (changed, added or gone), sorted."""
    old, new = hashes(old_root), hashes(new_root)
    return sorted(path for path in old.keys() | new.keys() if old.get(path) != new.get(path))


# ---------- the jobs that run ----------

def running(config):
    """The jobs that run now, each {"pr": "api #212" (None: a review run by hand), "kind": "review" | "private review"
    | a short pass's ("conflict pass", "failing-check pass") | "recheck" (a pass typed into a session whose own pass is over, or a reopened one)
    | "review run by hand", "step": "step 4/6 Find" (a review's, once it has one) or None, "stop": [repo, PR] (a pass
    Stop can stop) or None, "kept": its scripts go through a link (keep() keeps them)}."""
    import background                                 # here: it imports the sessions' modules
    records = {**background.load(background.home(config, "reopened.json"), {}),
               **background.load(background.home(config, "sessions.json"), {})}
    by_id = {str(record.get("session")): record for record in records.values() if isinstance(record, dict)}
    jobs, counted, unlinked = [], set(), 0
    for name, record in background.load(background.home(config, "sessions.json"), {}).items():
        if not isinstance(record, dict) or record.get("passEndedAt") or not record.get("repo"):
            continue
        kind = shortpass.noun(record) or ("private review" if record.get("private") else "review")
        shown = background.progress(config, record.get("name") or name) if kind == "review" else None
        linked = os.path.lexists(home(config, str(record.get("session"))))
        jobs.append(job(record, kind, f"step {shown['step']}/{shown['of']} {shown['name']}" if shown and shown["step"]
                        else None, [record["repo"], record["pr"]], linked))
        counted.add(str(record.get("session")))
        unlinked += kind == "review" and not linked
    loops = review_loops(prwatch.outside(["ps", "-Ao", "args="], timeout=20).stdout,
                         os.environ.get("PR_WATCH_REVIEW_PATTERN"))
    inside = home(config) + os.sep
    for loop in loops:                                # a pass through a session's link that sessions.json does not run
        session = loop.split(inside, 1)[1].split(os.sep, 1)[0] if inside in loop else None
        if session and session not in counted:
            counted.add(session)
            jobs.append(job(by_id.get(session) or {}, "recheck", None, None, True))
    if sum(inside not in loop for loop in loops) > unlinked:   # a pass of a session from before links: not by hand
        jobs.append({"pr": None, "kind": "review run by hand", "step": None, "stop": None, "kept": False})
    return jobs


def job(record, kind, step, stop, kept):
    """A job of a session's `record` (sessions.json's or reopened.json's; {} when not found: "by hand")."""
    return {"pr": f"{record['repo']} #{record['pr']}" if record.get("repo") else None,
            "kind": kind if record.get("repo") else "review run by hand", "step": step, "stop": stop, "kept": kept}


def stop(config, jobs):
    """Update's "stop": each pass Stop can stop is stopped as its Stop does (bin/background.py end()); returns the
    jobs that go on (a review run by hand)."""
    import background
    for one in jobs:
        if one["stop"]:
            background.end(config, one["stop"][0], int(one["stop"][1]), by="Update")
    return [one for one in jobs if not one["stop"]]


def review_loops(listing, pattern=None):
    """The review status loops in a `ps -o args=` listing: Python running bin/review-status.py. Never a process
    that only names the script: a background session's claude and the tmux server that started it carry their
    prompt, which does, and tmux stays up all day (its timer session), so an update would wait forever.
    With `pattern`: the processes whose command, its program without its folder, starts with it."""
    found = []
    for line in listing.splitlines():
        program, _, rest = line.strip().partition(" ")
        name = os.path.basename(program)
        if pattern:
            if f"{name} {rest}".startswith(pattern):
                found.append(line)
        elif name.lower().startswith("python") and "/bin/review-status.py" in rest:
            found.append(line)
    return found


def named(job):
    """A job in a sentence: "the review of api #212", "a review run by hand"."""
    return f"the {job['kind']} of {job['pr']}" if job["pr"] else f"a {job['kind']}"


def why(jobs):
    """Why a release that changes job files does not install now."""
    names = [named(job) for job in jobs]
    listed = names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]
    return f"it changes the review machinery while {listed} {'runs' if len(names) == 1 else 'run'}"


def row(job):
    """A job as the Update dialog lists it: "api #212 · step 4/6 Find"; one whose files are not kept (a review run by
    hand) says it goes on with the new ones."""
    return f"{job['pr'] or 'by hand'} · {job['step'] or job['kind']}" + ("" if job["kept"] else " · goes on with the new files")


# ---------- the sessions' links, and the versions kept for them ----------

def home(config, *parts):
    return os.path.join(config["state_dir"], JOBS, *parts)


def point(path, target):
    """The link `path` to `target`, replaced in one step (a session may call through it right then)."""
    spare = path + ".new"
    if os.path.lexists(spare):
        os.remove(spare)
    os.symlink(target, spare)
    os.replace(spare, path)


def scripts(here):
    """pr-watch's scripts a review session runs, in `here` (link()'s bin): watch-prs.py, review-status.py, refs.py and
    jarentry.py (jar())."""
    return [os.path.join(here, name) for name in ("watch-prs.py", "review-status.py", "refs.py")] + [jar(here)]


def jar(here):
    """jarentry.py in `here`: a review reads a file inside a dependency jar in the local Maven folder with it."""
    return os.path.join(here, "jarentry.py")


def ctl(here):
    """pr-watch-ctl.sh in `here`: a review session reports a PR Watch problem it notices with its report."""
    return os.path.join(here, "pr-watch-ctl.sh")


def ctl_tools(here, spelled, word=""):
    """The allowed-list rules for `ctl(here) <word> …`, the path as `spelled` (bin/background.py) gives it: a review
    only its "report"; PR Watch's own sessions on code (bin/devhands.py) every command, no word, whatever your
    settings or a Claude Code version say."""
    return [f"Bash({start} {word} *)" if word else f"Bash({start} *)" for start in spelled(ctl(here))]


def installed():
    """(the folder a session's link points at: the app, or the checkout, and the pr-watch folder's part in it)."""
    return (prwatch.APP, prwatch.APP_PART) if prwatch.APP else (prwatch.REPO_DIR, "")


def link(config, session):
    """The bin folder a session started (or reopened) now calls pr-watch's scripts in: through its link, to the copy
    installed now."""
    top, inside = installed()
    os.makedirs(home(config, session), exist_ok=True)
    path = home(config, session, os.path.basename(top))
    point(path, top)
    return os.path.join(path, inside, "bin") if inside else os.path.join(path, "bin")


def links(config):
    """{link path: what it points at} of every session's link."""
    found = {}
    for session in sorted(os.listdir(home(config))) if os.path.isdir(home(config)) else []:
        folder = home(config, session)
        for name in os.listdir(folder) if os.path.isdir(folder) else []:
            path = os.path.join(folder, name)
            if os.path.islink(path) and not name.endswith(".new"):
                found[path] = os.readlink(path)
    return found


def keep(config, version):
    """Before an update installs while jobs run: a copy of the installed version in <state_dir>/app-old/<version>/,
    and the links that point at the installed one pointed at that copy. Returns the copy's path."""
    top, _ = installed()
    copy = os.path.join(config["state_dir"], KEPT, version, os.path.basename(top))
    if not os.path.isdir(copy):
        shutil.rmtree(copy + ".part", ignore_errors=True)
        shutil.copytree(top, copy + ".part", symlinks=True, ignore=shutil.ignore_patterns(*SKIP))
        os.rename(copy + ".part", copy)
    for path, target in links(config).items():
        if os.path.realpath(target) == os.path.realpath(top):
            point(path, copy)
    return copy


def prune(config, records, now):
    """The links of the sessions not in `records` (sessions.json's and reopened.json's), older than SETTLE at `now`
    (a datetime), removed; then each kept version no link points at, older than SETTLE too."""
    sessions = {record.get("session") for record in records if isinstance(record, dict)}
    for path in links(config):
        folder = os.path.dirname(path)
        if os.path.basename(folder) not in sessions and now.timestamp() - os.lstat(path).st_mtime > SETTLE:
            os.remove(path)
            shutil.rmtree(folder, ignore_errors=True)
    kept = os.path.join(config["state_dir"], KEPT)
    used = {os.path.realpath(target) for target in links(config).values()}
    for version in os.listdir(kept) if os.path.isdir(kept) else []:
        root = os.path.realpath(os.path.join(kept, version))
        young = now.timestamp() - os.lstat(root).st_mtime <= SETTLE   # keep() may be making it right now
        if not young and not any(target == root or target.startswith(root + os.sep) for target in used):
            shutil.rmtree(os.path.join(kept, version), ignore_errors=True)
