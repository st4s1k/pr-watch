#!/usr/bin/env python3
"""The watcher: one cycle per call. A LaunchAgent starts it every 10 s (prwatch.TICK), and such a start checks
only when a check is due: check_interval seconds after the end of the last one, so checks never overlap and a long
one does not have the next start right after it; or at once when Check now asked for one (prwatch.tick_due). A
start with nothing due ends before it loads anything else. 0 = manual: only Check now starts a check,
`pr-watch-ctl.sh run`; the other starts, every 5 min, only look for updates (step 3).

Usage:
    pr-watchd.py                              one cycle over every repo in config.json, due or not
    PR_WATCH_TICK=1 pr-watchd.py              a start of the LaunchAgent (its plist sets it): a cycle only when due
    DRY_RUN=1 pr-watchd.py                    print what it would do; post, log, notify and write nothing
    DRY_RUN=1 FORCE_BLOCK=1 pr-watchd.py      same, with the Stale-main guard on in every repo

Each cycle, for every repo, for every open PR into the default branch that is not the reviewer's own
("me") and not a draft:

1. Watch. `watch-prs.py check <repo>` lists the PRs that need a review pass (new, pushed, answered, a
   comment of the reviewer's resolved by someone else, the default branch moved after an approval). A
   line not reported before goes to events.log, prefixed with the repo's short name and ending with the
   automatic-review decision ("api PR 47 (215 lines): pushed ... · review: auto", or "· review: notify
   only (over 400 lines)"), and to a macOS notification with the same decision. A resolved-comments line
   is news only when someone new resolved: one more comment resolved by the same people is not, as a
   second reply from the same person is not. The first time a repo is watched, its PRs are logged one by
   one but notified once, as a count, all as "review: notify only (first look)": the first look reviews
   nothing by itself and uses up none of max_per_day. A coding-agent session starts a review pass only
   for "review: auto" lines (config "auto_review": on/off, working hours, max_lines, max_per_day; per repo
   "auto_review": false; the switches read again from config.json when a repo's lines are written, so one
   turned off during the check says so). Outside the hours a line says "review: notify only (outside
   08:00–19:00)"; step 2 does not look at the hours.
2. Hold (the Stale-main guard: repo "blocker": true, and no global .pr-watchd.no-block flag; the decision is
   prwatch.guard_plan, the same one the dashboard's "Will block now" preview lists). It holds a
   PR until its checks have run on the latest default branch. If the PR conflicts with it, or its latest
   pull_request run was based on an older commit, post a REQUEST_CHANGES saying so — unless one of ours
   already says it and still blocks. GitHub counts only a reviewer's latest review: an APPROVED or
   DISMISSED review of ours after that request cancels its block, so the old request is dismissed
   ("replaced by the request below") and a fresh one posted. A hold whose words no longer hold (a rebase
   fixed the conflict, the head or the branch moved) is replaced the same way, by ONE hold with the current
   reason ("Checks have not run on <head> against main@<sha> yet" while no check ran on the latest main).
   Once a run is based on the latest commit and the PR merges clean, those requests are dismissed. Every
   request the guard dismisses is folded away at once (minimized as outdated); a hold is posted once: the
   PR's reviews are read again right before, under .pr-watchd.guard.lock. A PR with a live "reviewing" lock
   of ours is left to that review. A PR our own change request already blocks gets no hold (it would lift
   that finding when dismissed) and loses none: one plain issue comment says the same words instead, once
   per push (a hidden "<!-- pr-watch:stale-main <head> -->" at its end finds it again; no notification).
   It folds away once it no longer holds: a push after it, checks on the latest main, the PR merged or
   closed (<state_dir>/guard-notes.json lists the PRs with a shown note). Once per round after an update
   (.pr-watchd.tidied), prwatch.tidy sweeps every open PR of the watched repos the same way.
   Before posting anything on a host, the cycle asks gh who it is logged in as (`gh api user`): when that
   is not the configured "me", nothing is posted on that host (a wrong login would never see its own
   earlier requests and post a new one every cycle).

A PR unblocked from the dashboard is listed in <state_dir>/unblocked.json with its head at that moment;
it is not blocked again until a new push, which clears the entry.

3. Updates. Every update_check_interval seconds (0 = never) it fetches this repo's upstream branch and its
   release tags (bin/update.py) and writes <state_dir>/update.json; the dashboard also looks once when it
   starts. Between two, every 5 min (prwatch.RELEASE_LOOK) and at the first start after the Mac wakes, a quick
   look asks GitHub for the release list with the ETag of the last answer (update.quick_check): unchanged is a
   304, tiny and not counted against the API limit (with a gh login); a changed list runs the full look at
   once. A release newer than this copy's, found by any, is announced once, at the next cycle: with auto_update,
   `update.py auto` installs it and sends the one notification; otherwise, or while that waits for a review to end
   (it tries again each cycle), one notification ("Update available: v1.2.0") and one line in events.log. A
   failing fetch is recorded in update.json and errors.log (the Errors panel, as is a refused automatic update),
   is tried again after 30 min at most, and never stops the PR checks. Pause and Manual stop the PR checks, never
   this step: while paused (every 5 min, prwatch.UPDATE_TICK), and in Manual (check_interval 0) on each start Check now did not ask for (the LaunchAgent starts one every 5 min), the
   watcher runs step 3 alone. An update posts nothing on GitHub. The pause stays through an update and its reload.

Working hours ("working_hours", local time): outside them a start checks only after_hours_interval after the end
of the last check (Off: none until the hours start, whose first check comes at once), and runs step 3 alone between
two; Check now still checks. Such a check holds and releases as any, queues background reviews for the morning,
and sends no notification: only a critical error notifies then (prwatch.announce); "Update available" waits for
the hours.

4. Background reviews (bin/background.py), while automatic review is on with auto_review.background (the
   default) and tmux and Claude Code are installed: each "review: auto" event, and each one outside the working
   hours, queues its PR (any other decision takes it off the queue); at the end of the cycle the next one starts
   in a tmux session of its own (pr-watch-<repo>-<pr>), smallest first, one pass at a time, in its working hours,
   at once, or, while its author is working through the reviewer's unanswered comments, when they are answered, after
   auto_review.quiet_minutes with no new event, or at 3 x quiet_minutes (a wait whose time ends between two checks:
   the next tick starts it alone, prwatch.quiet_due; not in Manual or paused).
   A pass over its time limit is stopped (and put back in line once), and a finished one's window closes after its
   time open for questions; between two cycles (Manual, a pause) the time keeper in tmux session pr-watch-timer does
   that. Review now on a card puts a PR in line (asks in press order) and starts it at once when none runs. Lines
   in actions.log: "web PR 77: background review started (tmux pr-watch-web-77)", "... finished; ...", "... stopped: ...".
   Your own PRs (My PRs): one reviewed in private before (bin/selfreview.py) and pushed since goes in line for a
   private review, once per head, decided as an event (background.pushed_mine); nothing of it goes to GitHub.

Notifications go through terminal-notifier when it is installed (a click opens the PR; a newer one for
the same PR replaces the older), else osascript. Text: "api #209: reply from james".

Flags in <state_dir>, toggled by pr-watch-ctl.sh: .pr-watchd.no-block (no holds in any repo),
.pr-watchd.no-notify (no notifications; events are still logged), .pr-watchd.paused ({"since", "until"}:
only step 3 runs while it stands; a timed pause that has run out is removed and the cycle runs; set while a cycle
runs, it skips the guard of the repos still to come and the start of a background pass),
.pr-watchd.check-now (Check now asked for a check; the start that checks takes it once it holds the lock. One
pressed during a start, a check or the update step alone, has that start check again right after: launchd starts
no second copy of a job that runs; in Manual only such a start checks PRs).
Each cycle writes its start time to .pr-watchd.last, holds .pr-watchd.lock while it runs, writes its end to
.pr-watchd.done (also after a failure: the next check is due check_interval after it), and health.json: startedAt,
finishedAt, lastGoodAt (the last cycle in which every GitHub call worked), badSince, per repo ok / open PRs / the
numbers of the PRs waiting for a review pass (a repo that failed keeps the last good list) / error / failures in a
row / its own lastGoodAt, and "failing": each step that fails now ("api block") with its message and since when;
"unreachable": the hosts this check gave up on. It is also written after each repo, with "checking": true (the last
check's end kept): the page knows a check runs and what it met.
A check gives up on a host at once: its first call to each host (who gh is logged in as) waits 10 s at most, and
once a call cannot reach a host (a timeout, a refused connection, DNS), every later call to it in the same check,
the update step's too, fails at once with that error (prwatch.OUT_OF_REACH). The next check tries again.
A start that runs step 3 alone writes .pr-watchd.update-step: paused, the next one comes 5 min later.
actions.log gets each failure once per (repo, step, message): "api block failed: <message>". While the
same failure goes on, one "api block still failing since 14:02 UTC: <message>" at most every 30 min; when
that step works again, one "api block recovered (failing since 14:02 UTC)". Each failure also goes to
errors.log (prwatch.report, the dashboard's Errors panel): one record per failure, counted every cycle, with
its severity and fix hint, marked recovered when the step works again; so does a failing update check. An error
or critical one is a notification too (prwatch.report announces it): the first time, "still failing" every
errors.still_failing_minutes (30), and once when it works again and stays so for 10 min (one that comes and goes
in between is the same stretch).
Each change on GitHub is one line in actions.log ("api PR 77: request changes: <body>"), ending with the link
to what was posted or dismissed, when GitHub names it (" · https://…/pull/77#pullrequestreview-9").
Plain gh calls only.
"""
import contextlib
import fcntl
import json
import os
import re
import subprocess
import sys
import traceback
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402

