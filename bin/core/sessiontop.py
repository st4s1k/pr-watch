"""What the check session and the conflict session need of the rest of PR Watch that the host and the other features do
not give (ARCHITECTURE.md: a feature gets what it needs of the top as an argument). Both take the same one: they are
twins. The app's is bin/devhands.py SESSION_TOP, an object with these names; a test gives its own. Each part goes once
its owner moves out."""
from __future__ import annotations

from typing import Any, Dict, Iterable, Optional, Protocol, Sequence, Type


class Top(Protocol):

    host: Any
    """The host (bin/prwatch.py HOST): its report, and the rebase's calls to GitHub and git."""

    push: Any
    """The Top of apppush (bin/apppush/top.py): how a staged fix is pushed."""

    Refused: Type[Exception]
    """Raised, with why in the card's words, by a step that cannot start the session."""

    def spawn(self, job: str, state_dir: str, repo_name: str, number: int) -> Any:
        """`devhands.py run <job> <repo> <pr> <state_dir>` in a process of its own, for the state folder the start was
        claimed in."""
        ...

    def watched(self, config: Dict[str, Any], repo_name: str) -> Dict[str, Any]:
        """The repo's entry in the config. Raises Refused when it is no longer watched."""
        ...

    def branch_of(self, review: Dict[str, Any]) -> str:
        """The PR's branch, from its review's record. Raises Refused while it is not known."""
        ...

    def review(self, config: Dict[str, Any], repo_name: str, number: int) -> Dict[str, Any]:
        """The PR's private review's record; {} when it has none."""
        ...

    def ticket_key(self, config: Dict[str, Any], repo_name: str, number: int, review: Dict[str, Any]) -> Optional[str]:
        """The ticket key in the session's name; None when the PR has none."""
        ...

    def after_rebase(self, config: Dict[str, Any], repo: Dict[str, Any], number: int, result: Dict[str, Any],
                     moved: Any) -> Optional[str]:
        """The PR's private review after a push of a rebase (`result`: bin/rebase/'s; moved(path, line): where main's
        changes put a line): "carried", "rebased", or None when there was none of the head the rebase read."""
        ...

    def rules(self, skill: str, words: Iterable[str], bash: Iterable[str], where: str,
              starts: Sequence[str]) -> Sequence[str]:
        """The session's permission flags, one list fixed at its launch: reads and searches, its `skill`, the `bash`
        commands, PR Watch's command with only its `words`, the build and test commands of `starts`, writing only in
        its folder `where`."""
        ...

    def ready(self, config: Dict[str, Any], now: Any, skill: str) -> None:
        """Claude Code, tmux and the `skill` are there and Claude Code is logged in. Raises Refused when not."""
        ...

    def worktree(self, config: Dict[str, Any], repo: Dict[str, Any], number: int, branch: str) -> str:
        """The PR's dev worktree on its branch, tracking origin's."""
        ...

    def launch(self, config: Dict[str, Any], repo: Dict[str, Any], window: str, where: str, session: str, name: str,
               text: str, limits: Dict[str, Any], flags: Sequence[str] = (), rules: Optional[Sequence[str]] = None) -> Any:
        """Claude Code in its window, `text` its first prompt, with the guard on top (`limits`)."""
        ...
