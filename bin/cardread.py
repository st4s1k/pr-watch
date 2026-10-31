#!/usr/bin/env python3
"""The cards' read of GitHub: what every PR card shows, read once per check by the watcher (bin/pr-watchd.py), each
repo right after its look, and written whole to <state_dir>/dashboard-cards.json. The dashboard draws that file (its
event stream says when it changed) and never reads GitHub for the cards: one reader, one moment of truth, the check's.

    cardread.py      reads every repo's cards now and writes them, as a check does (by hand, and the tests)

The file: {"fetchedAt": when the check wrote it, "repos": {name: one repo's cards}}. A repo that fails keeps its last
good cards, marked stale "as of" their read, with the error and when its reads began to fail (failedAt).
"""
import hashlib
import json
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cards.api import authors  # noqa: E402
from automerge import api as automerge  # noqa: E402  (the commits a person approved, for Merge)
from reviewask import api as reviewask  # noqa: E402  (the reviews a push can lose, for Ask again)
from mainred import api as mainred  # noqa: E402  (main's own CI: the Repos list's dot, main's notifications)
from myprs import api as myprs  # noqa: E402
from cards.api import minechecks  # noqa: E402
from cards.api import minecommits  # noqa: E402
import prwatch  # noqa: E402
import storystatus  # noqa: E402
import storywake  # noqa: E402
from core import checkstate, clock, github, reviewdecision  # noqa: E402
from reviews import api as passes  # noqa: E402  (the review passes: the six steps the lock names)

FILE = "dashboard-cards.json"
LIST_FIELDS = ("number,title,author,url,additions,deletions,headRefOid,isDraft,mergeable,reviewDecision,baseRefName,"
               "headRefName,statusCheckRollup,isCrossRepository,updatedAt,mergeStateStatus,latestReviews,"
               "reviews,reviewRequests")
CHECKS = "query($owner: String!, $name: String!) {\n  repository(owner: $owner, name: $name) {\n%s  }\n}"
PR_CHECKS = """    pr{n}: pullRequest(number: {n}) {{ commits(last: 1) {{ totalCount nodes {{ commit {{
      statusCheckRollup {{ contexts(first: 100) {{ nodes {{ __typename
        ... on CheckRun {{ name status conclusion detailsUrl startedAt completedAt isRequired(pullRequestNumber: {n})
                          checkSuite {{ workflowRun {{ workflow {{ name }} }} }} }}
        ... on StatusContext {{ context state description targetUrl createdAt isRequired(pullRequestNumber: {n}) }}
      }} }} }} }} }} }} }}
"""                                                     # one PR's part of CHECKS, under the alias pr<number>, with
                                                        # its commits' count (bin/cards/minecommits.py)
CHECKS_AT_ONCE = 10                                    # PRs per CHECKS query, not one each; GitHub stops one at ~10 s
REVIEWS_LINE, CHECKS_LINE = "# reviews ", "# checks "  # a look's lines with a PR's reviews, and its checks' part
STEP_NAMES = "|".join(name for name, _ in passes.REVIEW_STEPS)
MINUTES = r" · (?:\d+ min|under 1 min)"                 # how long the pass has run, on the lock's line of words
SKIPS = rf"(?: · (?:{STEP_NAMES}) skipped: .*)?"        # "· Ticket skipped: no ticket", each step it skips
LOCK_LINE = re.compile(rf"^\*\*Reviewing\*\* · step (\d+) of (\d+)(?: · (.*?))??(?:{MINUTES})?{SKIPS}[ \t]*$",
                       re.M)                            # "**Reviewing** · step 3 of 6 · reading the code · 4 min"
LOCK_STEP = re.compile(r"reviewing: step (\d+) of (\d+), (\w+)")   # an older version's heading, still on older PRs
LOCK_WORDS = re.compile(r"^(?:[#\s\U0001F7E1\U0001F7E2]*review(?:ing|ed):?|\*\*Review(?:ing|ed)\*\*(?: ·)?)\s*")
LOCK_END = re.compile(rf"(?: · [Ff]inished .*|(?:{MINUTES})?{SKIPS})$")   # a first line's time and skips: no detail
LOCK_UPDATED = re.compile(r"Updated (\d{1,2}):(\d{2}) UTC")
LOCK_WAITING = re.compile(r"\*\*Waiting for:\*\*\s*(.+)")
BAR = re.compile("^[\U0001F7E9\U0001F7E8⬜️\\s]+")
LOADED = {"key": None, "data": None}                   # the file as last read, by its path and stamp


