---
name: a-reviews-commands-say-why-and-pr-watchs-own
date: 2026-10-08
section: product
state: in force
---

# A review's commands say why, and pr-watch's own sessions are held to it.

The session's prompt asks for "<what it
does> — to <why>" on every Bash call. A hook passed with the session (`--settings`, never your own settings) refuses
one without it. pr-watch's own steps, posts and helper agents need none, since the card never shows their
descriptions. A refused call is not counted. A command with no description and no known pattern (it said only "ran a
command") is no row and not counted. pr-watch's own scripts keep a row in fixed words.
Why: the maintainer noted that descriptions lacked a reason, since the rule sat deep in the skill and a session wrote none in 30 calls. On 2026-10-08, they noted rows without a command or reason lacked informational value and approved dropping them.
