#!/usr/bin/python3
"""quick-modules.py <checkout> <sha>: the tests run-queue.sh runs for one item, space-separated unittest names.

Build first, test later (the maintainer, 2026-10-05: "full suite per release", "can we build first and test later? I
wanna see progress", then "man tests take long..."): the full suite runs on main every 4 items; each item gets the
quick checks:
- the tests it added or changed, by name (test_sessions.PastKept.test_x), not their whole module: a change inside a
  test class but outside its tests takes that class; one outside any class takes the module only when it is fast;
- the module named after each source file it changed (bin/channel.py -> test_channel), only when it is fast;
- every fast module: one the last complete full run timed under FAST seconds in all (the plain-function ones).
"""
import ast
import glob
import os
import re
import subprocess
import sys

T = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FAST = 60                                              # s: a module whose parts took less, in all, runs every time
FALLBACK = ["test_decisions", "test_architecture", "test_docs"]   # no complete full run logged yet
PART = re.compile(r"^-- (test_\w+)\.\S+ .*· [0-9]+ tests? · ([0-9.]+) s")
HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")


def git(checkout, *args):
    return subprocess.run(["git", "-C", checkout, *args], capture_output=True, text=True).stdout


def modules(checkout):
    """The test modules of the checkout, by their exact names (the Mac's disk ignores case: DECISIONS.md is no
    test_decisions)."""
    return {name[:-3] for name in os.listdir(os.path.join(checkout, "tests"))
            if name.startswith("test_") and name.endswith(".py")}


def fast():
    """The modules the newest complete full run timed under FAST s in all."""
    logs = sorted((log for log in glob.glob(os.path.join(T, "sessions", "suite-*.log")) if "-quick" not in log),
                  key=os.path.getmtime, reverse=True)       # full runs only: a quick one timed only what it ran
    for log in logs:
        text = open(log, errors="replace").read()
        if "\n== all " not in text:
            continue
        took = {}
        for line in text.splitlines():
            m = PART.match(line)
            if m:
                took[m.group(1)] = took.get(m.group(1), 0.0) + float(m.group(2))
        if took:
            return sorted(name for name, seconds in took.items() if seconds < FAST)
    return FALLBACK


def changed_lines(checkout, sha, path):
    """The line numbers the item added or changed in path, at sha."""
    lines = set()
    for line in git(checkout, "diff", "-U0", f"origin/main...{sha}", "--", path).splitlines():
        m = HUNK.match(line)
        if m:
            start, count = int(m.group(1)), int(m.group(2) or 1)
            lines.update(range(start, start + max(count, 1)))
    return lines


def tests_touched(checkout, sha, module, quick):
    """The unittest names in tests/<module>.py that cover the changed lines (see the module's doc)."""
    path = f"tests/{module}.py"
    lines = changed_lines(checkout, sha, path)
    try:
        tree = ast.parse(git(checkout, "show", f"{sha}:{path}"))
    except SyntaxError:
        return [module]
    names, covered = [], set()
    for node in tree.body:
        if not isinstance(node, ast.ClassDef):
            continue
        hit = lines & set(range(node.lineno, node.end_lineno + 1))
        if not hit:
            continue
        covered |= hit
        in_tests = set()
        for item in node.body:
            if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)) and item.name.startswith("test_"):
                body = set(range(item.lineno - len(item.decorator_list), item.end_lineno + 1))
                if lines & body:
                    names.append(f"{module}.{node.name}.{item.name}")
                    in_tests |= lines & body
        if hit - in_tests:                                 # a helper, setUp or the class line: the whole class
            names = [n for n in names if not n.startswith(f"{module}.{node.name}.")] + [f"{module}.{node.name}"]
    if lines - covered and module in quick:                # a change outside any class: the module, when it is fast
        return [module]
    return names


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    checkout, sha = sys.argv[1], sys.argv[2]
    known, quick, names = modules(checkout), set(fast()), []
    for path in [line for line in git(checkout, "diff", "--name-only", f"origin/main...{sha}").splitlines() if line]:
        base = os.path.splitext(os.path.basename(path))[0].replace("-", "_")
        if path.startswith("tests/") and base in known:
            names += tests_touched(checkout, sha, base, quick)
        elif f"test_{base}" in known and f"test_{base}" in quick:
            names.append(f"test_{base}")
    names += [name for name in sorted(quick) if name in known]
    whole = {name for name in names if "." not in name}
    out = []
    for name in names:                                     # a module listed covers its classes and tests
        if name not in out and (name in whole or name.split(".")[0] not in whole):
            out.append(name)
    print(" ".join(out))


if __name__ == "__main__":
    main()
