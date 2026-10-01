#!/usr/bin/env python3
"""pr-watch's skills as you use them: a writable copy of each in <state_dir>/skills/<name>, linked from
~/.claude/skills/<name>, so an edit made by you or by any Claude session lands outside the app and stays.
<state_dir>/skills-base/<name> keeps the release's files that copy came from: the merge base.

An install (install.sh --skills, the setup's Extras) and every update sync each installed skill with the release
(the copy of pr-watch that runs this code), file by file:
    no edit of yours                     the release's file
    no change in the release             yours
    both changed                         git merge-file; a clean merge is written
    both changed the same lines          yours stays active, the release's goes next to it as <file>.new, said once
                                         in the Errors panel
A file the release adds comes in; one it removes goes only when you had not edited it. Nothing is ever written into
the release's folder (in the app: the app itself).

An older install linked ~/.claude/skills/<name> into the app or the checkout: its next sync copies the skill out,
with the edits made through that link (an app's: the files not as its skills.sha256 says).

A skill a release adds that you already had as a folder of your own (open-channel, made into pr-watch's from such a
folder) is moved to ~/.claude/skill-backups/ and the release's copy installed in its place; the open-channel
registry and its channels without a ticket move once from <tickets_dir>/_channels/ to <state_dir>/channels/.

<state_dir>/skills/.pr-watch holds the folder of the copy of pr-watch that synced last: the skills' helpers
(config.sh, refs.sh) find pr-watch's scripts through it.
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402

MANIFEST = "skills.sha256"                               # what an app shipped in skills/ (bin/build-app.sh)
POINTER = ".pr-watch"                                    # <state_dir>/skills/.pr-watch: the pr-watch folder
SKIP = {".DS_Store"}


def home():
    return os.path.expanduser("~")


def link_path(name):
    return os.path.join(home(), ".claude", "skills", name)


def copy_dir(config, name=""):
    return os.path.join(config["state_dir"], "skills", name) if name else os.path.join(config["state_dir"], "skills")


def base_dir(config, name):
    return os.path.join(config["state_dir"], "skills-base", name)


def names(folder):
    """The skills in a copy of pr-watch (its skills/ folder)."""
    skills = os.path.join(folder, "skills")
    return {name for name in os.listdir(skills) if os.path.isdir(os.path.join(skills, name))} \
        if os.path.isdir(skills) else set()


def digest(path):
    with open(path, "rb") as source:
        return hashlib.sha256(source.read()).hexdigest()


def files(folder):
    """{relative path: absolute path} of the files under `folder` (none when it is not there)."""
    found = {}
    for where, _, entries in os.walk(folder) if folder and os.path.isdir(folder) else ():
        for entry in entries:
            path = os.path.join(where, entry)
            if entry not in SKIP and os.path.isfile(path):
                found[os.path.relpath(path, folder)] = path
    return found


def state(config, name, sources=()):
    """How ~/.claude/skills/<name> stands: "copy" (a link to its copy in the state folder), "old" (a link into a
    copy of pr-watch: this one, or one of `sources`, e.g. the app an update replaced), "missing", "link" (a link
    elsewhere) or "folder" (a real folder: a skill of your own)."""
    target = link_path(name)
    if not os.path.lexists(target):
        return "missing"
    if not os.path.islink(target):
        return "folder"
    real = os.path.realpath(target)
    if real == os.path.realpath(copy_dir(config, name)):
        return "copy"
    for folder in (prwatch.REPO_DIR,) + tuple(sources):
        if real == os.path.realpath(os.path.join(folder, "skills", name)):
            return "old"
    return "link"


def installed(config, sources=()):
    """{name: state} of the skills in this copy of pr-watch, in the ones it replaced (`sources`: a skill the release
    dropped may still be linked into the old app) and of those installed from an earlier one."""
    found = names(prwatch.REPO_DIR).union(*(names(folder) for folder in sources))
    if os.path.isdir(copy_dir(config)):
        found |= {name for name in os.listdir(copy_dir(config)) if not name.startswith(".")}
    return {name: state(config, name, sources) for name in sorted(found)}


def old_base(folder, name):
    """The merge base of a skill linked into an older app, from that app's own files: {rel: (sha256, path or None)}.
    Its skills.sha256 says what it shipped (an edited file has only its hash then); an app from before that file
    has only its times: a file changed after its VERSION file was written is an edit, its base unknown."""
    here = files(os.path.join(folder, "skills", name))
    try:
        with open(os.path.join(folder, MANIFEST)) as source:
            shipped = dict(reversed(line.rstrip("\n").split("  ", 1)) for line in source if "  " in line)
    except OSError:
        shipped = None
    if shipped is None:
        try:
            since = os.stat(os.path.join(folder, "VERSION")).st_mtime + 2
        except OSError:
            since = None
        return {rel: ("?", None) if since and os.stat(path).st_mtime > since else (digest(path), path)
                for rel, path in here.items()}
    base, prefix = {}, f"skills/{name}/"
    for rel, sha in shipped.items():
        if rel.startswith(prefix):
            path = here.get(rel[len(prefix):])
            base[rel[len(prefix):]] = (sha, path if path and digest(path) == sha else None)
    return base


def checkout(folder):
    return os.path.exists(os.path.join(folder, ".git"))


def committed(folder, name, work):
    """A checkout's skill as its HEAD has it (the release it runs), written into `work`: {rel: path}. Its working
    tree may hold edits made through an older install's link."""
    listing = subprocess.run(["git", "-C", folder, "ls-tree", "-r", "HEAD", "--", f"skills/{name}"],
                             capture_output=True, text=True, timeout=60, check=True)
    found = {}
    for line in listing.stdout.splitlines():
        meta, _, path = line.partition("\t")
        shown = subprocess.run(["git", "-C", folder, "show", f"HEAD:{path}"], capture_output=True, timeout=60,
                               check=True)
        rel = path[len(f"skills/{name}/"):]
        found[rel] = os.path.join(work, rel)
        os.makedirs(os.path.dirname(found[rel]), exist_ok=True)
        with open(found[rel], "wb") as out:
            out.write(shown.stdout)
        os.chmod(found[rel], 0o755 if meta.split()[0] == "100755" else 0o644)
    return found


