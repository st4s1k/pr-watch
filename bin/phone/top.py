"""What Open on your phone needs of the dashboard that the host does not give (ARCHITECTURE.md: a feature gets what it
needs of the top as an argument). The dashboard builds it from its own parts (dashboard/server.py); a test gives its
own (tests/test_access.py beside it). Each part is read when it is used, so it follows the dashboard: a switch saved,
a port taken over, the handler defined after it."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Callable, Dict, Optional


@dataclass(frozen=True)
class Top:
    settings: Callable[[], Dict[str, Any]]             # config.json as it is now (its phone_access)
    port: Callable[[], Optional[int]]                  # the dashboard's port; None before it listens
    token: Callable[[], str]                           # the dashboard's token: the phone's address carries it
    handler: Callable[[], Any]                         # the dashboard's request handler: the listener serves it too
    config_exists: Callable[[], bool]                  # no config.json yet: the setup comes first
    read_raw: Callable[[], Dict[str, Any]]             # config.json as written, its defaults not filled in
    save_config: Callable[..., Any]                    # save_config(raw, by="who"): config.json written
    dry_run: bool                                      # DRY_RUN=1: says what it would do
