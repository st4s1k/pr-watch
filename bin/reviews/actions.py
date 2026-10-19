"""What the review did: every action of a pass, in plain words, per step, from the session's own log. The lock's
folded "What the review did" (review-status.py, lockbody.py) and the reviewing card (card_did(), saved in
<status>.steps.json by the loop, read by passcard.py) are made of the same rows. Never a finding's text, never this
Mac's paths or user name."""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Callable, Collection, Dict, Iterable, List, Mapping, Optional, Set, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402
from reviews import calls as callrules  # noqa: E402
from reviews.searchcalls import bash_search  # noqa: E402
from reviews.steps import REVIEW_STEPS, coloured, plural  # noqa: E402

Call = Tuple[str, Dict[str, Any], str, Any]            # (tool name, its input, the session's folder, its id)
Done = Tuple[str, str, str]                            # (kind, what it did, why)


def tool_calls(lines: Iterable[str], seen: Optional[Set[Any]] = None, refused: Optional[Set[Any]] = None) -> List[Call]:
    """[(tool name, its input, the session's folder, its id)] of every tool call in these log lines, each once (a
    call's line can be written again: it is known by its id). The ids of the calls the session's why hook refused
    (background.py why) go into `refused`: they never ran."""
    seen = set() if seen is None else seen
    refused = set() if refused is None else refused
    calls: List[Call] = []
    said = callrules.WHY_ASKED                            # words json writes as they are: no dash in them
    for line in lines:
        if '"tool_use"' not in line and said not in line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        content = (row.get("message") or {}).get("content")
        for block in content if isinstance(content, list) else []:
            if isinstance(block, dict) and block.get("type") == "tool_result":
                text = json.dumps(block.get("content"))
                if said in text and (block.get("is_error") or "PreToolUse" in text):   # the hook's refusal
                    refused.add(block.get("tool_use_id"))
            if isinstance(block, dict) and block.get("type") == "tool_use":
                if block.get("id") is not None and block["id"] in seen:
                    continue
                seen.add(block.get("id"))
                calls.append((block.get("name") or "", block.get("input") or {}, row.get("cwd") or "", block.get("id")))
    return calls


def count_tool_calls(lines: Iterable[str]) -> int:
    return len(tool_calls(lines))


class SessionLog:
    """The session's own tool calls (`listed`), reading only what was appended since the last look."""

    def __init__(self, path: Optional[str]) -> None:
        self.path, self.offset = path, 0
        self.listed: List[Call] = []
        self.seen: Set[Any] = set()
        self.refused: Set[Any] = set()

    def calls(self) -> int:
        """How many tool calls the log holds now: what was appended since the last look read into `listed`."""
        if not self.path:
            return 0
        try:
            with open(self.path, errors="replace") as log:
                log.seek(self.offset)
                chunk = log.read()
        except OSError:
            return len(self.listed)
        complete = chunk[:chunk.rfind("\n") + 1]
        self.offset += len(complete.encode())
        self.listed += tool_calls(complete.splitlines(), self.seen, self.refused)
        return len(self.listed)


# ---------- what the review did: every action of the pass, in plain words, per step ----------
BOOK = "bookkeeping"
HOME = os.path.expanduser("~").rstrip("/")
USER = os.path.basename(HOME)
TICKET_FILE = re.compile(r"/([A-Z][A-Z0-9]+-\d+)\.xml$")
PASS_END = re.compile(r"watch-prs\.py['\"]?\s+(?:release|end-pass)\b|review-status\.py['\"]?\s+--final\b")
FINDING_CHECK = re.compile(r"\b(?:verify|verifies|disprove|finding|critic)", re.I)
VERDICT = re.compile(r"\b(?:bugs?|buggy|broken|breaks|leaks?|leaking|wrong|incorrect|missing|vulnerab\w*|unsafe|insecure"
                     r"|flaw\w*)\b", re.I)             # a suspicion said as a fact: only a verified comment says it
