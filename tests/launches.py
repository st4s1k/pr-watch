"""A background session started under mocks (bin/reviews/launch.py start()): no tmux, no Claude, nothing on the screen.
What it hands tmux's new-session, to read the session's prompt and flags."""
import contextlib
import os
import subprocess
import sys
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
from core import tmux, tools  # noqa: E402
import background  # noqa: E402
from reviews import firstprompt, hookrewrites, jobfiles  # noqa: E402

CLAUDE = "/usr/local/bin/claude"
TMUX_MAX = 16 * 1024                                   # what tmux sends its server at once, at most: "command too long"


def new_session(config, repo, entry, where, now, session, here, raw=False, claude_dir=None):
    """start() of the queue `entry` as Claude Code session `session`, its scripts in `here`: the arguments of its tmux
    new-session as the session gets them (CLAUDE, then its prompt, then its flags: run_as()); raw: as tmux gets them.
    claude_dir: the folder of the person's Claude Code settings (CLAUDE_CONFIG_DIR); none: it is <where>/.claude (the
    pass's project folder is made there, not in the Mac's home) and no hook of theirs rewrites a command, whatever
    this Mac's settings hold (hookrewrites.py)."""
    calls = []
    own = contextlib.ExitStack()
    own.enter_context(mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": claude_dir or os.path.join(where, ".claude")}))
    if not claude_dir:
        own.enter_context(mock.patch.object(hookrewrites, "prefixes", return_value=[]))

    def answer(*args, server=None):
        calls.append(args)
        return subprocess.CompletedProcess(args, 0, "", "")
    with mock.patch.object(tmux, "run", side_effect=answer), \
            mock.patch.object(tools, "find", return_value=CLAUDE), \
            mock.patch.object(background.health, "ready", return_value=(True, "")), \
            mock.patch.object(jobfiles, "link", return_value=here), own:
        background.start(config, repo, entry, where, now, session)
    args = list(next(call for call in calls if call[0] == "new-session"))
    return args if raw else run_as(args)


def tmux_bytes(args):
    """What tmux sends its server for these arguments: each one and its NUL (to stay under TMUX_MAX)."""
    return sum(len(str(arg).encode()) + 1 for arg in args)


def run_as(args):
    """tmux new-session's arguments with bin/reviews/firstprompt.py's shell read back as it runs them: claude, then the prompt
    its file holds (a mocked tmux runs nothing: the file stays), then claude's flags."""
    args = list(args)
    if firstprompt.READ not in args:
        return args
    at = args.index(firstprompt.READ)                     # SHELL, "-c", READ, its name, the file, claude
    with open(args[at + 2], encoding="utf-8") as source:
        prompt = source.read()
    return args[:at - 2] + [args[at + 3], prompt] + args[at + 4:]
