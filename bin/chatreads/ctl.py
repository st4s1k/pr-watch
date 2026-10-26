"""pr-watch-ctl.sh's reading words for a chat's session, one table:
    code <repo> <pattern> [-- <path>...] | code <repo> show <path>   git grep, or one file, at origin's main
    board [open] | board <words>                                      the open tickets, or a search by words
    prs [all|<repo>]                                                  the open PRs
    pr-checks <repo> <number>                                         one PR and its failing checks
Exit 2 for words that are not these (a repo that is none, a path or number that is not one), exit 1 for what git, GitHub
or Jira answered badly, and for a search with no match. Nothing here writes to Jira, GitHub or a work tree."""
import sys
from typing import Any, Callable, Dict, List, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chatreads import board, code, prs  # noqa: E402
from core import jira  # noqa: E402

USAGE = ("usage: pr-watch-ctl.sh code <repo> <pattern> [-- <path>...] | code <repo> show <path> | board [open] | "
         "board <words> | prs [all|<repo>] | pr-checks <repo> <number>")
WORDS: Dict[str, Callable[[Any, Mapping[str, Any], List[str], Any], int]] = {
    "code": code.run, "board": board.run, "prs": prs.run, "pr-checks": prs.checks}


def main(host: Any, argv: List[str], reads: Any) -> int:
    """Runs one word on the host; returns the exit code. reads: the GitHub reads (open_prs, pr, failing)."""
    if not argv or argv[0] not in WORDS:
        print(USAGE, file=sys.stderr)
        return 2
    try:
        return WORDS[argv[0]](host, host.config(), list(argv[1:]), reads)
    except ValueError as why:
        print(why, file=sys.stderr)
        return 2
    except (jira.Failed, RuntimeError) as why:
        print(f"{argv[0]}: {why}" + (f" ({why.detail})" if getattr(why, "detail", "") else ""), file=sys.stderr)
        return 1
