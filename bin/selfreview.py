"""My PRs: a private review of your own PRs. Nothing goes to GitHub: no claim, no lock, no comment, no approval, no
status. The pass runs as a background review session does (bin/background.py: in tmux, in the My PRs queue, its
own number side by side: auto_review.at_once.mine), with a prompt and an allowed list of its own: read-only GitHub commands (gh pr
view/diff/checks/list, gh run view/list), git's reading commands in its folder, the reference repos through refs.py,
a pinned library's files through prw libfile, reading files, listing its record folder (bin/selftools.py), and
writing only its findings into <state_dir>/self-review/<repo>/.

Files, per PR, in <state_dir>/self-review/<repo>/:
    <pr>.start.json the head `watch-prs.py self-start` printed and the PR's title and description it read
                    ({"head", "text": text_hash(), "branch", "title", "baseHead", "noTicket": no ticket named}:
                    bin/selfstart.py):
                    self-end records them, the head whole
    <pr>.new.json   what a pass writes: {"head", "summary", "findings": [{"file", "line", "where" ("description" or
                    "title": a finding about the PR's description or title, no file or line), "title" (its point in
                    at most 8 words: bin/myprs/findingtitle.py), "problem", "fix",
                    "earlier" (the id of the earlier finding it is, when one is still there), "severity", "ac"}],
                    "fixed": [ids of the earlier findings this head fixed], "acs": [the ticket's criteria: {"ac", "says",
                    "verdict", "file", "line", "test"}]}; `watch-prs.py self-end` reads it into <pr>.json, removes it
    <pr>.json       the record the My PRs page shows: {"repo", "pr", "head" (the head reviewed), "text" (the hash of
                    the title and description it read; none in a record from before: unchanged), "reviewedAt",
                    "passStartedAt" (when its pass began: a reply sent after it may name a fix the pass did not read),
                    "summary", "findings": [{"id", "file", "line", "where", "title", "problem", "fix", "link" (the
                    line on GitHub at that head; the PR for one about its description), "since": "new"|"earlier",
                    "severity":
                    "critical"|"minor", "ac" (the criterion it is about: bin/myprs/), "fallback" and "stays" (a
                    smaller fix beside the full one, and what it leaves open: bin/settle/bestfix.py), "mark":
                    ""|"done"|"not relevant"|"fixed locally"|"left as is", "why" (a line under it), "markBy": "you"
                    (final)}],
                    "branch" and "title" (the PR's head branch and title it read: bin/threadhint.py finds the PR of a
                    session's branch), "baseHead" (the base branch's commit the code was read against; a carry-over's,
                    the one it moved onto: a rebase of yours is compared from there, bin/myprs/selfcarry.py), "noTicket"
                    (true: no ticket named, the card says so), "fixed": [the earlier
                    findings this head fixed: id, file, line, where, title, problem, link (at the last head that
                    named it)],
                    "previousHead", "fullHead" and "recheck" (bin/selfrecheck.py), "pushSeen" (the newest head the
                    watcher put in line for a pass: once per head), "textSeen" (the newest title and description hash
                    it put in line for a pass, at the same head; kept by a pass of that head that read an older one),
                    "ticket" (the key it read), "ticketRead" (the print of it and its story then) and "ticketChanged"
                    (what changed in Jira since: bin/myprs/ticketchange.py), "refsRead" (the reference-repo files it
                    read, {repo: {path: commit}}) and "refsChanged" (a repo changed one since: bin/myprs/refschange.py),
                    "acs" (its criteria, each row with its "link") and their source (bin/myprs/),
                    "carried" ({"from", "main", "base", "at"}: a rebase moved the PR with its patches unchanged,
                    pr-watch's Auto-rebase or yours, and the record with it: selfcarry.carry(); "local": bin/localreview.py, as "local"),
                    "rebase" ({"from", "to", "main", "base", "oldBase", "patches"}: its rebase changed the patches, or
                    could not compare them: the next pass reads only what changed: selfcarry.rebased())}
    <pr>.seen.json  {"head"}: the newest head the watcher saw on a PR of yours never reviewed here (once per head:
                    bin/selfnews.py)
    <pr>.talk.start.json, <pr>.talk.new.json: the same two, of the review answering your session while it reads a
                    push (bin/threadread.py; its start file also {"tmux", "session", "at", "over"}): its own, so a
                    private review of the PR never deletes its draft, nor it theirs; its record has "readIn" (who read
                    it)
An earlier finding the pass does not name again (neither "earlier" of a finding nor in "fixed") counts as fixed: the
review did not find it at this head. One marked not relevant or left as is was left on purpose (self-start tells the
pass never to raise it again): it stays, with its mark, until a pass names it in "fixed". A finding that is still
there keeps its id and your mark (fixed locally: open again). With the PR's Auto-fix on, a pass's result goes to the
session on its branch (bin/threadcarry.py). With automatic review on, every PR of yours (a draft too) is reviewed here,
and again after each push or edit of its title or description (bin/selfnews.py): decided as an event (the working
hours, the size and daily limits, its repo's Auto review), counted then.
"""
import functools
import hashlib
import json
import os
import re
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
from myprs import api as myprs  # noqa: E402
from refs import api as refs  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfrecheck  # noqa: E402
from core.files import locked  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

