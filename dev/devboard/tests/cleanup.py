"""What a test makes ends with it, also when it fails or its wait runs out: its temp folders are deleted and the
processes it started are ended, with every child of theirs. The maintainer, 2026-10-14: "yes" to ending six runner
loops a test run had left going for hours, and to a check for it (devboard/check.sh: left behind)."""
import os
import shutil
import signal
import subprocess
import tempfile


def temp_folder(test, **how):
    """A new temp folder (tempfile.mkdtemp(**how)), deleted when <test> ends."""
    folder = tempfile.mkdtemp(**how)
    test.addCleanup(remove, folder)
    return folder


def remove(folder):
    """The folder deleted, also when a process that is ending writes into it meanwhile."""
    shutil.rmtree(folder, ignore_errors=True)
    if os.path.exists(folder):
        shutil.rmtree(folder, ignore_errors=True)


def run(test, args, timeout=120, **how):
    """subprocess.run(args, capture_output=True, text=True, **how) in a process group of its own, which is ended when
    <test> ends: a loop it started in the background goes no further. A wait over <timeout> ends the group at once."""
    proc = subprocess.Popen(args, start_new_session=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            stdin=subprocess.PIPE if "input" in how else subprocess.DEVNULL, text=True,
                            **{k: v for k, v in how.items() if k != "input"})
    test.addCleanup(end, proc)
    try:
        out, err = proc.communicate(how.get("input"), timeout=timeout)
    except subprocess.TimeoutExpired:
        end(proc)
        raise
    return subprocess.CompletedProcess(args, proc.returncode, out, err)


def end(proc):
    """<proc>'s process group killed, then <proc> reaped and its pipes read to their end."""
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):  # the group has ended already
        pass
    try:
        proc.communicate(timeout=10)
    except subprocess.TimeoutExpired:              # a child that left the group holds a pipe: check.sh finds it
        proc.wait()
