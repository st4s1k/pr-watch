"""What the end of a session no record knows needs of the rest of PR Watch that the host and the other features do
not give (ARCHITECTURE.md: a feature gets what it needs of the top as an argument). The app's is bin/devend.py
DEV_TOP, an object with these names; a test gives its own. Each part goes once its owner moves out."""
from __future__ import annotations

from typing import Any, Dict, Protocol


class Top(Protocol):

    def starts(self, config: Dict[str, Any]) -> Dict[str, Dict[str, Any]]:
        """The sessions Auto-fix started, {ticket: its record}."""
        ...

    def close(self, config: Dict[str, Any], ticket: str, kept: Dict[str, Any], why: str, now: Any) -> str:
        """The session `kept` ends: its window, its grants and its record. Returns what to log."""
        ...

    def watched(self, config: Dict[str, Any], repo_name: str) -> Dict[str, Any]:
        """The repo of the config's list that this name is; raises when it is not watched."""
        ...

    def state(self, repo: Dict[str, Any], number: int) -> Any:
        """The PR as GitHub has it when it is merged or closed ({"word", "branch", "title"}); None while it is open."""
        ...