LOCALLY = myprs.selfcarry.LOCALLY                      # read in your checkout, not pushed (bin/localreview.py)
LEFT = settle.LEFT                                     # a fallback taken: settled, never fixed (bin/settle/)
MARKS = ("", "done", "not relevant", LOCALLY, LEFT)
ON_PURPOSE = ("not relevant", LEFT)                    # left on purpose: not named again is not fixed (merge())
WHERE = ("description", "title")                       # a finding not in a file: about the PR's own text
PROMPT = """{task} pr-watch started this session in the background (tmux session {name}); its session id is {session}.
Private mode: nothing goes to GitHub. No claim, no lock, no comment, no review, no approval, no status there: \
the person reads the findings on the My PRs page of the dashboard. Only read-only GitHub commands are allowed (gh pr \
view, diff, checks and list, gh run view and list), git's reading commands in this folder (no git -C: git runs here; \
not git grep: search with grep or rg in Bash (or the Grep tool where there is one), ticket and records too, find \
files with find (or Glob), or git show <commit>:<path>), the reference repos only through {refs} (sync first, then \
grep, show, ls), {libfile} libfile <path> [<entry>] (a file of a library the repo pins, in a package cache; no entry: \
its list; --find <name> or --grep <text> [--include <glob>] on a cache or folder finds the package, file or jar entry), and reading files.
It runs in don't-ask mode: a Bash call that is not one plain command is refused. So each call is one command with \
its values written in: no ;, &&, $(...), VAR=value or a backslash before a space (quote that argument).
Every Bash description is "<what it does> — to <why>", the why being what you want to know, never what you found: \
"Read the error handler at the PR head — to see how errors map to HTTP status"; a description without " — to <why>" \
is refused. pr-watch's scripts need none.
Start the pass in one call: {watch} self-start {repo} {pr} {session}{flag} (it prints {prints}). {read}
Its "status file:" line names the file of your card's steps (it stays on this Mac): rewrite it with the Write tool \
at each step, line 1 "<step> <what is happening>" ("2 reading the ticket", "3 reading the code", "4 looking for \
problems").
Write the findings to {draft}, and nothing else anywhere but that status file: {findings_file}{rule}
End it in one call: {watch} self-end {repo} {pr} {session} (it reads that file into the record). Every early stop \
ends the pass too: {watch} self-end {repo} {pr} {session} --none. That tells pr-watch the pass is over.
A PR Watch problem you notice (one of its commands fails, says something wrong or does the wrong thing) is reported \
in one call, with no question to anyone: {ctl} report "<what went wrong>" --pr {repo} {pr} (it prints the record's id).
The pass has {limit} minutes; then pr-watch stops this session.
When it is done, say so in one line and wait: the person may attach (tmux -L pr-watch attach -t {name}) and \
ask questions. A message pr-watch types in from the Claude session on the PR's branch is answered only with the \
commands it names, run by you at once: that session does not read this window, so never ask in it for a go-ahead. \
With no finding left open (none found, or each one marked) this window closes at once; else {stay} \
minutes after the end, or once the last one is marked."""
FINDINGS_FILE = """one JSON object, {"head": the head self-start printed, "summary": one line, "findings": [{"file", \
"line", "problem" (plain words, one problem), "fix" (a small snippet), "earlier" (the id of the earlier finding it is, \
when one is still there)}], "fixed": [the ids of the earlier findings this head fixed]}. A finding about the PR's \
description or title has "where": "description" (or "title") in place of "file" and "line", and its "fix" is the text \
to put there. A test run on another head is of the "same patch" only when git range-diff of that head and this one \
marks every commit "=": never say so else.""" + settle.FIX_RULE + myprs.TITLE_FILE_PART \
    + myprs.CRITERIA_FILE_PART                         # a pass, threadread.py
