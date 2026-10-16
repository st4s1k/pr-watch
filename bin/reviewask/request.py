"""One review requested on GitHub: `gh api -X POST repos/<owner>/<name>/pulls/<n>/requested_reviewers`. GitHub asks
the person again when they reviewed already. GitHub's own refusal (a login that is no collaborator, a bot, someone
gone) is told apart from no answer (the network, GitHub down, the rate limit, the login), as Merge tells them apart:
the one refused is skipped, no answer raises and the next check tries again."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402


def review(host, repo, number, login):
    """True when GitHub asked them, False when it refused; raises when it did not answer."""
    try:
        host.github.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/pulls/{number}/requested_reviewers",
                       "-f", f"reviewers[]={login}")
    except RuntimeError as failure:
        if github.failure_kind(str(failure)) in github.UNANSWERED:
            raise
        return False
    return True
