#!/usr/bin/python3
"""A finding of your own PR's private review marked done, not relevant, fixed locally or left as is (a fallback taken:
settled, never fixed), or open again, with one line
saying why (bin/selfreview.py's record): the card's box on My PRs, and the command the review runs when your session
answers it (bin/threadreview.py). The card shows the why under the finding. A mark you set on the card is final
("markBy": "you"): the review's command never changes it, and your session is told (bin/threadcarry.py).
Fixed locally only once the review read your local work against the head it reviewed (bin/localreview.py); its marks
since that read are its answers there (open too: a push of that work carries the review over only once each open
finding has one; localreview.note_answer()). A finding the review and your session could not agree on is the person's
call (bin/settle/): only the card marks it then.

    selfmark.py <repo> <pr> <id> done|"not relevant"|"fixed locally"|"left as is"|open [--why "<one line>"]
                [--ac met|partly|missed]

A finding about a criterion (its "ac") that the review marks done or fixed locally gives that criterion's verdict
again from the code it read, with --ac: the command refuses without it. The card's marks need none.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import localreview  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from core.files import locked  # noqa: E402
from myprs import api as myprs  # noqa: E402
from settle import api as settle  # noqa: E402

WORDS = {"done": "done", "not relevant": "not relevant", selfreview.LOCALLY: selfreview.LOCALLY,
         selfreview.LEFT: selfreview.LEFT, "open": ""}


def mark(config, repo_name, number, finding, value, why="", by_hand=False, ac=None):
    """Marks one finding ("" takes the mark off); why: one line, shown under it ("" keeps none); by_hand: from the
    card, final for the review; ac: the verdict (met, partly, missed) of the criterion the finding is about, which
    the review gives again when it marks the finding done or fixed locally. Returns (ok, message)."""
    if value not in selfreview.MARKS:
        return False, f"not a mark: {value!r}"
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        record = selfreview.read(config, repo_name, number)
        found = next((item for item in (record or {}).get("findings") or [] if item.get("id") == finding), None)
        if not found:
            return False, f"{repo_name} #{number}: no finding {finding}"
        if found.get("markBy") == "you" and not by_hand:
            return False, f"{repo_name} #{number}: {finding} was marked {found['mark']} on the card by the person: final"
        yours = settle.calls([found], settle.of(config["state_dir"], repo_name, number))
        if not by_hand and value and finding in yours:
            return False, f"{repo_name} #{number}: {finding} went to the person (your call): they mark it on the card"
        if ac is not None and ac not in myprs.VERDICTS[:3]:
            return False, f"{repo_name} #{number}: not a verdict: {ac!r} (met, partly or missed)"
        if not by_hand and ac is None and value in ("done", selfreview.LOCALLY) and found.get("ac"):
            return False, (f"{repo_name} #{number}: {finding} is about AC {found['ac']}: give its verdict again from "
                           f"the code you read: --ac met|partly|missed")
        if value == selfreview.LOCALLY and not localreview.current(record):
            return False, (f"{repo_name} #{number}: {finding}: fixed locally only after a read of the local work: "
                           f"localreview.py read {repo_name} {number}")
        if value == selfreview.LOCALLY and localreview.stale(config, repo_name, number, record):
            return False, (f"{repo_name} #{number}: {finding}: your session sent a newer fix since the last read: "
                           f"read again: localreview.py read {repo_name} {number}")
        if ac and found.get("ac"):
            myprs.set_verdict(record.get("acs") or [], found["ac"], ac)
        found["mark"] = value
        found.pop("why", None)
        found.pop("markBy", None)
        if by_hand and value:
            found["markBy"] = "you"
        if str(why or "").strip():
            found["why"] = selfreview.text(prwatch.one_line(why), 300)
        localreview.note_answer(record, finding, not by_hand)   # a push of the work read waits for each answer
        prwatch.write_json(path, record)
    settle.closed(config["state_dir"], repo_name, number, [finding], value, by_hand)
    return True, f"{repo_name} #{number}: {finding} " + (f"marked {value}" if value else "open again") \
        + (f" ({found['why']})" if found.get("why") else "")


def main():
    args, named = sys.argv[1:5], {}
    rest = sys.argv[5:]
    while len(rest) >= 2 and rest[0] in ("--why", "--ac") and rest[0][2:] not in named:
        named[rest[0][2:]], rest = rest[1], rest[2:]
    if len(args) != 4 or rest or args[3] not in WORDS or not args[1].isdigit():
        sys.exit(__doc__)
    ok, message = mark(prwatch.load(), args[0], int(args[1]), args[2], WORDS[args[3]], named.get("why", ""),
                       ac=named.get("ac"))
    print(message)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
