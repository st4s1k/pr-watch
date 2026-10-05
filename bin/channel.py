#!/usr/bin/python3
"""Open channel on a My PRs card: the review that found the problems talks to the session that fixes them.

A press writes a channel the open-channel skill's way (skills/open-channel): a chat-log file in
<state_dir>/channels/, one row in its REGISTRY.md, named after the PR (api-199; taken: api-199-2), its first message
from "review" to the repo's short name with every open finding in the neutral form of Copy as prompt. The page
copies the join line (`/open-channel join api-199`) for a session open in the repo; the review's own session joins
as the other side (bin/channeljoin.py) and stays open while the channel is. The channel closes (the skill's close: a
close message, then the file and its row once every participant acked it, ACK_WAIT s at most; the card keeps a note
of it) by Close on the card, when the PR is merged or closed, when no finding is left open (bin/channeltalk.py), or
after auto_review.channel_hours with no new message. Each side shows busy, idle or gone from
Claude Code's own session list (bin/presence.py): the review by its session id, the repo by the sessions open in its
folder.

    channel.py watch <file>    prints a line each time the file changes, "closed: channel file deleted" when it is
                               gone (the skill's watch, as one command a review session's list allows)
"""
import json
import os
import re
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import prwatch  # noqa: E402
import channelfile  # noqa: E402
import filelock  # noqa: E402
import jobwait  # noqa: E402

ALIAS = "review"                                       # the review's side of every channel pr-watch opens
NOT_SENT = "not sent"                                  # joined: its join line sits in its window, its Enter swallowed
ACK_WAIT = 30                                          # s at most from the close message to the file's removal
CLOSER = channelfile.CLOSER
EDITS = ("Edit", "Write", "MultiEdit", "NotebookEdit")
RECORDS = "pr-channels.json"                           # in the channels folder: {"<repo>#<PR>": the card's channel}
ASK_LINE = "Questions about a finding, or what was done about it, can go here."


def folder(config):
    return os.path.join(config["state_dir"], "channels")


def registry_path(config):
    return os.path.join(folder(config), "REGISTRY.md")


def locked(config):
    """One writer at a time for the records and the registry: the page's presses and the timer's turns."""
    return filelock.locked(os.path.join(folder(config), ".channels"))


def records(config):
    try:
        with open(os.path.join(folder(config), RECORDS)) as source:
            data = json.load(source)
        return {key: value for key, value in data.items() if isinstance(value, dict)} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def save(config, data):
    prwatch.write_json(os.path.join(folder(config), RECORDS), data)


def stamp(moment):
    return moment.strftime(prwatch.STAMP)


def key_of(repo_name, number):
    return f"{repo_name}#{int(number)}"


# ---------- the registry: | name | file | ----------

def registry(config):
    """{name: file} of every channel, also the ones other sessions opened."""
    found = {}
    try:
        with open(registry_path(config)) as source:
            for line in source:
                cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
                if len(cells) == 2 and cells[0] not in ("name", "") and not set(cells[0]) <= {"-"}:
                    found[cells[0]] = cells[1]
    except OSError:
        pass
    return found


def add_row(config, name, path):
    there = os.path.exists(registry_path(config))
    with open(registry_path(config), "a") as out:
        if not there:
            out.write("| name | file |\n|---|---|\n")
        out.write(f"| {name} | {path} |\n")


def drop_row(config, name):
    try:
        with open(registry_path(config)) as source:
            lines = source.readlines()
    except OSError:
        return
    kept = [line for line in lines if not line.startswith(f"| {name} |")]
    if kept != lines:
        prwatch.write_text(registry_path(config), "".join(kept))


def pick_name(config, repo_name, number):
    """<repo>-<PR> in lowercase with hyphens; taken in the registry: -2, -3, …"""
    base = re.sub(r"[^a-z0-9]+", "-", f"{repo_name}-{int(number)}".lower()).strip("-")
    taken, name, count = registry(config), base, 1
    while name in taken:
        count += 1
        name = f"{base}-{count}"
    return name


def join_line(name, alias=None):
    return f"/open-channel join {name}" + (f" {alias}" if alias else "")