def merge(ours, base, theirs):
    """git merge-file of three files: the merged bytes, or None on a conflict (or when git cannot merge them)."""
    with tempfile.TemporaryDirectory() as work:
        mine = os.path.join(work, "ours")
        shutil.copyfile(ours, mine)
        try:
            done = subprocess.run(["git", "merge-file", "-q", mine, base, theirs], capture_output=True, timeout=60)
        except (OSError, subprocess.SubprocessError):
            return None
        if done.returncode != 0:
            return None
        with open(mine, "rb") as source:
            return source.read()


def resolve(ours, base, theirs):
    """One skill's files, three-way. ours, theirs: {rel: path}; base: {rel: (sha256, path or None)}. Returns
    ({rel: ("copy", path) or ("bytes", data, path its mode comes from)}, [conflicting rel], [rel edited and kept]).
    A <rel>.new from an earlier sync stays until you delete it: a new conflict writes it again; it goes once your
    file is the release's, or gone."""
    result, conflicts, kept = {}, [], []
    news = {rel for rel in ours if rel.endswith(".new") and (rel[:-4] in theirs or rel[:-4] in base)}
    for rel in sorted((set(ours) - news) | set(base) | set(theirs)):
        o, t = ours.get(rel), theirs.get(rel)
        oh, th = o and digest(o), t and digest(t)
        bh, bp = base.get(rel, (None, None))
        if oh == th:                                     # the same (or gone in both)
            if o:
                result[rel] = ("copy", t)
        elif oh == bh:                                   # no edit of yours: the release's
            if t:
                result[rel] = ("copy", t)
        elif th == bh:                                   # the release did not change it: yours
            if o:
                result[rel] = ("copy", o)
                kept.append(rel)
        else:                                            # both changed it
            merged = merge(o, bp, t) if o and t and bp else None
            if merged is not None:
                result[rel] = ("bytes", merged, t)
                kept.append(rel)
            else:
                if o:
                    result[rel] = ("copy", o)
                    kept.append(rel)
                if t:
                    result[rel + ".new"] = ("copy", t)
                    conflicts.append(rel)
    for rel in news - set(result):
        stem, theirs_now = ours.get(rel[:-4]), theirs.get(rel[:-4])
        if stem and not (theirs_now and digest(stem) == digest(theirs_now)):
            result[rel] = ("copy", ours[rel])
    return result, conflicts, kept


