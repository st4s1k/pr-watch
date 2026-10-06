#!/usr/bin/env python3
"""Tells which open PRs need a review pass, so a scheduled run only works when something changed.

Usage:
    watch-prs.py check [<repo> [<pr>]]        one line per PR that needs a pass, smallest first.
                                              With <repo> (short name or owner/repo): "PR 12 (40 lines): reason".
                                              With <pr> too: that PR's line alone, its PR the only one read
                                              (Review now: it answers at once).
                                              Without: every configured repo, lines prefixed with its name.
    watch-prs.py waiting                      the list a session reads: "PRs waiting for a review pass ...:" and
                                              then `check` over every repo; nothing when none waits. A repo that
                                              fails is left out. Outside automatic review's working hours the
                                              first line says the list is for reference only. session-start.sh
                                              prints it, and so does watch-events.sh when a session takes the watch.
    watch-prs.py mark <repo> <pr> <head>      record that a pass on <pr> at that head finished, and which of
                                              the reviewer's review threads are resolved at that moment.
                                              Give the head the pass read, not the current one: a push
                                              that landed mid-pass must still show up.
    watch-prs.py claim <repo> <pr> <head> <session>
                                              take the review pass of <pr> at <head> for <session> before the
                                              lock is posted. Exit 3 and the holder when another session holds a
                                              live claim on the same PR and head (claims expire after 2 h and are
                                              then taken over). One file per claim in <state_dir>/claims/.
    watch-prs.py release <repo> <pr> <session>
                                              drop the claims of <session> on <pr> at the end of the pass.
                                              Exit 3 and the holder when <session> does not hold it. For a
                                              background session (bin/background.py) it also says its pass is
                                              over, also when it held no claim: its window then stays open for
                                              questions until it closes. Then the safety net: the reviewer's own
                                              dismissed review locks still shown in full on <pr> (a pass whose
                                              own fold step was refused) are folded away, while gh posts as "me";
                                              a failure goes to the Errors panel and never stops the release.
    watch-prs.py start-pass <repo> <pr> <session> [--full]
                                              the start of a review pass in one call (each action of a pass is a
                                              model turn): exit 3, nothing posted, when the PR is not open, is your
                                              own, is Not reviewed (a rule), is claimed by another session, or has
                                              your live lock at its head; else it claims the head, posts the lock,
                                              writes the status file ("2 reading the ticket"; no ticket named: "3
                                              reading the code"), starts review-status.py on it, detached, and prints
                                              the lock id, the review level and verdicts, the status file, the
                                              settings a pass needs, the PR's head, base, ticket, reviews and threads;
                                              --full (Review now): a full review, at a head reviewed before too. The
                                              status file is <state_dir>/background/pr-watch-<repo>-<pr>/status;
                                              <status>.pass.json keeps the lock and the loop for end-pass.
    watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve|request|comment|none] [--note <file>]
                                             [--conflicts <file,file>]
                                              [--no-mark]
                                              the end of the pass in one call: the loop stopped, the finished status
                                              pushed (review-status.py --final), the lock dismissed ("Lock off: ...")
                                              and kept shown; approve: an empty approval at <head>, not when the head
                                              moved or the PR is not open;
                                              request: the findings stand, nothing more posted; comment: a COMMENT
                                              review ("Reviewed: 2 comments, nothing blocking from me", "... nothing
                                              outstanding, ready for approval": the mark says ready, the dashboard
                                              offers Approve); exit 4, nothing done, for a verdict the PR's settings
                                              forbid (approve or request on Comments only, approve with Approve by
                                              itself off); --note: the triage
                                              note posted last and your older ones deleted; then mark <head> (also
                                              when the pass found nothing new; --no-mark: an early stop only, exit 4
                                              with a verdict, a note or the status at step 6) and release. Each
                                              step is tried, the release always; exit 1 when one failed, 3 when
                                              another session holds the claim (then nothing is done). Each
                                              failed step is one record in the Errors panel with the PR's link (a
                                              push since or a PR merged is not one); a failed approval leaves the
                                              card under Ready for your approval; a lock left on an open PR is
                                              critical and is tried once more by a `check` of its repo 2 min
                                              later or more (<state_dir>/locks-left.json).
    watch-prs.py hide <repo> <pr> <review-id> fold one review away on GitHub (minimized as outdated, one click
                                              opens it): the finished lock, a duplicate pass's lock, a round's
                                              COMMENT review once its comments are gone. <review-id>: the REST id.
    watch-prs.py resolve <repo> <thread-id>   resolve one review thread (its GraphQL id, PRRT_...).
    watch-prs.py tidy <repo>                  on every open PR of <repo>: release a hold the old Stale-main guard
                                              left standing (never on top of your own change request), then fold
                                              away your released holds and review locks and the guard's plain
                                              comments. Nothing else, nothing while gh posts as someone else.
                                              The watcher does it once by itself after an update.
    watch-prs.py threads <repo> <pr>          the PR's review threads: per thread its id, open or "resolved by
                                              <login>", outdated, path:line and its first comment's id, then each
                                              comment ("<author>: <text>", cut to 200).
                                              hide, resolve and threads are the pr-review skill's GraphQL steps as
                                              one plain command each: a background session runs in don't-ask mode,
                                              and Claude Code refused the raw `gh api graphql` calls there.
    watch-prs.py heartbeat <session> [<pid>]  take or keep the watch: exit 0 when <session> owns it (heartbeat
                                              refreshed; "took the watch: <session>" when it did not own a live
                                              watch before, else "watch owner: <session>"),
                                              3 and "another session is watching (<owner>)" when
                                              another session sent a heartbeat in the last 3 min. <pid>: the
                                              loop that keeps the heartbeat (bin/watch-events.sh passes its
                                              own; default the caller). <state_dir>/watch-owner.json {session,
                                              pid, heartbeat}.
    watch-prs.py owner <session>              the same answer, but writes nothing: exit 0 when the watch is
                                              free or held by <session>, 3 and the owner otherwise.
    watch-prs.py self-start <repo> <pr> <session> [--text|--recheck]
                                              the start of a private review of your own PR (My PRs; nothing goes
                                              to GitHub): exit 3 when it is not open or not yours; else it prints
                                              the head, base and ticket, the earlier findings, a recheck's range
                                              and the findings file to write (bin/selfstart.py).
    watch-prs.py self-end <repo> <pr> <session> [--none]
                                              its end: the findings file read into the record the My PRs page
                                              shows (exit 1 and why, when it does not read: fix it and run it
                                              again); --none: an early stop, nothing recorded. Either way the
                                              session's pass is over, as with release.
    watch-prs.py conflict-start <repo> <pr> <session>
                                              the start of a conflict pass (bin/conflicts.py): per conflicting
                                              file, the PR's change, main's change since its base and the merge's
                                              conflict hunks, and the file to write; exit 3: no conflict now.
    watch-prs.py conflict-end <repo> <pr> <session> [--none]
                                              its end: the suggestions file posted as one PR comment (the earlier
                                              one deleted), or on your own PR kept for its My PRs card (nothing on
                                              GitHub); exit 1 and why when the file does not read; --none: nothing.
                                              Either way the session's pass is over, as with release.

A PR needs a pass when, compared with the last mark:
  - it is open, not a draft, not the reviewer's own ("me" in config.json), and has never been marked;
  - its head moved (a push);
  - someone other than the reviewer commented, replied or reviewed since the mark (an approval with no text is not
    news: bin/passmark.py);
  - someone other than the reviewer resolved one of the reviewer's review threads since the mark
    ("lena resolved your comment on src/app.py"): the author overrules that finding.
The default branch moving is not news: the repo's Stale main check makes the author update the branch, and that
push is the event.
Prints nothing when nothing changed. Closed and merged PRs are dropped from the state file.
With PR_WATCH_COUNT=1, `check <repo>` also prints "# open <n>": the open PRs that are not the
reviewer's own (the watcher reads it for its health file), then "# mine <pr> <head> <lines> <base> <branch>
same|fork <text>" for each of the reviewer's own open PRs (each reviewed in private, again after a push or an edit of
its title or description, hashed to <text>; Auto-rebase:
bin/rebase.py), "# other <pr> <head> <lines> <base> <author> draft|ready" for each open PR of someone else
(the conflict check: bin/conflicts.py), and "# listed <pr> ..." when the PR list came
back full (prwatch.PR_LIST_LIMIT: older open PRs may be missing from it); with PR_WATCH_GIVE_UP=1 (the watcher's check), then
"# unreachable <host> <error>" for a host a call could not reach (prwatch.OUT_OF_REACH).
State: <state_dir>/review/<name>.json: per PR the head and the time of the mark (an older one may hold "main", read
by nothing), "threads" {open: n, resolved: [ids]}, the reviewer's threads at it, and "silent" (bin/passmark.py).
PR_WATCH_NOW=<ISO stamp, or a file holding one> fixes the clock of claim, heartbeat and owner (the tests).
"""
import glob
import json
import os
import re
import subprocess
import sys
import time
from datetime import datetime, timedelta, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import background  # noqa: E402
import fullreview  # noqa: E402
from filelock import locked  # noqa: E402
import prwatch  # noqa: E402
import passmark  # noqa: E402
import rangediff  # noqa: E402
import rebase  # noqa: E402
import refs  # noqa: E402
import selfreview  # noqa: E402
import reviewsteps  # noqa: E402
import selfstart  # noqa: E402
import ticketkey  # noqa: E402


