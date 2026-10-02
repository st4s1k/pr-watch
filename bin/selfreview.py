"""My PRs: a private review of your own PRs. Nothing goes to GitHub: no claim, no lock, no comment, no approval, no
status. The pass runs as a background review session does (bin/background.py: in tmux, in the My PRs queue, its
own number side by side: auto_review.at_once.mine), with a prompt and an allowed list of its own: read-only GitHub commands (gh pr view/diff/checks), git,
reading files, and writing only its findings into <state_dir>/self-review/<repo>/.

Files, per PR, in <state_dir>/self-review/<repo>/:
    <pr>.start.json the head `watch-prs.py self-start` printed and the PR's title and description it read
                    ({"head", "text"}: text_hash()): self-end records them, the head whole
    <pr>.new.json   what a pass writes: {"head", "summary", "findings": [{"file", "line", "where" ("description" or
                    "title": a finding about the PR's description or title, no file or line), "problem", "fix",
                    "earlier" (the id of the earlier finding it is, when one is still there)}], "fixed": [ids of the
                    earlier findings this head fixed]}; `watch-prs.py self-end` reads it into <pr>.json and removes it
    <pr>.json       the record the My PRs page shows: {"repo", "pr", "head" (the head reviewed), "text" (the hash of
                    the title and description it read; none in a record from before: unchanged), "reviewedAt",
                    "summary", "findings": [{"id", "file", "line", "where", "problem", "fix", "link" (the line on
                    GitHub at that head; the PR for one about its description), "since": "new"|"earlier", "mark":
                    ""|"done"|"not relevant"}], "fixed": [the earlier findings this head fixed: id, file, line, where,
                    problem, link (at the last head that named it)],
                    "previousHead", "pushSeen" (the newest head the watcher put in line for a pass: once per head),
                    "textSeen" (the newest title and description hash it put in line for a pass, at the same head;
                    kept by a pass of that head that read an older one),
                    "carried" ({"from", "main", "base", "at"}: pr-watch's Auto-rebase moved the PR with its patches
                    unchanged, and the record with it: carry()), "rebase" ({"from", "to", "main", "base", "oldBase",
                    "patches"}: its rebase changed the patches, or could not compare them: the next pass reads only
                    what changed: rebased())}
    <pr>.seen.json  {"head"}: the newest head the watcher saw on a PR of yours never reviewed here (once per head)
An earlier finding the pass does not name again (neither "earlier" of a finding nor in "fixed") counts as fixed: the
review did not find it at this head. A finding that is still there keeps its id and your mark.
With automatic review on, every PR of yours (a draft too) is reviewed here, and again after each push or edit of its
title or description (news()):
decided as an event (the working hours, the size and daily limits, its repo's Auto review), and counted then.
"""
import fcntl
import hashlib
import json
import os
import re
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402

FOLDER = "self-review"
MARKS = ("", "done", "not relevant")
WHERE = ("description", "title")                       # a finding not in a file: about the PR's own text
PROMPT = """Review your own PR {pr} of {full} ({url}) with the pr-review skill in private mode: one pass, then stop. \
pr-watch started this session in the background (tmux session {name}); its session id is {session}.
Private mode: nothing goes to GitHub. No claim, no lock, no comment, no review, no approval, no status: the person \
reads the findings on the My PRs page of the dashboard. Only read-only GitHub commands are allowed (gh pr view, gh \
pr diff, gh pr checks), git, and reading files.
It runs in don't-ask mode: a Bash call that is not one plain command is refused. So each call is one command with \
its values written in: no ;, &&, $(...) or VAR=value.
Every Bash description is "<what it does> — to <why>", the why being what you want to know, never what you found: \
"Read the error handler at the PR head — to see how errors map to HTTP status"; a description without " — to <why>" \
is refused. pr-watch's scripts need none.
Start the pass in one call: {watch} self-start {repo} {pr} {session} (it prints the head, the base, the earlier \
findings and the file to write).
Write the findings to {draft}, and nothing else anywhere: one JSON object, {{"head": the head self-start printed, \
"summary": one line, "findings": [{{"file", "line", "problem" (plain words, one problem), "fix" (a small snippet), \
"earlier" (the id of the earlier finding it is, when one is still there)}}], "fixed": [the ids of the earlier \
findings this head fixed]}}. A finding about the PR's description or title has "where": "description" (or "title") \
in place of "file" and "line", and its "fix" is the text to put there.
End it in one call: {watch} self-end {repo} {pr} {session} (it reads that file into the record). Every early stop \
ends the pass too: {watch} self-end {repo} {pr} {session} --none. That tells pr-watch the pass is over.
The pass has {limit} minutes; then pr-watch stops this session.
When it is done, say so in one line and wait: the person may attach (tmux -L pr-watch attach -t {name}) and ask \
questions. \
This window closes {stay} minutes after the end."""
GIT_READS = ("diff", "log", "show", "status", "blame", "rev-parse", "merge-base", "ls-files", "cat-file", "range-diff")
# git options that run a command or write a file: refused even after an allowed start (`git diff --output=~/x`)
GIT_DENIED = ("--output", "--upload-pack", "--open-files-in-pager", "--ext-diff", "--textconv")