KINDS = {                                              # what a pass reads: the whole PR, what changed, or only its text
    "full": {"task": "Review your own PR {pr} of {full} ({url}) with the pr-review skill in private mode: one pass, then "
                     "stop.",
             "flag": "", "prints": "the head, the base, the ticket, the earlier findings and the file to write",
             "read": "With no ticket named there is no ticket to read: review the PR against its description.",
             "rule": myprs.CRITERIA_RULE},
    "description": myprs.TEXT_KIND,                    # an edit of the title or description alone: bin/myprs/
    "recheck": selfrecheck.KIND,                       # after the first review: bin/selfrecheck.py
}


def text_hash(pr):
    """The PR's title and description in one short hash: an edit of either is news for a PR of yours
    (bin/selfnews.py)."""
    words = f"{pr.get('title') or ''}\n{pr.get('body') or ''}".replace("\r\n", "\n").strip()
    return hashlib.sha1(words.encode()).hexdigest()[:12]


def current(record, head, text=None):
    """True when the record is a review of `head` and of the title and description `text` (a record without its
    hash, or no text to compare: unchanged)."""
    record = record or {}
    if not (record.get("head") and head.startswith(record["head"])):
        return False
    return not (text and record.get("text") and text != record["text"])


def edited(record, head):
    """True when the record is a review of `head` and the watcher has seen another title or description since
    ("textSeen"): the cards' read never reads the descriptions of every PR."""
    record = record or {}
    return current(record, head) and bool(record.get("textSeen")) and record["textSeen"] != record.get("text")


def up_to_date(record, head, text=None):
    """True when the record is a review of the PR as it is: of `head`, of its title and description (current(), not
    edited()), of its ticket as Jira has it now (no "ticketChanged": bin/myprs/ticketchange.py) and of the reference
    repos' files it read as their main has them now (no "refsChanged": bin/myprs/refschange.py)."""
    return (current(record, head, text) and not edited(record, head) and not myprs.ticket_marked(record)
            and not myprs.refs_marked(record))


def open_records(config, wanted):
    """[(repo name, number, record)] of your open PRs on the last check's cards whose private review's record `wanted`
    (record -> bool) takes."""
    import cardread                                       # here, not at the top: it leans on this module
    open_now = cardread.load(config)["repos"]
    found = []
    for repo in config.get("repos") or []:
        for pr in (open_now.get(repo["name"]) or {}).get("mine") or []:
            record = read(config, repo["name"], pr["number"])
            if record and wanted(record):
                found.append((repo["name"], pr["number"], record))
    return found


def update_same(config, name, number, record, change):
    """change(record) applied to the PR's record as it is now, under its lock, when it is still of the same review
    `record` is (a pass may have ended meanwhile). True when written."""
    path = record_path(config, name, number)
    with locked(path):
        fresh = read(config, name, number)
        if not fresh or fresh.get("reviewedAt") != record.get("reviewedAt") or fresh.get("head") != record.get("head"):
            return False
        change(fresh)
        prwatch.write_json(path, fresh)
    return True


folder, record_path = reviews.private_folder, reviews.private_record_path   # where a PR's record is (bin/reviews/privaterecord.py)


def draft_path(config, repo_name, number, who=""):
    """The findings file a pass writes; who: a session's own (bin/threadread.py: readsnow.THREAD, "talk")."""
    return os.path.join(folder(config, repo_name), f"{int(number)}{'.' + who if who else ''}.new.json")