def stamp(moment=None):
    return (moment or prwatch.clock()).strftime(prwatch.STAMP)


def gh(host, *args, timeout=60):
    return prwatch.gh(host, *args, timeout=timeout)


def path(config):
    return os.path.join(config["state_dir"], FILE)


def load(config):
    """The cards the last check wrote: {"fetchedAt", "repos": {name: cards}}; read again only when the file changed.
    A file the dashboard wrote before ({name: cards}) reads as that, with no time of its own."""
    where = path(config)
    try:
        found = os.stat(where)
        key = (where, found.st_mtime_ns, found.st_size)
    except OSError:
        return {"fetchedAt": None, "repos": {}}
    if LOADED["key"] != key:
        try:
            with open(where) as source:
                saved = json.load(source)
        except (OSError, ValueError):
            saved = {}
        saved = saved if isinstance(saved, dict) else {}
        if not isinstance(saved.get("repos"), dict):
            saved = {"fetchedAt": None, "repos": saved}
        saved["repos"] = {name: repo for name, repo in saved["repos"].items() if isinstance(repo, dict)}
        LOADED.update(key=key, data=saved)
    return LOADED["data"]


def write(config, data):
    """The cards' file, whole. One that cannot be written (a full disk) is one record, never a stopped check: the
    page keeps the last cards."""
    old = os.umask(0o077)                                 # PR titles of private repos: this user only
    try:
        prwatch.write_json(path(config), data)
        prwatch.recovered("watcher", "The cards were not written", state_dir=config["state_dir"], prefix=True)
    except OSError as failure:
        prwatch.report("watcher", "error", f"The cards were not written: {prwatch.one_line(failure)}",
                       fix_hint="The page shows the cards of the last check that wrote them. It is tried again at the "
                       "next check.", state_dir=config["state_dir"], recovers=True)
    finally:
        os.umask(old)


def reviews_of(repo, number, timeout=120):
    """A PR's reviews, as the look, a pass and the cards read them: one call, so its kept answer (core/ghreads.py) and
    the look's reading of it (looked()) serve them all."""
    return gh(repo["host"], "api", f"repos/{repo['repo']}/pulls/{number}/reviews?per_page=100", timeout=timeout) or []


def checks_of(repo, numbers):
    """{number: its part of the answer} for some PRs of a repo: the checks on its head as GitHub lists them under the
    PR (contexts(): check runs and commit statuses, each with whether GitHub requires it for that PR's merge) and its
    commits' count (minecommits.count()). One GraphQL query for all of them (CHECKS_AT_ONCE at most), not one per PR;
    the first 100 checks of a PR only: no PR has more."""
    owner, name = repo["repo"].split("/")
    query = CHECKS % "".join(PR_CHECKS.format(n=number) for number in numbers)
    found = gh(repo["host"], "api", "graphql", "-f", f"query={query}", "-f", f"owner={owner}", "-f", f"name={name}")
    prs = ((found or {}).get("data") or {}).get("repository") or {}
    return {number: prs.get(f"pr{number}") or {} for number in numbers}


def contexts(pr):
    """The checks of a PR as one part of CHECKS answers them: its head commit's statusCheckRollup contexts."""
    nodes = ((pr or {}).get("commits") or {}).get("nodes")
    rollup = (nodes or [{}])[0].get("commit", {}).get("statusCheckRollup") or {}
    return (rollup.get("contexts") or {}).get("nodes") or []


