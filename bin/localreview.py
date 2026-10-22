#!/usr/bin/python3
"""Review before the push: the review that answers your session (bin/threadreview.py) reads your fixes in your checkout
before you push them, so you push once. The maintainer: "fix locally until the reviewer is satisfied".

- read: your session said "fixed locally" (or Auto-fix staged it), and its reply named where the fix is (checked as it
  was sent: bin/fixplace.py): a folder (`reply … --folder`, or the folder a reply that says fixed ran in) or a diff
  (`reply … --diff`); its word that it fixed a teammate's comment (`comment … fixed`) names it the same way, carried in
  the "fixed locally c<id>" message to the review (bin/teamcarry.py). The review reads only what each
  such reply of your session since the review names (sent()), never a folder no reply named: the session that made
  the fix knows where it is, a guess does not. A folder (check(): a clone or worktree of the PR's repo with that head): against the head it
  reviewed, git status, the commits since that head, and the diff, with `git -C <that folder>` and nothing that writes
  (no optional locks: not even the index's stat cache); with another branch checked out, the commits of its copy of the
  PR's branch, moved off that head (`git diff <head> refs/heads/<branch>`). A diff: read as sent; the read's "folder" is
  then SENT, and landed() reads the push in pr-watch's own clone. No such reply, or a folder that no longer holds the
  fix: nothing is read, and the review asks your session where its fix is (ASK). It keeps the work's patch id (git
  patch-id --verbatim) in the private review's record (bin/selfreview.py): "local": {"head", "patch", "folder" (where it
  was read: that folder, or SENT), "lines" (per file, the lines the work changed: [[first, last], …]), "at", "answered"
  (the findings the review marked, raised or gave a verdict since: note_answer())}. Only after a read may the review
  mark a finding "fixed locally" (bin/selfmark.py); done comes with the push.
- add: a new finding the review raises in that work, only on a line it changed (the recheck rule): "local": true.
- landed(): a push of a PR of yours, seen by the watcher (news()) or by a reader (record_at(): the My PRs card,
  Review now, with automatic review off too). When its change over the head reviewed is the work the review last read
  (the same patch id) and the review answered each open finding after that read (unanswered()), the record moves to
  the new head with no new pass (selfcarry.move(), "carried": {"from", "at", "local": true}: "reviewed before the
  push" on the card, its summary "At <head read>, before the push: …"): its findings fixed locally are done, the
  others keep their marks, their lines moved. The change is `git diff <head reviewed> <new head>`, whatever the
  commits: a new commit on top, or the PR's commit amended with the fixes and force-pushed. A push Auto-push asked
  your session for is noted on the card too (bin/pushseen.py). Any other push drops the read and is reviewed again,
  as always, unless it only rebased the PR (bin/selfcarry.py's carried(): the review moves with it).

    localreview.py read <repo> <pr> [<id>]
    localreview.py add <repo> <pr> <file> <line> "<problem>" ["<fix>"]
"""
import hashlib
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import git as coregit  # noqa: E402
from devsession.api import devsession  # noqa: E402
from myprs.api import difflines  # noqa: E402
import prwatch  # noqa: E402
import pushseen  # noqa: E402
import selfcarry  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
from core.files import locked  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

SUMMARY_OF = re.compile(r"At [0-9a-f]{7}, before the push: ")   # before_the_push()'s words
SHOWN = 200_000                                        # characters of the diff printed at most; its patch id takes all
READS = {"GIT_OPTIONAL_LOCKS": "0", "GIT_TERMINAL_PROMPT": "0"}
SENT = "the diff sent with the reply"                  # the record's "folder" of work read from your session's reply
REVIEWED = "the head reviewed"                         # check()'s name for the head a fix is on, in its refusals
UNNAMED = "no reply of your session since the review names where its fix is"
ASK = "Ask your session, in your reply, to say where its fix is: --folder <its worktree> or --diff <file>"
DIFF = ("diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-relative", "--src-prefix=a/", "--dst-prefix=b/")
#        the same for the work read and for the push, whatever your git config says of prefixes, colours or tools


