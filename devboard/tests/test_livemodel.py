"""runner/live.py keeps the model and effort of Claude Code's init event beside a session's answer (<answer>.model,
<answer>.effort), for the board's "default (Opus 5.5)" (hooks/reader/defaultmodel.ts, its tests in
reader-defaultmodel.test.ts). A temp folder, a made-up stream: nothing real is read.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(os.path.dirname(HERE))


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


class Live(unittest.TestCase):
    def test_live_py_keeps_the_model_and_effort_of_claude_codes_init_event_beside_the_answer(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "20261007-010000-build.txt")
            stream = "\n".join(json.dumps(e) for e in (
                {"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5", "effort": "xhigh"},
                {"type": "result", "result": "READY abc build", "session_id": "s1"})) + "\n"
            env = dict(os.environ, HOME=d)
            tools = os.path.join(d, "tools")
            os.makedirs(os.path.join(tools, "runner"))
            for name in ("live.py", "paths.py"):
                with open(os.path.join(TOOLS, "runner", name)) as src:
                    write(os.path.join(tools, "runner", name), src.read())
            subprocess.run([sys.executable, os.path.join(tools, "runner", "live.py"), out, "build"], input=stream, text=True,
                           capture_output=True, env=env, check=True)
            with open(out + ".model") as f:
                self.assertEqual(f.read(), "claude-opus-5-5\n")
            with open(out + ".effort") as f:
                self.assertEqual(f.read(), "xhigh\n")
            with open(out) as f:
                self.assertEqual(f.read(), "READY abc build\n")


if __name__ == "__main__":
    unittest.main()
