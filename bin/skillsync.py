#!/usr/bin/env python3
"""pr-watch's skills as you use them: a writable copy of each in <state_dir>/skills/<name>, linked from
~/.claude/skills/<name>, so an edit made by you or by any Claude session lands outside the app and stays.
<state_dir>/skills-base/<name> keeps the release's files that copy came from: the merge base.

An install (install.sh --skills, the setup's Extras) and every update sync each installed skill with the release
(the copy of pr-watch that runs this code), file by file:
    no edit of yours                     the release's file
    an edit the release took in already  the release's file; yours kept in skill-edits/ (bin/skilltaken.py)
    no change in the release             yours
    both changed                         git merge-file; a clean merge is written
    both changed the same lines          yours stays active, the release's goes next to it as <file>.new, said once
                                         in the Errors panel and asked of the session that made the edit (a clash:
                                         bin/skillclash.py, which also finds edited scripts that no longer parse)
A file the release adds comes in; one it removes goes only when you had not edited it. Nothing is ever written into
the release's folder (in the app: the app itself).

An older install linked ~/.claude/skills/<name> into the app or the checkout: its next sync copies the skill out,
with the edits made through that link (an app's: the files not as its skills.sha256 says).

A skill a release adds that you already had as a folder of your own (except KEPT) is moved to ~/.claude/skill-backups/ and the
release's copy installed in its place. An OPTIONAL skill (ticket-workflow) is installed only when asked for (install(extras=...)); asking is the consent,
so a folder of your own of that name is moved aside without --force-skills, and the files of it the release lacks
(TEAM.md, DEV-ENVIRONMENT.md) are carried into the copy. An update never installs or adopts it.
A skill pr-watch no longer ships (RETIRED) is left as it is: never installed,
merged, backed up or removed; it goes when you delete it. Each sync also closes the channels an older pr-watch opened
(bin/skills/channelsgone.py).

<state_dir>/skills/.pr-watch holds the folder of the copy of pr-watch that synced last: the skills' helpers
(config.sh, refs.sh) find pr-watch's scripts through it.
"""
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from skills.api import channelsgone  # noqa: E402
import prwatch  # noqa: E402
import skillclash  # noqa: E402
from skills.api import skillold  # noqa: E402
import skilltaken  # noqa: E402
from skills.api import skillfiles as _skillfiles  # noqa: E402
base_dir, copy_dir, digest, files, home, link_path, names = _skillfiles.base_dir, _skillfiles.copy_dir, _skillfiles.digest, _skillfiles.files, _skillfiles.home, _skillfiles.link_path, _skillfiles.names

POINTER = ".pr-watch"                                    # <state_dir>/skills/.pr-watch: the pr-watch folder
RETIRED = {"open-channel"}                               # no longer shipped: its copy stays yours until you delete it
KEPT = {"write-ticket"}                                  # a folder of your own of this name stays yours and is used:
                                                         # never moved, even with --force-skills
OPTIONAL = {"ticket-workflow"}                           # installed only when asked (the setup's Extras); then synced
                                                         # like the others. An update never installs or adopts it.


def state(config, name, sources=()):
    """How ~/.claude/skills/<name> stands: "copy" (a link to its copy in the state folder), "old" (a link into a
    copy of pr-watch: this one, or one of `sources`, e.g. the app an update replaced), "missing", "link" (a link
    elsewhere), "broken" (a link to a missing .../skills/<name>, e.g. the old state folder, while the copy exists) or
    "folder" (a real folder: a skill of your own)."""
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
    if not os.path.exists(target) and real.endswith(os.sep + os.path.join("skills", name)) \
            and os.path.isdir(copy_dir(config, name)):
        return "broken"
    return "link"


def kept(config, name):
    """True for a skill in KEPT that is yours: a folder, or a link to a folder of your own (not one of the copies
    this module made). Used in place of the release's, never touched."""
    return name in KEPT and os.path.isdir(link_path(name)) and state(config, name) in ("folder", "link")


def kept_step(name):
    return f"skill {name}: yours, kept and used in place of pr-watch's"


