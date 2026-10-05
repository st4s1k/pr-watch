# The waiting overlay covers the whole page's data, blurred

The maintainer (screenshot 2026-10-01 10:49: "Reading GitHub… last read 10:44 (5 min ago)" in a box over the PR
column only, overlapping "Nothing needs you right now", while Repos and Recent were greyed too): "need a better
display of the message, it is only in the column with PRs, other elements are affected as well, maybe it could cover
them all, blurring background instead of card".

- The overlay covers the whole data area: both columns (the PR bands, Repos, Recent), from the tabs row down. The
  header and the controls row stay sharp and usable (Check now, Pause, Shut down, Settings).
- Under it the data is blurred (backdrop-filter: blur(3px)) and dimmed a little, instead of each card greyed on its
  own; the message box sits centred in the visible part of the area (sticky, so it stays in view when scrolled),
  same text and buttons as today (spinner, the line, the "last read" line, Retry / Open the log when they apply).
- Fallback where backdrop-filter is missing: the dim alone. Every theme, phone width (the box fits the screen).
- Tests: the overlay's box covers both columns' bounding boxes and not the header/controls; Check now stays
  clickable under a shown overlay; the box is centred; gone on fresh data.
