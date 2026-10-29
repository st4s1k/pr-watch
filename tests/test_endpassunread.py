"""end-pass marks nothing when the verdict or the note was asked for and not posted (bin/watch-prs.py). Bug: gh pr view
timed out, no verdict and no note were posted, and end-pass still marked the head as reviewed. No sandbox: the
watcher's functions patched, no GitHub."""
import importlib.util
import io
import os
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
BIN = os.path.join(os.path.dirname(TESTS), "bin")
sys.path.insert(0, BIN)
spec = importlib.util.spec_from_file_location("watch_prs", os.path.join(BIN, "watch-prs.py"))
watch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(watch)

API = {"name": "api", "repo": "acme/api", "host": "github.com", "me": "octo"}
HEAD = "d4f75de" + "0" * 33


class EndPassUnread(unittest.TestCase):

    def end(self, **ask):
        """end_pass with a note and --verdict comment; returns (exit code, mark, release_pass)."""
        with tempfile.TemporaryDirectory() as folder:
            note = os.path.join(folder, "note.md")
            with open(note, "w") as target:
                target.write("a note")
            config, claims = {"state_dir": folder}, os.path.join(folder, "claims")
            with mock.patch.object(watch.prwatch, "claims_dir", return_value=claims), \
                    mock.patch.object(watch, "verdict_refused", return_value=None), \
                    mock.patch.object(watch.cardread, "reviews_of", return_value=[]), \
                    mock.patch.object(watch.passes, "stop_status_loops", return_value=False), \
                    mock.patch.object(watch.passes, "status_path", return_value=os.path.join(folder, "none")), \
                    mock.patch.object(watch.prwatch, "gh", side_effect=ask["gh"]), \
                    mock.patch.object(watch, "release_pass", return_value=True) as release, \
                    mock.patch.object(watch, "report_end"), \
                    mock.patch.object(watch, "mark") as mark, redirect_stdout(io.StringIO()):
                code = watch.end_pass(config, API, 130, "s1", HEAD, "comment", note)
        return code, mark, release

    def test_a_pr_gh_could_not_read_is_not_marked_and_the_claim_is_released(self):
        def gh(host, *args, **kwargs):
            raise TimeoutError("timed out after 60 s")
        code, mark, release = self.end(gh=gh)
        self.assertNotEqual(code, 0)
        mark.assert_not_called()
        release.assert_called_once()


if __name__ == "__main__":
    unittest.main()
