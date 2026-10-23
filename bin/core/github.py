"""GitHub: the one place PR Watch starts gh (gh_run; once for a hint), what its failures mean (failure_kind), who gh
posts as (gh_login, login_problem) and a PR's page (pr_url).

A call that fails on the network is tried again; in a check of the watcher a host out of reach is given up on
(OUT_OF_REACH). A plain REST read goes through the kept answers the top plugs in (KEPT: core/ghreads.py, given the
state folder from the config, which is not core's). Also what gh -i printed (head: its status and ETag) and a git
remote's host and owner/name (remote_address). A feature's tests use the fake beside it (core/fakes.py: GitHub)."""
import json
import os
import random
import re
import subprocess
import sys
import threading
import time

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import callnames, clock  # noqa: E402
from core.log import one_line  # noqa: E402

GH_COMMAND = re.compile(r"^gh [^:]*: ")                # what gh() puts in front of a failure: "gh pr list: "

RATE_LIMIT = re.compile(r"(?i)rate limit|http 429\b|too many requests|abuse detection")


UNANSWERED = ("offline", "down", "rate", "auth")      # failure_kind()s that are no refusal of GitHub's: no answer


def failure_kind(text):
    """"auth" (gh not logged in), "rate" (the login's GitHub rate limit is used up: 403 or 429), "forbidden" (any
    other 403: no access, or SSO not authorised for the token), "repo" (the repo is not there, or this login cannot
    see it), "refused" (422: GitHub would not take the change), "down" (GitHub answers 502/503/504: its side),
    "offline" (this Mac cannot reach the host: a timeout, a refused or reset connection, a DNS failure, an HTML page
    where JSON was due, a VPN's or a captive portal's; the VPN or the network) or "error" (anything else), from an
    error text. The command in front of it ("gh api
    repos/acme/saml-gw: ") is left out: a repo's name is no answer."""
    low = GH_COMMAND.sub("", one_line(text)).lower()
    if RATE_LIMIT.search(low):
        return "rate"
    if any(word in low for word in ("not logged in", "gh auth login", "authentication", "http 401", "bad credentials",
                                    "requires authentication")):
        return "auth"
    if any(word in low for word in ("http 403", "saml", "resource not accessible", "must have admin rights")):
        return "forbidden"
    if any(word in low for word in ("could not resolve to a", "http 404", "repository not found")):
        return "repo"                                   # GraphQL "Could not resolve to a Repository", REST 404
    if any(word in low for word in ("http 422", "unprocessable entity", "validation failed")):
        return "refused"
    if any(word in low for word in ("http 502", "http 503", "http 504", "bad gateway", "service unavailable",
                                    "gateway timeout")):
        return "down"
    if any(word in low for word in ("could not resolve host", "connection", "connecting", "timeout", "timed out",
                                    "network", "no such host", "unreachable", "dial tcp", "tls handshake", "eof",
                                    "deadline exceeded", "invalid character '<'")):
        return "offline"
    return "error"


REMOTE = re.compile(r"^(?:[a-z+]+://)?(?:[^@/]+@)?([^/:]+)(?::\d+)?[:/](.+?)(?:\.git)?/*$", re.I)
HEAD = re.compile(r"HTTP/\S+ (\d{3})\b.*?\r?\n\r?\n", re.S)   # -i: the status line and headers, then a blank line
ETAG = re.compile(r"(?im)^etag:([^\r\n]*)")          # its line; stripped where read (linear on GitHub's head)


def remote_address(url):
    """(host, owner/name) of a git remote, lower case: https://host/o/n.git, git@host:o/n, ssh://git@host:22/o/n;
    None for anything else (a local path)."""
    found = REMOTE.match(url.strip())
    if not found or "/" not in found.group(2) or url.strip().startswith(("/", ".", "file:")):
        return None
    return found.group(1).lower(), found.group(2).strip("/").lower()


def head(stdout):
    """What gh -i printed: (status, its ETag or None, the body after the head); None without a head (no answer)."""
    found = HEAD.match(stdout or "")
    if not found:
        return None
    etag = ETAG.search(found.group(0))
    return int(found.group(1)), (etag.group(1).strip() or None) if etag else None, stdout[found.end():]


READS = {("pr", "list"), ("pr", "view"), ("pr", "diff"), ("pr", "checks"), ("pr", "status"), ("release", "list"),
         ("release", "view"), ("release", "download"), ("run", "list"), ("run", "view"), ("repo", "view"),
         ("auth", "status")}                           # gh commands that change nothing (api: by its method)


