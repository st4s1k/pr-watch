"""The memory PR Watch's review sessions take: each running pass's peak and a queue's average are the reviews plugin's
own (bin/reviews/memory.py; its tests: bin/reviews/tests/test_memory.py). Here what the top adds: the turn of the
sessions samples them, with the windows' processes tmux knows (bin/rogue.py windows()). No sandbox: plain
functions."""
import os
import sys
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import background  # noqa: E402
from reviews import memory, turn  # noqa: E402
import rogue  # noqa: E402

T0 = datetime(2026, 10, 6, 14, 0, tzinfo=timezone.utc)


class Turn(unittest.TestCase):

    def test_the_turn_of_the_sessions_samples_them(self):
        """The turn (bin/reviews/turn.py settle()): a cycle's end and the review timer's minute both read it, under the
        sessions' lock."""
        sessions = {"pr-watch-api-215": {"repo": "api", "pr": 215}}
        with mock.patch.object(turn, "settle_one", return_value=[]), mock.patch.object(memory, "sample") as sample:
            background.settle({"state_dir": "/nowhere"}, sessions, T0)
        sample.assert_called_once_with(sessions, rogue.windows)


if __name__ == "__main__":
    unittest.main()
