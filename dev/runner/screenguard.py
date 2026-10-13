#!/usr/bin/python3
"""screenguard.py: a PreToolUse hook on Bash and Monitor in every runner session (runner/ts/screen.ts gives it to
claude with --settings). It refuses a command that could put something on the maintainer's screen: one that names
NSWindow or NSApplication, or one that runs open (open -a, open on a file, a folder or a link) or osascript. Refused:
exit 2 and the reason on stderr, which Claude reads. Anything else, or input it cannot read: exit 0, the command runs.
The maintainer, 2026-10-07, when a build's Swift probe opened a window over the terminal: "caught me off guard".

    echo '{"tool_name": "Bash", "tool_input": {"command": "open a.html"}}' | screenguard.py
"""
import json
import re
import sys

TOOLS = ("Bash", "Monitor")                                # the tools that run a shell command
NAMED = re.compile(r"NSWindow|NSApplication")              # anywhere, a heredoc's text too: a probe written by cat
HEREDOC = re.compile(r"((?<!<)<<-?\s*(['\"]?)(\w+)\2[^\n]*\n).*?(?:^\t*\3[ \t]*$|\Z)", re.S | re.M)   # its text
INNER = re.compile(r"(?:\b(?:ba|z)?sh(?:\s+-\w+)*\s+-\w*c|\beval)\s+(?:'([^']*)'|\"((?:\\.|[^\"\\])*)\")")  # runs it
QUOTED = re.compile(r"\"(?:\\.|[^\"\\])*\"|'[^']*'")       # "..." or '...': words, not commands
COMMENT = re.compile(r"(?m)(^|\s)#.*$")
PLACE = r"(?:^|[;&|(){}`\n!]|\$\()"                         # where a command starts
LEAD = r"(?:\s*(?:then|do|else|if|while|until|time|nohup|sudo|command|exec|env|xargs|\w+=\S*|-\S+|\d+)(?=\s))*"
RUNS = re.compile(PLACE + LEAD + r"\s*(?:\S*/)?(open|osascript)(?=\s|$)")   # not "--state open", not a fake's path


def runs(command):
    """What <command> runs of open and osascript ('' when neither): a commit message or a heredoc's text runs
    nothing, the text after sh -c or eval does."""
    text = HEREDOC.sub(r"\1", command)
    text = INNER.sub(lambda m: f"; {m.group(1) or m.group(2) or ''} ;", text)
    found = RUNS.search(COMMENT.sub(r"\1", QUOTED.sub("''", text)))
    return found.group(1) if found else ""


def refusal(command):
    """Why <command> is refused, or '' when it may run."""
    named = NAMED.search(command)
    if named:
        return (f"Refused: this command names {named.group(0)}, which can put a window on the maintainer's screen; "
                "a runner session shows nothing there. To read or change code that names it, use the Read, Grep and "
                "Edit tools; for a commit message that names it, write the message with the Write tool into your "
                "scratchpad, then git commit -F <that file>.")
    ran = runs(command)
    if ran:
        return (f"Refused: {ran} can put a window or an app on the maintainer's screen; a runner session shows "
                "nothing there. Check pages and pictures through PR Watch's tests/browser.py or the tools' "
                "pictures/shoot.py, or write the check down as a note for the maintainer.")
    return ""


def main():
    try:
        hook = json.load(sys.stdin)
        command = hook.get("tool_input", {}).get("command") or ""
    except (ValueError, AttributeError):
        return 0
    why = refusal(command) if hook.get("tool_name", "Bash") in TOOLS else ""
    if why:
        sys.stderr.write(why + "\n")
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
