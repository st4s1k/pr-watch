"""The dashboard's terminal: a background review session's tmux window in the page (Open terminal on its card).

A terminal is `tmux -u attach-session -t =<name>` on a pseudo-terminal of the dashboard's server. The page's
xterm.js gets its output as one streamed answer (dashboard/server.py, POST /api/terminal/open) and sends the keys and
its size in small requests. Closing the panel, the page or the stream detaches this client: the session goes on,
as after `tmux detach`. Only a session the watcher started (background.listing) can be opened, never a name the page
sends.
"""
import fcntl
import os
import pty
import secrets
import select
import signal
import struct
import subprocess
import sys
import termios
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import tmux, tools  # noqa: E402

MAX_OPEN = 8                                           # terminals open at once (tabs, windows)


class TooMany(RuntimeError):
    pass


OPEN = {}                                              # id -> Terminal
LOCK = threading.Lock()


def clamp(value, low, high, default):
    try:
        return min(max(int(value), low), high)
    except (TypeError, ValueError):
        return default


def own_terminal():
    """In the child, after setsid: the pseudo-terminal becomes its controlling terminal, so a resize reaches it."""
    fcntl.ioctl(0, termios.TIOCSCTTY, 0)


class Terminal:
    def __init__(self, name, cols, rows):
        found = tools.find("tmux")
        if not found:
            raise RuntimeError("tmux is not installed")
        master, slave = pty.openpty()
        self.fd, self.name, self.id = master, name, secrets.token_urlsafe(12)
        self.closing = threading.Lock()
        os.set_blocking(master, False)
        self.resize(cols, rows)
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor")
        env.pop("TMUX", None)                            # a server started inside tmux: attach would refuse to nest
        try:
            server = tmux.server_of(name) or tmux.SERVER   # the default one: a session of an older version
            self.proc = subprocess.Popen([found, "-L", server, "-u", "attach-session", "-t", f"={name}"], stdin=slave,
                                         stdout=slave, stderr=slave, env=env,
                                         start_new_session=True, preexec_fn=own_terminal, cwd=os.path.expanduser("~"))
        except Exception:                                # tmux could not start (or not take the terminal)
            os.close(master)
            raise
        finally:
            os.close(slave)

    def resize(self, cols, rows):
        with self.closing:                               # never on a closed fd, whose number may be reused
            if self.fd is not None:
                fcntl.ioctl(self.fd, termios.TIOCSWINSZ,
                            struct.pack("HHHH", clamp(rows, 2, 500, 24), clamp(cols, 10, 1000, 80), 0, 0))

    def write(self, data):
        with self.closing:
            while data:
                if self.fd is None:
                    raise OSError("the terminal is closed")
                try:
                    data = data[os.write(self.fd, data):]
                except BlockingIOError:                  # tmux has not read the keys before yet
                    if not select.select([], [self.fd], [], 5)[1]:
                        raise OSError("the session takes no input")

    def read(self, timeout):
        """What the session wrote, b"" when nothing came within timeout seconds; None once it ended or closed."""
        fd = self.fd
        try:
            if fd is None or not select.select([fd], [], [], timeout)[0]:
                return None if fd is None else b""
            return os.read(fd, 65536) or None
        except (OSError, ValueError):                    # EIO: tmux attach exited (the session closed or detached)
            return None

    def close(self):
        """Detaches this client (the session goes on) and frees the pseudo-terminal. The pseudo-terminal closes
        first: on macOS a process that exits waits until what it last wrote is read, so the client would hang."""
        with self.closing:
            if self.fd is None:
                return
            fd, self.fd = self.fd, None
            try:
                os.close(fd)                             # its hang-up detaches tmux attach
            except OSError:
                pass
            for sig in (signal.SIGHUP, signal.SIGKILL):
                try:
                    os.killpg(self.proc.pid, sig)
                except (ProcessLookupError, PermissionError):
                    pass
                try:
                    self.proc.wait(timeout=3)
                    return
                except subprocess.TimeoutExpired:
                    continue


def open_terminal(name, cols, rows):
    """A new terminal on the tmux session `name`, kept in OPEN; RuntimeError when too many are open."""
    with LOCK:
        if len(OPEN) >= MAX_OPEN:
            raise TooMany(f"{MAX_OPEN} terminals are open already: close one first")
        term = Terminal(name, cols, rows)
        OPEN[term.id] = term
    return term


def find(term_id):
    with LOCK:
        return OPEN.get(str(term_id or ""))


def close(term_id):
    """Takes a terminal out of OPEN: its stream (the one that reads it) sees that, ends and closes it."""
    with LOCK:
        return OPEN.pop(str(term_id or ""), None) is not None


def close_all():
    with LOCK:
        terms = list(OPEN.values())
        OPEN.clear()
    for term in terms:
        term.close()
