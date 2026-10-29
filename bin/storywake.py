#!/usr/bin/python3
"""Code wakes a story's implementing session only when a change in My PRs is its own job, with no Claude turn of ours.
At each check (bin/cardread.py save()), for each running story, it compares the story's PRs with what it told before
and sends the session one message with a line for each of these, once per (PR, state):

- merged: a PR of the story that was open at the last check is merged, or closed without a merge;
- ac: the PR's private review found a criterion missed or partly met;
- stuck: a PR nobody can act on: a message to its session did not go, its fix session is gone, a rebase skipped as
  "yours to do", or a required check fails with no session on it.

Nothing for findings, checks that are not required, retries or rebases that went fine: those stay with the fix
sessions and the status line (bin/storystatus.py). A PR whose telling was stopped or refused by the story's session
sends nothing, and a PR whose thread already tells that session (its rebase, its checks) is no wake.

Kept per story in <ticket folder>/prs-told.json: {"open": ["api#112", …] (the PRs open at the last check), "told":
{"api#112": ["merged", "ac:2:missed", "stuck:rebase:<head>"]}}. The first check of a story only notes which PRs are
open, so none is called gone. A state is marked told before the send: a send that fails is logged, not tried again at
the next check. A criterion met again leaves the file, so it is told anew if it fails again.

    storywake.py run <story> <payload: json {"lines", "gone"}> <state folder>

The send takes up to 2 min (the door, bin/reviews/tell.py), so due() starts it in a process of its own, never in the check's.

Why: the maintainer, 2026-10-19, after typing "check the review sessions again" into a story's session to learn its
PRs' state: "I want the impl session to get notified if something meaningful, important to it changes in My PRs", then
"code can send notifications automatically ... not every notification has to be processed by AI".
"""
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import closedpr  # noqa: E402
import devhands  # noqa: E402
import devend  # noqa: E402
import devstart  # noqa: E402
import devtell  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import storystatus  # noqa: E402
import ticketsession  # noqa: E402
from core import files, messenger  # noqa: E402
from health import api as health  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase  # noqa: E402
from tickets import api as tickets  # noqa: E402

FILE = "prs-told.json"                                 # in the ticket's folder ($WORK of the session)
MERGED = "{repo} #{pr} merged: start the next subtask if it waits on it."
MERGED_OR_CLOSED = "{repo} #{pr} merged or closed: start the next subtask if it waits on it."
CLOSED = "{repo} #{pr} was closed without a merge: check whether the story still needs it."
GAP = "{repo} #{pr}: the review found AC {ac} {verdict}: update your plan."
STUCK = "{repo} #{pr} is stuck and nobody can act on it: {why}. Tell your user in one line."
VERDICTS = {"missed": "missed", "partly": "partly met"}      # a criterion's verdict -> its words
GONE = {"merged": MERGED, "closed": CLOSED, None: MERGED_OR_CLOSED}   # closedpr.state()'s word -> the line
YOURS = ", yours to do"                                # a rebase skip that is the author's (rebase/words.py)
SESSION_ON_IT = ("starting", "held")                    # a fix session's start while a session is on the PR (a "started" one: health.live())


def pr_key(repo_name, number):
    return f"{repo_name}#{int(number)}"


def stuck(config, repo_name, pr, story_session):
    """(state key, why) of a PR nobody can act on, else None. None while the PR's thread tells the story's session
    already (bin/rebasetell.py, bin/checksession/checktell.py)."""
    number = pr["number"]
    current = ticketsession.current(config, repo_name, number)
    if (current or {}).get("session") == story_session:
        return None
    told = devtell.of(config, repo_name, number).get("told") or {}
    if told.get("status") in messenger.MISSED and told.get("session") != story_session:
        return f"stuck:send:{told.get('at')}", "a message to its session did not go"
    kept = devstart.of_ticket(config, repo_name, number, selfreview.read(config, repo_name, number))
    if kept.get("fix") and kept.get("state") == "ended" and not kept.get("done") and not current \
            and devend.left(config, [(repo_name, number, selfreview.read(config, repo_name, number) or {})]):
        return f"stuck:fixer:{kept.get('at')}", "its fix session is gone"
    result = rebase.results(prwatch.HOST, config, repo_name).get(number)
    if (rebase.result_card(result, pr.get("head")) or {}).get("state") == "skipped":
        said = rebase.session_line(result, rebase.on(config)) or ""
        if said.endswith(YOURS):
            return f"stuck:rebase:{pr.get('head')}", said
    ci = pr.get("ci") or {}
    required = [check["name"] for check in ci.get("failing") or [] if check.get("required")]
    if ci.get("state") == "red" and required and not current and kept.get("state") not in SESSION_ON_IT \
            and health.live(kept) is False:
        return f"stuck:check:{required[0]}:{pr.get('head')}", f"the required check {required[0]} fails and no session is on it"
    return None


