#!/usr/bin/python3
"""Review before the push: the review that answers your session (bin/threadreview.py) reads your fixes in your checkout
before you push them, so you push once. The maintainer: "fix locally until the reviewer is satisfied".

- read: your session said "fixed locally" (or Auto-fix staged it). The review reads that work in the folder your
  session sits in (folders()), against the head it reviewed: git status, the commits since that head, and the diff, with
  `git -C <that folder>` and nothing that writes (no optional locks: not even the index's stat cache). A folder with
  another branch checked out holds the work when its PR's branch moved off that head, not to an older copy (older()):
  its commits are read (`git diff <head> refs/heads/<branch>`). A folder whose branch moved comes before one still at
  the head (work()); "no change" names each folder looked at and where its branch sits. A told folder that was removed
  shows as "gone". When no folder holds work off that head (your session fixed it in a copy pr-watch does not know),
  it reads the newest diff your session sent with a reply since the review (`reply … --diff`: sent()), and says so;
  its "folder" is then SENT, and landed() reads the push in pr-watch's own clone when no folder has it. It keeps the
  diff's patch id (git patch-id --verbatim) in the private review's record (bin/selfreview.py): "local": {"head",
  "patch", "folder",
  "lines" (per file, the lines the work changed: [[first, last], …]), "at", "answered" (the findings the review
  marked, raised or gave a verdict since: note_answer())}. Only after a read may the review mark a finding "fixed
  locally" (bin/selfmark.py); done comes with the push.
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

    localreview.py read <repo> <pr>
    localreview.py add <repo> <pr> <file> <line> "<problem>" ["<fix>"]
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import git as coregit  # noqa: E402
import devsession  # noqa: E402
import prwatch  # noqa: E402
import pushseen  # noqa: E402
import selfcarry  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402
from filelock import locked  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase import api as rebase  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

SUMMARY_OF = re.compile(r"At [0-9a-f]{7}, before the push: ")   # before_the_push()'s words
SHOWN = 200_000                                        # characters of the diff printed at most; its patch id takes all
READS = {"GIT_OPTIONAL_LOCKS": "0", "GIT_TERMINAL_PROMPT": "0"}
SENT = "the diff sent with the reply"                  # the record's "folder" of work read from your session's reply
DIFF = ("diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-relative", "--src-prefix=a/", "--dst-prefix=b/")
#        the same for the work read and for the push, whatever your git config says of prefixes, colours or tools


def git(folder, *args, stdin=None):
    """(return code, output) of one git read in `folder`: its output whole, or its error on one line."""
    done = prwatch.outside(["git", "-C", folder, *args], timeout=60, input=stdin,
                           env=dict(os.environ, **coregit.AUTH, **READS))   # pr-watch's clone fetches what it reads
    return done.returncode, done.stdout if done.returncode == 0 else prwatch.one_line(done.stderr or done.stdout, 200)


def patch_id(folder, diff):
    """The diff's patch id, whitespace and all (the same change, the same id, wherever its lines sit), "" for no
    change."""
    if not diff.strip():
        return ""
    code, out = git(folder, "patch-id", "--verbatim", stdin=diff)
    return out.split()[0] if code == 0 and out.split() else ""


def changed_lines(diff):
    """{file: [[first, last], …]}: the lines of each file the diff adds or changes, and where it only deletes, the
    line after."""
    found, path, line, header = {}, None, 0, True
    for text in diff.splitlines():
        if text.startswith("diff --git "):
            path, header = None, True
        elif header and text.startswith("+++ "):
            name = text[4:].strip('"')
            path = name[2:] if name.startswith("b/") else None
        elif text.startswith("@@") and path:
            header, line = False, int(re.match(r"@@ -\S+ \+(\d+)", text).group(1))
        elif not header and path and text and text[0] in "+- ":
            if text[:1] != " ":
                found.setdefault(path, set()).add(max(line, 1))
            line += text[:1] != "-"
    spans = {}
    for path, lines in found.items():
        for number in sorted(lines):
            kept = spans.setdefault(path, [])
            if kept and number == kept[-1][1] + 1:
                kept[-1][1] = number
            else:
                kept.append([number, number])
    return spans


def current(record):
    """True when the review read your local work against the head it reviewed and found a change there."""
    local = (record or {}).get("local") or {}
    return bool(local.get("patch")) and local.get("head") == (record or {}).get("head")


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


def folders(config, repo_name, number):
    """The folders your session may sit in: each where pr-watch told a session on the PR's branch (thread.seen_in(),
    newest first), then the repo's own (Settings, or ~/Workspace/<repo>)."""
    known = dict(prwatch.repo_folders(config)).get(repo_name)
    told = thread.of(config["state_dir"], repo_name, number).get("folders") or []
    return list(dict.fromkeys([*told, *([known] if known else [])]))


