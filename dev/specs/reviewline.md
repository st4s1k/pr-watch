# The review line, in one place

The maintainer (2026-10-01): "I want to have a watch queue visible somewhere, cause I assume it is sequential not in
parallel". It is: background passes run one at a time (bin/background.py), smallest first, a Review now ahead of
the ones that only came in, private My PRs reviews only after all others (item "Your own PRs never hold up the others' reviews"). Today each card says only its own place
("2nd in line · after auth #210"); nothing shows the whole line.

Build:
- A "Review line" panel in the side column, above Repos, styled as Repos and Recent (same band heading, same
  panel). Shown while something runs or waits; otherwise one muted line "Nothing in line" (never hidden, so its
  place does not jump).
- Rows, in the order passes will start:
  - "Reviewing now" first: repo #N, its step ("step 3 of 6"), since when; private ones say "private".
  - Then 1, 2, 3…: repo #N, lines, and why it is there or what it waits for, in the words the card uses today:
    "Review now", "new push", "waits for its author until 15:40", "starts at 08:00" (outside the hours),
    "once more (stopped at its time limit)", "private".
  - A click on a row goes to its card (switching to its repo's tab or My PRs when needed), as the queue line's
    links do today.
- Under the rows, muted, when a daily limit is set: "4 of 10 passes today".
- Data: what the page already has (state.background.running, each PR's `queued`: place, why, quietUntil, asked,
  retried, and state.myPrs). No new GitHub reads.
- The menu-bar panel (/panel) shows the same panel, compact, under its PR list.
- Tour: a stop on the panel ("The review line: one pass at a time, in this order").
- Tests (test_pages): two queued and one running give three rows in place order with the running one first; a
  private one says private; a click scrolls to the card (and switches tab); empty shows "Nothing in line"; widths
  1240 and 390; every theme's contrast.
