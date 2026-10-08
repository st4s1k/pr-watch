"""The check's turn (the host's check point): what moved since the last check, from the cards it just wrote, added to
pulse.log (logfile.py), and what the pulse saw kept for the next check in <state_dir>/pulse/seen.json:

    {"<repo name>": {"prs": {"<number>": moves.seen()}, "gone": {"<number>": moves.seen() and "goneAt"},
                     "main": main's CI as last settled, "red" or "green" (moves.main_settled), or None}}

A repo the pulse has not seen yet (the first check, a repo just added) writes no line: what it finds was there before.
A repo whose read failed this check keeps what was seen. A PR gone from the list waits in "gone" until its fate is
read (fate.py), then is one line, "merged" or "closed", once: a later check, or one after a restart, finds it no
more."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log  # noqa: E402
from pulse import fate, logfile, moves  # noqa: E402

FOLDER = "pulse"
CARDS = "dashboard-cards.json"                         # the cards the check wrote, whole (bin/cardread.py FILE)
FATES_PER_CHECK = 20                                   # gone PRs read per check: the others wait for the next
GIVE_UP = 86400                                        # s: a gone PR whose fate does not read is let go after a day;
                                                       # one read open while the list missed it is read again after one
SOURCE = "pulse"                                       # the Errors panel's name for this feature's failures
FAILED = "The log of what moved was not written"


def seen_path(state_dir):
    return os.path.join(state_dir, FOLDER, "seen.json")


def seconds(at, since):
    return (clock.parse_stamp(at) - clock.parse_stamp(since)).total_seconds()


def fates(host, repo, gone, at, reads):
    """(the lines of the gone PRs whose fate read, those still to read, those still open: kept as listed, with when
    the list missed them, missedAt). reads: the reads left this check, an iterator; one gone PR with none left waits
    for the next check. One read open is not read again for a day while the list misses it (a list at its limit
    misses the same oldest PRs at every check)."""
    lines, waiting, still_open = [], {}, {}
    for number, entry in sorted(gone.items(), key=lambda item: int(item[0])):
        if entry.get("missedAt") and seconds(at, entry["missedAt"]) < GIVE_UP:
            still_open[number] = entry
            continue
        entry = dict(entry, goneAt=entry.get("goneAt") or at)
        if next(reads, None) is None:
            waiting[number] = entry
            continue
        try:
            kind, who = fate.of(host, repo, number)
        except Exception:                                 # tried again at the next check, for a day
            if seconds(at, entry["goneAt"]) < GIVE_UP:
                waiting[number] = entry
            continue
        if kind:
            lines.append(moves.line(at, repo["name"], int(number), kind, who, entry.get("mine", False)))
        else:                                             # the list missed it: no move, and none when it is back
            still_open[number] = dict({key: value for key, value in entry.items() if key != "goneAt"}, missedAt=at)
    return lines, waiting, still_open


def repo_turn(host, repo, cards, before, at, reads):
    """(the lines of what moved in one repo, what to keep of it). cards: its cards as this check wrote them;
    before: what was kept of it (None: not seen yet)."""
    if not cards or cards.get("stale") or cards.get("error"):
        return [], before                                 # not read this check: as it was
    main_lines, main = moves.main_moved(at, repo["name"], (before or {}).get("main"), cards.get("mainCi"),
                                        before is None or "main" not in before)
    if before is None:                                    # its first sight: the PRs and main as they are, no line
        return [], {"prs": moves.compare(at, repo["name"], {}, cards, repo.get("me"))[1], "gone": {}, "main": main}
    known = dict(before.get("gone") or {}, **(before.get("prs") or {}))   # one that came back is no new PR
    lines, prs, gone = moves.compare(at, repo["name"], known, cards, repo.get("me"))
    closed, waiting, still_open = fates(host, repo, gone, at, reads)
    return lines + closed + main_lines, {"prs": dict(prs, **still_open), "gone": waiting, "main": main}


def after_check(host, config, state_dir, at):
    """The check's turn. Never raises: a failure is one record in the Errors panel, and the next check tries again."""
    try:
        cards = files.read_tables(os.path.join(state_dir, CARDS)).get("repos") or {}
        before, kept, lines, reads = files.read_tables(seen_path(state_dir)), {}, [], iter(range(FATES_PER_CHECK))
        for repo in config.get("repos") or []:
            found, keep = repo_turn(host, repo, cards.get(repo["name"]), before.get(repo["name"]), at, reads)
            lines += found
            if keep is not None:
                kept[repo["name"]] = keep
        files.write_json(seen_path(state_dir), kept)      # first: a move is never written twice
        logfile.add(state_dir, lines)
        logfile.prune(state_dir, clock.parse_stamp(at))
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: the log stays as it was
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)