def text_hash(pr):
    """The PR's title and description in one short hash: an edit of either is news for a PR of yours (news())."""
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
    ("textSeen"): the dashboard's read never reads the descriptions of every PR."""
    record = record or {}
    return current(record, head) and bool(record.get("textSeen")) and record["textSeen"] != record.get("text")


def folder(config, repo_name):
    return os.path.join(config["state_dir"], FOLDER, repo_name)


def record_path(config, repo_name, number):
    return os.path.join(folder(config, repo_name), f"{int(number)}.json")


def draft_path(config, repo_name, number):
    return os.path.join(folder(config, repo_name), f"{int(number)}.new.json")


def start_path(config, repo_name, number):
    """The head self-start printed: self-end records that head, and only a draft of it."""
    return os.path.join(folder(config, repo_name), f"{int(number)}.start.json")


class locked:
    """One writer of a PR's record at a time: a pass's end, a mark from the page, the watcher's pushSeen."""

    def __init__(self, path):
        self.path = path + ".lock"

    def __enter__(self):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        self.handle = open(self.path, "w")
        fcntl.flock(self.handle, fcntl.LOCK_EX)

    def __exit__(self, *failure):
        fcntl.flock(self.handle, fcntl.LOCK_UN)
        self.handle.close()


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


def merge(repo, number, old, draft, now):
    """The new record from the earlier one and what the pass wrote. Raises ValueError for a draft that is not one."""
    if not isinstance(draft, dict) or not isinstance(draft.get("findings", []), list):
        raise ValueError("not a findings file: an object with a findings list")
    head = text(draft.get("head"), 40)
    if not re.fullmatch(r"[0-9a-fA-F]{7,40}", head):
        raise ValueError(f"head {head!r} is not a commit")
    old = old or {}
    earlier = {item.get("id"): item for item in old.get("findings") or [] if isinstance(item, dict)}
    used = {int(key[1:]) for key in earlier if isinstance(key, str) and key[1:].isdigit()}
    count, findings, kept = max(used, default=0), [], set()
    for item in draft["findings"]:
        if not isinstance(item, dict) or not text(item.get("problem"), 10):
            raise ValueError("each finding needs a problem")
        before = earlier.get(item.get("earlier")) if isinstance(item.get("earlier"), str) else None
        if before and before["id"] not in kept:
            key, mark, since = before["id"], before.get("mark") or "", "earlier"
            kept.add(key)
        else:
            count += 1
            key, mark, since = f"f{count}", "", "new"
        where = text(item.get("where"), 20).lower()
        where = where if where in WHERE else ""
        path = "" if where else text(item.get("file"), 300).lstrip("/")
        try:
            line = 0 if where else max(0, int(item.get("line") or 0))
        except (TypeError, ValueError):
            line = 0
        findings.append({"id": key, "file": path, "line": line or None, **({"where": where} if where else {}),
                         "problem": text(item.get("problem"), 2000), "fix": text(item.get("fix"), 4000),
                         "since": since, "mark": mark,
                         "link": line_link(repo, head, path, line) if path else prwatch.pr_url(repo, number)})
    fixed = [{key: item.get(key) for key in ("id", "file", "line", "where", "problem", "link")
              if key not in ("link", "where") or item.get(key)}
             for key, item in earlier.items() if key not in kept]
    return {"repo": repo["name"], "pr": int(number), "head": head, "reviewedAt": now,
            "summary": text(draft.get("summary"), 300), "findings": findings, "fixed": fixed,
            "previousHead": old.get("head"), "pushSeen": old.get("pushSeen"),
            **({"text": draft["text"]} if draft.get("text") else {}),
            **({"textSeen": old["textSeen"]} if old.get("textSeen") and head == old.get("head") else {})}


