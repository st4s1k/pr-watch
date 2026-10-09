"""Stand-ins for core's adapters, for a feature's tests (tests/kit.py plugs them into its host): a clock that moves
only when told, and a GitHub and a Jira that answer from a table and keep every call. Nothing here starts a process,
reads the time or reaches the network."""
import json
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, jira  # noqa: E402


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


class Jira:
    """The host's jira: login and call as core/jira.py has them. call() answers from `answers` ({path: its answer});
    an answer that is a function gets the call's body (a search's pages: by its nextPageToken), one that is an
    exception is raised; a path with no answer raises jira.Failed, as a Jira that did not answer. Every call is kept in
    `calls`: (site, path, body). signed: the login's (email, token), None for none saved."""

    def __init__(self, answers=None, signed=("me@example.com", "token")):
        self.answers, self.calls, self.signed = dict(answers or {}), [], signed

    def login(self, site, path=None):
        return self.signed if site and self.signed else None

    def call(self, site, path, body=None, login=None, timeout=jira.TIMEOUT):
        self.calls.append((site, path, body))
        found = self.answers.get(path.split("?")[0])
        found = found(body) if callable(found) else found
        if isinstance(found, Exception):
            raise found
        if found is None:
            raise jira.Failed(None, f"no answer from {site}: the fake Jira has none for {path}")
        return found
