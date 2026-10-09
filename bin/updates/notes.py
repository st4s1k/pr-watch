"""The text of CHANGELOG.md: its sections (what's new, the update dialog) and the release cut (bin/release.sh)."""
from __future__ import annotations

import re
from typing import List, Tuple

# CHANGELOG.md headings: a release, the changes not released yet, a section from before releases, one change
RELEASE_HEADING = re.compile(r"^##\s+(v\d+\.\d+\.\d+)\s+·\s+(\d{4}-\d{2}-\d{2})\s*$")
UNRELEASED = re.compile(r"^##\s+Unreleased\s*$")
HEADING = re.compile(r"^##\s+(\d{4}-\d{2}-\d{2})\s+·\s+(?:`?([0-9a-f]{7,40})`?\s+·\s+)?(.+?)\s*$")
PART = re.compile(r"^###\s+(.+?)\s*$")


def sections(text: str) -> List[dict]:
    """checkout.changelog() of the text of a CHANGELOG.md: [{version, date, sha, title, lines, parts}]."""
    entries, entry, into = [], None, None
    for line in text.splitlines():
        release, dated = RELEASE_HEADING.match(line), HEADING.match(line)
        if release or dated or UNRELEASED.match(line):
            version, day = release.groups() if release else (None, dated and dated.group(1))
            entry = {"version": version, "date": day, "sha": dated and dated.group(2),
                     "title": version or (dated.group(3) if dated else "Unreleased"), "lines": [], "parts": []}
            entries.append(entry)
            into = entry["lines"]
        elif line.startswith("## "):                   # a heading of no known kind: its lines belong to no section
            entry = into = None
        elif entry and (part := PART.match(line)):
            entry["parts"].append({"title": part.group(1), "lines": []})
            into = entry["parts"][-1]["lines"]
        elif into is not None and line.strip():
            if into and line[:1].isspace() and not line.lstrip().startswith(("- ", "* ")):
                into[-1] += " " + line.strip()        # a bullet's wrapped line: one paragraph, not a line of its own
            else:
                into.append(line.rstrip())
    return entries


def cut(text: str, release: str, day: str) -> Tuple[str, str]:
    """bin/release.sh's changelog step on the text of CHANGELOG.md: (the new text, the release notes). Its first
    section must be "## Unreleased" and say something: that heading becomes "## <release> · <day>", and what is
    under it (the ### changes) stays, and is the notes."""
    lines = text.split("\n")
    top = next((i for i, line in enumerate(lines) if line.startswith("## ")), None)
    if top is None or not UNRELEASED.match(lines[top]):
        raise ValueError('CHANGELOG.md does not start with a "## Unreleased" section: add the changes there')
    end = next((i for i in range(top + 1, len(lines)) if lines[i].startswith("## ")), len(lines))
    notes = "\n".join(lines[top + 1:end]).strip()
    if not notes:
        raise ValueError('the "## Unreleased" section of CHANGELOG.md is empty')
    lines[top] = f"## {release} · {day}"
    return "\n".join(lines), notes + "\n"
