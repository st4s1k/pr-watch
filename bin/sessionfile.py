"""What one session's own Claude Code log says (<claude config>/projects/<folder>/<session id>.jsonl,
presence.transcript()), read in code: the steps Claude Code refused (refused_steps(), for the Errors panel), and how
many actions it took and how much of your Claude usage it used (tally(), for the Sessions sheet).

Usage is counted in units, as the maintainer's usage meter counts them: each token weighed by what it costs (list
prices, relative): output 5, input 1, cache write 1.25 (5 min) or 2 (1 h), cache read 0.1; Sonnet 0.6 of Opus, Haiku
0.2. Each reply once (its message id and request id): Claude Code writes a reply's usage on each of its blocks.
"""
import json
import os
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

DENIED = re.compile(r"Permission to use \w+\b[^\n]*?has been denied")   # Claude Code's whole answer to a refused step
MODEL = {"opus": 1.0, "fable": 1.0, "sonnet": 0.6, "haiku": 0.2}         # a model's units, of Opus's
TALLIED = {}                                           # path -> ((size, mtime), tally): a log read once per change


def text_of(content):
    """A tool result's text: a string, or a list of text blocks."""
    if isinstance(content, list):
        return " ".join(block.get("text") or "" for block in content if isinstance(block, dict))
    return content if isinstance(content, str) else ""


def blocks(path, marks):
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
                if not isinstance(entry, dict):
                    continue
                message = entry.get("message") if isinstance(entry.get("message"), dict) else {}
                content = message.get("content")
                yield entry, [block for block in content if isinstance(block, dict)] if isinstance(content, list) else []
    except OSError:
        return


def refused_steps(path):
    """What Claude Code refused in one session's log, in order, each once: the Bash command, else "<tool> <file>"."""
    asked, found = {}, []
    for _, content in blocks(path, ('"tool_use"', '"tool_result"')):
        for block in content:
            given = block.get("input") if isinstance(block.get("input"), dict) else {}
            if block.get("type") == "tool_use":
                asked[block.get("id")] = given.get("command") if block.get("name") == "Bash" else \
                    f"{block.get('name')} {given.get('file_path') or given.get('path') or ''}".strip()
            elif block.get("type") == "tool_result" and DENIED.match(text_of(block.get("content")).strip()):
                what = asked.get(block.get("tool_use_id"))
                if what and what not in found:
                    found.append(what)
    return found


def units(usage, model):
    """One reply's units: its tokens weighed by what they cost, then by its model."""
    cache = usage.get("cache_creation") if isinstance(usage.get("cache_creation"), dict) else {}
    written_1h = cache.get("ephemeral_1h_input_tokens") or 0
    written_5m = (usage.get("cache_creation_input_tokens") or 0) - written_1h
    raw = ((usage.get("input_tokens") or 0) + 1.25 * written_5m + 2 * written_1h
           + 0.1 * (usage.get("cache_read_input_tokens") or 0) + 5 * (usage.get("output_tokens") or 0))
    return raw * next((factor for name, factor in MODEL.items() if name in str(model or "")), 1.0)


def tally(path):
    """{"actions": the tool calls it made, "units": its usage} of one session's log; None when there is none. Read
    again only when the log changed."""
    try:
        seen = os.stat(path)
    except (OSError, TypeError):
        return None
    mark = (seen.st_size, seen.st_mtime)
    if TALLIED.get(path, (None,))[0] == mark:
        return TALLIED[path][1]
    actions, total, replies = 0, 0.0, set()
    for entry, content in blocks(path, ('"tool_use"', '"usage"')):
        actions += sum(1 for block in content if block.get("type") == "tool_use")
        message = entry["message"] if isinstance(entry.get("message"), dict) else {}
        usage, reply = message.get("usage"), (message.get("id"), entry.get("requestId"))
        if isinstance(usage, dict) and reply not in replies:
            replies.add(reply)
            total += units(usage, message.get("model"))
    TALLIED[path] = (mark, {"actions": actions, "units": round(total)})
    return TALLIED[path][1]
