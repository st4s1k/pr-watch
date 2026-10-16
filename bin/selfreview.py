"""My PRs: a private review of your own PRs. Nothing goes to GitHub: no claim, no lock, no comment, no approval, no
status. The pass runs as a background review session does (bin/background.py: in tmux, in the My PRs queue, its
own number side by side: auto_review.at_once.mine), with a prompt and an allowed list of its own: read-only GitHub commands (gh pr
view/diff/checks/list, gh run view/list), git's reading commands in its folder, the reference repos through refs.py,
a dependency jar's files through jarentry.py, reading files, listing its record folder (launch_flags()), and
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
                    "summary", "findings": [{"id", "file", "line", "where", "title", "problem", "fix", "link" (the
                    line on GitHub at that head; the PR for one about its description), "since": "new"|"earlier",
                    "severity":
                    "critical"|"minor", "ac" (the criterion it is about: bin/myprs/), "fallback" and "stays" (a
                    smaller fix beside the full one, and what it leaves open: bin/settle/bestfix.py), "mark":
                    ""|"done"|"not relevant"|"fixed locally"|"left as is", "why" (a line under it), "markBy": "you"
                    (final)}],
                    "branch" and "title" (the PR's head branch and title it read: bin/threadhint.py finds the PR of a
                    session's branch), "baseHead" (the base branch's commit the code was read against; a carry-over's,
                    the one it moved onto: a rebase of yours is compared from there, bin/selfcarry.py), "noTicket"
                    (true: no ticket named, the card says so), "fixed": [the earlier
                    findings this head fixed: id, file, line, where, title, problem, link (at the last head that
                    named it)],
                    "previousHead", "fullHead" and "recheck" (bin/selfrecheck.py), "pushSeen" (the newest head the
                    watcher put in line for a pass: once per head), "textSeen" (the newest title and description hash
                    it put in line for a pass, at the same head; kept by a pass of that head that read an older one),
                    "ticket" (the key it read), "acs" (its criteria, each row with its "link") and their source (bin/myprs/),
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
import hashlib
import json
import os
import re
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import ghbrowser  # noqa: E402
import gitreads  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
from myprs import api as myprs  # noqa: E402
import searchreads  # noqa: E402
import selfrecheck  # noqa: E402
from core.files import locked  # noqa: E402
from settle import api as settle  # noqa: E402
from thread import api as thread  # noqa: E402

FOLDER = "self-review"
LOCALLY = "fixed locally"                              # read in your checkout, not pushed (bin/localreview.py)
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
grep, show, ls), a file in a jar in ~/.m2/repository through {jar} <jar> [<entry>] (no entry: its list), and reading files.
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


def folder(config, repo_name):
    return os.path.join(config["state_dir"], FOLDER, repo_name)


def record_path(config, repo_name, number):
    return os.path.join(folder(config, repo_name), f"{int(number)}.json")


def draft_path(config, repo_name, number, who=""):
    """The findings file a pass writes; who: a session's own (bin/threadread.py: readsnow.THREAD, "talk")."""
    return os.path.join(folder(config, repo_name), f"{int(number)}{'.' + who if who else ''}.new.json")


def start_path(config, repo_name, number, who=""):
    """The head self-start printed: self-end records that head, and only a draft of it; who as draft_path()."""
    return os.path.join(folder(config, repo_name), f"{int(number)}{'.' + who if who else ''}.start.json")


def read(config, repo_name, number):
    """A PR's record, or None (never reviewed here, or a file that does not read)."""
    try:
        with open(record_path(config, repo_name, number)) as source:
            data = json.load(source)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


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


def line_link(repo, head, path, line):
    """The line on GitHub at the head the pass read."""
    where = f"https://{repo['host']}/{repo['repo']}/blob/{head}/{path}"
    return where + (f"#L{line}" if line else "")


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


