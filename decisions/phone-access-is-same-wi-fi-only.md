---
name: phone-access-is-same-wi-fi-only
date: 2026-09-30
section: product
state: in force
---

# Phone access is Same Wi-Fi only.

While the switch is on, the dashboard also listens on the Mac's local network
address (never a VPN's, never every interface). It answers only devices of that network, and the token is still
needed. It stops by itself on another network than the one it was turned on in. The setup, updates, Undo last save,
the terminal and Settings keys that point elsewhere change only on the Mac. Plain http: the switch says it is fine at
home, not on public Wi-Fi.
Why: the Mac's tailnet is the company's VPN, the phone's another, so Tailscale could not reach it; the maintainer: "is
it possible to avoid all that and use local network access only?", then "undo tailscale integration".
