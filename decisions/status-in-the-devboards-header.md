---
name: status-in-the-devboards-header
date: 2026-10-31
section: how-we-build
state: in force
---

# Status in the devboard's header (2026-10-31).

"Status" takes the place of "Nothing stuck". It is green, amber or
red with the count of what wants a look. A click opens a popup with Stuck, Watchdog (its hover says what the watchdog
is) and Read problems. The Watchdog row leaves the Runners card. It has a Builds row too, between Watchdog and Read:
which Mac holds the build lock (the bullet "The old board's losses", below). Why: the maintainer, "maybe a more
general name like Status, that opens a (something) when you click it, instead of Nothing stuck", "I still to this day
don't know what watchdog is", quiz "Build as drawn" (tools item devboard-status).
Then (2026-11-13, 16:40). A "Done N" button sits between Status and the week figure. N is the sum of the lanes' done
counts since each Mark all seen, at 13 pt, green above 0. A click opens one read-only row per lane with its count and
its mark's time. No today or week figure, and no Mark all seen for all lanes. Why: the done count hid in small green
labels under each lane (topic done-stats). The maintainer, 2026-11-13: "I wanted to see a total of done items in the
status bar maybe, or somewhere visible", then quiz: top bar button, 13 pt green, since Mark all seen, read only.
Then (2026-12-05). The Status popup adds a Source row after Read. Its state names the source in use in short form, plain while the first step of the order runs and amber while an earlier step is skipped, without turning the header's Status button amber on its own. Its lines list every source with the same note as the Settings pickers. Why: a Tests session ran on the Antigravity Gemini subscription after the Antigravity Claude subscription ran out, and nothing in the header showed it; the maintainer asked on 2026-12-05 to show the active source in the top status bar too.
