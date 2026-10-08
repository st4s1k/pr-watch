"""A background session started under mocks (bin/background.py start()): no tmux, no Claude, nothing on the screen.
What it hands tmux's new-session, to read the session's prompt and flags."""
import os
import subprocess
import sys
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import background  # noqa: E402

CLAUDE = "/usr/local/bin/claude"


def new_session(config, repo, entry, where, now, session, here):
    """start() of the queue `entry` as Claude Code session `session`, its scripts in `here`: the arguments of its tmux
    new-session (CLAUDE, then its prompt, then its flags)."""
    calls = []

    def tmux(*args, server=None):
        calls.append(args)
        return subprocess.CompletedProcess(args, 0, "", "")
    with mock.patch.object(background, "tmux", side_effect=tmux), \
            mock.patch.object(background, "tool", return_value=CLAUDE), \
            mock.patch.object(background.claudelogin, "ready", return_value=(True, "")), \
            mock.patch.object(background.jobfiles, "link", return_value=here):
        background.start(config, repo, entry, where, now, session)
    return list(next(call for call in calls if call[0] == "new-session"))
