---
name: the-usage-section-shows-every-source
date: 2026-11-22
section: how-we-build
state: in force
---

# The usage section shows every source, and its top follows the source in use (2026-11-22, 2026-12-06).

The Usage section shows the subscription week and the other sources too. These are the account's extra usage, the API
credit and the Antigravity pools. The Quota link in Settings stays. The week chart's line goes on above 100 % in violet as
extra usage, read from the account. The top of the chart is then the monthly spend cap. With extra usage off, the line
is the log's guess, named "Past 100 % (estimate)". On 2026-11-22, the maintainer asked for the chart to track extra usage past 100 % in a distinct color so the usage section stays informative.
Then (2026-11-24): while the Antigravity switch is on, the Usage section shows one Antigravity row. The row says "on" and shows no pool. The Quota link in Settings is gone. Was: the Antigravity pools, with the Quota link in Settings. Why: Antigravity runs on a paid Gemini API key, and a key has no quota to read.
Then (2026-12-06): the top of the Usage section follows the source in use. While the runners draw on an Antigravity pool, the figures and the chart show that pool. They show the used % of its week and of its five hours, both reset times, and a chart of the pool reads. The Claude week is then one source row. A pool at 0 % says when it is back. The pacing controls pace only the Claude week, and they say so. Why: on 2026-12-06 the runners drew on Antigravity Gemini, while the top of the card showed the Claude week. The maintainer asked whether the usage section reflects the active source, and picked this over separate bars per source that kept Claude on top. Was: The usage section shows every source (2026-11-22). Was: the Claude week on top for every source, and one Antigravity row with no pool (the Then of 2026-11-24).

Then (2026-12-09): the pacing controls follow the source in use too. They sit under the top figures with no "Claude subscription" label, and the chart draws that source's week line, pauses and spend. Why: the Antigravity Claude pool ran dry on Wednesday 9 December and rests until Friday 17:02. The controls paced only the Claude week. On 2026-12-09, the maintainer asked whether usage modes follow the active source like the chart, stressing its importance. The dev chat picked Option A of the dig while the mode was away (topic pace-every-source). Was: the pacing controls pace only the Claude week (Then 2026-12-06).

Then (2026-12-10): the rows at the foot of Usage list only sources that are on. Off sources, Claude Extra usage and Claude API credit stay hidden when not in use. Why: the maintainer asked to show only data for the source in use, and picked this in [source-only-1].

Then (2026-12-10): when the active source has a 5-hour limit, the Usage chart adds a 5h view beside Week and Day. The 5h view plots that 5-hour window on a 0 to 100 % scale with its pace line, caller split and reset time. Day view marks the active 5-hour span too. Sources without a 5-hour limit hide 5h. Why: the maintainer asked for the chart to show 5-hour limits when a source has one, and picked Option A in [chart-5h-1].

Then (2026-12-22): one week chart serves every source, and only the numbers and the name change. The axis runs from the start to the end of that source's own week. A line above the chart names the source and both dates. A source with nothing read yet shows the same chart, empty. Why: the chart is meant to know nothing about its source. The Claude chart had a fixed Monday 07:00, and an Antigravity pool with no reads had no chart. Was: a fixed axis for Claude and another for the pools.
