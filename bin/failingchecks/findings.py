"""The file a failing-check pass writes in its own folder (FILE_NAME), read: one "## <check name>" per check the
pass was given, its first line "Verdict: <one sentence>" (the fold's summary: the PR, flaky or infra, and what to
do), then the details (what failed, why, the suggested fix)."""
import os
import re

FILE_NAME = "checks.md"
HEADING = re.compile(r"^## +(.+?)\s*$", re.M)
VERDICT = re.compile(r"^\s*verdict\s*:\s*(.+)$", re.I)


def parse(text, names):
    """({check name: {"verdict", "details"}}, problem): the reading of each check of `names`; problem: what is wrong
    with the file, None when every one reads."""
    parts, found = HEADING.split(str(text or "")), {}
    for name, body in zip(parts[1::2], parts[2::2]):
        lines = body.strip().splitlines()
        verdict = VERDICT.match(lines[0]) if lines else None
        found[name.strip().strip("`")] = {"verdict": verdict.group(1).strip() if verdict else "",
                                          "details": "\n".join(lines[1:]).strip()}
    for name in names:
        if name not in found:
            return {}, f"no \"## {name}\" section"
        if not found[name]["verdict"]:
            return {}, f"the section of {name} has no \"Verdict: ...\" line first"
        if not found[name]["details"]:
            return {}, f"the section of {name} has nothing under its verdict"
    return {name: found[name] for name in names}, None


def read(own, names):
    """parse() of the file in the session's own folder `own`; a missing or empty file is the problem."""
    try:
        with open(os.path.join(own, FILE_NAME)) as source:
            text = source.read().strip()
    except OSError:
        return {}, f"no file {os.path.join(own, FILE_NAME)}: write it first"
    return parse(text, names) if text else ({}, "the file is empty")
