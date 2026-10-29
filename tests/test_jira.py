"""Jira's adapter (bin/core/jira.py) against a stand-in Jira on this Mac (127.0.0.1, its own port: nothing leaves the
Mac): the saved login, a GET and a POST with it, a refused login, another failure and no answer, each with its words;
and the setup page's Jira check (bin/setup.py jira_test), which goes through it. No dashboard, no Chrome."""
import base64
import http.server
import json
import os
import sys
import tempfile
import threading
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import fakes, jira  # noqa: E402


class StandIn(http.server.BaseHTTPRequestHandler):
    """Answers each path from `answers` ({path: JSON, or an HTTP status}); keeps each request in `heard`."""
    answers, heard = {}, []

    def do_GET(self):
        self.answer(None)

    def do_POST(self):
        self.answer(json.loads(self.rfile.read(int(self.headers.get("Content-Length") or 0)) or b"null"))

    def answer(self, body):
        type(self).heard.append((self.command, self.path, body, self.headers.get("Authorization")))
        found = type(self).answers.get(self.path)
        code, payload = (found, {}) if isinstance(found, int) else (200, found) if found is not None else (404, {})
        text = payload.encode() if isinstance(payload, str) else json.dumps(payload).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(text)))
        self.end_headers()
        self.wfile.write(text)

    def log_message(self, *args):
        pass


class Adapter(unittest.TestCase):

    @classmethod
    def setUpClass(cls):
        cls.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()
        cls.addClassCleanup(cls.server.server_close)
        cls.addClassCleanup(cls.server.shutdown)
        cls.site = f"http://127.0.0.1:{cls.server.server_address[1]}"

    def setUp(self):
        StandIn.answers, StandIn.heard = {}, []
        folder = tempfile.mkdtemp(prefix="jira-")
        self.addCleanup(lambda: (os.path.exists(self.file) and os.remove(self.file), os.rmdir(folder)))
        self.file = os.path.join(folder, "credentials")

    def saved(self, text):
        with open(self.file, "w") as out:
            out.write(text)
        os.chmod(self.file, 0o600)

    def test_the_saved_login(self):
        self.assertEqual((jira.saved(path=self.file), jira.login("https://a.atlassian.net", self.file)), (("", "", ""), None))
        self.saved('JIRA_EMAIL="me@acme.com"\nJIRA_TOKEN=tok\nJIRA_SITE=https://old.atlassian.net\n')
        self.assertEqual(jira.saved(path=self.file), ("me@acme.com", "tok", "600"))
        self.assertEqual(jira.saved("JIRA_SITE", self.file), ("https://old.atlassian.net", "", "600"))
        self.assertEqual(jira.login("https://a.atlassian.net", self.file), ("me@acme.com", "tok"))
        self.assertIsNone(jira.login("", self.file), "no site: no login")
        self.saved("JIRA_EMAIL=me@acme.com\n")
        self.assertIsNone(jira.login("https://a.atlassian.net", self.file), "no token: no login")

    def test_a_get_and_a_post_with_the_login(self):
        StandIn.answers = {"/rest/api/3/field": [{"id": "summary"}], "/rest/api/3/search/jql": {"issues": []}}
        login = ("me@acme.com", "tok")
        self.assertEqual(jira.call(self.site + "/", "/rest/api/3/field", login=login), [{"id": "summary"}])
        self.assertEqual(jira.call(self.site, "/rest/api/3/search/jql", {"jql": "x"}, login=login), {"issues": []})
        basic = "Basic " + base64.b64encode(b"me@acme.com:tok").decode()
        self.assertEqual(StandIn.heard, [("GET", "/rest/api/3/field", None, basic),
                                         ("POST", "/rest/api/3/search/jql", {"jql": "x"}, basic)])

    def test_each_failure_says_what_it_means(self):
        StandIn.answers = {"/a": 401, "/b": 403, "/c": 503, "/d": "<html>a login page</html>"}
        for path, kind, status, words in (("/a", jira.Refused, 401, "HTTP 401"), ("/b", jira.Refused, 403, "HTTP 403"),
                                          ("/c", jira.Failed, 503, "HTTP 503"), ("/d", jira.Failed, None, "its answer is not JSON")):
            with self.subTest(path=path), self.assertRaises(kind) as caught:
                jira.call(self.site, path, login=("a", "b"))
            self.assertEqual((type(caught.exception), caught.exception.status, str(caught.exception)), (kind, status, words))
        with self.assertRaises(jira.Failed) as caught:
            jira.call("http://127.0.0.1:9", "/a", login=("a", "b"), timeout=5)
        self.assertEqual(caught.exception.status, None)
        self.assertTrue(str(caught.exception).startswith("no answer from http://127.0.0.1:9: "))

    def test_the_setup_pages_check_goes_through_it(self):
        import setup
        StandIn.answers = {"/rest/api/3/myself": {"displayName": "Mia"}}
        self.assertEqual(setup.jira_test(self.site, "me@acme.com", "tok"), (False, "the site starts with https://"))
        real = jira.call
        self.addCleanup(setattr, jira, "call", real)
        jira.call = lambda site, path, body=None, login=None, timeout=jira.TIMEOUT: real(self.site, path, body, login, timeout)
        self.assertEqual(setup.jira_test("https://acme.atlassian.net", "me@acme.com", "tok"), (True, "OK: Mia"))
        StandIn.answers = {"/rest/api/3/myself": 401}
        self.assertEqual(setup.jira_test("https://acme.atlassian.net", "me@gmail.com", "tok"),
                         (False, "HTTP 401: use your work email. A personal address fails even with a good token."))
        StandIn.answers = {"/rest/api/3/myself": 500}
        self.assertEqual(setup.jira_test("https://acme.atlassian.net", "me@acme.com", "tok"), (False, "HTTP 500"))


class Me(unittest.TestCase):
    """jira.me(): who you are, asked once per login."""

    def asks(self, one):
        return [call for call in one.calls if call[1] == jira.ME]

    def test_two_checks_in_a_row_make_one_call(self):
        one = fakes.Jira({jira.ME: {"accountId": "acc-1", "displayName": "Mia"}})
        self.assertEqual(jira.me("https://a.net", one)["accountId"], "acc-1")
        self.assertEqual(jira.me("https://a.net", one)["displayName"], "Mia")
        self.assertEqual(len(self.asks(one)), 1)

    def test_another_login_asks_again(self):
        one = fakes.Jira({jira.ME: {"accountId": "acc-1"}})
        jira.me("https://a.net", one)
        one.signed = ("you@example.com", "other")
        jira.me("https://a.net", one)
        jira.me("https://a.net", one)
        self.assertEqual(len(self.asks(one)), 2)

    def test_a_failed_answer_is_not_kept(self):
        one = fakes.Jira({jira.ME: jira.Failed(500, "HTTP 500")})
        for _ in range(2):
            with self.assertRaises(jira.Failed):
                jira.me("https://a.net", one)
        self.assertEqual(len(self.asks(one)), 2)


if __name__ == "__main__":
    unittest.main()
