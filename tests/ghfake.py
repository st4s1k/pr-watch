"""One fake for a gh call wherever the code under test makes it: the top calls prwatch's names, a module moved into a
plugin calls core/github.py's (a plugin imports core, never prwatch)."""
import os
import sys
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import prwatch  # noqa: E402
from core import github  # noqa: E402


class gh:
    """prwatch.<name> and core.github.<name> ("gh", "gh_text") patched with one mock (return_value=, side_effect=):
    `with ghfake.gh("gh", side_effect=…) as fake:`, or start() and stop() as mock's patchers have."""

    def __init__(self, name="gh", **kwargs):
        self.fake = mock.MagicMock(**kwargs)
        self.patches = [mock.patch.object(prwatch, name, self.fake), mock.patch.object(github, name, self.fake)]

    def start(self):
        for patch in self.patches:
            patch.start()
        return self.fake

    def stop(self):
        for patch in reversed(self.patches):
            patch.stop()

    def __enter__(self):
        return self.start()

    def __exit__(self, *failure):
        self.stop()
        return False
