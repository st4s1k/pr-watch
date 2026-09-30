"""Open the dashboard from your phone: pr-watch's one Tailscale serve rule, who may open the dashboard through it,
and Settings' section. Only the fake tailscale (tests/fake-gh/tailscale), never the Mac's own."""
import hashlib
import json
import os
import sys
import unittest
import urllib.error
import urllib.request

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "bin"))
import browser  # noqa: E402
import qr  # noqa: E402
from sandbox import Sandbox  # noqa: E402

NAME = "mac.tail1234.ts.net"                             # the fake's Mac
ME, FRIEND = "me@example.com", "friend@example.com"


def fingerprint(rows):
    return hashlib.sha256("".join("1" if dark else "0" for row in rows for dark in row).encode()).hexdigest()[:16]


class QrCode(unittest.TestCase):
    def test_known_codes(self):
        """Both were read back by macOS's own QR reader (CoreImage) when the encoder was written: version 5 and 4,
        so two blocks, and the mask chosen by penalty."""
        self.assertEqual((len(qr.matrix("https://macbook-pro.tail1234.ts.net/?t=AbCdEfGhIjKlMnOpQrStUvWx")),
                          fingerprint(qr.matrix("https://macbook-pro.tail1234.ts.net/?t=AbCdEfGhIjKlMnOpQrStUvWx"))),
                         (37, "fc9d01eef1420fea"))
        self.assertEqual(fingerprint(qr.matrix("c" * 60)), "5c92f7bd59febdf7")

    def test_sizes_and_finder_patterns(self):
        for length, size in ((1, 21), (14, 21), (15, 25), (84, 37), (213, 57)):
            rows = qr.matrix("x" * length)
            self.assertEqual(len(rows), size, length)
            for x, y in ((0, 0), (size - 7, 0), (0, size - 7)):   # the three corners: 7x7, dark ring, light, dark 3x3
                self.assertTrue(all(rows[y][x + i] and rows[y + 6][x + i] and rows[y + i][x] for i in range(7)))
                self.assertFalse(rows[y + 1][x + 1])
                self.assertTrue(rows[y + 3][x + 3])
        with self.assertRaises(ValueError):
            qr.matrix("x" * 214)
        self.assertTrue(qr.svg("hi").startswith('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29"'))