# ---------- the first message ----------

def finding_text(finding):
    """One finding as Copy as prompt gives it (the page's promptOf()), its fix in a code block: what is wrong and a
    suggested fix, never a step (no fix, test, commit or push line)."""
    where = finding.get("where")
    place = f"The PR {where}" if where else (str(finding.get("file") or "The PR")
                                             + (f":{finding['line']}" if finding.get("line") else ""))
    text = f"{place}\n{str(finding.get('problem') or '').rstrip()}"
    fix = str(finding.get("fix") or "").rstrip()
    return text + (f"\n\nSuggested fix:\n```\n{fix}\n```" if fix.strip() else "")


def findings_text(findings):
    if len(findings) == 1:
        return "Review finding\n\n" + finding_text(findings[0])
    return f"Review findings ({len(findings)})\n\n" + "\n\n".join(
        f"{index}. " + re.sub(r"\n(?!\n)", "\n   ", finding_text(finding)) for index, finding in enumerate(findings, 1))


def by_id(findings):
    """Findings each by its id, in the words of Copy as prompt: "f1 · src/app.py:3 …"."""
    return "\n\n".join(f"{item['id']} · " + finding_text(item) for item in findings)


def local_time(now):
    return now.astimezone().strftime("%Y-%m-%d %H:%M")


def first_text(config, repo, number, title, review, name, review_folder, repo_folder, now, said=None):
    """The whole file: the skill's header (participants: review, then the repo's short name) and the first message,
    from review to the repo (said: its (what, body), else every open finding)."""
    other, url = repo["name"], prwatch.pr_url(repo, number)
    findings = [finding for finding in review.get("findings") or [] if isinstance(finding, dict) and not finding.get("mark")]
    head = str(review.get("head") or "")[:7]
    what, body = said or (f"the open findings of the private review of #{number}",
                          f"{findings_text(findings) if findings else 'No open findings.'}\n\n{ASK_LINE}")
    you = f"`{repo_folder}`" if repo_folder else f"your checkout of {repo['repo']} (join with `{join_line(name, other)}`)"
    return f"""# Chat log `{name}`: {ALIAS} ⇄ {other} · {other} #{number} · findings of its private review

> **Participants.** Alias, then repo path. Run `git rev-parse --show-toplevel`: the alias whose path matches is you.
> - **{ALIAS}**: `{review_folder or "(pr-watch's review session of this PR)"}` (pr-watch's private review of #{number}; it joins as `{ALIAS}`)
> - **{other}**: {you}
>
> **Rules.** Read the whole log first. Append your message at the end; never edit another participant's
> message. Address every message `<from> → <to>`, or `<from> → all` for everyone. Work only in your own repo.
> **Watch** this file: start a Monitor that prints a line on every change (open-channel skill, step 6), and answer
> each new message addressed to you. **Leaving or closing** is a `leave` or `close` message to all; answer another's
> with one line `<you> → <them>: ack`.

---

### [{local_time(now)}] {ALIAS} → {other}: {what}

**PR:** {url} "{title or ''}", head `{head}` (the head reviewed).

{body}

---
"""


# ---------- open, close, the card ----------

def opened(config, repo_name, number):
    """The channel of this PR, open or closing, or the note of a closed one (closed), or None."""
    return records(config).get(key_of(repo_name, number))


def open_channel(config, repo, number, title, review, review_folder, now=None, said=None, more=None):
    """Writes the channel of a PR's private review (its file, its registry row, its record) and returns the record;
    one open already is returned as it is. said: the first message's (what, body), more: fields of the record
    (bin/channelsend.py: what was sent), else every open finding."""
    now = now or prwatch.clock()
    key = key_of(repo["name"], number)
    with locked(config):
        data = records(config)
        if key in data and not data[key].get("closing"):
            return dict(data[key], already=True)
        name = pick_name(config, repo["name"], number)
        path = os.path.join(folder(config), f"CHANNEL-{ALIAS.upper()}-{repo['name'].upper()}-{name}.md")
        known = dict(prwatch.repo_folders(config)).get(repo["name"])
        prwatch.write_text(path, first_text(config, repo, number, title, review, name, review_folder, known, now,
                                              said))
        add_row(config, name, path)
        record = {"name": name, "file": path, "repo": repo["name"], "pr": int(number), "openedAt": stamp(now),
                  "lastAt": stamp(now), "mtime": os.path.getmtime(path), "head": review.get("head"),
                  "line": join_line(name, repo["name"]), **(more or {})}   # the alias always: with your folder
    #                                                       as the review's, the folder alone cannot tell the two sides apart
        data[key] = record
        save(config, data)
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: channel {name} opened with the private "
                                            f"review's findings ({path})")
    return record


