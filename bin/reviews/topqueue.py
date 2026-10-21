"""What the queue, the starts and the turn of the sessions need of the rest of PR Watch (ARCHITECTURE.md: a feature
gets what it needs of the top as an argument): part of the reviews' Top (top.py), which the app gives as
bin/reviewstop.py with these parts from bin/queuetop.py. Each part goes once its owner moves out: the settings and the
watcher's check (prwatch), a pass's stop, its folder, its card's start step, the failed starts, a pause, the plan's
limit and the lock left on a PR with "reviews, the rest", your private reviews with My PRs; the reopened sessions and
the review timer with part 5 of this move-out (bin/background.py)."""
from __future__ import annotations

from datetime import datetime
from typing import Any, Callable, Dict, List, Optional, Protocol, Sequence, Set, Tuple

Said = Tuple[str, Optional[str]]                       # (a line for actions.log, a notification or None)
Reads = Tuple[Optional[str], Optional[str]]            # (head, text): what a running pass reads
Spelled = Callable[[str], List[str]]                   # a path as a command starts with it (launch.spelled())


class StartRound(Protocol):
    """One start step's failed starts (bin/startfail.py Round)."""

    def start_failed(self, repo: Dict[str, Any], entry: Dict[str, Any], failure: Exception) -> Tuple[List[Said], bool]:
        """(what to say, True when no PR starts before the next cycle)."""
        ...

    def end(self) -> List[Said]:
        """Each PR held this round, said under its own key."""
        ...


