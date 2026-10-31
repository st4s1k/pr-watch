"""What Auto-push's network step and its fix with no file of the repo need of the rest of PR Watch that the host and
the other features do not give (ARCHITECTURE.md: a feature gets what it needs of the top as an argument). The app's is
bin/pushfixes.py FIX_TOP, an object with these names; a test gives its own. Each part goes once its owner moves out."""
from __future__ import annotations

from typing import Any, Dict, List, Optional, Protocol, Tuple


class Top(Protocol):

    SENT: str
    """The review's "folder" of work read from a diff your session sent with its reply, not from a folder."""

    LOCALLY: str
    """A finding's mark: fixed in your session's folder, not yet pushed."""

    def ctl(self, command: str, repo_name: str, number: int) -> str:
        """A pr-watch-ctl.sh command about one PR as a session runs it."""
        ...

    def network_failure(self, failure: str, host: str, repo_name: str, state_dir: str, at: str) -> bool:
        """The pause for a failure on the way to `host` begins (one record for every repo that meets it); False for
        any other failure."""
        ...

    def clear_wait(self, config: Dict[str, Any], repo_name: str, number: int, by: str) -> None:
        """The wait mark on your user that a failed step left goes; a wait for anyone else stays."""
        ...

    def settled(self, config: Dict[str, Any], repo_name: str, number: int,
                record: Dict[str, Any]) -> Tuple[List[str], Optional[str]]:
        """(the ids to push, None) when everything is settled and the review read the work at its head, else ([], why
        not)."""
        ...

    def unanswered(self, config: Dict[str, Any], repo_name: str, number: int, record: Dict[str, Any]) -> List[str]:
        """The ids of the findings about the code still open that the review did not answer after its read."""
        ...

    def mark_done(self, findings: Optional[List[Any]]) -> List[str]:
        """Each finding marked fixed locally is done now; the ids."""
        ...

    def record_path(self, config: Dict[str, Any], repo_name: str, number: int) -> str:
        """The file of the PR's private review record."""
        ...

    def read(self, config: Dict[str, Any], repo_name: str, number: int) -> Optional[Dict[str, Any]]:
        """The PR's private review record, or None."""
        ...
