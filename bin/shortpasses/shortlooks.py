"""The short passes' looks (shortpass.py), a step of the watcher's check (bin/pr-watchd.py) after every repo was read
and before the review starts: each kind's look() at each repo, on what of the check's reads it takes (its READS).
Each finds in code what may need a short pass, says it in one event line and puts the pass in line, decided as an
event (shortevent.py). Something on GitHub changes only where gh posts as you. Never stops the check: a failure is
one error record per repo and look, closed once it works again."""
from __future__ import annotations

import sys
import traceback
from typing import Any, Callable, Dict, Optional, Set, Tuple, cast

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from core.log import one_line  # noqa: E402
from settings import api as settings  # noqa: E402
from shortpasses import shortpass  # noqa: E402
from shortpasses.top import Top  # noqa: E402


def run(host: Host, top: Top, config: Dict[str, Any], reads: Dict[str, Dict[str, Any]], background_on: bool,
        ran_ok: Set[str], full_list: Set[str], event: Callable[[str], Any], swapped: Callable[[], Any],
        at: str) -> None:
    """Each look on each repo the check read well. reads: {"prs": {repo name: its open PRs}, every repo, "cards":
    {repo name: its cards read now}, those read well}; background_on: background sessions run; ran_ok: the check's
    steps that worked ("<repo> watch", "<repo> login"); full_list: the repos whose PR list came back full (older PRs
    may be missing: none is forgotten); event(line): one events.log line; swapped(): ends the check when an update
    swapped the code meanwhile; at: the check's time stamp."""
    switches = cast(Dict[str, Any], settings.reread(host, config))   # the switches as they are now
    for key, kind in shortpass.modules().items():      # each kind's look: its module's look(), FAILED and READS

        def queue(repo: Dict[str, Any], number: int, lines: Optional[int], why: Optional[str], data: Any,
                  private: bool, key: str = key) -> None:
            if background_on or not why:
                top.put_in_line(config, switches, repo, number, lines, why, private, {key: data})

        for repo in config["repos"]:
            title = repo["name"]
            if f"{title} watch" not in ran_ok or title not in reads[kind.READS]:
                continue
            _, now_repo = cast(Tuple[Any, Optional[Dict[str, Any]]], settings.reread(host, config, repo))
            try:                                       # its Auto review and rules as they are now
                for line in kind.look(switches, now_repo or repo, reads[kind.READS][title], background_on,
                                      posts=f"{title} login" in ran_ok, forget=title not in full_list, queue=queue,
                                      log=event):
                    host.log(config["state_dir"], line)
                host.recovered(kind.SOURCE, f"{title}: {kind.FAILED}", state_dir=config["state_dir"], repo=title)
            except Exception as failure:
                swapped()
                host.report(kind.SOURCE, "warning", f"{title}: {kind.FAILED}",
                            detail=f"{one_line(failure)}\n{traceback.format_exc()}", fix_hint="Nothing was posted; "
                            "reviews go on. It is tried again at the next check.", state_dir=config["state_dir"],
                            at=at, repo=title, recovers=True)
