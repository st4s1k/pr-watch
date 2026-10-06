"""The suite's budget, held by counts (DECISIONS.md, "The suite has a budget, held by counts"): what a full run of
tests/run.sh costs in installs (install.sh run for real: a copy of one costs nothing), dashboard starts and Chrome
starts. Each test process counts its own into the folder tests/run.sh names (PR_WATCH_TEST_COUNTS: one file per
process, a line per start); none counts when that is not set (a module run alone, the README pictures).

tests/run.sh prints them after the tests, with the run's minutes first (`budget.py --check <folder> --took <seconds>`:
said, never held, a busy Mac decides them); after a full run (`--full`) they are held
against "suite" in tests/architecture.json, a ratchet: more of any count fails, fewer is said, and
`python3 tests/budget.py --lower <installs> <server_starts> <chrome_starts>` writes the lower numbers in (never a
higher one). A Chrome started again after one stopped answering is said, not held: a busy Mac decides it, not the
code. So is a wait that gave up (tests/sandbox.py wait_for, 60 s each): the job's output names its line, the next
thing to cut.
"""
import glob
import json
import os
import sys

TESTS = os.path.dirname(os.path.abspath(__file__))
BASELINE = os.path.join(TESTS, "architecture.json")
HELD = ("installs", "server_starts", "chrome_starts")
SAID = ("install_copies", "pages", "chrome_restarts", "waits_given_up")
WORDS = {"installs": "installs", "install_copies": "installs copied", "server_starts": "dashboard starts",
         "chrome_starts": "Chrome starts", "pages": "pages", "chrome_restarts": "Chrome started again",
         "waits_given_up": "waits given up"}


def record(line, of="txt"):
    """One line into this process's file of the run's records (`of`: its extension), when a run counts."""
    folder = os.environ.get("PR_WATCH_TEST_COUNTS")
    if folder:
        with open(os.path.join(folder, f"{os.getpid()}.{of}"), "a") as out:
            out.write(line + "\n")


def records(folder, of="txt"):
    """Every line of every process's file of that kind in `folder`, stripped."""
    for path in glob.glob(os.path.join(folder, f"*.{of}")):
        with open(path) as source:
            yield from (line.strip() for line in source)


def count(kind):
    """One more `kind` (HELD or SAID) for this process, when a run counts."""
    record(kind)


def totals(folder):
    """{kind: count} over every process's file in `folder`, every kind there (0 when none counted)."""
    found = dict.fromkeys(HELD + SAID, 0)
    for kind in records(folder):
        if kind in found:
            found[kind] += 1
    return found


def kept():
    with open(BASELINE, encoding="utf-8") as source:
        return json.load(source).get("suite", {})


def said(found, took=None):
    """One line: the run's minutes (`took` seconds, when given), then the counts in words."""
    counted = [f"{found[kind]} {WORDS[kind]}" for kind in HELD + SAID if found[kind] or kind in HELD]
    return " · ".join(([f"{took / 60:.1f} min"] if took is not None else []) + counted)


def check(found, baseline):
    """(ok, lines) for a full run's counts against the baseline: more of a held count than it keeps fails."""
    lines, ok = [], True
    lower_them = f"python3 tests/budget.py --lower {' '.join(str(found[name]) for name in HELD)}"
    missing = [WORDS[kind] for kind in HELD if kind not in baseline]
    if missing:
        lines.append(f"     no budget for {', '.join(missing)} yet: {lower_them}")
    for kind in HELD:
        if kind not in baseline:
            continue
        if found[kind] > baseline[kind]:
            ok = False
            lines.append(f"FAIL {found[kind]} {WORDS[kind]}, the budget is {baseline[kind]}: a test that needs one "
                         "more says why in DECISIONS.md and raises \"suite\" in tests/architecture.json")
        elif found[kind] < baseline[kind]:
            lines.append(f"     {found[kind]} {WORDS[kind]}, fewer than the budget's {baseline[kind]}: {lower_them}")
    return ok, lines


def lower(numbers):
    """The baseline's suite counts at most `numbers` (never a higher one); a count it does not keep yet is set."""
    with open(BASELINE, encoding="utf-8") as source:
        data = json.load(source)
    suite = data.setdefault("suite", {})
    for kind, value in zip(HELD, numbers):
        suite[kind] = min(value, suite.get(kind, value))
    with open(BASELINE, "w", encoding="utf-8") as out:
        json.dump(data, out, indent=2, sort_keys=True)
        out.write("\n")
    print(json.dumps(suite, indent=2, sort_keys=True))


def took_of(args):
    """(seconds, the other args) from `--took <seconds>` anywhere in args; None when not given."""
    if "--took" not in args:
        return None, args
    at = args.index("--took")
    try:
        return float(args[at + 1]), args[:at] + args[at + 2:]
    except (IndexError, ValueError):
        sys.exit(__doc__)


def main(args):
    """--check <folder> [--full] [--took <seconds>]: the run's minutes and the counts in words, the counts held
    against the baseline after a full run; 1 when over it."""
    if args[:1] == ["--lower"] and len(args) == 1 + len(HELD) and all(n.isdigit() for n in args[1:]):
        lower([int(n) for n in args[1:]])
        return 0
    took, args = took_of(args)
    if args[:1] != ["--check"] or len(args) not in (2, 3) or args[2:] not in ([], ["--full"]):
        sys.exit(__doc__)
    found = totals(args[1])
    print("     " + said(found, took))
    if args[2:] != ["--full"]:
        return 0
    ok, lines = check(found, kept())
    for line in lines or ["ok   within the budget in tests/architecture.json"]:
        print(line)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