def load(path):
    try:
        with open(path) as state:
            return json.load(state)
    except (OSError, ValueError):
        return {}


def save(path, state):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path + ".tmp", "w") as out:
        json.dump(state, out, indent=1, sort_keys=True)
    os.replace(path + ".tmp", path)


def pr_reviews(repo, number):
    return prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []


THREADS = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { id isResolved resolvedBy { login } path comments(first: 1) { nodes { author { login } } } } } } } }"""


def my_threads(repo, number):
    """The review threads the reviewer started on a PR, page by page: [{"id", "path", "resolved", "by"}];
    "by" is who resolved it (None while open)."""
    owner, name = repo["repo"].split("/")
    found, after = [], None
    for _ in range(30):
        page = prwatch.gh(repo["host"], "api", "graphql", "-f", f"query={THREADS}", "-f", f"owner={owner}",
                          "-f", f"name={name}", "-F", f"number={number}",
                          *(["-f", f"after={after}"] if after else []))
        threads = page["data"]["repository"]["pullRequest"]["reviewThreads"]
        for thread in threads["nodes"]:
            first = (thread["comments"]["nodes"] or [{}])[0]
            if (first.get("author") or {}).get("login") == repo["me"]:
                by = (thread.get("resolvedBy") or {}).get("login") or "someone"   # "someone": a deleted account
                found.append({"id": thread["id"], "path": thread["path"], "resolved": thread["isResolved"],
                              "by": by if thread["isResolved"] else None})
        if not threads["pageInfo"]["hasNextPage"]:
            break
        after = threads["pageInfo"]["endCursor"]
    return found


def thread_marks(threads):
    """What a mark keeps of the reviewer's threads: how many are open, and which are resolved."""
    return {"open": sum(1 for thread in threads if not thread["resolved"]),
            "resolved": sorted(thread["id"] for thread in threads if thread["resolved"])}


def resolved_since(repo, number, seen, reviews, baselines):
    """The reviewer's threads that someone else resolved since the mark. GitHub does not say when a thread
    was resolved, so this compares with the resolved threads the mark saved. It asks GitHub only where that
    can matter: the reviewer had open threads at the mark, or wrote a review after it (a new thread). A mark
    from before marks kept threads gets the threads of now as its baseline (in `baselines`, saved by
    check_with_count), and nothing is reported for it. When the thread query fails (GraphQL has its own rate
    limit), this PR's threads wait for the next check and the saved ones stay; the rest still reports."""
    written = [r for r in reviews if r["user"]["login"] == repo["me"]   # a hold or a lock starts no thread
               and not prwatch.is_guard_ask(r) and not prwatch.is_lock(r)]
    known = seen.get("threads")
    if known is None and not written:
        baselines[str(number)] = (seen["at"], thread_marks([]))
        return []
    wrote_since = any((r.get("submitted_at") or "") > seen["at"] for r in written)
    if known is not None and not known["open"] and not wrote_since:
        return []
    try:
        threads = my_threads(repo, number)
    except Exception as failure:
        threads_not_read(repo, number, failure)
        return []
    if known is None:
        baselines[str(number)] = (seen["at"], thread_marks(threads))
        return []
    return [thread for thread in threads if thread["resolved"] and thread["by"] != repo["me"]
            and thread["id"] not in known["resolved"]]


def threads_not_read(repo, number, failure):
    """On stderr and in errors.log: the threads of one PR could not be read (GraphQL has its own rate limit)."""
    print(f"{repo['name']} PR {number}: review threads not read: {prwatch.one_line(failure)}", file=sys.stderr)
    prwatch.report("watcher", "warning", f"{repo['name']} PR {number}: review threads not read: {failure}",
                   fix_hint="Nothing to do: they are read again at the next check.", link=prwatch.pr_url(repo, number),
                   repo=repo["name"])


def resolved_reason(threads):
    """"lena resolved your comment on src/app.py", or "lena, mia resolved 3 of your comments"."""
    who = ", ".join(sorted({thread["by"] for thread in threads}))
    if len(threads) == 1:
        return f"{who} resolved your comment on {threads[0]['path']}"
    return f"{who} resolved {len(threads)} of your comments"


def still_open(repo, number):
    """False only when gh says the PR is closed or merged; a read that fails keeps it."""
    try:
        return (prwatch.gh(repo["host"], "pr", "view", number, "-R", repo["repo"], "--json", "state") or {}).get(
            "state", "OPEN") == "OPEN"
    except Exception:
        return True


def check(config, repo):
    """Lines for one repo, smallest PR first."""
    return check_with_count(config, repo)[0]


def check_with_count(config, repo, only=None):
    """(lines for one repo, smallest PR first; open PRs not by the reviewer; the reviewer's own; the PRs listed when
    the list came back full, else None). only: that PR's line alone, and only its reviews and threads read."""
    path = prwatch.review_state_file(config, repo)
    state = load(path)
    fields = "number,author,headRefOid,title,body,additions,deletions,isDraft,baseRefName,headRefName,isCrossRepository"
    full = False
    if only is not None:                              # read on its own: also a PR past the list's first page
        pr = prwatch.gh(repo["host"], "pr", "view", str(only), "-R", repo["repo"], "--json", fields + ",state")
        prs = [pr] if pr and pr.get("state") == "OPEN" else []
    else:
        prs, full = prwatch.open_prs(repo["host"], repo["repo"], fields, repo["name"])
        open_numbers = {str(pr["number"]) for pr in prs}
        closed = None                                 # a full list may leave out open PRs: ask about each one
        if full:
            closed = {number for number in state if number not in open_numbers and not still_open(repo, number)}
        with locked(path):                            # drop closed PRs; write only if something changed
            fresh = load(path)
            gone = [number for number in fresh if number not in open_numbers and (closed is None or number in closed)]
            for number in gone:
                del fresh[number]
            if gone:
                save(path, fresh)
    baselines, noted = {}, {}                         # threads (resolved_since), silent reviews (passmark)

    def reason_of(pr, seen):
        number = str(pr["number"])
        if seen is None:
            return f"new PR by {pr['author']['login']}: {pr['title']}"
        if pr["headRefOid"] != seen["head"]:
            return f"pushed {seen['head'][:7]} -> {pr['headRefOid'][:7]}"
        reviews = pr_reviews(repo, number)
        who = passmark.others_since(repo, number, seen, reviews, noted)
        resolved = [] if who else resolved_since(repo, number, seen, reviews, baselines)
        if who:
            return f"new replies or reviews from {', '.join(who)}"
        if resolved:
            return resolved_reason(resolved)
        return None                                   # main moving on is not news: Stale main asks the author

    found = {}
    for pr in prs:
        if pr["author"]["login"] == repo["me"] or pr["isDraft"]:
            continue
        if prwatch.pr_settings(config, repo, pr["author"]["login"])["review_level"] == "none":
            continue                                  # Not reviewed (a rule): no event, no pass, no notification
        reason = reason_of(pr, state.get(str(pr["number"])))
        if reason:
            found[str(pr["number"])] = (pr, reason)
    if found:                                         # a pass that ended while this check ran marked its PR: the
        with locked(path):                            # marks read at the start are old for it (a second pass on
            marks = load(path)                        # a head already reviewed)
        for number, (pr, reason) in list(found.items()):
            if marks.get(number) != state.get(number):
                reason = reason_of(pr, marks.get(number))
                if reason:
                    found[number] = (pr, reason)
                else:
                    del found[number]
    lines = []
    for number, (pr, reason) in found.items():
        size = pr["additions"] + pr["deletions"]
        lines.append((size, f"PR {number} ({size} lines): {reason}"))
    if baselines or noted:
        with locked(path):
            fresh = load(path)
            for number, (at, threads) in baselines.items():
                if (fresh.get(number) or {}).get("at") == at:   # not marked again meanwhile
                    fresh[number].setdefault("threads", threads)
            passmark.keep_silent(fresh, noted)
            save(path, fresh)
    others = sum(1 for pr in prs if pr["author"]["login"] != repo["me"])
    mine = [(pr["number"], pr["headRefOid"], pr["additions"] + pr["deletions"], pr.get("baseRefName") or "-",
             pr.get("headRefName") or "-", "fork" if pr.get("isCrossRepository") else "same", selfreview.text_hash(pr))
            for pr in prs
            if pr["author"]["login"] == repo["me"]]
    theirs = [(pr["number"], pr["headRefOid"], pr["additions"] + pr["deletions"], pr.get("baseRefName") or "-",
               pr["author"]["login"], "draft" if pr["isDraft"] else "ready") for pr in prs
              if pr["author"]["login"] != repo["me"]]
    return [line for _, line in sorted(lines)], others, mine, {pr["number"] for pr in prs} if full else None, theirs


