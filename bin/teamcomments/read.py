"""The read of GitHub: each open PR of yours, its teammates' open review threads, their comments in its conversation
and their reviews' own text (conversation.py), and who asks for changes, after each check of the watcher, written
whole to <state_dir>/team-comments/read.json under its lock (a thread read again just before a post replaces its own:
keep(); the check's write keeps that for a PR it did not read now):

    {"<repo name>#<number>": {"updatedAt": the PR's updated time as read (read again only once it moves), "readAt",
                              "shape": what the read took (SHAPE; a record of another shape is read again once),
                              "changesRequested": [the logins whose last say on it is a change request],
                              "approvals": {login: when their latest approval was given (yours and bots' left out)},
                              "threads": [thread, …] in GitHub's order, then the comments on no line, oldest first}}

    thread:  {"id" (GitHub's node id), "path", "line", "outdated", "url" (its first comment), "by" (who opened it),
              "answered" (your reply is its last), "resolved" (GitHub has it resolved), "comments": [{"id", "by",
              "at", "text", "url", "mine"}, …]}; a comment on no line has its "kind" too, and your replies that answer
              it (conversation.py, named.py)

Your PRs and their updated time come from the cards the check read (<state_dir>/dashboard-cards.json,
bin/cardread.py): a PR whose time did not move costs no read, unless it has something open (a thread, a change
request), read again every AGAIN s (GitHub's updated time does not count a resolve or a dismissal; it does count a new
comment or review, so a comment on no line alone is no reason to read again). Only threads whose first comment is not
yours; a resolved one stays, marked resolved (its card shows it so, and nothing waits on it). A
pr-review lock or the old Stale-main guard's hold
(core.reviewbody) is no change request. A repo the check did not read well keeps its PRs as last read; a PR of yours
no longer open goes. A read that fails keeps what was read before (read again at the next check); the failure is one
record in the Errors panel, unless the check's own chip says it (not logged in, the rate limit, GitHub down, out of
reach)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, github, log, reviewbody  # noqa: E402
from teamcomments import authors, conversation  # noqa: E402

FOLDER = "team-comments"
CARDS = "dashboard-cards.json"                         # the cards the check read (bin/cardread.py's FILE)
PAGES = 10                                             # of 100 threads: a PR's 1000 threads at most
TEXT = authors.TEXT                                    # characters kept of a comment in a thread
THREAD = """id isResolved isOutdated path line originalLine
        comments(first: 50) { nodes { databaseId url createdAt body author { login } } }"""   # thread()'s fields
QUERY = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    """ + conversation.REVIEWS + """
    """ + conversation.COMMENTS + """
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { """ + THREAD + """ } } } } }"""
SAYS = ("APPROVED", "CHANGES_REQUESTED", "DISMISSED")   # the reviews that change what a reviewer asks
SOURCE = "teammates' comments"                         # the Errors panel's name for this feature's failures
FAILED = "Teammates' comments not read"
SAID_BY_THE_CHECK = {"auth", "rate", "down", "offline"}   # the check's own chip says these: no record here
TIMEOUT = 30                                           # s: the check ends with this read, it never waits long
AGAIN = 600                                            # s: a PR with something open is read again this often
SHAPE = 5                                              # what one() reads: 2 since it takes the comments on no line,
#                                                        3 since a reply of yours answers only the say it names,
#                                                        4 since a review's text says whether it approves,
#                                                        5 since it keeps when each teammate last approved


def path(state_dir):
    return os.path.join(state_dir, FOLDER, "read.json")


def read(state_dir):
    """{"<repo>#<number>": a PR of yours as last read}."""
    return files.read_tables(path(state_dir))


def yours(state_dir):
    """{repo name: its cards as the check read them ({"mine": [...], "error", "stale"})}."""
    return {name: cards for name, cards in (files.read_tables(os.path.join(state_dir, CARDS)).get("repos") or {})
            .items() if isinstance(cards, dict)}


