"""Open on your phone, as the dashboard runs it: the listener following the switch and the network (a look every
EVERY seconds while on, so also within a turn of a wake), its stop with the dashboard, Settings' answer and switch,
and the one-time cleanup at start after an update from the release before Same Wi-Fi (phone_legacy.py). What it
takes of the dashboard comes in as a Top (top.py)."""
from __future__ import annotations

import os
import sys
import threading
import time
import traceback
from typing import TYPE_CHECKING, Any, Callable, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.log import SETTINGS_LOG  # noqa: E402
from phone import phone, phone_legacy, qr  # noqa: E402
from phone.top import Top  # noqa: E402

if TYPE_CHECKING:
    from core.host import Host

EVERY = float(os.environ.get("PR_WATCH_PHONE_EVERY") or 15)   # the network looked at this often while on
SOURCE = "phone access"                                # its records in the Errors panel, its lines in settings.log


class Access:
    """The dashboard's phone access: `listener` (who may come in asks it), follow, loop, stop, answer, switch."""

    def __init__(self, host: Host, top: Top) -> None:
        self.host, self.top = host, top
        self.listener = phone.Listener(lambda ip, port: phone.PhoneServer(ip, port, top.handler()))
        self.stopped = threading.Event()               # the dashboard is stopping: the listener stays off

    def on(self) -> bool:
        return bool(self.top.settings().get("phone_access"))

    def said(self, state_dir: str, line: str) -> None:
        """One line in settings.log, for the Activity panel."""
        self.host.log(state_dir, line, SETTINGS_LOG)

    def follow(self, state_dir: str) -> str:
        """The listener follows the switch and the network. Returns its status."""
        port = self.top.port()
        return self.listener.reconcile(self.on() and port is not None and not self.stopped.is_set(), state_dir,
                                       port or 0)

    def stop(self) -> None:
        self.stopped.set()
        self.listener.stop()

    def loop(self, state_dir: Callable[[], str], turn: float = EVERY) -> None:
        """The one-time cleanup, then a look at the network every turn while phone access is on. state_dir() is the
        state folder as it is at each turn: Settings may move it while the dashboard runs."""
        if self.top.config_exists() and not self.top.dry_run:
            self.once(state_dir())
        while True:
            try:
                if self.on() or self.listener.server:
                    self.follow(state_dir())
            except Exception as failure:
                self.host.report(SOURCE, "error", f"Open on your phone: the network could not be read: {failure}",
                                 traceback.format_exc(), state_dir=state_dir())
            time.sleep(turn)

    def answer(self) -> Dict[str, Any]:
        """What Settings shows (phone.state), and the address as a QR code to scan."""
        answer = phone.state(self.on(), self.listener, self.top.token())
        try:
            answer["qr"] = qr.svg(answer["url"]) if answer["url"] else ""
        except ValueError:                             # too long for the code: the address alone
            answer["qr"] = ""
        return answer

    def switch(self, request: Dict[str, Any], state_dir: str) -> Dict[str, Any]:
        """Settings' switch: the listener on or off, the network it is turned on in, and phone_access in config.json.
        Returns {ok, message, phone}."""
        on = request.get("on")
        if not isinstance(on, bool):
            return {"ok": False, "message": "send {\"on\": true} or {\"on\": false}"}
        if not self.top.config_exists():
            return {"ok": False, "message": "no config.json yet: run the setup first"}
        if self.top.dry_run:
            return {"ok": True, "message": f"would {'start' if on else 'stop'} listening on the local network (dry "
                                           "run)", "phone": self.answer()}
        network = phone.local_network() if on else {}
        if on and not network:
            return {"ok": False, "message": "this Mac has no Wi-Fi or network address right now: connect, then switch "
                                            "on", "phone": self.answer()}
        raw = self.top.read_raw()
        if on:
            phone.remember(state_dir, network)
        if bool(raw.get("phone_access")) != on:
            raw["phone_access"] = on
            self.top.save_config(raw, by="dashboard: Phone switch")
            self.said(state_dir, f"phone access {'on' if on else 'off'}" + (f": {phone.label(network)}" if on else ""))
        if not on:
            phone.forget(state_dir)
        status = self.follow(state_dir)
        message = {"off": "off", "listening": f"listening on {phone.label(network)}",
                   "port-taken": f"on, but port {self.top.port()} is used by another app"}.get(status, status)
        return {"ok": True, "message": message, "phone": self.answer()}

    def once(self, state_dir: str) -> None:
        """At start: the one-time cleanup after an update from the release before Same Wi-Fi (phone_legacy)."""
        try:
            raw = self.top.read_raw()
            done, turn_off = phone_legacy.clean_up(state_dir, self.top.port() or 0, raw)
            if done:
                self.said(state_dir, f"phone access: {done}")
            if turn_off:
                raw["phone_access"] = False
                self.top.save_config(raw, by="update: the old phone setting cleaned up")
                self.said(state_dir, "phone access off: it now works over the same Wi-Fi; switch it on again in "
                                     "Settings")
        except Exception as failure:
            self.host.report(SOURCE, "warning", f"Open on your phone: the old setting was not cleaned up: {failure}",
                             traceback.format_exc(), state_dir=state_dir)
