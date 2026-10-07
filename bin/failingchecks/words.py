"""How a failing-check pass reads on GitHub. Each failing check is one fold whose summary is its line (the
maintainer: "make the title the spoiler instead of Details and add a space after the red cross"):
<summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — the verdict</summary>, a <br> right after it ("a space between
the spoiler title and content") and none at its end. The folds sit under "**Failing checks at `abc1234`**", between
two markers: a section of the PR's triage note (edited in place: an edit notifies nobody), or, while the PR has no
triage note, a comment of its own that the next triage note takes in."""
import html
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import one_line  # noqa: E402

START, END = "<!-- pr-watch:failing-checks -->", "<!-- /pr-watch:failing-checks -->"   # the section, in a note
MARKER = "<!-- pr-watch:failing-checks-comment -->"    # the comment of its own starts so
NOT_REQUIRED = "not required: does not block the merge"
SECTION = re.compile(re.escape(START) + r".*?" + re.escape(END), re.S)
VERDICT_CHARS = 1000                                   # a verdict is one sentence: this only stops a runaway one


def summary(name, required, verdict):
    """A check's visible line: the red cross, its name in bold, required or not, and the verdict."""
    said = html.escape(one_line(verdict or "", VERDICT_CHARS), quote=False)   # <Order> in it: shown, not a tag
    return (f"&nbsp;❌&nbsp;&nbsp;<b>{html.escape(name, quote=False)}</b> "
            f"({'required' if required else NOT_REQUIRED}) — {said}")


def fold(name, required, verdict, details):
    """One check: its line as the fold's summary, the details inside, a <br> right after the summary."""
    return f"<details><summary>{summary(name, required, verdict)}</summary>\n<br>\n\n{details.strip()}\n\n</details>"


def section(head, folds):
    """The failing checks at `head`, one fold each, between the markers; "" with none."""
    if not folds:
        return ""
    return "\n".join([START, f"**Failing checks at `{head[:7]}`**", "", "\n\n".join(folds), END])


def into(text, block):
    """`text` (a triage note) with its failing-checks section replaced by `block`, added at its end when it has
    none; block "": the section taken out. The rest of the note stays as written."""
    text = str(text or "")
    found = SECTION.search(text)
    before, after = (text[:found.start()], text[found.end():]) if found else (text, "")
    return "\n\n".join(part for part in (before.rstrip(), block, after.strip()) if part) + "\n"


def has_section(text):
    return bool(SECTION.search(str(text or "")))


def comment(block):
    """The comment of its own, while the PR has no triage note."""
    return f"{MARKER}\n{block}\n"


def is_comment(body):
    return str(body or "").startswith(MARKER)
