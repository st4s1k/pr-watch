"""A ticket card's Open terminal names the session it opens in its sheet's title: the row's session name, or
"<KEY> · Implementing" when only the key is known; never "PR Watch's session on it" (ui/ticketcard/), in headless
Chrome on the gallery's page. Skipped without Google Chrome."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

BUTTON = "document.querySelector('#asked .tkcard [data-term]')"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class TicketTerminalTitle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/gallery?t={token}&only=mytickets"
        Sandbox.settled(base, token)

    def title(self, row):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof ticketCard !== 'undefined'")
        page.js("const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'asked', className: 'band tickets'}),"
                " document.body.firstChild);"
                f" ticketCard.draw(frame, {{c: ticketCard.samples.building, r: {row}, stamp: 'a'}}); 0")
        page.wait(f"!!{BUTTON}")
        return page.js(f"{BUTTON}.dataset.title")

    def test_a_row_with_a_session_titles_the_sheet_with_its_name(self):
        self.assertEqual(self.title("{key: 'API-4822', session: 'API-4822 · Implementing · orders'}"),
                         "API-4822 · Implementing · orders")

    def test_a_row_with_only_its_key_titles_the_sheet_key_implementing(self):
        self.assertEqual(self.title("{key: 'API-4822'}"), "API-4822 · Implementing")


if __name__ == "__main__":
    unittest.main()
