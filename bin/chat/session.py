"""A chat's own session: started when the chat opens (unless a Usage tab limit holds it), told what you type, ended
when the chat closes, its window ends or it sits idle. `acts` is what reaches outside (bin/chatstart.py): launch, tell,
reachable, later, ended, close, ctl, live; the tests give a fake."""
import base64
import os
import sys
import traceback
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import spec as specs, thread  # noqa: E402
from core import clock, usagewait  # noqa: E402
from health import api as health  # noqa: E402

IDLE_WHY = "idle for 30 minutes"
IDLE = timedelta(minutes=30)                           # no message either side: the session ends, the thread stays
NO_ANSWER = timedelta(minutes=10)                      # the session said nothing to your message: the page says so
SOURCE = "Chat"                                        # the Errors panel's source
INTRO = ("pr-watch started this session for its chat \"{id}\" with your user: {name}. You talk to your user only "
         "through the chat, with `\"{ctl}\" chat {id} <tool> \"<text>\"`. A message of theirs arrives as your next "
         "prompt. Your tools:\n{tools}\nNothing else shows in the chat: what you only think or print is not seen.")
SIDE = "\n{context}\n{first}"
OWN_TOOL = "this use's own kind of message; its context says when"
ENDED_BY_YOU = "You ended its session. Your next message starts it again."
ENDED_IDLE = "Its session ended after 30 idle minutes. Your next message starts it again."
ENDED_OTHER = "Its session ended ({why}). Your next message starts it again."
GONE = "Its old session was gone; this one has read the thread."
NO_SESSION = "No session runs for this ticket."        # a borrowed chat whose session is not there (hold "nosession")
WAITS = "Not sent yet: its session is not running. It goes when it runs again."
BUSY = "Claude's servers were busy; not sent."
BUSY_WORDS = ("529", "overloaded")                     # a temporary error of Claude's servers, in a notice's words
MARK = "(chat {id} · message {n})"                     # what a message carries, so its session's log tells it arrived
AGAIN = timedelta(minutes=10)                          # a try takes up to 5 min (two 120 s sends, the pause, the typing): a send that may have arrived waits this long from its start
TRIES = 3                                              # rounds of a send that may have arrived, then the line says so
SLOW_WORDS = ("timed out", "no answer in")             # a session too busy to take the message in time
SLOW = "The session was busy and did not take it in time; not sent."


class Refused(Exception):
    """Why a session cannot start, in the chat's words."""


SO_FAR = "\nThe chat so far (you may have been started again; your user may have written while you were away):\n{so_far}"
RECENT, LONGEST_LINE = 40, 800                         # messages and characters of each that a started again session reads


def so_far(state_dir, chat_id):
    """The thread as text for a session that starts again, newest RECENT messages, "" for none."""
    shown = [one for one in thread.read(state_dir, chat_id) if one["kind"] not in ("status", "working")][-RECENT:]
    return "\n".join(f"{'You' if one['who'] == 'you' else 'Session'}: {one['text'][:LONGEST_LINE]}" for one in shown)


def prompt_of(spec, chat, acts, config):
    """The session's first prompt: its chat, the tools it shows messages with (the spec's), the spec's context and
    first message, then the thread so far (a start again)."""
    tools = "\n".join(f"- `{kind}`: {specs.TOOL_WORDS.get(kind, OWN_TOOL)}" for kind in specs.tools_of(spec))
    head = INTRO.format(id=chat["id"], name=spec.name, ctl=acts.ctl(), tools=tools)
    past = so_far(config["state_dir"], chat["id"])
    return head + SIDE.format(context=spec.context(config, chat["args"]), first=spec.first) \
        + (SO_FAR.format(so_far=past) if past else "")


def line(state_dir, chat_id, now, text, **fields):
    """A line of the app's own in the thread (a status the page shows as one)."""
    return thread.add(state_dir, chat_id, "app", "status", text, now, **fields)


def say_once(state_dir, chat_id, now, text):
    """`text` as a line, unless the last line of the app's own is the same."""
    last = [one for one in thread.read(state_dir, chat_id) if one["kind"] == "status"][-1:]
    if not last or last[0]["text"] != text:
        line(state_dir, chat_id, now, text)


