#!/usr/bin/python3
"""A throwaway HOME with fake gh, launchctl, osascript, swiftc, lipo, terminal-notifier, open, brew, tmux and
claude, a fake-cargo a test passes as CARGO, and a codesign that is the real one but can name a team.

Nothing inside it can reach GitHub or launchd: tests/fake-gh is first on PATH and PR_WATCH_LAUNCHCTL points at
the fake launchctl; HOME is a new temporary folder (the real gh finds no login there either).

As a command, to try the dashboard or the wizard by hand:
    tests/sandbox.py [--scenario default] [--no-config] [--keep] -- <command ...>
    tests/sandbox.py --keep -- /usr/bin/python3 dashboard/server.py            # dashboard, fixture PRs
    tests/sandbox.py --keep --no-config -- /usr/bin/python3 dashboard/server.py --setup   # the wizard
The server prints its URL; open it in a browser. --keep leaves the folder (its path is printed first).

In tests:  with Sandbox() as box: box.run(["./install.sh", "--check"]); box.mutations()
box.install() is ./install.sh --no-app --no-wait with the watcher loaded but not run: the first sandbox of a run that
starts this way runs it, the others get a copy of what it did (tests/installs.py).
The fixtures' times ({{now-5m}}) count back from the sandbox's start (box.filled), or from Sandbox(at=<an aware
datetime>) (the README pictures).
Reference repos (config "reference_repos"): box.reference_repo(name, files) makes a local bare "remote" and a clone
of it; box.push_to(name, files) is someone else's push to that remote.
Team presets: PR_WATCH_PRESETS is <home>/presets.json, missing until a test copies tests/fixtures/presets.json there
(box.presets()), so the real presets/default-presets.json is never read and the setup page has no "Your team" box.

Nothing is left behind: close() stops the servers and every job the fake launchctl started, then deletes the
folder. A test stopped by Ctrl-C or SIGTERM skips its cleanups: then every sandbox still open is closed on the way
out. PYTHONDONTWRITEBYTECODE=1 keeps a Python child from writing its bytecode cache into
~/Library/Caches (Apple's python3 does that) after the folder is gone.

Each sandbox has dashboard ports of its own (PR_WATCH_DASH_PORTS) that no other sandbox takes, in this process
or another one (tests/run.sh runs tests side by side, and another checkout may run its tests at the same time):
a test that stops a server and starts it again gets the same port back.
"""
import atexit
import contextlib
import fcntl
import glob
import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from datetime import datetime, timedelta, timezone

import browser                                        # its PATIENCE: how long any wait of a test may take
import budget
import bytecode
import installs

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
from core.files import locked  # noqa: E402  # pr-watch's own lock on a state file: put_state() takes it too
from statefolder import api as statefolder  # noqa: E402
FAKE_BIN = os.path.join(TESTS, "fake-gh")
FIXTURES = os.path.join(TESTS, "fixtures")
PLACEHOLDER = re.compile(r"\{\{(now|hhmm)(?:-(\d+)([smh]))?\}\}")
PORT_BLOCKS = range(40000, 49152, 10)                 # below 49152, where macOS starts the ports it picks by itself
OPEN = set()                                          # the sandboxes not closed yet
LOOKS = {"--help", "-h", "--check", "--dry-run"}         # install.sh options that install nothing
AUTHOR = {"GIT_AUTHOR_NAME": "Test Author", "GIT_AUTHOR_EMAIL": "author@example.com",   # the sandbox HOME has no
          "GIT_COMMITTER_NAME": "Test Author", "GIT_COMMITTER_EMAIL": "author@example.com"}   # git config
GIT = ["git", "-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "init.defaultBranch=main",
       "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"]   # git as a test runs it outside a sandbox's HOME