def write_tree(folder, entries):
    """Writes {rel: entry} into a new folder next to `folder`, then swaps it in (a session never reads half a
    skill)."""
    parent = os.path.dirname(folder)
    os.makedirs(parent, exist_ok=True)
    fresh = tempfile.mkdtemp(prefix=f".{os.path.basename(folder)}-", dir=parent)
    try:
        for rel, (kind, what, *mode) in entries.items():
            path = os.path.join(fresh, rel)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            if kind == "copy":
                shutil.copy2(what, path)
            else:
                with open(path, "wb") as out:
                    out.write(what)
                shutil.copymode(mode[0], path)            # a merged helper stays runnable
        os.chmod(fresh, 0o755)
        if os.path.isdir(folder):
            old = folder + ".old"
            shutil.rmtree(old, ignore_errors=True)
            os.rename(folder, old)
            os.rename(fresh, folder)
            shutil.rmtree(old, ignore_errors=True)
        else:
            os.rename(fresh, folder)
    except BaseException:
        shutil.rmtree(fresh, ignore_errors=True)
        raise


def same_tree(folder, entries):
    have = files(folder)
    if set(have) != set(entries):
        return False
    for rel, (kind, what, *_) in entries.items():
        if kind == "copy" and digest(what) != digest(have[rel]):
            return False
        if kind == "bytes":
            with open(have[rel], "rb") as source:
                if source.read() != what:
                    return False
    return True


def sync_one(config, name, how, source=None):
    """Syncs the skill `name` with this release. how: its state(); source: the older copy of pr-watch it is linked
    into ("old"). Returns (step or None, [conflicting rel])."""
    with tempfile.TemporaryDirectory() as work:
        return sync_in(config, name, how, source, work)


def sync_in(config, name, how, source, work):
    theirs = files(os.path.join(prwatch.REPO_DIR, "skills", name))
    copy = copy_dir(config, name)
    folder = source or prwatch.REPO_DIR
    if how == "old" and checkout(folder):                # edits made through the link sit in its working tree
        theirs = committed(folder, name, work)
        ours, base = files(os.path.join(folder, "skills", name)), {rel: (digest(p), p) for rel, p in theirs.items()}
    elif how == "old":
        ours, base = files(os.path.join(folder, "skills", name)), old_base(folder, name)
    elif how == "copy" or os.path.isdir(copy):
        ours = files(copy)
        base = {rel: (digest(path), path) for rel, path in files(base_dir(config, name)).items()}
    else:
        ours, base = {}, {}
    result, conflicts, kept = resolve(ours, base, theirs)
    changed = not same_tree(copy, result)
    before_new = {rel: digest(path) for rel, path in ours.items() if rel.endswith(".new")}
    if changed:
        write_tree(copy, result)
    if theirs:
        write_tree(base_dir(config, name), {rel: ("copy", path) for rel, path in theirs.items()})
    else:
        shutil.rmtree(base_dir(config, name), ignore_errors=True)
    if not result:                                       # the release removed it and nothing of yours is left
        shutil.rmtree(copy, ignore_errors=True)
    if how == "old" and checkout(folder):                # now in the copy: the checkout's own files as committed
        subprocess.run(["git", "-C", folder, "checkout", "-q", "HEAD", "--", f"skills/{name}"], capture_output=True,
                       timeout=60)
    if how != "copy" or not result:
        target = link_path(name)
        if os.path.islink(target):
            os.remove(target)
        if result:
            os.makedirs(os.path.dirname(target), exist_ok=True)
            os.symlink(copy, target)
    fresh = [rel for rel in conflicts if before_new.get(rel + ".new") != digest(theirs[rel])]
    for rel in fresh:
        path = os.path.join(copy, rel)
        prwatch.report("updates", "warning", f"Skill {name}: kept both versions of {rel}",
                       detail=f"yours (active): {path}\nthe release's: {path}.new", state_dir=config["state_dir"],
                       fix_hint="Yours stays active. Compare it with the .new file, take what you want from it, "
                                "then delete the .new file.")
    if not result:
        return f"skill {name} removed (pr-watch no longer has it)", []
    edits = f", your edits kept ({len(kept)} file{'s' if len(kept) > 1 else ''})" if kept else ""
    if conflicts:
        both = ", ".join(f"{rel}.new" for rel in conflicts)
        step = f"skill {name}: your edits kept; the release's version next to them as {both}"
    elif how == "old":
        step = f"skill {name}: copied out of pr-watch{edits}"
    elif how in ("missing", "link") and not ours:
        step = f"skill {name} installed"
    elif changed:
        step = f"skill {name} updated{edits}"
    else:
        step = None
    return step, conflicts


