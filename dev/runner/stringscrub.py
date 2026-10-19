"""The strings of tests/strings.sh, the check the commit hook and the suite run, put out of a queue item as it lands in
WORK.md, which that check reads: queue-add.py's items and the ones written straight into the inbox (inbox-apply.py).
2026-10-06: queued items quoting a repo's name failed a suite; 2026-10-19: the bug runner's queue commit was refused
for a home path and a team repo's name and it sat idle two days, then for one hand-written inbox item three hours."""
import os
import re


def strings_pattern(repo):
    """The pattern of <repo>/tests/strings.sh: read from it, so the two never differ. None without that file."""
    try:
        with open(os.path.join(repo, "tests", "strings.sh")) as f:
            return next((m.group(1) for m in map(lambda l: re.search(r'git grep \$mode -n -i -E "([^"]+)"', l), f) if m), None)
    except OSError:
        return None


def scrub(text, repo):
    """(text, how many): a home path becomes ~, a team repo "team-repo" (a number of the pattern "…")."""
    found = strings_pattern(repo)
    if not found:
        return text, 0
    text, count = re.subn(r"/Users/[^/\s`'\"]+", "~", text)    # a home path whatever the user, before the words are looked at
    done = 0

    def mark(m):                                          # the pattern's edges (the bare user id's) stay as they were
        nonlocal done
        done += 1
        word = m.group(0)
        lead = len(word) - len(word.lstrip("()[]{},;:. '\"/-"))
        tail = len(word) - len(word.rstrip("()[]{},;:. '\"/-"))
        return word[:lead] + ("…" if re.search(r"\d", word) else "team-repo") + word[len(word) - tail:]
    text = re.sub(found, mark, text, flags=re.I | re.M)
    return text, count + done


def said(count):
    """The queue.log line for <count> strings put out ('' for none)."""
    return f"scrubbed {count} personal or company string{'s' if count != 1 else ''} (tests/run.sh's check)" if count else ""
