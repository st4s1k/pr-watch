"""A message to one of your Claude sessions (messages.py): core's messenger with Claude Code's session list and the
model of a session that answers. Plain functions: no claude starts. Seconds."""
import os
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import ownmodes  # noqa: E402
from health import api as health  # noqa: E402
from reviews import api, messages  # noqa: E402

TARGET = {"name": "API-12", "session": "id-API-12", "cwd": "/work/api"}


class Send(unittest.TestCase):

    def test_it_runs_in_the_state_folder_with_the_answering_model_and_claude_codes_session_list(self):
        config = {"state_dir": "/s", "auto_review": {"models": {api.ANSWERING: {"model": "opus", "effort": "high"},
                                                                "full": {"model": "sonnet", "effort": "low"}}}}
        with mock.patch.object(messages.messenger, "send", return_value=("sent", "")) as sent:
            self.assertEqual(messages.send(config, TARGET, "hi", found=[]), ("sent", ""))
        self.assertEqual(sent.call_args.args, (TARGET, "hi", "/s", health, ["--model", "opus", "--effort", "high"],
                                               [], "dontAsk"), "the answering kind's model, never a full review's")

    def test_a_session_pr_watch_started_is_told_in_its_own_mode_one_of_yours_as_before(self):
        """Item "PR Watch's messages to its own sessions are never held for approval in their window": Claude Code
        holds a message between sessions in different modes, so Build it waited on a click in the ticket's window.
        The messenger now runs in the mode PR Watch started the session in: auto for a ticket's, don't-ask for its own
        fixer; a session you opened keeps don't-ask, so Claude Code may still hold a message to it."""
        with tempfile.TemporaryDirectory() as state:
            ownmodes.keep(state, "id-ticket", ["--permission-mode", "auto"])
            ownmodes.keep(state, "id-fixer", ["--permission-mode", "dontAsk"])
            modes = []
            for session in ("id-ticket", "id-fixer", "id-API-12"):
                with mock.patch.object(messages.messenger, "send", return_value=("sent", "")) as sent:
                    messages.send({"state_dir": state}, dict(TARGET, session=session), "PR Watch: Build it.", found=[])
                modes.append(sent.call_args.args[-1])
        self.assertEqual(modes, ["auto", "dontAsk", "dontAsk"])


if __name__ == "__main__":
    unittest.main()