def changes_requested(reviews, me):
    """The logins (not yours) whose last approval, change request or dismissal on the PR is a change request; a
    pr-review lock or the old guard's hold says nothing."""
    last = {}
    for review in reviews:
        login = authors.login_of(review)
        if review.get("state") in SAYS and not authors.same(login, me) \
                and not (reviewbody.is_lock(review) or reviewbody.is_guard_ask(review)):
            last[login] = review["state"]
    return sorted(login for login, state in last.items() if state == "CHANGES_REQUESTED")


def approvals(reviews, me):
    """{login: the time of their latest approval} of the PR's reviews: yours, a bot's and PR Watch's own left out. A
    teammate's approval after your reply counts as having read it (readback.py)."""
    last = {}
    for review in reviews:
        login, at = authors.login_of(review), str(review.get("submittedAt") or review.get("createdAt") or "")
        if review.get("state") == "APPROVED" and not authors.same(login, me) and not authors.bot(review) \
                and not reviewbody.is_own(review) and at > last.get(login, ""):
            last[login] = at
    return last


def thread(node, me):
    """One review thread as the card shows it, or None: empty, or opened by you."""
    comments = [authors.comment(one, me) for one in ((node.get("comments") or {}).get("nodes") or []) if one]
    if not comments or comments[0]["mine"]:
        return None
    return {"id": node.get("id"), "path": node.get("path"), "line": node.get("line") or node.get("originalLine"),
            "outdated": bool(node.get("isOutdated")), "url": comments[0]["url"], "by": comments[0]["by"],
            "answered": comments[-1]["mine"], "resolved": bool(node.get("isResolved")), "comments": comments}


def unresolved(thread):
    """True while GitHub has the thread open (not resolved)."""
    return not thread.get("resolved")


def label(thread):
    """A thread's short name, as your session and the card say it: "c" and the GitHub id of the comment that opened
    it (stable while the thread is open)."""
    return f"c{((thread.get('comments') or [{}])[0]).get('id')}"


def labels(record):
    """The labels of one PR's threads as read (its record), as the commands list them: "c14628, c15001 (resolved)";
    "" for none."""
    return ", ".join(label(thread) + ("" if unresolved(thread) else " (resolved)")
                     for thread in (record or {}).get("threads") or [])


def newest(thread):
    """The id of the thread's newest teammate's comment (not yours), 0 for none: a word holds while none is newer."""
    return max((int(one.get("id") or 0) for one in thread.get("comments") or [] if not one.get("mine")), default=0)


def named(record, name):
    """The thread of one PR's record (as read) that `name` names: its label, or "c" and the id of any of its comments
    (a reply told to your session); None for none."""
    wanted = str(name or "").strip().removeprefix("c")
    return next((thread for thread in (record or {}).get("threads") or []
                 if wanted and wanted in {str(one.get("id")) for one in thread.get("comments") or []}), None)


def place(thread):
    """Where a thread is: "src/db.py:42", or "the PR"; a comment on no line: "in the conversation", "in a review"."""
    return conversation.KINDS.get(thread.get("kind")) \
        or (thread.get("path") or "the PR") + (f":{thread['line']}" if thread.get("line") else "")


def where_is(thread):
    """Where a thread is, said after a name: "at src/db.py:42", "in the conversation"."""
    return conversation.KINDS.get(thread.get("kind")) or f"at {place(thread)}"


def resolvable(thread):
    """True while GitHub has the thread open and could resolve it with the PR's updated time unmoved: a review
    thread (a comment on no line is never resolved, and a reply to it moves that time)."""
    return unresolved(thread) and not thread.get("kind")


def keep(state_dir, key, thread):
    """One thread read again on its own (fresh.py) replaces the one of its id in the PR `key`'s record, under the
    file's lock."""
    where = path(state_dir)
    with files.locked(where):
        found = read(state_dir)
        record = found.get(key)
        if record:
            record["threads"] = [thread if one["id"] == thread["id"] else one for one in record.get("threads") or []]
            files.write_json(where, found)


def write(state_dir, found, read_now):
    """The read written whole, under the file's lock: a PR not read now keeps what the file has, so a thread keep()
    wrote during the check stays. A PR read now takes this read, older than such a thread at most by one read: the
    card may show Post until the next read, and a Post reads GitHub again first."""
    where = path(state_dir)
    with files.locked(where):
        last = read(state_dir)
        files.write_json(where, {key: record if key in read_now else last.get(key, record)
                                 for key, record in found.items()})


