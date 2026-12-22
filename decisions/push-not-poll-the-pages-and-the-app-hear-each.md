---
name: push-not-poll-the-pages-and-the-app-hear-each
date: 2026-10-03
section: how-we-build
state: retired
---

# (Retired 2026-12-22) Push, not poll: the pages and the app hear each change from one event stream.

`GET /api/stream` (Server-Sent
Events, stdlib, the token as every API call) sends one small event per change the server sees. It stats the files the
pages show every 0.25 s while someone listens (`dashboard/watched.py` names them; nothing while nobody does). It adds
its own (a press). An event of a kind with a slice (a review's steps, the Errors badge) patches only that. Any other
makes one read of the page. The polls are gone, except a read after a reconnect and one safety read every 60 s. The
app reads its summary every 30 s only while the stream is down. A file a read of the page writes is
never watched (each read would announce the next). The server never reads GitHub for the cards. The
check writes them (one reader, above), so every listener (a page, the panel, a phone, the app's icon)
costs the same. A hidden panel stops listening, and a phone's stream ends when phone access does.
Why: the maintainer wanted fast callback-driven updates without heavy libraries or bloat. Most of
the page's reads every 3, 5 and 10 s found nothing new.

Retired (2026-12-22): `/api/stream`, `dashboard/watched.py` and the server. The app sees a change by `data_version`: "There is no server". The check alone reads GitHub: "One reader of GitHub". No read asks for the next one: "Only a press makes PR Watch read its whole page at once".
