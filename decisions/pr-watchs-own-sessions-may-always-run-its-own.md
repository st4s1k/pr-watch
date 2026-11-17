---
name: pr-watchs-own-sessions-may-always-run-its-own
date: 2026-10-09
section: product
state: in force
---

# PR Watch's own sessions may always run its own command; one held by a prompt in its window waits for you.

Every
session PR Watch starts on code gets `--allowedTools` for `pr-watch-ctl.sh`, in each spelling a message gives it. Such
sessions are Auto-fix's, its own fixer and Start on a ticket (bin/devhands.py). So their answers never wait on your
settings or on how a Claude Code version reads them. PR Watch's own fixer, in don't-ask mode (bin/fixtools.py), gets
only the words pr-fix answers with, each its own rule. They are `ack`, `settled`, `your-call`, `reply`, `claim`,
`unclaim`, `post-replies` and `report`. Any other word is refused, one line in Errors as today. Its guard
(bin/guard/ctlcall.py) refuses the other words too. Setup's "Add them for me" allows every word in your settings. PR
Watch's messages to its own fixer name only those words. They leave out `wait` and `unwait`, which a session of yours
is still offered (bin/devtell.py protocol()). A session told about a PR is waiting on a prompt, as Claude Code's list
shows (bin/promptwait.py). An open item of the PR that waits on it says "Waits for your approval in its window". Such
an item is not answered yet, or taken with no question to the review since. It is amber, with Open terminal for a
window PR Watch started. The card has a call, notified once per prompt however many PRs it holds. No reminder goes to
it, nothing turns red and PR Watch's own session does not take the PR meanwhile. Those items count again from the last
time the prompt was seen, because the time it waited for you is not its silence. The page grows by 540 bytes for it,
so tests/architecture.json's dashboard_bytes is raised.
A message from PR Watch to a session it started is never held. The messenger runs in that session's permission mode,
kept at its launch (core/ownmodes.py, auto for a ticket's and don't-ask for the own fixer). Claude Code holds a
message only between sessions in different modes. To a session you opened it runs in don't-ask, as before, so Claude
Code may still hold it there.
Why: on 2026-10-09 an Auto-fix session sat from 22:55 on a permission prompt for `pr-watch-ctl.sh ack`, though the
user's settings allowed it. Three cards said "Stuck 49 min: … has not answered · nudged at 23:10", and nothing said it
waited for the maintainer. The maintainer said "maybe PR watch should allow sessions to use it's own commands?".
The own fixer's words: with any word, a teammate's comment could talk it into `auto-merge-on`. The maintainer,
2026-10-13, on limiting it to pr-fix's words: "I think your picks are reasonable". Never held, because Build it waited
on a click in the ticket's window. The maintainer, 2026-10-13: "consistency and congruency is key, take from ticket
workflow the inspiration and make it automated".
Then (2026-10-27) the own fixer's words gain `chat`, only to reply to a chat that asked it ("A chat has its own
session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
