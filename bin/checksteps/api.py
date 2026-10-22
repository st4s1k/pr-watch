"""The check's steps, a plugin (README.md beside it: what it takes, what it gives, the file it owns): the four steps of
each check and what each did, in one state file the header's panel draws.

register(host) hooks the point `check`: it ends the check's steps and settles the Jira row. The watcher and the Jira
read call the rest. The functions that need the host take it first. Each name is typed where it is defined;
tests/typecheck.py checks the types."""
import sys
from datetime import datetime
from typing import Any, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from checksteps import acts, changes, reads, steps  # noqa: E402
from core import jira  # noqa: E402
from tickets import api as tickets  # noqa: E402

FILE = steps.FILE
Line = Dict[str, Any]


def begin(state_dir: str, at: str) -> None:
    """A check starts at `at` (a stamp): GitHub runs, the other steps wait; the check before is kept as "last"."""
    steps.begin(state_dir, at)


def advance(state_dir: str, key: Optional[str], at: str, summary: str = "", lines: Iterable[Line] = (),
            state: str = "done", prs: Optional[List[Dict[str, Any]]] = None,
            extra: Optional[Dict[str, Any]] = None) -> None:
    """The running step ends (with its seconds, `summary` and `lines`: {text, amber}) and step `key` (github, cards,
    act, jira), if any, starts. prs: each PR's line of what changed, [{repo, number, said}]. extra: more to keep on
    the step, e.g. the read's {repos, atOnce}."""
    steps.advance(state_dir, key, at, summary, lines, state, prs, extra)


def changed(before: Dict[str, Any], after: Dict[str, Any], news: Iterable[Any]) -> List[Dict[str, Any]]:
    """Each PR's line of what changed between two reads of the cards ({repo name: cards}): [{repo, number, said}]
    for every PR of every repo, "no change" for none; news: (repo name, number, text) of the look's lines."""
    return changes.of(before, after, news)


def read_words(cards: Dict[str, Any], errors: Dict[str, Any], calls: Optional[Dict[str, Any]] = None,
               spans: Optional[Dict[str, Any]] = None) -> Tuple[str, List[Dict[str, Any]], List[Dict[str, Any]]]:
    """What the read of GitHub gave, for advance(): ("4 repos, 23 PRs", a line per repo, amber for one that failed, and
    each repo's time with its calls). cards: {repo name: cards read this check}; errors: {repo name: what failed};
    calls: {repo name: its gh calls}; spans: {repo name: (start, end) of its read}."""
    return reads.of(cards, errors, calls, spans)


def acted(host: Any, config: Dict[str, Any], state_dir: str, at: str, listing: Dict[str, Any]) -> None:
    """The act step ends: one line per switch and PR with what it did in this check, or waits for. listing: the
    background review sessions (background.listing)."""
    steps.advance(state_dir, None, at, "", acts.lines(host, config, state_dir, steps.started(state_dir) or at, listing))


def jira_done(state_dir: str, claimed: str, kept: Dict[str, Any], ended: Optional[str] = None) -> None:
    """The Jira read the check claimed at `claimed` is over: "N tickets", or its error. `kept`: the kept read."""
    failure = kept.get("error") if kept.get("failedAt") == claimed else None
    steps.jira_row(state_dir, claimed, "failed" if failure else "done",
                   str(failure) if failure else f"{len(kept.get('rows') or [])} tickets", ended, answer=True)


def shown(state_dir: str, now: datetime) -> Dict[str, Any]:
    """The file for the page: this check and the last, {} before the first check."""
    return steps.shown(state_dir, now)


def _ended(host: Any, config: Dict[str, Any], state_dir: str, at: str) -> None:
    """After a check: its steps are over, and the Jira row says "not set up", runs until the read this check claimed
    ends, or says "kept the last read" when it claimed none (the last read was fresh)."""
    steps.advance(state_dir, None, at, "", [], "skipped")     # a step still running: the check ended without it
    steps.end(state_dir, at)
    site = jira.site_of(config)
    if host.jira is not None and host.jira.login(site):
        claimed = (tickets.kept_read(state_dir).get("reading") or "") >= (steps.started(state_dir) or at)
        steps.jira_row(state_dir, at, *(("running", "") if claimed else ("skipped", "kept the last read")))
    else:
        steps.jira_row(state_dir, at, "skipped", "not set up")


def register(host: Any) -> None:
    """The point `check`: the last of the features, after My tickets launched its Jira read."""
    host.on("check", lambda config, state_dir, at: _ended(host, config, state_dir, at))
