---
name: phone-access-is-same-wi-fi-only
date: 2026-09-30
section: product
state: retired
---

# (Retired 2026-12-01) Phone access is Same Wi-Fi only.

While the switch is on, the dashboard also listens on the Mac's local network
address (never a VPN's, never every interface). It answers only devices of that network, and the token is still
needed. It stops by itself on another network than the one it was turned on in. The setup, updates, Undo last save,
the terminal and Settings keys that point elsewhere change only on the Mac. Plain http: the switch says it is fine at
home, not on public Wi-Fi.
Why: the Mac's tailnet is the company's VPN, the phone's another, so Tailscale could not reach it; the maintainer: "is
it possible to avoid all that and use local network access only?", then "undo tailscale integration".
Then (2026-11-23): no phone for now. Part 36b deleted the phone's page, so the address in Settings › Phone opened
nothing. Settings › Phone leaves the egui window and `prw serve` stops its phone listener. The keys (`phone_access`
and the rest) stay as they are, unread, so nothing is lost. The phone docs say the phone is set aside for later.
The phone gets a page again only on the maintainer's word. The later item "The phone gets a page again" holds the
old behaviour as its reference. That is the deleted `dashboard/` at commit 08de67952 and this entry. This entry stays in force
for then. Only the listener and the section are off meanwhile. Why: the maintainer, 2026-11-23, from the live try of
the egui window, "no phone for now, move it into later".
Retired 2026-12-01: the server and its phone listener go away ("There is no server"). A phone app, if it comes, gets a
separate server that reads the same SQLite.