def installed(config, sources=()):
    """{name: state} of the skills in this copy of pr-watch, in the ones it replaced (`sources`: a skill the release
    dropped may still be linked into the old app) and of those installed from an earlier one."""
    found = names(prwatch.REPO_DIR).union(*(names(folder) for folder in sources))
    if os.path.isdir(copy_dir(config)):
        found |= {name for name in os.listdir(copy_dir(config)) if not name.startswith(".")}
    return {name: state(config, name, sources) for name in sorted(found - RETIRED)}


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
    if how == "old" and skillold.checkout(folder):                # edits made through the link sit in its working tree
        theirs = skillold.committed(folder, name, work)
        ours, base = files(os.path.join(folder, "skills", name)), {rel: (digest(p), p) for rel, p in theirs.items()}
    elif how == "old":
        ours, base = files(os.path.join(folder, "skills", name)), skillold.old_base(folder, name)
    elif how == "copy" or os.path.isdir(copy):
        ours = files(copy)
        base = {rel: (digest(path), path) for rel, path in files(base_dir(config, name)).items()}
    else:
        ours, base = {}, {}
    ours = skilltaken.take(config, name, ours, theirs)      # an edit the release took in already: the release's
    result, conflicts, kept = resolve(ours, base, theirs)
    changed = not same_tree(copy, result)
    if changed:
        write_tree(copy, result)
    if theirs:
        write_tree(base_dir(config, name), {rel: ("copy", path) for rel, path in theirs.items()})
    else:
        shutil.rmtree(base_dir(config, name), ignore_errors=True)
    if not result:                                       # the release removed it and nothing of yours is left
        shutil.rmtree(copy, ignore_errors=True)
    if how == "old" and skillold.checkout(folder):                # now in the copy: the checkout's own files as committed
        subprocess.run(["git", "-C", folder, "checkout", "-q", "HEAD", "--", f"skills/{name}"], capture_output=True,
                       timeout=60)
    if how != "copy" or not result:
        target = link_path(name)
        if os.path.islink(target):
            os.remove(target)
        if result:
            os.makedirs(os.path.dirname(target), exist_ok=True)
            os.symlink(copy, target)
    skillclash.found(config, name, list(result), kept)  # each clash said once, and asked of who made the edit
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


def install_one(config, name, force, dry, optional=False):
    """One skill of install(): its steps (a skill of your own that is left alone, would be installed, or installed
    and synced). `optional`: asked for by name, so a folder of your own is moved aside and its other files carried."""
    how = state(config, name)
    target = link_path(name)
    if kept(config, name):
        return [kept_step(name)]
    if how == "folder" and not (force or optional):
        return [f"skill {name}: {target} is a real folder, left alone (use --force-skills to replace it)"]
    if dry:
        return [f"skill {name}: would install a copy in {copy_dir(config, name)}, linked"]
    steps, yours = [], None
    if how == "folder":
        yours = move_aside(name)
        steps.append(f"skill {name}: old folder moved to {yours}")
        how = "missing"
    elif how == "link":
        yours = os.path.realpath(target)               # a folder of your own, linked: its other files come along too
        os.remove(target)
    step, _ = sync_one(config, name, how)
    if yours and optional:
        carry(yours, copy_dir(config, name))
    return steps + [step or f"skill {name}: up to date"]


def install(config, force=False, dry=False, extras=(), only=None):
    """install.sh --skills: every skill of this copy of pr-watch installed (a copy, linked), the ones installed
    before synced; an OPTIONAL skill only when named in `extras`; `only`: just those skills. A real folder of that name is yours: left alone, or
    with force moved to ~/.claude/skill-backups/ first. Returns the steps."""
    wanted = names(prwatch.REPO_DIR) - RETIRED - (OPTIONAL - set(extras))
    wanted = wanted & set(only) if only else wanted
    steps = [step for name in sorted(wanted)
             for step in install_one(config, name, force, dry, optional=name in OPTIONAL)]
    if not dry:
        point(config)
        steps += channelsgone.close(config)
    return steps


def carry(moved, folder):
    """The files of the folder moved aside (`moved`) that the release's copy lacks (your TEAM.md and the like), copied
    into the installed copy `folder`: it is yours, so an update keeps it."""
    for rel, path in files(moved).items():
        target = os.path.join(folder, rel)
        if not os.path.exists(target):
            os.makedirs(os.path.dirname(target), exist_ok=True)
            shutil.copy2(path, target)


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
    ours = {name for name, how in found.items() if how in ("copy", "old", "broken")}
    if not ours:
        return channelsgone.close(config) or ["skills unchanged"]
    for name, how in found.items():
        if how == "broken":
            os.remove(link_path(name))
            os.symlink(copy_dir(config, name), link_path(name))     # the copy is there: only the link was stale
            step, _ = sync_one(config, name, "copy")
            step = step or f"skill {name}: link re-pointed to {copy_dir(config, name)}"
        elif how in ("copy", "old"):
            step, _ = sync_one(config, name, how, source=linked_into(name, sources) if how == "old" else None)
        elif name in OPTIONAL:
            continue                                     # only when asked for, never from an update
        elif how == "missing" and name in added and not os.path.isdir(copy_dir(config, name)):
            step, _ = sync_one(config, name, how)        # new in this release
        elif name in added and kept(config, name):
            step = kept_step(name)                       # new in this release, yours before it: used in its place
        elif how == "folder" and name in added and not os.path.isdir(copy_dir(config, name)):
            step = adopt(config, name)                   # new in this release, yours before it
        else:
            continue
        if step:
            steps.append(step)
    point(config)
    steps += channelsgone.close(config)
    return steps or ["skills unchanged"]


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
