"""The web link of a file in a reference repo (reads.py): from every form of origin's URL a GitHub host gives. Moved
from tests/test_refs.py, which reads the repos through bin/refs.py in a sandbox. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from refs import reads  # noqa: E402


class WebUrl(unittest.TestCase):

    def test_web_urls_of_every_remote_form(self):
        for remote, url in (("https://github.com/acme/arch.git", "https://github.com/acme/arch"),
                            ("https://someone@ghe.example.com/acme/arch", "https://ghe.example.com/acme/arch"),
                            ("git@github.com:acme/arch.git", "https://github.com/acme/arch"),
                            ("ssh://git@ghe.example.com:2222/acme/arch.git", "https://ghe.example.com/acme/arch"),
                            ("/Users/someone/remotes/arch.git", None), ("file:///srv/arch.git", None)):
            with self.subTest(remote=remote):
                self.assertEqual(reads.web_url(remote), url)


if __name__ == "__main__":
    unittest.main()
