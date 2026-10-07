"""The read of GitHub: the watched repos' PRs merged since now − merged_keep, after each check of the watcher, written
whole to <state_dir>/merged/read.json:

    {"<repo name>#<number>": {"repo" (the short name), "number", "title", "url", "author", "authorName", "mine",
                              "mergedAt", "mergedBy", "branch" (its head branch), "fork" (it lives in a fork),
                              "branchThere" (the branch is still on GitHub), "newCommits" ([{sha, title}]: pushed on
                              the branch after the merge, newest first), "moreCommits" (more than those)}}

One GraphQL search per host (a few when it watches many repos, or more than 100 merged); none with merged_keep 0. A
repo GitHub cannot search (renamed, gone, no access) makes it refuse the whole search: its repos are then searched one
by one, so only that one goes unread. A repo not read keeps its PRs as last read; the failure is one record in the
Errors panel, unless the check's own chip says it (not logged in, the rate limit, GitHub down, the host out of reach,
the repo missing)."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, github, log  # noqa: E402

FOLDER = "merged"
REPOS_AT_ONCE = 20                                     # repo: qualifiers per search
PAGES = 5                                              # of 100: a search reads 500 merged PRs at most
HISTORY = 6                                            # commits read from a branch's tip, its merged head among them
QUERY = """query($q: String!, $after: String) {
  search(query: $q, type: ISSUE, first: 100, after: $after) {
    pageInfo { hasNextPage endCursor } nodes { ... on PullRequest {
    number title url mergedAt isCrossRepository headRefName headRefOid
    repository { nameWithOwner } author { login ... on User { name } } mergedBy { login }
    headRef { target { oid ... on Commit { history(first: %d) { nodes { oid messageHeadline } } } } }
  } } }
}""" % HISTORY
SOURCE = "merged PRs"                                  # the Errors panel's name for this feature's failures
FAILED = "Merged PRs not read"
UNSEARCHABLE = "cannot be searched"                    # GitHub refusing a search that names a repo it cannot see
ONE_REPO = {"repo", "forbidden"}                       # a failure of one repo of the search: the others searched alone
SAID_BY_THE_CHECK = {"auth", "rate", "down", "offline"} | ONE_REPO   # the check's own chip says these: no record here
TIMEOUT = 30                                           # s: the check ends with this read, it never waits long


def path(state_dir):
    return os.path.join(state_dir, FOLDER, "read.json")


def keep(config):
    """merged_keep in seconds: how long a merged PR stays on the page; 0 (or anything not a number) shows none."""
    try:
        return max(0, int(config.get("merged_keep") or 0))
    except (TypeError, ValueError):
        return 0


def merged_at(entry):
    """When a PR (or its marks) says it merged, or None when it does not say."""
    try:
        return clock.parse_stamp(entry["mergedAt"])
    except (KeyError, TypeError, ValueError):
        return None


def read(state_dir):
    """{"<repo>#<number>": a merged PR as last read}."""
    return files.read_tables(path(state_dir))


def query(repos, since):
    """The search for some repos' PRs merged from `since` (a stamp)."""
    return " ".join(["is:pr", "is:merged", f"merged:>={since}", *(f"repo:{repo['repo']}" for repo in repos),
                     "sort:updated-desc"])


def commits(node):
    """([{sha, title}] pushed on the branch after the merge, newest first; more than those): the branch's history
    from its tip down to the PR's head as it merged. A branch pushed over (its merged head not in what was read) is
    all new."""
    tip = ((node.get("headRef") or {}).get("target") or {})
    history = ((tip.get("history") or {}).get("nodes")) or []
    found = []
    for commit in history:
        if commit.get("oid") == node.get("headRefOid"):
            return found, False
        found.append({"sha": str(commit.get("oid") or "")[:7], "title": commit.get("messageHeadline") or ""})
    return found, len(history) >= HISTORY