if __name__ == "__main__" and os.environ.get("PR_WATCH_TICK") == "1" and not prwatch.tick_due():
    sys.exit()                                         # nothing due: it ends here, every 10 s, loading nothing more

import background  # noqa: E402
import update  # noqa: E402

dry_run = os.environ.get("DRY_RUN") == "1"
force_block = dry_run and os.environ.get("FORCE_BLOCK") == "1"
CONFIG = {}
STATE = "."
UNBLOCKED = {}                                         # "<name>#<pr>" -> head, from unblocked.json
AUTO = {"today": 0, "background": False}               # automatic reviews today, counted as this cycle decides;
                                                       # background: the watcher starts the sessions (tmux)
WAITS = []                                             # (repo, pr, lines, "auto"|"hours"|None, line) for step 4
MINE = []                                              # (repo, pr, head, lines): your own PRs, for step 4
CLEARED = {}                                           # entries a new push made obsolete this cycle
LOGINS = {}                                            # host -> (login or None, error or None), once per cycle
NOTES_FILE = "guard-notes.json"                         # the PRs with a shown note of the guard, and its head
HEALTH = {"repos": {}, "logins": {}, "previous": {}, "failing": {}, "was_failing": {}}   # -> health.json
RAN_OK = set()                                         # "<repo> <step>" that ran and worked this cycle
REMIND_SECONDS = 30 * 60                               # a failure that goes on is logged again at most this often
PROBE_SECONDS = float(os.environ.get("PR_WATCH_PROBE_TIMEOUT") or 10)   # the first call to each host in a check
REPO_SECONDS = float(os.environ.get("PR_WATCH_REPO_TIMEOUT") or 15 * 60)   # one repo's read at most: a stuck one
                                                       # fails alone, the others are still checked


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def append(name, line):
    """One line per entry: the dashboard reads each line as one timestamped entry."""
    with open(os.path.join(STATE, name), "a") as out:
        out.write(f"{now()} {' '.join(str(line).split())}\n")


