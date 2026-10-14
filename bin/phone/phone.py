"""Open the dashboard from your phone on the same Wi-Fi (config "phone_access"): the network and the second listener.

While the switch is on, the dashboard listens a second time: on this Mac's address in its local network (the Wi-Fi
or Ethernet one, never a VPN's and never every interface at once), at the dashboard's port. It answers only devices
of that network (private addresses of its own range), and the token is still needed. The network it was turned on
in is remembered (its router's address and hardware address) in <state_dir>/phone.json: on another network the
listener stops, back on that one it starts again.

PR_WATCH_NETWORK: a JSON file that stands for this Mac's network (the tests): {"ip", "cidr", "interface", "kind",
"gateway", "gateway_mac", "local_name", "firewall"}; {} or no "ip": no network. PR_WATCH_PHONE_CLIENTS: one more
range let in (the tests' browser, which reaches only ::1).
"""
from __future__ import annotations

import ipaddress
import json
import os
import re
import socket
import socketserver
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Callable, Dict, Optional, Set, Tuple, Type

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.files import write_json  # noqa: E402

RECORD = "phone.json"
PRIVATE = [ipaddress.ip_network(net) for net in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16",
                                                 "fc00::/7", "fe80::/10")]
TUNNELS = ("utun", "ipsec", "ppp", "lo", "gif", "stf", "awdl", "llw", "anpi")   # a VPN, or a link of the Mac's own


def command(*args, timeout=5):
    try:
        return subprocess.run(args, capture_output=True, text=True, timeout=timeout, stdin=subprocess.DEVNULL).stdout
    except (OSError, subprocess.SubprocessError):
        return ""


def plain(address: Any) -> str:
    """An address without its brackets or zone (fe80::1%en0), lower case."""
    return str(address or "").strip().strip("[]").split("%")[0].lower()


def hardware_kind(interface):
    """"Wi-Fi", "Ethernet", ... as macOS names the interface's hardware port."""
    port = ""
    for line in command("networksetup", "-listallhardwareports").splitlines():
        if line.startswith("Hardware Port:"):
            port = line.split(":", 1)[1].strip()
        elif line.strip() == f"Device: {interface}":
            return port
    return ""


def local_network():
    """This Mac's local network: the first default route through a real interface (while a VPN is on, its route
    comes first, and is skipped). {ip, cidr, interface, kind, gateway, gateway_mac, local_name, firewall}; {} when
    there is none."""
    given = os.environ.get("PR_WATCH_NETWORK")
    if given:
        try:
            with open(given) as source:
                found = json.load(source)
            return found if isinstance(found, dict) and found.get("ip") else {}
        except (OSError, ValueError):
            return {}
    for line in command("netstat", "-rn", "-f", "inet").splitlines():
        parts = line.split()
        if len(parts) < 4 or parts[0] != "default" or not re.match(r"^\d+\.\d+\.\d+\.\d+$", parts[1]):
            continue
        interface = parts[3]
        if interface.startswith(TUNNELS):
            continue
        ip = command("ipconfig", "getifaddr", interface).strip()
        if not ip:
            continue
        mask = command("ipconfig", "getoption", interface, "subnet_mask").strip()
        try:
            cidr = str(ipaddress.ip_interface(f"{ip}/{mask or '255.255.255.0'}").network)
        except ValueError:
            continue
        arp = re.search(r" at ([0-9a-f:]+) ", command("arp", "-n", parts[1]))
        name = command("scutil", "--get", "LocalHostName").strip().lower()
        return {"ip": ip, "cidr": cidr, "interface": interface, "kind": hardware_kind(interface),
                "gateway": parts[1], "gateway_mac": arp.group(1) if arp else "",
                "local_name": f"{name}.local" if name else "",
                "firewall": "enabled" in command("/usr/libexec/ApplicationFirewall/socketfilterfw",
                                                 "--getglobalstate").lower()}
    return {}


def place(network):
    """What tells one network from another: its router's address and hardware address."""
    return {"gateway": network.get("gateway") or "", "gateway_mac": (network.get("gateway_mac") or "").lower()}


def same_place(one, other):
    """The same network: the same router address, and the same hardware address when both are known (arp may not
    have the router's yet)."""
    one, other = place(one), place(other)
    return one["gateway"] == other["gateway"] and (
        not one["gateway_mac"] or not other["gateway_mac"] or one["gateway_mac"] == other["gateway_mac"])


def label(network):
    return f"{network.get('kind') or network.get('interface') or 'network'} {network.get('cidr') or ''}".strip()


def recorded(state_dir):
    """The network phone access was turned on in ({gateway, gateway_mac, label}), or None."""
    try:
        with open(os.path.join(state_dir, RECORD)) as source:
            record = json.load(source)
        return record.get("network") if isinstance(record, dict) and isinstance(record.get("network"), dict) else None
    except (OSError, ValueError):
        return None


def remember(state_dir, network):
    write_json(os.path.join(state_dir, RECORD), {"network": dict(place(network), label=label(network))})


def forget(state_dir: str) -> None:
    try:
        os.remove(os.path.join(state_dir, RECORD))
    except OSError:
        pass


