"""The test kit: a host for one feature's tests (ARCHITECTURE.md, "The test kit"). Plug the feature in, fire its hook
points with fixture data, read what it did: the notifications it asked for (messages), the failures reported to the
host (reported), the GitHub calls (github.calls), the Jira calls (jira.calls), the lines it logged (lines), the
files in its state folder (files()). Its clock moves only when told (clock.move(minutes=11)). No install, no dashboard, no Chrome, no other
feature: seconds.

    from errors import api
    kit = Kit(config={"notifications": True}, answers={("pr", "view"): {...}}).plug(api)
    self.addCleanup(kit.close)
    kit.report("watcher", "error", "web watch failed: HTTP 500")
    kit.fire("check", kit.config(), kit.state_dir, kit.clock.stamp())

An add-on's tests: `kit.offer(reviews_api).plug(addon_api)`, its need standing in without running it.
"""
import os
import shutil
import sys
import tempfile
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
from core import fakes, host, paneinput  # noqa: E402

AT = "2026-10-06T10:00:00Z"


def clocks(now, awake):
    """The tests' wall clock at `now` (a stamp) and the Mac's awake clock at `awake` seconds (core/clock.py), for a
    `with`: a Mac that slept is a wall clock that moved more than the awake one."""
    return mock.patch.dict(os.environ, {"PR_WATCH_NOW": now, "PR_WATCH_AWAKE": str(awake)})


def door_hands(typed, answer=paneinput.SENT, row=mock.DEFAULT):
    """The one door's hands (reviews.TellHands) for a session that waits at its prompt and takes no messages: the keys
    typed into its window land in `typed` as (window, text), `answer` is what typing gives. row: the session's list row
    (None: no process of it), else a plain one with no socket. For a caller that takes hands; door_types() for the
    rest."""
    from reviews import api as reviews

    class Hands(reviews.TellHands):
        def row(self, session):
            return {"session": session, "messaging": False, "waiting": ""} if row is mock.DEFAULT else row

        def window_gone(self, window):
            return ""

        def screen(self, window):
            return "❯ \n"

        def type_into(self, window, text, session_log):
            typed.append((window, text))
            return answer
    return Hands()


def door_types(typed, answer=paneinput.SENT, row=mock.DEFAULT):
    """door_hands() for every caller of the door, for a `with` (or patcher.start()): nothing is passed to them."""
    from reviews import api as reviews
    hands = door_hands(typed, answer, row)
    return mock.patch.multiple(reviews.TellHands, **{name: getattr(type(hands), name) for name in (
        "row", "window_gone", "screen", "type_into")})


class Kit(host.Host):
    """The host with core's fakes: its config is `config` over a state folder of its own (state_dir), deleted by
    close(). jira: a fakes.Jira (its answers, its login), else one with a login and no answers. plan: the readings
    (or planread.Unread) the host's plan gives in turn (fakes.Plan)."""

    def __init__(self, at=AT, config=None, answers=None, jira=None, plan=None):
        self.folder = tempfile.mkdtemp(prefix="kit-")
        self.state_dir = os.path.join(self.folder, "state")
        os.mkdir(self.state_dir)
        self.settings_now = dict({"title": "PR watch", "state_dir": self.state_dir}, **(config or {}))
        self.messages, self.reported, self.lines = [], [], []
        super().__init__(clock=fakes.Clock(at), config=lambda: self.settings_now, notify=self.told,
                         github=fakes.GitHub(answers), log=self.logged, jira=jira or fakes.Jira(), plan=fakes.Plan(plan))
        self.on("errors", self.taken)

    def told(self, config, text, url=None, group=None, subtitle=None, critical=False, at=None, state_dir=None,
             card=None):
        """The host's notify: kept, never shown. The rule (shut down, the hours, the switch) is the top's."""
        self.messages.append({"text": text, "url": url, "card": card, "group": group, "subtitle": subtitle,
                              "critical": critical, "at": at})
        return "kit"

    def taken(self, kind, *args, **fields):
        """Every failure reported to the host, or working again: (kind, args, fields). The errors feature, when
        plugged in, writes it in errors.log too."""
        self.reported.append((kind, args, fields))

    def logged(self, state_dir, line, name="actions.log"):
        self.lines.append(line)

    def files(self):
        """The files in the state folder, paths from it, sorted."""
        return sorted(os.path.relpath(os.path.join(folder, name), self.state_dir)
                      for folder, _, names in os.walk(self.state_dir) for name in names)

    def close(self):
        shutil.rmtree(self.folder, ignore_errors=True)
