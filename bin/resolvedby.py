"""Who resolved the reviewer's review threads since the mark: the author overrules a finding by resolving its thread, and
that is news (bin/watch-prs.py, the look)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402
from reviews.api import reviewthreads as _reviewthreads  # noqa: E402
my_threads, thread_marks = _reviewthreads.my_threads, _reviewthreads.thread_marks


def resolved_since(repo, number, seen, reviews, baselines):
    """The reviewer's threads that someone else resolved since the mark. GitHub does not say when a thread
    was resolved, so this compares with the resolved threads the mark saved. It asks GitHub only where that
    can matter: the reviewer had open threads at the mark, or wrote a review after it (a new thread). A mark
    from before marks kept threads gets the threads of now as its baseline (in `baselines`, saved by
    check_with_count), and nothing is reported for it. When the thread query fails (GraphQL has its own rate
    limit), this PR's threads wait for the next check and the saved ones stay; the rest still reports."""
    written = [r for r in reviews if r["user"]["login"] == repo["me"]   # a hold or a lock starts no thread
               and not prwatch.is_guard_ask(r) and not prwatch.is_lock(r)]
    known = seen.get("threads")
    if known is None and not written:
        baselines[str(number)] = (seen["at"], thread_marks([]))
        return []
    wrote_since = any((r.get("submitted_at") or "") > seen["at"] for r in written)
    if known is not None and not known["open"] and not wrote_since:
        return []
    try:
        threads = my_threads(repo, number)
    except Exception as failure:
        threads_not_read(repo, number, failure)
        return []
    if known is None:
        baselines[str(number)] = (seen["at"], thread_marks(threads))
        return []
    return [thread for thread in threads if thread["resolved"] and thread["by"] != repo["me"]
            and thread["id"] not in known["resolved"]]


def threads_not_read(repo, number, failure):
    """On stderr and in errors.log: the threads of one PR could not be read (GraphQL has its own rate limit)."""
    print(f"{repo['name']} PR {number}: review threads not read: {prwatch.one_line(failure)}", file=sys.stderr)
    prwatch.report("watcher", "warning", f"{repo['name']} PR {number}: review threads not read: {failure}",
                   fix_hint="Nothing to do: they are read again at the next check.", link=prwatch.pr_url(repo, number),
                   repo=repo["name"])


def resolved_reason(threads):
    """"lena resolved your comment on src/app.py", or "lena, mia resolved 3 of your comments"."""
    who = ", ".join(sorted({thread["by"] for thread in threads}))
    if len(threads) == 1:
        return f"{who} resolved your comment on {threads[0]['path']}"
    return f"{who} resolved {len(threads)} of your comments"
