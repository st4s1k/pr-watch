"""A git checkout's own skill files you edited, which an update is about to replace: only a fast-forward is ever done,
so local changes to tracked files make it refuse; changes to skill files are the exception. The ones the release
changes are kept in <state_dir>/skill-edits/<time>/ and undone first; the others stay as they are. (The skills Claude
uses are the copies in the state folder, bin/skillsync.py: edits there stay across updates.)"""
from __future__ import annotations

import os
import shutil
import sys
from datetime import datetime
from typing import List

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from updates.checkout import git  # noqa: E402


def keep_skill_edits(host: Host, config: dict, folder: str, files: List[str], revert: bool = False) -> List[str]:
    """Keeps the edited skill files `files` (paths under <folder>, "skills/<name>/...") that an update is about to
    replace in <state_dir>/skill-edits/<time>/<name>/..., says so in the Errors panel and in one notification
    (the host's rule: not shut down, Notifications on, in the working hours), and with revert=True undoes them in this
    checkout, so the fast-forward can go on. Returns the steps: one line, or none when nothing was edited. Raises
    OSError when a copy fails; then nothing was reverted."""
    if not files:
        return []
    kept = os.path.join(config["state_dir"], "skill-edits", datetime.now().strftime("%Y%m%d-%H%M%S"))
    copied = []
    try:
        for rel in files:
            source = os.path.join(folder, rel)
            if os.path.isfile(source):                 # an edit that deleted the file has nothing to keep
                target = os.path.join(kept, os.path.relpath(rel, "skills"))
                os.makedirs(os.path.dirname(target), exist_ok=True)
                shutil.copy2(source, target)
                copied.append(rel)
    except OSError:
        shutil.rmtree(kept, ignore_errors=True)         # no half-kept folder
        raise
    if revert:
        git("checkout", "HEAD", "--", *files)            # the index too: a staged edit also goes
    names = sorted({rel.split("/")[1] for rel in files})
    which = f"skill{'s' if len(names) > 1 else ''} {', '.join(names)}"
    where = f"kept in {kept}" if copied else "nothing to keep: you had deleted the files"
    host.report("updates", "warning", f"The update replaced your edits to the {which}; {where}",
                detail="\n".join(files), state_dir=config["state_dir"],
                fix_hint="Copy back what you still need. These were edits to the checkout's own files; the skills "
                         "Claude uses are the copies in the state folder (skills/), and edits there stay across "
                         "updates.")
    host.notify(config, f"The update replaced your edits to the {which}; {where}.", group="pr-watch-skill-edits")
    return [f"your edits to the {which} {where}"]
