#!/usr/bin/python3
"""A story waits for someone outside GitHub: a mark on the PR's ticket (bin/waits/), set by any session or tool:

    pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>" [--link <url>]   every PR of the ticket waits for them
    pr-watch-ctl.sh unwait <repo> <pr>                                 the mark goes

The ticket is the PR's story (bin/ticketsession.py of_pr()), in every repo; a PR with no ticket is its own. While Jira
is still asked for a subtask's story, wait and unwait are refused (a mark kept under the subtask would cover that PR
alone; the story's is not found by it) and the card offers no form. While the mark is set, every PR of yours on the
ticket shows "Waits for Lena" in amber on My PRs and the panel, and Merge holds them ("held: waits for Lena"); Review,
Fix and Push go on. Each command is one line in actions.log. A PR that is not one of your open PRs at the last check:
exit 1 and why. A mark goes when it is cleared (the command, Clear on the card), or once no open PR of yours is on its
ticket (forget()).

Why: the maintainer, 2026-10-12, on three PRs of one story green "Nothing open · waits for an approval" with Merge
on, while a question to a teammate on Slack was open: "we are waiting on something to be clarified, but the UI shows
green and ready for approvals, how shall we handle this case to be more visible?", then "queue the mark".
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import cardread  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketsession  # noqa: E402
from core import caller, clock  # noqa: E402
from health import api as health  # noqa: E402
from waits import api as waits  # noqa: E402

TERMINAL = "a terminal"                                # who set it, when no Claude session ran the command


def ticket(config, repo_name, number, review):
    """(the PR's ticket: its story, or "<repo>#<PR>" for a PR that names none; None while Jira is asked for the story;
    every key it goes by, the story first). review: its private review, else its card's facts (branch and title)."""
    found = ticketsession.of_pr(config, repo_name, number, review)
    mark = found["key"] and (found["ticket"] or found["key"])   # the story's, not its session's in one repo
    keys = [key for key in (mark, found["ticket"], *sorted(found["keys"])) if key]
    return mark, list(dict.fromkeys(keys))


def facts_of(config, repo_name, number, facts):
    """What the PR's ticket is read from: its private review, else facts."""
    return selfreview.read(config, repo_name, number) or facts


def card(config, marks, repo_name, number, review):
    """A My PRs card's "wait" (waits.card()): its ticket, and the mark on it or None. marks: waits.read()."""
    key, keys = ticket(config, repo_name, number, review)
    return waits.card(key, waits.of(marks, keys))


def who(config, repo_name, number, review):
    """Who the PR waits for, or None: Merge's facts (bin/mergefacts.py). No mark at all: no ticket is looked up."""
    marks = waits.read(config["state_dir"])
    found = marks and waits.of(marks, ticket(config, repo_name, number, review)[1])
    return found[1]["who"] if found else None


def yours(config, repo_name, number):
    """The PR's facts on the cards of the last check, when it is one of your open PRs there; else None."""
    cards = (cardread.load(config)["repos"].get(repo_name) or {}).get("mine") or []
    return next((pr for pr in cards if pr.get("number") == number), None)


def prs_of(config, keys):
    """"api #195 #196, web #12": your open PRs at the last check whose ticket goes by one of keys."""
    found = {}
    for name, cards in sorted(cardread.load(config)["repos"].items()):
        for pr in cards.get("mine") or []:
            if set(keys) & set(ticket(config, name, pr["number"], facts_of(config, name, pr["number"], pr))[1]):
                found.setdefault(name, []).append(f"#{pr['number']}")
    return ", ".join(f"{name} {' '.join(numbers)}" for name, numbers in found.items())


def unknown(own):
    """(exit code, what to print) while Jira is asked for the story of `own` (a subtask's key)."""
    return 1, (f"{own}'s story is not known yet: PR Watch is asking Jira. Run it again in a minute, so the mark "
               "covers every PR of the story.")


def wait(config, repo_name, number, facts, said, by, now=None):
    """(exit code, what to print): the PR's ticket waits for said["who"]: said["what"] (said["link"]: "" for none).
    by: who ran it (a session's name); its actions.log line names the command too."""
    key, keys = ticket(config, repo_name, number, facts_of(config, repo_name, number, facts))
    if not key:
        return unknown(keys[0])
    at = (now or prwatch.clock()).strftime(clock.STAMP)
    mark, wrong = waits.put(config["state_dir"], prwatch.log_action, (repo_name, number, f"{by}: pr-watch-ctl.sh wait"),
                            key, said, by, at)
    if not mark:
        return 1, wrong
    return 0, (f"{key} waits for {mark['who']}: {prs_of(config, keys) or f'{repo_name} #{number}'} hold their merge "
               f"until `pr-watch-ctl.sh unwait {repo_name} {number}`. Review, Fix and Push go on.")


def unwait(config, repo_name, number, facts, by):
    """(exit code, what to print): the mark on the PR's ticket goes."""
    key, keys = ticket(config, repo_name, number, facts_of(config, repo_name, number, facts))
    if not key:
        return unknown(keys[0])                          # its story's mark is not found by the subtask's key
    found = waits.of(waits.read(config["state_dir"]), keys)
    if not found:
        return 0, f"{key} waits for nobody: nothing to clear"
    waits.clear(config["state_dir"], prwatch.log_action, (repo_name, number, f"{by}: pr-watch-ctl.sh unwait"), found[0])
    return 0, f"{found[0]} waits for nobody now: Merge may merge its PRs again."


def forget(config, read):
    """The marks of tickets no open PR of yours is on go (read: every repo, as the last read has it, each with
    "mine"; None when one was not read well). Nothing goes while Jira is asked for an open PR's story: its mark may
    be that one. Returns what to log."""
    marks = waits.read(config["state_dir"])
    if not marks or read is None:
        return []
    tickets = [ticket(config, repo["name"], pr["number"], facts_of(config, repo["name"], pr["number"], pr))
               for repo in read for pr in repo["mine"] or []]
    if any(key is None for key, _ in tickets):
        return []
    return [f"{gone}: no open PR of yours is on it, its wait mark cleared"
            for gone in waits.forget(config["state_dir"], {one for _, keys in tickets for one in keys})]


def parsed(args):
    """(word, repo, number, {who, what, link}) of the command line, or None."""
    link = ""
    if len(args) >= 2 and args[-2] == "--link":
        args, link = args[:-2], args[-1]
    if len(args) == 3 and args[0] == "unwait" and args[2].isdigit():
        return args[0], args[1], int(args[2]), {}
    if len(args) == 5 and args[0] == "wait" and args[2].isdigit():
        return args[0], args[1], int(args[2]), {"who": args[3], "what": args[4], "link": link}
    return None


def main():
    found = parsed(sys.argv[1:])
    if not found:
        sys.exit(__doc__)
    word, repo_arg, number, said = found
    config = prwatch.load()
    repo = prwatch.find_repo(config, repo_arg)
    facts = yours(config, repo["name"], number)
    if not facts:
        print(f"{repo['name']} #{number} is not one of your open PRs at the last check: nothing changed")
        sys.exit(1)
    session = caller.who(health)
    by = session["name"] if session else TERMINAL
    code, text = wait(config, repo["name"], number, facts, said, by) if word == "wait" \
        else unwait(config, repo["name"], number, facts, by)
    print(text)
    sys.exit(code)


if __name__ == "__main__":
    main()
