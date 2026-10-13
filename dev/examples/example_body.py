"""Builds the new finished lock body for one past pass, from its session log and step starts (an example, by hand):
    example_body.py <session.jsonl> <status.steps.json> <checkout folder> <finished ISO> > body.md"""
import json
import os
import re
import sys
from datetime import datetime, timezone

STEPS = [("Lock", "Holds the merge while the review runs"), ("Ticket", "Reads the story and its acceptance criteria"),
         ("Code", "Reads every changed file at the PR head"), ("Find", "Looks for problems and tries to disprove each one"),
         ("Comments", "Posts one comment per problem, on its line, with a fix"), ("Verdict", "Posts the verdict and takes the lock off")]
log, steps_file, checkout, finished = sys.argv[1:5]
HOME = os.path.expanduser("~")


def tool_calls(path):
    calls, seen = [], set()
    for line in open(path, errors="replace"):
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row.get("type") != "assistant":
            continue
        for block in (row.get("message") or {}).get("content") or []:
            if isinstance(block, dict) and block.get("type") == "tool_use" and block.get("id") not in seen:
                seen.add(block.get("id"))
                calls.append((block.get("name"), block.get("input") or {}))
    return calls


def rel(path):
    path = str(path or "")
    if path.startswith(checkout.rstrip("/") + "/"):
        return path[len(checkout.rstrip("/")) + 1:]
    return None


BOOK = "bookkeeping"


def describe(name, given):
    """(kind, text) for every action: pr-watch's own bookkeeping is kind BOOK (counted, shown as one line per step)."""
    if name in ("Read", "NotebookRead"):
        path = given.get("file_path", "")
        inside = rel(path)
        if inside:
            return ("read", f"read `{inside}`")
        key = re.search(r"/([A-Z]+-\d+)\.xml$", path)
        if key:
            return ("ticket", f"read the ticket {key.group(1)}")
        return (BOOK, "review notes")
    if name in ("Grep", "Glob"):
        pattern = given.get("pattern", "")
        path = given.get("path", "") or ""
        if HOME in pattern or (path and not rel(path) and path.rstrip("/") != checkout.rstrip("/")) \
                or re.search(r"\bPR \d+|WORK\.md|triage", pattern):
            return (BOOK, "review notes")
        where = rel(path) or ""
        return ("search", f'searched the code for "{pattern[:60]}"' + (f" in {where}" if where else ""))
    if name in ("Write", "Edit", "MultiEdit"):
        return (BOOK, "review notes" if "tickets" in given.get("file_path", "") else "status")
    if name == "Agent":
        return ("agent", "a helper agent: " + (given.get("description") or "read part of the change")[:70])
    if name != "Bash":
        return (BOOK, "session")
    cmd, said = given.get("command", ""), (given.get("description") or "").strip()
    if re.search(r"watch-prs\.py\s+claim|claim ", cmd):
        return (BOOK, "claim")
    if re.search(r"watch-prs\.py\s+(release|mark)", cmd):
        return (BOOK, "release")
    if re.search(r"review-status\.py|\brm\b.*status|TaskStop", cmd):
        return (BOOK, "status")
    if re.search(r"config\.sh|gh repo view", cmd):
        return (BOOK, "setup")
    if re.search(r"reviews/\d+/dismissals|minimizeComment|watch-prs\.py\s+hide", cmd):
        return (BOOK, "lock")
    if re.search(r'REQUEST_CHANGES|"event":\s*"REQUEST', cmd):
        return (BOOK, "lock")
    low = said.lower()
    if re.search(r"\b(mark|release|fold away|claim)\b", low):
        return (BOOK, "end of pass" if re.search(r"mark|release|fold", low) else "claim")
    if said and re.search(r"\b(post|reply|resolve|approve|delete|comment|dismiss)\b", low) and not low.startswith(("read", "list", "re-check", "check")):
        return ("post", said[0].lower() + said[1:80])
    if said:
        return ("cmd", said[0].lower() + said[1:80])
    if re.search(r"gh pr diff|git diff", cmd):
        return ("cmd", "read the diff")
    if "gh pr checks" in cmd:
        return ("cmd", "read the CI checks")
    return ("cmd", "ran a command")


calls = tool_calls(log)
saved = json.load(open(steps_file))
starts = {int(k): v for k, v in (saved.get("starts") or saved).items()}
starts.setdefault(1, 0)
order = sorted(starts)


def step_of(index):
    step = 1
    for number in order:
        if index >= starts[number]:
            step = number
    return step


per_step = {n: [] for n in range(1, 7)}
counts = {n: 0 for n in range(1, 7)}
for index, (name, given) in enumerate(calls):
    step = step_of(index)
    counts[step] += 1
    per_step[step].append(describe(name, given))

total = sum(counts.values())
moment = datetime.fromisoformat(finished.replace("Z", "+00:00"))
local = moment.astimezone()
stamp = f"{moment:%H:%M} UTC ({local:%H:%M} GMT{local.strftime('%z')[:3].replace('+0', '+').replace('-0', '-')})"
rows = ["| | Step | What it does | State |", "|---|---|---|---|"]
for number, (name, what) in enumerate(STEPS, 1):
    state = f"done, {counts[number]} action{'s' if counts[number] != 1 else ''}" if counts[number] else "done"
    rows.append(f"| 🟢 | {number}. {name} | {what} | $\\color{{green}}{{\\textsf{{{state}}}}}$ |")
parts = []
for number, (name, _) in enumerate(STEPS, 1):
    if not counts[number]:
        continue
    seen, book = {}, {}
    for kind, text in per_step[number]:
        if kind == BOOK:
            book[text] = book.get(text, 0) + 1
        else:
            seen[text] = seen.get(text, 0) + 1
    kinds = {}
    for kind, text in per_step[number]:
        kinds.setdefault(text, kind)
    label = {"read": "read", "ticket": "ticket", "search": "search", "agent": "helper", "cmd": "check", "post": "post"}
    items = ["| What it did | Kind | × |", "|---|---|---|"]
    bar = "\\|"
    items += ["| " + text.replace("|", bar) + f" | {label.get(kinds[text], 'check')} | {n} |" for text, n in seen.items()]
    if book:
        items.append(f"| pr-watch bookkeeping ({', '.join(book)}) | bookkeeping | {sum(book.values())} |")
    state = f"done, {counts[number]} action{'s' if counts[number] != 1 else ''}"
    parts.append(f"<details><summary><b>{number}. {name}</b> · $\\color{{green}}{{\\textsf{{{state}}}}}$</summary>\n<dl><dd>\n<br>\n\n"
                 + "\n".join(items) + "\n\n</dd></dl>\n</details>")
body = (f"### 🟢 reviewed: all 6 steps done · Finished {stamp}\n\n"
        f"<details><summary><b>Steps and what the review did</b> ({total} actions)</summary>\n<dl><dd>\n<br>\n\n"
        + "\n".join(rows) + "\n\n"
        + f"<details><summary><b>What the review did</b> ({total} actions)</summary>\n<dl><dd>\n<br>\n\n" + "\n\n".join(parts)
        + "\n\n</dd></dl>\n</details>" + "\n\n</dd></dl>\n</details>")
print(body)
