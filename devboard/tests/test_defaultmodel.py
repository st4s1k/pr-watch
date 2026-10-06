"""Which model "default" is (board/defaultmodel.py, runner/live.py): the model the latest session of a lane that ran
with no --model ran on (live.py keeps it from Claude Code's init event in <answer>.model, session() the lane in
<answer>.how), else Claude Code's own setting (ANTHROPIC_MODEL in settings.json's env, the environment, then "model"),
else not known; and a model in words. Temp folders, made-up streams: nothing real is read.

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
sys.path.insert(0, os.path.join(TOOLS, "board"))
import defaultmodel as D  # noqa: E402


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)


def answer(folder, stamp, how, lane, model=None):
    write(os.path.join(folder, f"{stamp}-build.txt.how"), f"{how}\n{lane}\n")
    if model:
        write(os.path.join(folder, f"{stamp}-build.txt.model"), model + "\n")


class Words(unittest.TestCase):
    def test_a_model_in_words(self):
        self.assertEqual([D.name(m) for m in ("claude-opus-5-5", "claude-fable-5-1", "claude-sonnet-5-5", "claude-haiku-4-5",
                                              "claude-haiku-4-5-20251001", "claude-opus-5-5[1m]", "opus", "opus[1m]", "", None)],
                         ["Opus 5.5", "Fable 5.1", "Sonnet 5.5", "Haiku 4.5", "Haiku 4.5", "Opus 5.5 1M", "Opus", "Opus 1M", "", ""])


class Sources(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.sessions = os.path.join(self.d, "sessions")
        self.claude = os.path.join(self.d, "claude")
        os.makedirs(self.sessions)

    def test_the_latest_default_session_of_each_lane_says_it(self):
        answer(self.sessions, "20261007-010000", "default · xhigh · workflows off", "runner", "claude-opus-5-1")
        answer(self.sessions, "20261007-020000", "default · xhigh · workflows off", "runner", "claude-opus-5-5")
        answer(self.sessions, "20261007-030000", "opus[1m] · max · workflows off", "runner", "claude-opus-5-5[1m]")  # --model
        answer(self.sessions, "20261007-040000", "default · low · workflows off", "bugs", "claude-fable-5-1")
        answer(self.sessions, "20261007-050000", "default · low · workflows off", "bugs")                  # no init seen yet
        self.assertEqual(D.words(self.sessions, self.claude, {}), {"": "Opus 5.5", "bugs": "Fable 5.1"})

    def test_before_any_such_session_claude_codes_own_setting(self):
        write(os.path.join(self.claude, "settings.json"), json.dumps({"model": "claude-sonnet-5-5"}))
        self.assertEqual(D.words(self.sessions, self.claude, {}), {"": "Sonnet 5.5", "bugs": "Sonnet 5.5"})
        self.assertEqual(D.words(self.sessions, self.claude, {"ANTHROPIC_MODEL": "claude-haiku-4-5"})[""], "Haiku 4.5")
        write(os.path.join(self.claude, "settings.json"),
              json.dumps({"model": "claude-sonnet-5-5", "env": {"ANTHROPIC_MODEL": "claude-opus-5-5"}}))
        self.assertEqual(D.words(self.sessions, self.claude, {"ANTHROPIC_MODEL": "claude-haiku-4-5"})["bugs"], "Opus 5.5")
        answer(self.sessions, "20261007-010000", "default · xhigh · workflows off", "bugs", "claude-fable-5-1")
        self.assertEqual(D.words(self.sessions, self.claude, {}), {"": "Opus 5.5", "bugs": "Fable 5.1"})   # a session first

    def test_neither_not_known_yet(self):
        self.assertEqual(D.words(self.sessions, self.claude, {}), {"": "", "bugs": ""})
        write(os.path.join(self.claude, "settings.json"), "not json")
        self.assertEqual(D.words(self.sessions, self.claude, {})[""], "")


class Live(unittest.TestCase):
    def test_live_py_keeps_the_model_of_claude_codes_init_event_beside_the_answer(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "20261007-010000-build.txt")
            stream = "\n".join(json.dumps(e) for e in (
                {"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5"},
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
            with open(out) as f:
                self.assertEqual(f.read(), "READY abc build\n")


if __name__ == "__main__":
    unittest.main()
