#!/usr/bin/python3
"""A PR waits for someone outside GitHub: a mark on the PR's ticket (bin/waits/), set by any session or tool:

    pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>" [--link <url>]   that PR and the PRs on it wait for them
    pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>" --story          every PR of the ticket waits for them
    pr-watch-ctl.sh unwait <repo> <pr>                                 the mark goes

The ticket is the PR's story (bin/ticketsession.py of_pr()), in every repo; a PR with no ticket is its own. One mark
per ticket: a new wait replaces it. Without --story it holds the PR it names and every open PR of yours stacked on it
(its base chain reaches the PR, bin/waits/ holds()); with --story, or a mark kept from before 2026-10-16, every PR of
yours on the ticket. While Jira is still asked for a subtask's story, wait and unwait are refused (a mark kept under
the subtask would cover that PR alone; the story's is not found by it) and the card offers no form. A held PR shows
"Waits for Lena" in amber on My PRs and the panel, and Merge holds it ("held: waits for Lena"); the story's other PRs
go on, and Review, Fix and Push go on. Each command is one line in actions.log. A PR that is not one of your open PRs
at the last check: exit 1 and why. A mark goes when it is cleared (the command, Clear on the card), once no open PR
of yours is on its ticket, or once the PR it names is not open (forget()).

Why: the maintainer, 2026-10-12, on three PRs of one story green "Nothing open · waits for an approval" with Merge
on, while a question to a teammate on Slack was open: "we are waiting on something to be clarified, but the UI shows
green and ready for approvals, how shall we handle this case to be more visible?", then "queue the mark". Then
2026-10-16, on a wait for one PR's question that held a green, approved PR of the same story that the question did
not touch, and unwait lifting the PR's hold with it: "yes on the narrower wait" (the PR and its stack; --story for
all).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from cards.api import authors  # noqa: E402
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


def mine_in(config, repo_name):
    """Your open PRs in the repo on the cards of the last check."""
    return (cardread.load(config)["repos"].get(repo_name) or {}).get("mine") or []


def holding(config, marks, repo_name, number, keys):
    """(ticket, mark) on the PR's ticket keys when it holds the PR (waits.holds()), else None."""
    found = waits.of(marks, keys)
    held = found and (not found[1].get("pr") or waits.holds(found[1], repo_name, number, mine_in(config, repo_name)))
    return found if held else None


def you(config, repo_name, number):
    """The names you go by: the repo's "me" (your login) and, the PR being yours, its author's login and GitHub name
    as the cards keep them (bin/cards/authors.py, no GitHub read). A mark on one of them is yours (waits.card())."""
    repo = next((one for one in config["repos"] if one["name"] == repo_name), {})
    author = authors.of_pr(config["state_dir"], repo_name, number, repo.get("host") or "") or {}
    return tuple(name for name in (repo.get("me"), author.get("login"), author.get("name")) if name)


def card(config, marks, repo_name, number, review):
    """A My PRs card's "wait" (waits.card()): its ticket, and the mark holding it or None, "yours" when it is on you.
    marks: waits.read()."""
    key, keys = ticket(config, repo_name, number, review)
    found = holding(config, marks, repo_name, number, keys)
    return waits.card(key, found, you(config, repo_name, number) if found else ())


def who(config, repo_name, number, review):
    """Who the PR waits for, "you" for a mark on you (waits.waits_for()), or None: Merge's facts (bin/mergefacts.py).
    No mark at all: no ticket is looked up."""
    marks = waits.read(config["state_dir"])
    return waits.waits_for(marks and card(config, marks, repo_name, number, review)["mark"])


def yours(config, repo_name, number):
    """The PR's facts on the cards of the last check, when it is one of your open PRs there; else None."""
    return next((pr for pr in mine_in(config, repo_name) if pr.get("number") == number), None)


def prs_of(config, keys, mark):
    """("api #195 #196, web #12", how many): your open PRs at the last check whose ticket goes by one of keys and
    that the mark holds."""
    found, count = {}, 0
    for name, cards in sorted(cardread.load(config)["repos"].items()):
        for pr in cards.get("mine") or []:
            if set(keys) & set(ticket(config, name, pr["number"], facts_of(config, name, pr["number"], pr))[1]) \
                    and waits.holds(mark, name, pr["number"], cards.get("mine") or []):
                found.setdefault(name, []).append(f"#{pr['number']}")
                count += 1
    return ", ".join(f"{name} {' '.join(numbers)}" for name, numbers in found.items()), count


def unknown(own):
    """(exit code, what to print) while Jira is asked for the story of `own` (a subtask's key)."""
    return 1, (f"{own}'s story is not known yet: PR Watch is asking Jira. Run it again in a minute, so the mark "
               "covers every PR of the story.")


def wait(config, repo_name, number, facts, said, by, now=None):
    """(exit code, what to print): the PR's ticket waits for said["who"]: said["what"] (said["link"]: "" for none),
    holding the PR and the PRs on it, or with said["story"] every PR of the ticket. by: who ran it (a session's name); its actions.log line names the command too."""
    key, keys = ticket(config, repo_name, number, facts_of(config, repo_name, number, facts))
    if not key:
        return unknown(keys[0])
    at = (now or prwatch.clock()).strftime(clock.STAMP)
    mark, wrong = waits.put(config["state_dir"], prwatch.log_action, (repo_name, number, f"{by}: pr-watch-ctl.sh wait"),
                            key, said, by, at)
    if not mark:
        return 1, wrong
    held, count = prs_of(config, keys, mark)
    return 0, (f"{key} waits for {mark['who']}: {held or f'{repo_name} #{number}'} "
               f"{'hold their' if count > 1 else 'holds its'} merge until `pr-watch-ctl.sh unwait {repo_name} {number}`. "
               "Review, Fix and Push go on.")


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
    """The marks of tickets no open PR of yours is on go, and those set on a PR that is not open (read: every repo,
    as the last read has it, each with "mine"; None when one was not read well). Nothing goes while Jira is asked for
    an open PR's story: its mark may be that one. Returns what to log."""
    if read is not None:                                  # a PR no longer open waits for no other PR either
        waits.after_forget(config["state_dir"], {f"{repo['name']}#{pr['number']}" for repo in read
                                                 for pr in repo["mine"] or []})
    marks = waits.read(config["state_dir"])
    if not marks or read is None:
        return []
    tickets = [ticket(config, repo["name"], pr["number"], facts_of(config, repo["name"], pr["number"], pr))
               for repo in read for pr in repo["mine"] or []]
    if any(key is None for key, _ in tickets):
        return []
    open_keys = {one for _, keys in tickets for one in keys}
    open_prs = {f"{repo['name']}#{pr['number']}" for repo in read for pr in repo["mine"] or []}
    return [f"{gone}: no open PR of yours is on it, its wait mark cleared" if gone not in open_keys
            else f"{gone}: {marks[gone]['pr'].replace('#', ' #')} is not open, its wait mark cleared"
            for gone in waits.forget(config["state_dir"], open_keys, open_prs)]


def parsed(args):
    """(word, repo, number, {who, what, link, story}) of the command line, or None."""
    link, story = "", "--story" in args[5:]
    args = args[:5] + [arg for arg in args[5:] if arg != "--story"]
    if len(args) >= 2 and args[-2] == "--link":
        args, link = args[:-2], args[-1]
    if len(args) == 3 and args[0] == "unwait" and args[2].isdigit():
        return args[0], args[1], int(args[2]), {}
    if len(args) == 5 and args[0] == "wait" and args[2].isdigit():
        return args[0], args[1], int(args[2]), {"who": args[3], "what": args[4], "link": link, "story": story}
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
