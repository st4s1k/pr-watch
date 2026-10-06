#!/usr/bin/python3
"""Open channel on a My PRs card: the review joins as the other side (bin/channel.py), and the channels' turn.

The session that joins is typed into while its window is open (a pass's, or a reopened one: bin/paneinput.py, and
joined only once seen sent), else its latest session reopened with its memory, else a new session with the review's
record. Its window then gets the PR's channel name
(background.channel_name(), its record in reopened.json): a new private review of that PR starts under the PR's own
name and leaves it alone, and it closes with its channel. settle_channels() is the channels' turn: what pr-watch
says by itself in them (bin/channeltalk.py), their close, and the sessions that close with them.
"""
import os
import shlex
import sys
import traceback
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import background  # noqa: E402
import channel  # noqa: E402
import channelauto  # noqa: E402
import channelcarry  # noqa: E402
import channelsides  # noqa: E402
import channeltalk  # noqa: E402
import jobfiles  # noqa: E402
import paneinput  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import readsnow  # noqa: E402
import reviewmodels  # noqa: E402
import selfreview  # noqa: E402
import sessionhistory  # noqa: E402

JOIN = ("{line} · You are the review of {repo} #{pr}: answer questions about your findings and what was done about "
        "them; change nothing in the repo. Mark each finding the other side answers: {mark} {repo} {pr} <id> done|"
        "\"fixed locally\"|\"not relevant\"|open --why \"<one line>\" (done: a fix you see at a pushed head, with its "
        "sha). A fix they made in their checkout and did not push (they say \"fixed locally\", or auto-fix staged it): "
        "read it with {local} read {repo} {pr} (their work in the folder this channel names, against the head you "
        "reviewed; it only reads), answer per finding, mark each one it fixes \"fixed locally\" (done comes with the "
        "push), raise a new finding only on a line that work changed ({local} add {repo} {pr} <file> <line> "
        "\"<problem>\" \"<fix>\"), and once nothing is left open say `review → <them>: ready to push`: a push of exactly "
        "that change needs no new review. One they call irrelevant or will not do, with a reason: agree (not "
        "relevant, their reason as the why) or answer once with your case; if they still say no, the author's word "
        "wins: not relevant, why \"author's call: <their reason>\", never raised again. A mark set by hand on the card "
        "is final: the command refuses it, pr-watch says so here. A push they announce: {reads} start {repo} {pr} (what "
        "to read, and the findings file to write as a private review does), then {reads} end {repo} {pr}: your "
        "reading is that head's review, its result comes here as review, and the private review queued for that head "
        "leaves the queue. A leave or a close from another side: one line `review → <them>: ack`. {listen}")
LISTEN = {True: "No watch: pr-watch types each new message to you into this window; answer it in the file.",
          False: "Watch the channel with Monitor running: {watch} {file}"}   # a channel from before pr-watch carried
FRESH = (" · Your findings are in {record}; read the PR with gh pr view {pr} and gh pr diff {pr}. This is a new session: "
         "the review's own could not be opened again ({why}).")


def command(script):
    """A pr-watch script as the channel's list spells it (selfreview.channel_tools())."""
    return " ".join(background.spelled(os.path.join(HERE, script))[:1])


def join_text(config, record):
    """What the review's session gets: the join line with its alias, who it is, its marks, its reading of a push
    (channelread.py), and that pr-watch brings each message (a channel from before: its watch, channel.py watch)."""
    listen = LISTEN[bool(record.get("carried"))].format(watch=f"{command('channel.py')} watch",
                                                        file=shlex.quote(record["file"]))
    return JOIN.format(line=channel.join_line(record["name"], channel.ALIAS), repo=record["repo"], pr=record["pr"],
                       mark=command("selfmark.py"), local=command("localreview.py"), reads=command("channelread.py"),
                       listen=listen)


NOT_TOLD = "the review was not told to join: Open terminal and press Enter"


def not_sent(config, repo_name, number, name):
    """The join line sits in the review's window, not sent: one Errors record, which goes once it is sent, its window
    ends or its channel closes (told_over())."""
    prwatch.report(background.SOURCE, "warning", f"{repo_name} #{number}: {NOT_TOLD} (tmux {name}: its join line "
                   "stayed in its input after Enter twice)",
                   fix_hint="Open terminal on its My PRs card and press Enter: the review joins its channel.",
                   state_dir=config["state_dir"], repo=repo_name, recovers=True, group=not_told_group(repo_name, number))


