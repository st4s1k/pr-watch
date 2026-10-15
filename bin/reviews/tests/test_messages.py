"""A message to one of your Claude sessions (messages.py): core's messenger with Claude Code's session list and the
model of a session that answers. Plain functions: no claude starts. Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from health import api as health  # noqa: E402
from reviews import api, messages  # noqa: E402

TARGET = {"name": "API-12", "session": "id-API-12", "cwd": "/work/api"}


class Send(unittest.TestCase):

    def test_it_runs_in_the_state_folder_with_the_answering_model_and_claude_codes_session_list(self):
        config = {"state_dir": "/s", "auto_review": {"models": {api.ANSWERING: {"model": "opus", "effort": "high"},
                                                                "full": {"model": "sonnet", "effort": "low"}}}}
        with mock.patch.object(messages.messenger, "send", return_value=("sent", "")) as sent:
            self.assertEqual(api.send(config, TARGET, "hi", found=[]), ("sent", ""))
        self.assertEqual(sent.call_args.args, (TARGET, "hi", "/s", health, ["--model", "opus", "--effort", "high"],
                                               []), "the answering kind's model, never a full review's")


if __name__ == "__main__":
    unittest.main()