def point(config):
    """<state_dir>/skills/.pr-watch: this copy of pr-watch, for the skills' helpers."""
    os.makedirs(copy_dir(config), exist_ok=True)
    path = os.path.join(copy_dir(config), POINTER)
    try:
        with open(path) as source:
            if source.read().strip() == prwatch.REPO_DIR:
                return
    except OSError:
        pass
    with open(path + ".tmp", "w") as out:
        out.write(prwatch.REPO_DIR + "\n")
    os.replace(path + ".tmp", path)


def install(config, force=False, dry=False):
    """install.sh --skills: every skill of this copy of pr-watch installed (a copy, linked), the ones installed
    before synced. A real folder of that name is yours: left alone, or with force moved to
    ~/.claude/skill-backups/ first. Returns the steps."""
    steps = []
    for name in sorted(names(prwatch.REPO_DIR)):
        how = state(config, name)
        target = link_path(name)
        if how == "folder" and not force:
            steps.append(f"skill {name}: {target} is a real folder, left alone (use --force-skills to replace it)")
            continue
        if dry:
            steps.append(f"skill {name}: would install a copy in {copy_dir(config, name)}, linked")
            continue
        if how == "folder":
            steps.append(f"skill {name}: old folder moved to {move_aside(name)}")
            how = "missing"
        if how == "link":
            os.remove(target)
        step, _ = sync_one(config, name, how)
        steps.append(step or f"skill {name}: up to date")
    if not dry:
        point(config)
        steps += [step for step in [move_channels(config)] if step]
    return steps


def move_aside(name):
    """~/.claude/skills/<name>, a real folder, moved to ~/.claude/skill-backups/<name>-<time>: returns where."""
    backups = os.path.join(home(), ".claude", "skill-backups")              # outside skills/: no duplicate skill
    os.makedirs(backups, exist_ok=True)
    moved = os.path.join(backups, f"{name}-{prwatch.clock().strftime('%Y%m%d%H%M%S')}")
    os.rename(link_path(name), moved)
    return moved


def adopt(config, name):
    """A skill the release adds that you had as a folder of your own, from before pr-watch shipped it (the release's
    text was made from it): the folder moved aside, nothing of it lost, and the release's copy installed in its
    place, named in the Errors panel. Returns the step."""
    moved = move_aside(name)
    sync_one(config, name, "missing")
    prwatch.report("updates", "info", f"Skill {name} now comes with pr-watch",
                   detail=f"your own folder before it: {moved}\nyour copy now: {copy_dir(config, name)}",
                   state_dir=config["state_dir"],
                   fix_hint="Your copy is the release's. Anything of your old folder you still want: copy it into "
                            "your copy; edits there stay through updates.")
    return f"skill {name}: now pr-watch's, your folder moved to {moved}"


def update(config, sources=(), added=()):
    """After an update: every installed skill synced with the new release, the ones linked into an older copy of
    pr-watch (sources: e.g. the app it replaced) copied out; a skill the release adds (`added`) is installed when
    others are. Returns the steps; "skills unchanged" when there was nothing to do."""
    steps = []
    found = installed(config, sources)
    ours = {name for name, how in found.items() if how in ("copy", "old")}
    if not ours:
        return ["skills unchanged"]
    for name, how in found.items():
        if how in ("copy", "old"):
            step, _ = sync_one(config, name, how, source=linked_into(name, sources) if how == "old" else None)
        elif how == "missing" and name in added and not os.path.isdir(copy_dir(config, name)):
            step, _ = sync_one(config, name, how)        # new in this release
        elif how == "folder" and name in added and not os.path.isdir(copy_dir(config, name)):
            step = adopt(config, name)                   # new in this release, yours before it
        else:
            continue
        if step:
            steps.append(step)
    point(config)
    steps += [step for step in [move_channels(config)] if step]
    return steps or ["skills unchanged"]


CHANNELS = "open-channel"                                 # the skill whose registry and files move_channels() moves


def registry_rows(path):
    """[(name, file)] of a channel registry (a markdown table), the header and its rule left out."""
    rows = []
    try:
        with open(path, errors="replace") as source:
            for line in source:
                cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
                if line.lstrip().startswith("|") and len(cells) >= 2 and cells[0] and cells[0] != "name" \
                        and not set(cells[0]) <= set("-: "):
                    rows.append((cells[0], cells[1]))
    except OSError:
        pass
    return rows