class Stay(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None                                      # a 302 is the answer, not followed


def request(base, path, token, host=None, login=None, body=None, origin=True, cookie=None, follow=True):
    """A request as the phone's browser sends it through Tailscale serve: Host its tailnet name, the user's login,
    and on a POST the page's Origin (origin=False: none; a string: that one)."""
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
        if body is not None and origin:
            headers["Origin"] = origin if isinstance(origin, str) else f"https://{host}"
    if login:
        headers["Tailscale-User-Login"] = login
    if cookie:
        headers["Cookie"] = cookie
    call = urllib.request.Request(f"{base}{path}{('&' if '?' in path else '?') + 't=' + token if token else ''}",
                                  headers=headers, data=None if body is None else json.dumps(body).encode(),
                                  method="GET" if body is None else "POST")
    opener = urllib.request.build_opener() if follow else urllib.request.build_opener(Stay)
    try:
        with opener.open(call, timeout=60) as answer:
            raw = answer.read()
            return answer.status, (json.loads(raw) if "json" in answer.headers.get("Content-Type", "") else raw.decode())
    except urllib.error.HTTPError as failure:
        raw = failure.read()
        try:
            return failure.code, json.loads(raw)
        except ValueError:
            return failure.code, failure.headers.get("Location") or raw.decode()


class Phone(unittest.TestCase):
    """Each test has its own sandbox and server."""

    def start(self, world=None, env=None):
        self.box = Sandbox()
        self.addCleanup(self.box.close)
        if world:
            self.box.tailscale_world(lambda w: w.update(world))
        self.proc, self.base, self.token = self.box.start_server(env=env)
        self.port = int(self.base.rsplit(":", 1)[1])

    def call(self, path, body=None, **how):
        return request(self.base, path, self.token, body=body, **how)

    def config(self):
        with open(self.box.config) as source:
            return json.load(source)

    def serve(self):
        return self.box.tailscale_world().get("serve") or {}

    def changes(self):
        """The serve commands that change something (not the status reads)."""
        return [args for args in self.box.tailscale() if args[:2] != ["status", "--json"] and args[1:] != ["status", "--json"]]

    def tearDown(self):
        if hasattr(self, "box"):
            for args in self.box.tailscale():
                self.assertFalse({"funnel", "reset"} & set(args), f"never Funnel, never serve reset: {args}")

    def test_switch_on_serves_https_and_off_removes_only_that_rule(self):
        self.start()
        code, answer = self.call("/api/phone")
        self.assertEqual((code, answer["on"], answer["served"], answer["lines"]), (200, False, False, []))
        code, answer = self.call("/api/phone", {"on": True})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.changes(), [["serve", "--bg", "--https=443", f"http://127.0.0.1:{self.port}"]])
        self.assertTrue(self.config()["phone_access"])
        phone = answer["phone"]
        self.assertEqual((phone["on"], phone["served"], phone["url"]), (True, True, f"https://{NAME}/?t={self.token}"))
        self.assertTrue(phone["qr"].startswith("<svg"))
        self.assertIn("phone access on", self.box.read("state", "settings.log"))
        code, answer = self.call("/api/phone", {"on": False})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.changes()[-1], ["serve", "--https=443", "off"])
        self.assertFalse(self.config()["phone_access"])
        self.assertEqual((answer["phone"]["url"], answer["phone"]["qr"], self.serve()), ("", "", {}))
        self.assertFalse(os.path.exists(os.path.join(self.box.state, "phone.json")))

    def test_without_certificates_it_serves_http_and_says_how_to_get_https(self):
        status = {"BackendState": "Running", "CertDomains": None, "Self": {"DNSName": NAME + ".", "UserID": 7},
                  "User": {"7": {"LoginName": ME}}, "Peer": {"a": {"OS": "android"}}}
        self.start({"status": status})
        code, answer = self.call("/api/phone", {"on": True})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.changes(), [["serve", "--bg", "--http=80", f"http://127.0.0.1:{self.port}"]])
        self.assertEqual(answer["phone"]["url"], f"http://{NAME}/?t={self.token}")
        self.assertEqual([(line["level"], line["link"]) for line in answer["phone"]["lines"]],
                         [("info", "https://login.tailscale.com/admin/dns")])
        self.assertIn("HTTPS Certificates", answer["phone"]["lines"][0]["text"])
        self.call("/api/phone", {"on": False})
        self.assertEqual(self.changes()[-1], ["serve", "--http=80", "off"])

    def test_a_port_that_serves_something_else_is_left_alone(self):
        foreign = {"TCP": {"443": {"HTTPS": True}}, "Web": {f"{NAME}:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}}}}
        self.start({"serve": foreign})
        code, answer = self.call("/api/phone")
        self.assertIn("serves something else already", answer["lines"][0]["text"])
        code, answer = self.call("/api/phone", {"on": True})
        self.assertEqual(code, 400)
        self.assertIn("serves something else", answer["message"])
        self.assertEqual((self.changes(), self.serve(), self.config().get("phone_access", False)), ([], foreign, False))
        # a rule of pr-watch's that someone replaced meanwhile: switching off leaves theirs
        with open(os.path.join(self.box.state, "phone.json"), "w") as out:
            json.dump({"scheme": "https", "port": 1}, out)
        code, answer = self.call("/api/phone", {"on": False})
        self.assertEqual(code, 200, answer)
        self.assertEqual((self.changes(), self.serve()), ([], foreign))

    def test_each_missing_piece_says_its_fix(self):
        cases = [({}, {"PR_WATCH_TAILSCALE": "/nonexistent/tailscale"}, "Tailscale is not installed on this Mac",
                  "https://tailscale.com/download"),
                 ({"down": True}, None, "Tailscale is stopped or not logged in on this Mac", None),
                 ({"status": {"BackendState": "NeedsLogin", "Self": {}}}, None, "Tailscale is stopped or not logged in", None),
                 ({"status": {"BackendState": "Running", "CertDomains": [NAME], "Self": {"DNSName": NAME + ".", "UserID": 7},
                              "User": {"7": {"LoginName": ME}}, "Peer": {"b": {"OS": "linux"}}}}, None,
                  "No phone in your Tailscale network yet", "https://tailscale.com/download")]
        for world, env, text, link in cases:
            with self.subTest(text):
                self.start(world, env)
                code, answer = self.call("/api/phone")
                self.assertEqual(code, 200)
                self.assertTrue(answer["lines"][0]["text"].startswith(text), answer["lines"])
                self.assertEqual(answer["lines"][0]["link"], link)
                if "not installed" in text or "stopped" in text:
                    code, answer = self.call("/api/phone", {"on": True})
                    self.assertEqual(code, 400)
                    self.assertFalse(self.config().get("phone_access", False))
                self.box.stop(self.proc)

    def test_a_new_port_after_a_restart_moves_the_rule(self):
        """The server started on another port than its rule points at (its old port was taken): at start it
        serves the new one, its old rule removed first."""
        self.start()
        self.call("/api/phone", {"on": True})
        self.box.stop(self.proc)
        old = {"TCP": {"443": {"HTTPS": True}}, "Web": {f"{NAME}:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:1"}}}}}
        self.box.tailscale_world(lambda w: w.update(serve=old))
        with open(os.path.join(self.box.state, "phone.json"), "w") as out:
            json.dump({"scheme": "https", "port": 1}, out)
        self.proc, self.base, self.token = self.box.start_server()
        self.port = int(self.base.rsplit(":", 1)[1])
        proxy = lambda: ((self.serve().get("Web") or {}).get(f"{NAME}:443") or {}).get("Handlers", {}).get("/", {}).get("Proxy")
        self.assertEqual(self.box.wait_for(lambda: proxy() == f"http://127.0.0.1:{self.port}", timeout=20), True,
                         self.box.tailscale())
        self.assertEqual(self.changes()[-2:], [["serve", "--https=443", "off"],
                                               ["serve", "--bg", "--https=443", f"http://127.0.0.1:{self.port}"]])
        rule = lambda: json.loads(self.box.read("state", "phone.json"))
        self.assertTrue(self.box.wait_for(lambda: rule() == {"scheme": "https", "port": self.port}, timeout=10))

    def test_who_may_open_it(self):
        self.start()
        self.assertEqual(self.call("/api/status")[0], 200)
        self.assertEqual(self.call("/api/status", host=f"localhost:{self.port}")[0], 200)
        code, answer = self.call("/api/status", host=NAME, login=ME)
        self.assertEqual((code, answer["message"]), (403, "This address does not open PR Watch."), "off: refused")
        self.call("/api/phone", {"on": True})
        self.assertEqual(self.call("/api/status", host=NAME, login=ME)[0], 200)
        self.assertEqual(self.call("/api/status", host=NAME.upper(), login=ME.upper())[0], 200, "not case sensitive")
        private = "This PR Watch is private: only its owner's Tailscale account opens it."
        self.assertEqual(self.call("/api/status", host=NAME, login=FRIEND), (403, {"error": "forbidden", "message": private}))
        self.assertEqual(self.call("/api/status", host=NAME)[1]["message"], private,
                         "no login (a tagged device, Funnel): refused")
        self.assertEqual(self.call("/api/status", host=f"127.0.0.1:{self.port}", login=FRIEND)[0], 403)
        self.assertEqual(self.call("/api/status", host="evil.example", login=ME)[0], 403, "an unknown Host: refused")
        self.assertEqual(self.call("/api/status", host="other.tail1234.ts.net", login=ME)[0], 403)
        self.assertEqual(request(self.base, "/", "wrong", host=NAME, login=ME)[0], 403, "the token is still needed")
        code, page = self.call("/", host=NAME, login=ME)
        self.assertEqual(code, 200)
        self.assertIn("<title>", page)
        # a POST from the phone: only from the page itself
        self.assertEqual(self.call("/api/action", {"action": "pause"}, host=NAME, login=ME,
                                   origin="https://other.tail1234.ts.net")[1]["message"],
                         "This opens only from PR Watch's own page.", "a sibling tailnet address: refused")
        self.assertEqual(self.call("/api/action", {"action": "pause"}, host=NAME, login=ME, origin=False)[0], 403)
        self.assertEqual(self.call("/api/errors/acknowledge", {"all": True}, host=NAME, login=ME)[0], 200)
        for path, body in (("/setup", None), ("/api/setup/state", None), ("/api/setup/uninstall", {"preview": True}),
                           ("/api/update", {})):
            code, answer = self.call(path, body, host=NAME, login=ME)
            self.assertEqual(code, 403, path)
            self.assertIn("only on the Mac itself", answer if isinstance(answer, str) else answer["message"])
        self.assertEqual(self.call("/api/setup/state")[0], 200, "on the Mac: as before")
        self.assertEqual(self.call("/setup")[0], 200)

    def test_the_phone_keeps_its_token_in_a_cookie_that_only_opens_the_page(self):
        """The page takes the token out of the phone's address: a reload, a home-screen icon or a new tab opens /
        with the cookie, and gets back the address with the token. The cookie is never the token of an API call,
        so another page in the tailnet (same site for the browser) cannot use it to press a button."""
        self.start()
        self.call("/api/phone", {"on": True})
        code, page = self.call("/", host=NAME, login=ME)
        cookie = f"pr-watch-token={self.token}"
        call = urllib.request.Request(f"{self.base}/?t={self.token}", headers={"Host": NAME, "Tailscale-User-Login": ME})
        with urllib.request.urlopen(call, timeout=60) as answer:
            self.assertEqual(answer.headers["Set-Cookie"], f"{cookie}; Path=/; HttpOnly; SameSite=Strict")
        with urllib.request.urlopen(f"{self.base}/?t={self.token}", timeout=60) as answer:
            self.assertIsNone(answer.headers["Set-Cookie"], "no cookie on the Mac")
        self.assertEqual(request(self.base, "/", "", host=NAME, login=ME, cookie=cookie, follow=False),
                         (302, f"/?t={self.token}"))
        self.assertEqual(request(self.base, "/logs", "", host=NAME, login=ME, cookie=cookie, follow=False),
                         (302, f"/logs?t={self.token}"), "the Logs window reloaded: itself again")
        self.assertEqual(request(self.base, "/", "", host=NAME, login=ME, cookie="pr-watch-token=old", follow=False)[0], 403)
        self.assertEqual(request(self.base, "/api/status", "", host=NAME, login=ME, cookie=cookie)[0], 403)
        self.assertEqual(request(self.base, "/api/action", "", host=NAME, login=ME, cookie=cookie,
                                 body={"action": "pause"})[0], 403)
        self.assertEqual(request(self.base, "/", "", cookie=cookie, follow=False)[0], 403, "on the Mac: the address's token")

    def test_off_holds_even_when_tailscale_does_not_answer(self):
        """Lost phone, Tailscale stuck: Off still refuses the phone at once, and says the rule is left."""
        self.start()
        self.call("/api/phone", {"on": True})
        self.box.tailscale_world(lambda w: w.update(fail="tailscale is stuck"))
        code, answer = self.call("/api/phone", {"on": False})
        self.assertEqual(code, 400)
        self.assertEqual(answer["message"], "off, the phone is refused now; the Tailscale rule is still there: tailscale is stuck")
        self.assertFalse(self.config()["phone_access"])
        self.assertEqual(self.call("/api/status", host=NAME, login=ME)[0], 403)

    def test_only_its_switch_changes_it_not_a_save_or_undo(self):
        """A Settings form loaded before the switch, or Undo last save, must not let the phone in again."""
        self.start()
        code, loaded = self.call("/api/config")
        self.call("/api/phone", {"on": True})
        self.call("/api/phone", {"on": False})
        code, answer = self.call("/api/config", {"config": dict(loaded["config"], phone_access=True, title="Other")})
        self.assertEqual(code, 200, answer)
        self.assertEqual((self.config()["title"], self.config()["phone_access"]), ("Other", False))
        self.call("/api/phone", {"on": True})
        code, answer = self.call("/api/config", {"config": dict(loaded["config"], title="Third")})
        self.assertTrue(self.config()["phone_access"], "a form without it keeps it on")
        self.call("/api/phone", {"on": False})
        code, answer = self.call("/api/config/rollback", {})
        self.assertEqual(code, 200, answer)
        self.assertFalse(self.config()["phone_access"], "Undo does not bring it back")

    def test_a_tailnet_that_has_not_allowed_serve_gets_its_link(self):
        link = "https://login.tailscale.com/f/serve?node=abc123"
        self.start({"approve": link}, env={"PR_WATCH_TAILSCALE_TIMEOUT": "2"})
        code, answer = self.call("/api/phone", {"on": True})
        self.assertEqual(code, 400)
        self.assertEqual(answer["message"], f"Serve is not allowed in your Tailscale network yet: open {link} to allow "
                                            "it, then switch on again")
        self.assertEqual(answer["link"], link)
        self.assertFalse(self.config().get("phone_access", False))

    def test_certificates_that_come_later_move_the_rule_to_https(self):
        status = {"BackendState": "Running", "CertDomains": [], "Self": {"DNSName": NAME + ".", "UserID": 7},
                  "User": {"7": {"LoginName": ME}}, "Peer": {}}
        self.start({"status": status})
        self.call("/api/phone", {"on": True})
        self.box.tailscale_world(lambda w: w["status"].update(CertDomains=[NAME]))
        code, answer = self.call("/api/phone", {"on": True})
        self.assertEqual(code, 200, answer)
        self.assertEqual(self.changes(), [["serve", "--bg", "--http=80", f"http://127.0.0.1:{self.port}"],
                                          ["serve", "--http=80", "off"],
                                          ["serve", "--bg", "--https=443", f"http://127.0.0.1:{self.port}"]])
        self.assertEqual(set(self.serve()["TCP"]), {"443"})

    def test_funnel_on_that_port_is_named(self):
        funnel = {"TCP": {"443": {"HTTPS": True}}, "AllowFunnel": {f"{NAME}:443": True}}
        self.start({"serve": funnel})
        texts = [line["text"] for line in self.call("/api/phone")[1]["lines"]]
        self.assertIn("Funnel is on for port 443", " ".join(texts))

    def test_a_server_that_stops_takes_its_rule_along_and_the_next_one_puts_it_back(self):
        self.start()
        self.call("/api/phone", {"on": True})
        self.box.stop(self.proc)
        self.assertEqual(self.serve(), {}, "no rule left pointing at a port nothing of pr-watch listens on")
        self.assertTrue(self.config()["phone_access"])
        self.proc, self.base, self.token = self.box.start_server()
        port = int(self.base.rsplit(":", 1)[1])
        proxy = lambda: ((self.serve().get("Web") or {}).get(f"{NAME}:443") or {}).get("Handlers", {}).get("/", {}).get("Proxy")
        self.assertTrue(self.box.wait_for(lambda: proxy() == f"http://127.0.0.1:{port}", timeout=20))

    def test_uninstall_removes_the_rule(self):
        self.start()
        self.box.stop(self.proc)
        installed = self.box.run(["./install.sh", "--no-app", "--no-wait"], env={"FAKE_LAUNCHCTL_NO_RUN": "1"})
        self.assertEqual(installed.returncode, 0, installed.stdout + installed.stderr)
        self.proc, self.base, self.token = self.box.start_server()
        self.port = int(self.base.rsplit(":", 1)[1])
        self.call("/api/phone", {"on": True})
        dry = self.box.run(["./uninstall.sh", "--dry-run", "--keep-holds"]).stdout
        self.assertIn("would run: /usr/bin/python3", dry)
        self.assertIn("phone.py off", dry)
        self.assertTrue(self.serve())
        done = self.box.run(["./uninstall.sh", "--keep-holds"])
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("phone access: rule removed", done.stdout)
        self.assertEqual(self.serve(), {})
        self.assertEqual(self.changes()[-1], ["serve", "--https=443", "off"])


