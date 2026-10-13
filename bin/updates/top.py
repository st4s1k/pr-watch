"""What an update needs of the rest of PR Watch that the host does not give (ARCHITECTURE.md: a feature gets what it
needs of the top as an argument). The app's is bin/updatetop.py, a module with these functions; a test gives its own
(tests/fixtures.py here). Each part goes once its owner moves out: the jobs to the reviews, the hours and the next look
to the settings and the watcher. The page's look (whatsNewSeen) stays the host's."""
from __future__ import annotations

from typing import Any, Callable, List, Optional, Protocol


class Top(Protocol):

    def off(self, config: dict) -> Optional[dict]:
        """{"since", "by"} while PR Watch is shut down (nothing tries an update then), else None."""
        ...

    def after_hours(self, config: dict) -> bool:
        """True outside the working hours now: the automatic update sends no notification then (the dialog says it)."""
        ...

    def next_look(self, config: dict) -> float:
        """Seconds to the watcher's next try of a waiting automatic update."""
        ...

    def running_jobs(self, config: dict) -> List[dict]:
        """The jobs that run now, each {pr, kind, step, stop, kept}: an update that changes their files waits."""
        ...

    def stop_jobs(self, config: dict, jobs: List[dict]) -> List[dict]:
        """Update's "stop": each pass Stop can stop is stopped, as its Stop does; the jobs that go on."""
        ...

    def keep_for_jobs(self, config: dict, version: str) -> str:
        """Update's "finish": the installed version kept for the running jobs, their links pointed at it; its path."""
        ...

    def job_ended(self, config: dict) -> bool:
        """Where a wait is written: a job it names that ended meanwhile starts the next try at once. True when
        started."""
        ...

    def network_failure(self, failure: Any, host: str, place: str, detail: Optional[str] = None,
                        state_dir: Optional[str] = None) -> bool:
        """A look that cannot reach `host`: the one record of every place that meets it. False: not the network."""
        ...

    def network_recovered(self, host: str, state_dir: Optional[str] = None) -> None:
        """`host` answered a look: its "can't reach" records work again."""
        ...

    def steps_may_work(self, state_dir: str) -> None:
        """An update installed: the refused steps of the sessions may be on the lists now."""
        ...

    def after_update(self, state_dir: str, result: dict, running: Callable[[], str]) -> dict:
        """apply's answer, passed on; once the code was swapped, the dashboard is told to restart on the new code."""
        ...

    def notify(self, config: dict, text: str, group: Optional[str] = None, subtitle: Optional[str] = None) -> Any:
        """One notification, sent as it is: the automatic update's goes also with Notifications off (after hours it
        sends none: after_hours)."""
        ...

    def whats_new_seen(self, state_dir: str) -> Optional[str]:
        """The release What's new last showed, as the page kept it (ui.json's whatsNewSeen), else None."""
        ...
