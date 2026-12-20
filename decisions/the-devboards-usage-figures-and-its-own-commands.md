---
name: the-devboards-usage-figures-and-its-own-commands
date: 2026-11-04
section: how-we-build
state: in force
---

# The devboard's usage figures and its own commands move to Rust now (2026-11-04).

The devboard runs `usage` and
its eight own commands in Rust, as `devboard run <command>` inside its own program. The eight are gate-set,
session-window, lane-mark, endsession, set-setting, api-credit, antigravity and the restart. `run-queue.sh` forwards them, so hooks and
runners change nothing. The twelve control, queue and error buttons move later with the runners (devtools-rust).
This takes a slice out of "tools after python-goes" (`:6433`), because it is port work, not comfort work. Tools item
devboard-commands-rust, after devboard-install. The JavaScript plugin named as the one exception in `:4613` is
gone. Why: the usage call starts two node programs a minute, the only repeating node start (devboard-typescript-left).
On 2026-11-04, the maintainer disliked the board window name yet approved these usage figures and commands.
Then (2026-11-11 10:49). A Fable reset is a drop inside the week, and the week never starts again. The Usage chart
keeps its lines from the week's real start and draws the fall at the reset. The red line is the real climb from the
session logs. Calendar, the pill and the calibration always count the whole week, plus the points a reset gave
back. Tools item usage-reset-drop. Was: a week's % that fell to under half started the lines again from that moment (`note_refill`, carried
from the gate of 2026-10-07). Why: the reset of 2026-11-11 10:38 emptied the chart, set Calendar to 0.0 % and
spoiled the calibration (topic usage-chart-refill). At 10:46 the maintainer clarified that this reset only clears Fable's usage, not a full reset. At 10:48 they noted the climb should show real usage.
Then (2026-11-13 03:03, day-used-negative): a day's use counts its climbs, with each fall's drop added back. This
holds in the Week chart's tooltip, the Day view's table, its hours and its rows (`day_who`). The day's allowed share
stays what the week had left at the day's start. A day with a fall has one more row, "Resets gave back ≈ N %". The
lines and bands stay levels and keep the fall. Folded into tools item day-axis-zeros. Why: Thu 12 Nov read "-11.7 % used,
29.2 % under", Builds -17.5 %. That was because the day's use was the level at its end less the level at its start,
across two resets. By the climbs it is 73.9 % used, 56.4 % over. The maintainer found that odd at 02:36, then at 03:00 picked building the reset row even when no reset stays left.
Then (2026-11-14 11:45, day-view-colors). The Day view's bands fill from 0 % up to the line. Each one's share is
its level of the week. The whole area under the line is coloured, and a band is a level, not the day's climb. The
table and the hours still count the day's climbs. Why: after a reset the bands hung from the day's start level down
to the line. So Thu 12 Nov showed a blue Builds block that was nobody's use. The maintainer picked panel D of four,
"D". The others were today, start again at each reset, and clamp at the start level.
Then (2026-11-14 21:06, day-bands). The Day chart colours only what is over its floor, and splits that area by each
band's share of the week level at that hour. Builds at their share, PR Watch on top of them, then all use. The
bands still drop with the line at a reset. The table and the hours still count the day's climbs. The line sentence
under the table counts climbs too. It says what the builds spent that day against how much their line climbed, falls left
out. Why: Fri 13 Nov was all orange, though the builds used 21.1 % that day, because their level sat under the
floor. Thu 12 Nov said "-13.4 % of -10.8 %". The dev chat picked it on a resume turn, the maintainer away.