MOVING = "moving"                                       # the hold while a borrowed session is about to be there


def hold(config, chat, now, text, why):
    """The chat waits with no session: `text` said once in the thread (the line before it stays when it is the same)."""
    state_dir = config["state_dir"]
    last = thread.read(state_dir, chat["id"])[-1:]
    thread.update(state_dir, chat["id"], state="held", hold=why)
    if not last or last[0]["text"] != text:
        line(state_dir, chat["id"], now, text)


def borrow_of(chat):
    """The spec's Borrow when the chat uses a session that is not its own, else None."""
    return specs.spec_of(chat["spec"]).borrow


def refresh(config, chat, now):
    """A borrowed chat looks for the session it borrows (its spec's Borrow.session): found, the chat is started with it
    (a Resume gives a new session id); not found, it is held, the line NO_SESSION said once. Writes only what changed.
    Returns the record."""
    state_dir, chat_id = config["state_dir"], chat["id"]
    kept = thread.get(state_dir, chat_id)
    borrow = borrow_of(chat)
    found = borrow.session(config, chat["args"])
    if found:
        same = kept.get("state") == "started" and not kept.get("hold") and all(kept.get(name) == value for name, value in found.items())
        return kept if same else thread.update(state_dir, chat_id, state="started", hold="", **found)
    if borrow.waiting and borrow.waiting(config, chat["args"]):      # its session is about to be there: no line
        return kept if kept.get("hold") == MOVING else thread.update(state_dir, chat_id, state="held", hold=MOVING, session="", tmux="")
    if kept.get("state") == "held" and kept.get("hold") == "nosession":
        return kept
    thread.update(state_dir, chat_id, session="", tmux="")
    hold(config, chat, now, NO_SESSION, "nosession")
    return thread.get(state_dir, chat_id)


def unsent_of(state_dir, chat_id, failed=True):
    """Your messages that were not sent (yet), in order; failed=False leaves out the ones that failed ("Not sent")."""
    return [one for one in thread.read(state_dir, chat_id) if one["who"] == "you" and one["fields"].get("sent") is False
            and (failed or not one["fields"].get("notsent"))]


def unsent_text(state_dir, chat_id):
    """What you wrote while no session ran, as the session is sent it (a resumed session has the rest)."""
    return "\n".join(told(one["text"], one["fields"].get("attachments") or []) for one in unsent_of(state_dir, chat_id))


def launch(config, chat, spec, acts, now):
    """The session's start: a chat that had one goes on in the same conversation (resume), with only what is unsent;
    when Claude no longer has it, a new session reads the thread and the chat says so once."""
    tools, old = specs.tools_of(spec), chat.get("last_session")
    if old:
        try:
            return acts.launch(config, chat, unsent_text(config["state_dir"], chat["id"]) or "Your user is back.", tools,
                               resume=old)
        except Refused:
            line(config["state_dir"], chat["id"], now, GONE)
    return acts.launch(config, chat, prompt_of(spec, chat, acts, config), tools)


def start(host, config, chat, acts, now):
    """The chat's session: not while a limit holds it (state held, the limit in the thread), else launched with the
    spec's prompt. A borrowed chat launches nothing: it looks for its session (refresh()). Returns the chat's record as
    it is after."""
    state_dir, spec = config["state_dir"], specs.spec_of(chat["spec"])
    if spec.borrow:
        return refresh(config, chat, now)
    waits = host.held(config, spec.kind, now)
    if waits:
        hold(config, chat, now, usagewait.says(waits, now), "usage")
        return thread.get(state_dir, chat["id"])
    try:
        found = launch(config, chat, spec, acts, now)
    except Refused as refused:
        hold(config, chat, now, f"Could not start its session: {refused}", "failed")
    except Exception as failure:                       # unforeseen: the chat says so, Errors has the detail
        host.report(SOURCE, "warning", f"{spec.name}: the chat's session did not start: {failure}",
                    detail=traceback.format_exc(), state_dir=state_dir)
        hold(config, chat, now, "Could not start its session: it broke. Errors has the detail.", "failed")
    else:
        thread.update(state_dir, chat["id"], state="started", hold="", **found)
        for one in unsent_of(state_dir, chat["id"]):      # what you wrote while it was away is in its prompt
            thread.mark(state_dir, chat["id"], one["n"], sent=True)
    return thread.get(state_dir, chat["id"])