def carry(config, repo, number, old, new, main, base, moved):
    """pr-watch's Auto-rebase pushed `new` for `old` with the PR's patches unchanged (git range-diff): the review of
    `old` holds for `new`. The record moves there: same findings and marks, each line where main's changes put it
    (moved(path, line)), its link at the new head; the watcher sees the head it expects and queues nothing. Only a
    record of `old` moves (one of an older head still has its pass to come). Returns True when it moved."""
    path = record_path(config, repo["name"], number)
    with locked(path):
        record = read(config, repo["name"], number)
        if not record or not record.get("head") or not old.startswith(record["head"]):
            return False
        for item in record.get("findings") or []:
            if not isinstance(item, dict) or not item.get("file"):
                continue
            if item.get("line"):
                try:
                    item["line"] = moved(item["file"], int(item["line"])) or item["line"]
                except Exception:                     # its old line stays: a link a little off beats none
                    pass
            item["link"] = line_link(repo, new, item["file"], item.get("line") or 0)
        record.pop("rebase", None)
        record.update(head=new, carried={"from": old, "main": main, "base": base,
                                         "at": prwatch.clock().strftime(prwatch.STAMP)})
        prwatch.write_json(path, record)
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review of {old[:7]} carried over "
                       f"to {new[:7]} (rebased on {base} {main[:7]}, patches unchanged): no new review")
    return True


def rebased(config, repo, number, result):
    """pr-watch's Auto-rebase pushed result["newHead"] for result["head"] with the patches changed (or not compared):
    the record of that head keeps what the rebase did, so the private review the push gets reads only what changed
    (start_info()). Returns True when it was kept."""
    path = record_path(config, repo["name"], number)
    with locked(path):
        record = read(config, repo["name"], number)
        if not record or not record.get("head") or not result["head"].startswith(record["head"]):
            return False
        record["rebase"] = {"from": result["head"], "to": result["newHead"], "main": result["main"],
                            "base": result["base"], "oldBase": result.get("oldBase"), "patches": result["patches"]}
        prwatch.write_json(path, record)
    return True


def after_rebase(old, head):
    """self-start's line for a pass after pr-watch's own rebase changed the patches: what to read, or None."""
    done = old.get("rebase") or {}
    if not (done.get("to") == head and done.get("from") and str(done["from"]).startswith(str(old.get("head")))):
        return None
    moved = (f"after the rebase: pr-watch's Auto-rebase moved the PR from {done['from'][:7]} onto {done['base']} "
             f"{str(done['main'])[:7]}, reviewed at {done['from'][:7]}")
    if done.get("patches") is False and done.get("oldBase"):
        return (f"{moved}; git range-diff finds its patches changed. Read only what changed: git range-diff "
                f"{done['oldBase']}..{done['from']} {done['main']}..{head} (a bad revision: git fetch origin first); the "
                "rest is as reviewed, so keep each earlier finding the rebase did not touch")
    return f"{moved}; git range-diff could not compare them: a full review"


def mark(config, repo_name, number, finding, value):
    """A finding marked done or not relevant on the page ("" takes the mark off). Returns (ok, message)."""
    if value not in MARKS:
        return False, f"not a mark: {value!r}"
    path = record_path(config, repo_name, number)
    with locked(path):
        record = read(config, repo_name, number)
        found = next((item for item in (record or {}).get("findings") or [] if item.get("id") == finding), None)
        if not found:
            return False, f"{repo_name} #{number}: no finding {finding}"
        found["mark"] = value
        prwatch.write_json(path, record)
    return True, f"{repo_name} #{number}: {finding} " + (f"marked {value}" if value else "open again")


