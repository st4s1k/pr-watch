"""The chat feature's test helpers: a made-up spec or two, the real Acts' stand-in and the base of the chat tests
(bin/chat/tests/test_chat.py, test_chatfiles.py, test_borrow.py)."""
import io
import os
import sys
import unittest
from contextlib import redirect_stderr, redirect_stdout

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from chat import api, spec as specs, thread  # noqa: E402
from kit import Kit  # noqa: E402

ECHO = specs.Spec(name="echo", skill="writing-std", kind="planning", tools=("note",), buttons={"note": ["Keep it"]},
                  context=lambda config, args: f"You echo {args.get('what', 'things')}.", first="Say hello.",
                  undo=lambda config, chat, token: f"put back {token}" if token == "t1" else None)
OTHER = specs.Spec(name="other", skill="writing-std", kind="planning", tools=("card",), ctl_words=("other-word",),
                   first="Ask what they want.")

ONCE = specs.Spec(name="once", skill="writing-std", kind="planning", keeps_thread=False)
CUTTER = specs.Spec(name="cutter", clean=lambda text: (text.replace("TOKEN-1", "[cut]"), ["one line that looked like a token"]
                                                       if "TOKEN-1" in text else []))


class Acts:
    """The real Acts' stand-in: what it was asked, in order."""

    def __init__(self):
        self.launched, self.told, self.closed, self.gone, self.sends = [], [], [], "", True
        self.refuse_resume = False
        self.marks, self.replies, self.socketless, self.hold, self.later_work = [], [], False, False, []

    def ctl(self):
        return "/pr-watch/bin/pr-watch-ctl.sh"

    def launch(self, config, chat, prompt, tools, resume=""):
        self.launched.append({"chat": chat["id"], "prompt": prompt, "tools": tools, "resume": resume})
        if resume and self.refuse_resume:
            raise api.Refused("Claude no longer has it")
        return {"session": resume or f"s{len(self.launched)}", "tmux": f"pr-watch+chat-{chat['id']}", "model": "m", "effort": "e"}

    def tell(self, config, chat, text, once=""):
        """`replies`: the (sent, why) of each call in turn, else `sends`; the mark is kept apart from the text."""
        self.told.append((chat["id"], text[:-len(once) - 1] if once and text.endswith("\n" + once) else text))
        self.marks.append(once)
        if self.replies:
            return self.replies.pop(0)
        return (True, "") if self.sends else (False, "its window is gone")

    def reachable(self, config, chat):
        return not self.socketless

    def later(self, chat_id, work):
        """The work now, or kept in later_work while `hold` is set."""
        self.later_work.append(work) if self.hold else work()

    def ended(self, config, chat):
        return self.gone

    def close(self, config, chat, why):
        self.closed.append((chat["id"], why))

    def live(self, state_dir, chat):
        return {"text": "reading the ticket", "busy": True, "now": "Reading the ticket", "nowSince": "2026-10-26T10:00:00Z"}


class ChatCase(unittest.TestCase):

    def setUp(self):
        for one in (ECHO, OTHER, CUTTER, ONCE):
            api.add_spec(one)
        self.addCleanup(lambda: [specs.SPECS.pop(name, None) for name in ("echo", "other", "cutter", "once")])

    def kit(self):
        self.acts = Acts()
        kit = Kit()
        api.register(kit, self.acts)
        self.addCleanup(kit.close)
        return kit

    def open(self, kit, name="echo", **args):
        return api.open_chat(kit, kit.config(), name, args, self.acts)

    def ctl(self, kit, *argv):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = api.run_ctl(kit, list(argv), {})
        return code, out.getvalue(), err.getvalue()

    def thread(self, kit, chat, kind=None):
        return [one for one in thread.read(kit.state_dir, chat["id"]) if kind in (None, one["kind"])]
