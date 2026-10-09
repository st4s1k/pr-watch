"""conflict-start, the first step of a conflict pass (bin/conflicts.py): what the session needs, printed. Per
conflicting file the PR's change, main's change since the PR's base and the merge's conflict hunks
(bin/conflicthunks.py), read in pr-watch's own clone."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rebase  # noqa: E402
from conflicthunks import cut, hunks  # noqa: E402
from conflicts import FILE_NAME, record  # noqa: E402


def start_info(config, repo, number, own):
    """conflict-start: what the session needs, printed. 0, or 3 when nothing is in conflict any more."""
    now = record(config, repo["name"], number)
    files, main, head = now.get("files") or [], now.get("main"), now.get("head")
    if not files or not main or not head:
        print(f"PR {number} has no conflict with main now: stop with conflict-end --none.")
        return 3
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    rebase.AUTH.clear()
    rebase.AUTH.update(rebase.auth(where, repo))
    base = now.get("base") or rebase.git(where, "merge-base", main, head)[1]
    code, out, _ = rebase.git(where, "merge-tree", "--write-tree", "--no-messages", main, head, timeout=120)
    tree = out.splitlines()[0] if out else ""
    print(f"PR {number} of {repo['repo']}: head {head[:12]}, main {main[:12]}, the PR's base on main {base[:12]}.")
    print(f"In conflict: {', '.join(files)}." + (f" Merged into main since: {', '.join(now['after'])}."
                                                    if now.get("after") else ""))
    try:                                              # an older pass's file is never posted again
        os.remove(os.path.join(own, FILE_NAME))
    except OSError:
        pass
    print(f"Write the suggestions to: {os.path.join(own, FILE_NAME)}\n")
    for name in files:
        print(f"=== {name}\n--- the PR's change (git diff {base[:7]}..{head[:7]})")
        print(cut(rebase.git(where, "diff", "--no-color", f"{base}..{head}", "--", name, timeout=60)[1]) or "(none)")
        print(f"--- main's change since the PR's base (git diff {base[:7]}..{main[:7]})")
        print(cut(rebase.git(where, "diff", "--no-color", f"{base}..{main}", "--", name, timeout=60)[1]) or "(none)")
        merged = rebase.git(where, "show", f"{tree}:{name}", timeout=60)[1] if tree and code in (0, 1) else ""
        print("--- the merge's conflict hunks (line numbers of the merged file)")
        print(cut(hunks(merged)) or "(the file itself conflicts: deleted on one side, or added on both)")
        print()
    return 0
