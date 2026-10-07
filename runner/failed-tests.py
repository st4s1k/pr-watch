#!/usr/bin/python3
"""failed-tests.py <suite log>: one line per failed test, its name and the first line of what went wrong.

run-queue.sh puts these lines in queue.log when a suite fails, so a flake is named (test and assertion), not only
its class. Reads unittest's output as tests/run.sh writes it: a "FAIL: " or "ERROR: " head, the traceback, then the
exception's line ("AssertionError: never true: ...", "browser.BrowserError: Chrome did not answer in time").
A check of tests/run.sh that is no test (its "== <name>" section ends in "FAIL <words>": the company strings, the
syntax, temp folders) is one line too, "FAIL check.<name-with-dashes>: <words> (<file:line>, …)", never the matched
text itself (the strings check's lines hold the very words it forbids): the board names it, the tests job queues it.
The dev board, and the tests job's bug items (runner/ts/bugitems.ts), read the same in TypeScript
(devboard/hooks/reader/failedtests.ts): a change here goes there too. This file goes once named, suite and ship's park
read it there too (specs/runner-typescript.md)."""
import re
import sys

HEAD = re.compile(r"^(FAIL|ERROR): (\S+) \(([\w.]+)\)")
END = re.compile(r"^(-{20,}|={20,})$")
NOT_THE_ERROR = ("Traceback", "During handling", "The above exception")
WIDTH = 160


def failures(lines):
    """[(kind, test, class, first line of the error)], in the log's order, each test once. The error line is the
    first line after the traceback that starts at the left ("socket.timeout: timed out" too); none: said so."""
    found, seen, current, traced = [], set(), None, False

    def close(error):
        nonlocal current
        if current and current[1:] not in seen:
            seen.add(current[1:])
            found.append((*current, error))
        current = None

    for line in lines:
        head = HEAD.match(line)
        if head or (current and END.match(line) and traced):
            close("(no error line)")
        if head:
            current, traced = head.groups(), False
        elif current and line.startswith("Traceback"):
            traced = True
        elif current and traced and line.strip() and not line[0].isspace() and not line.startswith(NOT_THE_ERROR):
            close(line.strip())
    close("(no error line)")
    return found


SECTION = re.compile(r"^== (.+)$")
CHECK_FAIL = re.compile(r"^FAIL (?!:)(.+)$")
WHERE = re.compile(r"^([\w./-]+:\d+):")


def checks(lines):
    """[("FAIL", "check.<name>", words, [file:line, …])]: each section of tests/run.sh whose own FAIL line says it
    failed (a test's "FAIL: " head is not one)."""
    found, section, where = [], None, []
    for line in lines:
        head = SECTION.match(line)
        if head:
            section, where = head.group(1).strip(), []
            continue
        at = WHERE.match(line)
        if at and section and len(where) < 6:
            where.append(at.group(1))
        failed = CHECK_FAIL.match(line)
        if failed and section and section != "tests":
            found.append(("FAIL", "check." + re.sub(r"[^a-z0-9]+", "-", section.lower()).strip("-"), failed.group(1), where))
    return found


def main(path):
    with open(path, errors="replace") as source:
        lines = source.read().splitlines()
    for kind, test, klass, error in failures(lines):
        text = f"{kind} {klass.replace('tests.', '')}.{test}: {error}"
        print(text if len(text) <= WIDTH else text[:WIDTH - 1] + "…")
    for kind, name, words, where in checks(lines):
        text = f"{kind} {name}: {words}" + (f" ({', '.join(where)})" if where else "")
        print(text if len(text) <= WIDTH else text[:WIDTH - 1] + "…")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.strip().splitlines()[0])
    main(sys.argv[1])
