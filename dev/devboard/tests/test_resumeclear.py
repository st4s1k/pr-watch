"""hooks/resume-after-clear.py: after /clear in the pr-watch-dev session, the hook sends "resume" as the first message
and hands Claude the top block of resume-here.md. Other sessions get nothing. The records sit in a temp
CLAUDE_CONFIG_DIR.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_resumeclear.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(os.path.dirname(os.path.dirname(HERE)), "hooks", "resume-after-clear.py")

NOTES = """# Now (2026-10-20 ~22:45, pr-watch-dev, before /clear)

- Cron ae49b8ae checks the PRs.
- Waits for the maintainer: the state map mockup.

## Earlier

- 17:35 an old line.

# Now (2026-10-19 ~15:50, pr-watch-dev)

- older still.
"""


class ResumeAfterClear(unittest.TestCase):
    def setUp(self):
        self.cfg = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.cfg, "sessions"))
        self.notes = os.path.join(self.cfg, "resume-here.md")
        with open(self.notes, "w") as f:
            f.write(NOTES)

    def tearDown(self):
        shutil.rmtree(self.cfg)

    def record(self, pid, sid, name):
        with open(os.path.join(self.cfg, "sessions", f"{pid}.json"), "w") as f:
            json.dump({"pid": pid, "sessionId": sid, "name": name}, f)

    def run_it(self, sid="new-id", source="clear"):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.cfg)
        hook = {"hook_event_name": "SessionStart", "source": source, "session_id": sid}
        r = subprocess.run([sys.executable, SCRIPT, self.notes], input=json.dumps(hook), capture_output=True,
                           text=True, env=env)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)["hookSpecificOutput"] if r.stdout.strip() else {}

    def test_the_dev_session_resumes_by_itself_with_the_top_block_only(self):
        self.record(4242, "new-id", "pr-watch-dev")
        out = self.run_it()
        self.assertEqual(out["hookEventName"], "SessionStart")
        self.assertEqual(out["initialUserMessage"], "resume")
        self.assertIn("Cron ae49b8ae checks the PRs.", out["additionalContext"])
        self.assertIn("the state map mockup", out["additionalContext"])
        self.assertNotIn("an old line", out["additionalContext"])
        self.assertNotIn("older still", out["additionalContext"])

    def test_a_record_not_yet_on_the_new_id_is_found_by_its_process(self):
        self.record(os.getpid(), "old-id", "pr-watch-dev")      # this test runs the hook: its process is an ancestor
        self.assertEqual(self.run_it()["initialUserMessage"], "resume")

    def test_another_session_gets_nothing(self):
        self.record(4242, "new-id", "API-4664 · Implementing")
        self.assertEqual(self.run_it(), {})

    def test_only_after_clear(self):
        self.record(4242, "new-id", "pr-watch-dev")
        self.assertEqual(self.run_it(source="startup"), {})


if __name__ == "__main__":
    unittest.main()