def notify(text, url=None, group=None, subtitle=None):
    """Outside the working hours none: only a critical error notifies then (prwatch.announce)."""
    if not prwatch.notifications_on(CONFIG, STATE) or prwatch.after_hours(CONFIG):
        return
    if dry_run:
        print(f"NOTIFY {text}" + (f" · {subtitle}" if subtitle else "") + (f" -> {url}" if url else ""))
        return
    prwatch.notify(CONFIG, text, url=url, group=group, subtitle=subtitle)


RESOLVED = re.compile(r"(PR \d+) \(\d+ lines\): ([^\s,]+(?:, [^\s,]+)*) resolved "
                      r"(?:your comment on |\d+ of your comments$)")


def news(line):
    """What makes a line news: the line itself; for resolved comments, the PR and who resolved them
    ("lena resolved 2 of your comments" after "lena resolved your comment on a.py" is not news)."""
    found = RESOLVED.match(line)
    return f"{found.group(1)} resolved by {found.group(2)}" if found else line


def watch(repo, reported):
    """Reports each new line of `watch-prs.py check <repo>` once. Returns the repo's current lines."""
    prwatch.reach(repo["host"])                        # out of reach earlier in this check: at once, no wait
    run = prwatch.outside([sys.executable, os.path.join(HERE, "watch-prs.py"), "check", repo["name"]],
                          timeout=REPO_SECONDS, env=dict(os.environ, PR_WATCH_COUNT="1", PR_WATCH_GIVE_UP="1"))
    if run.returncode == 124:                          # stuck: this repo fails, the next ones are still checked
        raise RuntimeError(f"reading {repo['name']} took over {round(REPO_SECONDS / 60)} min: stopped, "
                           "tried again at the next check")
    if run.returncode != 0:                            # the last line of its traceback says what gh answered
        last = (run.stderr.strip().splitlines() or ["watch-prs.py failed"])[-1]
        text = re.sub(r"^\w*(Error|Exception): ", "", last)[:300]
        prwatch.give_up(repo["host"], text)            # its own calls gave up on the host: the other repos' too
        raise RuntimeError(text)
    current = []
    for line in run.stdout.splitlines():
        if line.startswith("# open "):
            HEALTH["repos"][repo["name"]]["prs"] = int(line.split()[-1])
        elif line.startswith("# mine "):                 # your own PR: a push there is reviewed again in private
            number, head, size = line.split()[2:5]
            if AUTO["background"]:
                MINE.append((repo, int(number), head, int(size)))
        elif line.startswith("# unreachable "):          # a PR's read gave up on the host: the other repos give up
            host, error = line.split(" ", 3)[2:]
            prwatch.give_up(host, error)
        elif line.strip():
            current.append(line)
    # the desktop app's "your turn" count: these, less the ones a review pass claimed (/api/summary)
    HEALTH["repos"][repo["name"]]["waiting"] = [int(line.split()[1]) for line in current if line.startswith("PR ")]
    first_time = repo["name"] not in reported
    seen = {news(line) for line in reported.get(repo["name"], [])}
    fresh = [line for line in current if news(line) not in seen]
    # the switches as they are now: one turned off while this repo was read writes no "review: auto"
    settings, now_repo = prwatch.reread(CONFIG, repo) if fresh and not first_time else (CONFIG, repo)
    for line in fresh:
        if first_time:                                 # the first look lists every open PR: none is reviewed
            auto, decision = False, prwatch.FIRST_LOOK     # automatically and none counts toward max_per_day
        else:
            auto, decision = prwatch.review_decision(settings, now_repo or dict(repo, auto_review=False),
                                                     prwatch.lines_in(line), AUTO["today"])
        if auto:
            AUTO["today"] += 1
            if not dry_run:
                prwatch.count_auto(CONFIG)
        entry = f"{repo['name']} {line} · review: {decision}"
        if dry_run:
            print(f"EVENT {entry}")
        else:
            append("events.log", entry)
        if not first_time:
            text, number = prwatch.short_event(repo["name"], line)
            notify(text, url=prwatch.pr_url(repo, number) if number else None,
                   group=f"{repo['name']}#{number}" if number else repo["name"], subtitle=f"review: {decision}")
            # a background pass, now or when the working hours start (automatic review is only paused outside them);
            # any other decision (over the size, the daily limit) takes a waiting PR off the queue
            # (its repo off: nothing of it may start, but a Review now of yours stays in line)
            if AUTO["background"] and number and decision != "notify only (repo off)":
                WAITS.append((repo, number, prwatch.lines_in(line),
                              "auto" if auto else "hours" if decision.startswith(prwatch.OUTSIDE) else None, line))
    if first_time and fresh:
        notify(f"{repo['name']}: {len(fresh)} open PR{'s' if len(fresh) > 1 else ''} to review",
               url=f"https://{repo['host']}/{repo['repo']}/pulls", group=repo["name"],
               subtitle=f"review: {prwatch.FIRST_LOOK}")
    return current


def look_up_login(host, timeout=20):
    """Who gh is logged in as on `host`, once per check (LOGINS)."""
    if host not in LOGINS:
        try:
            LOGINS[host] = (prwatch.gh_login(host, timeout=timeout), None)
        except Exception as failure:
            LOGINS[host] = (None, str(failure)[:200])
        HEALTH["logins"][host] = {"login": LOGINS[host][0], "error": LOGINS[host][1]}
    return LOGINS[host]


def probe_hosts():
    """The first call of a check to each host is short: who gh is logged in as there, PROBE_SECONDS at most (the
    retries inside it). A host it cannot reach is given up on for the rest of the check (prwatch.OUT_OF_REACH): its
    repos' steps fail at once with that error, so a check with the VPN off ends in about 10 s, not one timeout per
    call. The next check tries again."""
    for host in sorted({repo["host"] for repo in CONFIG["repos"]}):
        look_up_login(host, timeout=PROBE_SECONDS)