class QueueTop(Protocol):
    WATCH: str                                         # the watcher's command line: its `check <repo> <pr>`
    OUTSIDE: str                                       # a decision's start outside the working hours: it waits for them
    FULL_REVIEW: str                                   # a queue entry's and a record's key: Review now pressed
    MINE_OFF: str                                      # why a private review does not start: My PRs' Auto review is off
    MINE_KEY: str                                      # that switch's key in settings.log
    CLONING: str                                       # the start step's stages, as the card shows them
    FETCHING: str
    STARTING: str

    # the settings and the watcher's check
    def clock(self) -> datetime:
        """Now (PR_WATCH_NOW in the tests)."""
        ...

    def gh(self, host: str, *args: str, timeout: int = 120) -> Any:
        """gh's JSON answer on one GitHub host."""
        ...

    def gh_text(self, host: str, *args: str, timeout: int = 30) -> str:
        """gh's plain answer on one GitHub host."""
        ...

    def gh_path(self) -> str:
        """The gh the watcher runs."""
        ...

    def quiet_minutes(self, config: Dict[str, Any]) -> int:
        """auto_review.quiet_minutes: how long a pass waits for its author (0: never)."""
        ...

    def review_state_file(self, config: Dict[str, Any], repo: Dict[str, Any]) -> str:
        """The repo's marks: per PR, the head its last pass reviewed and the threads it left open."""
        ...

    def working_hours(self, config: Dict[str, Any], now: datetime) -> Dict[str, Any]:
        """The working hours at `now`: {"active": True while in them, …}."""
        ...

    def review_decision(self, config: Dict[str, Any], repo: Dict[str, Any], lines: Any, now: Optional[datetime] = None,
                        hours: bool = True, author: Optional[str] = None, asked: bool = False) -> Tuple[bool, str]:
        """(True when a pass runs, the decision in words): its size, the daily limit, the rules, the hours."""
        ...

    def overdue(self, config: Dict[str, Any], entry: Dict[str, Any], now: datetime) -> Optional[datetime]:
        """Since when a queued PR waited auto_review.max_wait or longer, else None."""
        ...

    def interval_of(self, config: Dict[str, Any]) -> Any:
        """The watcher's interval; None in Manual (only Check now checks)."""
        ...

    def reread(self, config: Dict[str, Any]) -> Dict[str, Any]:
        """config.json as it is now."""
        ...

    def reread_repo(self, config: Dict[str, Any],
                    repo: Dict[str, Any]) -> Tuple[Dict[str, Any], Optional[Dict[str, Any]]]:
        """config.json as it is now, and the repo's entry there (None: no longer watched)."""
        ...

    def count_auto(self, config: Dict[str, Any]) -> None:
        """One more automatic review today (the daily limit)."""
        ...

    def claims_dir(self, config: Dict[str, Any]) -> str:
        """The folder of the passes' claims (`watch-prs.py claim` and `release` lock it)."""
        ...

    def fold_finished(self, repo: Dict[str, Any], number: int, source: str, state_dir: str) -> Tuple[Any, str]:
        """The PR's finished locks folded away: (what was done, a problem or "")."""
        ...

    def login_ready(self, config: Dict[str, Any], claude: str, now: datetime) -> Tuple[bool, str]:
        """(True, "") while Claude Code is logged in and answers, else (False, why)."""
        ...

    # Review now's full review, the switches that decide for an author, My PRs' Auto review
    def full_review(self, entry: Dict[str, Any]) -> bool:
        """True for a pass Review now asked for: a full review."""
        ...

    def full_flag(self, entry: Dict[str, Any]) -> str:
        """start-pass's flag for the entry's pass: " --full" for a full review, else ""."""
        ...

    def full_due(self, repo: Dict[str, Any], number: int, private: bool) -> Optional[str]:
        """A full review's check before it starts: the PR's line while it is still one to review, else None."""
        ...

    def switch_off(self, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any]) -> bool:
        """True when a switch of its author's rules takes the queued PR off."""
        ...

    def switch_author(self, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any]) -> Optional[str]:
        """The queued PR's author, as the rules read it."""
        ...

    def switch_reason(self, config: Dict[str, Any], repo: Dict[str, Any], entry: Dict[str, Any]) -> str:
        """Why a switch takes the queued PR off, in words ("Auto review is off for web")."""
        ...

    def mine_off(self, config: Dict[str, Any], entry: Dict[str, Any]) -> bool:
        """True for a private review My PRs' Auto review switch stops, not asked for with Review now."""
        ...

    # your private reviews (My PRs)
    def reviewed_at(self, config: Dict[str, Any], repo: Dict[str, Any], number: int,
                    pr: Dict[str, Any]) -> Optional[str]:
        """The head of the PR's last private review while it is the PR's head and text, else None."""
        ...

    def private_kind(self, record: Optional[Dict[str, Any]], entry: Dict[str, Any]) -> str:
        """What a private pass reads: "full", "recheck", "description"."""
        ...

    def private_prompt(self, config: Dict[str, Any], repo: Dict[str, Any], number: int, session: str, name: str,
                       limit: int, stay: int, here: str, kind: str) -> str:
        """A private review's prompt."""
        ...

    def private_tools(self, config: Dict[str, Any], repo_name: str, spelled: Spelled, here: str,
                      number: Optional[int]) -> List[str]:
        """A private review's allowed tools."""
        ...

    def private_flags(self, config: Dict[str, Any], repo_name: str, spelled: Spelled) -> List[str]:
        """A private review's other flags for claude."""
        ...

    def owed_lines(self, config: Dict[str, Any], repo_name: str, number: int) -> str:
        """What a review owes your session, for its prompt's end."""
        ...

    # a review of someone else's PR
    def review_tools(self, config: Dict[str, Any], own: str, here: str, spelled: Spelled) -> List[str]:
        """A review's allowed tools."""
        ...

    def review_flags(self, config: Dict[str, Any]) -> List[str]:
        """A review's other flags for claude."""
        ...

    def spec_sites(self) -> Sequence[str]:
        """The hosts a review may read with WebFetch: the OpenAPI spec pages."""
        ...

    # what a pass's session does, in words
    def pass_kind(self, config: Dict[str, Any], repo_name: str, number: int, entry: Dict[str, Any],
                  private_kind: str) -> str:
        """The kind of session a queued pass runs as (its model and effort)."""
        ...

    def job_of(self, config: Dict[str, Any], record: Dict[str, Any]) -> str:
        """What a session does, for sessions.log."""
        ...

    def job_finished(self, config: Dict[str, Any], record: Dict[str, Any]) -> str:
        """How a finished pass's session ended, for sessions.log."""
        ...

    # a pass stopped: its place in line kept, its one more try
    def kept_place(self, entry: Dict[str, Any]) -> Dict[str, Any]:
        """What a session's record keeps of its place in line, should the plan's limit stop it."""
        ...

    def stop_over(self, config: Dict[str, Any], sessions: Dict[str, Any], name: str, record: Dict[str, Any],
                  now: datetime, lock_why: str, why: str, detail: str) -> Tuple[str, Reads]:
        """A running pass stopped: (a note for the log, what it read)."""
        ...

    def try_again(self, config: Dict[str, Any], repo: Dict[str, Any], record: Dict[str, Any], retried: bool) -> Any:
        """A stopped pass back in line for its one more try."""
        ...

    # a pass's folder, what it found, its card while it starts, the clone's tidy-up
    def make_folder(self, clone: str, repo: Dict[str, Any], number: int, path: str) -> bool:
        """A pass's own worktree of the clone at the PR's head. True when it was made."""
        ...

    def record_found(self, config: Dict[str, Any], ended: Dict[str, Any]) -> None:
        """A private pass's findings, to Activity's numbers."""
        ...

    def preparing_at(self, config: Dict[str, Any], repo_name: str, entry: Dict[str, Any], what: str) -> None:
        """The start step is at `what` (CLONING, FETCHING, STARTING) for the entry's PR: its card says so."""
        ...

    def prepared(self, config: Dict[str, Any]) -> None:
        """The start step is over: the cards read the rest from the passes."""
        ...

    def tidy_clone(self, config: Dict[str, Any], repo_name: str, where: str, sessions: Dict[str, Any]) -> None:
        """git's tidy-up of a clone, while no pass works in it."""
        ...

    # the starts that fail
    def every_pr(self, why: str) -> Exception:
        """The failure a start raises when no PR can start (not logged in)."""
        ...

    def start_round(self, config: Dict[str, Any], failing: Dict[str, Any], now: datetime) -> StartRound:
        """One start step's failed starts, held and said as it ends."""
        ...

    def not_started(self, config: Dict[str, Any], failing: Dict[str, Any], repo: Dict[str, Any],
                    entry: Dict[str, Any], failure: Exception, now: datetime) -> List[Said]:
        """A start that failed for the repo's folder, clone, fetch or check: its PR stays in line."""
        ...

    def started_again(self, config: Dict[str, Any], failing: Dict[str, Any], key: str) -> None:
        """A start got past what failed before (failing[key])."""
        ...

    def pr_key(self, name: str, pr: Any) -> str:
        """failing.json's key of one PR held back by its own start: "web#77"."""
        ...

    # a paused pass, Claude's plan limit, a lock left on a PR, the queue a pass is in
    def go_on_next(self, config: Dict[str, Any], full: Set[str], now: datetime) -> List[Said]:
        """A paused pass whose turn came goes on first, in its session."""
        ...

    def paused(self, record: Dict[str, Any]) -> bool:
        """True for a paused pass: it holds its PR and folder, no worker."""
        ...

    def pause_turn(self, config: Dict[str, Any], name: str, record: Dict[str, Any],
                   now: datetime) -> Optional[List[Said]]:
        """A paused pass's turn (None: not paused)."""
        ...

    def pause_ends(self, record: Dict[str, Any], config: Dict[str, Any]) -> datetime:
        """When a running pass is over its time limit: its paused and asleep time not counted."""
        ...

    def pause_after(self, record: Dict[str, Any], minutes: int, config: Dict[str, Any]) -> datetime:
        """`minutes` of a pass's own time after its start."""
        ...

    def plan_holds(self, config: Dict[str, Any], now: datetime) -> bool:
        """True while Claude's plan limit holds every start until its reset."""
        ...

    def usage_held(self, config: Dict[str, Any], kind: str, now: datetime) -> Optional[Dict[str, str]]:
        """{"limit", "until"} while a limit of Settings' Usage tab holds a pass of this kind, else None."""
        ...

    def plan_turn(self, config: Dict[str, Any], sessions: Dict[str, Any], name: str, record: Dict[str, Any],
                  now: datetime) -> Optional[List[Said]]:
        """A pass Claude Code answered with the plan's limit: ended as a stop (None: not that)."""
        ...

    def take_off_lock(self, config: Dict[str, Any], repo: Dict[str, Any], number: Any, why: str) -> Tuple[str, str]:
        """A stopped pass's lock dismissed, our approval it dropped put back: (a problem or "", what was put back)."""
        ...

    def queue_of(self, entry: Dict[str, Any]) -> str:
        """The queue of a pass: "prs" (others' PRs) or "mine" (your private reviews)."""
        ...

    def told_refusals(self, config: Dict[str, Any], record: Dict[str, Any], what: str,
                      repo: Optional[Dict[str, Any]]) -> None:
        """The steps Claude Code refused in a session, each in errors.log once."""
        ...

    # the reopened sessions and the review timer, until part 5 moves them
    def settle_reopened(self, config: Dict[str, Any], now: datetime) -> List[Said]:
        """The reopened sessions' turn: each closed in time."""
        ...

    def keep_timer(self) -> None:
        """The review timer started when it does not run (under the sessions' lock)."""
        ...