@unittest.skipUnless(browser.available(), "no Google Chrome")
class PhonePages(unittest.TestCase):
    def test_settings_shows_the_address_and_its_code(self):
        box = Sandbox()
        self.addCleanup(box.close)
        _, base, token = box.start_server()
        page = browser.Browser(box)
        self.addCleanup(page.close)
        page.open(f"{base}/?t={token}#settings")
        page.wait("document.getElementById('phoneState') && document.getElementById('phoneState').textContent !== 'Asking Tailscale…'")
        self.assertEqual(page.js("[$('phoneOn').checked, $('phoneOn').disabled, $('phoneState').textContent]"), [False, False, ""])
        self.assertIn("Nothing is opened to the internet.", page.js("$('phoneField').textContent"))
        page.click("#phoneOn")
        page.wait("!!document.querySelector('#phoneState .qr svg')")
        self.assertEqual(page.js("$('phoneUrl').textContent"), f"https://{NAME}/?t={token}")
        self.assertEqual(page.js("$('cfgSave').hidden"), True, "switched and saved at once: nothing for Save")
        self.assertEqual(page.js("document.querySelector('#phoneState .qr').getBoundingClientRect().width"), 176)
        box.tailscale_world(lambda w: w.update(serve={}))  # someone removed the rule: Settings says so
        page.js("loadPhone(); 0")
        page.wait("document.getElementById('phoneState').textContent.includes('switch it off and on again')")
        self.assertEqual(page.errors(), [])

    def test_on_the_phone_the_token_leaves_the_address(self):
        """Chrome sends *.localhost to this Mac, so a fake tailnet name there stands for the phone's address."""
        box = Sandbox()
        self.addCleanup(box.close)
        box.tailscale_world(lambda w: w.update(status={"BackendState": "Running", "CertDomains": ["phone-test.localhost"],
                                                       "Self": {"DNSName": "phone-test.localhost.", "UserID": 7},
                                                       "User": {"7": {"LoginName": ME}}, "Peer": {}}))
        box.edit_config(lambda c: c.update(phone_access=True))
        _, base, token = box.start_server()
        port = base.rsplit(":", 1)[1]
        page = browser.Browser(box)
        self.addCleanup(page.close)
        page.call("Network.enable")                       # as Tailscale serve adds it
        page.call("Network.setExtraHTTPHeaders", {"headers": {"Tailscale-User-Login": ME}})
        page.open(f"http://phone-test.localhost:{port}/?t={token}")
        page.wait("document.querySelectorAll('.card').length > 0")
        self.assertEqual(page.js("[location.search, sessionStorage.getItem('pr-watch-token'), TOKEN]"), ["", token, token])
        page.js("location.reload(); 0")
        page.wait("document.readyState === 'complete' && document.querySelectorAll('.card').length > 0")
        self.assertEqual(page.js("location.search"), "")
        page.js("sessionStorage.clear(); location.href = '/'; 0")   # a new tab, a home-screen icon: the cookie
        page.wait("document.readyState === 'complete' && document.querySelectorAll('.card').length > 0 && !location.search")
        self.assertEqual(page.js("[sessionStorage.getItem('pr-watch-token'), history.length > 0]"), [token, True])
        code = page.js("fetch('/api/action' + Q, {method: 'POST', headers: {'Content-Type': 'application/json'}, "
                       "body: JSON.stringify({action: 'notify-on'})}).then(a => a.status)")
        self.assertEqual(code, 200, "a button pressed on the phone works (its Origin is its own)")
        self.assertEqual(page.errors(), [])


if __name__ == "__main__":
    unittest.main()
