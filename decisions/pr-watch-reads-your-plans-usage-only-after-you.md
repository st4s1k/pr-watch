---
name: pr-watch-reads-your-plans-usage-only-after-you
date: 2026-10-19
section: how-we-build
state: in force
---

# PR Watch reads your plan's usage only after you turn the read on (2026-10-19).

The maintainer, 2026-10-13: "I want
a usage tab, with gate and stuff, useful, to control own usage, especially on lower subscriptions". Settings › Usage
(`bin/planusage/`) has the switch "Read my plan's usage from Anthropic" (`usage.read`), off on a new install. The
setup's Options and the tab ask in one plain line before the first read. The line says what is read and that it is
read only. It says nothing is sent anywhere else, and that only the numbers are kept on this Mac. Only then does
`bin/core/planread.py` read the keychain entry "Claude Code-credentials" and call
`https://api.anthropic.com/api/oauth/usage` (the address Claude Code itself calls). It is not published, so a changed
answer is a failed read, never a crash. The token stays in a local of that function. It is never written, never
refreshed. A reading is kept 5 minutes in `<state_dir>/usage/plan.json` (the numbers and when, nothing else). A failed
read is not tried again for 5 minutes (`usage/failed.json` keeps since when and why). A failed read (not logged in,
401, 429, a changed answer, no network) counts the last reading plus PR Watch's units since. It does so for up to an
hour, marked estimated. After that the tab says "Can't read your plan since 14:20: <why>" and one record goes to
Errors until a read works. PR Watch's share is its sessions' units (each reply once, `core/sessionfile.py`) since the
plan's last reset. It is counted over the units one % costs on this Mac, learned from every reading of 10 % or more
(`usage/perpoint.json`). With the read off, the tab shows PR Watch's passes and units of the last 7 days only. The
switch's help is one sentence, so its consent line is never behind More. The page grows about 3.7 KB (the component,
the tour's stop): `dashboard_bytes` raised.

Then (2026-12-02, topic usage-429): a 429 is a wait, not a fault. The app asks again after the time Retry-After gives,
never sooner than 5 minutes. From the first 429 the card says the server is busy and shows the estimate with its age.
Errors gets a record only after 2 hours of 429 with no reading. Other failures keep the hour. Why: the server answered
429 from 07:54 while the dev tools' read worked; a busy server is nothing the maintainer can fix. The maintainer,
2026-12-02: 6 hours was "a very long time", then "ok" to 2 hours.

Then (2026-12-10): the app Usage pane shows only the active provider's meters, limits and controls. When Claude Code is not in use, Claude plan reads, charts, Sonnet/Opus ratios and pause limits stay hidden. When Antigravity is not in use, Antigravity meters stay hidden. Why: the maintainer asked to show only data for the source in use everywhere.
