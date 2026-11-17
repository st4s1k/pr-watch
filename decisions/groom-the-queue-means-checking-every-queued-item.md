---
name: groom-the-queue-means-checking-every-queued-item
date: 2026-10-06
section: how-we-build
state: in force
---

# "Groom the queue" means checking every queued item against the latest decisions; order is not grooming (2026-10-13, updated 2026-11-06).

An item that disagrees with a decision is merged into the item it belongs to. It is moved to
later if it is valuable, or deleted (git keeps it). That is as in "Queued, parked, later, deleted". The order is the
groom's own work (`run-queue.sh groom`), by the queue's turns. The groom runs by itself after each add. It runs the
app and bugs lanes together, and the tools lane only when a tools item is added. No grooming by hand after an add.
Why: the maintainer (2026-10-13), "grooming the queue means checking that all items agree with the latest decisions,
some may be deleted, some may be merged"; a day of decisions leaves older items describing the old behaviour and a
builder builds the wrong thing. 2026-10-06: "groom the queue, I'd rather not ask you to do it randomly, but you do it
yourself somehow". 2026-10-19: "groom the queues every time a new item is added, build and bugs go together, tools are
another thing, groom it only when a tool item is added to the queue". Then (2026-10-23, superseded 2026-10-27): "never
fully drop items, make sure they're archived or something" (the tools groom had dropped "click a day on the usage
chart" and nobody could find it). A cut item now goes to later or is deleted, per the lifecycle entry above.
Then (2026-11-06): the Rust lane is groomed with the app and bugs lanes, and a code check runs by the clock. The
maintainer's ask, 2026-11-06 10:27: "I need a scheduled or conditional grooming sweep of all queue items, in all
queues, for consistency and relevance, it should be in rust in the devboard app". `prw-dev run groom-check` reads
every lane, parked and later, with no model. It writes its flags as asks into `state/groom.json` and drops nothing.
The watchdog runs it at most once an hour and when the queue changes. Then the maintainer, 2026-11-06 10:37: "yes to
both groom questions". (1) A model sweep on Opus, high, on a short list. It runs at most once a day, when DECISIONS
gained a title or the check flagged something new. Once a week it reads every live item. The weekly read costs about
0.2 % of a week. (2) An add starts no model session when the code check finds nothing about it. That saves about 1.5 %
of a week. Was: the groom ran after every add, for the app and bugs lanes together.
Then (2026-11-07): the groom is the overseer of all the queues, like an orchestrator, and keeps them in sense and in
order. It reads every lane, parked and later. It runs on an add and when a lane is empty or under 3 items. It also
runs when DECISIONS gains a title and when an item is parked, unparked or shipped. Once a week it reads everything.
Alone it moves a later item to queued and unparks an item whose reason is gone. It also merges items that share files,
adds a need or a pin, and moves a queued item to later. It asks when the reason is the maintainer's word or two
decisions disagree. A lane under 3 items takes the next ones from later, up to 5, bugs first. It starts a lane's
runner that is down while the lane holds an item, unless the maintainer stopped or paused it. Every move is one line
in the log and one to the dev chat, and `queue-it` or `later` undoes it. It is built in Rust in the devboard, in parts
(queue-groom).
Why: the maintainer, 2026-11-07 01:45, "not only when dry, the groom is an overseer of the whole devboard and it
grooms the queues, making sure they make sense and are correctly organized, like an orchestrator"; quiz 02:11, "Build
it (Recommended)". Was: the groom looked at queued items, asked about parked ones and never opened later.
Then (2026-11-07, 03:09). The groom has its own model, effort and source in the devboard's Settings. Its state is a
row of the Jobs table ("Background Claude jobs are jobs, not runners").
Then (2026-11-08, 19:00). The groom never asks. Each case has an action it takes alone. It folds two items only when
both change the same code for the same goal, or ask the same thing. Items linked by Needs stay apart. It fixes a wrong
kind. The newer of two decisions wins. The DECISIONS order breaks a Needs loop. What no decision settles stays as it
is. It reports what it did, never a question. The `groom ask` command, the asks in `state/groom.json`, the devboard's
Groom row and the "asked" count are gone. The code check's flags are the sweep's short list. This replaces the asks in
the 2026-11-06 and 2026-11-07 lines above.
Why: the maintainer, 2026-11-08 19:00, "groom should not ask questions, ever, it should be an independent operator, it
grooms, it's responsibility is grooming, not doubting itself". Was: it asked about folds, wrong kinds, specs, loose
files and decisions that disagree.
Then (2026-11-08, 19:30, the dev chat). A shared file alone is no reason to fold. On 2026-11-08 at 19:21 the overlap
listed four unrelated items that only name dev/run-queue.sh. It folds only when both items change the same code for
the same goal, or ask the same thing.
Then (2026-11-14, 12:06). The groom folds items by feature, in every lane. All items for one feature, such as the gallery items or
the New ticket chat items, become one item shipped in parts. Items linked by Needs become its parts in that order.
This widens the same-code rule of 2026-11-08 above. A shared file alone is still no reason to fold.
Why: the maintainer, 2026-11-14 12:05, "groom should fold items by feature"; 12:06, "we expanded the definition, it's
ok". Was: it folded only items that change the same code, so many gallery and chat items stayed apart. 12:08, "same goes for all other runner queues not only features".
Then (2026-11-14, 12:46, the dev chat, away pick). A fold stays inside one lane. A feature that needs a bug of another lane gets a Need on it, and the bug ships first as a patch.
Why: a bug goes to the bugs lane and a feature to the app lane, so a fold has one kind and one lane. The fold command also works in one lane only.
Then (2026-11-09, 17:51). The groom finds a lane with queued items and none it can build. It pins the item that blocks
the chain first in that item's own lane. It says so in one queue.log line and one dev chat line. It also names a lane
that finished nothing for 3 h with ready items. A named hold, such as the Bugs-first wait or the usage gate, is given
as the reason and not flagged. Why: on 2026-11-09 the refactor lane sat idle from 09:13, all 20 items behind tools
code-shape-guard, and the groom did not see it. The maintainer kept the Bugs-first wait at 17:51.
Then (2026-11-13, 18:40). Three more moves are the groom's own, each with its why in the log. A queued item whose
commit is on main goes to done with that commit, not deleted. A queued item that waits on the maintainer (a mockup not
accepted, a look not settled) is parked with what it waits for. An item in the wrong lane by the Kinds rule moves to
the right lane. Still the maintainer's: deletes and unparks with no reason, pins, new words. Why: of 107 hand moves
from 2026-11-06 to 2026-11-13, these three kinds were 24 and the groom could make none
(dev/notes/groom-moves-2026-11-13.md). The maintainer, 2026-11-13, quiz: done with commit, park with its why, move the
lane.
Then (2026-11-14, 00:59). The groom sorts across all lanes, as the priority sweep of 2026-11-13 did
(dev/topics/queue-priority.md). It may change the queues any way it sees fit. That means order, pins, VIP, folds,
words, lanes, parks and later. Each move has its why in the log. One exception: a delete opens a topic in dev/topics/
for the maintainer, and the item stays until it is settled. `groom cut` parks the item and writes
`dev/topics/delete-<id>.md` from the session's four lines, Why, Replaced by, Proof and Lost if deleted. The maintainer
picks Delete, Keep or Later in the chat quiz. Keep is written in the item, so the groom never cuts it again for the
same why. The dev chat never picks alone, in any mode. Why: the sweep found the app lane stuck for a day, the bugs
waiting on app items and the app waiting on the bugs. The maintainer, 2026-11-14: "it should be the groom's job it
being able to see the big picture over all queues", then 01:01: "the groom can edit any way it sees fit the queues,
with one exception, when it deletes, it must open a topic". This replaces the 00:59 quiz (pin, VIP only for a stall)
and the moves kept as the maintainer's at 18:40.
Then (2026-11-15 15:03). The groom's sweep has no time of day. It runs after an add, on a refill and on Run now. On
news, a new DECISIONS title or a new flag, it runs at most once in 24 h. Every live item is read once 7 days passed. Its off switch is
the row's Pause; `groom-check sweep on|off` goes. Why: the maintainer, 01:07, "I think the groom should be
conditional only, a fixed time is too arbitrary". Topic cron-settings, "your picks" at 15:03.
