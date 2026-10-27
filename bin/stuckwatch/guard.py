"""A check that no longer moves is ended by the watcher itself: when it has run PR_WATCH_STUCK_AFTER seconds awake
(10 min) while PR Watch is not paused, the guard saves where it is stuck (every thread's stack and the commands it
started) to <state_dir>/watcher-stuck-<time>.txt, writes one line to actions.log, notifies once and ends the process
and its commands. The lock goes with the process, and the next start of the tick checks again. A slow check that ends
inside the limit never meets it. The maintainer, 2026-10-27: "queue both, and the watcher hang"."""
import contextlib
import os
import signal
import subprocess
import sys
import threading
import traceback

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, log  # noqa: E402
from netpause import api as netpause  # noqa: E402

LIMIT = float(os.environ.get("PR_WATCH_STUCK_AFTER") or 600)   # s awake without a check ending
POLL = 5.0                                             # s between two looks at the clock
PREFIX = "watcher-stuck-"


def children(table, parent):
    """Every command below process `parent` in `table`, ps's lines "pid ppid etime command", as (pid, etime, command)."""
    rows = []
    for line in table.splitlines():
        parts = line.split(None, 3)
        if len(parts) == 4 and parts[1].isdigit() and parts[0].isdigit():
            rows.append((int(parts[0]), int(parts[1]), parts[2], parts[3]))
    found, wanted = [], {parent}
    while True:
        more = [row for row in rows if row[1] in wanted and row[0] not in wanted]
        if not more:
            return found
        found += [(pid, etime, command) for pid, _, etime, command in more]
        wanted |= {row[0] for row in more}


PS = ["ps", "-A", "-o", "pid=,ppid=,etime=,command="]   # its own look at the table is not a command it started


def running_commands():
    """What this process started and still runs: [(pid, etime, command)]."""
    try:
        table = subprocess.run(PS, capture_output=True, text=True,
                               timeout=10).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    return [row for row in children(table, os.getpid()) if row[2] != " ".join(PS)]


def stacks(skip):
    """Each thread's stack as text, except thread `skip` (the guard's own); the main thread's last frame as the place."""
    names = {thread.ident: thread.name for thread in threading.enumerate()}
    main = threading.main_thread().ident
    out, place = [], None
    for ident, frame in sys._current_frames().items():
        if ident == skip:
            continue
        lines = traceback.format_stack(frame)
        out.append(f"Thread {names.get(ident, ident)}:\n{''.join(lines)}")
        if ident == main:
            top = traceback.extract_stack(frame)[-1]
            place = f"{os.path.basename(top.filename)}:{top.lineno} {top.name}"
    return "\n".join(out), place


class Guard:
    """`with Guard(state_dir, notify): check()` ends the process when the check runs past the limit unpaused.
    `awake` and `die` are the tests' (the awake clock; the end of the process)."""

    def __init__(self, state_dir, notify, limit=None, awake=clock.awake, die=os._exit, poll=POLL):
        self.state_dir, self.notify, self.awake, self.die, self.poll = state_dir, notify, awake, die, poll
        self.limit = LIMIT if limit is None else limit
        self.began = awake()
        self.stop = threading.Event()

    def __enter__(self):
        self.began = self.awake()
        threading.Thread(target=self.watch, name="stuck-guard", daemon=True).start()
        return self

    def __exit__(self, *_):
        self.stop.set()

    def watch(self):
        while not self.stop.wait(self.poll):
            if self.tick():
                return

    def tick(self):
        """One look: True when the check is stuck and was ended. A pause is not a stall: it starts the count again."""
        if netpause.on(self.state_dir):
            self.began = self.awake()
            return False
        if self.awake() - self.began < self.limit:
            return False
        self.end()
        return True

    def end(self):
        """Saves where it is stuck, says it once, ends the commands, then the process."""
        commands = running_commands()
        text, place = stacks(threading.get_ident())
        where = f"`{commands[0][2][:120]}`" if commands else (place or "an unknown place")
        stamp = clock.clock()
        path = os.path.join(self.state_dir, PREFIX + stamp.strftime("%Y%m%d-%H%M%S") + ".txt")
        listing = "".join(f"{pid} (running {etime}): {command}\n" for pid, etime, command in commands)
        with contextlib.suppress(OSError), open(path, "w") as out:
            out.write(f"Watcher restarted at {stamp.strftime(clock.STAMP)}: no check finished for "
                      f"{round(self.limit / 60)} min.\n\nCommands it started:\n{listing or 'none'}\n{text}")
        message = f"Watcher restarted: no check finished for {round(self.limit / 60)} min; stuck in {where}"
        log.log_action(self.state_dir, f"{message} (stacks in {os.path.basename(path)})")
        with contextlib.suppress(Exception):
            self.notify(message)
        for pid, _, _ in reversed(commands):
            with contextlib.suppress(OSError):
                os.kill(pid, signal.SIGKILL)
        self.die(1)
