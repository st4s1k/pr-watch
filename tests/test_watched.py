"""The files the page watches (dashboard/watched.py): each part names its own files; none is typed there."""
import os
import re
import sys
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import watched  # noqa: E402
from updates import state as update_state  # noqa: E402

CONFIG = {"state_dir": "/state", "repos": []}


class WatchedFilesTest(unittest.TestCase):
    def test_no_file_name_is_typed_in_watched_py(self):
        with open(os.path.join(REPO, "dashboard", "watched.py"), encoding="utf-8") as source:
            code = [line.split("#")[0] for line in source if not line.lstrip().startswith(('"""', '#'))]
        typed = [line for line in code if re.search(r'"[^"]*\.(json|log)"', line)]
        self.assertEqual(typed, [], "a file name typed in watched.py")

    def test_a_renamed_owner_file_is_still_watched(self):
        with mock.patch.object(update_state, "FILE", "update-v2.json"), \
                mock.patch("background.load", return_value={}):
            found = watched.sources(CONFIG)
        self.assertEqual(found.get(os.path.join("/state", "update-v2.json")), "update")
        self.assertNotIn(os.path.join("/state", "update.json"), found)


if __name__ == "__main__":
    unittest.main()
