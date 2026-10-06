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

Each cycle, for each repo, each open PR into the default branch that is not the reviewer's own ("me") nor a draft:

1. Watch. `watch-prs.py check <repo>` lists the PRs that need a review pass (new, pushed, answered, a
   comment of the reviewer's resolved by someone else; main moving on is not news). A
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
   08:00–19:00)". Then the cards' read (bin/cardread.py): what every PR card shows, read once and written whole to
   dashboard-cards.json; the dashboard draws that file and never reads GitHub for the cards.
2. The sweep after an update (.pr-watchd.tidied, once per round: prwatch.TIDY_ROUND): prwatch.tidy goes over every
   open PR of the watched repos, releases a hold the old Stale-main guard left standing (it left pr-watch: each repo
   has its own "Stale main" workflow now; never a real finding, never a hold on top of your own change request)
   and folds away what of pr-watch's own no longer holds.
   Each check asks gh who it is logged in as on each host (`gh api user`): when that is not the configured "me",
   each repo there fails its "login" step (a critical error: reviews would post under another name) and the sweep
   posts nothing there.

3. Updates. Every update_check_interval seconds (0 = never) it fetches this repo's upstream branch and its
   release tags (bin/update.py) and writes <state_dir>/update.json; the dashboard also looks once when it
   starts. Between two, every 5 min (prwatch.RELEASE_LOOK) and at the first start after the Mac wakes, a quick
   look asks GitHub for the release list with the ETag of the last answer (update.quick_check): unchanged is a
   304, tiny and not counted against the API limit (with a gh login); a changed list runs the full look at
   once. A release newer than this copy's, found by any, is announced once, at the next cycle: with auto_update,
   `update.py auto` installs it and sends the one notification (a refusal: "Update not installed"); one that cannot
   install now is not announced: while a review runs the Update button says why, and each start tries again; one
   whose DMG went after the look is no update until a look finds it whole. Without auto_update: one notification
   ("Update available: v1.2.0") and one line in events.log. A failing fetch is recorded (update.json, errors.log),
   tried again after 30 min at most, and never stops the PR checks. Manual stops the PR checks, never this step: a
   start Check now did not ask for runs step 3 alone. A pause an older version left counts as Manual.

Working hours ("working_hours", local time): outside them a start checks only after_hours_interval after the end
of the last check (Off: none until the hours start, whose first check comes at once), and runs step 3 alone between
two; Check now still checks. Such a check queues background reviews for the morning, and sends no notification:
only a critical error notifies then (prwatch.notify_by_rule); "Update available" waits for the hours.

4. Background reviews (bin/background.py), while automatic review is on with auto_review.background (the
   default) and tmux and Claude Code are installed: each "review: auto" event, and each one outside the working
   hours, queues its PR right after its repo's look (another decision takes it off the queue); the next starts then
   while its queue has a free worker (bin/startsoon.py), else at the end of the cycle, in a tmux session of its own,
   in the queue's order, as many side by side as its queue allows (auto_review.at_once), in its working hours; while
   its author works through your comments it waits (a wait that ends or a worker freed between checks: the tick).
   A pass over its time limit is stopped (and put back in line once), and a finished one's window closes after its
   time open for questions (between two cycles the time keeper, tmux session pr-watch-timer, does that).
   Your own PRs (My PRs): one never reviewed in private (bin/selfreview.py), or reviewed before and pushed (or its
   title or description edited) since, goes in line for a private review, once per head (and per edit), decided as an
   event (bin/mineevent.py; an edit alone gets a short pass on the text), once your pushes stop
   (quiet_minutes with no new push, or 3 x quiet_minutes after the first); nothing of it goes to GitHub.

Notifications: terminal-notifier when installed (a click opens the PR), else osascript (prwatch.notify).