def wakes(config, repo_name, pr, session):
    """[(state key, line)] of a PR now, in the order told: its criteria's gaps, then stuck."""
    number = pr["number"]
    review = selfreview.read(config, repo_name, number) or {}
    found = [(f"ac:{ac}:{verdict}", GAP.format(repo=repo_name, pr=number, ac=ac, verdict=VERDICTS[verdict]))
             for ac, verdict in myprs.criteria_gaps(review.get("acs") or []).items()]
    why = stuck(config, repo_name, pr, session)
    return found + ([(why[0], STUCK.format(repo=repo_name, pr=number, why=why[1]))] if why else [])


def muted(config, repo_name, number, session):
    """True when the session was stopped for the PR or said it is not its own: nothing about it goes to it."""
    tell = devtell.of(config, repo_name, number)
    return devtell.stopped_for(tell, session) or bool(devtell.refused(tell, session))


def lines(config, story, record, found, kept):
    """(the lines to send, the PRs gone [[repo, number]], the file's new content) of the story `story` whose start is
    `record`: `found` its open PRs [(repo name, card)], `kept` the file as it was. A state in the file is not sent
    again; a PR the last check had open and this one has not is gone, once."""
    session = record.get("session")
    told = {key: list(states) for key, states in (kept.get("told") or {}).items()}
    now_open = [pr_key(repo_name, pr["number"]) for repo_name, pr in found]
    texts, gone = [], []
    for repo_name, pr in found:
        key = pr_key(repo_name, pr["number"])
        found_now = [] if muted(config, repo_name, pr["number"], session) else wakes(config, repo_name, pr, session)
        for state, text in found_now:
            if state not in told.get(key, []):
                texts.append(text)
                told.setdefault(key, []).append(state)
        told[key] = [state for state in told.get(key, [])      # a criterion met again is told anew if it fails again
                     if not state.startswith("ac:") or state in {now for now, _ in found_now}]
    for key in kept.get("open") or []:
        if key not in now_open and "merged" not in told.get(key, []):
            repo_name, number = key.rsplit("#", 1)
            told.setdefault(key, []).append("merged")
            if not muted(config, repo_name, int(number), session):
                gone.append([repo_name, int(number)])
    return texts, gone, {"open": now_open, "told": told}


def due(config, repos, start=None):
    """At the check, for each running story with a session (repos: {repo name: its cards}): the lines it is told are
    marked told, and sent in a process of its own (start(story, payload), else spawn()). The first check of a story
    only notes its open PRs, so none is called gone."""
    running = tickets.started(config["state_dir"])
    stories = storystatus.by_story(config, repos, running)
    start = start or (lambda story, payload: devhands.spawn(os.path.abspath(__file__), config["state_dir"], story, payload))
    for story, record in running.items():
        if not record.get("session"):
            continue
        path = os.path.join(tickets.folder(config["state_dir"], record["key"]), FILE)
        with files.locked(path):
            kept = files.read_json(path)
            texts, gone, content = lines(config, story, record, stories.get(story, []), kept if "open" in kept else {})
            files.write_json(path, content)
        if texts or gone:
            start(story, json.dumps({"lines": texts, "gone": gone}))


def gone_line(config, repo_name, number, read=None):
    """The line of a PR no longer open: merged, closed, or both when GitHub is not asked well."""
    try:
        shown = closedpr.state(devhands.watched(config, repo_name), number, read)
    except devhands.Refused:                          # the repo is no longer watched: GitHub is not asked
        shown = None
    return GONE[(shown or {}).get("word")].format(repo=repo_name, pr=number)


def run(config, story, payload, send=None, read=None):
    """The story's session hears the payload's lines ({"lines", "gone"}) in one message, once (its mark is the lines'
    hash); a story whose session does not run is not told. In actions.log either way. send(config, record, text,
    once): the session's own telling (ticketstart.Acts().tell), when not given. Returns what was said."""
    given = json.loads(payload)
    texts = list(given.get("lines") or []) + [gone_line(config, repo_name, number, read)
                                              for repo_name, number in given.get("gone") or []]
    record = tickets.start_record(config["state_dir"], story)
    if record.get("state") != "started" or not record.get("session"):
        said = f"{story}'s session does not run: not told"
    else:
        text = "\n".join(texts)
        mark = f"(PR Watch {hashlib.sha1(text.encode()).hexdigest()[:8]})"
        if send is None:
            import ticketstart                            # here: it starts the ticket's sessions, a big import
            send = ticketstart.Acts().tell
        status, notice = send(config, record, f"{text}\n\n{mark}", once=mark)
        said = f"{record.get('name')} told ({status}" + (f": {prwatch.one_line(notice, 120)})" if notice else ")")
    prwatch.log_action(config["state_dir"], f"{story}: {len(texts)} line(s) of My PRs for its session; {said}")
    return said


def main():
    args = sys.argv[1:]
    if len(args) != 4 or args[0] != "run":
        sys.exit("storywake.py run <story> <payload> <state folder>")
    config = prwatch.load()
    if devhands.same_state(config, args[3]):
        run(config, args[1], args[2])


if __name__ == "__main__":
    main()
