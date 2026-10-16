"""What a drop that shows nothing keeps off the page: while the pause is under a minute old (pause.unseen), the cards and
the check's health read as they did before it. The maintainer, 2026-10-15: show "Can't reach GitHub" only once a drop
has lasted a minute; a shorter one shows nothing."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
OFFLINE = "offline"                                    # core.github.failure_kind's: this Mac cannot reach the host
CARD_FAILED = ("error", "errorKind", "stale", "asOf", "failedAt")   # what cardread.kept adds to a repo it could not read


def cards(repos):
    """The repos, those whose read could not reach their host as their last good cards (or none), not greyed."""
    return [repo if repo.get("errorKind") != OFFLINE
            else dict({key: value for key, value in repo.items() if key not in CARD_FAILED}, error=None, stale=False)
            for repo in repos]


def health(found):
    """health.json's facts, a repo whose check could not reach its host as one that worked, and no host given up on."""
    repos = {name: entry if entry.get("ok") or entry.get("kind") != OFFLINE else dict(entry, ok=True, error=None,
                                                                                         kind=None)
             for name, entry in (found.get("repos") or {}).items()}
    return dict(found, repos=repos, unreachable={})
