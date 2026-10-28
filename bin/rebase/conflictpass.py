"""The conflict pass, a kind of short pass (bin/shortpasses/) that suggests how to resolve a conflict with main.
Finding the conflict is code: the conflict check (conflicts.py) trial-merges each open PR into main in pr-watch's own
clone at the watcher's check (bin/shortpasses/: the looks), and only a PR in conflict gets a short session, decided
here as an event (Decided): automatic review, the working hours, its repo's Auto review, the size limit (the PR's diff
in the conflicting files only) and the daily limit (counted), after the full reviews in its queue (bin/background.py:
PR reviews, or My PRs for yours). The setting suggest_conflicts (global, per repo, per author: the settings' rules)
off, or a Not reviewed PR: no pass (Not reviewed: no event either).
The pass (a session with only the two commands below, Read, grep, rg, find, git's reads in its folder, bin/guard/gitreads.py):
`watch-prs.py conflict-start` prints, per file, the PR's change, main's change since the PR's base and the merge's
conflict hunks; the session writes its suggestions into one file; `watch-prs.py conflict-end` posts them as ONE PR
comment (replacing its earlier one). Your own PRs get no pass: the trial merge notes their conflict on the card, and
the conflict session solves it (bin/conflictsession/); a pass queued for one before that is dropped. No lock,
approval, change request or triage note.
Both steps: conflictsteps.py; the record: conflictrecord.py.
The kind is built with the host and the top's Top (kind(); the top registers it: bin/shortpass.py), and the frame
reads it as it reads a kind's module (bin/shortpasses/shortpass.py)."""
from __future__ import annotations

import os
import shlex
import sys
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import api as guard  # noqa: E402
from core.github import pr_url  # noqa: E402
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from rebase import conflictrecord, conflicts, conflictsteps  # noqa: E402
from settings import api as settings  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

# puts a pass in line, or takes one off: queue(repo, number, lines, why, data, private) (bin/shortpasses/: the looks)
Queue = Callable[[Dict[str, Any], int, Optional[int], Optional[str], Any, bool], None]


class Decided:
    """The conflict check's pass (conflicts.py: Pass), by the rules every event follows (bin/shortpasses/: decide)."""

    def __init__(self, top: shortpasses.Top, config: Dict[str, Any], repo: Dict[str, Any], background_on: bool,
                 queue: Optional[Queue]) -> None:
        self.top, self.config, self.repo, self.background_on, self.queue = top, config, repo, background_on, queue

    def wanted(self, pr: Dict[str, Any]) -> bool:
        return bool(pr.get("mine")) or shortpasses.wanted(self.config, self.repo, pr.get("author"), False,
                                                          ConflictPass.SETTING)    # the trial merge is code: free

    def decide(self, pr: Dict[str, Any], conflict: Dict[str, Any]) -> Optional[str]:
        if pr.get("mine"):
            return None                                # yours: the conflict session's (bin/conflictsession/)
        if settings.pr_settings(self.config, self.repo, pr.get("author"))["review_level"] == "none":
            return None                                # Not reviewed: nothing at all
        return shortpasses.decide(self.top, self.config, self.repo, pr, ConflictPass.SETTING, ConflictPass.NOUN,
                                  self.background_on, self.queue, conflict)

    def drop(self, pr: Dict[str, Any]) -> None:
        if self.queue:
            self.queue(self.repo, int(pr["number"]), None, None, True, bool(pr.get("mine")))


