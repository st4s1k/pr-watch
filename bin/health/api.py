"""Health, a plugin (README.md beside it: what it takes, what it gives, the files it owns): can this Mac reach GitHub
and Claude (the health check), is Claude Code logged in (its login check), and which Claude Code sessions run on this
Mac (Claude Code's own session list); and the lines a check logs for a step that fails or works again.

It hooks no point: the top calls what it gives here. The functions that need the host take it first. Each name is
typed where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from health import login, probe, running, sessionlist, stepfail  # noqa: E402

# the health check: what does not answer, ["GitHub"], ["Claude"], both or [] (green)
failing = probe.failing
PROBE_SECONDS = probe.PROBE_SECONDS                    # the longest a probe waits: also each check's first call
# the failing steps of a check: the log line of a step that fails or works again, the hosts a check reached
failure_line, recovery_lines, reached_hosts = stepfail.failure_line, stepfail.recovery_lines, stepfail.reached_hosts
# Claude Code's login check: before a background start (kept 10 min), and the setup page's line
ready, setup_line = login.ready, login.setup_line
# Claude Code's own session list: the sessions that run now, one session's files, newest process, log and folder
sessions, files_of, newest, of_pid = sessionlist.sessions, sessionlist.files_of, sessionlist.newest, sessionlist.of_pid
# does the session a kept "started" record names run: True, False, or None (unknown); a record that is not started is False
live = running.of
once = sessionlist.once                                # sessions(), read at the first call only: once a turn or page
messaging, named, transcript, claude_dir = (sessionlist.messaging, sessionlist.named, sessionlist.transcript,
                                            sessionlist.claude_dir)
label = sessionlist.label                              # a session's name as lists say it: with its folder beside a twin
is_review = sessionlist.is_review                    # a review window's tmux name, not a fix, ticket or chat one
TMUX_PREFIX = sessionlist.TMUX_PREFIX                  # every tmux session pr-watch starts
