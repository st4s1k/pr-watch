"""The Usage tab's test scene: a Claude folder of its own, a kit with the feature plugged in, PR Watch's passes and
their logs (units: a reply of N output tokens on Opus is 5 N)."""
import json
import os
import sys
import tempfile
import time
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from errors import api as errors  # noqa: E402
from planusage import api  # noqa: E402
from reviews import api as reviews  # noqa: E402
from kit import Kit  # noqa: E402

GOOD = {"week": 37.0, "week_reset": "2026-10-08T08:00:00+00:00", "window": 52.0,
        "window_reset": "2026-10-06T13:00:00+00:00"}
ON = {"usage": {"read": True}}


class Scene(unittest.TestCase):
    """setUp, kit(), log() and pass_of(): what the tests of the tab share."""

    def setUp(self):
        self.claude = tempfile.TemporaryDirectory()
        self.addCleanup(self.claude.cleanup)
        for patch in (mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.claude.name, "TZ": "UTC"}),):
            patch.start()
            self.addCleanup(patch.stop)
        time.tzset()
        self.addCleanup(time.tzset)

    def kit(self, config=ON, plan=(GOOD,), at=None):
        kit = Kit(**({"at": at} if at else {}), config=config, plan=list(plan)).plug(errors, api)
        self.addCleanup(kit.close)
        return kit

    def log(self, name, *replies):
        """A Claude Code log of these replies, each (time, output tokens, model)."""
        folder = os.path.join(self.claude.name, "projects", "-some-folder")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, f"{name}.jsonl"), "w") as out:
            for number, (stamp, tokens, model) in enumerate(replies):
                out.write(json.dumps({"type": "assistant", "requestId": f"r{number}", "timestamp": stamp,
                                      "message": {"id": f"m{number}", "model": model, "content": [],
                                                  "usage": {"output_tokens": tokens}}}) + "\n")

    def pass_of(self, kit, session, kind="full", model="opus"):
        reviews.session_started(kit.config(), {"tmux": f"pr-{session}", "session": session, "repo": "web", "pr": 1,
                                               "kind": kind, "model": model, "effort": "high"}, kit.clock(), "review")
