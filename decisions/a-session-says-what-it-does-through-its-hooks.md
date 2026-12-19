---
name: a-session-says-what-it-does-through-its-hooks
date: 2026-10-29
section: how-we-build
state: in force
---

# A session says what it does through its hooks, never by its screen (prw, 2026-10-30).

The launch adds Stop,
Notification (permission_prompt, idle_prompt), SessionEnd and PostToolUse. Each runs `prw event <session>
stop|approval|idle|end|tool` with the hook's JSON on stdin and keeps the latest event, the state and the live line in
pr-watch.db. The live line is the Stop hook's `last_assistant_message` and the newest tool call's description, with no
extra Claude turn. A session's done is a row of `dones` under its own id written since its current host began. A stop
after it closes the session (the host ends, Claude's id stays). A SessionEnd with no done starts it again once with
`claude --resume`; a stop clears that, a second end is Stopped. A finding, a comment or Open terminal for a PR whose
session ended resumes it under the same id, in a new host. Starting lasts 10 minutes and Idle 30 (the table's limits):
prw closes a session past them.
Why: the maintainer, 2026-10-30, "Sessions in prw" part 4; on 2026-10-29 two plan sessions sat idle 12 h on a Mac that
was swapping.
Then (2026-11-05): an idle session of another kind whose job has ended no longer holds its PR from a review. The
review closes it, as it closes an older review, and starts. Claude's id stays, so it can be resumed. A session that
works still holds the PR. So does one that waits for an approval or for the maintainer's answer, and one with a
terminal open. While one holds it, the card says which and when it was last heard, never "starts next". Was: any
session not ended held the PR, so an idle fix session whose job had ended stopped the review for 30 minutes. Why: on
2026-11-05 a card sat at "Queued · starts next" for over 10 minutes. The review retried every 80 seconds, and nothing
on the card said what it waited for.
Then (2026-11-06, the dev chat added it): the ticket's row and button follow the record. A plan or build session that
ended with no done, with the step still read, plan, build or test, is started again once. The check does it when Plan
by itself is on. The end word's own start counts as that once. After a second end the row says "Its session ended" in
amber with Resume, and Errors holds one record. Resume gives the session its one start again. Was: nothing at the
ticket's level looked at an ended session, so API-8104 sat at plan with no words and no button.
Then (2026-11-06, the dev chat added it): a status with "deployed" or "verified" in its name (Verified on Dev) counts
as delivered for this row. A testing one does too. This is because a PR that merged before the store began has no
picture, and the status is all there is. API-8109 showed "Its session ended" with Resume though its PR was merged.
Then (2026-11-18): a launched session stays Starting until its first hook word, a prompt, tool, stop, approval or idle
word. A session closed there (10 awake minutes) is started again once with its own first prompt, kept with its record,
never with "Go on where you stopped.". A chat you type into has no first prompt and is not held in Starting. The
watch and its signs count only the calls and file changes since the record's `began`, so a build that resumes its
plan's conversation does not read the plan's calls. `prw watch log` prints each call's time. Why: the maintainer
(2026-11-17 16:38): "this one doesn't seem to progress as well didn't check session terminal though". API-8145's
build sat at a folder dialog before its first prompt for over 45 minutes, and its card said "it builds the change".
The watch looked once and read the plan's last call, `prw step <key> planned`, as the build's own.
Then (2026-12-19): the `end` hook only records that the hook ran and clears any asking note. It never ends or starts the
session from inside the dying program. The look that finds the host gone (`NotRunning`, past the start grace) starts the
session again once, for both Claude and Antigravity, with "Go on where you stopped." (or its own first prompt if never
heard, or no words for a chat). At most one such start runs per 30 seconds across all callers. `/clear` in a session's
window is not an end: the `start` hook switches the session to the new conversation id and saves any unlogged time from
the old conversation as owed. Why: starting from inside SessionEnd raced with the dying host, emptied the prompt, and
left Antigravity's crashed sessions unstarted.
Then (2026-12-19): a restart that cannot start does not spend the one automatic restart. Both the ticket check and the
gone-host look give the retry back on failure, leaving the record ended, and the ticket check waits 10 minutes before
trying again; Resume never waits. Why: a usage limit or a missing skill left `restarted` set with nothing started, so
the next check reported "ended a second time" and never tried again.
