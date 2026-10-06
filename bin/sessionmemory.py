"""How much of this Mac's memory PR Watch's review sessions take: each running pass's peak, read at each turn of
the sessions (sample(), from background.settle(): a cycle's end and the review timer's minute; its tmux pane's process
and all under it, in one ps call), kept on its record as "peakMB" and written to sessions.log with its end
(sessionhistory.ended()); per_review(): a queue's average of its last LAST passes, for the question before a worker
past 4 (dashboard/workerask.py). Never raises: a memory that cannot be read must not stop a turn.
"""
import os
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import reviewqueues  # noqa: E402
import sessionhistory  # noqa: E402

LAST = 10                                              # per_review(): the average of this many passes at most,
LEAST = 3                                              # and none with fewer: "not known yet"


def resident():
    """{pid: (its parent's pid, its memory in KB)} of every process, in one ps call; {} when ps fails."""
    shown = prwatch.outside(["ps", "-A", "-o", "pid=,ppid=,rss="], timeout=10)
    found = {}
    for line in shown.stdout.splitlines() if shown.returncode == 0 else ():
        words = line.split()
        if len(words) == 3 and all(word.isdigit() for word in words):
            found[int(words[0])] = (int(words[1]), int(words[2]))
    return found


def tree_kb(table, pid):
    """The memory of `pid` and every process under it, in KB."""
    children = {}
    for child, (parent, _) in table.items():
        children.setdefault(parent, []).append(child)
    total, todo, seen = 0, [pid], set()
    while todo:
        at = todo.pop()
        if at in seen or at not in table:
            continue
        seen.add(at)
        total += table[at][1]
        todo += children.get(at, [])
    return total


def sample(sessions):
    """Raises each running pass's "peakMB" in `sessions` ({tmux name: record}, under its lock: background.settle())
    to what its session takes now. Its window's process: rogue.windows(), read only while a pass runs."""
    running = {name: record for name, record in sessions.items()
               if isinstance(record, dict) and not record.get("passEndedAt")}
    if not running:
        return
    import rogue                                       # here, not at the top: it imports background, which imports us
    try:
        panes = rogue.windows() or {}
    except (OSError, subprocess.SubprocessError):      # a tmux call that hangs past its 30 s: the next turn reads it
        return
    table = resident() if panes else {}
    for name, record in running.items():
        pid = (panes.get(name) or {}).get("pid")
        megabytes = round(tree_kb(table, pid) / 1024) if pid else 0
        if megabytes > (record.get("peakMB") or 0):
            record["peakMB"] = megabytes


def per_review(config, queue):
    """{"mb": the average peak of the queue's last LAST passes that ended with one, "reviews": how many}, or None with
    fewer than LEAST. A pass counts once: a session reopened later has its pass's id."""
    passes = sessionhistory.each_once(row for row in sessionhistory.book(config)
                                      if row.get("kind") in reviewqueues.KINDS[queue])
    peaks = [row["peakMB"] for row in passes
             if isinstance(row.get("peakMB"), (int, float)) and not isinstance(row.get("peakMB"), bool)][-LAST:]
    return {"mb": round(sum(peaks) / len(peaks)), "reviews": len(peaks)} if len(peaks) >= LEAST else None
