"""Which replies are the builds' own (the maintainer, 2026-10-14: "will builds still happen the whole week alongside with
my own use?"): the runners' sessions, counted apart from the maintainer's own and PR Watch's.

One rule, the dev board's too (devboard/hooks/reader/shares.ts, each runner's share): a runner session is one whose id
a runner wrote in sessions/<time>-<label>.txt.sid (runner/live.py, for every session runner/ts/session.ts starts: the
feature, bug and tools runners' builds, fixes and rebases, the watchdog's doctors, the errors triage, the groom),
named from 12 h before the week on; its subagents' and workflows' logs beside its transcript (<id>/**/*.jsonl) too.
Measured on 2026-10-14: the folders alone (the tools runner's tools-wt-runner, the work folders' pr-watch-work) found
6 % of the week, as the queue and bug runners run in the clone itself, beside the maintainer's own sessions; the ids
found all 36 %. PR Watch's sessions run in its checkouts: a project folder with "pr-watch-checkouts" in its name.
Pure but runner_ids, which reads sessions/.
"""
import os
from datetime import timedelta

BEFORE = timedelta(hours=12)     # a session started up to 12 h before the week may reply in it (shares.ts BEFORE_MS)
PR_WATCH = "pr-watch-checkouts"  # PR Watch's own checkouts: its reviews, fixes and channels


def runner_ids(folder, since):
    """The ids of the runner sessions whose answer file is named from 12 h before `since` on (this Mac's time:
    sessions/20261012-075959-build.txt.sid), as shares.ts takes them; none when `folder` is not there."""
    stamp = f"{(since - BEFORE).astimezone():%Y%m%d-%H%M%S}"
    try:
        names = os.listdir(folder)
    except OSError:
        return set()
    ids = set()
    for name in names:
        if name.endswith(".txt.sid") and not name.startswith(".") and name >= stamp:
            try:
                with open(os.path.join(folder, name)) as f:
                    ids |= {line.strip() for line in f if line.strip()}
            except OSError:                              # gone while read: the next look has it
                pass
    return ids


def is_runner(path, root, ids):
    """Whether the log at `path` (under `root`, Claude Code's projects folder) is a runner session's: its own id, or a
    folder on its way there (a subagent's or a workflow's log beside the transcript), is one of `ids`."""
    parts = os.path.relpath(path, root).split(os.sep)[1:]
    return any((p[:-len(".jsonl")] if p.endswith(".jsonl") else p) in ids for p in parts)


def is_pr_watch(path, root):
    """Whether the log at `path` is a PR Watch session's: its project folder is one of PR Watch's checkouts."""
    return PR_WATCH in os.path.relpath(path, root).split(os.sep)[0]


def parts(rows, root, ids):
    """The runners' replies and PR Watch's among `rows` ((time, units, output, path) each, as usage.py reads them)."""
    return ([r for r in rows if is_runner(r[3], root, ids)],
            [r for r in rows if not is_runner(r[3], root, ids) and is_pr_watch(r[3], root)])


def share(part, rows, used, begin, now):
    """What `part` used of the week from `begin` to `now`, in %: its units' share of all of `rows`' there, of `used`
    (the week as the gate reads it), the scale usage.py's course() draws with."""
    def units(rs):
        return sum(r[1] for r in rs if begin <= r[0] <= now)
    total = units(rows)
    return used * units(part) / total if total else 0.0
