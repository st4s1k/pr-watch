"""The Ticket chat's spec for the chat part (bin/chat/): the chat of a ticket's group on My PRs. It has no session of
its own: it borrows the ticket's PR Watch session (the story's start, bin/tickets/starts.py), told in the words of
`told()`, and never ends it. Your answer to an open question goes as My tickets' card sends it (`tickets.send_answer`),
so one answer has one mark whichever page it is typed on. The session shows its ask, plan, ticket-needed and PR in the
thread through its own commands (mirror.py)."""
import sys
from typing import Any, Callable, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import api as chat  # noqa: E402
from ticketchat import summary  # noqa: E402
from tickets import api as tickets  # noqa: E402

NAME = "Ticket"
BORROWED = ("session", "tmux", "name", "where", "model", "effort")      # what the chat takes of the ticket's start
TOLD = ("PR Watch: your user writes in {key}'s chat on My PRs (chat {id}):\n{text}\nAnswer in that chat: "
        "`{ctl} chat {id} say \"<text>\"` (ask, working too); what you only print is not seen. Then go on with {key} by "
        "the pr-implement skill. To look something up for the answer: "
        "`{ctl} board open`, `{ctl} prs all`, `{ctl} pr-checks <repo> <number>`, `{ctl} code <repo> \"<pattern>\"`.")
LONG = "(long, so it is in {path}: read all of it)"


def story_of(state_dir: str, key: str) -> str:
    """The ticket a group of `key` is under: its story, else itself."""
    return tickets.story_of(state_dir, key) or key


def session_of(config: Mapping[str, Any], args: Mapping[str, Any]) -> Optional[dict]:
    """The ticket's session as its start keeps it ({session, tmux, name, where, model, effort}), None while none runs."""
    record = tickets.start_record(config["state_dir"], str(args.get("key") or ""))
    if record.get("state") != "started" or not record.get("session"):
        return None
    return {name: record.get(name) or "" for name in BORROWED}


def moving(config: Mapping[str, Any], args: Mapping[str, Any]) -> bool:
    """True while the ticket's start moves to another repo (state "starting" with a "from"): its new session is on its way."""
    record = tickets.start_record(config["state_dir"], str(args.get("key") or ""))
    return record.get("state") == "starting" and bool(record.get("from"))


def told(config: Mapping[str, Any], chat_record: Mapping[str, Any], text: str, ctl: str) -> str:
    """What the ticket's session is sent for `text`: the chat's words and how to answer; a text over what a message
    carries is kept in the chat's folder and named."""
    state_dir, chat_id = config["state_dir"], chat_record["id"]
    if len(text) > tickets.INLINE:
        number = chat.last_n(state_dir, chat_id)
        text = LONG.format(path=chat.attach(state_dir, chat_id, number, text.encode(), "message.txt"))
    return TOLD.format(key=chat_record["args"]["key"], id=chat_id, text=text, ctl=ctl)


def one_line(text: str) -> str:
    return " ".join(str(text).split())


def deliver_with(host: Any, acts_of: Callable[[], Any]) -> Callable:
    """Borrow.deliver for `host`: a question of the session is open and the chat's newest ask names it: `text` is its
    answer, sent as My tickets' Send does (acts_of() gives the tickets' acts); else None, `told()` goes."""
    def deliver(config: Mapping[str, Any], chat_record: Mapping[str, Any], text: str) -> Optional[Tuple[bool, str]]:
        state_dir = config["state_dir"]
        asks = [one for one in chat.read(state_dir, chat_record["id"]) if one["kind"] == "ask"]
        key = asks[-1]["fields"].get("key") if asks else ""
        if not key or tickets.work(state_dir, key).get("question") != one_line(asks[-1]["text"]):
            return None
        status, said = tickets.send_answer(host, state_dir, acts_of(), key, text)
        return status == 200, said.get("message") or ""
    return deliver


def make(host: Any, acts_of: Callable[[], Any]) -> chat.Spec:
    """The spec of the Ticket chat. host: the app's host; acts_of(): the tickets' acts (bin/ticketstart.py's ACTS, got
    when an answer goes, so a process that only reads the chat does not load it)."""
    return chat.Spec(name=NAME, skill="pr-implement", kind="building", tools=("plan", "ticket-needed", "question-for", "pr-ready"),
                     settles=summary.ENDS, buttons={"plan": ("Build it",), "ticket-needed": ("Open a ticket…", "Chat about it", "Not needed")},
                     borrow=chat.Borrow(session=session_of, told=told, deliver=deliver_with(host, acts_of), waiting=moving))
