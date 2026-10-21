"""Which tmux session Open terminal attaches (dashboard/server.py's POST /api/terminal/open): a PR's review session,
its window while it runs, else its latest session reopened with its memory (background.reopen()); with "dev", the
session Auto-fix started for the PR's ticket (bin/devstart.py), never reopened: it is yours, as one you open; with
"ticket", PR Watch's own session on that ticket (My tickets' card, bin/ticketstart.py) while its window runs, never
reopened: Resume on its row starts a new one from its plan; with "ticket" and "mine", the session Start in my session
opened on it (its row's menu, bin/ticketmine.py), never reopened: it is yours; with a "ticket" of the form
"chat:<id>", a chat's session (bin/chatstart.py) while its window runs, never reopened."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
from core import tmux  # noqa: E402
import background  # noqa: E402
import chatstart  # noqa: E402
import devstart  # noqa: E402
from reviews import api as reviews  # noqa: E402
import ticketmine  # noqa: E402
import ticketstart  # noqa: E402
from tickets import api as tickets  # noqa: E402

DEV_GONE = "the session Auto-fix started has ended, and it is never reopened"
TICKET_GONE = "PR Watch's session on it is not running: Resume on its row starts it again from its plan"
CHAT_MARK = "chat:"                                    # a ticket key never has one
CHAT_GONE = "the chat's session is not running: Start the session and send, in the chat, starts it again"
MINE_GONE = "your session on it has ended: Start in my session in its row's menu opens a new one"


def chat_of(request):
    """The chat's id when the request names one ("ticket": "chat:<id>", as the chat's Open terminal sends), else ""."""
    named = str(request.get("ticket") or "")
    return named[len(CHAT_MARK):] if named.startswith(CHAT_MARK) else ""


def label(request):
    """What the request opens, in words: "API-7" for a ticket's session, "api #12" for a PR's. ValueError, with the
    page's words, when it names neither."""
    if chat_of(request):
        return f"chat {chat_of(request)}"
    if request.get("ticket"):
        return tickets.checked(str(request["ticket"]))
    try:
        return f"{request.get('repo') or ''} #{int(request.get('pr'))}"
    except (TypeError, ValueError):
        raise ValueError("which PR?") from None


def chosen(config, request, head_now, pushes_since):
    """(its session {"name", "attach"}, True when reopened, the record its log comes from ({"session", ...}), the
    terminal's top line) for a request label() took. head_now(repo, number) and pushes_since(repo, number, stamp):
    the server's, for a PR's line. Raises background.Nothing with why when there is nothing to open."""
    if chat_of(request):
        found = chatstart.window(config, chat_of(request))
        if not found:
            raise background.Nothing(CHAT_GONE)
        return found, False, found, ""
    if request.get("ticket"):
        mine = bool(request.get("mine"))
        found = (ticketmine if mine else ticketstart).window(config, request["ticket"])
        if not found:
            raise background.Nothing(MINE_GONE if mine else TICKET_GONE)
        return found, False, found, ""
    repo, number = str(request.get("repo") or ""), int(request.get("pr"))
    session, reopened, record = pick(config, repo, number, bool(request.get("dev")))
    return session, reopened, record, background.note_of(record, head_now(repo, number),
                                                         pushes_since(repo, number, record.get("startedAt")))


def pick(config, repo_name, number, dev=False):
    """(its session {"name", "attach"}, True when reopened, the record its note and log come from: {"head",
    "startedAt", "session"}). Raises background.Nothing with why when there is nothing to open; a reopen that fails
    otherwise raises as it comes."""
    if dev:
        found = devstart.window(config, repo_name, number)
        if not found:
            raise background.Nothing(DEV_GONE)
        return found, False, found
    session = background.listing(config).get("sessions", {}).get(f"{repo_name}#{number}")
    reopened = not session or not tmux.alive(session["name"])
    if reopened:
        name = background.reopen(config, repo_name, number)
        session = {"name": name, "attach": tmux.attach_command(name)}
    return session, reopened, reviews.latest(config, repo_name, number) or {}