WHY = callrules.WHY                                    # "<what it does> — to <why>", as the skill asks
TICKET_WHY = "to know what the PR must do"
BOOK_WHY = "to keep the lock and the status current"
LOCAL_PATH = re.compile(r"(?:~|/(?:Users|home|private|var|tmp|Applications|Volumes|opt|Library))/[^\s'\"`,;)]*")
MAX_ROWS = 15
READS = ((r"\brefs\.py['\"]?\s+(?:sync|status|ls|show|grep|diff|permalink)\b", "read the reference repos"),   # no why given
         (r"\bprw['\"]?\s+libfile\s", "read a file of a pinned library"))
_TOPLEVEL: Dict[str, Optional[str]] = {}


def checkout_root(folder: Optional[str]) -> Optional[str]:
    """The top of the git checkout a session runs in (its folder itself when it is none); never the home folder or
    one above it, where every path of this Mac would look repo-relative."""
    folder = os.path.normpath(folder or "/")
    if folder not in _TOPLEVEL:
        found = commands.outside(["git", "-C", folder, "rev-parse", "--show-toplevel"], timeout=30)
        top = found.stdout.strip() if found.returncode == 0 and found.stdout.strip() else folder
        _TOPLEVEL[folder] = None if (HOME + "/").startswith(top.rstrip("/") + "/") else top
    return _TOPLEVEL[folder]


def repo_path(path: Any, roots: Collection[str]) -> Optional[str]:
    """A path inside the checkout, repo-relative; None for any other (it would name this Mac's folders)."""
    path = os.path.normpath(str(path or ""))
    for root in roots:
        if path.startswith(root.rstrip("/") + "/"):
            return path[len(root.rstrip("/")) + 1:]
    return None


def plain(said: str, roots: Collection[str]) -> str:
    """The session's own words for a command, with this Mac's paths and user name taken out."""
    if not said:
        return ""
    said = LOCAL_PATH.sub(lambda found: repo_path(found.group(0).replace("~", HOME, 1), roots) or "a local file", said)
    if len(USER) > 2:
        said = re.sub(re.escape(USER), "…", said, flags=re.I)
    said = " ".join(said.split())[:90]
    return said[:1].lower() + said[1:]


def described(said: str, roots: Collection[str]) -> Tuple[str, str]:
    """(what it did, why) from the session's "<what it does> — to <why>": the why is what the review wanted to know,
    dropped when it reads as a verdict (an old description has none: an empty why)."""
    what, why = (WHY.split(said, 1) + [""])[:2]
    why = "" if VERDICT.search(why) else why
    return plain(what, roots), plain(why, roots)


def searched(name: str, given: Mapping[str, Any], roots: Collection[str]) -> Tuple[str, str]:
    """The row of the Grep or Glob tool's call `given`, or of the Bash search that stands for it (bash_search(): a
    folder relative to the session's, the checkout's top); a search of this Mac's other folders is review notes."""
    pattern, folder = str(given.get("pattern") or ""), str(given.get("path") or "")
    if folder and not os.path.isabs(folder) and not folder.startswith("~"):
        inner = os.path.normpath(folder)
        where: Optional[str] = None if inner.startswith("..") else "" if inner == "." else inner
        outside = where is None
    else:
        where = repo_path(folder, roots) if folder else ""
        outside = where is None and os.path.normpath(folder) not in roots
    if outside or LOCAL_PATH.search(pattern) or HOME in pattern:
        return BOOK, "review notes"
    verb = "searched the code" if name == "Grep" else "looked for files"
    what = f'{verb} {"for" if name == "Grep" else "named"} "{pattern[:60]}"' if pattern else verb
    return "search", what + (f" in {where}" if where else "")


def posted(command: str) -> Optional[str]:
    """What a command that writes on GitHub posted, in fixed words (never the text it posted: a finding's text
    belongs on its line)."""
    if "event=APPROVE" in command:
        return "approve the PR"
    if "/replies" in command:
        return "reply to a comment"
    if re.search(r"\bresolve\b|resolveReviewThread", command):
        return "resolve a thread"
    if re.search(r"-X\s*DELETE", command):
        return "delete an old comment"
    if re.search(r"issues/\d+/comments", command):
        return "post the triage note"
    if re.search(r"pulls/\d+/reviews\b", command):
        return "post the review with its comments"
    if re.search(r"pulls/\d+/comments", command):
        return "post a comment on a line"
    return None


