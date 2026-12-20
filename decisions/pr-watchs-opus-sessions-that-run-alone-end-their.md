---
name: pr-watchs-opus-sessions-that-run-alone-end-their
date: 2026-11-12
section: how-we-build
state: in force
---

# PR Watch's Opus sessions that run alone end their first prompt with Anthropic's paragraph; the watch tells any idle session its open items (2026-11-12).

The sessions are a full
review, a recheck, your private review and its recheck, and PR Watch's own session on a ticket. They run on Opus
(named, or Claude Code's own when that is Opus). Each ends its first prompt with Anthropic's standing paragraph, word
for word, never added later (a resumed window gets nothing more). One idle two minutes while its steps say work is
open gets the text below, typed into its window, at most twice a task. A second one comes only once it worked again
since the first (bin/reviews/keepgoing.py, bin/ticketgoon.py). A review's step short of end-pass and a ticket's read,
plan, build or test step count as open work. The text is "Your task still has open items: <items>. Continue with them.
If one is blocked, say what is blocking it." It gets none while it waits on a prompt or on your answer. Your answer
here means a review that may be waiting, a ticket's question or a review status that says it waits. It gets none while
it waits on a background task of its latest turn. It gets none once a ticket's plan is written (Build it is yours) or
on its draft PR's step. Sonnet and the short passes are unchanged.
Why: on 2026-10-15, after Anthropic's Opus 5.5 page, the maintainer approved queuing the rest. Opus 5.5 may end a turn with a report while work is owed, and with nobody there the session sits idle.
Then (2026-11-16): the message "Your task still has open items" is no longer sent by the reviews' and the tickets'
own checks, and no longer only on Opus. The two senders and their Opus test are gone; the watch sends it to any idle
session with work open, on any model. See "Code watches long sessions; a model looks only on a sign of trouble".