def merge(repo, number, old, draft, now, text_only=False):
    """The new record from the earlier one and what the pass wrote. text_only: a pass on the title and description
    alone (bin/myprs/textpass.py): the code's findings stay as they are, and each of its own is about the text. Raises
    ValueError for a draft that is not one."""
    if not isinstance(draft, dict) or not isinstance(draft.get("findings", []), list):
        raise ValueError("not a findings file: an object with a findings list")
    head = text(draft.get("head"), 40)
    if not re.fullmatch(r"[0-9a-fA-F]{7,40}", head):
        raise ValueError(f"head {head!r} is not a commit")
    old = old or {}
    earlier = {item.get("id"): item for item in old.get("findings") or [] if isinstance(item, dict)}
    as_is = myprs.kept_code(earlier) if text_only else []
    earlier = {key: item for key, item in earlier.items() if not text_only or myprs.is_text(item)}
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
    acs, criteria_from = myprs.criteria_record(old, draft, text, lambda row: located(repo, head, row), text_only,
                                               selfrecheck.full(draft))   # and the ticket's heading, or none
    myprs.mark_critical(acs, as_is + findings)
    myprs.check_criteria(acs, as_is + findings)        # each criterion's gap a finding about its code
    return {"repo": repo["name"], "pr": int(number), "head": head, "reviewedAt": now,
            "summary": text(old.get("summary") if text_only else draft.get("summary"), 300),   # the code's, then
            "findings": as_is + findings, "fixed": fixed, **({"acs": acs} if acs else {}), **criteria_from,
            **({key: old[key] for key in ("local", "carried", "baseHead") if old.get(key)} if text_only   # the code's
               else {"baseHead": text(draft["baseHead"], 64)} if draft.get("baseHead") else {}),
            "previousHead": old.get("head"), "pushSeen": old.get("pushSeen"), **selfrecheck.fields(old, draft, head),
            **{key: text(draft[key], 300) for key in ("text", "branch", "title", "ticket") if draft.get(key)},
            **({"noTicket": True} if draft.get("noTicket") is True else {}),
            **({"textSeen": old["textSeen"]} if old.get("textSeen") and head == old.get("head") else {})}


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
    with locked(path):
        old = read(config, repo["name"], number) or {}
        if "over" in begun and old.get("head") != begun["over"]:
            drop(draft, started)
            return 3, (f"nothing recorded for {repo['name']} PR {number}: its review moved to "
                       f"{str(old.get('head'))[:7]} since this reading began (a newer review, or a rebase carried it)")
        try:
            record = dict(merge(repo, number, old,                # the head self-start read, whole
                                dict(found, head=head, **{key: begun.get(key) for key in (
                                    "text", "branch", "title", "baseHead", "noTicket", "ticket", "over", selfrecheck.KEY)})
                                if isinstance(found, dict) else found,
                                prwatch.clock().strftime(prwatch.STAMP), text_only), **(more or {}))
        except ValueError as failure:
            return 1, f"{draft}: {failure} (fix it and run self-end again)"
        prwatch.write_json(path, record)
        settle.reviewed(config["state_dir"], repo["name"], number, old.get("findings"), record["findings"])
        thread.reviewed(config["state_dir"], repo["name"], number, record["findings"], record["reviewedAt"])
    drop(draft, started)
    import threadsays                                     # here, not at the top: it imports this module (pushfixes)
    threadsays.reviewed(config, repo["name"], number, record)   # your session hears it (with the PR's Auto-fix on)
    fixed = len(record["fixed"]) if record["previousHead"] else 0
    new = sum(1 for item in record["findings"] if item["since"] == "new")
    what = what or ("private review of the title and description" if text_only else "private review")
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: {what} at {record['head'][:7]}: "
                       f"{len(record['findings'])} finding{'' if len(record['findings']) == 1 else 's'}"
                       + (f" ({new} new, {fixed} fixed)" if record["previousHead"] else ""))
    return 0, (f"recorded {len(record['findings'])} findings for {repo['name']} PR {number} at {record['head'][:7]}"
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
                  refs=shlex.quote(os.path.join(here, "refs.py")), jar=shlex.quote(jobfiles.jar(here)),
                  ctl=shlex.quote(jobfiles.ctl(here)),
                  draft=shlex.quote(draft_path(config, repo["name"], number)), limit=limit, stay=stay,
                  since=str((read(config, repo["name"], number) or {}).get("head") or "")[:7])   # a recheck's
    return PROMPT.format(**values, findings_file=FINDINGS_FILE,
                         **{part: words.format(**values) for part, words in KINDS[kind].items()})