def allowed_client(address: Any, cidr: Optional[str] = None) -> bool:
    """A device of this network: a private address, and in the network's own range when it is known (a VPN peer
    with another private range is refused)."""
    try:
        ip = ipaddress.ip_address(plain(address))
    except ValueError:
        return False
    mapped = getattr(ip, "ipv4_mapped", None)          # IPv4 as an IPv6 socket shows it
    if mapped:
        ip = mapped
    extra = os.environ.get("PR_WATCH_PHONE_CLIENTS")
    if extra and ip.version == ipaddress.ip_network(extra).version and ip in ipaddress.ip_network(extra):
        return True
    if not any(ip in net for net in PRIVATE if net.version == ip.version):
        return False
    try:
        return not cidr or ip.is_link_local or ip in ipaddress.ip_network(cidr, strict=False)
    except (ValueError, TypeError):
        return False


def url(ip, port, token):
    host = f"[{ip.replace('%', '%25')}]" if ":" in ip else ip
    return f"http://{host}:{port}/?t={token}"


def bind_address(ip: str, port: int) -> Tuple[int, Any]:
    """(family, address) for a server socket on ip (an IPv6 link-local one with its zone)."""
    if ":" not in ip:
        return socket.AF_INET, (ip, port)
    address, _, zone = ip.partition("%")
    return socket.AF_INET6, (address, port, 0, socket.if_nametoindex(zone) if zone else 0)


class PhoneServer(ThreadingHTTPServer):
    """The listener's server on the local network's address, serving the dashboard's `handler`: its requests come
    from the phone (the handler asks `lan`)."""
    lan = True
    phone_address: Tuple[str, int] = ("", 0)            # the address it was made for (Listener.reconcile)

    def __init__(self, ip: str, port: int, handler: Type[BaseHTTPRequestHandler]) -> None:
        self.address_family, address = bind_address(ip, port)
        super().__init__(address, handler)

    def server_bind(self) -> None:                       # no name lookup of the address (a slow DNS would hold it)
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = str(self.server_address[0]), self.server_address[1]


class Listener:
    """The second listener, on the local network's address. make(ip, port) builds its server (a PhoneServer with the
    dashboard's handler); reconcile() follows the switch and the network, on each turn and after a wake."""

    def __init__(self, make: Callable[[str, int], PhoneServer]) -> None:
        self.make, self.lock = make, threading.Lock()
        self.server: Optional[PhoneServer] = None
        self.status, self.network, self.port = "off", {}, 0

    def hosts(self) -> Set[str]:
        """The Host names the phone may use: the address and <name>.local."""
        network = self.network
        return {name for name in (plain(network.get("ip")), (network.get("local_name") or "").lower()) if name}

    def cidr(self) -> Optional[str]:
        return self.network.get("cidr")

    def reconcile(self, on: bool, state_dir: str, port: int) -> str:
        """Starts, keeps, moves or stops the listener. Returns its status: off, listening, no-network,
        other-network or port-taken."""
        with self.lock:
            network = local_network() if on else {}
            wanted = recorded(state_dir) if on else None
            if on and network and not wanted:              # on with no network remembered (the state folder moved)
                remember(state_dir, network)
            status = "off" if not on else "no-network" if not network else \
                "other-network" if wanted and not same_place(wanted, network) else "listening"
            ip = network.get("ip") if status == "listening" else None
            if self.server and (not ip or self.server.phone_address != (ip, port)):
                self.close()
            self.network, self.port = network, port
            if ip and not self.server:
                try:
                    self.server = self.make(ip, port)
                    self.server.phone_address = (ip, port)
                    threading.Thread(target=self.server.serve_forever, daemon=True).start()
                except OSError:
                    self.server, status = None, "port-taken"
            self.status = status
            return status

    def close(self) -> None:
        server, self.server = self.server, None
        if server:
            server.shutdown()
            server.server_close()

    def stop(self) -> None:
        with self.lock:
            self.close()
            self.status = "off"


def state(on: bool, listener: Listener, token: str) -> Dict[str, Any]:
    """What Settings shows: {on, status, url, network, lines [{text, level}]}."""
    network, status = listener.network, listener.status if on else "off"
    answer = {"on": on, "status": status, "url": "", "network": label(network) if network else "", "lines": []}
    say = lambda text, level="warn": answer["lines"].append({"text": text, "level": level})
    if status == "listening":
        answer["url"] = url(network["ip"], listener.port, token)
        say(f"Listening on {answer['network']}.", "info")
        if network.get("firewall"):
            say("If macOS asks whether Python may accept incoming connections: Allow it.", "info")
    elif status == "no-network":
        say("This Mac has no Wi-Fi or network address right now: listening again once it has one.")
    elif status == "other-network":
        say("Paused: this Mac is on another network. Listening again when you're back on the network where you "
            "turned it on (or switch off and on to use this one).")
    elif status == "port-taken":
        say(f"Port {listener.port} on {plain(network.get('ip'))} is used by another app: close it; pr-watch tries "
            "again every few seconds.", "bad")
    return answer

