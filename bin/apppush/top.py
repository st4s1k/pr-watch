"""What the push of the staged fixes needs of the rest of PR Watch that the host and the other features do not give
(ARCHITECTURE.md: a feature gets what it needs of the top as an argument). The app's is bin/pushfixes.py PUSH_TOP, an
object with these names; a test gives its own. Each part goes once its owner moves out."""
from __future__ import annotations

from typing import Any, Dict, Optional, Protocol, Tuple


class Top(Protocol):

    SENT: str
    """The review's "folder" of work read from a diff your session sent with its reply, not from a folder."""

    def current(self, record: Dict[str, Any]) -> bool:
        """True when the review's record holds a read of local work that is still the one it keeps."""
        ...

    def in_place(self, config: Dict[str, Any], repo_name: str, pr: str, record: Dict[str, Any],
                 message: Dict[str, Any]) -> Tuple[Any, str]:
        """((the folder or SENT, the work's diff, …), where it was read, in words) of the fix `message` names;
        (None, why not) when its folder does not hold it now."""
        ...

    def landed(self, config: Dict[str, Any], repo: Dict[str, Any], number: int, head: str, where: str) -> Any:
        """A push of `head` to the PR, made from the folder `where`: the review moves with it when the change is the
        work it read."""
        ...

    def announce(self, config: Dict[str, Any], repo_name: str, number: int) -> Any:
        """A call on the PR's card is notified, once."""
        ...

    def who(self, config: Dict[str, Any], repo_name: str, number: int) -> str:
        """The name of the session that has the PR's fix."""
        ...

    def refusal(self, config: Dict[str, Any], repo_name: str, number: int, session: str) -> Optional[str]:
        """What a session is told when the PR's ticket is another session's: it is taken. None when it may."""
        ...

    def empty(self, diff: Optional[str]) -> str:
        """Why a diff sent is refused for having nothing in it; "" for any other."""
        ...

    def card_pr(self, config: Dict[str, Any], repo_name: str, number: int) -> Dict[str, Any]:
        """The PR as the last check read it ({"head", "branch", …}); {} when not read."""
        ...

    def fix_place(self, config: Dict[str, Any], repo_name: str, head: Optional[str], review: Dict[str, Any],
                  branch: Optional[str], diff: Optional[str], folder: Optional[str],
                  here: Optional[str]) -> Tuple[str, str]:
        """(the folder kept with a fix, "" for none; why it is refused, "" when it is not)."""
        ...

    def off(self, config: Dict[str, Any], repo_name: str, number: int) -> Optional[str]:
        """The switch that keeps PR Watch from pushing the settled fixes, in words; None when all three are on."""
        ...
