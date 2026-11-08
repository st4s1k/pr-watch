---
name: notes-in-my-words
description: "reasons in my words with the date; the maintainer's words word for word only in a Confirmed line, a carried message, a waiting topic; new text passes prw writing check"
metadata:
  type: feedback
---

A reason in a memory note, a skill, a queue item or a DECISIONS entry is one line in my words with the date (the
maintainer, 2026-11-03: yes to quotes only in three places). Word for word only where the exact words do a job: a
queued item's Confirmed line (queue-add refuses an item without it), the message /settle carries across a clear, and a
waiting topic's message.

**Why:** 2026-11-03 the maintainer asked whether quoting them costs many tokens. Quotes were 10 % of the memory notes
and 7 % of DECISIONS.md; they agreed to keep them only in those three places.

**How to apply:** new text follows it, and so do my briefs to agents; old notes are not rewritten. Related:
[[settle-reminder]], [[queuing]].

A Confirmed line holds the maintainer's words for that item only; never one copied from another item. **Why:**
2026-11-03 a queuing agent copied the 11-02 VIP yes of a sibling item into the new-session item. **How to
apply:** with no new words for an item, use their reply to the message that announced it, or leave the line out when
the kind needs none.

Every new markdown text of mine passes `prw writing check` before it is saved: items, DECISIONS lines, topic files,
memory notes, the hand-over. **Why:** 2026-11-03 the maintainer asked for writing-std on every markdown writer; the
quiz picked naming it plus the check (DECISIONS "One writing-std skill holds every writing standard"). That night the
hand-over alone had five sentences over 25 words. **How to apply:** put the new text in a scratch file and run the
check. Fix what it flags, then save; older text stays as it is.

A time in a note comes from `date`, run in a call of its own before the note is written, never in the same command as the note. A message's time is the one in the topic-check hook's line (it starts with the time, from date, since 2026-11-05 19:16; before that it held the message times only, from 2026-11-03 15:19). **Why:** 2026-11-03 I wrote 08:15 for a script the maintainer ran just before 11:08, then four guessed times in topic files (14:35, 14:40, 14:42, 14:55). 2026-11-05 I wrote 19:20 and 19:21 at 19:05, and with date and the note in one command six notes came out one to three minutes late (22:27 for 22:24, 00:18 for 00:16). **How to apply:** run `date '+%H:%M'` first, then write the note with the time it printed.

A message quoted word for word goes in a `>` blockquote. `prw writing check` skips it, while a quote over several lines
fails on its colons (2026-11-05, twice).

A committed note never names a job repo, a job session or a person from the job. tests/strings.sh refuses the commit,
and the note then sits uncommitted. Write "#139", "a job session" or "the stacked PR" instead. **Why:** on 2026-11-05
a settle's DECISIONS line and two memory lines named the job repo, and they stayed uncommitted until the next commit
was refused. Topic files are not committed, so they may keep the names.
