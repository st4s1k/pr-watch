---
name: network-check
description: "test the network by reaching GitHub with curl; networksetup says \"not associated\" even on working Wi-Fi"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 5274216c-05b4-4291-8da8-81c3cac2e2a7
  modified: 2026-10-21T08:10:20.657Z
---

To tell whether the Mac is online, run `curl -sS -m 8 -o /dev/null -w "%{http_code}" https://<the company GitHub host>/api/v3/` (any HTTP code = reachable). Never `networksetup -getairportnetwork en0`: on this macOS it prints "You are not associated with an AirPort network." even on working Wi-Fi.

**Why:** 2026-10-21 I told the maintainer for hours "Wi-Fi off, reconnect the hotspot" while they were home on Wi-Fi ("why do you need hotspot?"). The real outage 02:18–11:08 was GitHub not reachable, likely the VPN (utun5), not Wi-Fi.

**How to apply:** in the 10-minute checks and any "offline?" question, say "GitHub not reachable", not "no Wi-Fi"; don't assume where the maintainer is.