def login_problem(repo):
    """None when gh posts as this repo's "me" on its host; otherwise why nothing may be posted there."""
    host = repo["host"]
    login, error = look_up_login(host)
    if error:
        return f"cannot tell who gh is logged in as on {host}: {error}"
    if login != repo["me"]:
        return f"gh is logged in as {login}, not {repo['me']}: nothing posted on {host}"
    return None


def block(repo, branch):
    host, me = repo["host"], repo["me"]
    problem = login_problem(repo)
    if problem:
        raise RuntimeError(problem)
    head_of_branch = prwatch.gh(host, "api", f"repos/{repo['repo']}/branches/{branch}", "--jq", "{sha: .commit.sha}")["sha"]
    prs = prwatch.gh(host, "pr", "list", "-R", repo["repo"], "--state", "open", "--json",
                     "number,author,isDraft,baseRefName,headRefOid,mergeable") or []
    notes = read_json(NOTES_FILE)                      # "<name>#<pr>" -> the head the guard's shown note is at
    open_now = {f"{repo['name']}#{pr['number']}" for pr in prs}
    for key in [key for key in notes if key.split("#")[0] == repo["name"] and key not in open_now]:
        if fold_notes(repo, int(key.split("#")[1]), lambda at: False, "merged or closed"):
            del notes[key]                             # merged or closed: its note says nothing any more
    try:
        for pr in prs:
            if pr["author"]["login"] == me or pr["isDraft"] or pr["baseRefName"] != branch:
                continue
            guard_one(repo, branch, head_of_branch, pr, notes)
    finally:
        if not dry_run:
            write_json(os.path.join(STATE, NOTES_FILE), notes)