def joined(config, repo_name, number, how, tmux=None, why=None, session=None, log=None):
    """Who answers on the channel: how ("open session", "reopened", "fresh", NOT_SENT: typed into its window and never
    seen sent, why says what to do, or None: nobody, why), its tmux and its Claude Code session id (a new pass in the
    same tmux name is not it); log: for NOT_SENT, the size of the session's log before the paste (its growth says the
    join went since)."""
    with locked(config):
        data = records(config)
        record = data.get(key_of(repo_name, number))
        if record is None:
            return
        record.update({"joined": how, "tmux": tmux, "joinWhy": why, "session": session})
        record.pop("left", None)
        record.pop("joinLog", None)
        if log is not None:
            record["joinLog"] = log
        save(config, data)


def told(config, repo_name, number, folder):
    """pr-watch's hook told a session in `folder` about this PR's channel (bin/channelhint.py): a folder the side that
    fixes may sit in, kept newest first (bin/localreview.py reads its work there, read only)."""
    with locked(config):
        data = records(config)
        record = data.get(key_of(repo_name, number))
        if record is None or record.get("closing") or record.get("closed"):
            return
        record["folders"] = [folder, *[kept for kept in record.get("folders") or [] if kept != folder]][:5]
        save(config, data)


def left(config, repo_name, number, session, now):
    """The review side's session (its Claude Code session id) ended: nobody answers until Open channel brings it back
    (the card says so). True for the one turn that saw it first (the timer's and the dashboard's run side by side)."""
    return once(config, repo_name, number, lambda record: record.get("session") == session and not record.get("closing"),
                {"joined": None, "tmux": None, "session": None, "joinWhy": "its session ended", "left": stamp(now)})


def once(config, repo_name, number, still, changes):
    """Applies `changes` to the PR's channel record while still(record) holds, under the lock: True when it did."""
    with locked(config):
        data = records(config)
        record = data.get(key_of(repo_name, number))
        if record is None or not still(record):
            return False
        record.update(changes)
        save(config, data)
        return True


def close(config, repo_name, number, why, now=None):
    """The skill's close, its first half: the close message to all; due() removes the file and its row once every
    participant acked it, ACK_WAIT s at most. Its job is over: an update that waited for it tries now (jobwait). True
    when there was a channel to close."""
    now = now or prwatch.clock()
    with locked(config):
        data = records(config)
        record = data.get(key_of(repo_name, number))
        if record is None or record.get("closing"):
            return record is not None
        try:
            with open(record["file"], "a") as out:
                out.write(f"\n### [{local_time(now)}] {CLOSER} → all: close\n\nThe channel is closed: {why}. Each "
                          f"listener: one line `<you> → {CLOSER}: ack`, then stop your watch and write nothing more.\n")
        except OSError:
            pass
        record["closing"], record["closeWhy"] = stamp(now), why
        save(config, data)
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: channel {record['name']} closed: {why}")
    jobwait.ended(config)
    return True