def action(name: str, given: Mapping[str, Any], roots: Collection[str]) -> Optional[Done]:
    """(kind, what it did, why) for one tool call; the why is "" when nothing says it. Kinds: read, search, check,
    post, helper, ticket, and BOOK for pr-watch's own bookkeeping (setup lookups, claim, lock, status, review notes,
    end of pass). None for a call with nothing to say: no row."""
    found = act(name, given, roots)
    if found is None:
        return None
    kind, what, *why = found
    return kind, what, BOOK_WHY if kind == BOOK else (why[0] if why else "")


def act(name: str, given: Mapping[str, Any], roots: Collection[str]) -> Optional[Tuple[str, ...]]:
    """(kind, what it did) or (kind, what it did, why) for one tool call; None for a command with no description and
    no known pattern: nothing to say. pr-watch's own scripts (calls.py OWN_STEPS) need no description: fixed
    words."""
    if name in ("Read", "NotebookRead"):
        path = str(given.get("file_path") or given.get("notebook_path") or "")
        key = TICKET_FILE.search(path)
        if key:
            return "ticket", f"read the ticket {key.group(1)}", TICKET_WHY
        inside = repo_path(path, roots)
        if inside:
            return "read", f"read `{inside}`"
        if "/tool-results/" in path:
            return "check", "read a long command output again"
        return BOOK, "review notes"
    if name in ("Grep", "Glob"):
        return searched(name, given, roots)
    if name in ("Agent", "Task"):
        said = str(given.get("description") or "").strip()
        if not said or FINDING_CHECK.search(said):
            return "helper", "a helper agent: checks one finding" if said else "a helper agent"
        what, why = described(said, roots)
        return "helper", "a helper agent: " + what, why
    if name == "Workflow":
        return "helper", "a workflow of helper agents"
    if name == "Skill":
        if "jira" in str(given.get("skill")):
            return "ticket", "used the jira-ticket skill", TICKET_WHY
        return BOOK, "session"
    if name in ("WebFetch", "WebSearch"):
        return "check", "looked something up on the web"
    if name != "Bash":
        return BOOK, "status" if name in ("Write", "Edit", "MultiEdit", "TaskStop") else "session"
    command, said = str(given.get("command") or ""), str(given.get("description") or "").strip()
    for pattern, what in ((r"watch-prs\.py['\"]?\s+(?:start-pass|self-start)\b", "start of pass"),
                          (r"watch-prs\.py['\"]?\s+claim\b", "claim"),
                          (r"watch-prs\.py['\"]?\s+(?:release|mark|end-pass|self-end)\b", "end of pass"),
                          (r"watch-prs\.py['\"]?\s+(?:hide|tidy)\b|/dismissals|minimizeComment|REQUEST_CHANGES",
                           "lock"),
                          (r"review-status\.py|^\s*rm\s|\.workflows\b|\.agents\.json", "status"),
                          (r"config\.sh|gh\s+repo\s+view|gh\s+auth\b", "setup"),
                          (r"\b(?:selfmark|settlefinding|threadread|localreview)\.py['\"]?\s", "findings"),
                          (r"pr-watch-ctl\.sh['\"]?\s+(?!reply\b)\S", "session")):
        if re.search(pattern, command):
            return BOOK, what
    search = bash_search(command)
    if search:
        return searched(*search, roots)
    if re.search(r"watch-prs\.py['\"]?\s+threads\b", command):
        return "check", "read the review threads"
    if re.search(r"\bthreadreply\.py['\"]?\s|pr-watch-ctl\.sh['\"]?\s+reply\b", command):
        return "post", "reply on a finding's thread"
    if re.search(r"watch-prs\.py['\"]?\s+resolve\b", command) or callrules.gh_writes(command):
        return "post", posted(command) or "post on the PR"
    if said and FINDING_CHECK.search(said):
        return "check", "checked a finding"               # the session's words may carry the finding: not shown
    if said:
        return "check", *described(said, roots)
    if re.search(r"gh pr diff|git diff", command):
        return "check", "read the diff"
    if "gh pr checks" in command:
        return "check", "read the CI checks"
    return next((("read", what) for pattern, what in READS if re.search(pattern, command)), None)


