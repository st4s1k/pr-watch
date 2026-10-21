"""The reference-repo files a private review read, and what changed in them since: the review's session notes each file
it read with `refs.py show` or `grep` and the commit (bin/refs/reads.py), and self-end keeps them in the record (READ:
{repo name: {path: commit}}). Each check fetches those repos (bin/selfrefs.py) and compares: a read file that the repo's
main changed since marks the review out of date (KEY: {"say": "architecture changed", "repos": {name: tip}, "at",
"queued"}), under the repo's own name, never "the architecture": a team's reference repo may be a shared library or an
API spec. The next check queues one short pass (bin/selfnews.py), which only asks whether that change contradicts the PR
(self-start's LINE, ONLY and TO in its start file); its end moves the read files to the new commit and drops the mark.
A change to other files marks nothing. With no reference repos set, nothing is recorded, checked or said.

Why: the maintainer, 2026-10-19: a PR is ready only when "it satisfies everything", "the latest status quo,
architecture + ticket + slack + jira corrections"."""
from __future__ import annotations

import shlex
import sys
from typing import Any, Callable, Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

KEY = "refsChanged"                                    # the record's mark: {"say", "repos", "at", "queued"}
READ = "refsRead"                                      # the record's reads: {repo name: {path: commit}}
ONLY = "refsOnly"                                      # a start file's: a short pass, only the change
TO = "refsTo"                                          # a start file's: the mark's repos, {name: tip}, this pass checks
LINE = ("pass: a short pass: only {say} since the last review, at this same head. Read only that change: {commands}. "
        "Ask one thing: does it contradict this PR? A finding for each contradiction, with a permalink at the new "
        "commit; else none. No \"earlier\", no \"fixed\", no \"acs\": the code's findings and the criteria stay as "
        "they are.")
ALSO = ("reference repos: {say} since the last review: also read that change: {commands}. Ask one thing of it: does it "
        "contradict this PR? A finding for each contradiction, with a permalink at the new commit.")

Reads = Dict[str, Dict[str, str]]                      # {repo name: {path: commit}}
Changed = Callable[[str, str, List[str]], List[str]]   # (repo name, since, paths) -> the paths changed since


def changes(read: Reads, tips: Dict[str, str], changed: Changed) -> Dict[str, str]:
    """{repo name: its tip} of the repos with a read file changed since the commit it was read at. A repo no longer
    configured (no tip) is left out; `changed` is refs.changed() on the config."""
    found: Dict[str, str] = {}
    for name, paths in read.items():
        tip = tips.get(name)
        for commit in sorted(set(paths.values())):
            if tip and commit != tip and changed(name, commit, [path for path, at in paths.items() if at == commit]):
                found[name] = tip
                break
    return found


def say_of(repos: Dict[str, str]) -> str:
    """"architecture changed, platform changed": each repo by its own name."""
    return ", ".join(f"{name} changed" for name in sorted(repos))


def marked(record: Optional[Dict[str, Any]]) -> bool:
    """A reference repo changed in a file this review read."""
    return bool((record or {}).get(KEY))


def words(record: Optional[Dict[str, Any]]) -> Optional[str]:
    """What changed, for the card ("architecture changed"), or None."""
    return ((record or {}).get(KEY) or {}).get("say") or None


def repos(record: Optional[Dict[str, Any]]) -> Dict[str, str]:
    """The mark's repos, {name: tip}."""
    return dict(((record or {}).get(KEY) or {}).get("repos") or {})


def spent(record: Optional[Dict[str, Any]]) -> bool:
    """Marked and queued, but a pass ended since the mark that did not check it (a pass on the text, say): the mark
    needs another short pass."""
    record = record or {}
    return (marked(record) and bool(record[KEY].get("queued"))
            and str(record.get("reviewedAt") or "") > str(record[KEY].get("at") or ""))


def unqueued(record: Optional[Dict[str, Any]]) -> bool:
    """Marked, and no short pass queued for the mark yet."""
    return marked(record) and not (record or {})[KEY].get("queued")


def fields(old: Dict[str, Any], draft: Dict[str, Any], reads: Reads, full: bool) -> Dict[str, Any]:
    """The record's READ and KEY after a pass. READ: a full pass's reads replace the earlier ones; any other adds to
    them, a newer commit replacing an older. A pass that checked the mark's repos (TO in its start file: the tips)
    moved every file it holds of them to that tip, and its mark is gone; any other pass keeps the earlier mark."""
    read: Reads = {} if full else {name: dict(paths) for name, paths in (old.get(READ) or {}).items()}
    for name, paths in reads.items():
        read.setdefault(name, {}).update(paths)
    checked: Dict[str, str] = draft.get(TO) or {}
    if not full:
        for name, tip in checked.items():
            if name in read:
                read[name] = {path: tip for path in read[name]}
    mark = None if checked else old.get(KEY)
    return {**({READ: read} if read else {}), **({KEY: mark} if mark else {})}


def commands(read: Reads, names: Dict[str, str], changed: Changed) -> List[str]:
    """`refs.py diff <repo> <commit> -- <paths>`: one per repo in `names` and commit its files were read at, over the
    files `changed` (refs.changed() on the config) reports changed since: a read file with no diff is not the change."""
    found = []
    for name in sorted(names):
        paths = read.get(name) or {}
        for commit in sorted(set(paths.values())):
            read_at = [path for path, at in sorted(paths.items()) if at == commit]
            files = " ".join(shlex.quote(path) for path in changed(name, commit, read_at))
            if files:
                found.append(f"refs.py diff {name} {commit} -- {files}")
    return found