def git(folder, *args, stdin=None):
    """(return code, output) of one git read in `folder`: its output whole, or its error on one line."""
    done = prwatch.outside(["git", "-C", folder, *args], timeout=60, input=stdin,
                           env=dict(os.environ, **coregit.AUTH, **READS))   # pr-watch's clone fetches what it reads
    return done.returncode, done.stdout if done.returncode == 0 else prwatch.one_line(done.stderr or done.stdout, 200)


def patch_id(folder, diff):
    """The diff's patch id, whitespace and all (the same change, the same id, wherever its lines sit), "" for no
    change. A diff git takes as no patch (a description fix has no `diff --git` header) is still a change: the hash of
    its text, marked "text-"."""
    if not diff.strip():
        return ""
    code, out = git(folder, "patch-id", "--verbatim", stdin=diff)
    return out.split()[0] if code == 0 and out.split() else "text-" + hashlib.sha1(diff.encode()).hexdigest()


def current(record):
    """True when the review read your local work against the head it reviewed and found a change there."""
    local = (record or {}).get("local") or {}
    return bool(local.get("patch")) and local.get("head") == (record or {}).get("head")


def stale(config, repo_name, number, record):
    """True when a reply of your session sent a diff or folder after the review's read: the read is of older work."""
    read_at = str((record or {}).get("local", {}).get("at") or "")
    return any(str(message.get("at") or "") > read_at for message in sent(config, repo_name, number, record))


def note_answer(record, finding, by_review):
    """`finding` was just marked, raised or given a verdict in `record`: while a read is current, the review's word is
    its answer after that read; the person's mark on the card takes that answer back. True when `record` changed."""
    if not current(record):
        return False
    said = record["local"].get("answered") or []
    if by_review == (finding in said):
        return False
    record["local"]["answered"] = [*said, finding] if by_review else [key for key in said if key != finding]
    return True


def note_verdict(config, repo_name, number, finding, answers):
    """The review's verdict on your session's answer about `finding` (bin/settlefinding.py): its answer after the read
    too (`answers`), but for an agreed fix, which your session builds and the review marks only once it read it."""
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        record = selfreview.read(config, repo_name, number)
        if record and note_answer(record, finding, answers):
            prwatch.write_json(path, record)


def unanswered(config, repo_name, number, record):
    """The ids of the findings about the code still open that the review did not answer after its read (note_answer()).
    Not among them: one about the PR's title or description (the work read never changes it), and one gone to the
    person (bin/settle/: the review answers it no more)."""
    said = (record.get("local") or {}).get("answered") or []
    findings = [item for item in record.get("findings") or [] if isinstance(item, dict)]
    yours = settle.calls(findings, settle.of(config["state_dir"], repo_name, number))
    return [str(item.get("id")) for item in findings if item.get("file") and not item.get("mark")
            and str(item.get("id")) not in said + yours]


def before_the_push(summary, head):
    """The summary of a review carried over by a push of the work it read: its words are of `head`'s code, not of the
    push (its "this head", a test run of the "same patch"), said once."""
    if SUMMARY_OF.match(summary):
        return summary
    return f"At {head[:7]}, before the push: {summary}"


