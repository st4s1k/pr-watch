# Push, not poll: the dashboard, the panel and the app hear changes the moment they happen

The maintainer (2026-10-03): "performance is important, quick updates, callbacks, no heavy libraries and bloat".
Today the page polls: load() every 10 s, a due check every 5 s, loadLive every 3 s (dashboard/index.html ~3126-3173);
the app reads /api/summary every 30 s plus a 2 s stat of `.icon-poke`. Most reads find nothing new.

Build (stdlib only, no library):
- **One event stream from the server:** `GET /api/stream` (Server-Sent Events, `text/event-stream`, the token and the
  page's Origin as every API call), on the dashboard's own threads. The server watches what changes the page cares
  about (the watcher's state files, the review sessions' status files, steps.json, errors.log, update.json,
  config.json; by mtime, one cheap stat loop, ~250 ms) and sends a small event per change: `{"kind": "pr" | "session"
  | "health" | "errors" | "update" | "config", ...}` with the changed slice, never the whole state.
- **The page subscribes** (EventSource; same-origin, so the CSP's connect-src covers it) and patches the store slice,
  so only that component re-renders (item "The foundation"). The polls go: a full read on connect and after a dropped
  stream (EventSource reconnects by itself; on reconnect the page reads once), plus one slow safety read every 60 s.
  The 1 s timers for ages and countdowns stay (local, no network).
- **The app subscribes too** (URLSession streaming the same endpoint) for the menu-bar icon and badge, in place of the
  30 s /api/summary read and the 2 s `.icon-poke` stat; the 30 s read stays as the fallback when the stream is down.
- **The phone** gets the same stream (same Wi-Fi access rules).
- GitHub itself stays polled by the watcher (no public address for webhooks, decision of the update check), with
  conditional requests (ETag / If-None-Match) wherever the REST API offers them, so an unchanged answer is a 304.
- Tests: a change to a status file reaches a connected page within 1 s and re-renders only its card; a dropped stream
  reconnects and reads once; the app's code path uses the stream with the fallback; no setInterval load() left except
  the 60 s safety read; CPU of the idle stat loop stays negligible (no busy wait).
