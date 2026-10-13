"""What the short passes need of the rest of PR Watch that the host does not give (ARCHITECTURE.md: a feature gets
what it needs of the top as an argument). The app's is bin/shorttop.py, a module with these functions; a test gives
its own (tests/test_shortpasses.py). Each part goes once its owner moves out: automatic review's decision and its
daily count, the queue and a session's own folder, begun and over, to the reviews."""
from __future__ import annotations

from typing import Any, Dict, Optional, Protocol, Tuple


class Top(Protocol):

    def review_decision(self, config: Dict[str, Any], repo: Dict[str, Any], lines: Optional[int],
                        author: Optional[str]) -> Tuple[bool, str]:
        """Automatic review's decision for one event of a PR by `author`: (True, "auto"), or (False, its words:
        "notify only (over 500 lines)"). Nothing is counted."""
        ...

    def waits_for_hours(self, decision: str) -> bool:
        """True when the decision's words say it came outside the working hours: the pass waits for their start."""
        ...

    def count_auto(self, config: Dict[str, Any]) -> Any:
        """One more automatic pass today (the daily limit)."""
        ...

    def put_in_line(self, config: Dict[str, Any], settings: Dict[str, Any], repo: Dict[str, Any], number: int,
                    lines: Optional[int], why: Optional[str], private: bool, short_pass: Dict[str, Any]) -> None:
        """One short pass in line ({kind: its data}) by `settings`, the switches as they are now, and what it changed
        said; why None and {kind: True} take one off."""
        ...

    def own(self, config: Dict[str, Any], repo_name: str, number: int) -> str:
        """The PR's own folder in the state folder, where its passes keep what they write."""
        ...

    def begun(self, config: Dict[str, Any], session: str) -> None:
        """The session's pass started its work."""
        ...

    def ended(self, config: Dict[str, Any], session: str) -> None:
        """The session's pass is over, as release makes it."""
        ...
