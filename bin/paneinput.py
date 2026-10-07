#!/usr/bin/python3
"""A message typed into a Claude Code session's tmux window, and seen sent.

Keys typed one by one (tmux send-keys -l) come too fast: Claude Code takes them as a paste and the Enter right after
as one more line of it, so the message sits in its input, never sent (seen 2026-10-05: `❯ [Pasted text #1][Pasted
text #2 +1 lines]` half an hour later). Here the text goes in as one bracketed paste (tmux load-buffer, paste-buffer
-p), Enter goes once the window shows it, and the message counts as sent only once the window's input line no longer
holds it or the session's log got it. Not sent: Enter once more.

SENT_WAIT (PR_WATCH_SENT_WAIT: other seconds) is how long each wait looks: for the paste to show, then for it to go.
"""
import os
import re
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402

SENT_WAIT = float(os.environ.get("PR_WATCH_SENT_WAIT") or 10)
LOOK_EVERY = 0.2
PASTED = "[Pasted text"                                # how Claude Code shows a long paste in its input
PROMPT = re.compile(r"^[\s│]*[❯>](?:\s(.*?))?[\s│]*$")  # its input line: "❯ text", or "│ > text │" in a box
SENT, NOT_SENT, REFUSED = "sent", "not sent", "refused"


def input_line(screen):
    """The text of the last input line on a Claude Code screen ("" when empty), or None when none shows."""
    for line in reversed((screen or "").splitlines()):
        found = PROMPT.match(line)
        if found:
            return (found.group(1) or "").strip()
    return None


def holds(line, text):
    """True when an input line shows this text: as Claude Code's paste mark, or as its first words."""
    start = " ".join(text.split())[:24]
    return bool(line) and (PASTED in line or line.startswith(start))


def screen(name):
    return background.tmux("capture-pane", "-p", "-t", f"={name}:").stdout


def size(path):
    try:
        return os.path.getsize(path) if path else None
    except OSError:
        return None


def logged(log, before, text):
    """True when the session's log (log: its path) got the message after its first `before` bytes: a few of its words
    after the first (a slash command is logged as its name, then its arguments), never other lines its session wrote
    meanwhile (the end of a pass)."""
    words = " ".join(text.split()[1:4])
    if before is None or not words or (size(log) or 0) <= before:
        return False
    try:
        with open(log, errors="replace") as source:
            source.seek(before)
            return words in source.read()
    except OSError:
        return False


def sent(name, text, log=None, before=None, look=True):
    """True once the message left the window's input: the session's log got it (logged()), or (look: the screen
    counts) its input line shows something else."""
    if logged(log, before, text):
        return True
    line = input_line(screen(name)) if look else None
    return line is not None and not holds(line, text)


def wait_for(done):
    end = time.monotonic() + SENT_WAIT
    while not done():
        if time.monotonic() >= end:
            return False
        time.sleep(LOOK_EVERY)
    return True


def paste(name, text):
    """The text into the window's input as one bracketed paste. True when tmux took it."""
    handle, path = tempfile.mkstemp(prefix="pr-watch-paste-", suffix=".txt")
    buffer = os.path.basename(path)                    # one per paste: two joins at once never swap their texts
    try:
        with os.fdopen(handle, "w") as out:
            out.write(text)
        return background.tmux("load-buffer", "-b", buffer, path, ";",
                               "paste-buffer", "-p", "-d", "-b", buffer, "-t", f"={name}:").returncode == 0
    finally:
        os.remove(path)


def key(name, pressed):
    """One key ("Enter", "Escape") pressed in tmux `name`'s window. True when tmux took it."""
    return background.tmux("send-keys", "-t", f"={name}:", pressed).returncode == 0


def enter(name):
    return key(name, "Enter")


def type_into(name, text, log=None, before=None):
    """Pastes `text` into tmux `name`'s Claude Code input and sends it (log: the session's own log, `before` its size
    before the paste: the message in it after that says sent). SENT, NOT_SENT (still in its input after Enter twice) or REFUSED (tmux
    did not take it). A paste the screen never showed counts as sent only by the log: an empty input says nothing."""
    if not paste(name, text):
        return REFUSED
    shown = wait_for(lambda: holds(input_line(screen(name)), text))   # or Enter goes anyway after the wait
    for _ in range(2):
        if not enter(name):
            return REFUSED
        if wait_for(lambda: sent(name, text, log, before, look=shown)):
            return SENT
    return NOT_SENT
