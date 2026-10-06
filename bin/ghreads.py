"""GitHub reads through gh: which calls only read (is_write), and the REST reads asked conditionally (Read).

A plain REST read (`gh api <path>`, with --jq or not) goes with -i, to see the ETag of GitHub's answer, and with
If-None-Match: the ETag of the last answer to the same call. GitHub answers an unchanged one with a 304, tiny and,
with a gh login, not counted against the API limit: the kept answer is used. A changed one (a 200) is kept for the
next. GraphQL has no ETag: it goes as it is, as do writes and a call with flags of its own (-i, -H, --paginate).
prwatch.gh_run asks through here, so the watcher's check, the dashboard and the passes all do.

Kept per call (the host and its arguments) in <state_dir>/gh-etags/, one file each, written whole and renamed into
place: those processes read the same calls side by side. A file not read for a week goes (prune(), at a process's
first read). A kept answer that cannot be read or written makes only a full read: nothing to report.
"""
import hashlib
import json
import os
import re
import subprocess
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402

READS = {("pr", "list"), ("pr", "view"), ("pr", "diff"), ("pr", "checks"), ("pr", "status"), ("release", "list"),
         ("release", "view"), ("release", "download"), ("run", "list"), ("run", "view"), ("repo", "view"),
         ("auth", "status")}                           # gh commands that change nothing (api: by its method)
FOLDER = "gh-etags"                                    # <state_dir>/gh-etags/<hash of the call>.json
KEEP_FOR = 7 * 24 * 3600                               # a kept answer not read for a week goes
HEAD = re.compile(r"HTTP/\S+ (\d{3})\b.*?\r?\n\r?\n", re.S)   # -i: the status line and headers, then a blank line
ETAG = re.compile(r"(?im)^etag:\s*(.+?)\s*$")
PRUNED = set()                                         # the folders pruned in this process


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


def plain_read(args):
    """True for `api <path>` and `api <path> --jq <filter>`: a REST GET with no flags of its own."""
    args = [str(arg) for arg in args]
    if args[:1] != ["api"] or len(args) < 2 or args[1] == "graphql" or args[1].startswith("-"):
        return False
    return len(args) == 2 or (len(args) == 4 and args[2] in ("--jq", "-q"))


def folder():
    """Where the kept answers are: <state_dir>/gh-etags."""
    return os.path.join(prwatch.settings_or_defaults()["state_dir"], FOLDER)


def kept(path, call):
    """The answer kept for `call` ({"call", "etag", "out"}), or None."""
    try:
        with open(path) as source:
            found = json.load(source)
    except (OSError, ValueError):
        return None
    whole = isinstance(found, dict) and found.get("etag") and isinstance(found.get("out"), str)
    return found if whole and found.get("call") == call else None


def touch(path):
    """Marks a kept answer read now (the clock's now: prune() measures with it)."""
    moment = prwatch.clock().timestamp()
    try:
        os.utime(path, (moment, moment))
    except OSError:
        pass


def keep(path, call, etag, out):
    """Keeps a 200's answer for the next read of `call`, written whole (prwatch.write_text)."""
    try:
        prwatch.write_text(path, json.dumps({"call": call, "etag": etag, "out": out}))
    except OSError:
        return
    touch(path)


def prune(where):
    """Once per process and folder: drops the kept answers (and a killed write's leftover) not read for KEEP_FOR."""
    if where in PRUNED:
        return
    PRUNED.add(where)
    oldest = prwatch.clock().timestamp() - KEEP_FOR
    try:
        names = os.listdir(where)
    except OSError:
        return
    for name in names:
        try:
            if os.path.getmtime(os.path.join(where, name)) < oldest:
                os.remove(os.path.join(where, name))
        except OSError:
            pass


def head(stdout):
    """What gh -i printed: (status, its ETag or None, the body after the head); None without a head (no answer)."""
    found = HEAD.match(stdout or "")
    if not found:
        return None
    etag = ETAG.search(found.group(0))
    return int(found.group(1)), etag.group(1) if etag else None, stdout[found.end():]


class Read:
    """One plain REST read, asked with the ETag of its last answer: `args` to run gh with, answer() what it gave."""

    def __init__(self, host, args):
        self.call = [host, *map(str, args)]
        name = hashlib.sha256(json.dumps(self.call).encode()).hexdigest()[:32]
        self.path = os.path.join(folder(), name + ".json")
        prune(os.path.dirname(self.path))
        self.kept = kept(self.path, self.call)
        self.args = [*args, "-i", *(["-H", f"If-None-Match: {self.kept['etag']}"] if self.kept else [])]

    def answer(self, result):
        """gh's finished process as the call without -i gives it, the head taken off: a 304 is the kept answer
        (exit 0; gh exits 1 on it), a 200 with an ETag is kept for the next. No head (the network failed before
        GitHub answered): as it is."""
        answered = head(result.stdout)
        if not answered:
            return result
        status, etag, body = answered
        if status == 304 and self.kept:
            touch(self.path)
            return subprocess.CompletedProcess(result.args, 0, self.kept["out"], "")
        if status == 200 and result.returncode == 0 and etag:
            keep(self.path, self.call, etag, body)
        return subprocess.CompletedProcess(result.args, result.returncode, body, result.stderr)


def conditional(host, args):
    """A Read for a plain REST read, else None: the call goes as it is."""
    return Read(host, args) if plain_read(args) else None