def move_channels(config):
    """The open-channel skill's registry and its channels without a ticket, from <tickets_dir>/_channels/ (where
    the skill kept them before it came with pr-watch) to <state_dir>/channels/, once: the files, then the rows (their
    paths, relative to <tickets_dir>, made absolute); the old folder goes when it is empty. A file of a name already
    in the new folder stays in the old one, and so does a row whose name the new registry has for another file.
    Returns the step, or None when there was nothing to move."""
    if not os.path.isdir(copy_dir(config, CHANNELS)) or not config.get("tickets_dir"):
        return None
    old = os.path.join(config["tickets_dir"], "_channels")
    new = os.path.join(config["state_dir"], "channels")
    if not os.path.isdir(old) or os.path.realpath(old) == os.path.realpath(new):
        return None
    try:
        os.makedirs(new, exist_ok=True)
        moved = []
        for entry in sorted(os.listdir(old)):
            path = os.path.join(old, entry)
            if entry != "REGISTRY.md" and entry not in SKIP and os.path.isfile(path) \
                    and not os.path.exists(os.path.join(new, entry)):
                shutil.move(path, os.path.join(new, entry))
                moved.append(entry)
        registry, old_registry = os.path.join(new, "REGISTRY.md"), os.path.join(old, "REGISTRY.md")
        have = dict(registry_rows(registry))
        rows, taken = [], []
        for name, rel in registry_rows(old_registry):
            path = os.path.join(config["tickets_dir"], os.path.expanduser(rel))
            here = os.path.join(new, os.path.basename(rel))
            if os.path.dirname(os.path.normpath(rel)) == "_channels" and not os.path.exists(path) \
                    and os.path.exists(here):                # moved, now or by an earlier run
                path = here
            if name not in have:
                rows.append(f"| {name} | {path} |\n")
                have[name] = path
            elif have[name] != path:
                taken.append(f"| {name} | {path} |\n")
        if rows or not os.path.exists(registry):
            with open(registry, "a+") as out:
                out.seek(0)
                text = out.read()
                out.write(("| name | file |\n|---|---|\n" if not text else "\n" if not text.endswith("\n") else "")
                          + "".join(rows))
        dropped = os.path.isfile(old_registry)
        if taken:                                         # kept where it was, its paths made absolute
            dropped = False
            with open(old_registry + ".tmp", "w") as out:
                out.write("| name | file |\n|---|---|\n" + "".join(taken))
            os.replace(old_registry + ".tmp", old_registry)
        for entry in ("REGISTRY.md" if dropped else None, *SKIP):
            if entry and os.path.isfile(os.path.join(old, entry)):
                os.remove(os.path.join(old, entry))
        left = sorted(os.listdir(old))
        if not left:
            os.rmdir(old)
    except OSError as failure:
        prwatch.report("updates", "warning", "The channels could not be moved to pr-watch's folder",
                       detail=f"{old} → {new}: {failure}", state_dir=config["state_dir"],
                       fix_hint="The next update or Install tries again.")
        return f"channels not moved: {prwatch.one_line(str(failure), 120)}"
    if not (moved or rows or dropped):                    # said when they moved; nothing new since
        return None
    return f"channels moved to {new}" + (f"; still in {old}: {', '.join(left)}" if left else "")


def linked_into(name, sources):
    """The copy of pr-watch the old link of `name` points into: the replaced app (its files are what was in use:
    the link's own path now shows the new app), else this one."""
    real = os.path.realpath(link_path(name))
    for folder in sources:
        if real == os.path.realpath(os.path.join(folder, "skills", name)):
            return folder
    if real == os.path.realpath(os.path.join(prwatch.REPO_DIR, "skills", name)):
        for folder in sources:                            # the app swapped in at the same path: the old one's
            if os.path.isdir(os.path.join(folder, "skills", name)):
                return folder
    return prwatch.REPO_DIR


def edited(config):
    """{name: [rel]} of the installed skills' files that are not as the release they came from: yours, kept on
    updates; and [(name, rel)] of the files kept in two versions (a <rel>.new next to them)."""
    found, both = {}, []
    for name, how in installed(config).items():
        if how != "copy":
            continue
        ours, base = files(copy_dir(config, name)), files(base_dir(config, name))
        for rel, path in sorted(ours.items()):
            if rel.endswith(".new") and rel[:-4] in ours:
                both.append((name, rel[:-4]))
            elif rel not in base or digest(path) != digest(base[rel]):
                found.setdefault(name, []).append(rel)
        for rel in sorted(set(base) - set(ours)):
            found.setdefault(name, []).append(rel + " (deleted)")
    return found, both