def tip(folder, ref):
    """The commit `ref` names in `folder`, "" when there is none."""
    code, out = git(folder, "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}")
    return "" if code else out.strip()


def has(folder, commit):
    """True when `folder` holds `commit`."""
    return not git(folder, "cat-file", "-e", f"{commit}^{{commit}}")[0]


def older(folder, name, at, head):
    """Why the PR's branch `name`, at `at` in `folder`, is not your work over the head reviewed; "" when it is: it is at
    that head, on top of it, or sat there once (a fix amended into it, seen in its reflog). Not your work: a copy
    behind that head, or an older copy that never sat there (that head was amended in another clone)."""
    if at == head or not git(folder, "merge-base", "--is-ancestor", head, at)[0]:
        return ""
    if not git(folder, "merge-base", "--is-ancestor", at, head)[0]:
        return "behind the head reviewed"
    code, out = git(folder, "reflog", "show", "--format=%H", f"refs/heads/{name}", "--")
    return "" if not code and head in out.split() else "an older copy: it never sat at the head reviewed"


def look(config, folder, repo_name, review):
    """(the top of `folder`, what to read there, where the PR's branch sits there, in words). What to read: "HEAD" (the
    files there) with the PR's branch checked out; that branch's commits (refs/heads/<branch>) when another branch is
    checked out and the PR's moved off the head reviewed; None for nothing to read, or a branch that is not your work
    (older())."""
    if not os.path.isdir(folder):
        return None, None, f"{folder} is gone"          # a worktree removed since your session sat there
    clones = dict(config, session_list=True)            # the origin check, whatever the hook's switch says
    repo, (code, top) = prwatch.session_repo(clones, folder), git(folder, "rev-parse", "--show-toplevel")
    if not repo or repo["name"] != repo_name or code:
        return None, None, f"{folder} is not a clone of {repo_name}"
    name, head, top = review.get("branch") or "", review["head"], top.strip()
    branch = devsession.branch_of(folder)
    ref = "HEAD" if name and branch == name else f"refs/heads/{name}"
    at = tip(folder, ref) if name else ""
    said = (f"{top} is on {name} at {at[:7]}" if ref == "HEAD" else
            f"{top} is on {branch or 'no branch'}, not on the PR's {review.get('branch')}"
            + (f"; its {name} is at {at[:7]}" if at else ""))
    if ref != "HEAD" and at in ("", head):
        return None, None, said + (", the head reviewed" if at else "")
    if not has(folder, head):
        return None, None, f"{top} has no {head[:7]}, the head reviewed (a git fetch there brings it)"
    why = older(folder, name, at, head)
    if why:
        return None, None, f"{said}, {why}"
    return top, ref, said + (", the head reviewed" if at == head else "")


def work(config, repo_name, number, review):
    """((the top of the folder to read, what to read there (look()), its diff against the head reviewed) or None, what
    each folder looked at holds, in words). Of folders() (your session's first), the first whose PR's branch moved off
    the head reviewed (your session's work), else the first with that branch checked out (no change)."""
    looked, found = [], None
    for folder in folders(config, repo_name, number):
        top, ref, said = look(config, folder, repo_name, review)
        code, diff = git(top, *DIFF, review["head"], *([] if ref == "HEAD" else [ref]), "--") if ref else (0, "")
        looked.append(f"{said}, but git diff {review['head'][:7]} there failed: {diff}" if code else said)
        if code or not ref:
            continue
        if diff.strip():
            return (top, ref, diff), looked
        found = found or (top, ref, diff)
    return found, looked