def ci_of(contexts):
    """The checks of a PR head (contexts() of its part of checks_of): "failing", one entry per failing check {name, required, url
    (its Details on GitHub), at}, required first; "state": red (a check GitHub requires fails: the author must fix it),
    running, amber (only checks it does not require fail), green or none; "running": how many still run;
    "runningChecks": each one that runs {name, required, url, since (its start)}, the oldest first, one not started
    last; "passed": how many
    passed. The repo's Stale main check is left out: it shows on its own (prwatch.stale_main_of)."""
    newest = {}                                           # a run again (a new event, a re-run) leaves the old one
    for item in contexts or []:                           # listed: the newest per workflow and name counts
        name = str(item.get("context") or item.get("name") or "").strip()
        if not name or name.lower() == prwatch.STALE_MAIN:
            continue
        workflow = (((item.get("checkSuite") or {}).get("workflowRun") or {}).get("workflow") or {}).get("name")
        started = item.get("startedAt") or item.get("createdAt") or ""
        if (workflow, name) in newest and newest[(workflow, name)][0] > started:
            continue
        newest[(workflow, name)] = (started, {
            "name": name, "state": checkstate.of(item), "required": bool(item.get("isRequired")),
            "url": item.get("detailsUrl") or item.get("targetUrl"), "since": started or None,
            "at": item.get("completedAt") or item.get("startedAt") or item.get("createdAt")})
    checks = [check for _, check in newest.values()]
    failing = sorted((dict(name=c["name"], required=c["required"], url=c["url"], at=c["at"])
                      for c in checks if c["state"] == "red"), key=lambda c: not c["required"])
    runs = sorted((dict(name=c["name"], required=c["required"], url=c["url"], since=c["since"])
                   for c in checks if c["state"] == "running"), key=lambda c: (not c["since"], c["since"] or ""))
    required = [c for c in failing if c["required"]]
    state = "none" if not checks else "red" if required else "running" if runs else "amber" if failing else "green"
    return {"state": state, "failing": failing, "running": len(runs), "runningChecks": runs,
            "passed": sum(c["state"] == "green" for c in checks), "redAt": required[0]["at"] if required else None}


def parse_lock(body):
    """What a "reviewing" lock body says: {step, of, name, detail, waiting, updated (HH:MM UTC or None)}. Its line of
    words ("**Reviewing** · step 3 of 6 · reading the code · 4 min", the stepper under it), and an older version's
    heading ("### 🟡 reviewing: step 3 of 6, Code", a bar and the detail under it, "Finished …") alike."""
    body = body or ""
    found = LOCK_LINE.search(body)
    old = None if found else LOCK_STEP.search(body)
    lines = [line.strip() for line in body.splitlines() if line.strip()]
    detail = ""
    if found:
        detail = (found.group(3) or "").strip()
    elif old:
        after = [line for line in lines[1:] if not line.startswith("|") and not line.startswith("#")]
        if after and BAR.match(after[0]):
            detail = BAR.sub("", after[0]).strip()
    elif lines:                                         # no step: "reviewing: starting.", a finished lock's line
        detail = LOCK_WORDS.sub("", LOCK_END.sub("", lines[0])).strip().rstrip(".")
    step = found or old
    number = int(step.group(1)) if step else None
    names = [name for name, _ in passes.REVIEW_STEPS]
    name = old.group(3) if old else names[number - 1] if number and number <= len(names) else None
    waiting = LOCK_WAITING.search(body)
    updated = LOCK_UPDATED.search(body)
    return {"step": number, "of": int(step.group(2)) if step else 6, "name": name, "detail": detail[:120],
            "waiting": waiting.group(1).strip()[:120] if waiting else None,
            "updated": f"{int(updated.group(1)):02d}:{updated.group(2)}" if updated else None}


def lock_time(review, parsed, before=None, now=None):
    """When the lock text last changed: its "Updated HH:MM UTC", when a check saw the text change (before: the same
    lock as the last check read it, with its text's sum and when a check saw that text change), or when it was posted,
    whichever is latest. Returns (that moment, the text's sum, when a check saw it change or None)."""
    now = now or prwatch.clock()
    moments = [prwatch.parse_stamp(review["submitted_at"])] if review.get("submitted_at") else []
    if parsed.get("updated"):
        hours, minutes = map(int, parsed["updated"].split(":"))
        moment = now.replace(hour=hours, minute=minutes, second=0, microsecond=0)
        if moment > now + timedelta(minutes=2):
            moment -= timedelta(days=1)
        moments.append(moment)
    body_sum = hashlib.sha1((review.get("body") or "").encode()).hexdigest()[:12]
    seen = None                                           # the first sight of a lock says nothing of when it changed
    if before and before.get("id") == review["id"] and before.get("bodySum"):
        seen = before.get("seenAt") if before["bodySum"] == body_sum else stamp(now)
    if seen:
        moments.append(prwatch.parse_stamp(seen))
    return (max(moments) if moments else now), body_sum, seen


