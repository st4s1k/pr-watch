"""Open on your phone as the dashboard runs it (access.py), on the test kit: Settings' switch and answer through the
routes point, the listener on the network's address with the dashboard's own handler, its stop, and the one-time
cleanup of the rule an older release left in the old VPN. The network is the test's (PR_WATCH_NETWORK): 127.0.0.1
stands for the Mac's Wi-Fi address. What it takes of the dashboard is a Top of the test's. Seconds: no install, no
dashboard, no Chrome."""
import json
import os
import socket
import sys
import unittest
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from phone import access as access_module, api  # noqa: E402

LAN = {"ip": "127.0.0.1", "cidr": "127.0.0.0/8", "interface": "lo0", "kind": "Wi-Fi", "gateway": "192.168.1.1",
       "gateway_mac": "aa:bb:cc:dd:ee:01", "local_name": "test-mac.local", "firewall": False}


class Hello(BaseHTTPRequestHandler):
    """The dashboard's handler, as the listener serves it."""

    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"the dashboard")

    def log_message(self, *args):
        pass


def free_port():
    probe = socket.socket()
    probe.bind(("127.0.0.1", 0))
    try:
        return probe.getsockname()[1]
    finally:
        probe.close()


class Dashboard:
    """The dashboard as the phone takes it (top.py): config.json in `raw`, each save in `saved` (what, by whom)."""

    def __init__(self, raw=None, exists=True):
        self.raw, self.exists, self.saved, self.port = dict(raw or {}), exists, [], free_port()

    def save(self, raw, by=None):
        self.raw = dict(raw)
        self.saved.append((dict(raw), by))

    def top(self, read_raw=None):
        return api.Top(settings=lambda: self.raw, port=lambda: self.port, token=lambda: "tok", handler=lambda: Hello,
                       config_exists=lambda: self.exists, read_raw=read_raw or (lambda: dict(self.raw)),
                       save_config=self.save, dry_run=False)


