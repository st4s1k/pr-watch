"""The Re-run of a failing check's row on a My PRs card (ui/ci/), in headless Chrome on the gallery's page: a GitHub
Actions check ends with Re-run, and its press posts check-rerun for that check; your re-run running says "re-running ·
started 01:20" with no button; once the check reports again, Re-run is back; a check with no run id has none.
The server's side: tests/test_checkrerun.py. Skipped without Google Chrome."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
import browser  # noqa: E402
from sandbox import Sandbox  # noqa: E402

URL = "https://github.com/acme/api/actions/runs/777/job/5"
LINE = "document.querySelector('#rows .cifail')"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class CheckRerunRow(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/gallery?t={token}&only=ci"
        Sandbox.settled(base, token)

    def line(self, check):
        """The gallery's page with one failing check of api #199 drawn (`check`: JS of its fields over test's); every
        action posted kept in `posted`."""
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(self.url)
        page.wait("typeof ciUi !== 'undefined'")
        page.js("window.posted = []; window.act = (action, control, extra) => (posted.push(Object.assign({action}, extra)),"
                " Promise.resolve());"
                " const frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'rows'}),"
                " document.body.firstChild);"
                f" const c = Object.assign({{name: 'test', required: true, url: '{URL}', run: '777',"
                f" at: '2026-10-13T01:10:00Z'}}, {check});"
                " window.state = Object.assign(window.state || {}, {myPrs: [{repo: 'api', number: 199,"
                " ci: {state: 'red', failing: [c]}}]});"
                " ciUi.draw(frame, {pr: state.myPrs[0], when: at => at.slice(11, 16)});"
                " frame.querySelectorAll('[data-cirerun]').forEach(b => b.onclick = () => ciUi.buttons.cirerun(b)); 0")
        page.wait(f"!!{LINE}")
        return page

    def test_a_github_actions_check_has_re_run_and_its_press_asks_for_that_check(self):
        page = self.line("{}")
        self.assertEqual(page.js(f"[{LINE}.textContent.trim(), {LINE}.querySelector('button').textContent]"),
                         ["test failed · required · 01:10 Re-run", "Re-run"])
        page.click("#rows .cifail button")
        self.assertEqual(page.js("posted"), [{"action": "check-rerun", "repo": "api", "pr": 199, "check": "test"}])
        self.assertEqual(page.errors(), [])

    def test_your_re_run_running_says_so_and_has_no_button_till_the_check_reports(self):
        rerun = "rerun: {at: '2026-10-13T01:20:00Z', ok: true, why: '', by: 'you'}"
        page = self.line("{" + rerun + "}")
        self.assertEqual(page.js(f"[{LINE}.textContent.trim(), !!{LINE}.querySelector('button'),"
                                 " document.querySelectorAll('#rows .ownerline').length]"),
                         ["test failed · required · 01:10 · re-running · started 01:20", False, 0])
        page = self.line("{at: '2026-10-13T01:40:00Z', " + rerun + "}")   # it failed again after the re-run
        self.assertEqual(page.js(f"{LINE}.textContent.trim()"), "test failed · required · 01:40 Re-run")

    def test_a_check_with_no_run_id_has_no_re_run(self):
        page = self.line("{url: 'https://ci.example.com/build/9', run: null}")
        self.assertEqual(page.js(f"[{LINE}.textContent.trim(), !!{LINE}.querySelector('button')]"),
                         ["test failed · required · 01:10", False])


if __name__ == "__main__":
    unittest.main()