def review_facts(repo, number, reviews, url="", before=None, now=None):
    """What the reviews of one PR mean for the card: lock, real change requests (yours too, also under a hold the old
    Stale-main guard left), the head of your approval GitHub counts ("myApproval"), when others approved
    ("approvedTimes"). before: the PR's lock as the last check read it."""
    counted = reviewdecision.decisive_of(reviews, repo["me"])[-1:]   # GitHub counts only your latest
    approved = [r["commit_id"] for r in counted if r["state"] == "APPROVED" and r.get("commit_id")]
    mine = [r for r in prwatch.by_time(reviews) if r["user"]["login"] == repo["me"] and r["state"] == "CHANGES_REQUESTED"]
    locks = [r for r in mine if prwatch.is_lock(r)]
    lock = None
    if locks:
        review = locks[-1]
        parsed = parse_lock(review.get("body"))
        changed, body_sum, seen = lock_time(review, parsed, before, now)
        lock = dict(parsed, id=review["id"], changedAt=stamp(changed), bodySum=body_sum, seenAt=seen,
                    url=f"{url}#pullrequestreview-{review['id']}" if url else None)
    # each reviewer's open change request: the latest verdict, the old guard's holds left out (one never hides your finding)
    changes = prwatch.by_time(f for f in (prwatch.open_finding(reviews, who) for who in {r["user"]["login"] for r in reviews}) if f)
    return {"liveLock": bool(locks), "lock": lock, "changesRequested": bool(changes),
            "changesBy": sorted(r["user"]["login"] for r in changes),
            "changesUrl": f"{url}#pullrequestreview-{changes[-1]['id']}" if changes and url else None,
            "changesAt": changes[-1].get("submitted_at") if changes else None, "myRequests": len(mine),
            "myApproval": approved[0][:7] if approved else None,
            "approvedTimes": [r["submitted_at"] for r in prwatch.by_time(reviews)
                              if r["state"] == "APPROVED" and r["user"]["login"] != repo["me"]]}


def reasons(lines):
    """{PR number (text): why it needs a review pass} from a look's lines ("PR 12 (40 lines): pushed a -> b")."""
    return {line.split()[1]: line.split("): ", 1)[1] for line in lines if line.startswith("PR ") and "): " in line}


def looked(began, lines):
    """(when the look began, {PR number: its reviews}, {PR number: its part of checks_of}) it read, from its lines with
    PR_WATCH_COUNT=1 ("# reviews 12 [...]", "# checks 12 {...}"): the cards' read of the same check takes them instead of
    asking GitHub again, and counts as read from the look's start."""
    found = ({}, {})
    for line in lines:
        for prefix, into in zip((REVIEWS_LINE, CHECKS_LINE), found):
            if line.startswith(prefix):
                number, data = line[len(prefix):].split(" ", 1)
                into[int(number)] = json.loads(data)
    return (began, *found)


