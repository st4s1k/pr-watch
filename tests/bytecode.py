#!/usr/bin/python3
"""The run's one bytecode cache, so no test process compiles Python again.

Apple's python3 keeps its compiled modules in ~/Library/Caches/com.apple.python, and every test sandbox has a HOME of
its own: there every Python process (a watcher cycle, each fake gh call, a dashboard) compiled again each standard
module and each pr-watch module it imported, about a third of a fake gh call's time. tests/run.sh compiles them once,
before the tests, into a folder of the run (PYTHONPYCACHEPREFIX), and every process of the run reads them from there:
the test processes by inheriting it, the sandboxes' processes through environment() in theirs. Nothing writes
into it afterwards (PYTHONDONTWRITEBYTECODE stays), so it never changes while the tests read it.

    tests/bytecode.py <folder>      compile into <folder>: the standard library and this repo's bin/, dashboard/,
                                    skills/ and tests/
"""
import compileall
import os
import re
import sys
import sysconfig

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
PREFIX = "PYTHONPYCACHEPREFIX"
SKIPPED = re.compile(r"/(test|idlelib|lib2to3|tkinter|turtledemo|ensurepip|site-packages)/")   # never imported here


def environment():
    """{PYTHONPYCACHEPREFIX: the run's cache}, for a process whose environment is built anew; {} outside a run."""
    return {PREFIX: os.environ[PREFIX]} if os.environ.get(PREFIX) else {}


def compile_into(folder):
    """The standard library and this repo's Python compiled into `folder`; True when every file compiled. Only as
    this file's own process: it sets that process's cache folder."""
    sys.pycache_prefix = os.environ[PREFIX] = folder        # the workers are processes of their own: they read it too
    standard = compileall.compile_dir(sysconfig.get_paths()["stdlib"], quiet=2, rx=SKIPPED, workers=4)
    own = [compileall.compile_dir(os.path.join(REPO, name), quiet=2, workers=4)
           for name in ("bin", "dashboard", "skills", "tests")]
    return bool(standard) and all(own)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(0 if compile_into(os.path.abspath(sys.argv[1])) else 1)
