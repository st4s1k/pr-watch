"""The network's pieces on their own (phone.py): who is a device of this network, and which network is this Mac's.
Seconds."""
import os
import sys
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from phone import phone  # noqa: E402


class Network(unittest.TestCase):

    def test_only_devices_of_the_local_network(self):
        allowed = lambda address: phone.allowed_client(address, "192.168.1.0/24")   # noqa: E731
        self.assertTrue(allowed("192.168.1.20"))
        self.assertTrue(allowed("::ffff:192.168.1.20"), "IPv4 as the IPv6 socket shows it")
        self.assertFalse(allowed("10.8.0.2"), "a VPN peer: private, but another range")
        self.assertFalse(allowed("8.8.8.8"))
        self.assertFalse(allowed("::ffff:8.8.8.8"))
        self.assertFalse(allowed("127.0.0.1"))
        self.assertFalse(allowed("not an address"))
        self.assertTrue(phone.allowed_client("fe80::1%en0", "192.168.1.0/24"), "link-local: this link only")

    def test_the_vpn_route_is_skipped(self):
        answers = {
            ("netstat", "-rn", "-f", "inet"): "Destination Gateway Flags Netif\n"
                                              "default 10.129.80.94 UGScg utun5\n"
                                              "default 192.168.0.1 UGScIg en0\n",
            ("ipconfig", "getifaddr", "en0"): "192.168.0.243\n",
            ("ipconfig", "getoption", "en0", "subnet_mask"): "255.255.255.0\n",
            ("arp", "-n", "192.168.0.1"): "? (192.168.0.1) at 60:a4:b7:0:0:1 on en0 ifscope [ethernet]\n",
            ("scutil", "--get", "LocalHostName"): "Test-Mac\n",
            ("networksetup", "-listallhardwareports"): "Hardware Port: Wi-Fi\nDevice: en0\n",
        }
        with mock.patch.dict(os.environ), mock.patch.object(phone, "command",
                                                            lambda *args, timeout=5: answers.get(args, "")):
            os.environ.pop("PR_WATCH_NETWORK", None)
            found = phone.local_network()
        self.assertEqual(found, {"ip": "192.168.0.243", "cidr": "192.168.0.0/24", "interface": "en0", "kind": "Wi-Fi",
                                 "gateway": "192.168.0.1", "gateway_mac": "60:a4:b7:0:0:1",
                                 "local_name": "test-mac.local", "firewall": False})

    def test_a_router_whose_hardware_address_is_not_known_yet_is_the_same_network(self):
        home = {"gateway": "192.168.1.1", "gateway_mac": "aa:bb:cc:dd:ee:01"}
        self.assertTrue(phone.same_place(home, dict(home, gateway_mac="")))
        self.assertFalse(phone.same_place(home, dict(home, gateway_mac="aa:bb:cc:dd:ee:02")))
        self.assertFalse(phone.same_place(home, dict(home, gateway="10.0.0.1", gateway_mac="")))


if __name__ == "__main__":
    unittest.main()