def sent(config, repo_name, number, review):
    """Your session's newest reply to the review that came with a diff (`reply … --diff`) since the review came to its
    head (its "reviewedAt", or a carry's "at" since: a diff pushed is in that head), None for none: the work read when
    no folder holds it. A word on a failing check goes to no review: never this."""
    since = max(str(review.get("reviewedAt") or ""), str((review.get("carried") or {}).get("at") or ""))
    replies = [message for message in thread.of(config["state_dir"], repo_name, number).get("log") or []
               if message.get("kind") == thread.REPLY and message.get("from") == thread.YOU
               and message.get("to") == thread.REVIEW
               and str(message.get("diff") or "").strip() and str(message.get("at") or "") >= since]
    return replies[-1] if replies else None


def in_folder(pr, folder, ref, head, branch):
    """(the read's first lines, its diff's title, where the rest is when it is cut) of the work in `folder` (look()'s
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


def from_reply(pr, message, head, branch, looked):
    """(the read's first lines, its diff's title, where the rest is when it is cut) of the diff your session sent with
    its reply (sent())."""
    return ([f"{pr}: no folder holds the local work, so this is {SENT} by {message.get('who') or 'your session'} at "
             f"{message.get('at')} (branch {branch}), against {head[:7]}, the head reviewed. Read only.",
             "folders looked at: " + ("; ".join(looked) or "none known")],
            f"{SENT} at {message.get('at')}", "the rest is not shown")


def read(config, repo_name, number):
    """`localreview.py read`: (exit code, what the review reads) of your local work on the PR, against the head it
    reviewed: in a folder (work()), else in the diff your session sent with its reply (sent()); keeps the work's patch
    id and changed lines in the record."""
    review = selfreview.read(config, repo_name, number) or {}
    if not review.get("head"):
        return 1, f"{repo_name} #{number}: no private review to read the local work against"
    where, looked = work(config, repo_name, number, review)
    message = None if where and where[2].strip() else sent(config, repo_name, number, review)
    if not where and not message:
        return 1, f"{repo_name} #{number}: the local work was not read: " + ("; ".join(looked) or (
            f"no folder is known for {repo_name}: set it in Settings → Repos & rules, or open the session there with "
            "pr-watch's hook on"))
    pr, head, branch = f"{repo_name} #{number}", review["head"], review.get("branch")
    if message:              # read as git()'s text reads a push (a \r\n is \n), with the last newline say() took off
        folder, diff = SENT, re.sub(r"\r\n?", "\n", message["diff"]) + "\n"
        said, title, rest = from_reply(pr, message, head, branch, looked)
    else:
        folder, ref, diff = where
        said, title, rest = in_folder(pr, folder, ref, head, branch)
    patch, lines = patch_id(HERE if message else folder, diff), changed_lines(diff)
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
    return 0, "\n".join(
        said
        + ([f"lines changed: {spans}", f"diff ({title}):", diff[:SHOWN].rstrip()]
           + ([f"… cut at {SHOWN} characters: {rest}"] if len(diff) > SHOWN else [])
           + [f"kept: patch {patch[:12]}. A push of exactly this change needs no new review once each open finding "
              "has your answer from this read: mark each one it fixes \"fixed locally\", each one still open "
              "open --why; a new finding only on a line changed here."]
           if patch else ["no change against the head reviewed: nothing to mark fixed locally. Looked at: "
                          + "; ".join(looked)]))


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


def pushed_in(config, repo, number, local, head, fetch):
    """The folder landed() reads the push of `head` in: the one the work was read in; for the diff sent with the reply,
    the first of folders() that holds both heads, else pr-watch's own clone with both fetched (the push came from a
    copy pr-watch does not know); "" when none does. None when only a fetch would tell and `fetch` is off."""
    if local.get("folder") != SENT:
        return local.get("folder") or ""
    known = next((folder for folder in folders(config, repo["name"], number)
                  if os.path.isdir(folder) and has(folder, local["head"]) and has(folder, head)), "")
    if known or not fetch:
        return known or None
    return rebase.clone_holding(prwatch.HOST, config, repo, local["head"], head)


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
    folder, same, lines = pushed_in(config, repo, number, local, head, fetch) if current(record) else "", False, {}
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
    if len(args) == 3 and args[0] == "read" and args[2].isdigit():
        code, text = read(prwatch.load(), args[1], int(args[2]))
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
