# Settings → Usage

How much of your Claude plan PR Watch uses. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/usage`.

![Settings, Usage](settings-usage.png)

### What the tab shows

The tab opens with the box **Read my plan's usage**, and the numbers sit under it.

With the read on, the tab shows PR Watch's share first: "about 6 % of your week on this Mac, 2 % of the window". A span
with a limit set leaves its share out there, since the limits' line says it. Under it
come your plan's numbers as `/usage` shows them, led by the plan's name (read from Claude Code's login): the week's %,
when it resets, the 5-hour window's % and when they were read. A plan with no 5-hour limit, such as Ultra, has no window
in its answer: the tab shows no window, and no 5-hour limit holds anything. Then one row per kind of session: its passes, its model and its share of the plan. Your own sessions are never
held. "Model per review ›" on the line under the table opens the model and effort per kind, to spend less.

A share is PR Watch's use on this Mac since the plan last reset, over what one % of your plan costs here. PR Watch
learns that cost from each reading of 10 % or more, and shows no share before it has one. A reading is kept for 5
minutes. When a read fails (Claude Code logged out, an answer that changed), the tab counts on from the last reading and
PR Watch's use since, for up to an hour. After that it says "Can't read your plan since 14:20" and why, and Errors gets
one line until a read works again.

With the read off, the tab shows two lines: what PR Watch used this week on this Mac, with one total, and **Turn on the read**. No per-kind rows.

When Antigravity is signed in, the tab also shows each Antigravity quota pool (`agy usage --json`) and weekly Antigravity M units when non-zero. When **Switch to the other provider when usage runs out** is on in **Settings › AI provider**, sessions fall back to the other signed-in provider when one reaches its limit.

### Read my plan's usage

Reads the numbers `/usage` shows, with your Claude Code login on this Mac (its keychain entry, "Claude Code-credentials"),
from the address Claude Code itself calls. It is not a published address: an update of Claude Code may change it, and the
tab then says "the answer changed". Read only. The login is never stored, refreshed or sent anywhere else; only the
numbers and when they were read are kept on this Mac (as notes in `pr-watch.db`: `usage-plan`, `usage-per-point`). Off on a new install: PR Watch asks first, in the setup's Options and here.

Key `usage.read`, default `false`.

### PR Watch may use, and Stop PR Watch when I'm at

A grid of four lists, a 5-hour window and a week each. While the read is off, the grid and the figures above it are
greyed and take no click. The line that says how to turn the read on stays bright. "PR Watch may use" is PR Watch's own
share: No limit, 5, 10, 20, 30 or 50 % of the window or of the week. The week's share is spread over the week with one
day's head start, so on Monday it is a little, and it reaches the whole share before the reset. The window's is a plain
cap. "Stop PR Watch when I'm at" counts everything: your sessions, the web and the phone. Off, 70, 80 or 90 %. Turning the
read on with no limit set picks a week share of 20 % and both stops at 90 %. The lists show these limits as soon as you
tick the box, before Save. On a plan with no 5-hour limit the window lists do nothing.

A pass of PR Watch's own starts only if it fits under each limit: its use so far, plus what the passes that run now still
cost, plus one average pass of its kind (the last 7 days). The stops hold in the week's last 12 hours; the shares do not.
Your own sessions are never held, and nothing is held before PR Watch has learned what a % costs here.

Keys `usage.window`, `usage.week`, `usage.stop_window`, `usage.stop_week`, default none.

### Resume and its gap

Under **Advanced**, a **Resume** box and a **Gap** field. Resume picks the way the week's share holds. Off: a pass starts
if one more of its kind fits under the budget line. On: passes stop at the budget line. They go on only once PR Watch's
use is the gap under that line, with no pass cost counted. The gap is in % of your week. The default gap is what the
budget line climbs in about 8 hours. Keys `usage.resume`, default `false`, and `usage.gap`, default the budget's. The gap
is greyed while Resume is off.

### The chart

With a week budget set and a pace to read, the tab draws PR Watch's use of the week, under the rows of kinds. Each check
keeps one point of it every 15 minutes, and the chart waits for two. A dropdown picks **Week** or **Day**
(this Mac's midnight to midnight). The dashed amber line is the budget, with "budget" on it; with Resume on, a
dashed green line under it is the go-on line. The green line is PR Watch's use so far, with a dot
and "now 6 %". The dotted line goes on from now at PR Watch's usual pace, the median of its 15-minute steps with use: it
climbs to the budget line, waits for the go-on line, and climbs again, with a ring where passes pause and go on. The
red dashed line is where it reaches the whole budget, with its time on top: "runs out · at its usual pace, 0.3 % an hour:
passes run about 3 h, then wait about 8 h". A thin grey dashed line goes from now across to where the budget line catches
up with the use, if PR Watch uses nothing more; it is left out after the run-out. Times that would touch go on two
rows. The Day view says the next turn ("At its usual pace: passes pause about 05:00, wait about 8 h, go on about Wed
13:20") and, with Resume off, whether the next pass fits ("next pass fits · about 0.2 % · 12 min · under the budget
line").

### A held pass

A queued review a limit holds stays in the queue. Its card says which limit and until when ("Waits: week budget · Tue 23:30"),
and Review now and Build it wait for it too. Auto-fix starts at the next check once the limit lifts. PR Watch notifies once
a day that it waits. The tab's head says it too.

A held pass offers two buttons. **Copy as prompt** copies the prompt that starts the review in a session of yours ("Use the
pr-review skill on web PR 77"). **Open in my session** opens your own Claude session on the PR, in your folder of the
repo, started with that prompt, so you can carry on yourself. The PR stays in the queue: stop it there if you do.

### In the new window

**View › Show Usage** in `prw window` opens a Usage tab. It shows what the tab above shows, drawn from `prw serve` (`/api/usage`). It reads when it comes on screen and on **Refresh Usage**, the round arrow. A read that failed says why in amber and keeps the last answer. If `prw` could not work the answer out, the tab says so in red and draws no controls.

- **Read my plan's usage** is a switch. The lines `prw` words stand under **Your plan's usage**: PR Watch's share first, then the plan's numbers, its use against its limits and what holds a pass now. A plan that cannot be read says why in amber. The table has a row for each kind of session: its passes and its share.
- The chart is drawn as the page draws it, under a legend, with a **Chart view** list for **Week** or **Day**. The pointer on it shows a line and the % it is at. A chart view you pick lasts until the window closes.
- **PR Watch may use** and **Stop PR Watch when I'm at** are four lists, the 5-hour window and the week each. They offer what `prw` says they may take. **Resume** is a switch with its **Gap** beside it, in % of your week. While **Read my plan's usage** is off, the lists and the gap are greyed. While **Resume** is off, the gap is.
- A pick saves at once, with no Save button, and the list shows the pick until `prw` answers. A limit `prw` refuses keeps its old value and says its rule under it in red. The gap saves when you leave the field with a new number. Turning the read on with no limit set picks the limits it starts with, as on the page.
- Not in the window yet: **Model per review ›** under the table, and the Advanced fold, which hides Resume on the page. Both come with Settings (part 32).