def not_told_group(repo_name, number):
    """One Errors record per PR: two PRs of a repo never share it (the record's key drops numbers)."""
    return f"join not sent {repo_name}#{int(number)}"


def told_over(config, record):
    """A join not sent no longer waits for your Enter: its Errors record goes."""
    prwatch.recovered(background.SOURCE, NOT_TOLD, state_dir=config["state_dir"], repo=record["repo"],
                      group=not_told_group(record["repo"], record["pr"]))


def log_of(record):
    """The log Claude Code keeps of the channel's review session, or None."""
    return presence.transcript(record["session"]) if record.get("session") else None


def settle_not_sent(config, now):
    """Each join left in the review's window (channel.NOT_SENT): sent since (you pressed Enter in its terminal: its
    session's log got it; with no log kept, its input line no longer holds it), it is joined from then; its window gone,
    the review left without a word in the channel (it never joined). Either way its Errors record goes. Returns what
    to log."""
    said = []
    for record in channel.records(config).values():
        if record.get("joined") != channel.NOT_SENT or record.get("closing") or not record.get("tmux"):
            continue
        repo_name, number = record["repo"], record["pr"]
        if answering(config, record) is False:
            if channel.left(config, repo_name, number, record.get("session"), now):
                told_over(config, record)
                said.append(f"{repo_name} PR {number}: the review's window ended before its join of channel "
                            f"{record['name']} was sent")
        elif paneinput.sent(record["tmux"], join_text(config, record), log_of(record), record.get("joinLog"),
                            look=record.get("joinLog") is None) \
                and channel.once(config, repo_name, number, lambda kept: kept.get("joined") == channel.NOT_SENT,
                                 {"joined": "open session", "joinWhy": None, "joinLog": None}):
            told_over(config, record)
            said.append(f"{repo_name} PR {number}: the review's join of channel {record['name']} was sent from its "
                        f"window (tmux {record['tmux']})")
    return said


SAID = {None: "nobody joined its channel: {why}", channel.NOT_SENT: "{why} (tmux {tmux})"}   # else joined


def said(how, tmux, why):
    """actions.log's words for a join: never "joined" for one not sent."""
    return SAID.get(how, "the review joined its channel ({how}, tmux {tmux})").format(how=how, tmux=tmux, why=why)


def type_join(config, name, live, text, repo_name, number, now):
    """The join typed into an open window, held for the channel first (a new pass of the PR meanwhile leaves it
    alone; one not sent waits in it for your Enter), then pasted (bin/paneinput.py). Returns ((how, tmux, why,
    session) as join_channel() says it, the size of its log before the paste when not sent)."""
    held = hold(config, name, repo_name, number, now)
    log = presence.transcript(live["session"]) if live.get("session") else None
    before = paneinput.size(log)
    typed = paneinput.type_into(held, text, log, before)
    if typed == paneinput.REFUSED:
        return (None, None, "tmux did not take the join line", None), None
    if typed == paneinput.NOT_SENT:
        not_sent(config, repo_name, number, held)
        return (channel.NOT_SENT, held, NOT_TOLD, live.get("session")), before
    return ("open session", held, None, live.get("session")), None


