"""One skill's files, three-way (bin/skillsync.py): what each file becomes when yours and the release's differ, and a
skill's folder written whole or compared."""
import os
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from skills import skillfiles  # noqa: E402

digest, files = skillfiles.digest, skillfiles.files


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