def start_path(config, repo_name, number, who=""):
    """The head self-start printed: self-end records that head, and only a draft of it; who as draft_path()."""
    return os.path.join(folder(config, repo_name), f"{int(number)}{'.' + who if who else ''}.start.json")


read = reviews.private_record                          # a PR's record, or None (never reviewed here, or a file that does not read)
line_link = myprs.selfcarry.line_link                  # the line on GitHub at the head the pass read
MINE_TOP = myprs.Top(host=prwatch.HOST, record_path=record_path, read=read)   # what myprs' selfcarry takes of the top
after_rebase = functools.partial(myprs.selfcarry.review_after_rebase, MINE_TOP)   # the review after a push of a rebase


def records(config, repo_name):
    """{PR number: record} of one repo."""
    found = {}
    try:
        names = os.listdir(folder(config, repo_name))
    except OSError:
        return found
    for name in names:
        if re.fullmatch(r"\d+\.json", name):
            record = read(config, repo_name, int(name[:-5]))
            if record:
                found[int(name[:-5])] = record
    return found


def text(value, limit):
    return str(value if value is not None else "").strip()[:limit]


def place(item):
    """A finding's (or a criterion's) file and line as the record keeps them; no line: 0."""
    path = text(item.get("file"), 300).lstrip("/")
    try:
        return path, max(0, int(item.get("line") or 0))
    except (TypeError, ValueError):
        return path, 0


def located(repo, head, item):
    """A criterion's "file", "line" and "link" (at the head read), or nothing: bin/myprs/criteria.py's row()."""
    path, line = place(item)
    return {"file": path, "line": line or None, "link": line_link(repo, head, path, line)} if path else {}