WAITING = "PRs waiting for a review pass (one at a time, smallest first, in that repo's folder):"
PAUSED = ("PRs waiting for a review pass, for reference only: automatic review {text} (outside {window}), so "
          "review one only when the person asks:")


def waiting(config):
    """`check` over every repo, each line prefixed with the repo's name; a repo that fails is left out."""
    lines = []
    for repo in config["repos"]:
        try:
            lines += [f"{repo['name']} {line}" for line in check(config, repo)]
        except Exception as failure:                      # gh down for one repo must not hide the others
            print(f"{repo['name']}: {failure}", file=sys.stderr)
    return lines


def mark(config, repo, number, head, ready=False, held=None, clean=False, verdict=None):
    """ready: the pass found nothing outstanding and left the approval to the person (Approve by itself off): the
    dashboard offers Approve while the PR's head is still this one. held: nothing outstanding, but the approval
    waits for the branch's update (why): the next pass compares the PR's own patches (start-pass). clean: nothing
    outstanding: after a rebase by the author the next pass compares them too. verdict: end-pass's; "none" at the
    earlier mark's head keeps what that pass found (passmark.carried)."""
    path = prwatch.review_state_file(config, repo)
    try:                                              # read before the time is taken: a thread resolved in
        threads = thread_marks(my_threads(repo, number))   # between is reported, never lost
    except Exception as failure:                      # the pass still counts; the next check takes the
        threads = None                                # threads as they are then for its baseline
        threads_not_read(repo, number, failure)
    with locked(path):
        state = load(path)
        state[str(number)] = dict(passmark.carried(state.get(str(number)), head, verdict), head=head,
                                  at=datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"))
        if threads is not None:
            state[str(number)]["threads"] = threads
        if ready:
            state[str(number)]["ready"] = True
        if held:
            state[str(number)]["held"] = held
        if clean or ready or held:
            state[str(number)]["clean"] = True
        save(path, state)
    print(f"marked {repo['name']} PR {number} at {head[:7]}")


THREAD_LIST = """query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) { pullRequest(number: $number) {
    reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor }
      nodes { id isResolved isOutdated resolvedBy { login } path line
        comments(first: 50) { nodes { databaseId author { login } body } } } } } } }"""


def thread_lines(repo, number):
    """`threads`: every review thread of a PR, page by page, as lines a session reads."""
    owner, name = repo["repo"].split("/")
    lines, after = [], None
    for _ in range(30):
        page = prwatch.gh(repo["host"], "api", "graphql", "-f", f"query={THREAD_LIST}", "-f", f"owner={owner}",
                          "-f", f"name={name}", "-F", f"number={number}", *(["-f", f"after={after}"] if after else []))
        threads = page["data"]["repository"]["pullRequest"]["reviewThreads"]
        for thread in threads["nodes"]:
            comments = thread["comments"]["nodes"] or [{}]
            state = (f"resolved by {(thread.get('resolvedBy') or {}).get('login') or 'someone'}"
                     if thread["isResolved"] else "open")
            lines.append(f"{thread['id']} {state}{' outdated' if thread.get('isOutdated') else ''} "
                         f"{thread.get('path')}:{thread.get('line')} comment {comments[0].get('databaseId')}")
            lines += [f"  {(comment.get('author') or {}).get('login') or 'someone'}: "
                      f"{prwatch.one_line(comment.get('body') or '', 200)}" for comment in comments]
        if not threads["pageInfo"]["hasNextPage"]:
            break
        after = threads["pageInfo"]["endCursor"]
    return lines


def steps_main(config, action, args):
    """hide, resolve and threads."""
    usage = {"hide": "hide <repo> <pr> <review-id>", "resolve": "resolve <repo> <thread-id>",
             "threads": "threads <repo> <pr>"}[action]
    if len(args) != len(usage.split()) - 1 or (action != "resolve" and not args[1].isdigit()) \
            or (action == "hide" and not args[2].isdigit()):
        sys.exit(f"usage: watch-prs.py {usage}")
    repo = prwatch.find_repo(config, args[0])
    try:
        if action == "threads":
            print("\n".join(thread_lines(repo, int(args[1]))) or f"no review threads on {repo['name']} PR {args[1]}")
        elif action == "resolve":
            prwatch.resolve_thread(repo, args[1])
            print(f"resolved thread {args[1]} on {repo['name']}")
        else:
            node = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{args[1]}/reviews/{args[2]}",
                              "--jq", "{node: .node_id}", timeout=60)["node"]
            prwatch.minimize(repo, node)
            print(f"folded away review {args[2]} on {repo['name']} PR {args[1]}")
    except RuntimeError as failure:
        sys.exit(f"{action} failed: {prwatch.one_line(failure)}")


REFUSED = 3                                           # exit code: another session holds it
VERDICT_REFUSED = 4                                   # exit code: end-pass's verdict is not allowed on this PR
SESSION_ID = re.compile(r"[A-Za-z0-9._-]{1,128}")


def claim(config, repo, number, head, session, now=None):
    """(True, the new claim, the expired claim it took over or None) or (False, the holder's claim, None).
    O_EXCL makes the file the claim; the folder lock makes taking over an expired one safe."""
    now = now or prwatch.clock()
    folder = prwatch.claims_dir(config)
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, prwatch.claim_file(repo["name"], number, head))
    mine = {"session": session, "repo": repo["name"], "pr": int(number), "head": head,
            "at": now.strftime(prwatch.STAMP), "pid": os.getppid()}
    taken = None
    with locked(folder):
        for name in os.listdir(folder):                   # drop expired claims of other PRs as we pass
            other = os.path.join(folder, name)
            if other != path and not prwatch.fresh(load(other), "at", prwatch.CLAIM_TTL, now):
                os.remove(other)
        # written whole first, beside the folder: a reader never sees an empty claim, nor this copy
        whole = os.path.join(os.path.dirname(folder), f".claim-{os.getpid()}.new")
        with open(whole, "w") as out:
            json.dump(mine, out)
        try:
            for _ in range(3):
                try:
                    os.link(whole, path)                  # fails when the file is there, as O_EXCL does
                except FileExistsError:
                    held = load(path)
                    if held.get("session") != session and prwatch.fresh(held, "at", prwatch.CLAIM_TTL, now):
                        return False, held, None
                    taken = held if held.get("session") != session else None
                    os.remove(path)                       # expired (or ours again): take it over
                    continue
                return True, mine, taken
        finally:
            os.remove(whole)
    raise SystemExit(f"could not write {path}")


def release(config, repo, number, session):
    """(True, number of claims dropped) or (False, the claim another session holds)."""
    folder = prwatch.claims_dir(config)
    prefix = f"{repo['name']}.{int(number)}."
    with locked(folder):
        try:
            names = [name for name in os.listdir(folder) if name.startswith(prefix)]
        except OSError:
            names = []
        held = [(os.path.join(folder, name), load(os.path.join(folder, name))) for name in names]
        mine = [path for path, found in held if found.get("session") == session]
        if not mine and held:
            return False, held[0][1]
        for path in mine:
            os.remove(path)
        return True, len(mine)