def join_channel(config, repo_name, number, now=None):
    """The review of a PR joins its channel (channel.open_channel()) as its other side: typed into its session while
    its window is open (the channel's own, a pass's, or a reopened one), else its latest session reopened with its
    memory (background.reopen(), the join as its first message), else a new session with the review's record and the
    PR's diff. Its window then takes the channel's name (hold()). Records who joined on the channel (and its session
    id: a new pass is not it); returns (how, tmux, why, session): how "open session", "reopened", "fresh",
    channel.NOT_SENT (typed, never seen sent: why says what to do) or None (why)."""
    now = now or prwatch.clock()
    record = channel.opened(config, repo_name, number)
    if not record or record.get("closing"):
        return None, None, "the channel is closed"
    text, own = join_text(config, record), background.session_name(repo_name, number)
    for name in (background.channel_name(repo_name, number), own, background.reopened_name(repo_name, number)):
        live = background.load(background.home(config, "sessions.json" if name == own else "reopened.json"), {}).get(name)
        if isinstance(live, dict) and not live.get("pending") and background.alive(name):
            how, log = ((None, None, "its review runs now", None), None) if name == own and not live.get("passEndedAt") \
                else type_join(config, name, live, text, repo_name, number, now)
            channel.joined(config, repo_name, number, *how, log=log)
            return how
    try:
        name = background.reopen(config, repo_name, number, now, first=text)
        session = background.session_at(config, name)    # before hold() moves its record
        how = ("reopened", hold(config, name, repo_name, number, now), None, session)
    except background.Nothing as why:
        try:
            name = fresh_session(config, repo_name, number, text + FRESH.format(
                record=shlex.quote(selfreview.record_path(config, repo_name, number)), pr=int(number), why=why), now)
            session = background.session_at(config, name)
            how = ("fresh", hold(config, name, repo_name, number, now), str(why), session)
        except Exception as failure:
            how = (None, None, f"{why}; a new session did not start either: {prwatch.one_line(failure, 200)}")
    except Exception as failure:
        how = (None, None, f"its session did not reopen: {prwatch.one_line(failure, 200)}")
    how += (None,) * (4 - len(how))
    channel.joined(config, repo_name, number, *how)
    return how


def hold(config, name, repo_name, number, now):
    """The window that joined takes the PR's channel name, its record (a pass's from sessions.json, or a reopened one)
    moved into reopened.json: a new pass of the PR starts under the PR's own name and leaves it alone, and it closes as
    a reopened one does (with its channel, or once its session ends). Returns its tmux name (name when tmux did not
    rename it)."""
    new = background.channel_name(repo_name, number)
    if name == new:
        return new
    if background.server_of(new):                         # one left from an earlier channel of this PR
        background.close_reopened(config, new, "replaced by a newer channel review") or background.kill(new)
    books = background.home(config, "sessions.json"), background.home(config, "reopened.json")
    with background.locked(books[0]), background.locked(books[1]):   # as settle takes them: no turn sees it halfway
        sessions, reopened = background.load(books[0], {}), background.load(books[1], {})
        renamed = background.tmux("rename-session", "-t", f"={name}", new)
        if renamed.returncode != 0:
            prwatch.report(background.SOURCE, "warning", f"{repo_name} #{number}: the review that joined its channel "
                           f"keeps tmux {name}: {prwatch.one_line(renamed.stderr or renamed.stdout, 200)}",
                           fix_hint="A new private review of the PR ends it; Open channel on the card brings it back.",
                           state_dir=config["state_dir"])
            return name
        kept = sessions.pop(name, None) if isinstance(sessions.get(name), dict) else reopened.pop(name, None)
        reopened[new] = dict(kept if isinstance(kept, dict) else {"repo": repo_name, "pr": int(number)}, tmux=new,
                             openedAt=background.stamp(now), lastInput=background.stamp(now))
        background.save_sessions(config, sessions)
        prwatch.write_json(books[1], reopened)
        sessionhistory.moved(config, name, new, now)      # the same session, in its channel's window now
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: the review's window for its channel is tmux "
                                            f"{new} now (was {name})")
    return new