def guard_one(repo, branch, head_of_branch, pr, notes):
    """The guard on one PR: prwatch.guard_plan, acted on."""
    host, me = repo["host"], repo["me"]
    number, head = pr["number"], pr["headRefOid"]
    key = f"{repo['name']}#{number}"
    if key in UNBLOCKED and UNBLOCKED[key] != head:
        CLEARED[key] = UNBLOCKED[key]                  # a new push: normal rules apply again
    reviews = prwatch.gh(host, "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []
    runs = (prwatch.gh(host, "api", f"repos/{repo['repo']}/actions/runs?head_sha={head}&event=pull_request&per_page=20")
            or {}).get("workflow_runs", [])
    # the same decision the dashboard's "Will block now" preview shows (prwatch.guard_plan); the PR's
    # comments are read only when a note is due (your own change request blocks a stale PR)
    plan = prwatch.guard_plan(pr, reviews, runs, branch, head_of_branch, me, UNBLOCKED.get(key),
                              comments=lambda: prwatch.pr_comments(repo, number))
    action, latest = plan["action"], head_of_branch[:7]
    if key in notes and (notes[key] != head or not plan["body"]):
        # the guard's note no longer holds: a push came after it, or the checks ran on the latest branch
        if fold_notes(repo, number, lambda at: at == head and bool(plan["body"]),
                      "a push came after it" if notes[key] != head else f"checks ran on the latest {branch}"):
            del notes[key]
    if action in ("skip", "already", "fine"):
        explain(repo, number, ("skipped: " if action == "skip" else "") + plan["why"])
        dismiss(repo, number, plan["drop"], "a copy of the request below (one hold at a time)", "a second copy")
        return
    if action == "note":                               # one plain comment per push, no hold: no notification
        explain(repo, number, plan["why"])
        act(repo, f"PR {number}: comment: {plan['body']}",
            "api", f"repos/{repo['repo']}/issues/{number}/comments", "--input", "-",
            payload=json.dumps({"body": prwatch.note_text(plan["body"], head)}))
        if not dry_run:
            notes[key] = head
        return
    if action == "replace":                            # the old request no longer blocks, or no longer holds
        dismiss(repo, number, plan["drop"], "replaced by the request below", plan["why"])
    if action in ("hold", "replace") and post_hold(repo, number, plan["body"]):
        why = ("conflicts with " + branch if plan["body"].startswith("The branch conflicts")
               else "checks ran on old " + branch if plan["body"].startswith("Checks ran")
               else "checks not run on the latest " + branch + " yet")
        notify(f"{repo['name']} #{number} held: {why}", url=prwatch.pr_url(repo, number),
               group=f"{repo['name']}#{number}", subtitle=prwatch.GUARD)
    elif action == "release":
        dismiss(repo, number, plan["drop"], f"rebased on {branch} {latest}; checks now run on the latest {branch}"
                if plan["why"].startswith("checks now run") else "released: a later review of ours cancelled it",
                f"runs on {branch} {latest}" if plan["why"].startswith("checks now run") else plan["why"])


def dismiss(repo, number, asks, message, why):
    """Dismisses these requests of the guard on one PR and folds each one away (a failure to fold goes to Errors)."""
    for ask in asks:
        act(repo, f"PR {number}: dismiss {ask['id']} ({why})",
            "api", "-X", "PUT", f"repos/{repo['repo']}/pulls/{number}/reviews/{ask['id']}/dismissals",
            "-f", "event=DISMISS", "-f", f"message={message}")
        if not dry_run:
            prwatch.fold_review(repo, number, ask, prwatch.GUARD, STATE)


def post_hold(repo, number, body):
    """Posts one hold, once: under the guard's lock, the PR's reviews are read again right before, and a standing hold
    of ours with these very words means another cycle (or a review pass) posted it meanwhile. Returns True when posted."""
    with (open(os.path.join(STATE, ".pr-watchd.guard.lock"), "a") if not dry_run else contextlib.nullcontext()) as held:
        if held:
            fcntl.flock(held, fcntl.LOCK_EX)
        fresh = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100") or []
        standing = prwatch.standing_hold(fresh, repo["me"])
        if standing and (standing.get("body") or "").strip() == body:
            explain(repo, number, "already held with these words (posted meanwhile)")
            return False
        act(repo, f"PR {number}: request changes: {body}",
            "api", f"repos/{repo['repo']}/pulls/{number}/reviews", "--input", "-",
            payload=json.dumps({"event": "REQUEST_CHANGES", "body": body}))
        return True


def fold_notes(repo, number, holds, why):
    """Folds away the guard's plain comments on one PR that no longer hold (holds(head): does the note at that head
    still hold?), with any released hold or lock still shown. A failure goes to Errors with the PR's link and stops
    nothing. Returns True when done."""
    if dry_run:
        print(f"WOULD {repo['name']} PR {number}: fold away the guard's old notes ({why})")
        return False
    try:
        folded = prwatch.fold_nodes(repo, number, notes=holds)
    except Exception as failure:
        prwatch.report(prwatch.GUARD, "warning", f"{repo['name']} PR {number}: the guard's old note not folded away: "
                                                 f"{prwatch.one_line(failure, 200)}", fix_hint=prwatch.GUARD_FOLD_HINT,
                       link=prwatch.pr_url(repo, number), state_dir=STATE, repo=repo["name"])
        return False
    ids = folded["notes"] + folded["holds"] + folded["locks"]
    if ids:
        append("actions.log", f"{repo['name']} PR {number}: folded away the guard's old note ({why}): "
                              + ", ".join(map(str, ids)))
    return True


def tidy_once():
    """The sweep after an update (prwatch.tidy): once per round (prwatch.TIDY_ROUND) over the repos watched when the
    round began, each while it was read this cycle and gh posts as "me". A repo with a failing PR is swept again at
    the next cycle."""
    done = read_json(".pr-watchd.tidied")
    if done.get("round") != prwatch.TIDY_ROUND:
        done = {"round": prwatch.TIDY_ROUND, "left": [repo["name"] for repo in CONFIG["repos"]]}
    for repo in CONFIG["repos"]:
        if repo["name"] not in done["left"] or f"{repo['name']} watch" not in RAN_OK or login_problem(repo):
            continue
        try:
            lines, failures, _ = prwatch.tidy(repo, STATE, checked=True)
        except Exception as failure:
            prwatch.report(prwatch.GUARD, "warning", f"{repo['name']}: stale guard messages not folded away: "
                                                     f"{prwatch.one_line(failure, 200)}",
                           fix_hint=prwatch.GUARD_FOLD_HINT, state_dir=STATE, repo=repo["name"])
            continue
        for line in lines:
            append("actions.log", line)
        if not failures:
            done["left"].remove(repo["name"])
    write_json(os.path.join(STATE, ".pr-watchd.tidied"), done)


def read_json(name):
    """A small state file of the watcher, as a dict ({} when missing; broken: kept aside and started again)."""
    return prwatch.read_state(os.path.join(STATE, name), state_dir=STATE)


def explain(repo, number, why):
    if dry_run:
        print(f"CHECKED {repo['name']} PR {number}: {why}")


def act(repo, what, *args, payload=None):
    """One change on GitHub, and its line in actions.log, ending with the link GitHub gives what it posted or
    dismissed (" · https://…#pullrequestreview-9"): the dashboard's Activity panel links it."""
    if dry_run:
        print(f"WOULD {repo['name']} {what}")
        return
    answer = prwatch.gh(repo["host"], *args, payload=payload)
    link = answer.get("html_url") if isinstance(answer, dict) else None
    append("actions.log", f"{repo['name']} {what}" + (f" · {link}" if link else ""))


def failed(repo, step, failure):
    """A failing step: shown in health.json (the first failing step of the repo this cycle), logged by
    failure_line: once per (repo, step, message), then "still failing" at most every 30 min; and counted in
    errors.log every cycle, with its severity, fix hint and link (prwatch.failure_advice). Acknowledged there, it
    stays so until the step works again (log_recoveries), however far apart the checks are."""
    text = prwatch.one_line(failure)
    before = HEALTH["previous"].get(repo["name"]) or {}
    entry = HEALTH["repos"][repo["name"]]
    if entry.get("ok", True):                          # the first failing step of this cycle is the one shown
        count = (before.get("failures") or 0) + 1 if before.get("step") == step else 1
        entry.update(ok=False, step=step, error=text, failures=count, kind=prwatch.failure_kind(text),
                     since=before.get("since") if before.get("step") == step else now())
    line = failure_line(HEALTH["failing"], HEALTH["was_failing"], f"{repo['name']} {step}", text, now())
    if dry_run:
        print(f"FAILED {repo['name']} {step}: {text}" + ("" if line else " (already logged)"))
        return
    if line:
        append("actions.log", line)
    detail = f"{repo['repo']} on {repo['host']}, step {step}:\n{failure}"
    if prwatch.network_failure(failure, repo["host"], repo["name"], detail=detail, state_dir=STATE, at=now()):
        return                                         # the host's one record, naming the repos that met it
    severity, hint, link = prwatch.failure_advice(text, repo["host"], f"https://{repo['host']}/{repo['repo']}")
    prwatch.report("watcher", severity, f"{repo['name']} {step} failed: {text}", fix_hint=hint, link=link,
                   detail=detail, state_dir=STATE, at=now(), repo=repo["name"], recovers=True)


def failure_line(failing, previous, key, text, at):
    """The actions.log line for one failing step this cycle, or None, and its record in `failing`.
    key: "api block"; previous: the "failing" records of the last cycle; at: now (a stamp)."""
    old = previous.get(key)
    if old and old.get("error") == text and old.get("since") and old.get("loggedAt"):
        record = dict(old, count=int(old.get("count") or 1) + 1)
        failing[key] = record
        if (prwatch.parse_stamp(at) - prwatch.parse_stamp(old["loggedAt"])).total_seconds() < REMIND_SECONDS:
            return None
        record["loggedAt"] = at
        return f"{key} still failing since {old['since'][11:16]} UTC: {text}"
    failing[key] = {"error": text, "since": at, "loggedAt": at, "count": 1}
    return f"{key} failed: {text}"


def log_recoveries():
    """After the last step of a cycle: one "recovered" line for each step that failed in the last cycle and
    worked in this one, and its record in errors.log marked recovered; then "works again" for each announced error
    that stayed fixed 10 min (prwatch.announce_recovered)."""
    for key, line in recovery_lines(HEALTH["was_failing"], HEALTH["failing"], RAN_OK):
        if dry_run:
            print(f"RECOVERED {line}")
            continue
        append("actions.log", line)
        # key: "<repo> <step>", or "background" (step 4: no repo)
        prwatch.recovered("watcher", f"{key} failed: {HEALTH['was_failing'][key].get('error')}", state_dir=STATE,
                          at=now(), repo=key.split(" ", 1)[0] if " " in key else None)
    if not dry_run:
        for host in reached_hosts(CONFIG.get("repos") or [], RAN_OK, HEALTH["failing"]):
            prwatch.network_recovered(host, STATE, at=now())
        prwatch.announce_recovered(STATE, at=now())


def reached_hosts(repos, ran_ok, failing):
    """The hosts a step reached this cycle (it ran fine) and none failed to reach (offline, down or rate limited)."""
    host_of = {repo["name"]: repo["host"] for repo in repos}
    reached = {host_of.get(key.split(" ", 1)[0]) for key in ran_ok}
    missed = {host_of.get(key.split(" ", 1)[0]) for key, record in failing.items()
              if prwatch.failure_kind(record.get("error") or "") in ("offline", "down", "rate")}
    return sorted(host for host in reached - missed if host)


def recovery_lines(previous, failing, ran_ok):
    """(step, line) for each step that failed in the last cycle and ran fine in this one. A step that did not
    run (the guard went off, the repo was dropped) is forgotten without a line."""
    return [(key, f"{key} recovered (failing since {old.get('since', '')[11:16]} UTC)")
            for key, old in sorted(previous.items()) if key not in failing and key in ran_ok]


def write_health(started, running=False):
    """health.json: the dashboard's chip and the installer's "first check OK" read it. running: written as the check
    goes, after each repo: its repos so far over the last check's, "checking" and the hosts given up on so far
    ("unreachable"), the last check's times kept; the dashboard knows a check runs and what it met."""
    previous = prwatch.read_health(CONFIG)
    unreachable = dict(prwatch.OUT_OF_REACH or {})
    if running:
        if dry_run:
            return
        so_far = dict(previous.get("repos") or {})
        for name, entry in HEALTH["repos"].items():
            so_far[name] = dict(entry, lastGoodAt=(HEALTH["previous"].get(name) or {}).get("lastGoodAt"))
        try:                                           # for the page only: it never stops the check
            write_json(prwatch.health_path(CONFIG), dict(previous, startedAt=started, repos=so_far, checking=True,
                                                         logins=HEALTH["logins"], unreachable=unreachable))
        except OSError:
            pass
        return
    good = all(entry.get("ok") for entry in HEALTH["repos"].values())
    finished = now()
    for name, entry in HEALTH["repos"].items():        # each repo's last good check: the Errors panel's Health
        entry["lastGoodAt"] = finished if entry.get("ok") else (HEALTH["previous"].get(name) or {}).get("lastGoodAt")
    data = {"startedAt": started, "finishedAt": finished, "repos": HEALTH["repos"], "logins": HEALTH["logins"],
            "failing": HEALTH["failing"], "lastGoodAt": finished if good else previous.get("lastGoodAt"),
            "badSince": None if good else (previous.get("badSince") or started), "unreachable": unreachable}
    if dry_run:
        print("HEALTH " + json.dumps({k: data[k] for k in ("lastGoodAt", "badSince")}) + " "
              + ", ".join(f"{name}: {'ok' if e.get('ok') else e.get('step') + ' failed'}"
                          for name, e in data["repos"].items()))
        return
    write_json(prwatch.health_path(CONFIG), data)


def load_unblocked():
    return prwatch.read_state(os.path.join(STATE, "unblocked.json"), state_dir=STATE)


def write_json(path, data):
    prwatch.write_json(path, data)


def pause_check():
    """True while paused. A timed pause that has run out is removed here, with one line in events.log."""
    flag = prwatch.pause_state(CONFIG, raw=True)
    if not flag:
        return False
    if prwatch.pause_state(CONFIG):
        if dry_run:
            print(f"SKIP paused since {flag['since']}" + (f" until {flag['until']}" if flag["until"] else ""))
        return True
    if dry_run:
        print(f"RESUME the pause until {flag['until']} has run out")
    else:
        prwatch.clear_paused(CONFIG)
        append("events.log", f"pr-watch resumed: the pause until {flag['until']} ran out")
    return False


def paused_meanwhile():
    """True when Pause was pressed while this cycle runs. A pause leaves the watcher loaded (updates go on), so it
    no longer ends a check that runs: the guard of each repo still to come and the start of a background pass are
    skipped instead (what waits stays queued until you resume)."""
    return bool(prwatch.pause_state(CONFIG) or prwatch.off_state(CONFIG))


def check_now():
    """True when Check now asked for a check (pr-watch-ctl.sh run leaves a flag for it)."""
    return os.path.exists(os.path.join(STATE, prwatch.CHECK_NOW_FILE))


def mark(name, stamp):
    """One of the watcher's marks in the state folder (.pr-watchd.last, .pr-watchd.done, ...): a stamp, written
    whole (the dashboard and the next start read it)."""
    path = os.path.join(STATE, name)
    with open(path + ".tmp", "w") as out:
        out.write(stamp + "\n")
    os.replace(path + ".tmp", path)


def main():
    global CONFIG, STATE
    CONFIG = prwatch.load()
    STATE = CONFIG["state_dir"]
    os.makedirs(STATE, exist_ok=True)
    if prwatch.off_state(CONFIG) and not dry_run:      # Shut down: no check, no review, no update until Power on
        return
    if not dry_run:                                    # launchd runs this: the watcher is loaded again
        prwatch.recovered("background job", "The watcher is not loaded", state_dir=STATE, prefix=True)
        prwatch.scripts_back(STATE)                    # and its scripts are there (again)
    asked = not dry_run and check_now()                # a dry run is by hand: it leaves Check now's flag alone
    if pause_check() or not (int(CONFIG["check_interval"]) or asked or dry_run) or slow_idle(asked):
        # Paused, a start in Manual that Check now did not ask for, or one outside the working hours between two
        # slow checks: step 3 alone. An update posts nothing on GitHub, and a copy left paused or in Manual would
        # stay on an old version for good.
        if not dry_run:
            mark(prwatch.ALONE_FILE, prwatch.clock().strftime(prwatch.STAMP))   # paused: again 5 min later
        check_for_update()
    elif quiet_only(asked):                            # no check due: a quiet wait ended, or the quick look is due
        if prwatch.quiet_due(CONFIG, prwatch.clock()):
            start_after_quiet()
        check_for_update()
    else:
        with open(os.path.join(STATE, ".pr-watchd.lock"), "w") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return                                 # a check runs: it takes Check now's flag at its end
            if not dry_run:
                try:
                    os.remove(os.path.join(STATE, prwatch.CHECK_NOW_FILE))   # taken: this start checks
                except FileNotFoundError:              # one that cannot be removed ends the start here: no loop
                    pass
            try:
                check_prs()
            finally:                                   # also after a failure: the next start is due an interval
                if not dry_run:                        # after this end, not at the next tick
                    mark(prwatch.DONE_FILE, prwatch.clock().strftime(prwatch.STAMP))
            check_for_update()
    if not dry_run and check_now() and not prwatch.pause_state(CONFIG):
        # Check now pressed during this start: launchd starts no second copy of a job that runs (in Manual the next
        # start is 5 min away), so it checks right after, as a new start (this one's per-check state is spent)
        sys.stdout.flush()
        sys.stderr.flush()
        os.execv(sys.executable, [sys.executable, os.path.abspath(__file__)])


def slow_idle(asked):
    """True for a start of the tick outside the working hours when no slow check is due (after_hours_interval
    after the last one; Off: none until the hours start), and Check now did not ask for one."""
    return os.environ.get("PR_WATCH_TICK") == "1" and not asked and not dry_run and prwatch.after_hours_idle(CONFIG)


def quiet_only(asked):
    """True for a start of the tick that is here only because a queued PR's quiet wait ended (prwatch.quiet_due):
    no check is due, and Check now did not ask for one."""
    if os.environ.get("PR_WATCH_TICK") != "1" or asked or dry_run:
        return False
    every = prwatch.check_every(CONFIG)
    return bool(every) and prwatch.recent(STATE, prwatch.DONE_FILE, every, prwatch.clock())


def start_after_quiet():
    """Step 4's start alone: a PR whose quiet wait just ended starts now when no pass runs, not at the next check.
    Nothing is checked on GitHub, so nothing leaves the line. A running check does it at its end instead."""
    mark(prwatch.QUIET_FILE, prwatch.clock().strftime(prwatch.STAMP))   # once per quiet end (quiet_due)
    with open(os.path.join(STATE, ".pr-watchd.lock"), "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
        try:
            background.start_now(CONFIG)
        except Exception as failure:                   # the next check tries again, and says it there
            prwatch.log_action(STATE, f"background start after the wait for the author failed: {prwatch.one_line(failure)}")


def check_prs():
    """Steps 1, 2 and 4 over every repo, then health.json."""
    started = now()
    if not dry_run:
        mark(".pr-watchd.last", started)
    last = prwatch.read_health(CONFIG)
    HEALTH["previous"] = last.get("repos") or {}
    HEALTH["was_failing"] = last.get("failing") or {}
    reported_file = os.path.join(STATE, ".reported.json")
    reported = prwatch.read_state(reported_file, state_dir=STATE)
    UNBLOCKED.update(load_unblocked())
    AUTO["today"] = prwatch.auto_today(CONFIG)
    AUTO["background"] = background.active(CONFIG)[0]
    blocking_off = os.path.exists(os.path.join(STATE, ".pr-watchd.no-block"))
    if blocking_off and dry_run:
        print("SKIP block in every repo (.pr-watchd.no-block)")
    prwatch.OUT_OF_REACH = {}                          # this check gives up on a host at its first network failure;
                                                       # the update step after it too (its failure joins the host's record)
    probe_hosts()
    write_health(started, running=True)
    for repo in CONFIG["repos"]:                       # one failing repo must not stop the others
        HEALTH["repos"][repo["name"]] = {"ok": True, "prs": None, "waiting": None, "error": None, "step": None,
                                         "failures": 0}
        try:
            reported[repo["name"]] = watch(repo, reported)
            RAN_OK.add(f"{repo['name']} watch")
        except Exception as failure:
            failed(repo, "watch", failure)
            # the menu bar keeps its last good count, as the dashboard keeps its cards
            HEALTH["repos"][repo["name"]]["waiting"] = (HEALTH["previous"].get(repo["name"]) or {}).get("waiting")
        if (repo["blocker"] or force_block) and not blocking_off and not paused_meanwhile():
            try:
                branch = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}", "--jq", "{b: .default_branch}")["b"]
                block(repo, branch)
                RAN_OK.add(f"{repo['name']} block")
            except Exception as failure:
                failed(repo, "block", failure)
        write_health(started, running=True)
    if not dry_run and not paused_meanwhile():
        tidy_once()
        prwatch.sweep_temp(STATE)                      # what a read stopped mid-write left
    run_background({name: lines for name, lines in reported.items() if f"{name} watch" in RAN_OK})
    log_recoveries()
    if CLEARED and not dry_run:
        with open(os.path.join(STATE, "unblocked.json.lock"), "w") as held_lock:
            fcntl.flock(held_lock, fcntl.LOCK_EX)      # the dashboard writes this file too
            held = load_unblocked()
            for key, head in CLEARED.items():
                if held.get(key) == head:
                    del held[key]
            write_json(os.path.join(STATE, "unblocked.json"), held)
    if not dry_run:
        write_json(reported_file, reported)
    write_health(started)


def run_background(current):
    """Step 4: the background review sessions (bin/background.py): this cycle's events queued (WAITS), each running
    pass checked against its time limit, finished windows closed after their time open for questions, and the next
    queued PR started when no pass runs. current: {repo name: its lines this cycle}, for the repos checked. Never
    stops the cycle: a failure is logged like a failing step ("background failed: ..."), in errors.log too, and
    marked recovered when step 4 works again (log_recoveries). What fails in a session background.py reports
    itself."""
    if dry_run:
        found = background.listing(CONFIG)
        print(f"BACKGROUND {'on' if found['active'] else 'off (' + found['why'] + ')'}: {len(found['sessions'])} "
              f"session(s), {len(found['queue'])} queued, {len(WAITS)} new; a dry run starts and stops none")
        return
    needs = {name: {int(line.split()[1]) for line in lines if re.match(r"PR \d+ ", line)}
             for name, lines in current.items()}
    try:
        said = []
        for repo, number, lines, why, line in WAITS:
            said += background.queue(CONFIG, repo, number, lines, why, event=line)
        for repo, number, head, lines in MINE:         # My PRs: one reviewed in private, pushed since
            settings, now_repo = prwatch.reread(CONFIG, repo)
            if now_repo:
                said += background.pushed_mine(settings, now_repo, number, head, lines)
        background.tell(CONFIG, said)                  # a wait for the author that starts or ends
        if paused_meanwhile():                         # no pass starts; the time keeper watches the running ones
            return
        said = background.tick(CONFIG, needs, fresh={(repo["name"], number) for repo, number, *_ in WAITS})
        RAN_OK.add("background")
    except Exception as failure:
        text = prwatch.one_line(failure)
        line = failure_line(HEALTH["failing"], HEALTH["was_failing"], "background", text, now())
        if line:
            append("actions.log", line)
        prwatch.report("watcher", "error", f"background failed: {text}", detail=traceback.format_exc(),
                       fix_hint="The review sessions are left as they are: none starts or stops until this works "
                                "again. It is tried again at the next check.", state_dir=STATE, at=now(), recovers=True)
        return
    background.tell(CONFIG, said)


def check_for_update():
    """Step 3: a look for a new release when one is due (the full look every update_check_interval, a failed one
    again after 30 min; between two, the quick look every few minutes, which runs the full look at once when the
    release list changed), then the announcement of a new release, also of one the dashboard found when it started.
    Never raises. Shut down meanwhile: none (off: no updates)."""
    if prwatch.off_state(CONFIG) and not dry_run:
        return
    try:
        quick = prwatch.release_look_due(CONFIG)
        if quick and not dry_run:
            mark(prwatch.LOOK_FILE, prwatch.clock().strftime(prwatch.STAMP))
        info = update.check(CONFIG, write=not dry_run) if update.due(CONFIG) else \
            quick and update.quick_check(CONFIG, write=not dry_run)
        if info:
            if dry_run:
                print(f"UPDATE checked: {info.get('version')}, newest release {info.get('newVersion')}, behind "
                      f"{info.get('behind')}, ahead {info.get('ahead')}, error {info.get('error')}")
        else:
            info = update.read_state(CONFIG)
            if dry_run:
                print("UPDATE not due (update_check_interval "
                      f"{CONFIG.get('update_check_interval')} s, last check {info.get('checkedAt')})")
            if not waiting(info):
                return
            info = update.status(CONFIG)               # the local part now: a pull by hand since then ends it
        if not waiting(info):
            return
        release = info["newVersion"]
        if CONFIG.get("auto_update") and info.get("autoTried") != release:
            automatic = run_auto_update()
            if automatic and automatic.get("action") in ("updated", "refused", "busy"):
                return                                 # update.py auto sent the one notification, or another
                                                       # install (Update on the dashboard) runs and says it
        if info.get("notified") != release and not prwatch.after_hours(CONFIG):   # else when the hours start
            line = f"pr-watch update available: {release}"
            if dry_run:
                print(f"EVENT {line}")
            else:
                append("events.log", line)
                update.remember(CONFIG, notified=release)
            notify(f"Update available: {release}", group="pr-watch-update",
                   subtitle="Open the dashboard to read what changed")
    except Exception as failure:                       # an update problem must never break the PR checks
        if dry_run:
            print(f"UPDATE failed: {failure}")
        else:
            prwatch.report("updates", "error", f"Update check failed: {failure}", detail=traceback.format_exc(),
                           fix_hint="It is tried again at the next update check.", state_dir=STATE)


def waiting(info):
    """True when a look found a release newer than this copy that is not announced yet: not notified, or (with
    auto_update) not tried by the automatic update, which then sends the one notification."""
    release = info.get("newVersion")
    return bool(info.get("behind") and release) and (
        info.get("notified") != release or (bool(CONFIG.get("auto_update")) and info.get("autoTried") != release))


def run_auto_update():
    """update.py auto in its own session: reloading this LaunchAgent (a changed plist) stops this process,
    not the update. Returns its answer, or None."""
    if dry_run:
        print("UPDATE auto: would run update.py auto (same safe path as the Update button)")
        return None
    err = ""
    try:
        child = subprocess.Popen([sys.executable, os.path.join(HERE, "update.py"), "auto"], stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, text=True, start_new_session=True)
        out, err = child.communicate(timeout=300)
        return json.loads(out.strip().splitlines()[-1])
    except Exception as failure:                       # never break the PR checks
        prwatch.report("updates", "error", f"Automatic update failed: {failure}", detail=err or traceback.format_exc(),
                       fix_hint="Use Update on the dashboard: it says what stands in the way.", state_dir=STATE)
        return None


if __name__ == "__main__":
    main()