def heartbeat(config, session, pid=None, now=None):
    """(True, the owner file, took) when <session> owns the watch now, or (False, the live owner's file, False).
    took: <session> did not own a live watch before (first arm, a takeover, or its own heartbeat went silent)."""
    now = now or prwatch.clock()
    path = prwatch.owner_path(config)
    with locked(path):
        owner = load(path)
        live = prwatch.fresh(owner, "heartbeat", prwatch.OWNER_SILENCE, now)
        if owner.get("session") not in (None, session) and live:
            return False, owner, False
        mine = {"session": session, "pid": pid or os.getppid(), "heartbeat": now.strftime(prwatch.STAMP)}
        save(path, mine)
        return True, mine, not (owner.get("session") == session and live)


def session_arg(text):
    if not SESSION_ID.fullmatch(text):
        sys.exit(f"not a session id: {text!r}")
    return text


def pr_args(config, args):
    repo = prwatch.find_repo(config, args[0])
    if not args[1].isdigit():
        sys.exit(f"not a PR number: {args[1]!r}")
    return repo, int(args[1])


def claims_main(config, action, args):
    if action == "claim":
        if len(args) != 4:
            sys.exit("usage: watch-prs.py claim <repo> <pr> <head> <session>")
        repo, number = pr_args(config, args)
        if not re.fullmatch(r"[0-9a-fA-F]{7,40}", args[2]):
            sys.exit(f"not a commit: {args[2]!r}")
        done, found, taken = claim(config, repo, number, args[2], session_arg(args[3]))
        what = f"{repo['name']} PR {number} at {args[2][:7]}"
        if not done:
            print(f"refused: {what} is claimed by {found.get('session')} since {found.get('at')}")
            sys.exit(REFUSED)
        print(f"claimed {what} for {found['session']}"
              + (f" (took over the expired claim of {taken.get('session')})" if taken else ""))
    elif action == "release":
        if len(args) != 3:
            sys.exit("usage: watch-prs.py release <repo> <pr> <session>")
        repo, number = pr_args(config, args)
        if not release_pass(config, repo, number, session_arg(args[2])):
            sys.exit(REFUSED)
    else:                                                 # heartbeat takes the watch, owner only asks
        if not (len(args) == 1 or (action == "heartbeat" and len(args) == 2 and args[1].isdigit())):
            sys.exit("usage: watch-prs.py heartbeat <session> [<pid>] | owner <session>")
        session = session_arg(args[0])
        took = False
        if action == "heartbeat":
            done, owner, took = heartbeat(config, session, int(args[1]) if len(args) == 2 else None)
        else:
            owner = prwatch.watch_owner(config) or {}
            done = not owner.get("live") or owner.get("session") == session
        if not done:
            print(f"another session is watching ({owner['session']}) - do not arm")
            sys.exit(REFUSED)
        if took:
            print(f"took the watch: {session}")
        else:
            print(f"watch owner: {owner['session']}" if owner.get("session") == session else "the watch is free")


def release_pass(config, repo, number, session):
    """`release`, also as end-pass's last step: prints what it did; False when another session holds the claim."""
    held = [background.load(path, {}).get("head") for path in background.claims_of(config, session)]
    done, found = release(config, repo, number, session)
    background.ended(config, session, head=next((head for head in held if head), None))   # what it reviewed
    if not done:
        print(f"refused: {repo['name']} PR {number} is claimed by {found.get('session')}, not {session}")
        return False
    print(f"released {repo['name']} PR {number}" if found else f"nothing to release on {repo['name']} PR {number}")
    if found:                                             # a pass ended: the watcher checks at once, not an interval later
        prwatch.ask_check(config)
    folded, problem = prwatch.fold_finished(repo, number, "review passes")
    if folded or problem:
        locks = f"{folded} released lock{'s' if folded > 1 else ''} or hold{'s' if folded > 1 else ''}"
        print(problem or f"folded away {locks} on {repo['name']} PR {number}")
    return True


# ---------- a review pass's bookkeeping, one call at each end: start-pass and end-pass ----------
# Each action of a pass is a model turn (tokens and time); about 20 of one pass's were pr-watch's own steps.
STATUS_SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "review-status.py")
LOCK_OFF = "Lock off: this review no longer holds the merge."
SIDECARS = (".pass.json", ".steps.json", reviewsteps.SKIPPED, ".workflows", ".agents.json", ".interval", ".log")
TRIAGE = re.compile(r"\s*\*\*Triage\b")
PR_FIELDS = "number,title,body,state,isDraft,author,headRefOid,headRefName,baseRefName,additions,deletions,changedFiles,url"


def pass_status(config, repo, number):
    """A pass's status file: the one a background session's prompt names, also for a pass a person runs."""
    return background.home(config, background.session_name(repo["name"], number), "status")


def session_folder(session):
    """~/.claude/projects/<project>/<session>: its .jsonl log gives the lock its action counts. None when not found."""
    found = sorted(glob.glob(os.path.join(os.path.expanduser("~"), ".claude", "projects", "*", f"{session}.jsonl")))
    return found[-1][:-len(".jsonl")] if found else None


def status_args(repo, number, marker, status, folder):
    return [f"{repo['host']}/{repo['repo']}", str(number), str(marker), status] + ([folder] if folder else [])


def remove(*paths):
    for path in paths:
        try:
            os.remove(path)
        except OSError:
            pass


def after_update(repo, pr, mark, where=None):
    """start-pass's line for the pass after one that found nothing outstanding, on a branch updated since: git
    range-diff (in the pass's folder, the PR's heads fetched when missing, as refs.py fetches: no prompt, no ref and
    no FETCH_HEAD written) says whether the PR's own patches are unchanged; then only the rebase (and a conflict's
    resolution) need checking. mark["held"]: that pass held the approval for the update ("after the update");
    mark["clean"] only: the author rebased it ("after the rebase"), and a push that did not move its base (new
    commits) gets no line (None): a full review as always. A merge commit on the branch (GitHub's Update branch or its
    conflict editor) can hold any edit and range-diff skips it: a full review."""
    where = where or os.getcwd()
    old, head, main = mark["head"], pr["headRefOid"], f"origin/{pr.get('baseRefName') or 'main'}"
    held = mark.get("held")
    label = "after the update" if held else "after the rebase"
    since = f"since {old[:7]}, where the last pass found nothing outstanding" + \
        (f" and held the approval ({held})" if held else "")
    try:
        if not (refs.has(where, old) and refs.has(where, head)):
            refs.ask_origin(where, refs.fetchable(where), *refs.FETCH, old, head)
        bases = [rebase.git(where, "merge-base", main, sha, timeout=30) for sha in (old, head)]
        if not held and (any(code for code, _, _ in bases) or bases[0][1].strip() == bases[1][1].strip()):
            return None                               # not a rebase (or not told): a full review, no line
        same = rangediff.compare(rebase.git, where, bases[0][1].strip(), old, bases[1][1].strip(), head)[0] \
            if not any(code for code, _, _ in bases) else None
        merges = rebase.git(where, "rev-list", "--merges", f"{main}..{head}", timeout=30)
        if same and (merges[0] or merges[1]):
            return f"after the update: the branch was updated with a merge commit {since}: a full review"
    except Exception:
        if not held:
            return None
        same = None
    if same:
        return (f"{label}: git range-diff finds the PR's own patches unchanged {since}. Check only the "
                f"rebase onto {main}" + (" and how the conflict was resolved" if held else "")
                + ", not the whole PR again; then end as usual")
    if same is False:
        return f"{label}: the PR's own patches changed {since} (git range-diff): a full review"
    return f"{label}: git range-diff could not compare {old[:7]} with {head[:7]} in {where} {since}: a full review"


