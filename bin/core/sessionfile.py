"""What one session's own Claude Code log says (<claude config>/projects/<folder>/<session id>.jsonl,
health.transcript()), read in code: the steps Claude Code refused (refused_steps(), for the Errors panel), how
many actions it took and how much of your Claude usage it used (tally(), for the Sessions sheet), and the question its
last words ask (question(): a review that asked in its own window, which nobody reads, for the My PRs card).

Usage is counted in units, as the maintainer's usage meter counts them: each token weighed by what it costs (list
prices, relative): output 5, input 1, cache write 1.25 (5 min) or 2 (1 h), cache read 0.1; Sonnet 0.6 of Opus, Haiku
0.2. Each reply once (its message id and request id): Claude Code writes a reply's usage on each of its blocks.
"""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Callable, Dict, Iterable, Iterator, List, Optional, Sequence, Tuple, TypeVar

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import one_line  # noqa: E402

Entry = Dict[str, Any]                                 # one line of the log, parsed
Block = Dict[str, Any]                                 # one content block of an entry: text, tool_use, tool_result
Read = TypeVar("Read")

DENIED = re.compile(r"Permission to use \w+\b[^\n]*?has been denied")   # Claude Code's whole answer to a refused step
NAMED_BY = ("file_path", "path", "url", "query")   # what names a refused step other than Bash: a file, a page, a search
MODEL = {"opus": 1.0, "fable": 1.0, "sonnet": 0.6, "haiku": 0.2}         # a model's units, of Opus's
TALLIED: Dict[str, Any] = {}                           # path -> ((size, mtime), tally): a log read once per change
REPLIED: Dict[str, Any] = {}                           # path -> ((size, mtime), replies): the same
ASKED: Dict[str, Any] = {}                             # path -> ((size, mtime), question): the same
LAST_TURN = 524288                                     # bytes of the log's end read for its last words
QUEUED = "queued_command"                              # Claude Code's entry for a message typed while it was busy
QUESTION = 200                                         # a question on the card, at most
AROUND = "*_`\"' >#-"                                  # markdown and quotes around a line's words
ASIDE = re.compile(r"\s*\([^()]*\)$")                  # "(yes/no)" after a question
SENTENCE = re.compile(r"(?<=[.!?])\s+")


def fields(value: Any) -> Dict[str, Any]:
    """`value` when it is a JSON object, else {}: a log line's parts may be missing or of another shape."""
    return value if isinstance(value, dict) else {}


def text_of(content: Any) -> str:
    """A tool result's text: a string, or a list of text blocks."""
    if isinstance(content, list):
        return " ".join(block.get("text") or "" for block in content if isinstance(block, dict))
    return content if isinstance(content, str) else ""


def blocks(path: str, marks: Sequence[str]) -> Iterator[Tuple[Entry, List[Block]]]:
    """Each (entry, its content blocks) of the log at `path` whose line holds one of `marks` (a cheap look before the
    parse); none when it cannot be read."""
    try:
        with open(path, errors="replace") as log:
            for line in log:
                if not any(mark in line for mark in marks):
                    continue
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                if isinstance(entry, dict):
                    yield entry, entry_blocks(entry)
    except OSError:
        return


def entry_blocks(entry: Entry) -> List[Block]:
    """A log entry's content blocks; a message given as one string is one text block."""
    content = fields(entry.get("message")).get("content")
    if isinstance(content, str):
        return [{"type": "text", "text": content}]
    return [block for block in content if isinstance(block, dict)] if isinstance(content, list) else []


def tail(path: Optional[str], size: int, marks: Sequence[bytes] = ()) -> List[Entry]:
    """The entries in the last `size` bytes of the log at `path`, only the lines holding one of `marks` (bytes) when
    given (a cheap look before the parse), the side chains left out; none when it cannot be read."""
    if not path:
        return []
    try:
        with open(path, "rb") as log:
            end = log.seek(0, os.SEEK_END)
            log.seek(max(0, end - size))
            lines = log.read().split(b"\n")                # a line cut at the start never parses
    except OSError:
        return []
    found = []
    for line in lines:
        if marks and not any(mark in line for mark in marks):
            continue
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if isinstance(entry, dict) and not entry.get("isSidechain"):
            found.append(entry)
    return found


def typed(entry: Entry) -> str:
    """The text of a message the session was given, from one log entry (its first prompt, one typed into it, one
    queued while it was busy), or "": the results of its own calls and Claude Code's own entries are none."""
    if entry.get("type") == "attachment":
        attached = fields(entry.get("attachment"))
        return str(attached.get("prompt") or "").strip() if attached.get("type") == QUEUED else ""
    if entry.get("type") != "user" or entry.get("isMeta"):
        return ""
    return "\n".join(str(block.get("text") or "") for block in entry_blocks(entry)
                     if block.get("type") == "text").strip()


