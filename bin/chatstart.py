#!/usr/bin/python3
"""A chat's own Claude session, the steps outside the chat feature (bin/chat/session.py calls these through ACTS: ctl,
launch, tell, ended, close, live). The session runs in the chat's folder (<state_dir>/chats/<id>/, where what you
attach is kept), in a window on PR Watch's tmux server named pr-watch+chat-<id> (no review's, no ticket's), with the
model of its spec's row in Settings › Reviews › Model. Its list is fixed at the launch, in don't-ask mode (as Auto-fix's,
bin/fixtools.py): it reads (Read, and the reading words of bin/chatreads/ for code, tickets, PRs and checks), follows
its spec's skill and writing-std, and runs PR Watch's own command with only the words of its spec (the chat word and the spec's, chat.ctl_words_of()); PR Watch's guard (bin/guard/) keeps
the same words, writes only in the chat's folder and the temp folders, and writes to Jira never. A message you type
reaches it through the messenger, as a ticket's session's does (bin/ticketsend.py). register(host) gives the watcher's
check the chat's sweep (idle chats and ended windows).
Why: the maintainer, 2026-10-17: "the app should provide tools for the sessions to act upon user's wishes", and
2026-10-20: "a deterministic list of tools the session can use to display the message"."""
import os
import sys
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from chat import api as chat  # noqa: E402
import chatuses  # noqa: E402,F401  (each use's spec, added)
from core import tmux  # noqa: E402
from guard import api as guard  # noqa: E402
import devhands  # noqa: E402
import fixtools  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
from reviews import api as reviews  # noqa: E402
import ticketsend  # noqa: E402

ENDER = "chat"                                         # sessions.log: this module writes its end
WINDOW = "pr-watch+chat-"                              # its window: not a review's, not a ticket's
TOOLS = ("Read",)                                      # this Claude Code has no Grep or Glob: PR Watch's words search
SKILLS = ("writing-std",)                              # beside its spec's own


def folder(config, chat_id):
    return os.path.join(config["state_dir"], "chats", chat_id)


def label(record):
    """What the chat's session is called in the messenger and the live line: "<use> chat", a borrowed session's own name."""
    return record.get("name") or f"{chat.spec_of(record['spec']).name} chat"


def window_name(chat_id):
    return WINDOW + chat_id


def rules_of(spec):
    """The permission flags of the chat's session: don't-ask mode and one list: reads, its skills, PR Watch's command
    with the words of its spec only."""
    import background
    spelled = fixtools.quoted_too(background.spelled)
    skills = list(dict.fromkeys([*([spec.skill] if spec.skill else []), *SKILLS]))
    allowed = [*TOOLS, *[f"Skill({skill})" for skill in skills],
               *[rule for word in chat.ctl_words_of(spec) for rule in jobfiles.ctl_tools(HERE, spelled, word)]]
    return ["--permission-mode", "dontAsk", "--allowedTools", *allowed]


class Acts:
    """What the chat feature does outside; run through ACTS, a test gives its own."""

    def __init__(self, hands=None):
        self.hands = hands or devhands.Hands()

    def ctl(self):
        return jobfiles.ctl(HERE)

    def launch(self, config, record, prompt, tools, resume=""):
        """Claude Code in the chat's window, `prompt` its first message: {session, tmux, model, effort} for the chat's
        record. resume: the id of the session that ends and goes on in the same conversation. Raises chat.Refused with
        why, in the chat's words."""
        spec, now = chat.spec_of(record["spec"]), prwatch.clock()
        where = folder(config, record["id"])
        try:
            self.hands.ready(config, now, spec.skill or SKILLS[0])
            os.makedirs(where, exist_ok=True)
            import background
            background.trust(config, where)
            session, window = resume or str(uuid.uuid4()), window_name(record["id"])
            limits = guard.limits([where], jira_site=config.get("jira_site") or "",
                                  ctl_words=chat.ctl_words_of(spec))
            flags, model = reviews.model_chosen(config, spec.kind)
            self.hands.launch(config, {}, window, where, session, label(record), prompt, limits, flags,
                              rules=rules_of(spec), resume=bool(resume))
        except devhands.Refused as refused:
            raise chat.Refused(str(refused)) from None
        reviews.session_started(config, {"tmux": window, "session": session, "repo": "", "kind": model["kind"],
                                         "model": model["model"], "effort": model["effort"]},
                                now, job=f"chat {spec.name}", ender=ENDER)
        prwatch.log_action(config["state_dir"], f"{spec.name} chat {record['id']}: PR Watch started its session "
                                                f"(tmux {window}, {reviews.model_word(model) or 'its model'})")
        return {"session": session, "tmux": window, "model": model["model"], "effort": model["effort"]}

    def tell(self, config, record, text):
        """(sent, why not): `text` to the session through the messenger; a borrowed chat's record names its session's
        own name and folder."""
        found = dict(record, name=label(record),
                     where=record.get("where") or folder(config, record["id"]))
        status, notice = ticketsend.tell(config, found, text)
        return status in ticketsend.TOLD, notice

    def ended(self, config, record):
        """How its session ended ("its window is gone", "exited with status 1"), "" while it runs; the chat then closes
        it (close())."""
        return devhands.how_ended(record["tmux"])

    def close(self, config, record, why):
        """Its window closes and its grants go, `why` its end in sessions.log; the chat's folder stays."""
        tmux.kill(record["tmux"])
        reviews.session_ended(config, {"tmux": record["tmux"]}, why)
        devhands.drop_grants(config, record["session"])

    def live(self, state_dir, record):
        """What the session does now, one line (bin/sessionlive.py), None while it shows nothing."""
        import sessionlive                                # here: only a chat whose session runs needs it
        from health import api as health
        found = sessionlive.of(state_dir, record["session"], label(record),
                               health.sessions(), prwatch.clock())
        return found["text"] if found else None


def window(config, chat_id):
    """Open terminal's session for the chat while its window runs: {"name", "session", "attach"}, else None
    (dashboard/termsession.py)."""
    record = chat.get(config["state_dir"], chat_id)
    if not record or record.get("state") != "started" or not record.get("tmux") or not tmux.alive(record["tmux"]):
        return None
    return {"name": record["tmux"], "session": record["session"], "attach": tmux.attach_command(record["tmux"])}


ACTS = Acts()


def register(host):
    """The chat's sweep after each check of the watcher (bin/pr-watchd.py)."""
    chat.register(host, ACTS)
