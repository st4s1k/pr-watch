"""One turn at a time (the threads' clean-up and turn): the page's builds and the watcher's timer both carry the
threads, and two at once both saw the same merged PR and both logged it. alone() takes a lock file in the state
folder without waiting; the one that does not get it skips its turn, the other does it."""
import contextlib
import fcntl
import os


@contextlib.contextmanager
def alone(config, name):
    """Yields True if no other process or thread is in the turn `name`, and holds it until the block ends; else False."""
    os.makedirs(config["state_dir"], exist_ok=True)
    with open(os.path.join(config["state_dir"], f"{name}.lock"), "w") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            yield False
            return
        yield True