def read_repo(repo, pool, why, before, state_dir, by_look=None):
    """One repo's cards; its GitHub calls go to the shared pool, side by side, so a read takes about its longest chain of
    calls (a pool task never waits for another). why: the look's reasons (reasons()); by_look: when the look began, the
    reviews and checks it read (looked()), not asked again, the read counting from the look's start (readFrom: a pass of
    this Mac that ended since wins over these cards); before: the repo's cards as the last check wrote them."""
    host = repo["host"]
    read_from, reviewed, looked_parts = by_look or (stamp(), {}, {})
    listing = pool.submit(prwatch.open_prs, host, repo["repo"], LIST_FIELDS, repo["name"], None, gh)
    branch = gh(host, "api", f"repos/{repo['repo']}", "--jq", "{b: .default_branch}")["b"]
    head = pool.submit(gh, host, "api", f"repos/{repo['repo']}/branches/{branch}", "--jq", "{sha: .commit.sha}")
    main_ci = pool.submit(mainred.main_ci, repo, branch, (before or {}).get("mainCi"), stamp(), gh)
    listed = sorted(listing.result()[0], key=lambda p: p["number"])
    heads = {pr["number"]: pr["headRefOid"] for pr in listed}   # checks the look read of an older head: read again
    looked_parts = {n: part for n, part in looked_parts.items() if part.get("headRefOid") == heads.get(n)}
    others = [pr for pr in listed if pr["author"]["login"] != repo["me"]]
    mine = [{"number": pr["number"], "title": pr["title"], "url": pr["url"], "head": pr["headRefOid"],
             "lines": pr["additions"] + pr["deletions"], "draft": pr["isDraft"], "base": pr["baseRefName"],
             "mergeable": pr.get("mergeable"), "staleMain": prwatch.stale_main_of(pr.get("statusCheckRollup")),
             "reviewDecision": pr.get("reviewDecision") or None, "fork": bool(pr.get("isCrossRepository")),
             "branch": pr.get("headRefName"), "updatedAt": pr.get("updatedAt"), "checksKey": minechecks.key(pr),
             "mergeState": pr.get("mergeStateStatus"), "missingChecks": myprs.missing_checks(pr, listed, prwatch.STALE_MAIN),
             "approvedAt": automerge.approvals(reviewdecision.latest(pr)),   # what a person approved: Merge's
             "reviewedBy": reviewask.reviewed(reviewdecision.latest(pr), repo["me"]),   # what a push can lose
             "requested": [one["login"] for one in pr.get("reviewRequests") or [] if one.get("login")]}
            for pr in listed if pr["author"]["login"] == repo["me"]]
    asked = {pr["number"]: pool.submit(reviews_of, repo, pr["number"], 60)
             for pr in others if pr["number"] not in reviewed}
    last = minechecks.kept((before or {}).get("mine"))  # your PRs' checks: read again only when they moved
    counted = minecommits.kept((before or {}).get("mine"))   # and their commits, only at a head not counted yet
    numbers = [number for number in [pr["number"] for pr in others] + list(dict.fromkeys(
        minechecks.wanted(mine, last) + minecommits.wanted(mine, counted))) if number not in looked_parts]
    checks = [pool.submit(checks_of, repo, numbers[at:at + CHECKS_AT_ONCE])
              for at in range(0, len(numbers), CHECKS_AT_ONCE)]
    names = {login: pool.submit(authors.name, state_dir, host, author)
             for login, author in {pr["author"]["login"]: pr["author"] for pr in others}.items()}
    main = head.result()["sha"]
    for pr in (before or {}).get("mine") or []:        # the compares the last check kept: asked again only after a
        myprs.keep_compare(repo["repo"], pr.get("head"), pr.get("compared"))   # push or a move of the base
    known = myprs.base_tips(listed, branch, main)      # the base's head: main's, or the PR whose branch it is
    lacks = {pr["number"]: pool.submit(myprs.lacks, prwatch.HOST, repo, pr["base"], known.get(pr["base"]), pr["head"])
             for pr in mine if myprs.compare_wanted(pr)}
    authors.remember(state_dir, repo["name"], others)
    locks = {pr.get("number"): pr.get("lock") for pr in (before or {}).get("prs") or []}
    parts = {**looked_parts, **{number: node for part in checks for number, node in part.result().items()}}
    ci = {number: ci_of(contexts(node)) for number, node in parts.items()}
    prs = []

    def reviews_for(number):
        return reviewed[number] if number in reviewed else asked[number].result()

    for pr in others:
        url = pr["url"]
        reviews = reviews_for(pr["number"])
        facts = review_facts(repo, pr["number"], reviews or [], url, locks.get(pr["number"]))
        prs.append(dict(facts, **{
            "number": pr["number"], "title": pr["title"], "author": pr["author"]["login"], "url": url,
            "authorName": names[pr["author"]["login"]].result(),
            "lines": pr["additions"] + pr["deletions"], "head": pr["headRefOid"][:7], "base": pr["baseRefName"],
            "draft": pr["isDraft"], "mergeable": pr["mergeable"], "reviewDecision": pr["reviewDecision"] or None,
            "ci": ci[pr["number"]], "staleMain": prwatch.stale_main_of(pr.get("statusCheckRollup")),
            "waitingForReview": why.get(str(pr["number"])), "defaultBranch": branch, "updatedAt": pr.get("updatedAt")}))
    for pr in mine:
        lacked = lacks[pr["number"]].result() if pr["number"] in lacks else {}
        pr["behindMain"] = myprs.behind_main(pr, branch, main, lacked.get("behind", 0), lacked.get("base"), lacked.get("pr"))
        pr["compared"] = myprs.compared(repo["repo"], pr["head"], lacked.get("tip"))
        pr["ci"] = minechecks.ci(pr, ci, last)
        pr["commits"] = minecommits.of(pr, parts, counted)
    return {"name": repo["name"], "repo": repo["repo"], "host": host, "url": f"https://{host}/{repo['repo']}/pulls",
            "branch": branch, "main": main[:7], "mainCi": main_ci.result(), "prs": prs, "mine": mine, "error": None,
            "stale": False, "readFrom": read_from, "fetchedAt": stamp()}