def start_pass(config, repo, number, session, whole=False):
    """Gates, claim, second guard, lock, status file and its loop, in one call (whole: Review now's). Returns the exit
    code; prints what the pass needs. A refusal (exit 3) or a failure (exit 1) posts nothing, its claim released."""
    host, full, what = repo["host"], repo["repo"], f"{repo['name']} PR {number}"
    try:
        pr = prwatch.gh(host, "pr", "view", str(number), "-R", full, "--json", PR_FIELDS, timeout=60)
    except RuntimeError as failure:
        print(f"not started: {what} not read: {prwatch.one_line(failure)}")
        return 1
    if pr["state"] != "OPEN":
        print(f"refused: {what} is {pr['state']}: no pass on it")
        return REFUSED
    if (pr.get("author") or {}).get("login") == repo["me"]:
        print(f"refused: {what} is your own ({repo['me']}): no pass on it")
        return REFUSED
    author = (pr.get("author") or {}).get("login")
    settings = prwatch.pr_settings(config, repo, author)
    level = settings["review_level"]
    if level == "none":
        print(f"refused: {what} is by {author}, whose PRs are not reviewed here "
              f"({settings['why']['review_level']}: Not reviewed): no pass on it")
        return REFUSED
    problem = prwatch.login_problem(host, repo["me"])
    if problem:
        print(f"not started: {problem}")
        return 1
    head = pr["headRefOid"]
    done, found, taken = claim(config, repo, number, head, session)
    if not done:
        print(f"refused: {what} at {head[:7]} is claimed by {found.get('session')} since {found.get('at')}")
        return REFUSED
    print(f"claimed {what} at {head[:7]} for {session}"
          + (f" (took over the expired claim of {taken.get('session')})" if taken else ""))
    try:
        reviews = pr_reviews(repo, number)
        live = [review for review in reviews if review["user"]["login"] == repo["me"]
                and review["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(review)
                and review.get("commit_id") in (None, head)]
        if live:
            release(config, repo, number, session)
            print(f"refused: your reviewing lock {live[-1]['id']} is on {what} at {head[:7]}: another pass holds it; "
                  "claim released, nothing posted")
            return REFUSED
        posting = True                                    # Comments only too: the pass holds the merge while it runs
        marker = prwatch.gh(host, "api", f"repos/{full}/pulls/{number}/reviews", "-f", "event=REQUEST_CHANGES",
                            "-f", f"commit_id={head}", "-f", "body=reviewing: starting.", "--jq", "{id: .id}",
                            timeout=60)["id"]
    except Exception as failure:                          # nothing may leave the claim behind
        left = withdraw_lock(repo, number, head) if "posting" in locals() else ""
        release(config, repo, number, session)
        print(f"not started: {prwatch.one_line(failure)}; claim released{left}")
        return 1
    status, ticket = pass_status(config, repo, number), ticketkey.in_pr(config, pr)
    prwatch.stop_status_loops(status)                    # an older pass's loop on this file, if one was left
    remove(status, *(status + suffix for suffix in SIDECARS))
    reviewsteps.begin(status, ticketkey.skips(ticket))   # "2 reading the ticket"; no ticket named: Ticket skipped
    folder = session_folder(session)
    try:
        with open(status + ".log", "a") as log:
            loop = subprocess.Popen([sys.executable, STATUS_SCRIPT] + status_args(repo, number, marker, status, folder),
                                    stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                    start_new_session=True)
        running, pid = f"running (pid {loop.pid})" + ("" if folder else ", without action counts: no log of this "
                                                                       "session in ~/.claude/projects"), loop.pid
    except OSError as failure:
        running, pid = f"not started: {prwatch.one_line(failure)}", None
    prwatch.write_json(status + ".pass.json", {"session": session, "repo": repo["name"], "pr": number, "head": head,
                                               "marker": marker, "pid": pid, "sessionDir": folder})
    print(f"lock: {marker}")
    print(f"review level: {prwatch.LEVEL_NAMES[level]} (set by {settings['why']['review_level']})")
    print("verdict: " + verdict_line(settings))
    print(f"status file: {status} (line 1 \"<step> <what is happening>\", rewritten at every change)")
    print(f"status loop: {running}")
    print(f"PR {number}: {pr.get('title')} by {(pr.get('author') or {}).get('login')} · {pr.get('url')}")
    print(f"head: {head} ({pr.get('headRefName')}) into {pr.get('baseRefName')} · +{pr.get('additions')} "
          f"-{pr.get('deletions')} in {pr.get('changedFiles')} files · draft: {'yes' if pr.get('isDraft') else 'no'}")
    print(f"repo: {full} ({repo['name']}) on {host} · me: {repo['me']}")
    print(ticketkey.ticket_line(ticket, steps=True))
    held = load(prwatch.review_state_file(config, repo)).get(str(number)) or {}
    line = fullreview.LINE if whole else passmark.since_line(held, head)   # else the head reviewed: what came since
    if not line and (held.get("held") or held.get("clean")) and held.get("head") and held["head"] != head:
        line = after_update(repo, pr, held)
    if line:
        print(line)
    for key in ("tickets_dir", "jira_site", "jira_team"):
        if config.get(key):
            print(f"{key}: {config[key]}")
    print(f"repo_dir: {prwatch.REPO_DIR}")
    print("reference_repos: " + (", ".join(config.get("reference_repos") or []) or "none"))
    print(f"reviews: {len(reviews)}" + (" (id, by, state, commit, body)" if reviews else ""))
    for review in reviews[-20:]:
        print(f"  {review['id']} {review['user']['login']} {review['state']} {(review.get('commit_id') or '')[:7]} "
              f"{prwatch.one_line(review.get('body') or '', 40)}")
    try:
        heads = [line for line in thread_lines(repo, number) if not line.startswith(" ")]
        opened = sum(1 for line in heads if line.split(" ")[1] == "open")
        print(f"threads: {opened} open, {len(heads) - opened} resolved"
              + (f" (watch-prs.py threads {repo['name']} {number} lists them)" if heads else ""))
    except Exception as failure:
        print(f"threads: not read ({prwatch.one_line(failure, 160)})")
    return 0


NO_LOCK = "-"                                         # no lock: a Comments-only pass an older version started


def verdict_line(settings):
    """What a pass of this level may end with, for start-pass's output (the skill follows it)."""
    if settings["review_level"] == "comments":
        return ("Comments only: post findings in COMMENT reviews, never a REQUEST_CHANGES of your own (the lock is "
                "pr-watch's) or APPROVE; end with end-pass --verdict comment")
    if settings["auto_approve"]:
        return "nothing outstanding: end-pass --verdict approve; findings stand: --verdict request"
    return (f"Approve by itself is off (set by {settings['why']['auto_approve']}): the approval is the person's. "
            "Nothing outstanding: end-pass --verdict comment (\"ready for approval\"); findings stand: --verdict request")


def verdict_refused(config, repo, number, verdict):
    """Why this PR's settings forbid the verdict, or None: a Comments-only (or Not reviewed) PR gets no approval and
    no change request; with Approve by itself off, no pass approves. Read before end-pass does anything, so a slip
    of the model posts nothing."""
    if verdict not in ("approve", "request"):
        return None
    try:
        pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "author", timeout=60)
    except Exception as failure:
        return f"its author was not read ({prwatch.one_line(failure, 160)}), so its settings are not known" \
            if verdict == "approve" else None
    settings = prwatch.pr_settings(config, repo, (pr.get("author") or {}).get("login"))
    level, why = settings["review_level"], settings["why"]
    if level != "full":
        return (f"it is {prwatch.LEVEL_NAMES[level]} (set by {why['review_level']}): no approval, no change request; "
                "end with --verdict comment")
    if verdict == "approve" and not settings["auto_approve"]:
        return (f"Approve by itself is off (set by {why['auto_approve']}): the approval is the person's; end with "
                "--verdict comment")
    return None


def comment_verdict(repo, number, head, level):
    """The COMMENT review a pass ends with when it may not approve: (body, ready). ready: nothing outstanding at a
    Full review, the approval left to the person."""
    opened = thread_marks(my_threads(repo, number))["open"]
    if opened:
        return f"Reviewed: {opened} comment{'s' if opened > 1 else ''}, nothing blocking from me.", False
    if level != "full":                               # Comments only (or a rule changed during the pass)
        return "Reviewed: nothing to add.", False
    return "Reviewed: nothing outstanding, ready for approval.", True


def withdraw_lock(repo, number, head):
    """After a lock POST whose answer was lost: a lock of ours that landed anyway comes off (it would hold the merge
    with no pass behind it). Returns a note for the output."""
    try:
        landed = [review for review in pr_reviews(repo, number) if review["user"]["login"] == repo["me"]
                  and review["state"] == "CHANGES_REQUESTED" and (review.get("body") or "") == "reviewing: starting."
                  and review.get("commit_id") in (None, head)]
        failures = prwatch.dismiss_reviews(repo, number, landed, "Lock off: the pass could not start; it no longer "
                                           "holds the merge.", "review passes")
    except Exception as failure:
        return f"; a lock may have landed on the PR: {prwatch.one_line(failure, 160)}"
    if failures:
        return f"; a lock that landed is still on the PR: {prwatch.one_line(failures[0], 160)}"
    return "; the lock that landed was taken off" if landed else ""


def full_head(saved, given, current):
    """The 40-character head a short one stands for: the head start-pass claimed, or the PR's now. `check` compares
    heads whole, so a short one marked would read as a push and start another pass on the same commit."""
    for head in (saved, current):
        if head and head.lower().startswith(given.lower()):
            return head
    return given