class ConflictPass:
    """The kind: its words, its look, its commands, its check before a start, its prompt and its allowed list."""
    SOURCE = "conflict suggestions"
    NOUN, AGAIN = "conflict pass", "A new conflict (main or the PR moved) starts another."
    SETTING, FAILED, READS = "suggest_conflicts", "conflict check failed", "prs"   # its switch; its look's error, reads
    GONE = "the conflict changed or is gone, or its suggestions are off"   # why one in line did not start

    def __init__(self, host: Host, top: shortpasses.Top) -> None:
        self.host, self.top = host, top

    def look(self, config: Dict[str, Any], repo: Dict[str, Any], prs: List[Dict[str, Any]], background_on: bool,
             posts: bool = True, forget: bool = True, queue: Optional[Queue] = None,
             log: Optional[Callable[[str], Any]] = None) -> List[str]:
        """The looks' look at one repo (bin/shortpasses/): the conflict check, its passes decided here. Returns what
        to say in actions.log."""
        decided = Decided(self.top, config, repo, background_on, queue)
        return conflicts.look(self.host, config, repo, prs, background_on, decided, posts=posts, forget=forget,
                              log=log)

    def command(self, config: Dict[str, Any], action: str, args: List[str], repo: Dict[str, Any], number: int,
                session: str, own: str) -> Tuple[int, str]:
        """Its two commands, as bin/shortpasses/ runs them: conflict-start prints what the session needs;
        conflict-end posts its suggestions as one PR comment, or keeps them on your own PR's card."""
        author = conflictrecord.of(self.host, config, repo["name"], number).get("author")
        private = author == repo["me"]                 # yours: nothing on GitHub
        if action == "conflict-start":
            os.makedirs(own, exist_ok=True)
            return conflictsteps.start_info(self.host, config, repo, number, own), ""
        try:
            return conflictsteps.end(self.host, config, repo, number, own, private, none=len(args) == 4)
        except Exception as failure:                      # gh: the comment was not posted
            return 1, f"not posted: {one_line(failure, 200)}"

    def still_due(self, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any]) -> Optional[str]:
        """Just before a queued conflict pass starts: None when it is no longer due (the conflict is gone or another
        one replaced it, the PR moved on, the setting is off now), else ""."""
        if entry.get("private"):
            return None                                # queued for your own PR before the update
        conflict = entry.get("conflict") or {}
        now = conflictrecord.of(self.host, config, repo["name"], entry["pr"])
        if not now.get("files") or now.get("head") != conflict.get("head") \
                or sorted(now.get("files") or []) != sorted(conflict.get("files") or []):
            return None
        if not settings.pr_settings(config, repo, now.get("author"))[self.SETTING]:
            return None
        return ""

    @staticmethod
    def prompt(config: Dict[str, Any], repo: Dict[str, Any], number: int, session: str, name: str, own: str,
               private: bool, limit: int, stay: int, here: str) -> str:
        watch, file = shlex.quote(os.path.join(here, "watch-prs.py")), os.path.join(own, conflictsteps.FILE_NAME)
        return PROMPT.format(pr=number, full=repo["repo"], url=pr_url(repo, number), name=name, session=session,
                             whose="This PR is your person's own: nothing goes to GitHub." if private else
                             "No lock, no review, no approval: one comment on the PR.",
                             watch=watch, repo=repo["name"], file=shlex.quote(file),
                             where="it keeps the file unchanged on the My PRs card" if private else
                             "it posts the file unchanged as one PR comment and prints its link",
                             limit=limit, stay=stay)

    @staticmethod
    def allowed_tools(own: str, spelled: Callable[[str], List[str]], here: str) -> List[str]:
        """The session's whole list: the two commands (in `here`), reading and searching (bin/guard/searchreads.py), git's
        reads in its folder, and writing only in its own folder."""
        watch = os.path.join(here, "watch-prs.py")
        return (["Read", "Grep", "Glob"]
                + [f"Bash({start} {step} *)" for start in spelled(watch) for step in ("conflict-start", "conflict-end")]
                + guard.git_reads() + guard.searches() + [f"Edit(/{own}/**)", f"Write(/{own}/**)"])

    @staticmethod
    def denied_tools(spelled: Callable[[str], List[str]]) -> List[str]:
        """What it may never run, also after an allowed start: git's, grep's, rg's and find's options that run a command
        or write a file (bin/guard/searchreads.py)."""
        return guard.git_reads_refused() + guard.searches_refused()


def kind(host: Host, top: shortpasses.Top) -> ConflictPass:
    """The conflict pass with the host and the top's Top, for the short passes' table (bin/shortpass.py)."""
    return ConflictPass(host, top)


PROMPT = """Suggest how to resolve the conflicts of PR {pr} of {full} ({url}) with main: one short pass, then stop. \
pr-watch started this session in the background (tmux session {name}); its session id is {session}. {whose}
It runs in don't-ask mode: each Bash call is one plain command with its values written in (no ;, &&, $(...)).
1. Run {watch} conflict-start {repo} {pr} {session}: per conflicting file it prints the PR's change, main's change \
since the PR's base, and the conflict hunks of the merge. Read more of the repo with Read, search with grep or rg in \
Bash (or the Grep tool where there is one), find files with find (or Glob), and git's \
reading commands (log, show, diff, blame) when needed: git runs in this folder, no git -C.
2. Write {file} with the Write tool: for each conflicting file a line "## <path>", then one line "PR:" (what the PR \
changes there), one line "main:" (what main changed), then "Suggested resolution:" and a short code block of the \
resolved lines. Plain words; suggestions only, the author decides. No other text.
3. Run {watch} conflict-end {repo} {pr} {session} ({where}). There is nothing to read back.
To stop early: {watch} conflict-end {repo} {pr} {session} --none.
The pass has {limit} minutes. When it is done, say so in one line and wait; this window closes {stay} minutes after."""
