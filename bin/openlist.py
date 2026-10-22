#!/usr/bin/python3
"""A session reads its PR's open items word for word, read only:

    pr-watch-ctl.sh open <repo> <pr>

Every open finding, teammate's comment and handed change of the PR, each with its id, who owns it, where it stands and
its full text. The fallback when a message did not reach the session (it timed out): messages still go as before.
Only the session PR Watch told about the PR, or the ticket's own, may read it; exit 1 and why for another, a terminal,
or an unknown PR.

Why: the maintainer's session (2026-10-19) could not read h1-h3's text, because the messages carrying them had timed
out; it closed them against the story session's summary, and that summary of h2 was a guess.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller  # noqa: E402
from handed import api as handed  # noqa: E402
from health import api as health  # noqa: E402
import devtell  # noqa: E402
from myprs.api import findingwords  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

NO_SESSION = "run it from the Claude session PR Watch told: no Claude session runs this command"
WAITING, CALLS = "waiting", "calls"                    # teamcomments.flow()'s keys for an open comment


def finding_state(entry, one):
    """Where one finding stands for the session: its word on it, else told or not yet."""
    said = thread.answers_of(entry).get(one) or {}
    return said.get("word") or ("told, no word yet" if one in (entry.get("told") or {}) else "not told yet")


def finding_items(config, repo_name, number, owner):
    entry = thread.of(config["state_dir"], repo_name, number)
    return [(str(item.get("id")), f"finding · {owner} · {finding_state(entry, str(item.get('id')))}",
             findingwords.finding_text(item))
            for item in findingwords.open_findings(selfreview.read(config, repo_name, number))]


def comment_items(config, repo_name, number, owner):
    state_dir, record = config["state_dir"], teamcomments.found(config["state_dir"]).get(f"{repo_name}#{number}")
    flow = teamcomments.flow(state_dir, repo_name, number)
    items = []
    for stands, name in ((WAITING, "no word from the session yet"), (CALLS, "gone to the person")):
        for label in flow[stands]:
            found = teamcomments.named(record, label)
            said = "\n".join(f"{one.get('by')}: {one.get('text')}" for one in found.get("comments") or []
                             if not one.get("mine"))
            items.append((label, f"comment · {owner} · {name}", f"{teamcomments.place(found)}\n{said}"))
    return items


def change_items(config, repo_name, number, owner):
    return [(one, f"change handed by {change.get('by')} · {owner} · open",
             change.get("what", "") + (f"\nWhy: {change['why']}" if change.get("why") else ""))
            for one, change in handed.of(config["state_dir"], repo_name, number).items()
            if not change.get("done") and not change.get("closed")]


def listing(config, repo_name, number, who):
    """(exit code, what to print): the PR's open items in full, for the session `who` (caller.who()) PR Watch told."""
    if not who:
        return 1, NO_SESSION
    if not devtell.told_it(config, repo_name, number, who["session"]) \
            and not ticketsession.keeps(config, repo_name, number, who["session"]):
        return 1, f"PR Watch told another session about {repo_name} #{number}, not this one: claim it first " \
                  f"({devtell.ctl('claim', repo_name, number)})"
    owner = devtell.who(config, repo_name, number)
    items = (finding_items(config, repo_name, number, owner) + comment_items(config, repo_name, number, owner)
             + change_items(config, repo_name, number, owner))
    if not items:
        return 0, f"{repo_name} #{number}: nothing open"
    return 0, "\n\n".join([f"{repo_name} #{number}: {len(items)} open"]
                          + [f"{one} · {state}\n{text}" for one, state, text in items])


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "open" or not args[2].isdigit():
        sys.exit(__doc__)
    config = prwatch.load()
    code, printed = listing(config, prwatch.find_repo(config, args[1])["name"], int(args[2]), caller.who(health))
    print(printed)
    sys.exit(code)


if __name__ == "__main__":
    main()
