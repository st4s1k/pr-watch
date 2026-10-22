"""The lines a unified diff adds or changes, per file: what a finding raised in your local work may sit on
(bin/localreview.py) and what a fix session's push changed (bin/pushfixes.py)."""
import re


def changed(diff):
    """{file: [[first, last], …]}: the lines of each file the diff adds or changes, and where it only deletes, the
    line after. A deleted file stays under its old name, on line 1."""
    found, path, old, line, header = {}, None, None, 0, True
    for text in diff.splitlines():
        if text.startswith("diff --git "):
            path, old, header = None, None, True
        elif header and text.startswith("--- "):
            name = text[4:].strip('"')
            old = name[2:] if name.startswith("a/") else None
        elif header and text.startswith("+++ "):
            name = text[4:].strip('"')
            path = name[2:] if name.startswith("b/") else old if name == "/dev/null" else None
        elif text.startswith("@@") and path:
            header, line = False, int(re.match(r"@@ -\S+ \+(\d+)", text).group(1))   # type: ignore[union-attr]
        elif not header and path and text and text[0] in "+- ":
            if text[:1] != " ":
                found.setdefault(path, set()).add(max(line, 1))
            line += text[:1] != "-"
    spans = {}
    for path, lines in found.items():
        for number in sorted(lines):
            kept = spans.setdefault(path, [])
            if kept and number == kept[-1][1] + 1:
                kept[-1][1] = number
            else:
                kept.append([number, number])
    return spans