def fresh_session(config, repo_name, number, prompt, now=None):
    """A new session for a channel when the review's own cannot be opened again: in the repo's folder (yours, or
    pr-watch's copy), with a private review's list, as reopened_name() (reopened.json, fresh), then held for the
    channel (hold()). Returns its tmux name; raises RuntimeError saying why not."""
    now, name = now or prwatch.clock(), background.reopened_name(repo_name, number)
    repo = next((entry for entry in config["repos"] if entry["name"] == repo_name), None)
    claude = background.tool("claude")
    if repo is None:
        raise RuntimeError("its repo is no longer watched")
    if not (claude and background.tool("tmux")):
        raise RuntimeError("tmux or Claude Code is not installed")
    where = background.checkout(config, repo)
    if background.server_of(name):
        background.close_reopened(config, name, "replaced by a newer channel review") or background.kill(name)
    session, (flags, choice) = str(uuid.uuid4()), reviewmodels.chosen(config, "channel")
    here = jobfiles.link(config, session)
    done = background.tmux(
        "new-session", "-d", "-s", name, "-c", where, "-e", f"PR_WATCH_BACKGROUND={name}",
        "-e", f"PR_WATCH_CONFIG={prwatch.config_path()}", "-e", f"PATH={background.pane_path(claude)}",
        "-e", background.NO_BYTECODE, claude, prompt, "--session-id", session,
        "--name", f"review {repo_name} #{int(number)} · channel", "--permission-mode", "dontAsk",
        "--settings", background.hook_settings(here), *flags,
        "--allowedTools", *selfreview.allowed_tools(config, repo_name, background.spelled, here),
        "--disallowedTools", *selfreview.denied_tools(background.spelled))
    if done.returncode != 0:
        raise RuntimeError("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 200))
    path = background.home(config, "reopened.json")
    with background.locked(path):
        records = background.load(path, {})
        records[name] = {"session": session, "name": background.session_name(repo_name, number), "repo": repo_name,
                         "pr": int(number), "where": where, "private": True, "fresh": True, "tmux": name, **choice,
                         "openedAt": background.stamp(now), "lastInput": background.stamp(now)}
        prwatch.write_json(path, records)
        sessionhistory.started(config, records[name], now, "channel review")
    with background.locked(background.home(config, "sessions.json")):
        background.keep_timer()
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: a new review session joined its channel "
                                            f"(tmux {name})")
    return name


def answering(config, record):
    """True while the channel's review session runs in its window (the same Claude Code session: a new pass in that
    name is not it), False once it ended, None when tmux cannot tell (not on the PATH)."""
    if not background.tool("tmux"):
        return None
    return background.alive(record["tmux"]) and background.session_at(config, record["tmux"]) == record.get("session")


def pending(config, repo_name, number):
    """True while a private review of this PR runs or is queued, or the channel's review reads a push of it
    (bin/channelread.py): its result goes into the channel, so the channel is not closed for having nothing left
    until then."""
    running = background.load(background.home(config, "sessions.json"), {}).get(background.session_name(repo_name, number))
    queued = background.load(background.home(config, "queue.json"), [])
    return isinstance(running, dict) and not running.get("passEndedAt") and not running.get("conflict") \
        or bool(readsnow.channel_reads(config, repo_name, number)[0]) \
        or any(isinstance(entry, dict) and entry.get("private") and (entry.get("repo"), str(entry.get("pr")))
               == (repo_name, str(number)) for entry in queued)


def settle_channels(config, now, gone=()):
    """The channels' turn: a join not sent (settle_not_sent()), what pr-watch says in them by itself (channeltalk.turn(): a review side that ended, a
    message with no answer, a channel with nothing left open), each message carried to the side it is for
    (channelcarry.due(): in a process of its own), then channel.due() (a quiet one, or one whose PR is
    gone, gone: "<repo>#<PR>" keys, is closed), the review's join of a channel that opened by itself
    (channelauto.due_joins(): in a process of its own), and a closed one's session closes with it. Returns what to
    log."""
    said = []
    channelsides.observe(config, now)
    try:
        said += [(line, None) for line in settle_not_sent(config, now)]
        said += [(line, None) for line in channeltalk.turn(
            config, now, lambda record: answering(config, record), lambda *pr: selfreview.read(config, *pr),
            lambda *pr: pending(config, *pr))]
        said += [(line, None) for line in channelcarry.due(config, now)]   # before due(): a close just said is carried too
        removed = channel.due(config, now, gone)
        said += [(line, None) for line in channelauto.due_joins(config, now)]   # after the closes: none for a merged PR
    except Exception as failure:                          # a channel must never stop the sessions' turn
        prwatch.report(background.SOURCE, "warning", f"The channels' turn failed: {prwatch.one_line(failure, 200)}",
                       detail=traceback.format_exc(), state_dir=config["state_dir"])
        return said
    for record in removed:
        if record.get("joined") == channel.NOT_SENT:      # closed while its join waited for your Enter
            told_over(config, record)
        tmux_name = record.get("tmux") or ""
        if tmux_name and background.close_reopened(config, tmux_name, "channel closed"):
            said.append((f"{record['repo']} PR {record['pr']}: its channel {record['name']} closed, and the review "
                         f"session that answered on it (tmux {tmux_name})", None))
    return said