def allowed_tools(config, repo_name, spelled, here, number=None):
    """What a private pass may run without asking: the skill, reading files, gh pr view/diff/checks/list, gh run
    view (a failed job's log too: gh run view <run> --log-failed) and gh run list (a repo's past runs, to check a
    claim about them), grep, rg and find (bin/searchreads.py), git's reading commands (git fetch only plain: an option
    of it runs a command; no -C: the prompt says git runs in its folder), watch-prs.py self-start and self-end, refs.py
    (the reference repos, fetched and read), jarentry.py (a file inside a dependency jar), the skill's config.sh and the
    ticket's fetch (printed only: denied_tools()), writing only in its repo's self-review folder and, for its own pass
    on PR `number`, its status file (its card's steps: bin/reviews/passloop.py), what it needs to answer your session
    (thread_tools()) and pr-watch-ctl.sh report (a PR Watch problem it notices); pr-watch's scripts in `here`."""
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob"]
            + [f"Bash(gh {what} *)" for what in ("pr view", "pr diff", "pr checks", "pr list", "run view", "run list")]
            + gitreads.allowed() + searchreads.allowed()
            + ["Bash(git fetch)", "Bash(git fetch origin)"]
            + [f"Bash({start} {what} *)" for start in spelled(os.path.join(here, "watch-prs.py"))
               for what in ("self-start", "self-end")]
            + [f"Bash({start} *)" for path in (os.path.join(here, "refs.py"), jobfiles.jar(here),
                                               f"{skills}/pr-review/config.sh") for start in spelled(path)]
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"]
            + [f"Bash({start} *)" for start in myprs.fetch_starts(spelled)]   # the ticket, printed
            + [f"Edit(/{folder(config, repo_name)}/**)"]
            + ([f"Edit(/{reviews.status_path(config, repo_name, number)})"] if number is not None else [])
            + thread_tools(spelled) + jobfiles.ctl_tools(here, spelled, "report"))


def thread_tools(spelled):
    """What a review needs to answer your session (bin/threadreview.py): its answer (threadreply.py), the marks
    (selfmark.py), each round's verdict (settlefinding.py), the read of your fixes before the push (localreview.py)
    and the reading of a push recorded as that head's review (threadread.py), as bin/threadreview.py spells them."""
    here = os.path.dirname(os.path.abspath(__file__))
    return [f"Bash({start} *)" for script in ("threadreply.py", "selfmark.py", "settlefinding.py", "localreview.py",
                                              "threadread.py")
            for start in spelled(os.path.join(here, script))]


def launch_flags(config, repo_name, spelled):
    """Claude Code's flags of a private pass after its allowed list. Its record folder is added to the session's own
    folders (made first if new), so an ls there runs. Outside them Claude Code asks before even a read-only command,
    and don't-ask mode refuses it whatever the list says: an ls of the record folder was refused (2026-10-07).
    Writing there still needs the list's Edit rule. Then what it may never run (denied_tools())."""
    record_folder = folder(config, repo_name)
    os.makedirs(record_folder, exist_ok=True)
    return ["--add-dir", record_folder, "--disallowedTools", *denied_tools(spelled)]


def denied_tools(spelled):
    """What a private pass may never run, also after an allowed start: git's options that run a command or write a
    file, gh's --web (-w), which opens a page in your browser (bin/ghbrowser.py), grep's, rg's and find's that do
    (bin/searchreads.py), and the ticket's fetch into a file (a second argument)."""
    return (gitreads.denied() + ghbrowser.denied() + searchreads.denied()
            + [f"Bash({start} * *)" for start in myprs.fetch_starts(spelled)])
