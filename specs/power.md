# Shut down / Power on for the watcher

The maintainer: "I want a power up / shut down button for the watcher". Approved mockups (Steampunk):
~/Workspace/pr-watch-tools/mockups/power-on.png and power-off.png ("lgtm").

## Look (as in the mockups)
- First in the controls row, before Pause, then a separator: a button with a power icon (inline SVG: a stroke line
  and an open circle) and "Shut down" in red; while off it reads "Power on" in green with a green border.
- Off: the chip is grey with the still hand, "Off since 00:12" (the page's time rule), no countdown; every other
  control in the row and the interval presets greyed (opacity ~.45, not clickable); a grey strip under the row:
  "**The watcher is off** since 00:12: no PR checks, no reviews, no updates, and nobody releases the 2 holds on
  your PRs." (the holds part only when there are holds) with its own Power on button on the right.
- Every theme and phone width; contrast scan passes.

## What it does
- Shut down stops the watcher's launchd job and keeps it off across login and restart until Power on (disable the
  job and boot it out, or the equivalent the installer already uses; `watcher_off_since` in the state folder, not
  config.json). Pause keeps its meaning (PR checks stop, updates go on); Shut down stops everything, updates too.
- Before it: one dialog, only what applies: a running background review ("#214 is being reviewed: Let it finish /
  Stop it"; Stop takes its lock off as the Stop button does); the guard's holds listed with a box "Release them",
  ticked. Cancel changes nothing.
- The dashboard server keeps running, so Power on is always there. Power on: enable + bootstrap the job, clear the
  off marker, and start a check at once (as Resume does; Manual: none).
- The page shows the change at once (the server's answer carries the new state). The menu-bar icon greys, its menu
  says "Watcher off" with Power on.
- The Health lines / errors: a watcher that is off by choice is not an error (no "watcher stopped" critical).
- Uninstall and the update flow keep working while off (an update does not power it on; its state stays).

## Tests
- Fake launchctl records: shut down disables and boots out; power on enables, bootstraps, starts one check;
  the off state survives a server restart; the dialog lists a running review and holds; Release them releases,
  unticked keeps them; Stop it ends the review and its lock; no critical "watcher stopped" while off by choice;
  Manual + Power on starts no check. Page: controls greyed, strip text, chip text.
- DECISIONS rule: "Shut down stops everything; Pause stops only the PR checks" with the maintainer's words.
