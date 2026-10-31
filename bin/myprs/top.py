"""What the private review's move after a rebase needs of the rest of PR Watch that the host and the other features do
not give (ARCHITECTURE.md: a feature gets what it needs of the top as an argument). bin/selfreview.py builds it, MINE_TOP,
from its own parts; a test gives its own."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Callable, Dict, Optional


@dataclass(frozen=True)
class Top:
    host: Any                                          # the host (bin/prwatch.py HOST): the rebase's calls to GitHub and git
    record_path: Callable[..., str]                    # record_path(config, repo_name, number): the file of the PR's record
    read: Callable[..., Optional[Dict[str, Any]]]      # read(config, repo_name, number): the PR's record, or None
