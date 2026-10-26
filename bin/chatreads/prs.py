"""prs: the open PRs of one repo or all, and pr-checks: one PR and the checks failing on it. GitHub is read through
`reads` (bin/chatreadsctl.py: prwatch.open_prs, gh pr view, cardread.checks_of)."""
import re
import sys
from typing import Any, List, Mapping

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chatreads.repos import repo_of, said  # noqa: E402

NUMBER = re.compile(r"[0-9]{1,7}")


def line_of(repo: Mapping[str, Any], pr: Mapping[str, Any]) -> str:
    """"api #7 · Fix the refund · ana · fix/refund", with "· draft" for a draft."""
    return " · ".join([f"{repo['name']} #{pr['number']}", said(pr.get("title")),
                       said((pr.get("author") or {}).get("login")), said(pr.get("headRefName"))]
                      + (["draft"] if pr.get("isDraft") else []))


def run(host: Any, config: Mapping[str, Any], rest: List[str], reads: Any) -> int:
    """prs [all|<repo>]: one line per open PR; a repo that cannot be read is said on stderr and the others go on."""
    if len(rest) > 1:
        raise ValueError("prs takes all or one repo")
    repos = [repo_of(config, rest[0])] if rest and rest[0] != "all" else list(config.get("repos") or [])
    failed = 0
    for repo in repos:
        try:
            found = reads.open_prs(repo)
        except RuntimeError as why:
            print(f"prs: {repo['name']}: {why}", file=sys.stderr)
            failed = 1
            continue
        print("\n".join(line_of(repo, pr) for pr in found) if found else f"{repo['name']}: no open PRs")
    return failed


def checks(host: Any, config: Mapping[str, Any], rest: List[str], reads: Any) -> int:
    """pr-checks <repo> <number>: the PR (title, author, branch, state, link), then its failing checks."""
    if len(rest) != 2 or not NUMBER.fullmatch(rest[1]):
        raise ValueError("pr-checks takes a repo and a PR number")
    repo, number = repo_of(config, rest[0]), int(rest[1])
    pr = reads.pr(repo, number)
    print(" · ".join([f"{repo['name']} #{number}", said(pr.get("title")), said((pr.get("author") or {}).get("login")),
                      said(pr.get("headRefName")), said(pr.get("state")), said(pr.get("url"))]))
    failing = reads.failing(repo, number)
    for check in failing:
        print(f"failing: {said(check['name'])}{' (required)' if check.get('required') else ''} {check.get('url') or ''}".rstrip())
    if not failing:
        print("no failing checks")
    return 0
