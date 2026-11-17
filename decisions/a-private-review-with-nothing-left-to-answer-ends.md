---
name: a-private-review-with-nothing-left-to-answer-ends
date: 2026-11-03
section: product
state: in force
---

# A private review with nothing left to answer ends its session by itself. An idle finished review holds no worker, and a new push closes its PR's old review session.

A pass of your own PR whose card is
clean (nothing found, or every finding fixed or marked) ends at the review timer's next turn. That is within a minute.
One with open findings stays `stay_open_minutes` as before and ends once its last finding is marked (at once for a
mark on the card). It waits while someone has its window open (its terminal). It also waits while a question of your
session waits for its answer (bin/thread/). Its time open counts from your session's last message to it. One after
it ended reopens it with its memory (bin/threadreview.py). The card then says "session ended:
nothing to answer", with Reopen terminal. actions.log names each end of a finished pass's window and why
(bin/sessionend.py). Other people's PRs keep their time open, because a pass ready for your approval may be asked
why. A short pass of its PR in line closes an idle window early. It does not close one someone has open, one that
owes your session an answer, or one your session wrote to since its pass ended.
Why: the maintainer: "I wish to automate what can be automated ... I don't want to maintain two windows, intellij
and pr watch UI, making sure I don't forget to close a session or whatever".
Then (2026-11-03): an idle finished review holds no worker, and nothing else limits sessions, as the workers entry
says. A new push closes its own PR's old review session. It never closes one someone has open, one that owes your
session an answer, or one your session wrote to since its pass ended. Was, at 17:04 that day, a review waiting for
a place closed a finished review's idle session and took it. A limit of 4 live sessions held them all. Before that,
a finished review kept its place until its time open ran out. Why: on 2026-11-03 auth #282 waited from 15:39 to
16:27 with "0 busy". Idle finished reviews, a fix session and a plan session held all 4 places, and orders #176
waited on its own finished session. The old app closed them (bin/reviews/launch.py:107-108). Item:
rust-review-queue-places.
