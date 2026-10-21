"""Stand-ins for core's adapters, for a feature's tests (tests/kit.py plugs them into its host): a clock that moves
only when told, a GitHub and a Jira that answer from a table and keep every call, and a tmux server in a table.
Nothing here starts a process, reads the time or reaches the network."""
import json
import subprocess
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, jira, planread, tmux  # noqa: E402


class Clock:
    """The host's clock() at `at` (a stamp), moved only by move(minutes=…, seconds=…, …)."""

    def __init__(self, at):
        self.at = clock.parse_stamp(at)

    def __call__(self):
        return self.at

    def move(self, **span):
        self.at += timedelta(**span)
        return self.at

    def stamp(self):
        return self.at.strftime(clock.STAMP)


class GitHub:
    """The host's github: gh, gh_text and once as core/github.py has them, answered from `answers` ({a call's words,
    as a tuple: its answer}; the longest that starts the call wins, so ("pr", "view") answers every PR). An answer
    that is an exception is raised; a call with no answer raises RuntimeError, as a gh that failed does. Every call
    is kept in `calls`: (host, the call's words, payload)."""

    def __init__(self, answers=None):
        self.answers, self.calls = dict(answers or {}), []

    def answer(self, host, args, payload=None):
        words = tuple(str(arg) for arg in args)
        self.calls.append((host, words, payload))
        for size in range(len(words), 0, -1):
            if words[:size] in self.answers:
                found = self.answers[words[:size]]
                if isinstance(found, Exception):
                    raise found
                return found
        raise RuntimeError(f"gh {' '.join(words[:2])}: the fake GitHub has no answer for {' '.join(words)}")

    def gh(self, host, *args, payload=None, timeout=120):
        return self.answer(host, args, payload)

    def once(self, host, *args, timeout=10):
        return self.answer(host, args)

    def gh_text(self, host, *args, timeout=30):
        found = self.answer(host, args)
        return found if isinstance(found, str) else json.dumps(found)


class Plan:
    """The host's plan: planread.read as core/planread.py has it. Each call gives the next of `answers` (the last one
    again when they run out): a reading, or a planread.Unread (raised). The calls are counted in `calls`."""

    def __init__(self, answers=None):
        self.answers, self.calls = list(answers or []), 0

    def __call__(self):
        self.calls += 1
        if not self.answers:
            raise planread.Unread("not logged in to Claude Code")
        found = self.answers[min(self.calls, len(self.answers)) - 1]
        if isinstance(found, Exception):
            raise found
        return found


class Jira:
    """The host's jira: login and call as core/jira.py has them. call() answers from `answers` ({path: its answer});
    an answer that is a function gets the call's body (a search's pages: by its nextPageToken), one that is an
    exception is raised; a path with no answer raises jira.Failed, as a Jira that did not answer. Every call is kept in
    `calls`: (site, path, body), with the method as a fourth item when one was given (a PUT). signed: the login's (email, token), None for none saved."""

    def __init__(self, answers=None, signed=("me@example.com", "token")):
        self.answers, self.calls, self.signed = dict(answers or {}), [], signed

    def login(self, site, path=None):
        return self.signed if site and self.signed else None

    def call(self, site, path, body=None, login=None, timeout=jira.TIMEOUT, method=None):
        self.calls.append((site, path, body) + ((method,) if method else ()))
        found = self.answers.get(path.split("?")[0])
        found = found(body) if callable(found) else found
        if isinstance(found, Exception):
            raise found
        if found is None:
            raise jira.Failed(None, f"no answer from {site}: the fake Jira has none for {path}")
        return found


class Tmux:
    """core/tmux.py's run() for a test (`mock.patch.object(tmux, "run", fakes.Tmux(...))`): a tmux server in a table.
    windows: {name: {"server": tmux.SERVER unless given, "dead": None while its command runs, else how it ended
    (tmux.dead()'s words), "screen": what capture-pane shows, "clients": how many have its window open}}.
    has-session, new-session, kill-session, display-message (how it ended), capture-pane, list-sessions and
    list-clients answer from it; any other call that names a session (-t) answers 0 while it is up, else 1, as tmux
    does; one that names none answers 0. One window per name: a name up on both servers is not there. Every call is
    kept in `calls`: (server, its words)."""

    def __init__(self, windows=None):
        self.windows, self.calls = {}, []
        for name, fields in (windows or {}).items():
            self.up(name, **fields)

    def up(self, name, **fields):
        """A window `name` up on the server, its command running unless `fields` say otherwise."""
        self.windows[name] = dict({"server": tmux.SERVER, "dead": None, "screen": "", "clients": 0}, **fields)

    def __call__(self, *args, server=tmux.SERVER):
        self.calls.append((server, tuple(args)))
        name = self.target(args)
        window = self.windows.get(name)
        here = window is not None and window["server"] == server
        verb = args[0]
        if verb == "new-session":
            if here:
                return self.answer(args, 1, err=f"duplicate session: {name}")
            self.up(name, server=server)
            return self.answer(args)
        if name is not None and not here:
            return self.answer(args, 1, err=f"can't find session: {name}")
        if verb == "kill-session":
            del self.windows[name]
        elif verb == "display-message":
            return self.answer(args, out=self.ended(window["dead"]))
        elif verb == "capture-pane":
            return self.answer(args, out=window["screen"])
        elif verb == "list-clients":
            return self.answer(args, out="".join(f"client-{n}\n" for n in range(1, window["clients"] + 1)))
        elif verb == "list-sessions":
            return self.answer(args, out="".join(f"{found}\n" for found in self.names(server)))
        return self.answer(args)

    @staticmethod
    def target(args):
        """The session a call names: its -s (new-session), else its -t, without tmux's = and :window."""
        for flag in ("-s", "-t"):
            if flag in args[:-1]:
                return args[args.index(flag) + 1].lstrip("=").split(":")[0]
        return None

    @staticmethod
    def ended(how):
        """display-message's #{pane_dead}|#{pane_dead_status}|#{pane_dead_signal} for tmux.dead()'s words."""
        if how is None:
            return "0||\n"
        status = how[len("exited with status "):] if how.startswith("exited with status ") else ""
        signal = how[len("was stopped by signal "):] if how.startswith("was stopped by signal ") else ""
        return f"1|{status}|{signal}\n"

    @staticmethod
    def answer(args, code=0, out="", err=""):
        return subprocess.CompletedProcess(args, code, out, err)

    def names(self, server=None):
        """The sessions up, on `server` or on any, sorted."""
        return sorted(name for name, window in self.windows.items() if server in (None, window["server"]))