def start_info(config, repo, number):
    """`watch-prs.py self-start`: what the pass needs, printed; exit 3 when the PR is not open or not yours."""
    what = f"{repo['name']} PR {number}"
    try:
        pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                        "number,title,body,state,author,headRefOid,headRefName,baseRefName,additions,deletions,"
                        "changedFiles,url", timeout=60)
    except RuntimeError as failure:
        print(f"not started: {what} not read: {prwatch.one_line(failure)}")
        return 1
    if pr["state"] != "OPEN":
        print(f"refused: {what} is {pr['state']}: no pass on it")
        return 3
    if (pr.get("author") or {}).get("login") != repo["me"]:
        print(f"refused: {what} is not yours: a private review is for your own PRs")
        return 3
    os.makedirs(folder(config, repo["name"]), exist_ok=True)
    draft = draft_path(config, repo["name"], number)
    if os.path.exists(draft):
        os.remove(draft)                                  # an older pass's, never read
    words = text_hash(pr)
    prwatch.write_json(start_path(config, repo["name"], number), {"head": pr["headRefOid"], "text": words})
    print(f"PR {number}: {pr.get('title')} · {pr.get('url')}")
    print(f"head: {pr['headRefOid']} ({pr.get('headRefName')}) into {pr.get('baseRefName')} · +{pr.get('additions')} "
          f"-{pr.get('deletions')} in {pr.get('changedFiles')} files")
    print(f"repo: {repo['repo']} ({repo['name']}) on {repo['host']} · me: {repo['me']}")
    for key in ("tickets_dir", "jira_site"):
        if config.get(key):
            print(f"{key}: {config[key]} (read only)")
    print("reference_repos: " + (", ".join(config.get("reference_repos") or []) or "none"))
    print(f"findings file: {draft}")
    old = read(config, repo["name"], number) or {}
    rebase = after_rebase(old, pr["headRefOid"])
    if rebase:
        print(rebase)
    if old.get("text") and old["text"] != words:
        print("title or description: changed since the last review (gh pr view shows them): check each earlier "
              "finding about them against the new text")
    findings = old.get("findings") or []
    if not findings:
        print("earlier findings: none" + (f" (reviewed at {old['head'][:7]})" if old.get("head") else ""))
    else:
        print(f"earlier findings, at {str(old.get('head'))[:7]} (id, file:line, mark, problem): name each one still "
              "there as the \"earlier\" of its finding, and each one fixed in \"fixed\"")
        for item in findings:
            place = f"the PR {item['where']}" if item.get("where") else f"{item.get('file')}:{item.get('line') or ''}"
            print(f"  {item.get('id')} {place} {item.get('mark') or 'open'} "
                  f"{prwatch.one_line(item.get('problem') or '', 160)}")
    return 0


def end(config, repo, number, none=False):
    """`watch-prs.py self-end`: the findings file read into the record (not with none: an early stop). Returns
    (exit code, message)."""
    draft, started = draft_path(config, repo["name"], number), start_path(config, repo["name"], number)
    if none:
        for path in (draft, started):
            if os.path.exists(path):
                os.remove(path)
        return 0, f"{repo['name']} PR {number}: private review ended, nothing recorded"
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
    path = record_path(config, repo["name"], number)
    with locked(path):
        try:
            record = merge(repo, number, read(config, repo["name"], number),   # the head self-start read, whole
                           dict(found, head=head, text=begun.get("text")) if isinstance(found, dict) else found,
                           prwatch.clock().strftime(prwatch.STAMP))
        except ValueError as failure:
            return 1, f"{draft}: {failure} (fix it and run self-end again)"
        prwatch.write_json(path, record)
    os.remove(draft)
    os.remove(started)
    fixed = len(record["fixed"]) if record["previousHead"] else 0
    new = sum(1 for item in record["findings"] if item["since"] == "new")
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: private review at {record['head'][:7]}: "
                       f"{len(record['findings'])} finding{'' if len(record['findings']) == 1 else 's'}"
                       + (f" ({new} new, {fixed} fixed)" if record["previousHead"] else ""))
    return 0, (f"recorded {len(record['findings'])} findings for {repo['name']} PR {number} at {record['head'][:7]}"
               + (f": {new} new, {fixed} fixed since {record['previousHead'][:7]}" if record["previousHead"] else ""))


def seen_path(config, repo_name, number):
    """The head the watcher last saw on a PR of yours never reviewed here: its first private review once per head."""
    return os.path.join(folder(config, repo_name), f"{int(number)}.seen.json")