def pass_start(calls: List[Call], before: int) -> int:
    """Where this pass began in the session log, before its loop started at `before`: the pr-review skill loaded, or
    else its first settings lookup, or else its start-pass, claim or lock; never before the last pass that ended in the session.
    A session a person opened holds their own work too, and may review one PR after another."""
    command = lambda index: str(calls[index][1].get("command") or "") if calls[index][0] == "Bash" else ""
    anchor = next((index for index in range(before - 1, -1, -1)
                   if re.search(r"watch-prs\.py['\"]?\s+(?:claim|start-pass)\b|REQUEST_CHANGES", command(index))), None)
    if anchor is None:
        return before
    ended = max((index + 1 for index in range(anchor) if PASS_END.search(command(index))), default=0)
    skill = [index for index in range(ended, anchor)
             if calls[index][0] == "Skill" and "pr-review" in str(calls[index][1].get("skill"))]
    lookup = [index for index in range(ended, anchor) if re.search(r"config\.sh", command(index))]
    if skill:
        return skill[-1]
    return lookup[0] if lookup else anchor


def per_step(calls: List[Call], starts: Mapping[int, int], refused: Collection[Any] = ()) -> Dict[int, List[Done]]:
    """{step: [(kind, what it did, why)]}: each call in the step it happened in, but the `refused` ones (they never
    ran) and those with nothing to say (action() is None). Step 1 begins where the pass did (the loop starts after the
    lock, so it never saw step 1 begin); a call in a step the status never named counts in the step before it."""
    begins = dict(starts)
    begins[1] = pass_start(calls, min(begins.values(), default=len(calls)))
    order = sorted(begins)
    roots = {root for root in {checkout_root(folder) for _, _, folder, _ in calls if folder} if root}
    steps: Dict[int, List[Done]] = {number: [] for number in begins}
    for index, (name, given, _, key) in enumerate(calls):
        if index < begins[1] or key in refused:
            continue
        step = max(number for number in order if index >= begins[number] or number == 1)
        done = action(name, given, roots)
        if done:
            steps[step].append(done)
    if not steps[1]:
        del steps[1]                        # no claim or lock in the log before the loop: step 1 is not known
    return steps


def cell_text(text: Any) -> str:
    """Text for a table cell that renders as written: a backslash or pipe cannot break the row, HTML or math cannot
    start, and "@Transactional" is no mention of a GitHub user."""
    return (str(text).replace("\\", "\\\\").replace("|", "\\|").replace("<", "&lt;").replace(">", "&gt;")
            .replace("$", "&#36;").replace("@", "@\u2060").replace("\n", " "))


def action_rows(done: Iterable[Done], limit: int) -> List[Tuple[str, str, int]]:
    """One step's rows, [(what it did, why, ×)]: repeats of the same what and why merged, at most `limit` of the
    review's own then "and N more", pr-watch's bookkeeping one row last. The × add up to the step's count."""
    rows: Dict[Tuple[str, str], int] = {}
    book: Dict[str, int] = {}
    for kind, text, why in done:
        if kind == BOOK:
            book[text] = book.get(text, 0) + 1
        else:
            rows[(text, why)] = rows.get((text, why), 0) + 1
    listed = list(rows.items())
    shown = listed if len(listed) <= limit else listed[:max(0, limit - 1)]
    found = [(text, why, count) for (text, why), count in shown]
    rest = listed[len(shown):]
    if rest:
        found.append((f"and {len(rest)} more", "…", sum(count for _, count in rest)))
    if book:
        found.append((f"pr-watch bookkeeping ({', '.join(book)})", BOOK_WHY, sum(book.values())))
    return found