def merge(repo, number, old, draft, now, text_only=False, reads=None):
    """The new record from the earlier one and what the pass wrote. text_only: a pass on the title and description
    alone (bin/myprs/textpass.py): the code's findings stay as they are, and each of its own is about the text.
    The draft's REFS_ONLY: a short pass on a reference repo's change (bin/myprs/refschange.py): every earlier finding,
    the criteria and the summary stay as they are, and each finding of its own is new. reads: the reference-repo files
    the pass read, {repo name: {path: commit}}. Raises ValueError for a draft that is not one."""
    if not isinstance(draft, dict) or not isinstance(draft.get("findings", []), list):
        raise ValueError("not a findings file: an object with a findings list")
    head = text(draft.get("head"), 40)
    if not re.fullmatch(r"[0-9a-fA-F]{7,40}", head):
        raise ValueError(f"head {head!r} is not a commit")
    old = old or {}
    earlier = {item.get("id"): item for item in old.get("findings") or [] if isinstance(item, dict)}
    refs_only = bool(draft.get(myprs.REFS_ONLY))
    as_is = ([dict(item, since="earlier") for item in earlier.values()] if refs_only
             else myprs.kept_code(earlier) if text_only else [])
    earlier = {} if refs_only else {key: item for key, item in earlier.items() if not text_only or myprs.is_text(item)}
    count, findings, kept = myprs.last_id(old), [], set()   # open or fixed: a fixed one's id stays its own
    for item in draft["findings"]:
        if not isinstance(item, dict) or not text(item.get("problem"), 10):
            raise ValueError("each finding needs a problem")
        if settle.fix_problem(item):                      # the best fix, or a fallback beside it
            raise ValueError(f"{text(item.get('file') or item.get('where'), 200) or 'a finding'}: "
                             f"{settle.fix_problem(item)}")
        before = earlier.get(item.get("earlier")) if isinstance(item.get("earlier"), str) else None
        if before and before["id"] not in kept:
            key, mark, since = before["id"], before.get("mark") or "", "earlier"   # fixed locally, still there: open
            kept_too = {} if mark == LOCALLY else {field: before[field] for field in ("why", "markBy") if before.get(field)}
            kept.add(key)
        else:
            count += 1
            key, mark, since, kept_too = f"f{count}", "", "new", {}
        where = text(item.get("where"), 20).lower()
        where = where if where in WHERE else ""
        if text_only and not where:
            raise ValueError(myprs.ONLY_TEXT)
        path, line = ("", 0) if where else place(item)
        findings.append({"id": key, "file": path, "line": line or None, **({"where": where} if where else {}),
                         "problem": text(item.get("problem"), 2000), "fix": text(item.get("fix"), 4000),
                         **settle.fix_fields(item), "since": since, "mark": "" if mark == LOCALLY else mark, **kept_too,
                         **myprs.criteria_fields(item, before if since == "earlier" else None),
                         **myprs.title_fields(item, before if since == "earlier" else None),
                         "link": line_link(repo, head, path, line) if path else prwatch.pr_url(repo, number)})
    fixed_ids = draft.get("fixed") if isinstance(draft.get("fixed"), list) else []
    gone = [item for key, item in earlier.items() if key not in kept]
    on_purpose = [item for item in gone if item.get("mark") in ON_PURPOSE and item.get("id") not in fixed_ids]
    findings += [dict(item, since="earlier") for item in on_purpose]   # still settled, mark and all
    fixed = [{key: item.get(key) for key in ("id", "file", "line", "where", "title", "problem", "link")
              if key not in ("link", "where", "title") or item.get(key)}
             for item in gone if item not in on_purpose]
    again = selfrecheck.full(draft) or bool(draft.get(myprs.TICKET_REREAD))   # every criterion read again
    stays = text_only or refs_only                      # what the pass did not read stays as it was
    acs, criteria_from = myprs.criteria_record(old, draft, text, lambda row: located(repo, head, row), stays,
                                               again)    # and the ticket's heading, or none
    myprs.mark_critical(acs, as_is + findings)
    myprs.check_criteria(acs, as_is + findings)        # each criterion's gap a finding about its code
    return {"repo": repo["name"], "pr": int(number), "head": head, "reviewedAt": now,
            "summary": text(old.get("summary") if stays else draft.get("summary"), 300),   # the code's, then
            "findings": as_is + findings, "fixed": fixed, **({"acs": acs} if acs else {}), **criteria_from,
            **({key: old[key] for key in ("local", "carried", "baseHead") if old.get(key)} if stays   # the code's
               else {"baseHead": text(draft["baseHead"], 64)} if draft.get("baseHead") else {}),
            "previousHead": old.get("head"), "pushSeen": old.get("pushSeen"), **selfrecheck.fields(old, draft, head),
            **{key: text(draft[key], 300) for key in ("text", "branch", "title", "ticket") if draft.get(key)},
            **({"noTicket": True} if draft.get("noTicket") is True else {}),
            **({"textSeen": old["textSeen"]} if old.get("textSeen") and head == old.get("head") else {}),
            **myprs.ticket_fields(old, draft), **myprs.refs_fields(old, draft, reads or {}, selfrecheck.full(draft)),
            **({myprs.REFS_ONLY: True} if refs_only else {})}


