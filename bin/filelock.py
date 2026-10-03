"""One writer at a time: `with locked(path):` holds <path>.lock (flock) while it reads, changes and writes `path`.

The watcher, the dashboard and the review sessions all change the same state files; without the lock a writer that
read a file before another saved it would write it back without that change.
"""
import fcntl
import os


class locked:
    def __init__(self, path):
        self.lock_path = path + ".lock"

    def __enter__(self):
        os.makedirs(os.path.dirname(os.path.abspath(self.lock_path)), exist_ok=True)
        self.handle = open(self.lock_path, "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)
        return self

    def __exit__(self, *exc):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()