def actions_table(done: List[Done], limit: int) -> str:
    """One step's actions as "What it did | Why | ×" (action_rows()). No row of the review's own with a why (an older
    pass, a step of only bookkeeping): no Why column, so its heading never squeezes."""
    whys = any(why for kind, _, why in done if kind != BOOK)
    row = lambda text, why, count: f"| {text} | {why} | {count} |" if whys else f"| {text} | {count} |"
    lines = ["| What it did | Why | × |", "|---|---|---|"] if whys else ["| What it did | × |", "|---|---|"]
    rows = [row(cell_text(text), cell_text(why), count) for text, why, count in action_rows(done, limit)]
    return "\n".join(lines + rows)


def ran_rows(done: Iterable[Done]) -> List[Tuple[str, str, int, str]]:
    """One step's every row in the order they ran, [(what it did, why, ×, kind)]: repeats of the same row merged where
    it first ran, nothing cut; pr-watch's bookkeeping as "pr-watch bookkeeping: <what>", kind BOOK."""
    rows: Dict[Tuple[str, str, str], int] = {}
    for kind, text, why in done:
        key = (f"pr-watch bookkeeping: {text}" if kind == BOOK else text, why, kind)
        rows[key] = rows.get(key, 0) + 1
    return [(text, why, count, kind) for (text, why, kind), count in rows.items()]


def by_step(steps: Mapping[int, List[Done]],
            rows: Callable[[List[Done]], Iterable[Tuple[Any, ...]]]) -> List[List[Any]]:
    """[[step name, *row]] step by step; rows(done): one step's rows."""
    return [[REVIEW_STEPS[number - 1][0], *row] for number in sorted(steps) for row in rows(steps[number])]


def card_did(steps: Mapping[int, List[Done]], limit: int = MAX_ROWS) -> List[List[Any]]:
    """"What the review did" on the reviewing card: [[step name, what it did, why, ×]], the lock's rows step by
    step."""
    return by_step(steps, lambda done: action_rows(done, limit))


def finished_did(steps: Mapping[int, List[Done]]) -> List[List[Any]]:
    """"What the review did" of a finished pass, its card's panel: [[step name, what it did, why, ×, kind]], every row
    (ran_rows())."""
    return by_step(steps, ran_rows)


def counts(steps: Mapping[int, List[Any]]) -> Dict[int, int]:
    """{step: its action count} of per_step()'s steps: the card's counts, as the lock says them."""
    return {number: len(done) for number, done in steps.items()}


def fold(summary: str, inner: str, is_open: bool = False) -> str:
    """A fold GitHub keeps: each level indented with <dl><dd> (a quote block greys the text), a <br> gap first."""
    return (f"<details{' open' if is_open else ''}><summary>{summary}</summary>\n<dl><dd>\n<br>\n\n{inner}\n\n"
            f"</dd></dl>\n</details>")


def step_state(number: int, steps: Mapping[int, List[Any]], current: Optional[int]) -> str:
    """The words of a step's state in its fold: "done, 11 actions", "working, 6 actions so far"."""
    count = len(steps.get(number, []))
    if number == current:
        return f"working, {plural(count, 'action')} so far"
    return f"done, {plural(count, 'action')}"


def actions_fold(steps: Mapping[int, List[Done]], current: Optional[int] = None, limit: int = MAX_ROWS) -> str:
    """The folded "What the review did": one fold per step that had actions, the running step's open."""
    parts = []
    for number, (name, _) in enumerate(REVIEW_STEPS, start=1):
        if not steps.get(number):
            continue
        state = coloured(step_state(number, steps, current), "orange" if number == current else "green")
        parts.append(fold(f"<b>{number}. {name}</b> · {state}", actions_table(steps[number], limit),
                          is_open=number == current))
    total = sum(len(done) for done in steps.values())
    return fold(f"<b>What the review did</b> ({plural(total, 'action')})", "\n\n".join(parts)) if parts else ""