# A module run alone, not by tests/run.sh (tests/parallel.py gives each job a log): notify() in this process writes
# to a log too, never to the Mac's screen.
if not os.environ.get("PR_WATCH_NOTIFIER_LOG"):
    NOTICES = tempfile.mkdtemp(prefix="pr-watch-notices-")
    atexit.register(shutil.rmtree, NOTICES, True)
    os.environ.update(PR_WATCH_NOTIFIER_LOG=os.path.join(NOTICES, "notifications.log"), PR_WATCH_NO_SYSTEM_NOTIFIER="1")


def fill(text, values, at=None):
    def when(found):
        moment = at or datetime.now(timezone.utc)
        if found.group(2):
            unit = {"s": "seconds", "m": "minutes", "h": "hours"}[found.group(3)]
            moment -= timedelta(**{unit: int(found.group(2))})
        return moment.strftime("%H:%M") if found.group(1) == "hhmm" else moment.strftime("%Y-%m-%dT%H:%M:%SZ")
    text = PLACEHOLDER.sub(when, text)
    for key, value in values.items():
        text = text.replace("{{" + key + "}}", value)
    return text


def port_block():
    """A socket on the first port of a block of ten that are all free. While it is open, no other sandbox, in any
    process, takes that block: its other nine ports are this sandbox's own."""
    for first in PORT_BLOCKS:
        guard = socket.socket()
        try:
            guard.bind(("127.0.0.1", first))
            for port in range(first + 1, first + 10):     # not in use, e.g. by a dashboard an interrupted run left
                with socket.socket() as probe:
                    probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)     # as the server binds
                    probe.bind(("127.0.0.1", port))
            return guard
        except OSError:
            guard.close()
    raise RuntimeError(f"no free block of ports between {PORT_BLOCKS[0]} and {PORT_BLOCKS[-1] + 9}")


def write_whole(path, data, spare=None, indent=None):
    """`data` as JSON at `path`, whole or not at all, as pr-watch saves its own files: written under another name (in
    the folder `spare`, else beside it), then moved over it. A running dashboard, watcher or fake gh that reads it
    meanwhile sees the file as it was, never an empty or half-written one: prwatch.read_state keeps a state file that
    does not parse as <file>.broken and starts again without it, and the fake gh fails on a fixture that does not."""
    replace_whole(path, lambda out: json.dump(data, out, indent=indent), spare)


def set_clock(path, moment):
    """The tests' clock file (PR_WATCH_NOW=<file>: prwatch.clock() reads it at every look of a running loop, watcher or
    dashboard) set to `moment` (an ISO stamp, or a datetime in UTC), whole. Written in place, a look between the
    truncate and the write found it empty and clock() took the Mac's real time: a review's status loop then set its
    next try 10 days after the test's clock. The one way the tests write a clock file (test_architecture's guard)."""
    stamp = moment if isinstance(moment, str) else moment.strftime("%Y-%m-%dT%H:%M:%SZ")
    replace_whole(path, lambda out: out.write(stamp))


def replace_whole(path, write, spare=None):
    """write(out) into a file under another name (in the folder `spare`, else beside it), then moved over `path`."""
    temporary = os.path.join(spare or os.path.dirname(path), os.path.basename(path) + ".test.tmp")
    with open(temporary, "w") as out:
        write(out)
    os.replace(temporary, path)