def thread_ids(found):
    """{"<repo>#<number>": {its thread ids}} of a read: what the marks and your session's words may keep."""
    return {key: {thread["id"] for thread in record.get("threads") or []} for key, record in found.items()}


def one(host, repo, pr, at):
    """A PR of yours read now: its record (module docstring). Raises what gh raised."""
    owner, name = repo["repo"].split("/", 1)
    threads, pull, after = [], None, None
    for _ in range(PAGES):
        found = host.github.gh(repo["host"], "api", "graphql", "-f", f"query={QUERY}", "-f", f"owner={owner}",
                               "-f", f"name={name}", "-F", f"number={pr['number']}",
                               *(["-f", f"after={after}"] if after else []), timeout=TIMEOUT)
        node = (((found or {}).get("data") or {}).get("repository") or {}).get("pullRequest") or {}
        pull = pull if pull is not None else node                # its reviews and conversation: the first page's
        page = node.get("reviewThreads") or {}
        threads += [shown for shown in (thread(one, repo["me"]) for one in page.get("nodes") or [] if one) if shown]
        info = page.get("pageInfo") or {}
        if not info.get("hasNextPage") or not info.get("endCursor"):
            break
        after = info["endCursor"]
    return {"updatedAt": pr.get("updatedAt"), "readAt": at, "shape": SHAPE,
            "threads": threads + conversation.threads(pull, repo["me"]),
            "changesRequested": changes_requested(conversation.nodes(pull, "reviews"), repo["me"]),
            "approvals": approvals(conversation.nodes(pull, "reviews"), repo["me"])}


def due(last, pr, at):
    """True when the PR is to be read: never read, its record of another shape or none (one read before v1.161.1
    lacks the comments on no line, and its updated time may never move again), its updated time moved (or the cards
    do not say it), or it has something open that its updated time would not show moving (a review thread not resolved:
    resolvable(), a change request) and was read AGAIN s ago or more."""
    if not last or last.get("shape") != SHAPE or not pr.get("updatedAt") \
            or last.get("updatedAt") != pr["updatedAt"]:
        return True
    if not (any(resolvable(thread) for thread in last.get("threads") or []) or last.get("changesRequested")):
        return False
    try:
        return (clock.parse_stamp(at) - clock.parse_stamp(last["readAt"])).total_seconds() >= AGAIN
    except (KeyError, TypeError, ValueError):
        return True


def refresh(host, config, state_dir, at, again=frozenset()):
    """The check's turn (the host's check point): your PRs that are due (due()) read again, and those of `again`
    ("<repo>#<number>": a post there may have landed, said.unsure(): the read settles it), the file written whole.
    Never raises."""
    try:
        before, cards, found, failures, read_now = read(state_dir), yours(state_dir), {}, [], set()
        for repo in config.get("repos") or []:
            shown = cards.get(repo["name"])
            if not shown or shown.get("error") or shown.get("stale"):   # not read well: as last read
                found.update({key: kept for key, kept in before.items() if key.rsplit("#", 1)[0] == repo["name"]})
                continue
            for pr in shown.get("mine") or []:
                key = f"{repo['name']}#{pr['number']}"
                if key not in again and not due(before.get(key), pr, at):
                    found[key] = before[key]
                    continue
                try:
                    found[key] = one(host, repo, pr, at)
                    read_now.add(key)
                except Exception as failure:              # kept as it was: its old time reads it again next check
                    failures.append((key, log.one_line(failure, 200)))
                    if key in before:
                        found[key] = before[key]
        if found or os.path.exists(path(state_dir)):
            write(state_dir, found, read_now)
        told = [f"{key}: {text}" for key, text in failures if github.failure_kind(text) not in SAID_BY_THE_CHECK]
        if told:
            host.report(SOURCE, "warning", f"{FAILED}: {'; '.join(told)}", fix_hint="My PRs keeps the comments it "
                        "read last; the next check reads them again.", state_dir=state_dir, recovers=True)
        elif not failures:
            host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: the page keeps the last file
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)

