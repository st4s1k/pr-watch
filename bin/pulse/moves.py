"""What moved in one repo between two checks, from the cards each check wrote (bin/cardread.py): a PR new or pushed, a
person's review or approval (reviews.verdicts), its checks gone red or green again, and main's own CI gone red or green
again (the cards' mainCi, bin/mainci.py). The PRs gone from the list are returned apart: their fate (merged, closed)
is one read each (fate.py)."""

SETTLED = ("red", "green")                             # checks as last settled: running, amber, none keep it
VERDICTS = ("reviewed", "approved")
MAIN_MOVES = {"red": "main-red", "green": "main-green"}   # main's CI settled so: its line's kind


def line(at, repo, number, kind, who, mine, check=None):
    """One line of pulse.log: when a check saw the move, the repo's short name, the PR (None for main), the kind, who
    moved (a login, or None), whether the PR is yours, and for "red" and "main-red" the failing check's name."""
    return {"at": at, "repo": repo, "pr": number, "kind": kind, "who": who, "mine": mine, "check": check}


def newer(verdict, kept):
    """True when a verdict as read now is later than the one kept: a dismissed review leaves an older one listed,
    which never takes the kept one's place."""
    return not kept or (verdict.get("at") or "") > (kept.get("at") or "")


def seen(pr, author, mine, before=None):
    """What the pulse keeps of a PR as read now, to compare with at the next check: its head, author, whether it is
    yours, its checks as last settled, and each person's latest verdict of each kind seen (one the read no longer
    lists, dismissed, stays)."""
    state = (pr.get("ci") or {}).get("state")
    verdicts = {login: dict(kinds) for login, kinds in ((before or {}).get("verdicts") or {}).items()}
    for login, kinds in (pr.get("verdicts") or {}).items():
        kept = verdicts.setdefault(login, {})
        kept.update({kind: verdict for kind, verdict in kinds.items() if newer(verdict, kept.get(kind))})
    return {"head": str(pr.get("head") or "")[:7], "author": author, "mine": mine,
            "ci": state if state in SETTLED else (before or {}).get("ci"), "verdicts": verdicts}


def commit_of(verdicts, login, kind):
    """The commit of a person's verdict of one kind, or None when there is none."""
    return ((verdicts.get(login) or {}).get(kind) or {}).get("commit")


def listed(cards, me):
    """{number (text): (the PR as read, its author, mine)} of one repo's cards: others' PRs and yours."""
    found = {str(pr["number"]): (pr, pr.get("author"), False) for pr in cards.get("prs") or []}
    found.update({str(pr["number"]): (pr, me, True) for pr in cards.get("mine") or []})
    return found


def failing_check(pr):
    """The name of the check that makes a PR red: the first failing one, required ones first (cardread.ci_of)."""
    return (((pr.get("ci") or {}).get("failing") or [{}])[0]).get("name")


def moved(at, repo, number, old, now, pr):
    """The lines of one PR's moves: old is what was kept of it at the last check (None: new to the list)."""
    found, who, mine = [], now["author"], now["mine"]
    if old is None:
        found.append(line(at, repo, number, "new", who, mine))
    elif old.get("head") != now["head"]:
        found.append(line(at, repo, number, "pushed", who, mine))
    before = (old or {}).get("verdicts") or {}
    for login, kinds in sorted(now["verdicts"].items()):      # a review on a commit not reviewed so before
        found += [line(at, repo, number, kind, login, mine) for kind in VERDICTS
                  if kind in kinds and kinds[kind].get("commit") != commit_of(before, login, kind)]
    was = (old or {}).get("ci")
    if now["ci"] == "red" and was != "red":
        found.append(line(at, repo, number, "red", None, mine, failing_check(pr)))
    elif now["ci"] == "green" and was == "red":
        found.append(line(at, repo, number, "green", None, mine))
    return found


def compare(at, repo, before, cards, me):
    """(the lines of what moved in one repo, what to keep of each PR listed now, {number: what was kept of each PR
    gone from the list}). before: {number: what was kept of each PR at the last check}."""
    lines, kept = [], {}
    for number, (pr, author, mine) in listed(cards, me).items():
        old = before.get(number)
        kept[number] = seen(pr, author, mine, old)
        lines += moved(at, repo, int(number), old, kept[number], pr)
    return lines, kept, {number: old for number, old in before.items() if number not in kept}


def main_settled(ci, was):
    """Main's CI as last settled, red or green, from the cards' mainCi: running, none, or a read that failed keep
    `was`."""
    state = (ci or {}).get("state")
    return state if state in SETTLED and not (ci or {}).get("error") else was


def main_moved(at, repo, was, ci, first):
    """(the line of main's CI gone red or green again since the last check, if it did; main as settled now). was: as
    settled at the last check (None: not settled yet); first: main's first sight, no line (a repo just added, the
    first check after an update)."""
    now = main_settled(ci, was)
    if first:
        return [], now
    if now == "red" and was != "red":
        return [line(at, repo, None, MAIN_MOVES[now], None, False, failing_check({"ci": ci}))], now
    if now == "green" and was == "red":
        return [line(at, repo, None, MAIN_MOVES[now], None, False)], now
    return [], now