ALREADY = "already approved at this head"
STATUS_HINT = "Nothing blocks: only the lock's last status (what the review did) is not shown on the PR."
VERDICT_HINT = ("The review's comments are on the PR; only its verdict is missing. Read them on the PR (the link) "
                "and approve or answer there.")
APPROVE_HINT = "Nothing outstanding: approve it on its card, under Ready for your approval."
NOTE_HINT = ("The review's comments are on the PR; only its triage note is missing. The next pass on it (after a "
             "push or a reply) posts a new one.")
MARK_HINT = "Nothing to do: the next check may start another pass on this head by itself."


def approval_problem(repo, number, pr, head):
    """Why no approval may go up now, or None: its head moved since the pass read it, or ours is already there
    (end-pass run again)."""
    if pr["headRefOid"] != head:
        return f"its head moved to {pr['headRefOid'][:7]} since the pass read {head[:7]}: review the push first"
    mine = [review for review in pr_reviews(repo, number) if review["user"]["login"] == repo["me"]
            and review["state"] != "DISMISSED"]
    if mine and mine[-1]["state"] == "APPROVED" and mine[-1].get("commit_id") == head:
        return ALREADY
    return None


def post_note(repo, number, text, path):
    """Posts the triage note `text` (from `path`) last, then deletes our older triage notes: one note per PR, the
    latest."""
    text = text.strip()
    if not text:
        raise RuntimeError(f"{path} is empty")
    new = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{number}/comments", "--input", "-",
                     "--jq", "{id: .id}", payload=json.dumps({"body": text}), timeout=60)["id"]
    comments = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{number}/comments?per_page=100",
                          timeout=60) or []
    old = [comment for comment in comments if (comment.get("user") or {}).get("login") == repo["me"]
           and comment.get("id") not in (None, new) and TRIAGE.match(comment.get("body") or "")]
    for comment in old:
        prwatch.gh(repo["host"], "api", "-X", "DELETE", f"repos/{repo['repo']}/issues/comments/{comment['id']}",
                   timeout=60)
    return f"triage note posted ({new})" + (f"; {len(old)} older note{'s' if len(old) > 1 else ''} deleted"
                                           if old else "")


HELD = "Approval after the branch is updated"


def update_first(pr, conflicts=None):
    """Why the branch must be updated before an approval, or None: it conflicts with its base (GitHub's mergeable,
    or the files the pass's own trial merge named) or the repo's Stale main check is red. The push that updates it
    dismisses an approval, so none goes up before it; the review itself is posted (it never waits for CI). The
    pass's files count only where GitHub has not said MERGEABLE (UNKNOWN still, or not read)."""
    base, why, mergeable = pr.get("baseRefName") or "main", [], pr.get("mergeable")
    if conflicts and mergeable != "MERGEABLE":            # GitHub's own answer wins: a trial merge on an old main
        why.append(f"conflicts with {base} in {', '.join(conflicts)}")   # would hold it with nothing to push
    elif mergeable == "CONFLICTING":
        why.append(f"conflicts with {base}")
    if (prwatch.stale_main_of(pr.get("statusCheckRollup")) or {}).get("state") == "red":
        why.append("Stale main red")
    return "; ".join(why) or None


def held_note(text, head, why):
    """The triage note of a pass whose approval waits for the branch's update: its "Nothing outstanding." says so,
    or the line is added; no note of the pass's own: the line is the note."""
    line = f"Nothing outstanding in the code. {HELD} ({why})."
    if not text.strip():
        return f"**Triage — head `{head[:7]}`.** {line}"
    if "Nothing outstanding." in text:
        return text.replace("Nothing outstanding.", line, 1)
    return text.rstrip() + "\n\n" + line + "\n"


def read_mergeable(repo, number, pr):
    """GitHub works out mergeable after it is asked: UNKNOWN is read once more, a few seconds later."""
    if pr.get("mergeable") != "UNKNOWN":
        return pr
    time.sleep(3)
    try:
        again = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "mergeable",
                           timeout=60)
    except Exception:
        return pr
    return dict(pr, mergeable=again.get("mergeable"))


PASSES = "review passes"                              # in the Errors panel
RETRY_AFTER = timedelta(minutes=2)                     # a lock left on: its one more try, once a blip is likely over
LOCK_LEFT_HINT = ("It may block the merge. A check from 2 min on tries once more to take it off (in Manual: Check "
                  "now); if it stays, dismiss that review on the PR (the link), as {me}.")


def locks_left_path(config):
    """<state_dir>/locks-left.json: {"<repo>#<pr>": {"review": the lock's id or None, "at": when}}, the locks an
    end-pass could not take off, each tried once more at a check of its repo RETRY_AFTER later."""
    return os.path.join(config["state_dir"], "locks-left.json")


def lock_group(repo, number, step):
    """One record per PR and step of end-pass (error_key drops numbers: two PRs' locks would be one record)."""
    return f"end-pass:{repo['name']}#{int(number)}:{step}"


def lock_left(config, repo, number, review=None, keep=False, only=None):
    """Keeps (keep) or forgets a lock end-pass left on a PR. Forgets it only when its id is `only`: a later pass's
    clean end must not forget an older lock still on (one whose id was never read: retry_locks looks for it).
    Returns True when it forgot one."""
    path = locks_left_path(config)
    with locked(path):
        left = load(path)
        key = f"{repo['name']}#{int(number)}"
        if keep:
            left[key] = {"review": review, "at": prwatch.clock().strftime(prwatch.STAMP)}
        elif not only or not isinstance(left.get(key), dict) or left[key].get("review") != only:
            return False
        else:
            del left[key]
        save(path, left)
        return not keep


