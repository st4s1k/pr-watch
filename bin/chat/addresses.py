"""The chat's addresses on the dashboard (the host's routes point; the top gives the acts, bin/chatstart.py):
    GET  /api/chat?id=&since=   the chat's record, its messages after number `since`, what its session does now
                                ("live"), whether it is busy and what it does now with since when ("busy", "now",
                                "nowSince": empty words when none are known), and "noAnswer" (your last message sat 10 min unanswered)
                                and "seen" (the last message you have read)
    POST /api/chat/open         {"spec", "args"}: the chat of that use, opened (the one open already when there is one)
    POST /api/chat/send         {"id", "text", "texts": [{"name", "text"}], "files": [{"name", "b64"}], "start"}: your
                                message; "start": the session starts again and the unsent messages go
    POST /api/chat/stop         {"id"}: its session ends, the chat stays
    POST /api/chat/close        {"id"}: the chat ends, the thread kept
    POST /api/chat/undo         {"id", "n"}: Undo on message n
    POST /api/chat/seen         {"id", "n"}: you have read up to message n; kept in the chat, it only rises
A spec no use gave is 400, a chat that is not there 404. A borrowed chat (its spec's Borrow) is never stopped or closed
from here: 409."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from chat import session, spec as specs, thread  # noqa: E402
from health import api as health  # noqa: E402

PATH = "/api/chat"


def public(chat):
    """The chat as the page needs it: its use's words and cards, no session ids."""
    spec = specs.spec_of(chat["spec"])
    return {"id": chat["id"], "spec": spec.name, "state": chat["state"], "hold": chat.get("hold") or "",
            "view": spec.view, "buttons": {kind: list(labels) for kind, labels in spec.buttons.items()}, "settles": list(spec.settles),
            "tools": list(specs.tools_of(spec)), "borrowed": bool(spec.borrow), "at": chat["at"], "last": chat["last"]}


def asked(query, name, default=""):
    """A GET's value: parse_qs gives lists."""
    found = query.get(name)
    return (found[0] if isinstance(found, list) and found else found) or default


def table(host, acts):
    """{(method, path): handler(request, state_dir) -> (status, answer)} on `host`, `acts` what reaches outside."""
    def chat_of(request, state_dir):
        chat = thread.get(state_dir, str(request.get("id") or ""))
        return (chat, None) if chat else (None, (404, {"ok": False, "message": "That chat is not there."}))

    def read(query, state_dir):
        chat, missing = chat_of({"id": asked(query, "id")}, state_dir)
        if missing:
            return missing
        try:
            since = int(asked(query, "since", "0"))
        except ValueError:
            since = 0
        config = host.config()
        if specs.spec_of(chat["spec"]).borrow:               # its session may have come back since the last look
            chat = session.refresh(config, chat, host.clock())
        running = health.live(chat) is not False and chat.get("session")
        doing = (acts.live(state_dir, chat) if running else None) or {}
        return 200, {"ok": True, "chat": public(chat), "messages": thread.read(state_dir, chat["id"], since),
                     "live": doing.get("text"), "busy": bool(doing.get("busy")), "now": doing.get("now") or "",
                     "nowSince": doing.get("nowSince") or "",
                     "noAnswer": session.unanswered(config["state_dir"], chat, host.clock()),
                     "seen": chat.get("seen", 0)}

    def opened(request, state_dir):
        name, args = str(request.get("spec") or ""), request.get("args") or {}
        if name not in specs.SPECS or not isinstance(args, dict):
            return 400, {"ok": False, "message": f"No chat is called {name!r}."}
        chat = thread.find_open(state_dir, name, args)
        if not chat:
            chat = thread.open_chat(state_dir, name, args, host.clock())
            chat = session.start(host, host.config(), chat, acts, host.clock())
        return 200, {"ok": True, "chat": public(chat)}

    def sent(request, state_dir):
        chat, missing = chat_of(request, state_dir)
        if missing:
            return missing
        texts, files = request.get("texts") or [], request.get("files") or []
        text, again = str(request.get("text") or ""), bool(request.get("start"))
        if chat["state"] == thread.ENDED or not (again or text.strip() or texts or files):
            return 400, {"ok": False, "message": "There is nothing to send, or the chat has ended."}
        added = session.send(host, host.config(), chat["id"], acts, host.clock(), text, texts, files, again)
        return 200, {"ok": True, "messages": added, "chat": public(thread.get(state_dir, chat["id"]))}

    def stopped(request, state_dir):
        chat, missing = chat_of(request, state_dir)
        if missing:
            return missing
        if specs.spec_of(chat["spec"]).borrow:
            return 409, {"ok": False, "message": "Stop the ticket on its card."}
        if chat.get("session") and chat["state"] == "started":
            session.stop(host.config(), chat, acts, host.clock())
        return 200, {"ok": True, "chat": public(thread.get(state_dir, chat["id"]))}

    def closed(request, state_dir):
        chat, missing = chat_of(request, state_dir)
        if missing:
            return missing
        if specs.spec_of(chat["spec"]).borrow:
            return 409, {"ok": False, "message": "A ticket's chat stays while the ticket does."}
        if chat["state"] != thread.ENDED:
            session.end(host.config(), chat, acts, host.clock(), "closed by you")
        return 200, {"ok": True, "chat": public(thread.get(state_dir, chat["id"]))}

    def undone(request, state_dir):
        chat, missing = chat_of(request, state_dir)
        if missing:
            return missing
        try:
            n = int(request.get("n"))
        except (TypeError, ValueError):
            return 400, {"ok": False, "message": 'send {"id", "n"}'}
        done, said = session.undo(host.config(), chat["id"], n)
        if done:
            session.line(state_dir, chat["id"], host.clock(), f"Undone: {said}")
        return (200 if done else 409), {"ok": done, "message": said}

    def seen(request, state_dir):
        chat, missing = chat_of(request, state_dir)
        if missing:
            return missing
        n = request.get("n")
        if not isinstance(n, int) or isinstance(n, bool) or n < 0:
            return 400, {"ok": False, "message": 'send {"id", "n"}'}
        return 200, {"ok": True, "seen": thread.see(state_dir, chat["id"], n)["seen"]}

    return {("GET", PATH): read, ("POST", PATH + "/open"): opened, ("POST", PATH + "/send"): sent,
            ("POST", PATH + "/stop"): stopped, ("POST", PATH + "/close"): closed, ("POST", PATH + "/undo"): undone,
            ("POST", PATH + "/seen"): seen}
