# Coming back to the window never blurs the cards

The maintainer (2026-10-06): "github sync is getting so fucking annoying, everytime I open the app it's blurring my
UI, shouldn't it have been one call with check?".

## Why it happens

A hidden page reads nothing (DECISIONS "PR Watch feels like a Mac app"), and the server reads GitHub every 20 s only
while a page listens. Back after more than `limits().stale`, `dataStale()` is true and `coverFacts()` in
dashboard/index.html puts the grey cover ("Reading GitHub…", or "Waiting for the next read of GitHub" before the read
starts) over both columns until the read that the page's return starts comes back, about 15 s, every time.

## Now

- Cards already drawn stay sharp while a read runs, and for the first 30 s after the page shows again: the chip says
  "Checking…" (as for a check), nothing is blurred, and they redraw when the read comes back.
- The cover shows only for: a failed read (as today, with Retry), the server restarting or stopped, an update
  installing, or data with no read for 2 min while the page is shown (the read is stuck: "Waiting for GitHub · last
  read 14:41", Retry).
- The panel and the phone: the same rule.
- DECISIONS "Grey cards always say why" gets: "and they go grey only when something is wrong, never for a read that
  runs", with the maintainer's words.

The real fix is the next item, "One reader of GitHub": the check is the only reader and the page draws what it saved.

## Tests

Plain functions where they can (the cover's facts from the state and the clock): a page shown again with old data and
a read running: no cover; no read for 2 min: the cover; a failed read: the cover with Retry; the server down: as
today. One page test: hide, wait past stale, show: the cards are never covered while the read runs.
