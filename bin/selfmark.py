#!/usr/bin/python3
"""A finding of your own PR's private review marked done, not relevant or fixed locally, or open again, with one line
saying why (bin/selfreview.py's record): the card's box on My PRs, and the command the review that answers on the PR's
channel runs when the other side answers (bin/channeljoin.py). The card shows the why under the finding. A mark you set
on the card is final ("markBy": "you"): the review's command never changes it, and the PR's open channel is told.
Fixed locally only once the review read your local work against the head it reviewed (bin/localreview.py).

    selfmark.py <repo> <pr> <id> done|"not relevant"|"fixed locally"|open [--why "<one line>"]
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import localreview  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from filelock import locked  # noqa: E402

WORDS = {"done": "done", "not relevant": "not relevant", selfreview.LOCALLY: selfreview.LOCALLY, "open": ""}


def mark(config, repo_name, number, finding, value, why="", by_hand=False):
    """Marks one finding ("" takes the mark off); why: one line, shown under it ("" keeps none); by_hand: from the
    card, final for the review. Returns (ok, message)."""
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
        if value == selfreview.LOCALLY and not localreview.current(record):
            return False, (f"{repo_name} #{number}: {finding}: fixed locally only after a read of the local work: "
                           f"localreview.py read {repo_name} {number}")
        found["mark"] = value
        found.pop("why", None)
        found.pop("markBy", None)
        if by_hand and value:
            found["markBy"] = "you"
        if str(why or "").strip():
            found["why"] = selfreview.text(prwatch.one_line(why), 300)
        prwatch.write_json(path, record)
    return True, f"{repo_name} #{number}: {finding} " + (f"marked {value}" if value else "open again") \
        + (f" ({found['why']})" if found.get("why") else "")


def main():
    args, why = sys.argv[1:], ""
    if len(args) == 6 and args[4] == "--why":
        args, why = args[:4], args[5]
    if len(args) != 4 or args[3] not in WORDS or not args[1].isdigit():
        sys.exit(__doc__)
    ok, message = mark(prwatch.load(), args[0], int(args[1]), args[2], WORDS[args[3]], why)
    print(message)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