def is_write(args):
    """True when a gh call may change something on GitHub: an api call that is not a GET (gh posts when it has
    fields), a GraphQL mutation, any command not in READS."""
    args = [str(arg) for arg in args]
    if args[:1] != ["api"]:
        return tuple(args[:2]) not in READS
    method, fields, query, body = None, False, "", False
    for i, arg in enumerate(args):
        following = args[i + 1] if i + 1 < len(args) else ""
        if arg in ("-X", "--method"):
            method = following.upper()
        elif re.match(r"-X\w|--method=", arg):         # -XPOST, --method=POST
            method = re.sub(r"^(-X|--method=)", "", arg).upper()
        elif arg in ("-f", "-F", "--field", "--raw-field"):
            fields = True
            query = following[6:] if following.startswith("query=") else query
        elif re.match(r"-[fF]\w|--(raw-)?field=", arg):  # -fbody=x, --field=body=x
            fields = True
            value = re.sub(r"^(-[fF]|--(raw-)?field=)", "", arg)
            query = value[6:] if value.startswith("query=") else query
        elif arg == "--input" or arg.startswith("--input="):
            fields = body = True                          # a body read from a file: what it asks is unknown
    if "graphql" in args[1:2]:
        return body or not query or bool(re.match(r"\s*mutation\b", query))
    return (method or ("POST" if fields else "GET")) != "GET"


def gh_env(host):
    env = dict(os.environ)
    env["GH_HOST"] = host
    return env


# A failure on the way to GitHub, not an answer from it: tried again. "dial tcp …: i/o timeout", a reset, a DNS
# failure, gh's "error connecting to", GitHub's 502/503/504.
TRANSIENT = re.compile(r"timeout|timed out|deadline exceeded|connection reset|connection refused|no such host"
                       r"|could not resolve host|\beof\b|error connecting to|network is unreachable|dial tcp"
                       r"|http 50[234]\b", re.I)
NEVER_SENT = re.compile(r"dial tcp|no such host|could not resolve host|connection refused|error connecting to"
                        r"|network is unreachable|tls handshake", re.I)   # the request never reached GitHub
sleep = time.sleep                                     # the wait between tries; the tests replace it
UNREACHED = {}                                         # host -> when a call to it failed after all its tries
UNREACHED_FOR = 60                                     # seconds the other calls to that host try once: a cycle of
                                                       # many calls does not wait 14 s for each
# One check of the watcher gives up on a host at the first call that cannot reach it: host -> that call's error, and
# every later call to that host in the same check fails at once with it (no wait, no retries). None: not in a check
# (the dashboard, a pass). The watcher sets it for its check; its watch-prs.py gets PR_WATCH_GIVE_UP=1.
OUT_OF_REACH = {} if os.environ.get("PR_WATCH_GIVE_UP") == "1" else None
# The kept answers of plain REST reads, plugged in by the top (prwatch: core/ghreads.py): (host, args) -> a read with
# .args (the call to make) and .answer(result) (a 304 turned into the kept answer), or None: the call goes as it is.
KEPT = None
# Every call's name, start, end and tries ({name, start, end, tries}), appended to the list the calling thread named
# (record_into: a repo's read in the watcher) or else to CALLS, the process's own (a look, `watch-prs.py check`).
RECORD = threading.local()
CALLS = None


def record_into(calls):
    """The calls this thread makes from now on are logged in `calls` (a list; None: in CALLS, if that is set)."""
    RECORD.calls = calls


def stamp():
    return clock.clock().isoformat(timespec="milliseconds")


def transient(text):
    """True when a gh failure is the network's, worth another try: never a 4xx, a GraphQL error answer or bad JSON."""
    text = str(text)
    return bool(TRANSIENT.search(text)) and not re.search(r"(?i)http 4\d\d\b|graphql:", text)


def out_of_reach(text):
    """True when a failure says this Mac cannot reach the host (a timeout, a refused or reset connection, a DNS
    failure), not an answer from GitHub (a 5xx is GitHub's side: it answers, and fast). The command in front of it
    ("gh api graphql: ") is not read as a GraphQL answer."""
    text = GH_COMMAND.sub("", one_line(text))
    return transient(text) and failure_kind(text) == "offline"


def give_up(host, text):
    """In a check of the watcher (OUT_OF_REACH): a call to `host` failed on the network; the check's later calls to it
    fail at once with this error. Never for a rate limit: GraphQL's and the REST API's are separate, so the other
    calls may still answer."""
    if OUT_OF_REACH is not None and host not in OUT_OF_REACH and out_of_reach(text):
        OUT_OF_REACH[host] = one_line(text)


def reach(host):
    """Raises the error of the call that could not reach `host` earlier in this check of the watcher."""
    if OUT_OF_REACH and host in OUT_OF_REACH:
        raise RuntimeError(OUT_OF_REACH[host])


def backoff():
    """The waits before the 2nd, 3rd and 4th try: 2, 4 and 8 s, each ±25 %. PR_WATCH_BACKOFF: the first one
    (the tests: 0)."""
    try:
        first = float(os.environ.get("PR_WATCH_BACKOFF", 2))
    except ValueError:
        first = 2.0
    return [first * 2 ** i * random.uniform(0.75, 1.25) for i in range(3)]


