"""The health check: can this Mac reach GitHub and Claude? Green when each answers: GitHub, on each configured host
(who gh is logged in as, PROBE_SECONDS at most, as each check's first call asks), and Claude's servers while the
network pause waits for them (any answer from CLAUDE_URL in PROBE_SECONDS). An answer is enough: gh logged out, or
Claude Code logged out while its servers answer, is a real error, said as before, never a pause.

claude_gone(): Claude Code's login check failed (login.py): when its servers do not answer either, it is the network,
and PR Watch pauses, waiting for Claude (bin/netpause/).

CLAUDE_URL: PR_WATCH_CLAUDE_URL (the tests': never the real servers), else Claude Code's own ANTHROPIC_BASE_URL, else
Claude's servers."""
from __future__ import annotations

import concurrent.futures
import os
import ssl
import sys
import urllib.error
import urllib.request
from typing import Any, Callable, Dict, Iterable, List

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from netpause import api as netpause  # noqa: E402

CLAUDE_URL = os.environ.get("PR_WATCH_CLAUDE_URL") or os.environ.get("ANTHROPIC_BASE_URL") or "https://api.anthropic.com/"
PROBE_SECONDS = float(os.environ.get("PR_WATCH_PROBE_TIMEOUT") or 10)   # also the first call to each host in a check
CLAUDE_UNREACHABLE = "Claude Code cannot reach its servers (connection error): PR Watch waits until they answer"


def github_answers(host: Host, github_host: str) -> bool:
    """True when gh gets an answer from `github_host`: who it is logged in as, none, or a refusal (logged out is an
    answer). Only a failure that means the network is no answer."""
    try:
        host.github.gh_text(github_host, "api", "user", "--jq", ".login", timeout=PROBE_SECONDS)
    except Exception as failure:
        return not netpause.offline(str(failure))
    return True


def claude_answers() -> bool:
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


def failing(host: Host, config: Dict[str, Any], waiting: Iterable[str] = ()) -> List[str]:
    """What does not answer: ["GitHub"], ["Claude"], both, or [] (green). Claude is asked while the pause waits for
    it (`waiting`); its login check at each review start says when it does."""
    hosts = sorted({repo["host"] for repo in config.get("repos") or []}) or ["github.com"]
    checks: Dict[str, Callable[[], bool]] = {"GitHub": lambda: all(github_answers(host, one) for one in hosts)}
    if "Claude" in waiting:
        checks["Claude"] = claude_answers
    with concurrent.futures.ThreadPoolExecutor(len(checks)) as pool:
        answers = {name: pool.submit(check) for name, check in checks.items()}
        return [name for name, answer in answers.items() if not answer.result()]


def claude_gone(host: Host, config: Dict[str, Any], why: str) -> bool:
    """Claude Code's login check said no, or did not answer (why): True when Claude's servers do not answer either,
    and PR Watch pauses, waiting for Claude; False for a real logout."""
    if claude_answers():
        return False
    netpause.pause_for_claude(host, config["state_dir"], why)
    return True
