#!/usr/bin/env python3
"""The network pause's health check (bin/netpause/): can this Mac reach GitHub and Claude? Green when each answers:
GitHub, on each configured host (who gh is logged in as, PROBE_SECONDS at most, as each check's first call asks), and
Claude's servers while the pause waits for them (any answer from CLAUDE_URL in PROBE_SECONDS). An answer is enough:
gh logged out, or Claude Code logged out while its servers answer, is a real error, said as before, never a pause.

still_paused(): the watcher's start while paused (bin/pr-watchd.py): the health check every 30 s (at once for Check
now), nothing else. Green ends the pause: the reviews it paused go on at once (bin/netpasses.py), and a check starts
at once, as Check now (prwatch.ask_check: not in Manual, where only Check now checks).
claude_gone(): Claude Code's login check failed (bin/claudelogin.py): when its servers do not answer either, it is the
network, and PR Watch pauses, waiting for Claude.

CLAUDE_URL: PR_WATCH_CLAUDE_URL (the tests': never the real servers), else Claude Code's own ANTHROPIC_BASE_URL, else
Claude's servers."""
import concurrent.futures
import contextlib
import os
import ssl
import sys
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
from netpause import api as netpause  # noqa: E402

CLAUDE_URL = os.environ.get("PR_WATCH_CLAUDE_URL") or os.environ.get("ANTHROPIC_BASE_URL") or "https://api.anthropic.com/"
PROBE_SECONDS = float(os.environ.get("PR_WATCH_PROBE_TIMEOUT") or 10)   # also the first call to each host in a check
CLAUDE_UNREACHABLE = "Claude Code cannot reach its servers (connection error): PR Watch waits until they answer"


def github_answers(host):
    """True when gh gets an answer from `host`: who it is logged in as, or a refusal (logged out is an answer)."""
    try:
        prwatch.gh_login(host, timeout=PROBE_SECONDS)
    except Exception as failure:
        return not netpause.offline(str(failure))
    return True


def claude_answers():
    """True when Claude's servers answer at all: a 404, or a TLS handshake a proxy refused, is an answer."""
    try:
        urllib.request.urlopen(CLAUDE_URL, timeout=PROBE_SECONDS).close()
    except (urllib.error.HTTPError, ssl.SSLError):
        return True
    except urllib.error.URLError as failure:
        return isinstance(failure.reason, ssl.SSLError)
    except Exception:
        return False
    return True


def failing(config, waiting=()):
    """What does not answer: ["GitHub"], ["Claude"], both, or [] (green). Claude is asked while the pause waits for
    it (`waiting`); its login check at each review start says when it does."""
    hosts = sorted({repo["host"] for repo in config.get("repos") or []}) or ["github.com"]
    checks = {"GitHub": lambda: all(github_answers(host) for host in hosts)}
    if "Claude" in waiting:
        checks["Claude"] = claude_answers
    with concurrent.futures.ThreadPoolExecutor(len(checks)) as pool:
        answers = {name: pool.submit(check) for name, check in checks.items()}
        return [name for name, answer in answers.items() if not answer.result()]


def still_paused(config, now=None):
    """The watcher's start: True while PR Watch stays paused (nothing else runs in this start), False when it is not
    paused or the health check just came back green (the pause ended, and a check is asked for at once). Check now
    pressed while paused asks at once; red answers it (its flag goes: still no network)."""
    state_dir = config["state_dir"]
    if not netpause.on(state_dir):
        return False
    now, pressed = now or prwatch.clock(), os.path.join(state_dir, prwatch.CHECK_NOW_FILE)
    if not netpause.due(state_dir, now) and not os.path.exists(pressed):
        return True
    found = failing(config, (netpause.current(state_dir) or {}).get("waitingFor") or [])
    netpause.tried(prwatch.HOST, state_dir, found, at=now.strftime(prwatch.STAMP))
    if found:
        with contextlib.suppress(OSError):
            os.remove(pressed)
        return True
    import netpasses                                   # here: it loads the review sessions' parts
    netpasses.go_on(config, now)                       # the reviews it paused go on, also in Manual
    prwatch.ask_check(config)
    return False


def claude_gone(config, why):
    """Claude Code's login check said no, or did not answer (why): True when Claude's servers do not answer either,
    and PR Watch pauses, waiting for Claude; False for a real logout."""
    if claude_answers():
        return False
    netpause.pause_for_claude(prwatch.HOST, config["state_dir"], why)
    return True