def drop(config, chat, acts, why):
    """Its session ends (`why` in sessions.log) and the chat lets go of it: closed once. A borrowed session is never
    closed: it is not the chat's."""
    if chat.get("session") and not borrow_of(chat):
        acts.close(config, chat, why)
    return thread.update(config["state_dir"], chat["id"], session="", tmux="",
                         last_session=chat.get("session") or chat.get("last_session", ""))


def end(config, chat, acts, now, why):
    """Its session ends. A chat that keeps its thread is held, stopped: the next message resumes the session. Any other
    ends, the thread kept."""
    drop(config, chat, acts, why)
    if specs.spec_of(chat["spec"]).keeps_thread:
        said = ENDED_BY_YOU if why == "closed by you" else ENDED_IDLE if why == IDLE_WHY else ENDED_OTHER.format(why=why)
        thread.update(config["state_dir"], chat["id"], state="held", hold="stopped")
        line(config["state_dir"], chat["id"], now, said, action="start-and-send")
        return
    thread.update(config["state_dir"], chat["id"], state=thread.ENDED, ended=thread.stamp(now), why=why)


def stop(config, chat, acts, now):
    """Stop: its session ends, the chat stays; the next message starts it again."""
    drop(config, chat, acts, "stopped by you")
    thread.update(config["state_dir"], chat["id"], state="held", hold="stopped")
    line(config["state_dir"], chat["id"], now, "Its session is stopped.", action="start-and-send")


def running(config, chat, acts, now):
    """True while the chat's session runs (its window not ended); a borrowed chat looks for its session first."""
    if borrow_of(chat):
        found = refresh(config, chat, now)
        return found.get("state") == "started" and acts.reachable(config, found)
    return health.live(chat) is not False and bool(chat.get("session")) and not acts.ended(config, chat)


def keep(state_dir, chat_id, n, texts, files, clean=specs.keep_all):
    """Your texts and files, kept as message `n`'s: [{"name", "path"}] in order; each text, and each file that reads as
    UTF-8 text (a log, a note), through `clean`: what it cut is the second answer. A picture or other binary stays as
    it is. A file past MAX_FILE or not base64 is skipped."""
    kept, cut = [], []
    for one in texts:
        text, name = str(one.get("text") or ""), str(one.get("name") or "").strip() or "pasted text"
        text, notes = clean(text)
        cut += notes
        if text:
            kept.append({"name": name, "path": thread.attach(state_dir, chat_id, n, text.encode(), "text.txt")})
    for one in files:
        try:
            data = base64.b64decode(str(one.get("b64") or ""), validate=True)
        except ValueError:
            continue
        if data and len(data) <= thread.MAX_FILE:
            try:
                text, notes = clean(data.decode("utf-8"))
                data, cut = text.encode(), cut + notes
            except UnicodeDecodeError:
                pass
            name = os.path.basename(str(one.get("name") or "")) or "file"
            kept.append({"name": name, "path": thread.attach(state_dir, chat_id, n, data, name)})
    return kept, cut


def said_cut(cut):
    """The line that says what was cut, "" for nothing: each phrase once."""
    found = list(dict.fromkeys(cut))
    return "Cut from what the session reads: " + " and ".join(found) if found else ""


def told(text, kept):
    """What the session is sent: your words, then each attachment by its name and where it is."""
    return "\n".join([text, *[f"[{one['name']}: {one['path']}]" for one in kept]]).strip()


def mark_of(chat_id, n):
    """The mark message `n` of the chat carries to its session."""
    return MARK.format(id=chat_id, n=n)


def sent_of(config, chat, acts, text, once):
    """(sent, why not, the use sent it itself) for `text` to the chat's session: a borrowed chat's use may send it itself
    (Borrow.deliver), else it goes through acts.tell in the words of the use (Borrow.told), the mark `once` after them.
    sent is None for a send that may have arrived (timed out)."""
    borrow = borrow_of(chat)
    if borrow:
        own = borrow.deliver(config, chat, text)
        if own:
            return (*own, True)
        text = borrow.told(config, chat, text, acts.ctl())
    return (*acts.tell(config, chat, f"{text}\n{once}", once), False)


