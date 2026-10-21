"""What of a paste a New ticket session may read: a line that holds a secret is cut, and so is a private key's whole
block. It says what it cut, so the chat can tell you. Used on what you type or attach (the chat's `clean`) and on the
body the session writes. A line is cut when the error record's secret rules (errors.api.redact) blank a value that looks
like a secret (long, or letters with digits), or when one of its own rules matches: a password line, an Atlassian token,
an AWS key, `curl -u user:pass`. A line like "Given the access token: expired" stays: the word after it is no secret."""
import re
import sys
from typing import List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from errors import api as errors  # noqa: E402

KEY_BLOCK = re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\Z)", re.S)
PASSWORD_LINE = re.compile(r"(?im)^\s*(?:password|passwd|pwd)\s*[:=].*$")
OWN = re.compile(r"\bATATT[\w-]{20,}|\bAKIA[0-9A-Z]{16}\b|\bcurl\b.*\s(?:-u|--user)\s+\S+:\S+")
CUT_LINE = "[a line was cut here: it looked like a secret]"
CUT_KEY = "[a private key was cut here]"
SHORT_WORD = 8                                         # characters: a plain word shorter than this is no secret


def _secret_looking(piece: str) -> bool:
    """A value that could be a secret: after its last = or :, 12 characters or more, or 8 with a letter and a digit."""
    value = re.split(r"[=:]", piece)[-1].strip("\"'")
    return len(value) >= 12 or (len(value) >= SHORT_WORD and bool(re.search(r"\d", value)) and bool(re.search(r"[A-Za-z]", value)))


def holds_secret(line: str) -> bool:
    """True when the line has a secret: one of this module's rules, or a piece the error record's rules blank that looks like
    one."""
    if OWN.search(line):
        return True
    blanked = errors.redact(line)
    if blanked == line:
        return False
    gone = set(line.split()) - set(blanked.split())
    return any(_secret_looking(piece) for piece in gone)


def clean(text: str) -> Tuple[str, List[str]]:
    """(the text without secrets, what it cut): a private key block, a password line, any other line with a secret.
    [] when it cut nothing."""
    cut: List[str] = []
    text, keys = KEY_BLOCK.subn(CUT_KEY, text)
    if keys:
        cut.append("a private key")
    text, passwords = PASSWORD_LINE.subn(CUT_LINE, text)
    kept, tokens = [], 0
    for line in text.split("\n"):
        if line not in (CUT_LINE, CUT_KEY) and holds_secret(line):
            line, tokens = CUT_LINE, tokens + 1
        kept.append(line)
    if tokens:
        cut.append("one line that looked like a token" if tokens == 1 else f"{tokens} lines that looked like a token")
    if passwords:
        cut.append("a password line" if passwords == 1 else f"{passwords} password lines")
    return "\n".join(kept), cut
