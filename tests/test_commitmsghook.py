"""dev/git-hooks/commit-msg drops every AI attribution line a commit message can carry: Co-Authored-By, "Generated with
Claude Code" and Claude Code's "Claude-Session:" link (2026-11-05: two commits reached main with one). Runs the real
hook on the real message of ed18977b8. Milliseconds."""
import os
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOOK = os.path.join(REPO, "dev", "git-hooks", "commit-msg")
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
BODY = "Export finds a session by its Claude id too\n\nA PR card's closed-session Export sends the Claude id.\n"
SESSION = "Claude-Session: https://claude.ai/code/session_01XLQTdVZJXnfMCUfvJz29FA\n"


def through_hook(message):
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "COMMIT_EDITMSG")
        with open(path, "w", encoding="utf-8") as f:
            f.write(message)
        subprocess.run(["sh", HOOK, path], check=True)
        with open(path, encoding="utf-8") as f:
            return f.read()


class DropsAttribution(unittest.TestCase):

    def test_claude_session_line_goes(self):
        self.assertEqual(through_hook(f"{BODY}\n{SESSION}"), BODY)

    def test_claude_session_line_goes_in_any_case(self):
        self.assertEqual(through_hook(f"{BODY}\n{SESSION.replace('Claude-Session', 'claude-SESSION')}"), BODY)

    def test_the_other_lines_still_go(self):
        trailers = "Co-Authored-By: Claude <noreply@anthropic.com>\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n"
        self.assertEqual(through_hook(f"{BODY}\n{trailers}{SESSION}"), BODY)

    def test_a_plain_message_stays(self):
        self.assertEqual(through_hook(BODY), BODY)


if __name__ == "__main__":
    unittest.main()
