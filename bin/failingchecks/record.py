"""Each repo's failing checks and what the passes found, <state_dir>/failing-checks/<repo>.json:

    {"_look": {"at"}: its first look is done (it only noted what failed then),
     "<PR>": {"head": its head (7 characters), "author", "mine": yours (nothing goes to GitHub),
              "failing": [{name, required, url, at}]: its failing checks at that head, as the last check read them,
              "queued": [the checks a pass was queued for at that head],
              "reading": {head, names}: what the pass running now was given (checks-start),
              "found": {check name: {verdict, details, head, at}}: what a pass found, at the head it read,
              "posted": {where: "note" | "comment", id, block}: where its section is on GitHub, and its text,
              "reruns": {check name: {head, at, run, ok, why}}: your PR's check judged flaky, re-run once per head
              (bin/checktell.py)}}

Written by the watcher's check and by the pass's end, one writer at a time."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from failingchecks import words  # noqa: E402

FOLDER = "failing-checks"
LOOK = "_look"


def path(state_dir, repo_name):
    return os.path.join(state_dir, FOLDER, f"{repo_name}.json")


def read(state_dir, repo_name):
    """{"<PR>": its record, "_look": …}; {} when there is none."""
    return files.read_tables(path(state_dir, repo_name))


def of(state_dir, repo_name, number):
    return read(state_dir, repo_name).get(str(int(number))) or {}


def change(state_dir, repo_name, key, changes):
    """One entry (a PR's number, or LOOK) updated with `changes` (None: it goes), under the file's lock. Returns it."""
    where = path(state_dir, repo_name)
    with files.locked(where):
        data = files.read_tables(where)
        kept = None if changes is None else dict(data.get(str(key)) or {}, **changes)
        data.pop(str(key), None)
        files.write_json(where, {**data, **({str(key): kept} if kept is not None else {})})
    return kept


def forget(state_dir, repo_name, numbers):
    """The records of PRs not in `numbers` (closed or merged) go."""
    files.drop_keys(path(state_dir, repo_name),
                    [key for key in read(state_dir, repo_name) if key != LOOK and key not in {str(n) for n in numbers}])


def due(kept, head, failing):
    """The checks of `failing` (names) a pass was not queued for at `head` yet (kept: the PR's record)."""
    queued = (kept.get("queued") or []) if kept.get("head") == head else []
    return [name for name in failing if name not in queued]


def shown(kept):
    """[(name, required, verdict, details)]: the checks that fail at the record's head and a pass read at that head."""
    found = kept.get("found") or {}
    return [(check["name"], bool(check.get("required")), found[check["name"]]["verdict"],
             found[check["name"]]["details"])
            for check in kept.get("failing") or []
            if (found.get(check["name"]) or {}).get("head") == kept.get("head")]


def block(kept):
    """The PR's failing-checks section as it should read on GitHub now; "" when nothing fails that a pass read."""
    return words.section(kept.get("head") or "", [words.fold(*one) for one in shown(kept)])
