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

### PR Watch may use, and Stop PR Watch when I'm at

A grid of four lists, a 5-hour window and a week each, greyed until the read is on. "PR Watch may use" is PR Watch's own
share: No limit, 5, 10, 20, 30 or 50 % of the window or of the week. The week's share is spread over the week with one
day's head start, so on Monday it is a little, and it reaches the whole share before the reset. The window's is a plain
cap. "Stop PR Watch when I'm at" counts everything: your sessions, the web and the phone. Off, 70, 80 or 90 %. Turning the
read on with no limit set picks a week share of 20 % and both stops at 90 %.

A pass of PR Watch's own starts only if it fits under each limit: its use so far, plus what the passes that run now still
cost, plus one average pass of its kind (the last 7 days). The stops hold in the week's last 12 hours; the shares do not.
Your own sessions are never held, and nothing is held before PR Watch has learned what a % costs here.

Keys `usage.window`, `usage.week`, `usage.stop_window`, `usage.stop_week`, default none.

### The resume row

Under the lists: "resume 18 % · gap [switch] 1 %". The switch picks the way the week's share holds. Off: a pass starts if one
more of its kind fits under the budget line. On: passes stop at the budget line and go on only once PR Watch's use is under
the resume line, the gap below the budget line, with no pass cost counted. The default gap is what the line climbs in about
8 hours. Keys `usage.resume`, default `false`, and `usage.gap`, default the budget's.

### A held pass

A queued review a limit holds stays in line. Its card says which limit and until when ("Waits: week budget · Tue 23:30"),
and Review now and Build it wait for it too. Auto-fix starts at the next check once the limit lifts. PR Watch notifies once
a day that it waits. The tab's head says it too.

A held pass offers two buttons. **Copy as prompt** copies the line that starts the review in a session of yours ("Use the
pr-review skill on web PR 77"). **Open in my session** opens your own Claude session on the PR, in your folder of the
repo, started with that line, so you can carry on yourself. The PR stays in the queue: stop it there if you do.