def news(config, repo, number, head, text=None):
    """The watcher saw `head` (and the title and description hashed to `text`) on a PR of yours: "new" once per head
    while it was never reviewed here (a new PR, or one open before this rule came: each gets its first private
    review), "pushed" once per head when it was reviewed here before at another head (a new push is reviewed again),
    "edited" once per text when it was reviewed at this head with another title or description (an edit is reviewed
    again, as a push), else None. A record without its text takes this one, unchanged. Records what it saw, so the
    next check does not ask again."""
    path = record_path(config, repo["name"], number)
    with locked(path):
        record = read(config, repo["name"], number)
        if record and record.get("head"):
            if head.startswith(record["head"]):
                if text and record.get("text") == text and record.get("textSeen"):
                    record.pop("textSeen")                # edited back to the text reviewed: nothing to do
                    prwatch.write_json(path, record)
                if not text or record.get("text") == text or record.get("textSeen") == text:
                    return None
                if not record.get("text"):                # from before the hash was kept: unchanged
                    record["text"] = text
                    prwatch.write_json(path, record)
                    return None
                record["textSeen"] = text
                prwatch.write_json(path, record)
                return "edited"
            if record.get("pushSeen") == head:
                return None
            record["pushSeen"] = head
            prwatch.write_json(path, record)
            return "pushed"
        seen = seen_path(config, repo["name"], number)
        try:
            with open(seen) as source:
                if (json.load(source) or {}).get("head") == head:
                    return None
        except (OSError, ValueError, AttributeError):
            pass
        prwatch.write_json(seen, {"head": head})
    return "new"


def prompt(config, repo, number, session, name, limit, stay):
    """The session's prompt; paths quoted as in a shell (the desktop app's have spaces)."""
    watch = shlex.quote(os.path.join(os.path.dirname(os.path.abspath(__file__)), "watch-prs.py"))
    return PROMPT.format(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), session=session, name=name,
                         repo=repo["name"], watch=watch, draft=shlex.quote(draft_path(config, repo["name"], number)),
                         limit=limit, stay=stay)


def allowed_tools(config, repo_name, spelled):
    """What a private pass may run without asking: the skill, reading files, gh pr view/diff/checks, git's reading
    commands (git fetch only plain: an option of it runs a command), watch-prs.py self-start and self-end, refs.py
    (the reference repos, fetched and read) and the skill's config.sh, writing only in its repo's self-review
    folder, and its channel's tools (channel_tools())."""
    here = os.path.dirname(os.path.abspath(__file__))
    skills = os.path.join(os.path.expanduser("~"), ".claude", "skills")
    return (["Skill", "Read", "Grep", "Glob"]
            + [f"Bash(gh pr {what} *)" for what in ("view", "diff", "checks")]
            + [rule for what in GIT_READS for rule in (f"Bash(git {what})", f"Bash(git {what} *)")]
            + ["Bash(git fetch)", "Bash(git fetch origin)"]
            + [f"Bash({start} {what} *)" for start in spelled(os.path.join(here, "watch-prs.py"))
               for what in ("self-start", "self-end")]
            + [f"Bash({start} *)" for path in (os.path.join(here, "refs.py"), f"{skills}/pr-review/config.sh")
               for start in spelled(path)]
            + ["Bash(~/.claude/skills/pr-review/config.sh *)"]
            + [f"Edit(/{folder(config, repo_name)}/**)"]
            + channel_tools(config, spelled))


def channel_tools(config, spelled):
    """What a review needs to answer on its PR's channel (Open channel on its card: bin/channel.py): editing the
    channel files Open channel writes (CHANNEL-REVIEW-*.md) only, the watch as pr-watch's one command (channel.py
    watch, run by Monitor), the time for a message's header."""
    here = os.path.dirname(os.path.abspath(__file__))
    channels = os.path.join(config["state_dir"], "channels")
    return (["TaskStop", "ToolSearch", "Bash(date)", "Bash(date *)", f"Edit(/{channels}/CHANNEL-REVIEW-*.md)"]
            + [f"Bash({start} watch *)" for start in spelled(os.path.join(here, "channel.py"))])


def denied_tools():
    """What a private pass may never run, also after an allowed start: git's options that run a command or write a
    file."""
    return [f"Bash(git * {option}*)" for option in GIT_DENIED]
