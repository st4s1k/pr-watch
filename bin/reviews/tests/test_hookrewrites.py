"""A hook of the person's own that rewrites a Bash command (bin/reviews/hookrewrites.py): rtk's puts `rtk ` in front of
`git log`, and a pass's fixed lists matched no `rtk git log`, so don't-ask mode refused every git command and the ticket
read. The lists get each Bash rule once more behind the hook's prefix, the denied ones too. The hooks here are small
scripts in a temporary settings folder (CLAUDE_CONFIG_DIR). Seconds."""
import json
import os
import shlex
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import hookrewrites  # noqa: E402

PREFIXER = """import json, sys
call = json.load(sys.stdin)
print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecisionReason": "wrapped",
    "updatedInput": dict(call["tool_input"], command="wrapped " + call["tool_input"]["command"])}}))
"""
IDLE = "import sys; sys.stdin.read(); print('{}')"
LISTS = ["--allowedTools", "Read", "Bash(git *)", "Bash(~/.claude/skills/jira-ticket/*)", "--disallowedTools",
         "Bash(git push *)", "Edit"]


class Rewrites(unittest.TestCase):

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        patch = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.folder})
        patch.start()
        self.addCleanup(patch.stop)

    def person_has(self, source, matcher="Bash", **more):
        """The person's settings.json with a PreToolUse hook that runs the Python `source` for `matcher`'s tools."""
        script = os.path.join(self.folder, f"hook{len(os.listdir(self.folder))}.py")
        with open(script, "w") as out:
            out.write(source)
        hook = dict({"type": "command", "command": f"{shlex.quote(sys.executable)} {shlex.quote(script)}"}, **more)
        with open(os.path.join(self.folder, "settings.json"), "w") as out:
            json.dump({"hooks": {"PreToolUse": [{"matcher": matcher, "hooks": [hook]}]}}, out)

    def test_a_hook_that_puts_words_before_a_command_adds_its_twin_to_each_bash_rule_of_both_lists(self):
        self.person_has(PREFIXER)
        self.assertEqual(hookrewrites.twinned(LISTS), [
            "--allowedTools", "Read", "Bash(git *)", "Bash(wrapped git *)", "Bash(~/.claude/skills/jira-ticket/*)",
            "Bash(wrapped ~/.claude/skills/jira-ticket/*)", "--disallowedTools", "Bash(git push *)",
            "Bash(wrapped git push *)", "Edit"], "a refused `git push` stays refused as `wrapped git push`")

    def test_a_rule_that_is_a_twin_already_is_not_doubled(self):
        self.person_has(PREFIXER)
        self.assertEqual(hookrewrites.twinned(["--allowedTools", "Bash(wrapped git *)"]),
                         ["--allowedTools", "Bash(wrapped git *)"])

    def test_nothing_changes_for_no_hook_a_hook_that_leaves_commands_alone_one_for_other_tools_or_one_that_fails(self):
        self.assertEqual(hookrewrites.twinned(LISTS), LISTS, "no settings.json")
        for kind, source, matcher in (("alone", IDLE, "Bash"), ("other tool", PREFIXER, "Edit|Write"),
                                      ("failing", "import sys; sys.exit(3)", "Bash"),
                                      ("not JSON", "print('wrapped')", "Bash"), ("a bad matcher", PREFIXER, "(")):
            with self.subTest(kind=kind):
                self.person_has(source, matcher)
                self.assertEqual(hookrewrites.twinned(LISTS), LISTS)

    def test_a_hook_for_every_tool_counts(self):
        for matcher in ("", "*", "Bash|Edit"):
            with self.subTest(matcher=matcher):
                self.person_has(PREFIXER, matcher)
                self.assertEqual(hookrewrites.prefixes(), ["wrapped "])

    def test_a_hook_is_run_with_the_path_of_the_session(self):
        """The watcher's PATH may lack the folder the hook's program is in: the session's has it."""
        self.person_has("import os, sys; sys.stdin.read(); print(os.environ['PATH'])")
        with mock.patch.object(hookrewrites.commands, "outside", wraps=hookrewrites.commands.outside) as outside:
            hookrewrites.prefixes("/the/session/bin:/usr/bin")
        self.assertEqual(outside.call_args.kwargs["env"]["PATH"], "/the/session/bin:/usr/bin")

    def test_a_hook_that_rewrites_something_else_than_a_prefix_is_not_taken_for_one(self):
        self.person_has(PREFIXER.replace('"wrapped " + call["tool_input"]["command"]',
                                         'call["tool_input"]["command"] + " | head"'))
        self.assertEqual(hookrewrites.prefixes(), [])


if __name__ == "__main__":
    unittest.main()
