"""What the sessions' files need of the rest of PR Watch that the host does not give (ARCHITECTURE.md: a feature gets
what it needs of the top as an argument). The app's is bin/reviewstop.py, a module with these names; a test gives its
own (tests/test_sessionfiles.py and test_queuestarts.py here). Its parts for the queue, the starts and the turn are
QueueTop's (topqueue.py). Each part goes once its owner moves out: a window's end and reopening with bin/background.py
(part 5 of the move-out); the watcher's marks and state, your private review's record, what a review owes your
session and a dev session's end with their features."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict, List, Optional, Protocol, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews.topqueue import QueueTop, Reads, Said, Spelled, StartRound  # noqa: F401  E402  (the contract's types)


class Top(QueueTop, Protocol):
    SOURCE: str                                        # the Errors panel's source of the review sessions' records
    DONE_FILE: str                                     # the watcher's mark: when its last check ended
    QUIET_FILE: str                                    # its mark: when a pass last started alone, between two checks

    def end(self, config: Dict[str, Any], repo_name: str, number: int, by: str) -> Any:
        """The PR's pass stopped, or its finished window closed, as Stop and End session do; by: who asked."""
        ...

    def close_reopened(self, config: Dict[str, Any], name: str, why: str) -> Any:
        """The reopened session in window `name` closed, for `why`."""
        ...

    def dev_records(self, config: Dict[str, Any]) -> List[Dict[str, Any]]:
        """[{"tmux", "session"}] of the sessions Auto-fix, My tickets and the side chats started that run: PR Watch holds them."""
        ...

    def reopenable(self, config: Dict[str, Any], record: Dict[str, Any]) -> str:
        """Why a PR's latest session cannot be reopened, "" when it can."""
        ...

    def settle_one(self, config: Dict[str, Any], sessions: Dict[str, Any], name: str, now: datetime) -> List[Said]:
        """The turn of one session of `sessions` (sessions.json, held under its lock): its end when it is due."""
        ...

    def save_sessions(self, config: Dict[str, Any], sessions: Dict[str, Any]) -> None:
        """sessions.json written, under the lock its caller holds."""
        ...

    def tell(self, config: Dict[str, Any], said: List[Said]) -> None:
        """What a turn said: each line in actions.log, each note a notification."""
        ...

    def queue(self, config: Dict[str, Any], repo: Dict[str, Any], number: int, lines: List[str], why: str,
              event: Optional[str]) -> List[Said]:
        """One PR's event of the check in the queue (`why`: "auto", "hours", …; event: its line in the check)."""
        ...

    def tick(self, config: Dict[str, Any], needs: Optional[Dict[str, Set[int]]], skip: Set[str]) -> List[Said]:
        """The start step: what may start now starts. needs: {repo: the PRs that need a pass} of this check's look;
        skip: the starts that fail (failing.json's keys)."""
        ...

    def busy_workers(self, config: Dict[str, Any], sessions: Dict[str, Any]) -> Dict[str, int]:
        """{queue ("prs", "mine"): the workers its passes take now}."""
        ...

    def minutes(self, config: Dict[str, Any], key: str) -> int:
        """A pass's minutes of auto_review (`key`: "session_minutes", "stay_open_minutes")."""
        ...

    def at_once(self, config: Dict[str, Any], queue: str) -> int:
        """How many passes of `queue` may run at once."""
        ...

    def off_state(self, config: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        """{"since", "by"} while PR Watch is shut down, else None."""
        ...

    def quiet_until(self, config: Dict[str, Any], entry: Dict[str, Any]) -> Optional[datetime]:
        """When a queued PR waiting for its author may start, or None when it need not wait."""
        ...

    def mark_of(self, folder: str, name: str) -> Optional[str]:
        """The stamp in the mark <folder>/<name>, or None."""
        ...

    def live_claims(self, config: Dict[str, Any],
                    now: Optional[datetime] = None) -> Dict[Tuple[Any, int], Dict[str, Any]]:
        """{(repo, PR): its live claim}: the passes on someone else's PRs that hold them now (at `now`)."""
        ...

    def agent_loaded(self, label: str) -> bool:
        """True while the watcher's LaunchAgent `label` is loaded."""
        ...

    def config_passed_on(self) -> Optional[str]:
        """The config file this install passes on to its sessions' windows as PR_WATCH_CONFIG, or None (core/home.py)."""
        ...

    def report(self, source: str, level: str, message: str, **fields: Any) -> Any:
        """A failure, to the Errors panel."""
        ...

    def recovered(self, source: str, key: str, **fields: Any) -> Any:
        """A failure that works again, to the Errors panel."""
        ...

    def private_review(self, config: Dict[str, Any], repo_name: Any, number: Any) -> Optional[Dict[str, Any]]:
        """Your private review's record of a PR of yours (its findings, its head), or None."""
        ...

    def fixed_locally(self, finding: Dict[str, Any]) -> bool:
        """True for a finding of your private review marked fixed in your checkout, not pushed."""
        ...

    def start_path(self, config: Dict[str, Any], repo_name: Any, number: Any, who: str) -> str:
        """The start file of a PR's review that `who` started ("talk": the review answering your session)."""
        ...

    def seen_path(self, config: Dict[str, Any], repo_name: Any, number: Any) -> str:
        """The file of the newest head the watcher saw of a PR of yours."""
        ...

    def owed(self, config: Dict[str, Any], repo_name: str, number: int) -> Dict[str, str]:
        """{finding id: since when}: your session's questions the PR's review owes an answer."""
        ...

    def left(self, config: Dict[str, Any], repo_name: str, number: int, by: str) -> None:
        """You ended the PR's review window (by: from where): what it owed then is not asked again."""
        ...

    def how_ended(self, name: str) -> str:
        """How the session in window `name` ended ("exited with status 1"), "" while it runs."""
        ...

    def update_wait(self, config: Dict[str, Any]) -> Dict[str, Any]:
        """The automatic update's wait for running jobs ({"jobs": their names}), {} when it waits for none."""
        ...

    def retry_update(self, config: Dict[str, Any]) -> bool:
        """The waiting automatic update tried again now, in its own process. True when started."""
        ...
