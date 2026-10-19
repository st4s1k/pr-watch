"""Claude Code's own model in words and the effort each model runs at (bin/reviews/claudedefaults.py), for Settings'
"Default (Opus 5.5)" and "Default (Extra high)" (bin/reviews/models.py rules()): the env, else (the effort) the
model's own modelSettings entry, else settings.json, else (the model) a background session's transcript, else none; a
model's id in words. No sandbox: a temporary Claude Code folder (CLAUDE_CONFIG_DIR) and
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
from reviews import claudedefaults  # noqa: E402
import settingsread  # noqa: E402


ROWS = ("default", "opus", "fable", "sonnet", "haiku")   # the rows of Settings' model list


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

    def own_efforts(self):
        """own() without its versions and lines (Versions has those): the model and the effort of each row."""
        return {key: value for key, value in self.own().items() if key != "models"}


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
        self.settings(model=["opus"], effortLevel=True, env={"CLAUDE_CODE_EFFORT_LEVEL": 3},
                      modelSettings={"claude-opus-5-5": {"effortLevel": ["xhigh"]}})
        self.assertEqual(self.own_efforts(), {"model": "Opus 5.5", "effort": dict.fromkeys(ROWS, "")})

    def test_neither_known_says_none(self):
        self.session("s1", "sonnet", "claude-sonnet-5-5")
        self.assertEqual(self.own()["model"], "")
        with open(os.path.join(self.claude, "settings.json"), "w") as out:
            out.write("{not json")
        self.assertEqual(self.own_efforts(), {"model": "", "effort": dict.fromkeys(ROWS, "")},
                         "a settings.json that does not read: none")

    def test_a_model_s_id_in_words(self):
        self.assertEqual([claudedefaults.name(model) for model in (
            "claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-4-5-20251001", "claude-opus-4-20250514", "sonnet",
            "haiku", "us.anthropic.claude-opus-5-5-v1:0", "", None, "some-other-model")],
            ["Opus 5.5", "Sonnet 5.5", "Haiku 4.5", "Opus 4", "Sonnet", "Haiku", "Opus 5.5", "", "", "some-other-model"])


class Effort(Case):
    PER_MODEL = {"claude-opus-5-5": {"effortLevel": "xhigh"}, "claude-opus-5": {"effortLevel": "xhigh"},
                 "claude-fable-5-1": {"effortLevel": "high"}}   # the maintainer's, 2026-10-13

    def effort(self):
        return self.own()["effort"]["default"]

    def test_the_env_then_effort_level_then_none(self):
        self.settings(effortLevel="high")
        self.assertEqual(self.effort(), "high")
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_EFFORT_LEVEL": "medium"}):
            self.assertEqual(self.effort(), "medium", "the env wins, as in Claude Code")
        self.settings(effortLevel="high", env={"CLAUDE_CODE_EFFORT_LEVEL": "max"})
        self.assertEqual(self.effort(), "max", "settings.json's env too")
        self.settings()
        self.assertEqual(self.effort(), "")

    def test_a_model_s_own_entry_wins_over_the_top_key_for_that_model_only(self):
        self.session("s1", "default", "claude-opus-5-5")
        self.session("s2", "sonnet", "claude-sonnet-5-5")
        self.settings(effortLevel="high", modelSettings=self.PER_MODEL)
        self.assertEqual(self.own_efforts(), {"model": "Opus 5.5", "effort": {
            "default": "xhigh", "opus": "xhigh", "sonnet": "high", "fable": "high", "haiku": "high"}},
                         "Claude Code's own model and Opus: their entry; Sonnet has none: the top key")

    def test_the_env_still_wins_over_a_model_s_entry(self):
        self.session("s1", "default", "claude-opus-5-5")
        self.settings(effortLevel="high", modelSettings=self.PER_MODEL)
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_EFFORT_LEVEL": "low"}):
            self.assertEqual(self.effort(), "low")
        self.settings(effortLevel="high", modelSettings=self.PER_MODEL, env={"CLAUDE_CODE_EFFORT_LEVEL": "medium"})
        self.assertEqual(self.effort(), "medium", "settings.json's env too")

    def test_an_id_with_a_date_or_a_context_size_matches_its_plain_key(self):
        self.settings(effortLevel="high", model="claude-opus-5-5[1m]", modelSettings=self.PER_MODEL)
        self.assertEqual(self.effort(), "xhigh", "settings.json's model, its context's size left out")
        self.settings(effortLevel="high", modelSettings={"claude-opus-5-5-20261001": {"effortLevel": "max"},
                                                         "claude-opus-5-5": {"effortLevel": "xhigh"}})
        self.session("s1", "opus", "claude-opus-5-5-20261001")
        self.assertEqual(self.own()["effort"]["opus"], "max", "its own key first")
        self.settings(effortLevel="high", modelSettings=self.PER_MODEL)
        self.assertEqual(self.own()["effort"]["opus"], "xhigh", "then its plain key")
        self.session("s2", "opus", "us.anthropic.claude-opus-5-5-v1:0")
        self.assertEqual(self.own()["effort"]["opus"], "xhigh", "Bedrock's id too")

    def test_an_alias_as_claude_code_s_model_is_the_id_a_session_on_it_ran_as(self):
        self.settings(effortLevel="high", model="opus", modelSettings=self.PER_MODEL)
        self.assertEqual(self.effort(), "high", "no session tells which Opus yet")
        self.session("s0", "default", "claude-opus-5-5")
        self.assertEqual(self.effort(), "xhigh", "one on Claude Code's own model ran on that very alias")
        self.session("s1", "opus", "claude-opus-5-5")
        self.assertEqual(self.own()["effort"], {"default": "xhigh", "opus": "xhigh", "sonnet": "high",
                                                "fable": "high", "haiku": "high"})
        self.session("s2", "sonnet", "claude-sonnet-5-5")
        self.settings(effortLevel="high", modelSettings={"claude-sonnet-5-5": {"effortLevel": "low"}},
                      env={"ANTHROPIC_MODEL": "sonnet[1m]"})
        self.assertEqual(self.own_efforts(), {"model": "Sonnet", "effort": {
            "default": "low", "opus": "high", "sonnet": "low", "fable": "high", "haiku": "high"}},
                         "the env's alias too, its context's size left out")

    def test_a_model_with_no_id_known_takes_the_top_key(self):
        self.settings(effortLevel="high", modelSettings=self.PER_MODEL)
        self.assertEqual(self.own()["effort"], dict.fromkeys(ROWS, "high"),
                         "no session yet tells what any model is")

    def test_with_no_session_on_it_opus_is_claude_code_s_own_model_when_that_is_an_opus(self):
        self.settings(effortLevel="high", model="claude-opus-5-5[1m]", modelSettings=self.PER_MODEL)
        self.assertEqual(self.own()["effort"], {"default": "xhigh", "opus": "xhigh", "sonnet": "high",
                                                "fable": "high", "haiku": "high"},
                         "a new install: Sonnet is no Opus")
        self.session("s1", "opus", "claude-fable-5-1")
        self.settings(effortLevel="medium", model="claude-opus-5-5", modelSettings=self.PER_MODEL)
        self.assertEqual(self.own()["effort"]["opus"], "high", "a session on it says better")

    def test_an_unreadable_model_settings_falls_back_to_the_top_key(self):
        self.session("s1", "default", "claude-opus-5-5")
        for odd in (["claude-opus-5-5"], "xhigh", {"claude-opus-5-5": "xhigh"},
                    {"claude-opus-5-5": {"effortLevel": 5}}, {"claude-opus-5-5": {"effortLevel": " "}}):
            self.settings(effortLevel="high", modelSettings=odd)
            self.assertEqual(self.effort(), "high", odd)



class Versions(Case):
    """Each model of /model's list with its version and line: a session's model id, else Claude Code's cache, else
    the table shipped with PR Watch (bin/reviews/models.py TABLE)."""
    def cache(self, text):
        with open(os.path.join(self.claude, ".claude.json"), "w") as out:
            out.write(text)

    def test_a_session_s_model_id_wins_over_the_table(self):
        self.session("s1", "sonnet", "claude-sonnet-5-6")
        self.assertTrue(self.own()["models"]["sonnet"].startswith("Sonnet 5.6 · Efficient"))

    def test_a_session_that_ran_as_another_family_never_names_the_row(self):
        self.session("s1", "opus", "claude-sonnet-5-5")
        self.assertEqual(self.own()["models"]["opus"], "Opus 5.5 · Best for everyday, complex tasks")

    def test_the_cache_s_fable_line_is_used(self):
        self.cache(json.dumps({"additionalModelOptionsCache": [
            {"value": "claude-fable-5-1[1m]", "label": "Fable", "description": "Fable 5.2 · Test line"}]}))
        self.assertEqual(self.own()["models"]["fable"], "Fable 5.2 · Test line")

    def test_a_broken_cache_falls_back_to_the_table(self):
        fable = "Fable 5.1 · Most capable for your hardest and longest-running tasks"
        for text in ("not json", "[]", json.dumps({"additionalModelOptionsCache": "odd"}),
                     json.dumps({"additionalModelOptionsCache": [{"value": 1, "description": 2}, "odd"]})):
            self.cache(text)
            self.assertEqual(self.own()["models"]["fable"], fable, text)
        os.remove(os.path.join(self.claude, ".claude.json"))
        self.assertEqual(self.own()["models"]["fable"], fable, "no file")

    def test_default_takes_its_model_s_version_and_line(self):
        self.settings(model="claude-opus-5-5")
        self.assertEqual(self.own()["models"]["default"], "Opus 5.5 · Best for everyday, complex tasks")
        self.settings(model="gpt-x")
        self.assertEqual(self.own()["models"]["default"], "", "no family known: nothing to say")


class Opening(Case):
    def test_claude_code_s_files_that_cannot_be_read_never_stop_settings_opening(self):
        with mock.patch.object(settingsread.reviews, "claude_defaults", side_effect=RuntimeError("odd")):
            self.assertEqual(settingsread.own(self.config), {}, "its Default choices then say Claude Code's")


if __name__ == "__main__":
    unittest.main()
