"""The branches on origin that name your tickets' keys: someone is on the ticket, a teammate or you before your PR.
Read at the first check after each Jira read that worked (read.json's "at" newer than the one these answer), from
every watched repo, and kept in <state_dir>/tickets/branches.json, written whole: {"read": the Jira read's "at" they
answer, "keys": {KEY: [{"repo", "branch"}]}}. A repo's branch names come from GitHub's GraphQL refs, PAGE at a time,
cut at PAGES pages. A repo that fails keeps the branches it had; its failure goes to the Errors panel, unless the
check's own chip says it (no login, the rate limit, GitHub or the network down). A branch names a key when the key
stands in it on its own, in any case: "ABC-123-void", "feature/abc-123"."""
from __future__ import annotations

import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, github, jirakey, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, read, search  # noqa: E402

FILE = "branches.json"
PAGE, PAGES = 100, 20                                  # branch names per call, calls per repo at most
SOURCE, FAILED = "My tickets", "My tickets' look for branches on origin failed"
AGAIN = "My tickets keeps the branches it found last; the next Jira read looks again."
SAID_BY_THE_CHECK = {"auth", "rate", "down", "offline"}
QUERY = """query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) { refs(refPrefix: "refs/heads/", first: %d, after: $after) {
    pageInfo { hasNextPage endCursor } nodes { name } } }
}""" % PAGE
ONE = """query($owner: String!, $name: String!, $key: String!) {
  repository(owner: $owner, name: $name) { refs(refPrefix: "refs/heads/", query: $key, first: %d) { nodes { name } } }
}""" % PAGE                                            # one key's: GitHub's loose match, then naming() as fresh()'s


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def kept(state_dir: str) -> dict:
    """{KEY: [{"repo", "branch"}]} as last found, {} before the first look."""
    return files.read_json(path(state_dir)).get("keys") or {}


def names(host: Host, repo: dict) -> list:
    """Every branch name of one watched repo ({name, repo: "owner/name", host}), PAGES pages at most. Raises what gh
    raised."""
    owner, name = repo["repo"].split("/", 1)
    found, after = [], None
    for _ in range(PAGES):
        asked = ["api", "graphql", "-f", f"query={QUERY}", "-f", f"owner={owner}", "-f", f"name={name}"]
        page = host.github.gh(repo["host"], *asked, *(["-f", f"after={after}"] if after else []))
        refs = (((page or {}).get("data") or {}).get("repository") or {}).get("refs") or {}
        found += [node["name"] for node in refs.get("nodes") or [] if node and node.get("name")]
        more = refs.get("pageInfo") or {}
        if not more.get("hasNextPage") or not more.get("endCursor"):
            break
        after = more["endCursor"]
    return found


def naming(key: str, branches: list) -> list:
    """The branches that name `key` on its own, in any case: not "ABC-1230", not "XABC-123" (core/jirakey.py)."""
    alone = jirakey.standing(re.escape(key))
    return [branch for branch in branches if alone.search(branch)]


def one(host: Host, config: dict, state_dir: str, key: str) -> list:
    """Start looks again at one ticket's branches, in every watched repo, one call each: [{"repo", "branch"}], kept
    for the row. A repo that fails keeps what the last look found there; nothing is reported (the row's look after the
    next Jira read says it). Never raises."""
    had, found = kept(state_dir).get(key) or [], []
    for repo in config.get("repos") or []:
        owner, name = repo["repo"].split("/", 1)
        try:
            page = host.github.gh(repo["host"], "api", "graphql", "-f", f"query={ONE}", "-f", f"owner={owner}",
                                  "-f", f"name={name}", "-f", f"key={key}")
        except Exception:                                 # gh failed: this repo keeps what it had
            found += [one for one in had if one.get("repo") == repo["name"]]
            continue
        refs = (((page or {}).get("data") or {}).get("repository") or {}).get("refs") or {}
        listed = [node["name"] for node in refs.get("nodes") or [] if node and node.get("name")]
        found += [{"repo": repo["name"], "branch": branch} for branch in naming(key, listed)]
    try:
        with files.locked(path(state_dir)):
            data = files.read_json(path(state_dir))
            keys = {**(data.get("keys") or {}), key: found}
            files.write_json(path(state_dir), {**data, "keys": {name: named for name, named in keys.items() if named}})
    except OSError:                                       # a full disk: Start still goes by what it found
        pass
    return found


def fresh(host: Host, config: dict, state_dir: str) -> dict:
    """Looks again when the kept Jira read is newer than the last look and has tickets not done (a Done one's branches
    are never looked for); the branches kept after. Never raises: a check goes on."""
    jira = read.kept(state_dir)
    keys = [row["key"] for row in search.not_done(jira.get("rows") or [])]
    before = files.read_json(path(state_dir))
    repos = config.get("repos") or []
    if not keys and jira.get("at") and before.get("keys"):   # every ticket Done now: their branches go
        try:
            files.write_json(path(state_dir), {"read": jira["at"], "keys": {}})
        except OSError:                                   # a full disk: the next read tries again
            pass
        return {}
    if not keys or not repos or not jira.get("at") or before.get("read") == jira["at"]:
        return before.get("keys") or {}
    found, failures, had = {}, [], before.get("keys") or {}
    for repo in repos:
        try:
            listed = names(host, repo)
            mine = {key: [{"repo": repo["name"], "branch": branch} for branch in naming(key, listed)] for key in keys}
        except Exception as failure:                      # gh failed: this repo keeps what it had
            failures.append((repo["name"], log.one_line(failure, 200)))
            mine = {key: [one for one in had.get(key) or [] if one.get("repo") == repo["name"]] for key in keys}
        for key, named in mine.items():
            if named:
                found.setdefault(key, []).extend(named)
    try:
        files.write_json(path(state_dir), {"read": jira["at"], "keys": found})
    except OSError as failure:                            # a full disk: the row keeps the last file
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", fix_hint=AGAIN, state_dir=state_dir,
                    recovers=True)
        return found
    told = [f"{name}: {text}" for name, text in failures if github.failure_kind(text) not in SAID_BY_THE_CHECK]
    if told:
        host.report(SOURCE, "warning", f"{FAILED}: {'; '.join(told)}", fix_hint=AGAIN, state_dir=state_dir,
                    recovers=True)
    elif not failures:
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    return found
