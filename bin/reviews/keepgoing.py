"""PR Watch's Opus sessions that run alone keep going when a turn ends with work still owed.

Opus 5.5 may end a turn with a report while work is owed: a summary that names the next step but does not take it, an
offer to go on, a list of decisions that block nothing. With nobody there the session sits idle. Anthropic's answer
(their page "Prompting Claude Opus 5.5", "Unattended agentic runs"; dev/specs/model-effort-tree.md) has two parts, both
here:

- STANDING, their paragraph word for word, ends the first prompt of each such session (standing()): a review of
  someone else's PR or its recheck, your private review or its recheck, PR Watch's own session on a ticket (ALONE).
  Only from the first message: a reopened or restarted session (`--resume`) gets nothing more, since a later change
  of the prompt throws away its thinking so far. A session on Sonnet, or a short pass, is unchanged.
- nudge(): such a session idle (Claude Code's list) for IDLE while its own steps say work is open gets MESSAGE, naming
  what is still open, told through the door (tell.py); at most LIMIT per task, then it is left as before. Not one that waits on
  a prompt in its window, on your answer (the caller's: a review that may be waiting, a ticket's question), or on a
  background task it started in its latest turn (background()). A second message only once it went busy and idle
  again since the first. The caller says what is open: a review's steps (review_items()), a ticket's
  (bin/ticketgoon.py).

Why: the maintainer, 2026-10-15, "queue the rest", after Anthropic's Opus 5.5 page."""
from __future__ import annotations

import json
import sys
from datetime import datetime, timedelta
from typing import Any, Dict, List, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from health import api as health  # noqa: E402
from reviews import claudedefaults, models, steps, tell  # noqa: E402

STANDING = (
    "A standing instruction from the user, the person you are working for. It is about how your turns end. A message "
    "with no tool call in it ends your turn, and the work stops there until you are asked to continue. The user has "
    "seen you end turns in four ways while work they asked for was still owed, and does not want any of them. One: a "
    "long summary of what was done that closes by announcing the next step and has no tool call, so the next thing "
    "never starts. Two: an offer to carry on with something unless the user would prefer otherwise, which stops to "
    "wait for an answer the user was not going to give. Three: a list of decisions for the user when, by your own "
    "account, none of them blocks the rest of the work. Four: deciding that this is a good place to report, because "
    "the turn has been long or a milestone is done. Status notes are welcome, and so are your recommendations on open "
    "decisions, but put them in the same message as your next tool call and carry on with whatever does not depend on "
    "the user's answer. If you notice yourself inviting the user to redirect you or offering to wait, delete it and do "
    "the next thing. The stops the user does want are the ones where nothing can move without them, or where the "
    "thing blocking you is deliberately protected from you. This does not override the need for confirmation on "
    "risky or destructive actions.")
ALONE = ("full", "recheck", "mine_first", "mine_recheck", models.PLANNING, models.BUILDING)   # the kinds that run alone
MESSAGE = "Your task still has open items: {items}. Continue with them. If one is blocked, say what is blocking it."
LIMIT = 2                                              # messages per task; after the second it is left as before
IDLE = timedelta(minutes=2)                            # idle this long: its turn ended, not a pause between two calls
OPUS = "opus"
OWN_IS_OPUS = ("", models.OWN)                         # Claude Code's own model when its settings name none: Opus 5.5
END_PASS = "end-pass"                                  # a review's last open item: the command that ends its pass
BEFORE = "start-pass, the review's steps and end-pass"   # a review's open items before its status file says a step


def opus_named(model: Any) -> bool:
    """True for a model that is Opus: "opus", "opusplan", "claude-opus-5-5"."""
    return claudedefaults.family(model).startswith(OPUS)


def opus(choice: Mapping[str, Any]) -> bool:
    """True when a session started with `choice` ({model}: models.chosen()'s) runs on Opus: Opus named, or Claude
    Code's own model when that is Opus (its env or settings.json, none named: Claude Code's default, Opus)."""
    model = choice.get("model")
    if model != models.OWN:
        return opus_named(model)
    own = claudedefaults.chosen(claudedefaults.settings(), "ANTHROPIC_MODEL", "model")
    return own in OWN_IS_OPUS or opus_named(own)


def alone(choice: Mapping[str, Any]) -> bool:
    """True for a session of a kind that runs alone (ALONE), on Opus."""
    return choice.get("kind") in ALONE and opus(choice)


