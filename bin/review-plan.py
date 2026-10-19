#!/usr/bin/env python3
"""A review's questions for the lock: what it must answer, what it searched broadly, what it did not check. Written
beside the pass's status file (<status-file>.plan.json); the lock shows it as the fold "What the review checked".

Usage:
    review-plan.py ask <status-file> <source> <question>       a question, open; prints "question 3 asked"
    review-plan.py answer <status-file> <n> yes|no <answer> [<link to the comment>]
                                                               question <n> checked, one line of what decided it
    review-plan.py searched <status-file> <files> <lines> <found> [<earlier comments, one line>]
                                                               the broad search: files and lines read, new problems
    review-plan.py limit <status-file> <what was not checked>  one thing the review did not check
Exit 2 with this usage for arguments that do not fit."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from reviews import api as reviews  # noqa: E402

if __name__ == "__main__":
    code, line = reviews.review_plan(sys.argv[1:])
    print(line)
    sys.exit(code)