def end(config, repo, number, none=False, who="", more=None, what=None):
    """`watch-prs.py self-end`: the findings file read into the record (not with none: an early stop). who: a
    session's own files (draft_path()); more: fields of the record; what: actions.log's name of the pass. A start
    file with "over" (the head of the record when it began) records only while the record is still there: one moved
    meanwhile (a newer review, a rebase that carried it) is never put back (exit 3). Returns (exit code, message)."""
    draft, started = draft_path(config, repo["name"], number, who), start_path(config, repo["name"], number, who)
    if none:
        drop(draft, started)
        return 0, f"{repo['name']} PR {number}: {what or 'private review'} ended, nothing recorded"
    try:
        with open(started) as source:
            begun = json.load(source)
        head = begun["head"]
    except (OSError, ValueError, KeyError, TypeError):
        return 1, f"no self-start for {repo['name']} PR {number}: run self-start first, or end with --none"
    try:
        with open(draft) as source:
            found = json.load(source)
    except FileNotFoundError:
        return 1, f"no findings file: {draft} (write it, or end with --none)"
    except ValueError as failure:
        return 1, f"{draft} is not JSON: {prwatch.one_line(failure, 160)} (fix it and run self-end again)"
    given = str(found.get("head") or "").strip().lower() if isinstance(found, dict) else ""
    if given and not (re.fullmatch(r"[0-9a-f]{7,40}", given) and head.startswith(given)):
        return 1, f"{draft}: head {given} is not {head}, the head self-start printed (fix it and run self-end again)"
    path, text_only = record_path(config, repo["name"], number), bool(begun.get(myprs.TEXT_ONLY))
    session = None if who else reviews.session_name(repo["name"], number)
    reads = refs.reads_of(config, session) if session else {}    # the reference-repo files this pass read
    with locked(path):
        old = read(config, repo["name"], number) or {}
        if "over" in begun and old.get("head") != begun["over"]:
            drop(draft, started)
            return 3, (f"nothing recorded for {repo['name']} PR {number}: its review moved to "
                       f"{str(old.get('head'))[:7]} since this reading began (a newer review, or a rebase carried it)")
        try:
            record = dict(merge(repo, number, old,                # the head self-start read, whole
                                dict(found, head=head, **{key: begun.get(key) for key in (
                                    "text", "branch", "title", "baseHead", "noTicket", "ticket", "over", selfrecheck.KEY,
                                    myprs.TICKET_READ, myprs.TICKET_REREAD, myprs.REFS_ONLY, myprs.REFS_TO)})
                                if isinstance(found, dict) else found,
                                prwatch.clock().strftime(prwatch.STAMP), text_only, reads),
                          **({"passStartedAt": begun["startedAt"]} if begun.get("startedAt") else {}), **(more or {}))
        except ValueError as failure:
            return 1, f"{draft}: {failure} (fix it and run self-end again)"
        prwatch.write_json(path, record)
        if session:
            refs.forget_reads(config, session)
        settle.reviewed(config["state_dir"], repo["name"], number, old.get("findings"), record["findings"])
        thread.reviewed(config["state_dir"], repo["name"], number, record["findings"], record["reviewedAt"])
    settle.closed(config["state_dir"], repo["name"], number, [item.get("id") for item in record["fixed"]], "done")
    drop(draft, started)
    import threadsays                                     # here, not at the top: it imports this module (pushfixes)
    threadsays.reviewed(config, repo["name"], number, record)   # your session hears it (with the PR's Auto-fix on)
    fixed = len(record["fixed"]) if record["previousHead"] else 0
    new = sum(1 for item in record["findings"] if item["since"] == "new")
    kind = ("private review of the title and description" if text_only
            else "short pass on the reference repos' change" if begun.get(myprs.REFS_ONLY) else "private review")
    what = what or kind
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: {what} at {record['head'][:7]}: "
                       f"{len(record['findings'])} finding{'' if len(record['findings']) == 1 else 's'}"
                       + (f" ({new} new, {fixed} fixed)" if record["previousHead"] else ""))
    ids = ", ".join(item["id"] for item in record["findings"])
    return 0, (f"recorded {len(record['findings'])} findings{f' ({ids})' if ids else ''} for {repo['name']} PR {number} "
               f"at {record['head'][:7]}"
               + (f": {new} new, {fixed} fixed since {record['previousHead'][:7]}" if record["previousHead"] else ""))


def drop(*paths):
    """A pass's start and findings files, gone."""
    for path in paths:
        if os.path.exists(path):
            os.remove(path)


def prompt(config, repo, number, session, name, limit, stay, here, kind="full"):
    """The session's prompt, its scripts in `here`; paths quoted as in a shell (the desktop app's have spaces). kind:
    one of KINDS, what the pass reads."""
    values = dict(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), session=session, name=name,
                  repo=repo["name"], watch=shlex.quote(os.path.join(here, "watch-prs.py")),
                  refs=shlex.quote(os.path.join(here, "refs.py")), libfile=shlex.quote(jobfiles.libfile(here)),
                  ctl=shlex.quote(jobfiles.ctl(here)),
                  draft=shlex.quote(draft_path(config, repo["name"], number)), limit=limit, stay=stay,
                  since=str((read(config, repo["name"], number) or {}).get("head") or "")[:7])   # a recheck's
    return PROMPT.format(**values, findings_file=FINDINGS_FILE,
                         **{part: words.format(**values) for part, words in KINDS[kind].items()})
