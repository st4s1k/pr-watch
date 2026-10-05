# "Queued", not "in line"

The maintainer (2026-10-01), on the panel's count tile "in line": "in line should be queued".

Build: every place the user reads "in line" for a PR waiting for its review says "queued" instead: the cards
("Queued · 2nd", "Queued · starts next", "Queued · starts at 08:00", "Queued · waits until you stop pushing",
"Queued · after the others' reviews"), the In line button ("Queued"), the review line panel's rows and empty text
("Nothing queued"), the panel's count tile ("queued"), hovers, notifications, actions.log lines the page shows,
Errors texts, README, docs, the tour, settings help. The panel "Review line" becomes "Review queue" (its rows are the
queue). Code comments may keep "line"; names in config.json and state files do not change. Only user-facing words.

Tests: no "in line" (any case) left in what the pages render or in docs/README (a test greps the rendered fixture
pages and the docs); the card and panel texts above.