class Phone(unittest.TestCase):

    def setUp(self):
        self.kit = Kit()
        self.addCleanup(self.kit.close)
        self.logs = []                                 # (the log's name, its line): the kit's own keeps only the line
        self.kit.log = lambda state_dir, line, name="actions.log": self.logs.append((name, line))
        self.network(LAN)
        self.record = os.path.join(self.kit.state_dir, "phone.json")

    def network(self, facts):
        path = os.path.join(self.kit.folder, "network.json")
        with open(path, "w") as out:
            json.dump(facts, out)
        patched = mock.patch.dict(os.environ, {"PR_WATCH_NETWORK": path})
        patched.start()
        self.addCleanup(patched.stop)

    def plug(self, dashboard, read_raw=None):
        access = api.register(self.kit, dashboard.top(read_raw))
        self.addCleanup(access.stop)
        routes = self.kit.routes()
        return access, lambda body: routes["POST", "/api/phone"](body, self.kit.state_dir), \
            lambda: routes["GET", "/api/phone"]({}, self.kit.state_dir)

    def answers(self, port):
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=5) as answer:
                return answer.read().decode()
        except (urllib.error.URLError, OSError):
            return None

    def test_on_listens_on_the_network_with_the_dashboard_s_handler_and_remembers_the_network(self):
        dashboard = Dashboard()
        _, post, get = self.plug(dashboard)
        code, said = post({"on": True})
        self.assertEqual((code, said["ok"], said["message"]), (200, True, "listening on Wi-Fi 127.0.0.0/8"))
        self.assertEqual(dashboard.saved, [({"phone_access": True}, "dashboard: Phone switch")])
        self.assertEqual(self.logs, [("settings.log", "phone access on: Wi-Fi 127.0.0.0/8")])
        self.assertEqual(self.answers(dashboard.port), "the dashboard")
        with open(self.record) as source:
            self.assertEqual(json.load(source), {"network": {"gateway": "192.168.1.1",
                                                             "gateway_mac": "aa:bb:cc:dd:ee:01",
                                                             "label": "Wi-Fi 127.0.0.0/8"}})
        code, said = get()
        self.assertEqual((code, said["on"], said["status"], said["url"], said["network"]),
                         (200, True, "listening", f"http://127.0.0.1:{dashboard.port}/?t=tok", "Wi-Fi 127.0.0.0/8"))
        self.assertTrue(said["qr"].startswith("<svg"), "the address as a code to scan")

    def test_off_stops_listening_and_forgets_the_network(self):
        dashboard = Dashboard()
        _, post, get = self.plug(dashboard)
        post({"on": True})
        code, said = post({"on": False})
        self.assertEqual((code, said["ok"], said["message"]), (200, True, "off"))
        self.assertEqual(dashboard.saved[-1], ({"phone_access": False}, "dashboard: Phone switch"))
        self.assertIsNone(self.answers(dashboard.port))
        self.assertFalse(os.path.exists(self.record))
        self.assertEqual(get(), (200, {"on": False, "status": "off", "url": "", "network": "", "lines": [],
                                       "qr": ""}))

    def test_a_wrong_body_no_config_yet_or_no_network_is_refused(self):
        dashboard = Dashboard(exists=False)
        _, post, _ = self.plug(dashboard)
        self.assertEqual(post({"on": "yes"}), (400, {"ok": False, "message": "send {\"on\": true} or {\"on\": false}"}))
        self.assertEqual(post({"on": True}), (400, {"ok": False, "message": "no config.json yet: run the setup first"}))
        dashboard.exists = True
        self.network({})
        code, said = post({"on": True})
        self.assertEqual((code, said["message"], said["phone"]["status"]),
                         (400, "this Mac has no Wi-Fi or network address right now: connect, then switch on", "off"))
        self.assertEqual(dashboard.saved, [])

    def test_a_switch_that_fails_is_answered_and_reported(self):
        def broken():
            raise OSError("disk full")
        _, post, _ = self.plug(Dashboard(), read_raw=broken)
        self.assertEqual(post({"on": True}), (400, {"ok": False, "message": "not switched: disk full"}))
        (kind, args, fields), = self.kit.reported
        self.assertEqual((kind, args[:3], fields),
                         ("report", ("phone access", "error", "Open on your phone failed: disk full"),
                          {"state_dir": self.kit.state_dir}))

    def test_a_dashboard_that_stops_takes_its_listener_along(self):
        dashboard = Dashboard()
        access, post, _ = self.plug(dashboard)
        post({"on": True})
        access.stop()
        self.assertIsNone(self.answers(dashboard.port))
        self.assertEqual(access.follow(self.kit.state_dir), "off", "the switch still on: it stays off")

    def test_the_loop_follows_the_state_folder_as_it_is_at_each_turn(self):
        """Settings' State folder changes it while the dashboard runs: the network remembered in the old one (another
        router) no longer holds the listener back."""
        with open(self.record, "w") as out:
            json.dump({"network": {"gateway": "10.0.0.1", "gateway_mac": "", "label": "Wi-Fi 10.0.0.0/24"}}, out)
        moved = os.path.join(self.kit.folder, "moved")
        os.mkdir(moved)
        dashboard = Dashboard({"phone_access": True})
        access, _, _ = self.plug(dashboard)
        folders = iter((self.kit.state_dir, self.kit.state_dir, moved))   # the start, then a turn in each

        class Stop(Exception):
            pass
        with mock.patch.object(access_module.time, "sleep", side_effect=[None, Stop()]), self.assertRaises(Stop):
            access.loop(lambda: next(folders))
        self.assertEqual((access.listener.status, self.answers(dashboard.port)), ("listening", "the dashboard"))
        self.assertTrue(os.path.exists(os.path.join(moved, "phone.json")), "this network, remembered in the new one")
        self.assertEqual(self.kit.reported, [])

    def test_the_old_rule_goes_once_at_start_and_phone_access_starts_off(self):
        with open(self.record, "w") as out:
            json.dump({"scheme": "https", "port": 1}, out)
        dashboard = Dashboard({"phone_access": True})
        access, _, _ = self.plug(dashboard)
        with mock.patch.dict(os.environ, {"PR_WATCH_TAILSCALE": os.path.join(self.kit.folder, "not-installed")}):
            access.once(self.kit.state_dir)
            access.once(self.kit.state_dir)
        self.assertEqual(self.logs, [("settings.log", "phone access: Tailscale is not installed: nothing to remove"),
                                     ("settings.log", "phone access off: it now works over the same Wi-Fi; switch it "
                                                      "on again in Settings")])
        self.assertEqual(dashboard.saved, [({"phone_access": False}, "update: the old phone setting cleaned up")])
        self.assertFalse(os.path.exists(self.record))


if __name__ == "__main__":
    unittest.main()