def tip(folder, ref):
    """The commit `ref` names in `folder`, "" when there is none."""
    code, out = git(folder, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    return "" if code else out.strip()


def has(folder, commit):
    """True when `folder` holds `commit`."""
    return not git(folder, "cat-file", "-e", f"{commit}^{{commit}}")[0]


def check(config, folder, repo_name, review, head_name=REVIEWED):
    """(the top of `folder`, what to read there, where the PR's branch sits there, in words) when `folder` can hold your
    session's fix of the PR: a clone or worktree of its repo that holds the head reviewed (or the head the fix is on,
    called head_name), with the PR's branch checked out ("HEAD": the files there), or with its copy of that branch
    moved off that head (refs/heads/<branch>: its commits), not behind it. Else (None, None, why not). The reply and
    comment commands check the folder they name with it (bin/fixplace.py), and the read checks it again."""
    if not os.path.isdir(folder):
        return None, None, f"{folder} is gone"          # a worktree removed since your session named it
    clones = dict(config, session_list=True)            # the origin check, whatever the hook's switch says
    repo, (code, top) = prwatch.session_repo(clones, folder), git(folder, "rev-parse", "--show-toplevel")
    if not repo or repo["name"] != repo_name or code:
        return None, None, f"{folder} is not a clone of {repo_name}"
    name, head, top = review.get("branch") or "", review["head"], top.strip()
    if not name:
        return None, None, f"the review of {repo_name} names no branch to read in {top}: only a diff can carry the fix"
    branch = devsession.branch_of(folder)
    ref = "HEAD" if branch == name else f"refs/heads/{name}"
    at = tip(folder, ref)
    said = (f"{top} is on {name} at {at[:7]}" if ref == "HEAD" else
            f"{top} is on {branch or 'no branch'}, not on the PR's {name}"
            + (f"; its {name} is at {at[:7]}" if at else ""))
    if ref != "HEAD" and at in ("", head):
        return None, None, said + (f", {head_name}" if at else "")
    if not has(folder, head):
        return None, None, f"{top} has no {head[:7]}, {head_name} (a git fetch there brings it)"
    if at != head and not git(folder, "merge-base", "--is-ancestor", at, head)[0]:
        return None, None, f"{said}, behind {head_name} (a git pull there brings it)"   # a copy never pulled
    return top, ref, said + (f", {head_name}" if at == head else "")


def sent(config, repo_name, number, review):
    """Each reply of your session to the review that named where its fix is, oldest first: a diff (`reply … --diff`) or
    a folder (`reply … --folder`, or the folder a reply that says fixed ran in: bin/fixplace.py), or the "fixed locally
    c<id>" message of a comment it said fixed (`comment … fixed`, the same way: bin/teamcarry.py), since the review came
    to its head (the start of the pass that read it, its "passStartedAt", else its "reviewedAt"; or a carry's "at" since: a
    fix pushed is in that head: a reply sent while the pass ran names a fix it did not read); [] for none. A folder named
    twice is read once, by its newest reply. A word on a failing check goes to no review: never this. Only what the
    review was handed (before the thread's "given" for it, or one that went to it) is read: a reply still waiting is
    left for the next read."""
    since = max(str(review.get("passStartedAt") or review.get("reviewedAt") or ""), str((review.get("carried") or {}).get("at") or ""))
    entry = thread.of(config["state_dir"], repo_name, number)
    handed = (entry.get("given") or {}).get(thread.REVIEW, 0)
    words = [message for index, message in enumerate(entry.get("log") or [])
             if (index < handed or message.get("went")) and message.get("kind") == thread.REPLY and message.get("from") == thread.YOU
             and message.get("to") == thread.REVIEW and str(message.get("at") or "") >= since]
    replies = [message for message in words if str(message.get("diff") or "").strip() or message.get("folder")]
    if replies and replies[-1] is not words[-1] and replies[-1].get("diff") and not replies[-1].get("folder"):
        # a diff is read only while it is the newest word: a later word (a "read again") reads the session's worktree
        import devhands                                  # here: its import is heavy
        tree = devhands.worktree_path(config, repo_name, number)
        if os.path.isdir(tree):
            return [dict(words[-1], folder=tree, diff=None)]
    return [message for index, message in enumerate(replies)
            if message.get("diff") or not any(later.get("folder") == message["folder"] and not later.get("diff")
                                              for later in replies[index + 1:])]


def in_folder(pr, folder, ref, head, branch):
    """(the read's first lines, its diff's title, where the rest is when it is cut) of the work in `folder` (check()'s
    `ref` there)."""
    files = ref == "HEAD"                                # the PR's branch checked out there: its files, staged or not
    status = git(folder, "status", "--short", "--branch")[1] if files else (
        f"{branch} is not checked out there: only its commits are read, not the files there")
    commits = git(folder, "log", "--oneline", f"{head}..{ref}")[1]
    untracked = [row[3:] for row in status.splitlines() if row.startswith("?? ")]
    return ([f"{pr}: the local work in {folder} (branch {branch}) against {head[:7]}, the head reviewed. "
             "Read only: nothing was written there.", "status:", status.rstrip(),
             f"commits since {head[:7]}: " + (f"\n{commits.rstrip()}" if commits.strip() else "none")]
            + ([f"not in the diff (untracked: a git add there brings them in): {', '.join(untracked)}"]
               if untracked else []),
            f"git diff {head[:7]}" + ("" if files else f" {ref}"),
            "read the files themselves for the rest" if files else f"the rest is in the commits on {branch}")


def from_reply(pr, message, head, branch):
    """(the read's first lines, its diff's title, where the rest is when it is cut) of the diff your session sent with
    its reply (sent())."""
    return ([f"{pr}: the local work is {SENT} by {message.get('who') or 'your session'} at {message.get('at')}"
             f"{' for ' + ', '.join(message['ids']) if message.get('ids') else ''} (branch {branch}), against {head[:7]}, the head reviewed. Read only."],
            f"{SENT} at {message.get('at')}", "the rest is not shown")


def in_place(config, repo_name, pr, review, message):
    """((the folder or SENT, the work's diff against the head reviewed, the read's first lines, its diff's title, where
    the rest is), where it was read, in words) of the fix `message` names (sent()); (None, why not) when its folder
    does not hold it now."""
    head, branch = review["head"], review.get("branch")
    if message.get("diff"):              # read as git()'s text reads a push (a \r\n is \n), with the newline say() took
        return (SENT, re.sub(r"\r\n?", "\n", message["diff"]) + "\n", *from_reply(pr, message, head, branch)), SENT
    folder, ref, said = check(config, message["folder"], repo_name, review)
    code, diff = git(folder, *DIFF, head, *([] if ref == "HEAD" else [ref]), "--") if folder else (0, "")
    if not folder or code:
        return None, f"{said}, but git diff {head[:7]} there failed: {diff}" if folder else said
    return (folder, diff, *in_folder(pr, folder, ref, head, branch)), said


def read(config, repo_name, number, only=""):
    """`localreview.py read`: (exit code, what the review reads) of your local work on the PR, against the head it
    reviewed: each fix your session's replies name (sent()), one diff per reply, in its folder (check()) or its diff, never a
    folder no reply named; with `only` (a comment or finding id): just the replies that name it; keeps the work's patch id, its changed lines and where it was read in the record."""
    review = selfreview.read(config, repo_name, number) or {}
    if not review.get("head"):
        return 1, f"{repo_name} #{number}: no private review to read the local work against"
    pr, head, messages = f"{repo_name} #{number}", review["head"], [
        message for message in sent(config, repo_name, number, review) if not only or only in message.get("ids", [])]
    places, skipped, looked = [], [], UNNAMED
    for message in messages:
        place, looked = in_place(config, repo_name, pr, review, message)
        if place:
            places.append(place)
        else:
            skipped.append(looked)
    if not places:
        return 1, f"{pr}: the local work was not read: {looked}. {ASK}"
    folder = places[-1][0]
    per_place = [difflines.changed(place[1]) for place in places]
    # a later diff over a file an earlier one changed is the whole change so far (`git diff --staged` is): the earlier
    # one is shown but not counted twice, or the patch id never matches the push's
    kept_parts = [index for index, found in enumerate(per_place)
                  if not any(found.keys() & later.keys() for later in per_place[index + 1:])]
    diff = "".join(places[index][1] for index in kept_parts)
    patch = patch_id(HERE if folder == SENT else folder, diff)
    lines = {name: found for index in kept_parts for name, found in per_place[index].items()}
    path = selfreview.record_path(config, repo_name, number)
    with locked(path):
        kept = selfreview.read(config, repo_name, number) or {}
        if kept.get("head") != head:
            return 1, f"{repo_name} #{number}: a new private review came meanwhile: read again"
        before = kept.get("local") or {}
        kept["local"] = {"head": head, "patch": patch, "folder": folder, "lines": lines,
                         "at": prwatch.clock().strftime(prwatch.STAMP)}
        if before.get("answered") and (before.get("head"), before.get("patch")) == (head, patch):
            kept["local"]["answered"] = before["answered"]       # the same work read again: its answers hold
        prwatch.write_json(path, kept)
    spans = "; ".join(f"{name} " + ", ".join(f"{a}-{b}" if b > a else str(a) for a, b in found)
                      for name, found in lines.items())
    shown = [line for _, part, said, title, rest in places
             for line in said + [f"diff ({title}):", part[:SHOWN].rstrip()]
             + ([f"… cut at {SHOWN} characters: {rest}"] if len(part) > SHOWN else [])]
    return 0, "\n".join(
        [f"not read: {why}" for why in skipped]
        + ([f"lines changed: {spans}"] + shown
           + [f"kept: patch {patch[:12]}. A push of exactly this change needs no new review once each open finding "
              "has your answer from this read: mark each one it fixes \"fixed locally\", each one still open "
              "open --why; a new finding only on a line changed here."]
           if patch else [f"no change against the head reviewed: nothing to mark fixed locally. Looked at: {looked}"]))


def add(config, repo_name, number, path, line, problem, fix=""):
    """`localreview.py add`: a new finding the review raises in your local work, only on a line it changed (the last
    read's); (ok, message)."""
    repo = next((entry for entry in config["repos"] if entry["name"] == repo_name), None)
    where = selfreview.record_path(config, repo_name, number)
    with locked(where):
        record = selfreview.read(config, repo_name, number)
        if not repo or not record:
            return False, f"{repo_name} #{number}: no private review"
        if not current(record):
            return False, f"{repo_name} #{number}: read the local work first: localreview.py read {repo_name} {number}"
        spans = (record["local"].get("lines") or {}).get(path) or []
        if not any(first <= line <= last for first, last in spans):
            return False, (f"{repo_name} #{number}: {path}:{line} is not a line the local work changed ("
                           + (", ".join(f"{a}-{b}" for a, b in spans) or "none in that file")
                           + "): a new finding goes only there")
        if not selfreview.text(problem, 10):
            return False, f"{repo_name} #{number}: a finding needs its problem"
        key = f"f{myprs.last_id(record) + 1}"
        record.setdefault("findings", []).append(
            {"id": key, "file": path, "line": line, "problem": selfreview.text(problem, 2000),
             "fix": selfreview.text(fix, 4000), "since": "new", "mark": "", "local": True,
             "link": prwatch.pr_url(repo, number) + "/files"})
        note_answer(record, key, True)                    # open by the review's word on that work
        prwatch.write_json(where, record)
        thread.reviewed(config["state_dir"], repo_name, number, record["findings"][-1:],
                        prwatch.clock().strftime(prwatch.STAMP))   # an id used again: the earlier one's words go
    return True, f"{repo_name} #{number}: {key} added at {path}:{line} (in the local work, not pushed)"


def pushed_in(config, repo, local, head, fetch):
    """The folder landed() reads the push of `head` in: the one the work was read in; for the diff sent with the reply,
    pr-watch's own clone with both heads fetched (no folder of yours was named); "" when it cannot have them. None when
    only a fetch would tell and `fetch` is off."""
    if local.get("folder") != SENT:
        return local.get("folder") or ""
    return rebase.clone_holding(prwatch.HOST, config, repo, local["head"], head) if fetch else None


def landed(config, repo, number, head, fetch=True):
    """A push of `head` to a PR of yours: True when its change over the head reviewed is the work the review read
    before the push (the same patch id) and the review answered each open finding after that read (unanswered()): the
    record moves to `head` with no new pass. A read counts for one push: any other push drops it and is reviewed as
    always (a finding left unanswered: checked against the new code). git runs before the record's lock is taken.
    fetch off (the page's read: no GitHub call): a push only pr-watch's clone could fetch is left to a look that may."""
    record = selfreview.read(config, repo["name"], number) or {}
    old, local = str(record.get("head") or ""), record.get("local") or {}
    if not local or not old or head.startswith(old):
        return False                                      # the usual case: no git, no lock
    folder, same, lines = pushed_in(config, repo, local, head, fetch) if current(record) else "", False, {}
    if folder is None:
        return False                                      # the read kept: news() or a pass's start decides
    if folder and has(folder, head):
        code, diff = git(folder, *DIFF, old, head)
        same = not code and patch_id(folder, diff) == local["patch"]
    waiting = unanswered(config, repo["name"], number, record) if same else []
    carry = same and not waiting
    key = lambda item: item.get("id") or (item["file"], item.get("line"))   # a criterion has no id: its place  # noqa: E731
    if carry:                                             # a finding raised in that work is where the push put it
        lines = {key(item): rebase.line_map(folder, old, head, item["file"], int(item["line"]))
                 for item in (record.get("findings") or []) + (record.get("acs") or [])
                 if isinstance(item, dict) and item.get("file") and item.get("line") and not item.get("local")}
    path, done = selfreview.record_path(config, repo["name"], number), []
    with locked(path):
        kept = selfreview.read(config, repo["name"], number) or {}
        if kept.get("head") != old or kept.get("local") != local or (
                carry and unanswered(config, repo["name"], number, kept)):
            return False                                  # moved, read again or marked meanwhile: the next look decides
        kept.pop("local")
        if carry:
            selfcarry.move(repo, kept, head, lambda item: lines.get(key(item), item["line"]),
                           {"from": old, "local": True})
            if kept.get("summary"):
                kept["summary"] = before_the_push(kept["summary"], old)
            for item in kept.get("findings") or []:
                if isinstance(item, dict):
                    item.pop("local", None)               # raised in the work read: pushed now
                    if item.get("mark") == selfreview.LOCALLY:
                        item["mark"] = "done"             # done comes with the push
                        done.append(str(item.get("id")))
        prwatch.write_json(path, kept)
    pushed = f"{repo['name']} PR {number}: pushed {head[:7]}, the change its review read before the push"
    if carry:
        prwatch.log_action(config["state_dir"], f"{pushed}: the private review moved from {old[:7]}, no new review"
                           + (f"; {', '.join(done)} done" if done else ""))
        pushseen.seen(config, repo["name"], number, record, head, done)   # Auto-push's: the card's line, the replies
    elif waiting:
        prwatch.log_action(config["state_dir"], f"{pushed}, but the review never answered {', '.join(waiting)} after "
                           "that read: reviewed again")
    return carry


def record_at(config, repo, number, head, record, fetch=False):
    """The PR's private review `record` as a reader sees it at `head` (the My PRs card, Review now): moved there first
    when that push is the work its review read before it (landed(); fetch: a pass's start may fetch it into pr-watch's
    clone, a reader such as the page never)."""
    if repo and (record or {}).get("local") and landed(config, repo, number, head, fetch):
        return selfreview.read(config, repo["name"], number)
    return record


def news(config, repo, number, head, text=None):
    """selfnews.news() for the watcher, after landed() and selfcarry.carried(): a push of the work the review read
    before it, or a rebase that changed no patch, is no news."""
    if landed(config, repo, number, head) or selfcarry.carried(config, repo, number, head):
        return None
    return selfnews.news(config, repo, number, head, text)


def main():
    args = sys.argv[1:]
    if len(args) in (3, 4) and args[0] == "read" and args[2].isdigit():
        code, text = read(prwatch.load(), args[1], int(args[2]), *args[3:])
        print(text)
        sys.exit(code)
    if len(args) in (6, 7) and args[0] == "add" and args[2].isdigit() and args[4].isdigit():
        ok, text = add(prwatch.load(), args[1], int(args[2]), args[3], int(args[4]), args[5],
                       args[6] if len(args) == 7 else "")
        print(text)
        sys.exit(0 if ok else 1)
    sys.exit(__doc__)


if __name__ == "__main__":
    main()