def refused_steps(path: str) -> List[str]:
    """What Claude Code refused in one session's log, in order, each once: the Bash command, else "<tool> <what it
    named>" (its file, its URL or its search: NAMED_BY)."""
    asked: Dict[Any, Optional[str]] = {}
    found: List[str] = []
    for _, content in blocks(path, ('"tool_use"', '"tool_result"')):
        for block in content:
            given = fields(block.get("input"))
            if block.get("type") == "tool_use":
                asked[block.get("id")] = given.get("command") if block.get("name") == "Bash" else \
                    f"{block.get('name')} {next((given[key] for key in NAMED_BY if given.get(key)), '')}".strip()
            elif block.get("type") == "tool_result" and DENIED.match(text_of(block.get("content")).strip()):
                what = asked.get(block.get("tool_use_id"))
                if what and what not in found:
                    found.append(what)
    return found


def units(usage: Dict[str, Any], model: Optional[str]) -> float:
    """One reply's units: its tokens weighed by what they cost, then by its model."""
    cache = fields(usage.get("cache_creation"))
    written_1h = cache.get("ephemeral_1h_input_tokens") or 0
    written_5m = (usage.get("cache_creation_input_tokens") or 0) - written_1h
    raw = ((usage.get("input_tokens") or 0) + 1.25 * written_5m + 2 * written_1h
           + 0.1 * (usage.get("cache_read_input_tokens") or 0) + 5 * (usage.get("output_tokens") or 0))
    return raw * next((factor for name, factor in MODEL.items() if name in str(model or "")), 1.0)


def per_change(kept: Dict[str, Any], path: Optional[str], read: Callable[[str], Read],
               none: Optional[Read] = None) -> Optional[Read]:
    """read(path), kept in `kept` ({path: ((size, mtime), what it read)}) and done again only when the log changed;
    `none` when there is no log."""
    if not path:
        return none
    try:
        seen = os.stat(path)
    except OSError:
        return none
    mark = (seen.st_size, seen.st_mtime)
    if kept.get(path, (None,))[0] != mark:
        kept[path] = (mark, read(path))
    return kept[path][1]


def tally(path: Optional[str]) -> Optional[Dict[str, Any]]:
    """{"actions": the tool calls it made, "units": its usage} of one session's log; None when there is none. Read
    again only when the log changed."""
    return per_change(TALLIED, path, counted)


def counted(path: str) -> Dict[str, Any]:
    """tally() of the log at `path`, read now."""
    actions = sum(1 for _, content in blocks(path, ('"tool_use"',)) for block in content
                  if block.get("type") == "tool_use")
    return {"actions": actions, "units": round(sum(units_of for _, units_of in read_replies(path)))}


def replies(path: Optional[str]) -> List[Tuple[str, float]]:
    """[(its time, its units)] of each reply in the log at `path`, once, in order; none without a log. Read again only
    when the log changed."""
    return per_change(REPLIED, path, read_replies, []) or []


def read_replies(path: str) -> List[Tuple[str, float]]:
    """replies() of the log at `path`, read now."""
    seen, found = set(), []
    for entry, _ in blocks(path, ('"usage"',)):
        message = fields(entry.get("message"))
        usage, reply = message.get("usage"), (message.get("id"), entry.get("requestId"))
        if isinstance(usage, dict) and reply not in seen:
            seen.add(reply)
            found.append((str(entry.get("timestamp") or ""), units(usage, message.get("model"))))
    return found


def units_since(paths: Iterable[str], since: str) -> float:
    """The units of every reply in the logs at `paths` from `since` (a stamp) on."""
    return sum(used for path in paths for stamp, used in replies(path) if stamp[:19] >= since[:19])


def question(path: Optional[str]) -> str:
    """The question the last words of the log at `path` ask, in one line, or "" (they ask nothing, or no log). Read
    again only when the log changed."""
    return per_change(ASKED, path, lambda log: asked(last_words(tail(log, LAST_TURN)))) or ""


def last_words(entries: Iterable[Entry]) -> str:
    """The text the session wrote last, or "" when a message it was given, or a call of its own, came after it."""
    last = ""
    for entry in entries:
        if typed(entry):
            last = ""
        elif entry.get("type") == "assistant":
            for block in entry_blocks(entry):
                if block.get("type") == "tool_use":
                    last = ""
                elif block.get("type") == "text" and str(block.get("text") or "").strip():
                    last = str(block["text"])
    return last


def asked(text: str) -> str:
    """The question that ends `text`, or "": the last sentence of its last line, when that ends with a question mark
    (a "(yes/no)" after it, or on a line of its own, left out)."""
    lines = [ASIDE.sub("", line.strip(AROUND)).strip(AROUND) for line in text.splitlines()]
    line = next((line for line in reversed(lines) if line), "")
    return one_line(SENTENCE.split(line)[-1], QUESTION) if line.endswith("?") else ""
