"""The pulse page's words (the dashboard at #pulse, dashboard/ui/pulse/): what moved since your last visit, today's
moves, one line per repo and the PRs waiting longest. Every word is written here; the page only lays them out. From
the log's summary (logfile.summary), the page's cards (each repo's PRs with their turn and activeAt, main's CI), your
PRs and the clock. A row's link names the card a click opens: {repo, pr, mine}, pr None for a repo's tab. A line's
parts are a list ("4 open", "1 red"): the page puts the dots between them and never breaks one."""
import sys
from datetime import datetime, timezone

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402

# each kind of move, in the top line's order: its word there, its row's icon and colour, what its row says, and its
# grey note when it names no person (a PR goes red only on a required check)
KINDS = {
    "new": {"word": "new", "icon": "plus", "tone": "", "says": "{ref}: new PR"},
    "pushed": {"word": "pushed", "icon": "commit", "tone": "", "says": "{ref}: new push"},
    "reviewed": {"word": "reviewed", "icon": "comment", "tone": "", "says": "{ref} reviewed"},
    "approved": {"word": "approved", "icon": "check", "tone": "ok", "says": "{ref} approved"},
    "merged": {"word": "merged", "icon": "merge", "tone": "mg", "says": "{ref} merged"},
    "closed": {"word": "closed", "icon": "cross", "tone": "", "says": "{ref} closed"},
    "red": {"word": "went red", "icon": "cross", "tone": "red", "says": "{ref}: {check} failed", "note": "required"},
    "green": {"word": "green again", "icon": "check", "tone": "ok", "says": "{ref}: checks green again"},
    "main-red": {"word": "main went red", "icon": "cross", "tone": "red", "says": "{repo} main: {check} failed"},
    "main-green": {"word": "main green again", "icon": "check", "tone": "ok", "says": "{repo} main green again"},
}
MAIN = {                                               # main's CI on a repo's line (bin/mainci.py's states)
    "green": ("main green", "ok"),
    "red": ("main red", "red"),
    "running": ("main running", ""),
    "none": ("no CI on main", ""),
    "unknown": ("main not read yet", ""),
}
TURNS = {"me": "your turn", "ready": "ready for your approval", "author": "author's turn"}   # the bands that wait
WAITING = 3                                            # the PRs waiting longest that the page lists


def moment(text):
    """A card's time (GitHub's or a stamp, maybe with a fraction or an offset) in UTC; None when it is not one."""
    try:
        found = datetime.fromisoformat(str(text).replace("Z", "+00:00"))
    except ValueError:
        return None
    return found.astimezone(timezone.utc) if found.tzinfo else None


def told(text, now):
    """A time as every page says it ("14:02", "yesterday 14:02"); "" when it is not one."""
    at = moment(text)
    return clock.when(at.strftime(clock.STAMP), now) if at else ""


def age(at, now):
    return clock.span((now - moment(at)).total_seconds())


def row(line, me, names, now, newest=False):
    """One move as a row: "orders #312 approved", "by you", "17:31" (the newest: "17:31 · 20 min ago")."""
    kind = KINDS[line["kind"]]
    ref = f"{line['repo']} #{line['pr']}"
    who = line.get("who")
    said = kind["says"].format(ref=ref, repo=line["repo"], check=line.get("check") or "a check")
    when = told(line["at"], now) + (f" · {age(line['at'], now)} ago" if newest else "")
    by = "" if not who else "by you" if who == me.get(line["repo"]) else "by " + names.get(who, who)
    return {"kind": line["kind"], "icon": kind["icon"], "tone": kind["tone"], "what": said,
            "who": by or kind.get("note", ""), "when": when, "at": line["at"],
            "link": {"repo": line["repo"], "pr": line.get("pr"), "mine": bool(line.get("mine"))}}


def words(today, counts, since):
    """The top line's words, "3 new", in KINDS' order, each with its moves since `since`: their places in `today`."""
    return [{"kind": kind, "text": f"{counts[kind]} {spec['word']}", "tone": "red" if spec["tone"] == "red" else "",
             "moves": [at for at, line in enumerate(today) if line["kind"] == kind and line["at"] >= since]}
            for kind, spec in KINDS.items() if counts.get(kind)]


def repo_line(repo, mine, now):
    """"main green · 2 open · oldest 4 h"; a red PR takes the oldest's place: "main red since 14:02 · 4 open ·
    1 red". Your PRs count with the others."""
    prs = list(repo.get("prs") or []) + [pr for pr in mine if pr.get("repo") == repo["name"]]
    main = repo.get("mainCi") or {}
    text, tone = MAIN.get(main.get("state"), MAIN["unknown"])
    if main.get("state") == "red" and main.get("redSince"):
        text += " since " + told(main["redSince"], now)
    rest = [f"{len(prs)} open" if prs else "nothing open"]
    red = sum(1 for pr in prs if (pr.get("ci") or {}).get("state") == "red")
    moved = [moment(pr.get("activeAt")) for pr in prs if moment(pr.get("activeAt"))]
    if red:
        rest.append(f"{red} red")
    elif moved:
        rest.append("oldest " + clock.span((now - min(moved)).total_seconds()))
    return {"name": repo["name"], "main": {"text": text, "tone": tone}, "rest": rest,
            "link": {"repo": repo["name"], "pr": None, "mine": False}}


def waiting(repos, now):
    """The PRs that wait on someone (your turn, ready, the author's turn) with no move for the longest, oldest first."""
    found = sorted(((moment(pr.get("activeAt")), repo["name"], pr) for repo in repos for pr in repo.get("prs") or []
                    if pr.get("turn") in TURNS and moment(pr.get("activeAt"))), key=lambda item: item[:2])
    return [{"name": f"{name} #{pr['number']}",
             "parts": [TURNS[pr["turn"]], "no move " + clock.span((now - at).total_seconds())],
             "link": {"repo": name, "pr": pr["number"], "mine": False}}
            for at, name, pr in found[:WAITING]]


def view(summary, since, repos, mine, me, checked, now):
    """The page's words. summary: logfile.summary's {counts, today} for `since`; repos: the page's repos (with their
    PRs' turn and activeAt); mine: your PRs' cards; me: {repo name: your login}; checked: when the last check ended."""
    names = {pr["author"]: pr["authorName"] for repo in repos for pr in repo.get("prs") or []
             if pr.get("author") and pr.get("authorName")}
    today = [line for line in summary["today"] if line.get("kind") in KINDS]
    return {"since": since, "sinceText": "Since " + told(since, now),
            "words": words(today, summary["counts"], since),
            "today": [row(line, me, names, now, newest=not at) for at, line in enumerate(today)],
            "repos": [repo_line(repo, mine, now) for repo in repos],
            "waiting": waiting(repos, now),
            "checked": "checked " + told(checked, now) if moment(checked) else "no check yet"}