def retry_locks(config, repo):
    """The one more try of each lock end-pass left on this repo's PRs, RETRY_AFTER after it: taken off the list
    first (once only; a try that cannot reach GitHub is not one), then dismissed if it still holds the merge of an
    open PR. A lock whose id end-pass never read
    waits while a pass of this Mac holds the PR (the lock on it is that pass's). Prints nothing (the check's output
    is its events); says what it did in actions.log and the Errors panel. Never raises."""
    path, now, due = locks_left_path(config), prwatch.clock(), {}
    try:
        with locked(path):
            left = load(path)
            size = len(left)
            for key, entry in list(left.items()):
                name, _, number = key.rpartition("#")
                if name != repo["name"]:
                    continue
                if not (isinstance(entry, dict) and number.isdigit()):
                    del left[key]                         # not one of ours: dropped, never a broken check
                    continue
                try:
                    waited = now - prwatch.parse_stamp(entry.get("at"))
                except Exception:
                    waited = RETRY_AFTER
                if waited < RETRY_AFTER or not entry.get("review") and \
                        prwatch.live_claims(config).get((repo["name"], int(number))):
                    continue
                due[int(number)] = entry.get("review")
                del left[key]
            if len(left) != size:
                save(path, left)
    except Exception:
        return
    for number, review in due.items():
        what, group = f"{repo['name']} PR {number}", lock_group(repo, number, "lock")
        try:
            problem = prwatch.login_problem(repo["host"], repo["me"], "dismissed")
            if problem:
                raise RuntimeError(problem)
            state = (prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "state",
                                timeout=60) or {}).get("state")
            if state != "OPEN":
                locks = []                                # merged or closed: it blocks nothing
            elif review:
                found = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews/{review}",
                                   timeout=60) or {}
                locks = [found] if found.get("state") == "CHANGES_REQUESTED" else []
            else:
                locks = [found for found in pr_reviews(repo, number) if found["user"]["login"] == repo["me"]
                         and found["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(found)]
            failures = prwatch.dismiss_reviews(repo, number, locks, LOCK_OFF)
            if failures:
                raise RuntimeError(failures[0])
        except Exception as failure:
            if prwatch.out_of_reach(failure):            # the Mac is offline: not a try (the network's record says it)
                lock_left(config, repo, number, review, keep=True)
                continue
            prwatch.report(PASSES, "critical", f"{what}: reviewing lock still on after one more try: "
                           f"{prwatch.one_line(failure, 160)}",
                           fix_hint=f"It blocks the merge: dismiss that review on the PR (the link), as {repo['me']}.",
                           link=prwatch.pr_url(repo, number), state_dir=config["state_dir"], group=group)
            prwatch.log_action(config["state_dir"], f"{what}: the lock end-pass left is still on after one more try")
            continue
        prwatch.recovered(PASSES, "", state_dir=config["state_dir"], group=group)
        prwatch.log_action(config["state_dir"], f"{what}: the lock end-pass left was taken off at a later check"
                           if locks else f"{what}: the lock end-pass left holds nothing any more")


def end_pass(config, repo, number, session, head, verdict="none", note=None, do_mark=True, conflicts=None):
    """The end of a pass in one call: the status loop stopped, the finished status pushed, the lock dismissed and
    kept shown, the verdict, the triage note (the last thing on the PR), the mark, the release (which folds older
    finished locks away). Each step is tried; the release always comes. Each step that failed is one record in the
    Errors panel (report_end). Returns the exit code.
    No approval (nor "ready for approval") while the branch must be updated first (update_first: conflicts, the
    pass's own too, or Stale main red): the triage note says it waits for the update, never a change request."""
    what = f"{repo['name']} PR {number}"
    folder = prwatch.claims_dir(config)
    with locked(folder):
        held = [load(os.path.join(folder, name)) for name in (os.listdir(folder) if os.path.isdir(folder) else [])
                if name.startswith(f"{repo['name']}.{int(number)}.")]
    if held and not [found for found in held if found.get("session") == session]:
        print(f"refused: {what} is claimed by {held[0].get('session')}, not {session}: nothing done")
        return REFUSED
    status = pass_status(config, repo, number)
    saved = load(status + ".pass.json")
    saved = saved if saved.get("session") == session and saved.get("pr") == number else {}
    refused = verdict_refused(config, repo, number, verdict)
    if refused:
        print(f"refused: --verdict {verdict} on {what}: {refused}. Nothing done")
        return VERDICT_REFUSED
    refused = None if do_mark else passmark.no_mark_refused(verdict, note, status if saved else None)
    if refused:
        print(f"refused: --no-mark on {what}: {refused}. A pass that ran to its end records its mark, also when it "
              "found nothing new; --no-mark is for an early stop only. Nothing done: run it again without --no-mark")
        return VERDICT_REFUSED
    problems, ready, left, pr = [], False, None, {}      # left: the lock still on the PR, its id if read
    hold = None                                          # nothing outstanding, the approval waits for the update
    clean = verdict == "approve"                         # nothing outstanding (mark: a rebase after it is a short pass)
    lock_hint, taken = LOCK_LEFT_HINT.format(me=repo["me"]), None

    def failed(text, step=None, hint=None, severity="error"):
        """One record per step (lock_group); step None: an end the next pass takes care of (a push since, a PR
        merged), said, not an error."""
        problems.append((text, step, hint, severity))
        print(text)
    try:
        marker = saved.get("marker")
        if marker == NO_LOCK:
            print("no lock to take off (a pass an older version started)")
            marker = None
        elif not marker:
            try:
                mine = [review for review in pr_reviews(repo, number) if review["user"]["login"] == repo["me"]
                        and review["state"] == "CHANGES_REQUESTED" and prwatch.is_lock(review)]
                marker = mine[-1]["id"] if mine else None
            except Exception as failure:
                left = {"review": None}
                failed(f"lock not found: {prwatch.one_line(failure)}", "lock", lock_hint, "critical")
        stopped = prwatch.stop_status_loops(status)
        print("status loop stopped" if stopped else "no status loop was running")
        if marker:                                        # end-pass run again: that lock is already off
            try:
                if prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews/{marker}", "--jq",
                              "{state: .state}", timeout=60)["state"] == "DISMISSED":
                    print(f"lock {marker} is already off")
                    taken, marker = marker, None
            except Exception:
                pass                                      # the steps below say what fails
        if marker:
            try:
                final = subprocess.run([sys.executable, STATUS_SCRIPT, "--final"] + status_args(
                    repo, number, marker, status, saved.get("sessionDir") or session_folder(session)),
                    capture_output=True, text=True, timeout=180)
                said = (final.stdout.strip() or final.stderr.strip()).splitlines()
                if final.returncode or not said:
                    failed("final status not pushed: " + (said[-1] if said else "the PR is not open"), "status",
                           STATUS_HINT, "warning")
                else:
                    print(said[-1])
            except Exception as failure:
                failed(f"final status not pushed: {prwatch.one_line(failure)}", "status", STATUS_HINT, "warning")
        remove(status, status + reviewsteps.SKIPPED)
        if marker:
            try:
                dismissed = prwatch.dismiss_reviews(repo, number, [{"id": marker}], LOCK_OFF)
            except Exception as failure:
                dismissed = [str(failure)]
            if dismissed:
                left = {"review": marker}
                failed(f"lock not dismissed: {prwatch.one_line(dismissed[0])}", "lock", lock_hint, "critical")
            else:
                taken = marker
                print(f"lock {marker} dismissed and kept shown: {LOCK_OFF}")
        elif not problems and not saved.get("marker"):
            print(f"no reviewing lock of yours on {what}: nothing to dismiss")
        try:
            pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                            "state,headRefOid,author,baseRefName,mergeable,statusCheckRollup", timeout=60)
            if verdict in ("approve", "comment") and pr["state"] == "OPEN":
                pr = read_mergeable(repo, number, pr)
        except Exception as failure:
            pr = {"state": f"not read ({prwatch.one_line(failure, 160)})", "headRefOid": ""}
        head = full_head(saved.get("head"), head, pr["headRefOid"])
        update = update_first(pr, conflicts) if pr["state"] == "OPEN" else None
        if pr["state"] != "OPEN" and (verdict in ("approve", "comment") or note):
            failed(f"no verdict and no note: the PR is {pr['state']}",
                   None if pr["state"] in ("MERGED", "CLOSED") else "verdict", VERDICT_HINT)
        elif verdict == "approve":
            try:
                why = approval_problem(repo, number, pr, head)
                if why == ALREADY:
                    print(f"{why}: nothing more posted")
                elif why:
                    failed(f"not approved: {why}")
                elif update:
                    hold = update
                    print(f"not approved: the branch must be updated first ({update}); the push that updates it "
                          "would dismiss an approval. The triage note says the approval waits for it")
                else:
                    prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews", "-f",
                               "event=APPROVE", "-f", f"commit_id={head}", timeout=60)
                    print(f"approved {what} at {head[:7]}")
            except Exception as failure:
                try:                                      # sent before its answer was lost: it may have landed
                    landed = approval_problem(repo, number, pr, head) == ALREADY
                except Exception:
                    landed = False
                if landed:
                    print(f"approved {what} at {head[:7]} (its answer was lost)")
                else:                                     # the card waits under Ready for your approval
                    ready = pr["headRefOid"] == head
                    failed(f"not approved: {prwatch.one_line(failure)}", "verdict",
                           APPROVE_HINT if ready else VERDICT_HINT)
        elif verdict == "request":
            print("verdict: the findings stand, no approval")
        elif verdict == "comment":
            try:
                level = prwatch.pr_settings(config, repo, (pr.get("author") or {}).get("login"))["review_level"]
                if pr["headRefOid"] != head:
                    failed(f"no verdict: its head moved to {pr['headRefOid'][:7]} since the pass read {head[:7]}")
                else:
                    body, ready = comment_verdict(repo, number, head, level)
                    clean = ready or body == "Reviewed: nothing to add."
                    if ready and update:                  # no "ready for approval": the update comes first
                        hold, ready = update, False
                        print(f"no verdict review: the branch must be updated first ({update}); the triage note "
                              "says the approval waits for it")
                    else:
                        prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews", "-f",
                                   "event=COMMENT", "-f", f"commit_id={head}", "-f", f"body={body}", timeout=60)
                        print(f"verdict posted at {head[:7]}: {body}")
            except Exception as failure:
                failed(f"verdict not posted: {prwatch.one_line(failure)}", "verdict",
                       APPROVE_HINT if ready else VERDICT_HINT)
        if (note or hold) and pr["state"] == "OPEN":
            try:
                text = ""
                if note:
                    with open(note) as source:
                        text = source.read()
                print(post_note(repo, number, held_note(text, head, hold) if hold else text, note or "the note"))
            except Exception as failure:
                failed(f"triage note not posted: {prwatch.one_line(failure)}", "note", NOTE_HINT)
        if do_mark:
            try:
                mark(config, repo, number, head, ready=ready, held=hold, clean=clean, verdict=verdict)
            except Exception as failure:
                failed(f"not marked: {prwatch.one_line(failure)}", "mark", MARK_HINT)
    finally:                                              # a claim left behind blocks the PR for 2 h
        try:
            released = release_pass(config, repo, number, session)
        except Exception as failure:
            released = True                               # its claim runs out by itself: not another session's
            print(f"not released: {prwatch.one_line(failure)}")
        try:
            report_end(config, repo, number, problems, left, taken, pr.get("state") in ("MERGED", "CLOSED"))
        except Exception as failure:
            print(f"not recorded in the Errors panel: {prwatch.one_line(failure)}")
    if not released:
        return REFUSED
    return 1 if problems else 0


