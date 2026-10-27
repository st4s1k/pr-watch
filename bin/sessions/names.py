"""The one table of session names: a session PR Watch starts is named by its job, ticket, repo and PR,
`<job>-<ticket>-<repo>-<pr>` (`fix-ABC-4951-team-repo-121`); no PR, no PR part; no ticket, no ticket part; a second one
for the same job adds its round (`-2`). The ticket keeps its case, the rest is lower case. The same name is the tmux
window and Claude Code's session name. read() gives the parts back, also from the names used before (until their
sessions end); nothing else reads a job or a PR from a name's start."""
import contextlib
import os
import re
import sys
from typing import Any, Dict, Iterable, Iterator, List, Optional, Pattern, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402

JOBS = ("plan", "build", "review", "fix", "conflict", "check")
NO_PR = ("plan", "build")                              # a ticket's own jobs: they need a ticket, they name no PR
TIMER = "pr-watch-timer"                               # the review timer's window
CHAT = "pr-watch+chat-"                                # a chat window's start
MINE = "pr-watch+mine-"                                # a window of yours that pr-watch opened: never ours
FILE = "sessionnames.json"                             # in the state folder: {name handed out: 1}
KEY = r"[A-Z][A-Z0-9_]*-\d+"
HERE = re.compile(rf"^({KEY})-(.+)$")
OLD: List[Tuple[Pattern[str], str]] = [                # (pattern, job): the names of before, repo then ticket or PR
    (re.compile(rf"^pr-watch\+dev-(.+)-({KEY})$"), "plan"),
    (re.compile(r"^pr-watch\+dev-(.+)-(\d+)$"), "fix"),
    (re.compile(r"^pr-watch-(.+)-(\d+)(-reopened)?$"), "review")]
Parts = Dict[str, Any]


def slug(text: str) -> str:
    """A part of a name in lower case, nothing but letters, digits and dashes (tmux refuses "." and ":")."""
    return re.sub(r"[^A-Za-z0-9-]", "-", str(text)).lower()


def make(job: str, repo: str, pr: Optional[int] = None, ticket: Optional[str] = None, round: int = 1) -> str:
    """`<job>-<ticket>-<repo>-<pr>`, then `-<round>` from the second."""
    parts = [job] + ([re.sub(r"[^A-Za-z0-9_-]", "-", ticket)] if ticket else []) + [slug(repo)] + \
        ([str(int(pr))] if pr is not None else []) + ([str(round)] if round > 1 else [])
    return "-".join(parts)


def new(state_dir: str, job: str, repo: str, pr: Optional[int] = None, ticket: Optional[str] = None) -> str:
    """The next name of that job on that ticket, repo and PR never handed out before: make()'s, then its round 2, 3…
    (also when another repo's name ends alike, `web-12` PR 3 and `web` PR 12 round 3). Kept in the state folder, so a
    session that ended never gives its name to a later one."""
    path = os.path.join(state_dir, FILE)
    with files.locked(path):
        given = files.read_json(path)
        round = 1
        while make(job, repo, pr, ticket, round) in given:
            round += 1
        name = make(job, repo, pr, ticket, round)
        files.write_json(path, {**given, name: 1})
    return name


def give_back(state_dir: str, name: str) -> None:
    """Take a name out of those handed out: its session never started, so the next one has it again."""
    path = os.path.join(state_dir, FILE)
    with files.locked(path):
        given = files.read_json(path)
        if name in given:
            files.write_json(path, {key: one for key, one in given.items() if key != name})


@contextlib.contextmanager
def reserved(state_dir: str, job: str, repo: str, pr: Optional[int] = None,
             ticket: Optional[str] = None) -> Iterator[str]:
    """new()'s name for the length of a start: given back when the block raises, its session never ran."""
    name = new(state_dir, job, repo, pr, ticket)
    try:
        yield name
    except BaseException:
        give_back(state_dir, name)
        raise


def parts(job: str, ticket: Optional[str], repo: Optional[str], pr: Optional[int], round: int = 1,
          old: bool = False) -> Parts:
    return {"job": job, "ticket": ticket, "repo": repo, "pr": pr, "round": round, "old": old}


def read_old(name: str) -> Optional[Parts]:
    """The parts of a name used before this table, or None."""
    if name == TIMER:
        return parts("timer", None, None, None, old=True)
    for start, job in ((CHAT, "chat"), (MINE, "mine")):
        if name.startswith(start):
            return parts(job, None, None, None, old=True)
    for pattern, job in OLD:
        found = pattern.match(name)
        if found:
            by_ticket = job in NO_PR
            return parts(job, found.group(2) if by_ticket else None, found.group(1),
                         None if by_ticket else int(found.group(2)), 2 if job == "review" and found.group(3) else 1,
                         old=True)
    return None


def read_new(name: str, repos: Iterable[str]) -> Optional[Parts]:
    """The parts of a name of this table, or None. The repo and PR need `repos` (the repos' names): the longest one
    the name's rest starts with."""
    job = next((one for one in JOBS if name.startswith(one + "-")), None)
    if job is None:
        return None
    rest, ticket = name[len(job) + 1:], None
    found = HERE.match(rest)
    if found:
        ticket, rest = found.group(1), found.group(2)
    tail = r"(\d+)(?:-(\d+))?" if job not in NO_PR else r"()(?:(\d+))?"
    if (job in NO_PR and not ticket) or not re.match(rf"^.+?-{tail}$" if job not in NO_PR else r"^.+$", rest):
        return None
    for repo in sorted(repos, key=lambda one: len(slug(one)), reverse=True):
        start, last = slug(repo), None
        if rest == start or rest.startswith(start + "-"):
            last = re.match(rf"^{tail}$", rest[len(start) + 1:])
        if last:
            number, again = last.groups()
            if job in NO_PR:
                return parts(job, ticket, repo, None, int(again or 1))
            return parts(job, ticket, repo, int(number), int(again or 1))
    return parts(job, ticket, None, None)


def read(name: Optional[str], repos: Iterable[str] = ()) -> Optional[Parts]:
    """{job, ticket, repo, pr, round, old} of a session's name, or None when it is no name of PR Watch's. The job is
    one of JOBS, or "chat", "timer" and "mine" (windows of the old names); repo and pr only with the repos' names."""
    if not name:
        return None
    return read_new(name, list(repos)) or read_old(name)


def ours(name: Optional[str]) -> bool:
    """True for a session PR Watch started for its own work (a job, a chat, the timer), not one it opened for you."""
    found = read(name)
    return bool(found) and found["job"] != "mine"


def for_pr(rows: Iterable[Dict[str, Any]], repos: Iterable[str], repo: str, pr: int,
           jobs: Tuple[str, ...] = ("fix", "check", "conflict")) -> Optional[Dict[str, Any]]:
    """The session row (`tmux`, `updated`) updated last whose name the table gives to that job, repo and PR."""
    repos, wanted, best = list(repos), slug(repo), None

    def order(row: Dict[str, Any]) -> Tuple[int, str]:
        return row.get("updated") or 0, row.get("since") or ""
    for row in rows:
        one = read(row.get("tmux"), repos)
        if one and one["job"] in jobs and one["pr"] == pr and one["repo"] and slug(one["repo"]) == wanted \
                and (best is None or order(row) >= order(best)):
            best = row
    return best