def empty(repo):
    """A repo with no cards: none read yet, or none ever read well."""
    return {"name": repo["name"], "repo": repo["repo"], "host": repo["host"], "branch": None, "main": None, "prs": [],
            "mine": [], "url": f"https://{repo['host']}/{repo['repo']}/pulls"}


def kept(old, repo, text, now):
    """A repo whose read failed: its last good cards, greyed "as of" their read, else none; failedAt: when its reads
    began to fail."""
    facts = {"error": text, "errorKind": prwatch.failure_kind(text), "stale": True, "host": repo["host"],
             "failedAt": clock.failing_since(old, now)}
    if old and old.get("fetchedAt"):
        return dict(old, asOf=old["fetchedAt"], **facts)
    return dict(empty(repo), asOf=None, **facts)


def read_one(repo, why, before, state_dir, by_look=None, calls=None):
    """One repo's cards (read_repo), its calls side by side, right after its look; calls: where each is logged."""
    with ThreadPoolExecutor(max_workers=12, initializer=github.record_into, initargs=(calls,)) as pool:
        return read_repo(repo, pool, why, before, state_dir, by_look)


def save(config, read, errors):
    """The cards of every repo, written whole: the ones read well this check (read: {repo name: cards}); the others
    keep their last good cards with what failed (errors: {repo name: text})."""
    before, now, cards = load(config)["repos"], stamp(), {}
    for repo in config["repos"]:
        name = repo["name"]
        if name in read:
            cards[name] = read[name]                      # a record the dashboard's own reads left: closed
            prwatch.recovered("dashboard", f"{name}: GitHub read failed", state_dir=config["state_dir"], repo=name,
                              prefix=True)
        else:
            cards[name] = kept(before.get(name), repo, errors.get(name) or "not read", now)
    write(config, {"fetchedAt": now, "repos": cards})
    try:
        storystatus.write(config, cards)               # the stories' sessions' status lines: no Claude turn
    except Exception as failure:
        print(f"status lines: {prwatch.one_line(failure, 200)}", file=sys.stderr)
    try:
        storywake.due(config, cards)                   # and the lines a story's session is woken for
    except Exception as failure:
        print(f"story wakes: {prwatch.one_line(failure, 200)}", file=sys.stderr)


def look(repo):
    """The look's lines for one repo, as the check gets them (watch-prs.py check, with the reviews it read)."""
    run = prwatch.outside([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "watch-prs.py"),
                           "check", repo["name"]], timeout=300, env=dict(os.environ, PR_WATCH_COUNT="1"))
    if run.returncode:
        raise RuntimeError(look_failure(run.stderr))
    return run.stdout.splitlines()


def look_failure(stderr):
    """What a look that failed met, in its own words: the last line of its traceback (what gh answered)."""
    return re.sub(r"^\w*(Error|Exception): ", "", (stderr.strip().splitlines() or ["watch-prs.py failed"])[-1])[:300]


def main():
    config = prwatch.load()
    before, read, errors = load(config)["repos"], {}, {}
    for repo in config["repos"]:
        try:
            began, lines = stamp(), look(repo)
            read[repo["name"]] = read_one(repo, reasons(lines), before.get(repo["name"]), config["state_dir"],
                                          looked(began, lines))
        except Exception as failure:
            errors[repo["name"]] = prwatch.one_line(failure, 200)
            print(f"{repo['name']}: {errors[repo['name']]}", file=sys.stderr)
    save(config, read, errors)
    print(f"cards read: {', '.join(read) or 'none'}")
    return 0 if not errors else 1


if __name__ == "__main__":
    sys.exit(main())
