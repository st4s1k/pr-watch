---
name: a-session-is-live-while-its-process-runs-is-the
date: 2026-10-10
section: how-we-build
state: in force
---

# A session is live while its process runs, is the one its file names, and is not on its way out; two of one name show their folder.

Live: kill -0 answers, ps's start matches the file's, and ps's state has no E and does not start with
Z. All are read in one `ps -o pid=,lstart=,stat=` call. One row per session id, the one updated last. Where two live
sessions share a name, every list and line that names them adds the folder's last part ("API-12 · api-2"). In the same
folder, it adds when each opened too ("opened 02:17"). Stored records keep the plain name. A kept "started" (a fix
session's start, a chat) is only what was true at the start. A reader asks `health.live(record)`
(`bin/health/running.py`). It gets True, False, or None (unknown if ps failed, there is no session list, or the record
is under 2 min old). A reader that waits on a session holds on unknown. A screen's line for a session keeps its
"started" on unknown (a flicker on one failed ps is worse). Its own word for unknown is still to come. A ticket's
start (starts.json) stays with its state machine.
Why: on 2026-10-10 cards named one session three times "on this ticket too", from closed IntelliJ tabs whose Claude
stayed exiting, never reaped. The maintainer: "how do I know which session to choose? there are duplicates and old
session names, why?". The rule was agreed with the ticket board's session that day. The readers: the order audit,
entry 1 (a dead fix session read as running, so takeover and the push waited on it). The maintainer, 2026-10-27:
"split as you proposed".