def standing(choice: Mapping[str, Any]) -> str:
    """What a first prompt ends with: STANDING after a blank line for a session that runs alone on Opus (alone()),
    "" for any other."""
    return f"\n\n{STANDING}" if alone(choice) else ""


def ran_alone(record: Mapping[str, Any]) -> bool:
    """alone() of a running session's record ({kind, model, session}): Claude Code's own model as its transcript
    says it ran, once it answered (claudedefaults.ran_with())."""
    if record.get("kind") not in ALONE:
        return False
    if record.get("model") != models.OWN:
        return opus_named(record.get("model"))
    ran = claudedefaults.ran_with(str(record.get("session") or ""))
    return opus_named(ran) if ran else opus(record)


def review_items(status: str) -> str:
    """A running review's open items, from its status file: the steps from the one it is on to the last, but those it
    skips, then end-pass; BEFORE without the file or a step in it; "" while its second line says what it waits for
    (it waits: no message)."""
    try:
        step, _, waiting = steps.read(status)
    except OSError:
        return BEFORE
    if waiting:
        return ""
    if step is None:
        return BEFORE
    skips = steps.skipped(status)
    left = [steps.WORK[name] for number, (name, _) in enumerate(steps.REVIEW_STEPS, start=1)
            if number >= step and number not in skips]
    return ", ".join([*left, END_PASS])


def background(transcript: Optional[str]) -> bool:
    """True when the session's latest turn (its transcript after its last message in) started a task in the
    background (a Bash command or an agent with run_in_background): it waits for that, and its result comes back as a
    message."""
    started = False
    try:
        with open(transcript or "", errors="replace") as log:
            for line in log:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                if not isinstance(entry, dict):
                    continue
                message = entry.get("message")
                content = message.get("content") if isinstance(message, dict) else None
                if entry.get("type") == "user" and not tool_results(content):
                    started = False                       # a message in: a new turn, or the task's result
                elif entry.get("type") == "assistant" and isinstance(content, list):
                    started = started or any(isinstance(block, dict) and block.get("type") == "tool_use"
                                             and isinstance(block.get("input"), dict)
                                             and block["input"].get("run_in_background") for block in content)
    except OSError:
        return False
    return started


def tool_results(content: Any) -> bool:
    """True for a user entry that only carries tool results (a step of the same turn), not a message."""
    return isinstance(content, list) and bool(content) and all(
        isinstance(block, dict) and block.get("type") == "tool_result" for block in content)


def due(record: Mapping[str, Any], row: Optional[Mapping[str, Any]], now: datetime) -> bool:
    """True when the session of `record` gets a message now: fewer than LIMIT so far, Claude Code's list (row:
    health.newest()) shows it idle for IDLE and waiting on no prompt, idle again since its last message, and no
    background task of its latest turn runs."""
    if int(record.get("nudged") or 0) >= LIMIT or not row or row.get("busy") or row.get("waiting"):
        return False
    since = row.get("since")
    if not since or clock.parse_stamp(since) > now - IDLE:
        return False
    if record.get("nudgedAt") and since <= record["nudgedAt"]:   # it never took the last one up: not again
        return False
    return not background(health.transcript(str(record.get("session") or "")))


def nudge(config: Dict[str, Any], record: Dict[str, Any], window: str, items: str, now: datetime,
          found: Optional[List[Any]] = None, hands: Optional[tell.Hands] = None) -> Optional[str]:
    """MESSAGE naming `items` told through the door (tell.py) to the session of `record` (a running session's, of a
    kind that runs alone on Opus, in tmux `window`) when it is due(); its count and time kept in `record` ("nudged",
    "nudgedAt"). Returns the door's status, None when nothing was sent. found: health.sessions(), read when None."""
    if not window or int(record.get("nudged") or 0) >= LIMIT or not ran_alone(record):
        return None
    listed = health.sessions() if found is None else found
    if not due(record, health.newest(record.get("session"), listed), now):
        return None
    count = int(record.get("nudged") or 0) + 1
    # It typed from the start (b3ab68eaa, 2026-10-16), for a session with no socket: the door still does. The time in
    # the mark tells a second nudge of the same items from the first.
    status, _ = tell.tell(config, {
        "name": record.get("name") or window, "session": record.get("session"), "where": record.get("where"),
        "tmux": window, "key": record.get("key") or window, "what": f"go on with its open items ({count} of {LIMIT})"},
        MESSAGE.format(items=items), f"(keep going {count}, {now.strftime(clock.STAMP)})",
        hands or tell.Hands(found=listed))
    record["nudged"], record["nudgedAt"] = count, now.strftime(clock.STAMP)
    return status
