"""Each repo's failing checks and what the passes found, <state_dir>/failing-checks/<repo>.json:

    {"_look": {"at"}: its first look is done (it only noted what failed then),
     "<PR>": {"head": its head (7 characters), "author", "mine": yours (nothing goes to GitHub),
              "failing": [{name, required, url, at}]: its failing checks at that head, as the last check read them,
              "queued": [the checks a pass was queued for at that head],
              "tried": {check name: its failure's at}: the failure each queued pass was for (your PR: a later one,
              a new attempt or run on the same head, is due again),
              "reading": {head, names, failed: {name: at}}: what the pass running now was given (checks-start),
              "found": {check name: {verdict, details, failingTest, head, at, failed}}: what a pass found (the test
              its "What failed" names first: findings.failing_test()), at the head and the failure it read,
              "posted": {where: "note" | "comment", id, block}: where its section is on GitHub, and its text,
              "reruns": {check name: {head, at, run, ok, why, by}}: your PR's red required check, re-run once per head
              (bin/checksession/due.py; by "you": your press, dashboard/checkrerun.py)}}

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


def at_head(kept, head):
    """(queued, tried) of the PR's record while it is at `head`; ([], {}) once it moved."""
    return (kept.get("queued") or [], kept.get("tried") or {}) if kept.get("head") == head else ([], {})


def latest(failing):
    """{name: when its latest failure ended} of failing checks ({name, at}), in their order; one job of two workflows
    (two of one name): the later."""
    found = {}
    for check in failing:
        found[check["name"]] = max(str(check.get("at") or ""), found.get(check["name"], ""))
    return found


def due(kept, head, failing, again=False):
    """The names of the checks of `failing` ({name, at}) a pass was not queued for at `head` yet (kept: the PR's
    record), once each; again (your PR): also one that failed anew since its pass was queued."""
    queued, tried = at_head(kept, head)
    return [name for name, at in latest(failing).items() if name not in queued or again and anew(at, tried.get(name))]


def marked(kept, head, failing, fresh):
    """The record's "queued" and "tried" once the checks `fresh` (due()) went in line at `head`."""
    queued, tried = at_head(kept, head)
    ended = latest(failing)
    return {"queued": queued + [name for name in fresh if name not in queued],
            "tried": dict(tried, **{name: ended[name] for name in fresh})}


def anew(at, since):
    """True when a failure that ended at `at` came after `since` (the failure a pass was queued for or read): a new
    attempt or run on the same head. since None (none known): False."""
    return since is not None and str(at or "") > str(since)


def required(failing):
    """The checks of `failing` that GitHub requires: only they get a pass and show (one not required blocks no merge;
    the maintainer: "CI red should ignore PR size labeler, its non blocking")."""
    return [check for check in failing or [] if check.get("required")]


def shown(kept):
    """[(name, verdict, details)]: the required checks that fail at the record's head and a pass read at that head."""
    found = kept.get("found") or {}
    return [(check["name"], found[check["name"]]["verdict"], found[check["name"]]["details"])
            for check in required(kept.get("failing"))
            if (found.get(check["name"]) or {}).get("head") == kept.get("head")]


def block(kept):
    """The PR's failing-checks section as it should read on GitHub now; "" when nothing fails that a pass read."""
    return words.section(kept.get("head") or "", [words.fold(*one) for one in shown(kept)])
