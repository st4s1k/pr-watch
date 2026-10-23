"""How far PR Watch goes on a started ticket: Fully automatic (its PRs get Auto-fix and Auto-push at first sight) or "Build
it, then I decide" (its PRs wait for you in My PRs). The switch Fully automatic on My tickets (`tickets.auto_full`, flow.py)
is every ticket's default; a story record's own "full" (a bool; Start's dialog, or the card's Flow switch) wins, and a
record with none follows the switch. A story record's "prs" are the PRs of the story seen so far, "<repo>#<PR>", so a
flip reaches them (flip(), saved()). Start's last choice from before the switch, in <state_dir>/tickets/startmode.json,
becomes the switch once (carry())."""
from __future__ import annotations

import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import fields, flow, starts  # noqa: E402

FILE = "startmode.json"
SWITCH = f"{flow.BLOCK}.{flow.FULL}"                    # the switch's key in config.json


def path(state_dir: str) -> str:
    return os.path.join(state_dir, fields.FOLDER, FILE)


def follows(record: dict) -> bool:
    """True when the record has no choice of its own: it follows the switch."""
    return not isinstance(record.get("full"), bool)


def chosen(record: dict, default: bool) -> bool:
    """The record's own choice, else `default` (the switch)."""
    return default if follows(record) else record["full"]


def resolved(record: dict, default: bool) -> dict:
    """The record with its "full" settled: its own choice, else `default` (the switch), for what only reads it."""
    result: dict = dict(record)
    result["full"] = chosen(record, default)
    return result


def kept_choice(picked: bool | None, held: dict, switch: bool) -> dict:
    """The fields a start keeps of the choice: the dialog's `picked` when it is unlike the switch ({} when like it: the
    ticket follows), else (none picked) the `held` record's own, else {}."""
    if picked is not None:
        return {"full": picked} if picked != switch else {}
    return {} if follows(held) else {"full": held["full"]}


def full(config: dict, story: str) -> bool:
    """True when the story is Fully automatic: its record's own choice, else the switch."""
    return chosen(starts.kept(config["state_dir"]).get(story) or {}, flow.on(config, flow.FULL))


def fully_automatic(config: dict, story: str | None) -> bool:
    """True while PR Watch's own session holds the story (its start kept with its session) and it is Fully automatic."""
    record = starts.kept(config["state_dir"]).get(story) or {}
    return bool(story) and bool(record.get("session")) and chosen(record, flow.on(config, flow.FULL))


def story_of(state_dir: str, repo: str, keys: set) -> str | None:
    """The story whose session works in `repo` and whose tickets (its key, its record's key, the subtask before it and its subtasks) meet
    `keys`, else None."""
    for story, record in starts.kept(state_dir).items():
        if isinstance(record, dict) and record.get("repo") == repo \
                and keys & {story, record.get("key"), record.get("after"), *(record.get("subtasks") or [])}:
            return story
    return None


def _change(state_dir: str, story: str, change) -> dict:
    """The story's record changed by `change(record) -> record` under starts.settle(); the new record, {} with none."""
    while True:
        record = starts.kept(state_dir).get(story)
        if not record:
            return {}
        changed = change(dict(record))
        if changed == record or starts.settle(state_dir, story, record, changed):
            return changed


def adopt(state_dir: str, story: str, pr_key: str) -> None:
    """The PR "<repo>#<PR>" is one of the story's, kept in its record's "prs"."""
    _change(state_dir, story, lambda record: dict(record, prs=sorted({*(record.get("prs") or []), pr_key})))


def flip(state_dir: str, story: str, on: bool) -> list:
    """The story is Fully automatic (`on`) or not; the PRs "<repo>#<PR>" of it seen so far."""
    return list(_change(state_dir, story, lambda record: dict(record, full=on)).get("prs") or [])


def adopt_prs(config: dict, repo: str, found: dict) -> set:
    """The PRs of `repo` seen at first sight, `found` {number: the ticket keys of its branch and title}: each is
    adopted by its story (story_of()); the "<repo>#<PR>" of those whose story is Fully automatic."""
    state_dir, full_prs = config["state_dir"], set()
    for number, keys in found.items():
        story = story_of(state_dir, repo, keys)
        if story:
            pr_key = f"{repo}#{number}"
            adopt(state_dir, story, pr_key)
            if full(config, story):
                full_prs.add(pr_key)
    return full_prs


def saved(config: dict, changed: list) -> None:
    """save.done: the switch flipped: Auto-fix and Auto-push of the open PRs of every ticket that follows it follow it."""
    flipped = [after is True for key, _, after in changed if key == SWITCH]
    if not flipped:
        return
    from tickets import ticketauto                     # here: tickets.api loads it too
    prs = [pr for record in starts.kept(config["state_dir"]).values() if follows(record) for pr in record.get("prs") or []]
    ticketauto.switch(config, prs, flipped[-1])


def carry(host: Host, state_dir: str) -> None:
    """check: Start's last choice from before the switch (startmode.json) becomes the switch, unless it is set; then
    the file goes."""
    mode = path(state_dir)
    if not os.path.exists(mode):
        return
    from settings import api as settings               # here: settings loads the features' points
    picked = files.read_json(mode).get("full") is True
    try:
        raw = settings.read_raw()
    except (OSError, ValueError):                      # no config.json, or one that does not parse: the next check
        return
    block = raw.setdefault(flow.BLOCK, {})
    if flow.FULL not in block:
        block[flow.FULL] = picked
        settings.save_config(host, raw, by="update: Start's last choice")
    os.remove(mode)


def register(host: Host) -> None:
    """The switch's flip reaches the tickets that follow it (save.done); Start's last choice becomes the switch (check)."""
    host.on("save.done", saved)
    host.on("check", lambda config, state_dir, at: carry(host, state_dir))
