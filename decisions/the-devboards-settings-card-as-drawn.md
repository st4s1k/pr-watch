---
name: the-devboards-settings-card-as-drawn
date: 2026-10-31
section: how-we-build
state: in force
---

# The devboard's Settings card as drawn (2026-10-31).

Every dropdown is flat (no fill or border at rest, a faint
fill on hover). The runner names are semibold. The Workflows switch sits centred in its column. By size gets a heading
of its own under the runners table and a small table, S, M, L and XL across. The runners use its efforts (the mockup
~/.pr-watch-dev/mockups/settings-dropdowns/sheet.png, state a). It includes the Antigravity note, once on the foot with its day
(the Then of 2026-10-31 under "While a source's master switch is off ..."). Why: the maintainer, "I wish those
dropdowns didn't look like buttons", "'By size' unclear ... configurability", "the first column values need to stand
out", "how about a header and a table under it?", quiz "a: sizes across" (tools item settings-flat-dropdowns).
Then (2026-12-05). Both Source pickers (jobs and By size) open on the source in use when no pick exists. Any pick the user makes stays. Each row carries a dim note: "in use", its rest reason and time, "no key in the keychain", or "off" before the active source. The closed picker shows its source's note. The "Order" choice reads "Auto" everywhere while its saved word stays `order`. Why: a Tests session ran on the Antigravity Gemini subscription after Claude ran out, and nothing showed it. The maintainer asked on 2026-12-05 to highlight and select the current source by default, and to rename "Order" to "Auto".

Then (2026-12-10): Build settings and Jobs settings show only the controls, models and efforts that fit each row's source. Runs on (Cloud) hides unless a lane runs on Claude subscription. Workflows hides when a lane runs on Antigravity. Empty columns drop out, and lane picks use the active source's model list. Why: the maintainer asked to hide Cloud on Antigravity and show only data for the source in use everywhere.