class Sandbox:
    def __init__(self, scenario="default", config=True, seed=True, at=None):
        self.filled = at or datetime.now(timezone.utc).replace(microsecond=0)   # what {{now-5m}} counts back from
        self.home = os.path.realpath(tempfile.mkdtemp(prefix="pr-watch-sandbox-"))
        self.processes = []
        self.closers = []                                 # what closes with it: its pages (tests/browser.py)
        self.ports = None
        OPEN.add(self)
        try:
            self.setup(scenario, config, seed)
        except BaseException:
            self.close()
            raise

    def setup(self, scenario, config, seed):
        self.id = re.sub(r"[^A-Za-z0-9]", "", os.path.basename(self.home))[-8:].lower()
        self.fake = os.path.join(self.home, ".fake-gh")
        self.state = os.path.join(self.home, "state")
        self.config = os.path.join(self.state, "config.json")   # the state folder is the config's own (core/home.py)
        self.tmp = os.path.join(self.home, "tmp")
        self.values = {"sandbox": self.home, "id": self.id}
        source = os.path.join(FIXTURES, scenario)
        os.makedirs(os.path.join(self.fake, "fixtures"))
        os.makedirs(self.tmp)
        for name in ("hosts.json", "repos"):
            self.copy(os.path.join(source, name), os.path.join(self.fake, "fixtures", name))
        if seed and os.path.isdir(os.path.join(source, "state-seed")):
            self.copy(os.path.join(source, "state-seed"), self.state)
            for name in ("events", "actions"):
                seeded = os.path.join(self.state, name + ".txt")
                if os.path.exists(seeded):
                    os.replace(seeded, os.path.join(self.state, name + ".log"))
        if config:
            self.copy(os.path.join(source, "config.template.json"), self.config)
        self.ports = port_block()
        first = self.ports.getsockname()[1]
        self.env = {
            "HOME": self.home, "USER": os.environ.get("USER", "tester"), "LANG": "en_US.UTF-8", "TMPDIR": self.tmp,
            "PATH": f"{FAKE_BIN}:/usr/bin:/bin:/usr/sbin:/sbin",
            "PR_WATCH_CONFIG": self.config, "PR_WATCH_LAUNCHCTL": os.path.join(FAKE_BIN, "launchctl"),
            "PR_WATCH_NO_SYSTEM_NOTIFIER": "1", "PR_WATCH_LOCAL_REMOTES_ONLY": "1",
            "PR_WATCH_REVIEW_PATTERN": "no-review-runs-in-the-sandbox-" + self.id,
            "PR_WATCH_FIRST_CHECK_TIMEOUT": "30", "FAKE_GH_LOGIN_DELAY": "0.5",
            "PR_WATCH_BACKOFF": "0",                    # a GitHub call that fails on the network is tried again at once
            "PR_WATCH_DASH_PORTS": f"{first + 1}-{first + 9}",
            "PR_WATCH_PRESETS": os.path.join(self.home, "presets.json"),   # no team presets unless a test puts some
            "PR_WATCH_TAILSCALE": os.path.join(self.home, "no-such-command"),   # the old phone cleanup: never the Mac's
            "PR_WATCH_NETWORK": os.path.join(self.home, "network.json"),   # never the Mac's own network (network())
            "PR_WATCH_CLAUDE_URL": "file:///dev/null",  # Claude's servers answer, never the real ones (bin/health/)
            "PR_WATCH_PAUSE_SECONDS": "0",              # paused for the network: each cycle asks the health check
            "PR_WATCH_PHONE_EVERY": "0.5",
            "PYTHONDONTWRITEBYTECODE": "1",             # no late ~/Library/Caches/com.apple.python write
            **bytecode.environment(),                        # the run's compiled modules (tests/bytecode.py)
        }

    def copy(self, source, target):
        if os.path.isdir(source):
            for folder, _, files in os.walk(source):
                for name in files:
                    path = os.path.join(folder, name)
                    self.copy(path, os.path.join(target, os.path.relpath(path, source)))
            return
        os.makedirs(os.path.dirname(target), exist_ok=True)
        with open(source) as src, open(target, "w") as out:
            out.write(fill(src.read(), self.values, self.filled))

    # ---------- running things ----------
    def run(self, command, timeout=120, env=None, cwd=REPO, stdin=None):
        if os.path.basename(command[0]) == "install.sh" and not LOOKS.intersection(command[1:]):
            budget.count("installs")
        return subprocess.run(command, cwd=cwd, env=dict(self.env, **(env or {})), capture_output=True, text=True,
                              timeout=timeout, input=stdin)

    def install(self, *options, env=None):
        """./install.sh with `options` (by default --no-app --no-wait) and `env` on top of the sandbox's (by default
        FAKE_LAUNCHCTL_NO_RUN: the watcher is loaded, not run), or a copy of the same install (tests/installs.py)."""
        return installs.install(self, options or installs.DEFAULT, env)

    def on_close(self, close):
        """close() runs when the sandbox closes, before its processes stop: a page on its dashboard."""
        self.closers.append(close)

    def config_of(self, env=None, repo=REPO):
        """The config file the copy of pr-watch at `repo` reads with `env` on top of the sandbox's: $PR_WATCH_CONFIG,
        or when that is empty (as the app starts its own copy), the copy's default, asked of the copy itself
        (`prwatch.py config-path`: ~/.pr-watch/config.json of the sandbox's HOME, for an app and a checkout)."""
        named = dict(self.env, **(env or {})).get("PR_WATCH_CONFIG")
        if named:
            return named
        asked = self.run(["/usr/bin/python3", "-B", os.path.join(repo, "bin", "prwatch.py"), "config-path"], env=env)
        if asked.returncode:
            raise RuntimeError(f"the copy at {repo} did not say its config: {asked.stdout}{asked.stderr}")
        return asked.stdout.strip()

    def config_reads(self, env=None, repo=REPO):
        """True when the config that copy reads (config_of) is there and parses: else no check could run either."""
        try:
            with open(self.config_of(env, repo)) as source:
                return isinstance(json.load(source), dict)
        except (OSError, ValueError):
            return False

    def read_cards(self, env=None, repo=REPO):
        """The cards' read the watcher's check makes (bin/cardread.py, with the look's reasons), alone: the dashboard
        draws what it wrote and never reads GitHub for the cards itself. After a change on the fake GitHub, a test
        that wants the cards to follow calls it, as the next check would."""
        script = os.path.join(repo, "bin", "cardread.py")
        if not os.path.exists(script):                    # a copy from before one reader: its server reads itself
            return None
        done = self.run(["/usr/bin/python3", script], env=env)
        if "cards read:" not in done.stdout:
            raise RuntimeError(f"the cards' read did not run: {done.stdout}{done.stderr}")
        return done

    def start_server(self, *args, env=None, repo=REPO, cards=True):
        """Starts dashboard/server.py of this repo, or of another copy; returns (process, base URL, token). cards: the
        check's read of the cards first (read_cards), when that server has a config: a server only draws what a check
        read."""
        if cards and "--setup" not in args and self.config_reads(env, repo):
            self.read_cards(env=env, repo=repo)
        budget.count("server_starts")
        proc = subprocess.Popen(["/usr/bin/python3", os.path.join(repo, "dashboard", "server.py"), *args], cwd=repo,
                                env=dict(self.env, **(env or {})), stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                text=True, start_new_session=True)
        self.processes.append(proc)
        line = proc.stdout.readline().strip()
        found = re.match(r"(http://127\.0\.0\.1:\d+)/(?:setup)?\?t=(\S+)", line)
        if not found:
            raise RuntimeError(f"server did not print its URL: {line!r}")
        return proc, found.group(1), found.group(2)

    def serve(self, *args, env=None):
        """start_server(), then its own start waited out (settled()): (process, base URL, token, the page's URL)."""
        proc, base, token = self.start_server(*args, env=env)
        self.settled(base, token)
        return proc, base, token, f"{base}/?t={token}"

    @staticmethod
    def settled(base, token, quiet=2):
        """Waits until a server's own start is over (the marks it tidies): its event stream says nothing for `quiet`
        s. A test that then sets the page's state by hand meets no change the server announced."""
        urllib.request.urlopen(f"{base}/api/status?t={token}", timeout=browser.PATIENCE).read()
        address = urllib.parse.urlparse(base)
        connection = http.client.HTTPConnection(address.hostname, address.port, timeout=quiet)
        try:
            connection.request("GET", f"/api/stream?t={token}")
            answer, end = connection.getresponse(), time.time() + browser.PATIENCE
            while time.time() < end and answer.readline():
                pass
        except socket.timeout:
            pass                                          # quiet
        finally:
            connection.close()

    def stop(self, proc):
        try:
            os.killpg(proc.pid, signal.SIGTERM)
            proc.wait(timeout=10)
        except (ProcessLookupError, PermissionError, subprocess.TimeoutExpired):   # EPERM: it ended (an uninstall stopped it)
            proc.poll()
        if proc.stdout:
            proc.stdout.close()

    def wait_for(self, check, timeout=None, step=0.25):
        """The check's first truthy value, as soon as it holds. A busy Mac (the suite at TEST_JOBS=6 and a build
        beside it) runs everything slower, so a wait for something to happen gives up only after browser.PATIENCE
        seconds, also when the test names less (a longer timeout counts); None then, counted (tests/budget.py) and
        its line said: a wait given up cost its whole time. Only within() says that something did not happen in a
        time."""
        value = self.within(check, max(timeout or 0, browser.PATIENCE), step)
        if value is None:
            budget.count("waits_given_up")
            caller = sys._getframe(1)
            print(f"gave up waiting: {os.path.basename(caller.f_code.co_filename)}:{caller.f_lineno}", file=sys.stderr)
        return value

    @staticmethod
    def within(check, seconds, step=0.25):
        """The check's first truthy value within exactly `seconds`, else None: for "nothing happens in that time"."""
        end = time.time() + seconds
        while True:
            value = check()
            if value or time.time() >= end:
                return value or None
            time.sleep(step)

    # ---------- reference repos: a local bare "remote" and a clone of it, as a person would have one ----------
    def git(self, folder, *args):
        result = self.run(["git", "-C", folder, *args], env=AUTHOR)
        if result.returncode != 0:
            raise RuntimeError(f"git {' '.join(args)}: {result.stderr.strip()}")
        return result.stdout.strip()

    def reference_repo(self, name, files):
        """<home>/remotes/<name>.git, a bare repo whose main holds `files` ({path: text}), and a clone of it at
        <home>/code/<name>. Returns the clone's folder."""
        remote, clone = os.path.join(self.home, "remotes", name + ".git"), os.path.join(self.home, "code", name)
        os.makedirs(remote)
        self.git(remote, "init", "-q", "--bare", "-b", "main")
        self.push_to(name, files, "first")
        self.git(self.home, "clone", "-q", remote, clone)
        return clone

    def push_to(self, name, files, message="upstream change"):
        """Someone else's push: a new commit on main of <name>'s remote that writes `files`. Returns its sha."""
        work = os.path.join(self.home, "pushers", name)
        if not os.path.isdir(work):
            os.makedirs(work)
            self.git(work, "init", "-q", "-b", "main")
        for path, content in files.items():
            os.makedirs(os.path.dirname(os.path.join(work, path)), exist_ok=True)
            with open(os.path.join(work, path), "w") as out:
                out.write(content)
        self.git(work, "add", "-A")
        self.git(work, "commit", "-q", "-m", message)
        self.git(work, "push", "-q", os.path.join(self.home, "remotes", name + ".git"), "main")
        return self.git(work, "rev-parse", "HEAD")

    def presets(self):
        """The test team presets (tests/fixtures/presets.json: Rockets with acme/api, acme/web and acme/jobs, Moons
        with acme/tools), and the repos acme/jobs and acme/tools the fake gh can read."""
        self.copy(os.path.join(FIXTURES, "presets.json"), self.env["PR_WATCH_PRESETS"])
        for full in ("acme/jobs", "acme/tools"):
            self.readable_repo(full)

    # ---------- what happened ----------
    def lines(self, name):
        try:
            with open(os.path.join(self.fake, name)) as log:
                return [json.loads(line) for line in log if line.strip()]
        except FileNotFoundError:
            return []

    def mutations(self):
        return self.lines("mutations.log")

    def calls(self):
        return self.lines("calls.log")

    def unhandled(self):
        return [call for call in self.calls() if call.get("unhandled")]

    def launchctl(self):
        return [entry["args"] for entry in self.lines("launchctl.log")]

    def notifications(self):
        return self.lines("terminal-notifier.log")

    def tmux(self):
        return [entry["args"] for entry in self.lines("tmux.log")]

    def prompts(self, start, count=1):
        """The first prompts the sessions' Claude Code got that begin with `start`, oldest first, once `count` came
        (claude.log: tmux's command holds only the file each is read from, bin/firstprompt.py); None when they did
        not."""
        def came():
            said = [entry["args"][0] for entry in self.lines("claude.log")
                    if entry.get("args") and str(entry["args"][0]).startswith(start)]
            return said if len(said) >= count else None
        return self.wait_for(came, step=0.1)

    def network(self, facts=None):
        """The network the dashboard sees (bin/phone/phone.py local_network): facts, or {} for none. Whole: the server
        reads it every 0.5 s, and an empty file is no network."""
        write_whole(self.env["PR_WATCH_NETWORK"], facts or {})

    def read(self, *parts):
        if parts == ("config.json",):                     # the config sits in the state folder
            parts = ("state", "config.json")
        with open(os.path.join(self.home, *parts)) as source:
            return source.read()

    def state_file(self, name):
        path = os.path.join(self.state, name)
        if not os.path.exists(path):
            return ""
        with open(path) as source:
            return source.read()

    # ---------- changing the fixtures ----------
    @contextlib.contextmanager
    def fake_gh_lock(self):
        """The fake gh's own lock (tests/fake-gh/fakegh.py, Locked): it reads, changes and writes a fixture under it (a
        review posted, a comment, a thread resolved)."""
        with open(os.path.join(self.fake, ".lock"), "w") as handle:
            fcntl.flock(handle, fcntl.LOCK_EX)
            yield

    def change_fixture(self, path, change, spare=None):
        """change(data) on the fixture at `path`, under the fake gh's lock, then written whole: a review session's
        gh that read the file before the test's change and writes it after (the lock it posts, about when the test
        sees it in mutations.log) never writes back what it read, and the test's change is never lost."""
        with self.fake_gh_lock():
            with open(path) as source:
                data = json.load(source)
            change(data)
            write_whole(path, data, spare=spare)

    def flaky(self, *entries):
        """fixtures/flaky.json, the calls that fail next ({"match", "times", "error"}: tests/fake-gh/fakegh.py), under
        the fake gh's lock and whole: a gh that counts a try down meanwhile never reads it empty (it dies on that) and
        never writes back what it read before the test's entries."""
        with self.fake_gh_lock():
            write_whole(os.path.join(self.fake, "fixtures", "flaky.json"), list(entries))

    def releases(self, full, entries):
        """fixtures/releases/<owner>__<name>.json, the repo's releases as GitHub lists them, under the fake gh's lock
        and whole (a quick look for an update reads it meanwhile). Returns its path."""
        folder = os.path.join(self.fake, "fixtures", "releases")
        os.makedirs(folder, exist_ok=True)
        path = os.path.join(folder, full.replace("/", "__") + ".json")
        with self.fake_gh_lock():
            write_whole(path, list(entries))
        return path

    def hosts(self, change):
        self.change_fixture(os.path.join(self.fake, "fixtures", "hosts.json"), change)

    def readable_repo(self, full, host="github.com"):
        """A repo with no PRs that the fake gh can read on `host`."""
        write_whole(os.path.join(self.fake, "fixtures", "repos", full.replace("/", "__") + ".json"),
                    {"host": host, "full_name": full, "default_branch": "main", "private": True,
                     "main_sha": "c1" * 20, "permissions": {"push": True, "pull": True}, "prs": [], "reviews": {},
                     "runs": {}, "issue_comments": {}, "review_comments": {}}, spare=os.path.join(self.fake, "fixtures"))

    def repo(self, full, change):
        self.change_fixture(os.path.join(self.fake, "fixtures", "repos", full.replace("/", "__") + ".json"), change,
                            spare=os.path.join(self.fake, "fixtures"))   # the fake gh reads every file in repos/

    def edit_config(self, change):
        with open(self.config) as source:
            data = json.load(source)
        change(data)
        write_whole(self.config, data, indent=2)

    def put_state(self, name, data):
        """A JSON file of the state folder written as pr-watch writes it: under its lock (core/files.py), then whole.
        For a file pr-watch changes under <file>.lock (background/queue.json, background/sessions.json): a running
        dashboard or watcher that reads, changes and writes it meanwhile (a start step taking its PR off the queue)
        never writes back what it read before the test's data. For any state file a running dashboard reads
        (rebase/<repo>.json): a reader never sees half of it (write_whole())."""
        path = os.path.join(self.state, name)
        with locked(path):
            write_whole(path, data)

    def background_on(self):
        """Background review sessions on: auto_review.background, and a pr-review skill in ~/.claude/skills (a stub:
        the fake claude does the pass). No wait for a quiet PR (quiet_minutes 0): a pass starts at the check that
        queued it; the tests of the wait set it. Your own api #199 counts as seen at its fixture head (its first private
        review was decided already: bin/selfnews.py's <pr>.seen.json), so no private pass runs beside the others;
        the tests of that first review take it away (mine_unseen())."""
        self.edit_config(lambda c: c["auto_review"].update(background=True, quiet_minutes=0))
        seen = os.path.join(self.state, "self-review", "api")
        os.makedirs(seen, exist_ok=True)
        with open(os.path.join(seen, "199.seen.json"), "w") as out:
            json.dump({"head": "1990000000000000000000000000000000000199"}, out)
        skill = os.path.join(self.home, ".claude", "skills", "pr-review")
        os.makedirs(skill, exist_ok=True)
        with open(os.path.join(skill, "SKILL.md"), "w") as out:
            out.write("---\nname: pr-review\n---\nA stub for the tests.\n")

    def mine_unseen(self):
        """Your own api #199 as a PR never seen: the next check decides its first private review."""
        os.remove(os.path.join(self.state, "self-review", "api", "199.seen.json"))

    def jobs(self):
        """The pids of the jobs the fake launchctl started (bootstrap with RunAtLoad, kickstart), and of the sessions the
        fake tmux started, and the status loops `watch-prs.py start-pass` started (each leads its own session too)."""
        pids = []
        for name in ("launchd", "tmux"):
            try:
                with open(os.path.join(self.home, ".fake-gh", name, "pids")) as listed:
                    pids += [int(line) for line in listed if line.strip().isdigit()]
            except OSError:
                pass
        for kept in glob.glob(os.path.join(self.state, "background", "*", "status.pass.json")):
            try:
                with open(kept) as source:
                    pid = json.load(source).get("pid")
            except (OSError, ValueError):
                continue
            if isinstance(pid, int):
                pids.append(pid)
        return pids

    def stop_jobs(self, timeout=10):
        """Stops those jobs (each leads its own session) and waits until they are gone: a watcher cycle that
        is still running would write into the folder after it was deleted."""
        stop_all(self.jobs(), timeout)

    def at_prompt(self, name, session):
        """Claude Code's session list shows tmux window `name` as the idle session `session` with no socket, and its
        screen ends in an empty prompt: the one door (reviews.tell) types into such a window. A session the list
        does not show is not reached."""
        sleeper = subprocess.Popen(["sleep", "300"])
        self.processes.append(sleeper)
        folder = os.path.join(self.home, ".claude", "sessions")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, f"{sleeper.pid}.json"), "w") as out:
            json.dump({"pid": sleeper.pid, "sessionId": session, "cwd": self.home, "name": name, "status": "idle",
                       "tmux": name}, out)
        with open(os.path.join(self.fake, "tmux", f"{name}.out"), "a") as pane:
            pane.write("\n❯ \n")

    def close(self, keep=False):
        """Stops everything and removes the home; a state folder path the table does not list fails it at the end."""
        closers, self.closers = self.closers, []
        left = []
        try:
            for closer in closers:
                closer()
        finally:                                          # a page that failed to close stops nothing here
            detached = descendants([proc.pid for proc in self.processes] + self.jobs())
            for proc in self.processes:
                self.stop(proc)
            self.processes = []
            self.stop_jobs()
            stop_all(detached)
            if self.ports:
                self.ports.close()
            if not keep:
                left = statefolder.unlisted(self.state)
                browser.remove_whole(self.home)
            OPEN.discard(self)
        if left:
            raise AssertionError("PR Watch wrote paths no rule lists: " + ", ".join(left)
                                 + ". Add each to bin/statefolder/table.py with its owner and lifetime.")

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


