#!/usr/bin/python3
"""failed-tests.py <suite log>: one line per failed test, its name and the first line of what went wrong.

run-queue.sh puts these lines in queue.log when a suite fails, so a flake is named (test and assertion), not only
its class. Reads unittest's output as tests/run.sh writes it: a "FAIL: " or "ERROR: " head, the traceback, then the
exception's line ("AssertionError: never true: ...", "browser.BrowserError: Chrome did not answer in time").
"""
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


def main(path):
    with open(path, errors="replace") as source:
        for kind, test, klass, error in failures(source.read().splitlines()):
            text = f"{kind} {klass.replace('tests.', '')}.{test}: {error}"
            print(text if len(text) <= WIDTH else text[:WIDTH - 1] + "…")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.strip().splitlines()[0])
    main(sys.argv[1])