def said_of(why):
    """The line for a message that did not go: a busy Claude in plain words, else the reason with one dot."""
    if any(word in why.lower() for word in BUSY_WORDS):
        return BUSY
    if any(word in why.lower() for word in SLOW_WORDS):
        return SLOW
    return f"Not sent: {why.strip().rstrip('.')}."


def deliver(config, chat, acts, now, message):
    """`message` of yours to the running session, with its mark. Sent: marked sent. A send that may have arrived (timed
    out) writes no line: it stays unsent, and a later check sends it after AGAIN only when its mark is not in the
    session's log; after TRIES rounds the line says so. One that failed: unsent, the line "Not sent", whose button sends
    again while the session runs, else starts it (an own chat). A borrowed chat whose session is gone waits: it goes when
    the session runs again. True when it went. One the use sent itself is marked answered: the session goes on with it,
    it does not reply in the chat."""
    state_dir, n = config["state_dir"], message["n"]
    chat = thread.get(state_dir, chat["id"])           # as it is now: a borrowed chat may have found a new session
    tries = message["fields"].get("tries", 0) + 1
    thread.mark(state_dir, chat["id"], n, tried=thread.stamp(now))
    ok, why, own = sent_of(config, chat, acts, told(message["text"], message["fields"].get("attachments") or []),
                           mark_of(chat["id"], n))
    if ok:
        thread.mark(state_dir, chat["id"], n, sent=True, notsent=False, **({"answered": True} if own else {}))
        return True
    if ok is None and tries < TRIES:
        thread.mark(state_dir, chat["id"], n, sent=False, notsent=False, tries=tries)
        return False
    alive = running(config, chat, acts, now)
    if borrow_of(chat) and not alive:
        thread.mark(state_dir, chat["id"], n, sent=False, notsent=False, tried="")
        say_once(state_dir, chat["id"], now, WAITS)
        return False
    thread.mark(state_dir, chat["id"], n, sent=False, notsent=True, tried="", tries=0)
    line(state_dir, chat["id"], now, said_of(why), action="send-again" if alive else "start-and-send")
    return False


def resend(config, chat, acts, now, again=False):
    """Your unsent messages go to the session now that one runs, in order. A message with a try newer than AGAIN may
    still be sent or may have arrived: it and those after it wait. One that failed ("Not sent") waits for a click
    (again); the ones after it go."""
    for message in unsent_of(config["state_dir"], chat["id"]):
        fields = message["fields"]
        if fields.get("tried") and now - clock.parse_stamp(fields["tried"]) < AGAIN:
            break
        if (again or not fields.get("notsent")) and not deliver(config, chat, acts, now, message):
            break


def later(host, config, chat, acts, again=False):
    """The chat's unsent messages go after the caller's answer, one chat's at a time (acts.later), each run at its own time."""
    acts.later(chat["id"], lambda: resend(config, chat, acts, host.clock(), again))