def close_open():
    """Closes every sandbox still open, and no second Ctrl-C stops that halfway."""
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    for box in list(OPEN):
        try:
            box.close()
        except AssertionError as unlisted:             # the test that left the path reports it; every box still closes
            print(unlisted, file=sys.stderr)


def interrupted(signum, frame):
    """Ctrl-C (it reaches every job of tests/run.sh) or SIGTERM. The test's cleanups do not run then, and the
    servers it started, each in a session of its own, would go on writing into its sandbox: so every sandbox still
    open is closed on the way out."""
    atexit.register(close_open)
    raise KeyboardInterrupt


signal.signal(signal.SIGINT, interrupted)
signal.signal(signal.SIGTERM, interrupted)


def descendants(pids):
    """Every process started under `pids`, at any depth, also one in a session of its own (a dashboard's
    threadcarry.py run and its clone outlived the test and wrote its sandbox folder again, 2026-10-15)."""
    listed = subprocess.run(["ps", "-A", "-o", "pid=,ppid="], capture_output=True, text=True).stdout
    children = {}
    for line in listed.splitlines():
        pid, parent = (int(word) for word in line.split())
        children.setdefault(parent, []).append(pid)
    found, left = [], list(pids)
    while left:
        for child in children.get(left.pop(), []):
            found.append(child)
            left.append(child)
    return found