def due(config, now=None, gone=()):
    """The timer's turn: a channel quiet for channel_hours, or whose PR is gone (gone: keys of PRs merged or
    closed), gets its close message; one closing loses its file and its row once every participant acked it (ACK_WAIT
    s at most), its record kept as the card's note for channel_hours. Returns the records closed (their sessions
    close: channeljoin.settle_channels())."""
    now = now or prwatch.clock()
    hours = int((config.get("auto_review") or {}).get("channel_hours") or prwatch.AUTO_DEFAULTS["channel_hours"])
    data = records(config)
    if not data:
        return []
    for key, record in list(data.items()):
        if record.get("closed") and now >= prwatch.parse_stamp(record["closed"]) + timedelta(hours=hours):
            with locked(config):                          # the card's note of a closed channel: gone after a while
                fresh = records(config)
                fresh.pop(key, None)
                save(config, fresh)
            continue
        if record.get("closing"):
            continue
        if key in gone:
            close(config, record["repo"], record["pr"], "the PR was merged or closed", now)
            continue
        try:
            mtime = os.path.getmtime(record["file"])
        except OSError:
            close(config, record["repo"], record["pr"], "its file was deleted", now)
            continue
        if mtime != record.get("mtime"):                  # a new message: the quiet time counts from now
            with locked(config):
                fresh = records(config)
                if key in fresh:
                    fresh[key].update({"mtime": mtime, "lastAt": stamp(now)})
                    save(config, fresh)
            continue
        if now >= prwatch.parse_stamp(record["lastAt"]) + timedelta(hours=hours):
            close(config, record["repo"], record["pr"], f"no new message for {hours} h", now)
    removed = []
    with locked(config):
        data = records(config)
        for key, record in list(data.items()):
            if not record.get("closing") or record.get("closed"):
                continue
            silent = channelfile.unacked(record["file"])
            if silent and now < prwatch.parse_stamp(record["closing"]) + timedelta(seconds=ACK_WAIT):
                continue
            try:
                os.remove(record["file"])
            except OSError:
                pass
            drop_row(config, record["name"])
            removed.append(record)
            data[key] = {field: record.get(field) for field in ("name", "repo", "pr", "closing", "closeWhy")}
            data[key].update({"closed": stamp(now), "noAck": silent})
        if removed:
            save(config, data)
    for record in removed:
        silent = data[key_of(record["repo"], record["pr"])]["noAck"]
        prwatch.log_action(config["state_dir"], f"{record['repo']} PR {record['pr']}: channel {record['name']} removed"
                           + (f"; no ack from {', '.join(silent)}" if silent else ", every side acked"))
    return removed


def holds(config, tmux, session):
    """True while an open channel has this review session (its tmux name and its Claude Code session id) as its other
    side: it stays open. A new pass started in that tmux name is another session: not held."""
    return bool(session) and any(record.get("tmux") == tmux and record.get("session") == session
                                 and not record.get("closing") for record in records(config).values())


def state_of(config, repo_name, number):
    """The card's channel: {name, line, joined, joinWhy, closing, last, tmux, session}, or None."""
    record = opened(config, repo_name, number)
    if not record:
        return None
    if record.get("closed"):                               # the note of a closed one: why, and who did not ack
        return {"name": record["name"], "closed": record["closed"], "closeWhy": record.get("closeWhy"),
                "noAck": record.get("noAck") or [], "tmux": None, "session": None}
    last = channelfile.last_message(record["file"])
    return {"name": record["name"], "line": record.get("line") or join_line(record["name"]),
            "joined": record.get("joined"), "joinWhy": record.get("joinWhy"), "openedAt": record.get("openedAt"),
            "closing": record.get("closing"), "last": last, "tmux": record.get("tmux"), "left": record.get("left"),
            "session": record.get("session"), "noAnswer": bool(last and last["text"].startswith(f"{CLOSER} → ")
                                                              and "no answer from" in last["text"])}


def answer_edit(config, call):
    """True for an edit of a channel file Open channel wrote (<state_dir>/channels/CHANNEL-REVIEW-*.md): a session
    answering on its channel changes nothing of the PR, so a newer review never refuses it."""
    if not isinstance(call, dict) or call.get("tool_name") not in EDITS or not isinstance(call.get("tool_input"), dict):
        return False
    path = os.path.realpath(str(call["tool_input"].get("file_path") or ""))
    return os.path.dirname(path) == os.path.realpath(folder(config)) \
        and re.fullmatch(r"CHANNEL-REVIEW-[^/]+\.md", os.path.basename(path)) is not None


# ---------- the watch ----------

def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] == "watch":
        channelfile.watch(args[1])
        return
    sys.exit(__doc__)


if __name__ == "__main__":
    main()
