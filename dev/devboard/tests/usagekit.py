"""The usage tests' shared parts (test_usagegate.py, test_usagetenths.py): a copy of usage/ and runner/paths.py in a
temp folder, a temp HOME and state/, a made-up `security` on PATH (no keychain, so no network), the live reading
written beside usage.py, the session logs under the temp HOME: never the live state/."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))
DAY = timedelta(days=1)


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(data if isinstance(data, str) else json.dumps(data))


def read(path):
    with open(path) as f:
        return json.load(f)


class UsageCase(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.d)
        for part, name in (("usage", "usage.py"), ("usage", "tenths.py"), ("usage", "builds.py"), ("usage", "budget.py"),
                           ("usage", "workday.py"), ("usage", "curve.py"), ("usage", "pieces.py"),
                           ("runner", "paths.py")):
            os.makedirs(os.path.join(self.d, part), exist_ok=True)
            shutil.copy(os.path.join(TOOLS, part, name), os.path.join(self.d, part, name))
        write(os.path.join(self.d, "bin", "security"), "#!/bin/bash\nexit 1\n")   # no keychain, so no network
        os.chmod(os.path.join(self.d, "bin", "security"), 0o755)
        self.env = dict(os.environ, HOME=self.d, PATH=os.path.join(self.d, "bin") + ":/usr/bin:/bin")
        self.now = datetime.now(timezone.utc)
        self.state = os.path.join(self.d, "state")

    def reading(self, week, reset, **more):
        """What /usage says now, kept fresh beside usage.py: live() takes it without asking Anthropic. Stamped an hour
        ahead: live() drops a reading over 5 min old, so a test stalled that long (a loaded or sleeping Mac) would find
        none and the gate would let every build through (the auto test failed so once, 2026-10-20 04:10)."""
        write(os.path.join(self.d, "usage", "usage-live.json"), dict({
            "at": (self.now + timedelta(hours=1)).isoformat(), "window": 10.0, "window_reset": (self.now + timedelta(hours=2)).isoformat(),
            "week": float(week), "week_reset": reset.isoformat()}, **more))

    def rule(self, **rule):
        write(os.path.join(self.state, "gate.json"), rule)

    def run_usage(self, *args):
        return subprocess.run([sys.executable, os.path.join(self.d, "usage", "usage.py"), *args],
                              capture_output=True, text=True, env=self.env)

    def gate(self, *figures):
        r = self.run_usage("--gate", *figures)
        return r.returncode, r.stderr

    def fetched(self, week, week_reset):
        """live() now with Anthropic made up to say `week` % and `week_reset` (the kept reading removed first: live()
        would take it): the reading it keeps, as usage-live.json holds it."""
        live = os.path.join(self.d, "usage", "usage-live.json")
        if os.path.exists(live):
            os.remove(live)
        code = ("import sys; sys.path.insert(0, sys.argv[1]); import usage as U; from datetime import datetime\n"
                "U.fetch = lambda: {'window': 1.0, 'window_reset': sys.argv[2], 'week': float(sys.argv[3]),"
                " 'week_reset': sys.argv[4]}\n"
                "U.live(datetime.fromisoformat(sys.argv[2]))")
        r = subprocess.run([sys.executable, "-c", code, os.path.join(self.d, "usage"), self.now.isoformat(), str(week),
                            week_reset.isoformat()], capture_output=True, text=True, env=self.env)
        self.assertEqual(r.returncode, 0, r.stderr)
        return read(live)

    def replies(self, *spent):
        """A session log under the temp HOME: (when, units) each, as output tokens (5 units each); usage.py's cache
        dropped (a log written again within the same second at the same size would read as the one before)."""
        self.log("x", "s", *spent)

    def log(self, project, name, *spent):
        """The log `name` (a session's id, or its subagent's path under it) in the project folder `project`, as
        replies() writes one."""
        lines = [json.dumps({"timestamp": at.isoformat(), "requestId": f"r{i}", "message": {
            "id": f"m{i}", "model": "claude-opus", "usage": {"output_tokens": units / 5}}}) for i, (at, units) in enumerate(spent)]
        write(os.path.join(self.d, ".claude", "projects", project, name + ".jsonl"), "\n".join(lines) + "\n")
        cache = os.path.join(self.d, "usage", "usage-cache.json")
        if os.path.exists(cache):
            os.remove(cache)

    def runner(self, sid, at, label="build"):
        """A runner session's answer file, its id beside it (sessions/<time>-<label>.txt.sid, as runner/live.py writes
        it), named at `at`."""
        write(os.path.join(self.d, "sessions", f"{at.astimezone():%Y%m%d-%H%M%S}-{label}.txt.sid"), sid + "\n")
