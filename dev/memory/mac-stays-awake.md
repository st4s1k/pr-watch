---
name: mac-stays-awake
description: the Mac sleeps on lid close despite Amphetamine; since 2026-10-22 pmset disablesleep 1 on the charger keeps the runners going
metadata:
  type: project
---

Amphetamine's "no sleep when the display is closed" never held: pmset's log shows 'Clamshell Sleep' on every lid close (2026-10-18 to 10-22, AC and battery), then a DarkWake every 15-40 min. On 2026-10-22 03:07-10:30 the company VPN (GlobalProtect) did not reconnect in those wakes, GitHub looked unreachable and all runners paused for 7 hours.

**Why:** the maintainer closes the lid at night and while driving; the runners need GitHub through the VPN.

**How to apply:** since 2026-10-22 the maintainer ran `sudo pmset -c disablesleep 1` (no sleep on the charger, lid closed or not; `0` undoes). On battery it still sleeps; the maintainer keeps Amphetamine for battery and does not want -a (2026-10-22: "charger only, amphetamine for battery"), though the log shows Amphetamine did not stop clamshell sleep on battery either. When GitHub goes red overnight, check `pmset -g log | grep Clamshell` and `pmset -g | grep SleepDisabled` first. See [[network-check]].
