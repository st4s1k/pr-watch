# Open on your phone over the same Wi-Fi

The maintainer tried Tailscale: the Mac is in the company's headscale tailnet (the dev VPN), the phone in another
tailnet, so the phone could not reach it. Asked "is it possible to avoid all that and use local network access
only?", agreed ("yep") to Same Wi-Fi with these safeguards, then: "undo tailscale integration". So Same Wi-Fi
replaces Tailscale; the Tailscale code goes (the maintainer's serve rule was already removed by hand, 2026-09-30).

## What the user sees
- Settings → "Open on your phone": one switch (no choice of way). Why first in plain words; then smaller: "Plain http on your Wi-Fi: fine at home, not on public Wi-Fi. It stops
  by itself on another network."
- On: the address `http://<LAN IP>:<port>/?t=<token>` with Copy and the QR code (the shipped QR code), the network
  it listens on ("Wi-Fi 192.168.1.0/24"), and one line when macOS asks to allow incoming connections ("Allow it").
- States, one plain line each: no Wi-Fi or LAN address; paused because the Mac is on another network ("Listening
  again when you're back on the network where you turned it on"); the port taken.

## What it does
- A second listener on the Mac's LAN address (the default route's interface), same port as the dashboard when free,
  only while the switch is on; never 0.0.0.0 on every interface.
- Answers only clients in private ranges (10/8, 172.16/12, 192.168/16, 169.254/16, fc00::/7, fe80::/10); the token
  is still required; Host may be the LAN IP or `<name>.local`.
- Remembers the network it was turned on (the default gateway's IP and MAC); another network stops the listener,
  the same network again starts it. Checked on each cycle and on wake.
- Setup, update, uninstall, Settings save of risky keys and the terminal answer only 127.0.0.1.
- Config: `phone_access` (bool) now means Same Wi-Fi. Uninstall stops it.

## Remove Tailscale
- Out: the Tailscale parts of bin/phone.py (CLI lookup, status, serve on/off, repoint at start), the ts.net Host and
  Tailscale-User-Login rules in dashboard/server.py, their tests and the fake tailscale, the Tailscale words in
  Settings, README and docs/*.md, the server's docstring; DECISIONS' Tailscale rule replaced by the Same Wi-Fi one (why: the
  Mac's tailnet is the company's VPN, the phone's another; the maintainer: "undo tailscale integration").
- Kept: the QR code, the address with Copy, the local-only endpoints rule.
- An install updated from a Tailscale release that still has pr-watch's serve rule (serve status proxying to this
  dashboard's port): the update removes that one rule once (only that rule, never `serve reset`), and
  `phone_access` starts off after the update (the user turns Same Wi-Fi on knowingly). CHANGELOG says so.

## Tests
- No Tailscale left: grep finds no "tailscale" outside CHANGELOG and the one-time cleanup; the cleanup removes only
  a rule proxying to this port and runs once.
- Listener on/off with the switch; a public-range client refused (403); no token refused; local-only endpoints
  refused from the LAN address; a changed gateway stops it and the same one starts it again (injected network
  facts, no real interfaces needed); Settings lines per state.
- DECISIONS rule: "Phone access is Same Wi-Fi only" with the maintainer's words and the safeguards.
