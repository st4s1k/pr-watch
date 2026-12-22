---
name: code-watches-long-sessions-a-model-looks-only-on-a
date: 2026-11-08
section: how-we-build
state: in force
---

# Code watches long sessions; a model looks only on a sign of trouble (2026-11-08).

Each minute, code reads every
long session's beats, the tool calls the PostToolUse hook stamps. Every 10 minutes it writes a progress line to the
session's capped watch log. On a sign, such as silence over 15 minutes, a refusal loop or a state past its limit,
code nudges the session once. With no progress 10 minutes later, a fresh Sonnet session reads the watch log. It
picks leave, tell, close and resume, or Your call. The app makes the move, at most 3 times a session in
12 hours. A PR's clocks count from the owner's last beat. Why: in two weeks every stuck case left a sign code can
read, and none needed a model to see it. A timer costs about 0.5 % of the week a weekday, a sign under 0.02 %. The
maintainer picked running only on a sign (topic session-watch).
Then (2026-11-11): built as one change with two fixes. The silence limit is 15 awake minutes. The five signs are
these. Silence. A refusal then a Stop with work open (and three refusals in a row). A question nobody answers. A loop
(the same call and result 4 times, the same error 3, two calls in turn 6). A review still running 10 minutes after its
pass. The words are `prw watch log|note|tell|close|resume`, in a guard kind of their own, `watch`.
A close sends the PR or the ticket's step to Your call, and so does a resume of a session already restarted. A
keep-going message of the last 10 minutes counts as the one message. The watch sends a session two messages a start,
and a sign gets one look. A review on Opus is told to keep going like a ticket's session. It is no longer ended
while a message may come (the idle notice sets `idle`, which the nudge now counts as a stop). A park counts awake
time, never sleep or pause.
Then (2026-11-11 21:35): the app cannot foresee every case, so it is built in two layers. The state tables are
proven complete by a test. In it every state has an owner, a time limit and a way out. Everything not foreseen falls
to one catch-all, which is this watch made wider, not a second orchestrator. A state past its limit is first read
again from the world (the folder, GitHub, the sessions) and corrected. If it still does not move, the model picks
one move from a short list the app makes. Else the card goes to Your call with the true reason. Why: on
2026-11-11 seven bugs kept orders #195 and #196 from moving. None was a missing state; each time the kept state
and the world disagreed, and nothing acted on it. The maintainer emphasized that the state machine must always move toward something or be fixed, and approved widening the watch on [doctor-1] and [doctor-2]. Layer 1 is built by part 1 of `state-limits-watch`: `TableDef::check` fails a state with no limit, no
owner or a limit that sends no move. Layer 2 is built by parts 3 to 6 of `state-limits-watch`; the idle sign is
part 7 (topic doctor).
Then (2026-11-12): a session leaves the state it owns in two ways only. It reports a result, and the table picks
the next state with no model. Or it goes idle with no result. That is a result too, and the watch's Sonnet session
picks the next move. So idle with no result is a sixth sign. "Your task still has open items" goes after 2 idle
minutes, to a session of any kind on any model. The watch looks 10 awake minutes later if nothing moved. An idle
session with no result is no longer closed at 30 minutes with nobody looking. A session never sits idle waiting
for the app. It reports and ends its turn. Why: on 2026-11-11 at 17:16 the fix session of orders #195 sat idle
and said it waits for PR Watch. The app waited for the folder that session held. At 03:42, the maintainer stated that sessions must notify the state machine of results including idle timeouts. The next step then starts automatically or gets analyzed by the watch. At 11:21, they approved our picks on [doctor-6] and [doctor-7] for the times.
Built 2026-11-16, part 7 of the app item `state-limits-watch`: the sixth sign is `idle-open`, and an idle session
with work open is held (not closed, its pass not ended) until the watch told it and looked.
Then (2026-11-12 11:39): the watch is the one sender of "Your task still has open items". Both `goon.rs` files
go, and the notes `reviewgoon` and `ticketgoon` go with them. The watch's list of what is open takes the review's
step names. It keeps every case where no message is owed today. The check that ends an idle pass asks the watch
whether a message may still come. One note counts the 2 messages a start. Why: three senders each had their own
list and their own count. With the Opus test gone they would hold one rule at the same 2 idle minutes. At 11:39, the maintainer left [workflow-duplications-3] to our picks. Built 2026-11-16, part 7 of
the app item `state-limits-watch` (topic workflow-duplications): the one list is `owed.rs` in the sessions crate.

Then (2026-11-20): every state's limit names its last stop, and the build fails when no app row carries it. In review
and Merging get an app row to Your call. Health lists a wait for you (Your call, Staged, Merge refused) once it passes
24 awake hours. Draft and Quiet are never listed. Why: In review and Merging had no way to Your call, so a card past its
limit that nobody moved would stay. Health skipped your waits, so the 4 hour reminder was the only sign. On 2026-11-20, the maintainer accepted our picks on [state-fragile-5] and [state-fragile-7] (topic state-fragile).
Built 2026-11-20, part 4 of the bugs item `a-pr-state-answers-every-github-fact-in`: `Limit::reread(minutes, event)`,
`Late`'s `LONG_WAITS`.
Then (2026-12-22): a step's limit stands still while its question waits for you, and counts again from your answer. A
parked ticket is yours. Health lists it once it is parked for 24 awake hours, with you as its owner and no limit. Why:
on 2026-12-21 the watch parked a ticket whose question was still open, and Health blamed a build session that had ended.