def started(host, args, payload=None, timeout=120):
    """One gh process against one host, finished, as it ended: no retry, no kept answer."""
    return subprocess.run(["gh", *args], input=payload, capture_output=True, text=True, env=gh_env(host),
                          timeout=timeout)


def gh_run(host, args, payload=None, timeout=120):
    """Runs gh against one GitHub host and returns its finished process. A call that fails on the network
    (transient) is tried again after about 2, 4 and 8 s: a read always, a write only when it never reached GitHub
    (NEVER_SENT; one that timed out after it was sent may have landed: the next check sees what is there). The
    timeout counts for all the tries; one that runs out is a network failure too. In a check of the watcher, a host
    out of reach is given up on (OUT_OF_REACH). Raises RuntimeError with gh's error when the last try fails. A plain
    REST read is asked with the ETag of its last answer (KEPT): unchanged, a 304, it gives the kept answer."""
    start, tries = stamp(), [0]
    try:
        return attempts(host, args, payload, timeout, tries)
    finally:
        calls = getattr(RECORD, "calls", None)
        calls = CALLS if calls is None else calls
        if calls is not None and tries[0]:               # one refused at once (OUT_OF_REACH) made no call
            calls.append({"name": callnames.of(args), "start": start, "end": stamp(), "tries": tries[0]})


def attempts(host, args, payload, timeout, tries):
    """gh_run's tries: counts each one in tries[0]."""
    reach(host)
    deadline, waits = time.monotonic() + timeout, backoff()
    if time.monotonic() - UNREACHED.get(host, -UNREACHED_FOR) < UNREACHED_FOR:
        waits = []                                     # just out of reach after all its tries: once, then the error
    write, read = is_write(args), KEPT(host, args) if KEPT else None
    while True:
        tries[0] += 1
        try:
            result = started(host, read.args if read else args, payload, max(1.0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired:              # no answer in time: nothing is left for another try
            UNREACHED[host] = time.monotonic()
            failure = f"gh {' '.join(args[:2])}: timed out after {round(timeout)} s"
            give_up(host, failure)
            raise RuntimeError(failure) from None
        result = read.answer(result) if read else result   # a 304: the kept answer; the head taken off
        if result.returncode == 0:
            UNREACHED.pop(host, None)
            return result
        failure = result.stderr
        again = transient(failure) and not (write and not NEVER_SENT.search(failure))
        if not again or not waits or time.monotonic() + waits[0] >= deadline:
            if again:                                  # out of tries on the network: the host is out of reach
                UNREACHED[host] = time.monotonic()
            failure = f"gh {' '.join(args[:2])}: {one_line(failure)}"
            give_up(host, failure)
            raise RuntimeError(failure)
        sleep(waits.pop(0))


def gh(host, *args, payload=None, timeout=120):
    """Runs gh against one GitHub host and returns parsed JSON (or None for an empty answer); gh_run's retries."""
    result = gh_run(host, args, payload=payload, timeout=timeout)
    if not result.stdout.strip():
        return None
    try:
        return json.loads(result.stdout)
    except ValueError:                                 # half an answer, an HTML error page: one plain line
        raise RuntimeError(f"gh {' '.join(args[:2])}: GitHub's answer is not JSON: "
                           f"{one_line(result.stdout, 120)}") from None


def gh_text(host, *args, timeout=30):
    """Runs gh against one host and returns its plain output (for --jq answers that are not JSON); gh_run's retries."""
    return gh_run(host, args, timeout=timeout).stdout.strip()


def once(host, *args, timeout=10):
    """One gh call, parsed JSON, for a hint the page can do without (the My PRs red line): one try, no kept answer,
    and never a mark that the host is out of reach. Raises on any failure."""
    done = started(host, args, timeout=timeout)
    if done.returncode:
        raise RuntimeError(one_line(done.stderr))
    return json.loads(done.stdout)


def gh_login(host, timeout=20):
    """The login gh posts as on this host: `gh api user --jq .login`. Raises when gh is not logged in there."""
    login = gh_text(host, "api", "user", "--jq", ".login", timeout=timeout)
    if not login:
        raise RuntimeError(f"gh gave no login for {host}")
    return login


def login_problem(host, me, what="posted"):
    """None when gh posts as `me` on `host`; otherwise one line saying why nothing may be posted there."""
    try:
        login = gh_login(host)
    except Exception as failure:
        return f"cannot tell who gh is logged in as on {host}: {one_line(failure, 160)}"
    if login != me:
        return f"gh is logged in as {login}, not {me}: nothing {what} on {host}"
    return None


def pr_url(repo, number):
    """A PR's page; `repo` is a repo entry ({"host", "repo"})."""
    return f"https://{repo['host']}/{repo['repo']}/pull/{number}"