def stop_all(pids, timeout=10):
    """Stops each process with its group (a process that leads a session leads its group) and waits until each is
    gone."""
    for pid in pids:
        try:
            os.killpg(pid, signal.SIGTERM)
        except (ProcessLookupError, PermissionError):     # no group of its own: the process alone
            with contextlib.suppress(ProcessLookupError, PermissionError):
                os.kill(pid, signal.SIGTERM)
    end = time.time() + timeout
    for pid in pids:
        while time.time() < end and alive(pid):
            time.sleep(0.05)


def alive(pid):
    """Whether the process runs. One that ended but its parent (often this test) has not waited for yet is not: kill(0)
    still finds it, and a wait for it to end gave up only after browser.PATIENCE (60 s) for nothing."""
    try:
        os.kill(pid, 0)
        os.getpgid(pid)                                   # macOS: no group for an ended, unreaped process
        return True
    except ProcessLookupError:
        return False
    except PermissionError:                               # the pid was reused by someone else's process
        return False


def main():
    args = sys.argv[1:]
    if "--" not in args:
        sys.exit(__doc__)
    split = args.index("--")
    options, command = args[:split], args[split + 1:]
    scenario = options[options.index("--scenario") + 1] if "--scenario" in options else "default"
    box = Sandbox(scenario, config="--no-config" not in options)
    keep = "--keep" in options
    print(f"sandbox: {box.home}" + (" (kept)" if keep else ""), file=sys.stderr, flush=True)
    try:
        result = subprocess.run(command, cwd=REPO, env=box.env)
        code = result.returncode
    except KeyboardInterrupt:
        code = 130
    finally:
        box.close(keep=keep)
    sys.exit(code)


if __name__ == "__main__":
    main()