def entry(repo, node):
    """One merged PR of `repo` (its config entry) as the search answered it."""
    author = node.get("author") or {}
    new, more = commits(node)
    return {"repo": repo["name"], "number": node["number"], "title": node.get("title") or "", "url": node.get("url"),
            "author": author.get("login") or "ghost", "authorName": author.get("name") or None,
            "mine": author.get("login") == repo.get("me"), "mergedAt": node.get("mergedAt"),
            "mergedBy": (node.get("mergedBy") or {}).get("login"), "branch": node.get("headRefName"),
            "fork": bool(node.get("isCrossRepository")), "branchThere": node.get("headRef") is not None,
            "newCommits": new, "moreCommits": more}


def kind(text):
    """What a failed search means (core.github.failure_kind), GitHub's refusal of an unseen repo as "repo"."""
    return "repo" if UNSEARCHABLE in str(text).lower() else github.failure_kind(str(text))


def search(host, host_name, repos, since):
    """{"<repo>#<number>": entry} for some repos of one host: one search, page by page. Raises what gh raised."""
    by_name, prs, after = {repo["repo"].lower(): repo for repo in repos}, {}, None
    for _ in range(PAGES):
        found = host.github.gh(host_name, "api", "graphql", "-f", f"query={QUERY}", "-f", f"q={query(repos, since)}",
                               *(["-f", f"after={after}"] if after else []), timeout=TIMEOUT)
        result = ((found or {}).get("data") or {}).get("search") or {}
        for node in result.get("nodes") or []:
            repo = by_name.get(((node or {}).get("repository") or {}).get("nameWithOwner", "").lower())
            if repo and node.get("mergedAt"):
                prs[f"{repo['name']}#{node['number']}"] = entry(repo, node)
        page = result.get("pageInfo") or {}
        if not page.get("hasNextPage") or not page.get("endCursor"):
            break
        after = page["endCursor"]
    return prs


def read_part(host, host_name, repos, since, before):
    """({"<repo>#<number>": entry}, [(host, failure)]) for some repos of one host: one search, or each repo alone when
    one of them made GitHub refuse it. A repo not read keeps what was read before."""
    try:
        return search(host, host_name, repos, since), []
    except Exception as failure:
        text = log.one_line(failure, 200)
        if len(repos) > 1 and kind(text) in ONE_REPO:
            prs, failures = {}, []
            for repo in repos:
                found, missed = read_part(host, host_name, [repo], since, before)
                prs.update(found)
                failures += missed
            return prs, failures
        names = {repo["name"] for repo in repos}
        return {key: pr for key, pr in before.items() if pr.get("repo") in names}, [(host_name, text)]


def refresh(host, config, state_dir, at):
    """The check's turn (the host's check point): the merged PRs read again and written whole. Never raises. Its
    record in the Errors panel closes only once every search answered (or merged_keep is 0: nothing to read)."""
    try:
        seconds, where = keep(config), path(state_dir)
        if not seconds:                                   # 0: none shown, none read
            if os.path.exists(where):
                os.remove(where)
            host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
            return
        since = (clock.parse_stamp(at) - timedelta(seconds=seconds)).strftime(clock.STAMP)
        before, prs, failures, by_host = read(state_dir), {}, [], {}
        for repo in config.get("repos") or []:
            by_host.setdefault(repo["host"], []).append(repo)
        for host_name, repos in by_host.items():
            for start in range(0, len(repos), REPOS_AT_ONCE):
                found, missed = read_part(host, host_name, repos[start:start + REPOS_AT_ONCE], since, before)
                prs.update(found)
                failures += missed
        files.write_json(where, prs)
        told = [f"{name}: {text}" for name, text in failures if kind(text) not in SAID_BY_THE_CHECK]
        if told:
            host.report(SOURCE, "warning", f"{FAILED}: {'; '.join(told)}", fix_hint="The page keeps the merged PRs "
                        "it read last; the next check reads them again.", state_dir=state_dir, recovers=True)
        elif not failures:
            host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: the page keeps the last file
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)
