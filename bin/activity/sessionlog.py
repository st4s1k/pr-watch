"""Export on a review session's terminal: the session's Claude Code log (<claude config>/projects/<folder>/<id>.jsonl,
health.transcript()) as one readable Markdown file, in code (no session, no tokens): the PR, the heads and the
times, then each turn: pr-watch's prompt, your messages, Claude's answers, each command with its description, and
each tool result folded to its first lines. Saved to <state_dir>/exports/<repo>-<PR>-<head>-<time>.md.
"""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from core import clock  # noqa: E402

RESULT_LINES = 6                                       # a tool result shows its first lines; the rest is counted


def text_of(content):
    """A message's or a tool result's text: a string, or the text of its text blocks."""
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return "\n".join(str(block.get("text") or "") for block in content
                         if isinstance(block, dict) and block.get("type") == "text")
    return ""


def fenced(text, info=""):
    """Text in a code fence longer than any run of backticks in it."""
    fence = "```"
    while fence in text:
        fence += "`"
    return f"{fence}{info}\n{text}\n{fence}"


def folded(text):
    lines = text.rstrip("\n").split("\n") if text.strip() else []
    if not lines:
        return "_(no output)_"
    shown, more = lines[:RESULT_LINES], len(lines) - RESULT_LINES
    return fenced("\n".join(shown)) + (f"\n\n_… {more} more line{'s' if more != 1 else ''}_" if more > 0 else "")


def tool_line(block):
    """One tool call: a command with its description, or the tool and what it was given."""
    given, name = block.get("input") if isinstance(block.get("input"), dict) else {}, block.get("name") or "a tool"
    if name == "Bash":
        said = str(given.get("description") or "").strip()
        return f"**Command**{f': {said}' if said else ''}\n\n" + fenced(str(given.get("command") or ""), "sh")
    what = given.get("file_path") or given.get("pattern") or given.get("path") or given.get("skill") \
        or given.get("description") or ""
    return f"**{name}**" + (f" `{what}`" if what else "")


def turns(path):
    """[(who, time, markdown)] from a session log, in order: "pr-watch" (its first prompt), "You", "Claude"."""
    found, prompted = [], False
    with open(path, errors="replace") as source:
        for line in source:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            if not isinstance(entry, dict) or entry.get("type") not in ("user", "assistant") or entry.get("isMeta") \
                    or entry.get("isSidechain"):
                continue
            message, at = entry.get("message") or {}, entry.get("timestamp") or ""
            content = message.get("content") if isinstance(message, dict) else None
            blocks = content if isinstance(content, list) else [{"type": "text", "text": content or ""}]
            parts = []
            for block in blocks:
                if not isinstance(block, dict):
                    continue
                kind = block.get("type")
                if kind == "text" and str(block.get("text") or "").strip():
                    parts.append(str(block["text"]).strip())
                elif kind == "tool_use":
                    parts.append(tool_line(block))
                elif kind == "tool_result":
                    parts.append(("**Result (error)**" if block.get("is_error") else "**Result**") + "\n\n"
                                 + folded(text_of(block.get("content"))))
            if not parts:
                continue
            if entry["type"] == "assistant":
                who = "Claude"
            elif all(isinstance(block, dict) and block.get("type") == "tool_result" for block in blocks):
                who = "Claude"                            # the results of its own calls
            else:
                who, prompted = ("You" if prompted else "pr-watch"), True
            if found and found[-1][0] == who and who == "Claude":
                found[-1] = (who, found[-1][1], found[-1][2] + "\n\n" + "\n\n".join(parts))
            else:
                found.append((who, at, "\n\n".join(parts)))
    return found


def markdown(path, title, facts):
    """The whole export: a title, the facts ([(label, value)]), then each turn."""
    lines = [f"# {title}", ""] + [f"- **{label}:** {value}" for label, value in facts if value] + [""]
    for who, at, text in turns(path):
        try:
            said = f" · {clock.when(at)}" if at else ""
        except (TypeError, ValueError):
            said = ""
        lines += [f"## {who}{said}", "", text, ""]
    return "\n".join(lines)


def export(config, record, path, url=None, head_now=None, now=None):
    """Writes the export of session `record` (reviews.latest() or a live session's) from its log `path`; returns
    the file's path."""
    now = now or clock.clock()
    head = (record.get("head") or "")[:7]
    facts = [("PR", url or f"{record.get('repo')} #{record.get('pr')}"), ("Reviewed head", head),
             ("The PR's head now", head_now[:7] if head_now and head and not head_now.startswith(head) else ""),
             ("Session", record.get("session")), ("Started", record.get("startedAt")),
             ("Pass ended", record.get("passEndedAt")), ("Exported", now.strftime(clock.STAMP))]
    title = f"{'Private review' if record.get('private') else 'Review'} session: {record.get('repo')} #{record.get('pr')}"
    folder = os.path.join(config["state_dir"], "exports")
    os.makedirs(folder, exist_ok=True)
    name = f"{record.get('repo')}-{record.get('pr')}-{head or 'unknown'}-{now.strftime('%Y%m%d-%H%M%S')}.md"
    out = os.path.join(folder, name)
    with open(out + ".tmp", "w") as target:
        target.write(markdown(path, title, facts))
    os.replace(out + ".tmp", out)
    return out
