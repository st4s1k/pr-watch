"""Claude Code's own model and effort in words (bin/claudedefaults.py), for Settings' "Default (Opus 5.5)" and
"Default (high)" (bin/reviews/models.py rules()): the env, else settings.json, else (the model) a background
session's transcript, else none; a model's id in words. No sandbox: a temporary Claude Code folder (CLAUDE_CONFIG_DIR) and
state folder, sessions.log written here."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import claudedefaults  # noqa: E402
import settingsread  # noqa: E402


class Case(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="pr-watch-claudedefaults-")
        self.addCleanup(shutil.rmtree, self.home, ignore_errors=True)
        self.claude, state = os.path.join(self.home, ".claude"), os.path.join(self.home, "state")
        os.makedirs(self.claude)
        os.makedirs(state)
        self.config = {"state_dir": state}
        environ = {key: value for key, value in os.environ.items()
                   if key not in ("CLAUDE_CODE_EFFORT_LEVEL", "ANTHROPIC_MODEL")}
        patch = mock.patch.dict(os.environ, dict(environ, CLAUDE_CONFIG_DIR=self.claude), clear=True)
        patch.start()
        self.addCleanup(patch.stop)

    def settings(self, **values):
        with open(os.path.join(self.claude, "settings.json"), "w") as out:
            json.dump(values, out)

    def session(self, session, model, ran_on=None, odd=()):
        """A start in sessions.log, run on `model` (PR Watch's choice), and its transcript's answers on `ran_on`, after
        the lines `odd`."""
        with open(os.path.join(self.config["state_dir"], "sessions.log"), "a") as log:
            log.write(json.dumps({"at": "2026-10-06 14:00", "event": "start", "tmux": "pr-watch-" + session,
                                  "session": session, "model": model}) + "\n")
        if ran_on:
            folder = os.path.join(self.claude, "projects", "-code-repo")
            os.makedirs(folder, exist_ok=True)
            with open(os.path.join(folder, session + ".jsonl"), "w") as transcript:
                for line in (*odd, {"type": "user", "message": {"role": "user", "content": "review"}},
                             {"type": "assistant", "message": {"model": "<synthetic>", "content": []}},
                             {"type": "assistant", "message": {"model": ran_on, "content": []}}):
                    transcript.write(json.dumps(line) + "\n")

    def own(self):
        return claudedefaults.own(self.config)


class Model(Case):
    def test_settings_json_s_model_wins_in_words(self):
        self.session("s1", "default", "claude-sonnet-5-5")
        self.settings(model="claude-opus-5-5")
        self.assertEqual(self.own()["model"], "Opus 5.5")
        self.settings(model="opus[1m]")
        self.assertEqual(self.own()["model"], "Opus", "an alias as Settings' list names it, the context's size left out")

    def test_the_env_wins_over_settings_json_as_in_claude_code(self):
        self.settings(model="claude-opus-5-5", env={"ANTHROPIC_MODEL": "claude-sonnet-5-5"})
        self.assertEqual(self.own()["model"], "Sonnet 5.5", "settings.json's env")
        self.settings(model="claude-opus-5-5")
        with mock.patch.dict(os.environ, {"ANTHROPIC_MODEL": "claude-fable-5-1"}):
            self.assertEqual(self.own()["model"], "Fable 5.1", "this process's env")

    def test_without_one_the_latest_session_on_claude_code_s_own_model_says_it(self):
        self.settings(model="default", effortLevel="high")   # "default": none chosen
        self.session("s1", "default", "claude-sonnet-5-5")
        self.session("s2", "default", "claude-opus-5-5")
        self.session("s3", "opus", "claude-fable-5-1")
        self.assertEqual(self.own()["model"], "Opus 5.5", "the latest on its own model, before a newer one on Opus")

    def test_else_the_latest_on_opus_and_never_one_on_sonnet(self):
        self.session("s1", "opus", "claude-opus-5-5")
        self.session("s2", "sonnet", "claude-sonnet-5-5")
        self.session("s3", "default")                   # its transcript is gone
        self.assertEqual(self.own()["model"], "Opus 5.5")

    def test_a_transcript_s_odd_lines_are_passed_over_and_any_real_model_counts(self):
        self.session("s1", "default", "us.anthropic.claude-opus-5-5-v1:0",
                     odd=("assistant", ["assistant"], {"type": "assistant", "message": "assistant"}))
        self.assertEqual(self.own()["model"], "Opus 5.5", "a line that is no object, or a message that is none")

    def test_only_text_counts_in_settings_json(self):
        self.session("s1", "default", "claude-opus-5-5")
        self.settings(model=["opus"], effortLevel=True, env={"CLAUDE_CODE_EFFORT_LEVEL": 3})
        self.assertEqual(self.own(), {"model": "Opus 5.5", "effort": ""})

    def test_neither_known_says_none(self):
        self.session("s1", "sonnet", "claude-sonnet-5-5")
        self.assertEqual(self.own()["model"], "")
        with open(os.path.join(self.claude, "settings.json"), "w") as out:
            out.write("{not json")
        self.assertEqual(self.own(), {"model": "", "effort": ""}, "a settings.json that does not read: none")

    def test_a_model_s_id_in_words(self):
        self.assertEqual([claudedefaults.name(model) for model in (
            "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-4-5-20251001", "claude-opus-4-20250514", "sonnet",
            "haiku", "us.anthropic.claude-opus-5-5-v1:0", "", None, "some-other-model")],
            ["Opus 5.5", "Sonnet 5.5", "Haiku 4.5", "Opus 4", "Sonnet", "Haiku", "Opus 5.5", "", "", "some-other-model"])


class Effort(Case):
    def test_the_env_then_effort_level_then_none(self):
        self.settings(effortLevel="high")
        self.assertEqual(self.own()["effort"], "high")
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_EFFORT_LEVEL": "medium"}):
            self.assertEqual(self.own()["effort"], "medium", "the env wins, as in Claude Code")
        self.settings(effortLevel="high", env={"CLAUDE_CODE_EFFORT_LEVEL": "max"})
        self.assertEqual(self.own()["effort"], "max", "settings.json's env too")
        self.settings()
        self.assertEqual(self.own()["effort"], "")



class Opening(Case):
    def test_claude_code_s_files_that_cannot_be_read_never_stop_settings_opening(self):
        with mock.patch.object(settingsread.claudedefaults, "own", side_effect=RuntimeError("odd")):
            self.assertEqual(settingsread.own(self.config), {}, "its Default choices then say Claude Code's")


if __name__ == "__main__":
    unittest.main()
