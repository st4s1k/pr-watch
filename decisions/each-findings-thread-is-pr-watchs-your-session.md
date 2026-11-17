---
name: each-findings-thread-is-pr-watchs-your-session
date: 2026-10-05
section: product
state: in force
---

# Each finding's thread is pr-watch's: your session answers with one command, the review the same way, and the card shows it under the finding.

Channels retired (2026-10-06). The Claude session on the PR's branch answers a
finding with `pr-watch-ctl.sh reply <repo> <pr> <id>[,<id>…]|all "<text>"` (bin/threadreply.py). It is named in every
message pr-watch sends it. Run in a window pr-watch started, it is the review's answer. pr-watch keeps each message
in `<state_dir>/talk.json` (bin/thread/, a feature) and gives it at once (bin/threadcarry.py). Your session's message
goes to the review, typed into its window. The window is its pass's, open for questions. Else it is its session
reopened with its memory, the message its first. Else it is a new session with its record (bin/threadreview.py).
While a pass of the PR runs, the message waits for that pass. With nobody, or typed and not sent, the card says why.
The review's message goes to your session through Claude Code's messaging, also with the PR's Auto-fix off (your
session asked). One whose send failed waits for Tell again. It goes by itself once its session runs in a new window
or you pick another session on the card. The
review's answer goes to the session that sent the reply it answers (its process's Claude Code session), not to the
one told. That holds while that one runs and takes messages. Else, or when its send fails, it goes to the one told.
The card names that session under its reply. Under each finding there is one line per reply,
"<who> · <time> · <text>", folded past 3 (newest last). Its text is as written (its lines, lists and code blocks,
bin/thread/replytext.py). One past 6 lines is folded with Show all. A diff goes as a file (`reply … --diff <file>`,
"-": stdin), kept beside the text and given whole to the other side. It is shown, like one pasted in the text, as one
line "staged diff · 2 files, +6 −0 · Show" (your session's; the review's says "diff"). Waiting means a question. A
reply that asks something (a question, a request, "fixed locally") waits for the review's answer, and its finding
says "waiting for the review's answer since 22:27". Once late (5 min), it says why ("the review's session runs but
did not answer (busy): Open terminal shows it"). "noted, ready to push" asks nothing, so nobody waits. The review
runs the reply and its marks itself, in the turn the message came, and never asks in its window (nobody reads it). A
finding still waiting while the review's session is idle with a question as its last words shows that question at
once: "the review asks: <its question> · Open terminal to answer it". The file core/sessionfile.py reads it from its
Claude Code log. The card never says "did not answer". Gone: channel files, join, watch, leave, close, acks, the
registry, `channel_hours`, `auto_review.open_channel`, the channel box and its sides line, Open channel. The first
update without them closes each channel an older version opened, with a last message in it saying why
(bin/skills/channelsgone.py). A PR's threads go
when it is merged or closed. Only on the Mac.
Why: the maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup?", "what
do channels do then if we found a solution without them?"; (2026-10-06) "2. works I think" on telling the session
on the PR's branch, then "yes queue it" to these changes. No channel box, no Open channel, no join line. Each
finding's thread under it. Send to channel becomes "Send to my session". A channel needed a side that "listens",
through a Monitor, which Claude Code ends after 30 min at most. And "noted, ready to push" once raised a false "no
answer from review" alarm.
2026-10-07: a review agreed with a fix, then ended its turn with "Send it to <session> and mark f1?" in its own
window: no reply, no mark, and the card said "did not answer (idle)" for good.
2026-10-07, PR #74: your session's reply pasted its whole staged diff and the card showed it as one paragraph,
several screens long (the maintainer: "this doesn't even fit in my screen").
2026-10-08, PR #90: one session replied while another was told. The review's answer went to the one told, which
ignored the PR, and the card named the wrong session. The maintainer: "yes" to the answer going back to the session
that sent the reply.
