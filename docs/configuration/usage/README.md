# Settings → Usage

How much of your Claude plan PR Watch uses. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/usage`.

![Settings, Usage](settings-usage.png)

### What the tab shows

With the read on, the tab shows PR Watch's share first: "about 6 % of your week on this Mac, 2 % of the window". Under it
come your plan's numbers as `/usage` shows them: the week's %, when it resets, the 5-hour window's % and when they were
read. Then one row per kind of session: its passes, its model and its share of the plan. Your own sessions are never
held. "Model per review" opens the model and effort per kind, to spend less.

A share is PR Watch's use on this Mac since the plan last reset, over what one % of your plan costs here. PR Watch
learns that cost from each reading of 10 % or more, and shows no share before it has one. A reading is kept for 5
minutes. When a read fails (Claude Code logged out, an answer that changed), the tab counts on from the last reading and
PR Watch's use since, for up to an hour. After that it says "Can't read your plan since 14:20" and why, and Errors gets
one line until a read works again.

With the read off, the tab shows only what PR Watch used in the last 7 days on this Mac: passes and units, per kind.

### Read my plan's usage from Anthropic

Reads the numbers `/usage` shows, with your Claude Code login on this Mac (its keychain entry, "Claude Code-credentials"),
from the address Claude Code itself calls. It is not a published address: an update of Claude Code may change it, and the
tab then says "the answer changed". Read only. The login is never stored, refreshed or sent anywhere else; only the
numbers and when they were read are kept on this Mac (`usage/plan.json`, `usage/perpoint.json`, `usage/failed.json` in
the state folder). Off on a new install: PR Watch asks first, in the setup's Options and here.

Key `usage.read`, default `false`.