Flags in <state_dir>, toggled by pr-watch-ctl.sh: .pr-watchd.no-notify (no notifications; events are still logged),
.pr-watchd.off (Shut down; set while a cycle runs, it skips the sweep and the start of a background pass),
.pr-watchd.check-now (Check now asked for a check; the start that checks takes it once it holds the lock. One
pressed during a start, a check or the update step alone, has that start check again right after: launchd starts
no second copy of a job that runs; in Manual only such a start checks PRs).
Each cycle writes its start time to .pr-watchd.last, holds .pr-watchd.lock while it checks, writes its end to
.pr-watchd.done (also after a failure: the next check is due check_interval after it), and health.json: startedAt,
finishedAt, lastGoodAt (the last cycle in which every GitHub call worked), badSince, per repo ok / open PRs / the
numbers of the PRs waiting for a review pass (a repo that failed keeps the last good list) / error / failures in a
row / its own lastGoodAt, and "failing": each step that fails now ("api watch") with its message and since when;
"unreachable": the hosts this check gave up on. It is also written after each repo, with "checking": true (the last
check's end kept): the page knows a check runs and what it met.
A check gives up on a host at once: its first call to each host (who gh is logged in as) waits 10 s at most, and
once a call cannot reach a host (a timeout, a refused connection, DNS), every later call to it in the same check,
the update step's too, fails at once with that error (core.github.OUT_OF_REACH). The next check tries again.
A start that runs step 3 alone writes .pr-watchd.update-step. A failing step: one actions.log line and one
errors.log record (failed(), failure_line(), log_recoveries()); none after an update swapped the code (codeswap).
Each change on GitHub is one line in actions.log ("api PR 77: released from the update (…): 9").
"""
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
import cardread  # noqa: E402
import codeswap  # noqa: E402
import mineevent  # noqa: E402
import runlocks  # noqa: E402
import startsoon  # noqa: E402
import update  # noqa: E402

dry_run = os.environ.get("DRY_RUN") == "1"
CONFIG = {}
STATE = "."
AUTO = {"today": 0, "background": False}               # automatic reviews today, counted as this cycle decides;
                                                       # background: the watcher starts the sessions (tmux)
WAITS = []                                             # (repo, pr, lines, "auto"|"hours"|None, line) for step 4
QUEUED = []                                            # the ones queued right after their repo's look (startsoon)
MINE = []                                              # (repo, pr, head, lines, text): your own PRs, for step 4
REBASE = {}                                            # repo name -> (repo, [your own PRs]): Auto-rebase (bin/rebase.py)
CONFLICTS = {}                                         # repo name -> (repo, [open PRs]): the conflict check (bin/conflicts.py)
CARDS = {}                                             # repo name -> its cards read this check (bin/cardread.py)
FULL_LIST = set()                                      # repos whose PR list came back full: older PRs may be missing
LOGINS = {}                                            # host -> (login or None, error or None), once per cycle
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
    """Outside the working hours none: only a critical error notifies then (prwatch.notify_by_rule)."""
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
    """Reports each new line of `watch-prs.py check <repo>` once. Returns its current lines and what it read (looked)."""
    prwatch.reach(repo["host"])                        # out of reach earlier in this check: at once, no wait
    began = cardread.stamp()
    run = prwatch.outside([sys.executable, os.path.join(HERE, "watch-prs.py"), "check", repo["name"]],
                          timeout=REPO_SECONDS, env=dict(os.environ, PR_WATCH_COUNT="1", PR_WATCH_GIVE_UP="1"))
    if run.returncode == 124:                          # stuck: this repo fails, the next ones are still checked
        raise RuntimeError(f"reading {repo['name']} took over {round(REPO_SECONDS / 60)} min: stopped, "
                           "tried again at the next check")
    if run.returncode != 0:                            # the last line of its traceback says what gh answered
        text = cardread.look_failure(run.stderr)
        prwatch.give_up(repo["host"], text)            # its own calls gave up on the host: the other repos' too
        raise RuntimeError(text)
    current, listed = [], None
    for line in run.stdout.splitlines():
        if line.startswith("# listed "):                # a full PR list: older open PRs may be missing from it
            listed = {int(number) for number in line.split()[2:]}
            FULL_LIST.add(repo["name"])
        elif line.startswith("# open "):
            HEALTH["repos"][repo["name"]]["prs"] = int(line.split()[-1])
        elif line.startswith("# mine "):                 # your own PR: reviewed in private, again after a push
            number, head, size, *more = line.split()[2:]
            if AUTO["background"]:
                MINE.append((repo, int(number), head, int(size), more[3] if len(more) >= 4 else None))
            CONFLICTS.setdefault(repo["name"], (repo, []))[1].append(
                {"number": int(number), "head": head, "lines": int(size), "base": more[0] if more else None,
                 "author": repo["me"], "mine": True})
            if len(more) >= 3:                         # base, branch, same|fork
                REBASE.setdefault(repo["name"], (repo, []))[1].append(
                    {"number": int(number), "head": head, "base": more[0], "branch": more[1] if more[1] != "-" else None,
                     "cross": more[2] == "fork"})
        elif line.startswith("# other "):                # someone else's open PR: the conflict check
            number, head, size, base, author, *draft = line.split()[2:8]
            CONFLICTS.setdefault(repo["name"], (repo, []))[1].append(
                {"number": int(number), "head": head, "lines": int(size), "base": base, "author": author,
                 "draft": draft == ["draft"]})
        elif line.startswith("# unreachable "):          # a PR's read gave up on the host: the other repos give up
            host, error = line.split(" ", 3)[2:]
            prwatch.give_up(host, error)
        elif line.strip() and not line.startswith(cardread.REVIEWS_LINE):   # a PR's reviews: for the cards' read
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
    if listed is not None:                             # a PR a full list left out keeps its lines: not news again
        left_out = [line for line in reported.get(repo["name"], [])   # once it is back in the list
                    if line.startswith("PR ") and int(line.split()[1]) not in listed and line not in current]
        current += left_out
    return current, cardread.looked(began, run.stdout.splitlines())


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
    retries inside it). A host it cannot reach is given up on for the rest of the check (github.OUT_OF_REACH): its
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


def tidy_once():
    """The sweep after an update (prwatch.tidy): once per round (prwatch.TIDY_ROUND) over the repos watched when the
    round began, each while it was read this cycle and gh posts as "me". A repo with a failing PR is swept again at
    the next cycle."""
    done = read_json(".pr-watchd.tidied")
    if done.get("round") != prwatch.TIDY_ROUND:
        done = {"round": prwatch.TIDY_ROUND, "left": [repo["name"] for repo in CONFIG["repos"]]}
        for name in prwatch.GUARD_FILES:               # what the old Stale-main guard kept in the state folder
            try:
                os.remove(os.path.join(STATE, name))
            except OSError:
                pass
        for repo in CONFIG["repos"]:                   # its step and its records: closed, they never run again
            prwatch.recovered("watcher", f"{repo['name']} block failed", state_dir=STATE, repo=repo["name"], prefix=True)
            prwatch.recovered(prwatch.GUARD, "", state_dir=STATE, repo=repo["name"], prefix=True)
    for repo in CONFIG["repos"]:
        if repo["name"] not in done["left"] or f"{repo['name']} watch" not in RAN_OK or login_problem(repo):
            continue
        try:
            lines, failures, _ = prwatch.tidy(repo, STATE, checked=True)
        except Exception as failure:
            prwatch.report(prwatch.GUARD, "warning", f"{repo['name']}: the old Stale-main guard's messages not "
                                                     f"released or folded away: "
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


def failed(repo, step, failure):
    """A failing step: shown in health.json (the first failing step of the repo this cycle), logged by
    failure_line: once per (repo, step, message), then "still failing" at most every 30 min; and counted in
    errors.log every cycle, with its severity, fix hint and link (prwatch.failure_advice). Acknowledged there, it
    stays so until the step works again (log_recoveries), however far apart the checks are."""
    codeswap.end_if_swapped()                          # a module an update took away under this check: no failure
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
    key: "api watch"; previous: the "failing" records of the last cycle; at: now (a stamp)."""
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
    worked in this one; every open record in errors.log of a step that worked in this one marked recovered, whatever
    its message (it may have failed in two ways, or two cycles ago); then "works again" for each announced error
    that stayed fixed 10 min (the host's check point: the errors feature)."""
    for key, line in recovery_lines(HEALTH["was_failing"], HEALTH["failing"], RAN_OK):
        if dry_run:
            print(f"RECOVERED {line}")
            continue
        append("actions.log", line)
    if not dry_run:
        close_records(RAN_OK - set(HEALTH["failing"]))
        for host in reached_hosts(CONFIG.get("repos") or [], RAN_OK, HEALTH["failing"]):
            prwatch.network_recovered(host, STATE, at=now())
        prwatch.HOST.fire("check", CONFIG, STATE, now())   # the features' turn after a check (ARCHITECTURE.md)


def close_records(worked):
    """The open records of the steps that worked (keys "<repo> <step>", or "background": no repo) are marked
    recovered: every "<key> failed: …", by its start. errors.log is read once; only a step with one open is written."""
    open_keys = [record.get("key") or "" for record in prwatch.read_errors(STATE) if not record.get("recoveredAt")]
    for key in sorted(worked):
        repo = key.split(" ", 1)[0] if " " in key else None
        start = f"{key} failed:"
        if any(found.startswith(prwatch.error_key("watcher", start, repo)) for found in open_keys):
            prwatch.recovered("watcher", start, state_dir=STATE, at=now(), repo=repo, prefix=True)


def reached_hosts(repos, ran_ok, failing):
    """The hosts a step reached this cycle (it ran fine) and none failed to reach (offline, down or rate limited)."""
    host_of = {repo["name"]: repo["host"] for repo in repos}
    reached = {host_of.get(key.split(" ", 1)[0]) for key in ran_ok}
    missed = {host_of.get(key.split(" ", 1)[0]) for key, record in failing.items()
              if prwatch.failure_kind(record.get("error") or "") in ("offline", "down", "rate")}
    return sorted(host for host in reached - missed if host)


def recovery_lines(previous, failing, ran_ok):
    """(step, line) for each step that failed in the last cycle and ran fine in this one. A step that did not
    run (the repo was dropped) is forgotten without a line."""
    return [(key, f"{key} recovered (failing since {old.get('since', '')[11:16]} UTC)")
            for key, old in sorted(previous.items()) if key not in failing and key in ran_ok]


def write_health(started, running=False):
    """health.json: the dashboard's chip and the installer's "first check OK" read it. running: written as the check
    goes, after each repo: its repos so far over the last check's, "checking" and the hosts given up on so far
    ("unreachable"), the last check's times kept; the dashboard knows a check runs and what it met."""
    previous = prwatch.read_health(CONFIG)
    unreachable = dict(prwatch.github.OUT_OF_REACH or {})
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


def write_json(path, data):
    prwatch.write_json(path, data)


def off_meanwhile():
    """True when Shut down was pressed while this cycle runs: the sweep and the start of a background pass are
    skipped (what waits stays queued until Power on)."""
    return bool(prwatch.off_state(CONFIG))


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
    if not (prwatch.check_interval_now(CONFIG) or asked or dry_run) or slow_idle(asked):
        # A start in Manual that Check now did not ask for, or one outside the working hours between two slow
        # checks: step 3 alone. An update posts nothing on GitHub, and a copy left in Manual would stay on an old
        # version for good.
        if not dry_run:
            mark(prwatch.ALONE_FILE, prwatch.clock().strftime(prwatch.STAMP))   # after hours: again 5 min later
    elif quiet_only(asked):                            # no check due: a start alone, or the quick look is due
        if startsoon.due(CONFIG, prwatch.clock()):
            start_between_checks()
    else:
        with runlocks.held(STATE, runlocks.CHECK) as mine:
            if not mine:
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
    check_for_update()                                 # the check's lock let go: an update it starts swaps the code
    if not dry_run and check_now():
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
    """True for a start of the tick that is here only because a queued PR's quiet wait ended or a worker came free
    (startsoon.due): no check is due, and Check now did not ask for one."""
    if os.environ.get("PR_WATCH_TICK") != "1" or asked or dry_run:
        return False
    every = prwatch.check_every(CONFIG)
    return bool(every) and prwatch.recent(STATE, prwatch.DONE_FILE, every, prwatch.clock())


def start_between_checks():
    """Step 4's start alone: a PR whose quiet wait just ended, or the next for a worker that came free, starts now
    while its queue has a free slot. Nothing is checked on GitHub, so nothing leaves the line; a running check does it."""
    mark(prwatch.QUIET_FILE, prwatch.clock().strftime(prwatch.STAMP))   # once per end (startsoon.due)
    with runlocks.held(STATE, runlocks.CHECK) as mine:
        if not mine:
            return
        try:
            background.start_now(CONFIG)
        except Exception as failure:                   # the next check tries again, and says it there
            codeswap.end_if_swapped()
            prwatch.log_action(STATE, f"background start between two checks failed: {prwatch.one_line(failure)}")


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
    AUTO["today"] = prwatch.auto_today(CONFIG)
    AUTO["background"] = background.active(CONFIG)[0]
    prwatch.github.OUT_OF_REACH = {}                   # this check gives up on a host at its first network failure;
                                                       # the update step after it too (its failure joins the host's record)
    probe_hosts()
    write_health(started, running=True)
    for repo in CONFIG["repos"]:                       # one failing repo must not stop the others
        HEALTH["repos"][repo["name"]] = {"ok": True, "prs": None, "waiting": None, "error": None, "step": None,
                                         "failures": 0}
        try:
            reported[repo["name"]], looked = watch(repo, reported)
            RAN_OK.add(f"{repo['name']} watch")
            read_cards(repo, reported[repo["name"]], looked)
            QUEUED.extend([] if dry_run else startsoon.after_look(CONFIG, repo, reported[repo["name"]], WAITS))
            if not dry_run:                            # at once: a check that ends early (codeswap) announced them
                write_json(reported_file, reported)
        except Exception as failure:
            failed(repo, "watch", failure)
            # the menu bar keeps its last good count, as the dashboard keeps its cards
            HEALTH["repos"][repo["name"]]["waiting"] = (HEALTH["previous"].get(repo["name"]) or {}).get("waiting")
        try:                                           # gh posts as "me" there: else nothing may be posted
            login, error = look_up_login(repo["host"])   # asked once per check, at its start (probe_hosts)
            if error:
                raise RuntimeError(error)              # the host's own error: one record with the other steps'
            problem = login_problem(repo)
            if problem:
                raise RuntimeError(problem)
            RAN_OK.add(f"{repo['name']} login")
        except Exception as failure:
            failed(repo, "login", failure)
        write_health(started, running=True)
    if not dry_run:                                    # whole, once every repo was read: the page draws them
        cardread.save(CONFIG, CARDS, {name: entry.get("error") for name, entry in HEALTH["repos"].items()})
    if not dry_run and not off_meanwhile():
        tidy_once()
        prwatch.sweep_temp(STATE)                      # what a read stopped mid-write left
    run_conflicts()
    run_background({name: lines for name, lines in reported.items() if f"{name} watch" in RAN_OK})
    run_rebases()
    log_recoveries()
    write_health(started)


def read_cards(repo, lines, looked):
    """Step 1's cards (bin/cardread.py), right after the repo's look, with what it read: the page draws this check's."""
    if not dry_run:
        try:
            before = cardread.load(CONFIG)["repos"].get(repo["name"])
            CARDS[repo["name"]] = cardread.read_one(repo, cardread.reasons(lines), before, STATE, looked)
            RAN_OK.add(f"{repo['name']} cards")
        except Exception as failure:                   # the repo's last good cards stay, greyed "as of"
            failed(repo, "cards", failure)


def run_background(current):
    """Step 4: the background review sessions (bin/background.py): this cycle's events queued (WAITS), each running
    pass checked against its time limit, finished windows closed after their time open for questions, and the next
    queued PRs started while their queue has free slots. current: {repo name: its lines this cycle}, for the repos checked. Never
    stops the cycle: a failure is logged like a failing step ("background failed: ..."), in errors.log too, and
    marked recovered when step 4 works again (log_recoveries). What fails in a session background.py reports
    itself."""
    if dry_run:
        found = background.listing(CONFIG)
        print(f"BACKGROUND {'on' if found['active'] else 'off (' + found['why'] + ')'}: {len(found['sessions'])} "
              f"session(s), {len(found['queue'])} queued, {len(WAITS)} new; a dry run starts and stops none")
        return
    needs = {name: startsoon.needs_of(lines) for name, lines in current.items()}
    try:                                               # what the repos' looks did not queue already
        said = startsoon.queue_events(CONFIG, [wait for wait in WAITS if wait not in QUEUED])
        for repo, number, head, lines, text in MINE:   # My PRs: one never reviewed in private, or pushed or its
            settings, now_repo = prwatch.reread(CONFIG, repo)   # description edited since
            said += mineevent.seen(settings, now_repo, number, head, lines, text) if now_repo else []
        background.tell(CONFIG, said)                  # a wait for the author that starts or ends
        if off_meanwhile():                         # no pass starts; the time keeper watches the running ones
            return
        said = background.tick(CONFIG, needs, fresh={(repo["name"], number) for repo, number, *_ in WAITS})
        RAN_OK.add("background")
    except Exception as failure:
        codeswap.end_if_swapped()
        text = prwatch.one_line(failure)
        line = failure_line(HEALTH["failing"], HEALTH["was_failing"], "background", text, now())
        if line:
            append("actions.log", line)
        prwatch.report("watcher", "error", f"background failed: {text}", detail=traceback.format_exc(),
                       fix_hint="The review sessions are left as they are: none starts or stops until this works "
                                "again. It is tried again at the next check.", state_dir=STATE, at=now(), recovers=True)
        return
    background.tell(CONFIG, said)


def run_conflicts():
    """The conflict check (bin/conflicts.py), after the check's reads and before the review starts: each open PR on
    main trial-merged into main in pr-watch's own clone, in code; a new conflict is one event line and, decided as an
    event, a conflict pass in line. A suggestion comment is deleted only where gh posts as you. Not shut down. Never
    stops the cycle: a failure is one error record."""
    if dry_run or off_meanwhile():
        return
    import conflicts                                   # loaded only by this step
    settings = prwatch.reread(CONFIG)

    def queue(repo, number, lines, why, conflict, private):
        if AUTO["background"] or not why:
            said = background.queue(settings, repo, number, lines, why, private=private, conflict=conflict)
            background.tell(CONFIG, said)

    for repo in CONFIG["repos"]:
        name = repo["name"]
        if f"{name} watch" not in RAN_OK:
            continue
        prs = CONFLICTS.get(name, (repo, []))[1]
        repo = prwatch.reread(CONFIG, repo)[1] or repo   # its Auto review and rules as they are now
        try:
            for line in conflicts.look(settings, repo, prs, AUTO["background"], posts=f"{name} login" in RAN_OK,
                                       forget=name not in FULL_LIST, queue=queue, log=lambda text: append("events.log", text)):
                prwatch.log_action(STATE, line)
            prwatch.recovered(conflicts.SOURCE, f"{name}: conflict check failed", state_dir=STATE, repo=name)
        except Exception as failure:                   # one record while it goes on, closed once it works again
            codeswap.end_if_swapped()
            prwatch.report(conflicts.SOURCE, "warning", f"{name}: conflict check failed",
                           detail=f"{prwatch.one_line(failure)}\n{traceback.format_exc()}", fix_hint="Nothing was "
                           "posted; reviews go on. It is tried again at the next check.", state_dir=STATE, at=now(),
                           repo=name, recovers=True)


def run_rebases():
    """Step 5: Auto-rebase (bin/rebase.py), after the check's reads and the review starts: each PR of yours behind
    main is rebased and pushed, one at a time, never one a private review runs on now. Only while Auto-rebase is on
    (as config.json says now), inside the working hours (automatic work), not shut down (also
    checked before each PR), and where gh posts as you. Never stops the cycle: a failure is one error record."""
    if dry_run or off_meanwhile():
        return
    settings = prwatch.reread(CONFIG)
    import rebase                                      # loaded only by this step
    if not rebase.on(settings) or not prwatch.working_hours(settings, prwatch.clock().astimezone())["active"]:
        return
    sessions = background.listing(CONFIG)["sessions"]
    watched = {entry["name"] for entry in settings["repos"]}   # as now: a repo taken out meanwhile is left alone
    for repo in CONFIG["repos"]:                       # each repo read in full: its PRs no longer open are forgotten
        name, mine = repo["name"], REBASE.get(repo["name"], (repo, []))[1]
        if {f"{name} watch", f"{name} login"} - RAN_OK or name not in watched:   # gh posts as someone else: no push
            continue
        try:
            rebase.run_repo(settings, repo, mine, rebase.busy(sessions, name), stop=off_meanwhile,
                            forget=name not in FULL_LIST)
        except Exception as failure:
            codeswap.end_if_swapped()
            prwatch.report(rebase.SOURCE, "error", f"{name}: auto-rebase failed: {prwatch.one_line(failure)}",
                           detail=traceback.format_exc(), fix_hint="Nothing was pushed. It is tried again at the next "
                           "check.", state_dir=STATE, at=now(), repo=name)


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
        if CONFIG.get("auto_update"):                  # update.py auto sends the one notification, or says on the
            run_auto_update()                          # Update button why not now (tried again at the next look)
            return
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
        codeswap.end_if_swapped()
        if dry_run:
            print(f"UPDATE failed: {failure}")
        else:
            prwatch.report("updates", "error", f"Update check failed: {failure}", detail=traceback.format_exc(),
                           fix_hint="It is tried again at the next update check.", state_dir=STATE)


def waiting(info):
    """True when a look found a release newer than this copy that is not done with yet: with auto_update, not
    tried by the automatic update (one that waits is tried at each look); without, not notified."""
    release = info.get("newVersion")
    return bool(info.get("behind") and release) and \
        info.get("autoTried" if CONFIG.get("auto_update") else "notified") != release


def run_auto_update():
    """update.py auto in its own session: reloading this LaunchAgent (a changed plist) stops this process,
    not the update. It says how it went itself (a notification, update.json, errors.log)."""
    if dry_run:
        print("UPDATE auto: would run update.py auto (same safe path as the Update button)")
        return
    err = ""
    try:
        child = subprocess.Popen([sys.executable, os.path.join(HERE, "update.py"), "auto"], stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, text=True, start_new_session=True)
        out, err = child.communicate(timeout=300)
        json.loads(out.strip().splitlines()[-1])        # its answer; none when it broke
    except Exception as failure:                       # never break the PR checks
        prwatch.report("updates", "error", f"Automatic update failed: {failure}", detail=err or traceback.format_exc(),
                       fix_hint="Use Update on the dashboard: it says what stands in the way.", state_dir=STATE)


if __name__ == "__main__":
    codeswap.run(main, lambda line: print(line) if dry_run else prwatch.log_action(STATE, line))
