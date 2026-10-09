"""One repo's cards as a check reads them (bin/cardread.py read_one), for the tests that answer GitHub themselves:
every gh call goes to the test's answer, no branch is compared with its base (the red line's own tests:
bin/myprs/tests/test_behind.py), and each author is named by their login and remembered nowhere. One copy, so a
module that moves out of cardread changes one place (v1.132.4 moved the red line into bin/myprs/ and the copies
of this read kept patching cardread.behind)."""
from unittest import mock

import cardread


def read(repo, gh, before, state_dir, why=None, by_look=None):
    """read_one(repo) after the last read's cards (before; None for the first read), GitHub answered by
    gh(host, *args, timeout=...); why and by_look as the look gives them (none by default)."""
    with mock.patch.object(cardread, "gh", gh), \
            mock.patch.object(cardread.myprs, "lacks", lambda *args: {}), \
            mock.patch.multiple(cardread.authors, name=lambda folder, host, author: author["login"],
                                remember=lambda folder, name, prs: None):
        return cardread.read_one(repo, why or {}, before, state_dir, by_look)
