"""The screen guard (runner/screenguard.py, a PreToolUse hook on Bash and Monitor in every runner session): it refuses
a command that names NSWindow or NSApplication, or runs open or osascript, with exit 2 and the reason on stderr; it
lets the headless browser, pictures/shoot.py and every other command through, "open" said as a word too (gh's --state
open, a commit message, a heredoc's text, a comment) and PR Watch's fake osascript as a file. How a session gets it:
runner/ts/tests/screen.test.mjs and test_session.py.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_*.py'
"""
import json
import os
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
GUARD = os.path.join(os.path.dirname(os.path.dirname(HERE)), "runner", "screenguard.py")


def guard(command, tool="Bash"):
    """The guard on one tool call: its exit code and its stderr."""
    hook = {"session_id": "s1", "hook_event_name": "PreToolUse", "tool_name": tool, "tool_input": {"command": command}}
    r = subprocess.run(["/usr/bin/python3", GUARD], input=json.dumps(hook), capture_output=True, text=True, timeout=30)
    return r.returncode, r.stderr


class ScreenGuard(unittest.TestCase):
    def refused(self, command, says):
        rc, err = guard(command)
        self.assertEqual(rc, 2, command)
        self.assertIn(says, err, command)

    def passes(self, command):
        self.assertEqual(guard(command), (0, ""), command)

    def test_open_is_refused_wherever_it_runs(self):
        for command in ["open -a Safari page.html", "open /tmp/ringprobe/shot.png", "open .", "open https://x.test",
                        "cd out && open index.html", "ls; open a.png", "/usr/bin/open a.html", "echo $(open a.html)",
                        "ls *.png | xargs open", "xargs -n 1 open < list", "if true; then open a.html; fi",
                        "make\nopen a.html", "bash -c 'open a.html'", 'sh -lc "open a.html"', "eval 'open a.html'",
                        "X=1 open a.html", "env X=1 open a.html", "if open a.html; then :; fi", "! open a.html",
                        "cat > a.html <<'EOF'\n<p>x</p>\nEOF\nopen a.html"]:
            self.refused(command, "Refused: open can put a window or an app on the maintainer's screen")

    def test_osascript_is_refused_where_it_runs_its_fake_as_a_file_goes_through(self):
        self.refused("osascript -e 'display dialog \"hi\"'", "Refused: osascript can put a window")
        self.refused("/usr/bin/osascript -e 'beep'", "Refused: osascript")
        self.refused("cat > s.sh <<'EOF'\nx\nEOF\nbash -c 'osascript s.scpt'", "Refused: osascript")
        for command in ["git add bin/prwatch.py tests/noscreen/osascript", "chmod +x tests/fake-gh/osascript",
                        "git diff -- tests/fake-gh/osascript", "grep -rn osascript tests/"]:
            self.passes(command)

    def test_naming_nswindow_or_nsapplication_is_refused_a_probe_written_by_cat_too(self):
        probe = "cat > probe.swift <<'EOF'\nimport AppKit\nlet w = NSWindow(contentRect: .zero, styleMask: [], " \
                "backing: .buffered, defer: false)\nEOF\nswiftc probe.swift"
        self.refused(probe, "Refused: this command names NSWindow")
        self.refused("swift -e 'NSApplication.shared.run()'", "names NSApplication")
        self.refused("grep -rn NSWindow app/", "use the Read, Grep and Edit tools")
        self.refused("grep -rn NSWindow app/", "write the message with the Write tool into your scratchpad")

    def test_the_headless_browser_shoot_py_and_open_said_as_a_word_go_through(self):
        for command in ["python3 tests/browser.py shot dashboard/index.html /x/shot.png",
                        "/usr/bin/python3 pictures/shoot.py devboard 120",
                        "gh pr list --state open", "git log --grep open --oneline", "openssl rand -hex 4",
                        'git commit -m "The Log button; open the pane"', "grep -rn 'def open' runner/",
                        "git commit -F - <<'EOF'\nThe board's pane\nopen a file by hand\nEOF", "echo hi  # open later",
                        "npm run open", "swift build  # then open it by hand", "echo time open",
                        "python3 -c \"import os; open('f').read()\"", "git -c core.pager=cat log --grep open"]:
            self.passes(command)

    def test_monitor_is_guarded_too_another_tool_or_input_it_cannot_read_goes_through(self):
        self.assertEqual(guard("open a.html", tool="Monitor")[0], 2)
        self.assertEqual(guard("open a.html", tool="Read"), (0, ""))
        r = subprocess.run(["/usr/bin/python3", GUARD], input="not json", capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0)


if __name__ == "__main__":
    unittest.main()