def report_end(config, repo, number, problems, left, taken, closed):
    """end-pass's failed steps in the Errors panel, one record per PR and step; the lock left on an open PR kept
    for one more try (retry_locks). A lock this end took off (or found off) closes its record from before."""
    what, link, state_dir = f"{repo['name']} PR {number}", prwatch.pr_url(repo, number), config["state_dir"]
    for text, step, hint, severity in problems:
        if step == "lock" and closed:
            print("the PR is closed: its lock blocks nothing")
        elif step and not (closed and step == "status"):
            prwatch.report(PASSES, severity, f"{what}: {text}", fix_hint=hint, link=link, state_dir=state_dir,
                           group=lock_group(repo, number, step))
    if left and not closed:
        lock_left(config, repo, number, left["review"], keep=True)
    elif lock_left(config, repo, number, only=taken):
        prwatch.recovered(PASSES, "", state_dir=state_dir, group=lock_group(repo, number, "lock"))


def pass_main(config, action, args):
    if action == "start-pass":
        if len(args) < 3 or args[3:] not in ([], [fullreview.FLAG]):
            sys.exit(f"usage: watch-prs.py start-pass <repo> <pr> <session> [{fullreview.FLAG}]")
        repo, number = pr_args(config, args)
        sys.exit(start_pass(config, repo, number, session_arg(args[2]), whole=args[3:] == [fullreview.FLAG]))
    usage = ("usage: watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve|request|comment|none] "
             "[--note <file>] [--no-mark] [--conflicts <file,file>]")
    if len(args) < 4:
        sys.exit(usage)
    repo, number = pr_args(config, args)
    if not re.fullmatch(r"[0-9a-fA-F]{7,40}", args[3]):
        sys.exit(f"not a commit: {args[3]!r}")
    verdict, note, do_mark, conflicts, rest = "none", None, True, [], args[4:]
    while rest:
        option = rest.pop(0)
        if option == "--no-mark":
            do_mark = False
        elif option == "--conflicts" and rest:            # the files the pass's own trial merge found in conflict
            conflicts += [name.strip() for name in rest.pop(0).split(",") if name.strip()]
        elif option in ("--verdict", "--note") and rest:
            value = rest.pop(0)
            if option == "--verdict" and value not in ("approve", "request", "comment", "none"):
                sys.exit(usage)
            verdict, note = (value, note) if option == "--verdict" else (verdict, value)
        else:
            sys.exit(usage)
    if note and not os.path.isfile(note):
        sys.exit(f"no note file: {note}")
    sys.exit(end_pass(config, repo, number, session_arg(args[2]), args[3], verdict, note, do_mark, conflicts))


def self_main(config, action, args):
    """self-start and self-end: a private review of your own PR (bin/selfreview.py)."""
    flags = ["--none"] if action == "self-end" else ["--text", "--recheck"]   # the title and description alone; a recheck
    if len(args) not in (3, 4) or (len(args) == 4 and args[3] not in flags):
        sys.exit(f"usage: watch-prs.py {action} <repo> <pr> <session> [{'|'.join(flags)}]")
    (repo, number), session = pr_args(config, args), session_arg(args[2])
    if action == "self-start":
        code = selfstart.start_info(config, repo, number, args[3:] == ["--text"], recheck=args[3:] == ["--recheck"])
        if code == 0:
            background.begun(config, session)
        sys.exit(code)
    code, message = selfreview.end(config, repo, number, none=len(args) == 4)
    print(message)
    if code == 0:
        background.ended(config, session)
    sys.exit(code)


def conflict_main(config, action, args):
    """conflict-start and conflict-end: the short pass that suggests how to resolve a conflict with main
    (bin/conflicts.py)."""
    import conflicts
    if len(args) not in (3, 4) or (action == "conflict-start" and len(args) != 3) \
            or (len(args) == 4 and args[3] != "--none"):
        sys.exit(f"usage: watch-prs.py {action} <repo> <pr> <session>" + (" [--none]" if action == "conflict-end" else ""))
    repo, number = pr_args(config, args)
    session = session_arg(args[2])
    own = background.home(config, background.session_name(repo["name"], number))
    private = conflicts.record(config, repo["name"], number).get("author") == repo["me"]   # yours: nothing on GitHub
    if action == "conflict-start":
        os.makedirs(own, exist_ok=True)
        code = conflicts.start_info(config, repo, number, own)
        if code == 0:
            background.begun(config, session)
        sys.exit(code)
    try:
        code, message = conflicts.end(config, repo, number, own, private, none=len(args) == 4)
    except Exception as failure:                          # gh: the comment was not posted
        code, message = 1, f"not posted: {prwatch.one_line(failure, 200)}"
    print(message)
    if code == 0:
        background.ended(config, session)
    sys.exit(code)


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in ("check", "waiting", "mark", "claim", "release", "heartbeat", "owner",
                                                "hide", "resolve", "threads", "tidy", "start-pass", "end-pass",
                                                "self-start", "self-end", "conflict-start", "conflict-end"):
        sys.exit(__doc__)
    config = prwatch.load()
    if sys.argv[1] in ("conflict-start", "conflict-end"):
        conflict_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] in ("self-start", "self-end"):
        self_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] in ("start-pass", "end-pass"):
        pass_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] in ("claim", "release", "heartbeat", "owner"):
        claims_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] in ("hide", "resolve", "threads"):
        steps_main(config, sys.argv[1], sys.argv[2:])
    elif sys.argv[1] == "tidy":
        if len(sys.argv) != 3:
            sys.exit("usage: watch-prs.py tidy <repo>")
        repo = prwatch.find_repo(config, sys.argv[2])
        try:
            lines, failures, problem = prwatch.tidy(repo, config["state_dir"])
        except RuntimeError as failure:
            sys.exit(f"tidy failed: {prwatch.one_line(failure)}")
        if problem:
            sys.exit(f"nothing folded away: {problem}")
        print("\n".join(lines + [f"not folded away: {failure}" for failure in failures])
              or f"nothing to fold away on {repo['name']}")
        if failures:
            sys.exit(1)
    elif sys.argv[1] == "check":
        if len(sys.argv) > 3 and not sys.argv[3].isdigit():
            sys.exit("usage: watch-prs.py check [<repo> [<pr>]]")
        for repo in [prwatch.find_repo(config, sys.argv[2])] if len(sys.argv) == 3 else \
                config["repos"] if len(sys.argv) == 2 else []:
            retry_locks(config, repo)                     # a lock an end-pass left: one more try
        if len(sys.argv) > 2:
            lines, count, mine, listed, theirs = check_with_count(config, prwatch.find_repo(config, sys.argv[2]),
                                                  sys.argv[3] if len(sys.argv) > 3 else None)
            for line in lines:
                print(line)
            if os.environ.get("PR_WATCH_COUNT") == "1":
                print(f"# open {count}")
                for number, head, size, base, branch, fork, text in mine:   # your own PRs: a private review, again
                    print(f"# mine {number} {head} {size} {base} {branch} {fork} {text}")   # after a push or an
                                                                                            # edit; Auto-rebase
                for number, head, size, base, author, draft in theirs:   # others' PRs: the conflict check
                    print(f"# other {number} {head} {size} {base} {author} {draft}")   # (conflicts.py)
                if listed is not None:                    # a full list: the PRs it left out are not closed
                    print("# listed " + " ".join(map(str, sorted(listed))))
            for host, error in (prwatch.OUT_OF_REACH or {}).items():   # a PR's read that gave up, caught here:
                print(f"# unreachable {host} {error}")                # the watcher's other repos give up too
        else:
            for repo in config["repos"]:
                for line in check(config, repo):
                    print(f"{repo['name']} {line}")
    elif sys.argv[1] == "waiting":
        lines = waiting(config)
        hours = prwatch.working_hours(config)
        paused = config["auto_review"].get("enabled", True) and not hours["active"]   # off: the hook says so
        if lines:
            print("\n".join([PAUSED.format(**hours) if paused else WAITING] + lines))
    else:
        if len(sys.argv) != 5:
            sys.exit("usage: watch-prs.py mark <repo> <pr> <head>")
        mark(config, prwatch.find_repo(config, sys.argv[2]), sys.argv[3], sys.argv[4])


if __name__ == "__main__":
    main()
