"""The file a failing-check pass writes in its own folder (FILE_NAME), read: one "## <check name>" per check the
pass was given, its first line "Verdict: <one sentence>" (the fold's summary: the PR, flaky or infra, and what to
do), then the details (what failed, why, the suggested fix). Its "- What failed:" bullet names the failing test
first, in backticks (no test failed: the step that did): the test its row on the My PRs card names after the check
(failing_test()). Your PR's red required check: its verdict names the fix, never only a re-run (dodges())."""
import os
import re

FILE_NAME = "checks.md"
HEADING = re.compile(r"^## +(.+?)\s*$", re.M)
VERDICT = re.compile(r"^\s*verdict\s*:\s*(.+)$", re.I)
DODGE = re.compile(r"\bre-?run|\bretr(?:y|ies)\b|\b(?:not (?:caused by )?|unrelated to )(?:this|the) PR\b",
                   re.I)                               # only waits: re-run, retry, not this PR
FIX = re.compile(r"\bfix(?:es|ed|ing)?\b", re.I)     # names a fix
NO_FIX = re.compile(r"\bno (?:code )?(?:fix|change)|\bnothing to fix\b", re.I)   # says there is none
FAILED = re.compile(r"^\s*-\s*what failed\s*:\s*`([^`\n]+)`", re.I | re.M)   # the failing test, first in its bullet


def failing_test(details):
    """The failing test the details name first in their "- What failed:" bullet, in backticks; none named: ""."""
    named = FAILED.search(str(details or ""))
    return named.group(1).strip()[:200] if named else ""


def parse(text, names):
    """({check name: {"verdict", "details", "failingTest" (failing_test())}}, problem): the reading of each check of
    `names`; problem: what is wrong with the file, None when every one reads."""
    parts, found = HEADING.split(str(text or "")), {}
    for name, body in zip(parts[1::2], parts[2::2]):
        lines = body.strip().splitlines()
        verdict = VERDICT.match(lines[0]) if lines else None
        details = "\n".join(lines[1:]).strip()
        found[name.strip().strip("`")] = {"verdict": verdict.group(1).strip() if verdict else "", "details": details,
                                          "failingTest": failing_test(details)}
    for name in names:
        if name not in found:
            return {}, f"no \"## {name}\" section"
        if not found[name]["verdict"]:
            return {}, f"the section of {name} has no \"Verdict: ...\" line first"
        if not found[name]["details"]:
            return {}, f"the section of {name} has nothing under its verdict"
    return {name: found[name] for name in names}, None


def dodges(found, names):
    """The first of `names` (your PR's red required checks) whose verdict in `found` says only re-run or not this PR,
    with no fix named; None when each one names its fix. Why: the maintainer (2026-10-08), on a PR red three times
    while the pass said "Flaky, not this PR: re-run the job": "check the ticket workflow about how we treat failing
    tests that are not ours"."""
    said = lambda name: (found.get(name) or {}).get("verdict") or ""   # noqa: E731
    return next((name for name in names if DODGE.search(said(name)) and not FIX.search(NO_FIX.sub("", said(name)))),
                None)


def read(own, names):
    """parse() of the file in the session's own folder `own`; a missing or empty file is the problem."""
    try:
        with open(os.path.join(own, FILE_NAME)) as source:
            text = source.read().strip()
    except OSError:
        return {}, f"no file {os.path.join(own, FILE_NAME)}: write it first"
    return parse(text, names) if text else ({}, "the file is empty")