def send(host, config, chat_id, acts, now, text="", texts=(), files=(), start_again=False):
    """Your message to the session. It goes in the thread first; while the session runs, acts.later delivers it, so the
    answer comes before the delivery. While a limit holds the chat it waits there; a session that is gone (its window
    ended) leaves it unsent and one line, "Not sent", whose action starts the session again; a borrowed chat whose
    session has no socket says it waits. start_again: no new message; a session that is gone starts again (its prompt
    has the thread, so the unsent messages are in it), one that runs gets them sent. Returns the messages added."""
    state_dir, chat = config["state_dir"], thread.get(config["state_dir"], chat_id)
    before = thread.last_n(state_dir, chat_id)
    if start_again:
        if running(config, chat, acts, now):
            later(host, config, chat, acts, again=True)
        else:
            start(host, config, chat, acts, now)
        return thread.read(state_dir, chat_id, since=before)
    clean = specs.spec_of(chat["spec"]).clean
    text, cut = clean(text)
    message = thread.add(state_dir, chat_id, "you", "say", text, now, sent=True, attachments=[])
    kept, more = keep(state_dir, chat_id, message["n"], texts, files, clean)
    message = thread.mark(state_dir, chat_id, message["n"], attachments=kept) if kept else message
    if said_cut(cut + more):
        line(state_dir, chat_id, now, said_cut(cut + more))
    if chat.get("state") == "held" and chat.get("hold") == "usage":
        thread.mark(state_dir, chat_id, message["n"], sent=False)    # the hold's line says why; it goes with the start
    elif running(config, chat, acts, now):
        thread.mark(state_dir, chat_id, message["n"], sent=False)    # sent in its turn, after the ones before it
        later(host, config, chat, acts)
    elif borrow_of(chat):
        thread.mark(state_dir, chat_id, message["n"], sent=False)
        if thread.get(state_dir, chat_id).get("state") == "started":   # else the hold's line says why
            say_once(state_dir, chat_id, now, WAITS)
    elif chat.get("state") == "held" and chat.get("hold") == "stopped" and not chat.get("session"):
        thread.mark(state_dir, chat_id, message["n"], sent=False)     # a stopped chat: the message starts it
        start(host, config, chat, acts, now)
    else:
        drop(config, chat, acts, "its window ended")
        thread.update(state_dir, chat_id, state="held", hold="stopped")
        thread.mark(state_dir, chat_id, message["n"], sent=False, notsent=True)
        line(state_dir, chat_id, now, "Not sent: its session is gone.", action="start-and-send")
    return thread.read(state_dir, chat_id, since=before)


def sweep(host, config, state_dir, acts, now):
    """After each check: a chat held for usage tries its start again, and waits (nothing runs) while the limit holds;
    one whose window ended, or with no message either side for IDLE, ends (its session closed, its thread kept). A
    borrowed chat looks for its session again and sends what waited: it never ends, the ticket has one thread. A chat
    with unsent messages sends them after the check (acts.later): also a send that may have arrived."""
    for chat in thread.chats(state_dir):
        if chat["state"] == thread.ENDED:
            continue
        if borrow_of(chat):
            if running(config, chat, acts, now) and unsent_of(state_dir, chat["id"], failed=False):
                later(host, config, chat, acts)
            continue
        if chat["state"] == "held" and chat.get("hold") == "usage":
            chat = start(host, config, chat, acts, now)
            if chat["state"] == "held":
                continue
        if chat["state"] == "held" and specs.spec_of(chat["spec"]).keeps_thread:
            continue                                    # no session runs: nothing to end, the next message starts it
        how = chat["state"] == "started" and chat.get("session") and acts.ended(config, chat)
        if how:
            end(config, chat, acts, now, how)
        elif now - clock.parse_stamp(chat["last"]) > IDLE:
            end(config, chat, acts, now, IDLE_WHY)
        elif chat["state"] == "started" and unsent_of(state_dir, chat["id"], failed=False):
            later(host, config, chat, acts)             # a send that may have arrived: its mark is looked for, or it goes


def unanswered(state_dir, chat, now):
    """True when your last message sat NO_ANSWER with nothing from the session after it, its session running."""
    messages = [one for one in thread.read(state_dir, chat["id"]) if one["kind"] != "status"]
    last = messages[-1] if messages else None
    return bool(last and last["who"] == "you" and last["fields"].get("sent") and not last["fields"].get("answered")
                and health.live(chat) is not False
                and now - clock.parse_stamp(last["at"]) > NO_ANSWER)


def undo(config, chat_id, n):
    """Undo on message n (its token the session gave): the spec's undo; (True, what it undid) or (False, why not). The
    press takes the token first, so a second press does nothing; a spec that cannot undo gives it back."""
    state_dir, chat = config["state_dir"], thread.get(config["state_dir"], chat_id)
    token = thread.claim_undo(state_dir, chat_id, n)
    if not token:
        return False, "There is nothing to undo here."
    done = specs.spec_of(chat["spec"]).undo(config, chat, token)
    if done is None:
        thread.mark(state_dir, chat_id, n, undone=False)
        return False, "That change cannot be undone now."
    return True, done
