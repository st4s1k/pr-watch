---
name: queuing
description: "How work gets queued: show it first (mockup or three lines) and queue after a yes, check the queue for overlap, a yes over DECISIONS' bar goes there the same day, autonomous queue work"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 2c3c9790-8824-4174-9839-c254f3b2a092
  modified: 2026-11-07T13:35:29.492Z
---

## Show it before it is queued

Every UI change, however small (a gap, a mark's size), gets a rendered mockup shown before it is queued, ALWAYS
(the maintainer, 2026-10-23: "when I ask for UI changes I ALWAYS want to preview the changes before queueing them").
Three lines in words are not enough for anything that changes the look. Behaviour with nothing visible gets three short
lines: "what you'll see / what happens by itself / what stays". Queue it only after a yes (queue-add wants a line
Confirmed: "<their words>"). Small behaviour fixes with no choice in them need no step. Never stop a running build for a
wording change; queue a follow-up instead unless the build would ship something the maintainer just ruled out.
Fold when an item is discussed, not later. Before an item is queued I read its lane. I propose folding it with every
queued item it fits, several at once, up to XL. A fold has no size cap. The maintainer, 2026-11-08 01:03:
"I propose you to fold as soon as we discuss an item to add, you analyze the queue or section you want to add it to,
and suggest folding if possible". The groom runs on a schedule, so it is not the one to fold. The fold-gain dig
found that folds save check-lock time, not usage, and clash with main more often.
Why it matters to the maintainer, 2026-11-08 01:07: ideas come in chunks, each a topic and then an item. Ideas with a
common root fold together, since writing code is fast and waiting for the cargo check is slow.

A fix with no choice in it goes in with `queue-add --force`, as the refusal itself says. On 2026-11-07 at 22:25 my
brief told a queue agent never to force, and three such fixes came back refused, one round trip lost. At 22:14 I had
also asked the maintainer for a yes on two of them, which they never needed to give.

**Why:** 2026-10-06 the maintainer agreed ("ok") after I listed the cost: four builds stopped or redone in one evening
(Connect three times, then "Fix" becoming a per-PR toggle), each 6-30 M units and 20-40 min, because items were queued
on my first reading of a request. And for looks: "gotta see at least one result before deciding", "I'd like a preview";
two full theme builds (Vintage, bronze) were thrown away because the palette was only described in words.

**How to apply:** the mockup or the three lines go in the reply that proposes the item; the item file is written in the
next turn, after the answer. Mockups take ~15 s each and cost far less than a build and its review: offer 2-4 variants
side by side, name them (A/B/M1...), recommend one.
- Format the user liked (2026-10-01): one picture with every state side by side, numbered, each with a one-line
  caption (dev/mockups/panel/panel.png: empty, each tile picked, errors, the question, shut down), rendered at real size
  (PNG at 144 dpi so Preview shows it 1:1), one file, older variants deleted. They also want that kind of sheet in the
  docs for finished parts.
- dev/pictures/mock.py loads the dashboard's real CSS: prefix a mockup's own classes (sp-, mk-...); a plain `.row` took the
  dashboard's raised-box style and the maintainer asked "did it render correctly?" (2026-10-08). Draw on the real
  card's look (their phone screenshots), not a made-up card; check the PNG's bottom is not cut (--height).
- A mockup's sample text uses made-up names (dev/pictures/neutral-words.txt), never a company service name or ticket
  prefix: 2026-11-01 my brief suggested the team's real ticket prefix and a service name, and the PNG reached main (tests/strings.sh skips
  PNGs). Redrawn with "ABC-5012 · Payouts"; the old one stays in history at fc8ee7483.
- Every mockup, by an agent or by this session, also runs the frontend-design skill for the look (2026-10-29: the
  maintainer, mid-work on the egui board: "hope you're using ux and frontend skills / plugins"); say which ran.
- Every mockup brief says "run the ux-check skill first" (2026-10-24): two Sonnet mockup agents skipped it and drew chat
  bubbles whose time line sat as close to the next bubble as to its own (Proximity; ux-check's 2.0 ratio would have
  caught it). The maintainer answered with https://lawsofux.com/, which ux-check's references/laws.md already cites law
  by law.
- Check the shot before showing it (2026-10-14): the maintainer asked "have you seen the mockup?" when legend marks were
  misaligned (the bar sits at a cell's right edge, the dotted mark in its middle). Before `open`, look at every column
  of marks and every label against its line; draw marks as CSS bars of one width, not mixed glyphs.
- A mock draws every row the ask covers, even rows a queued item adds later. On 2026-11-07 the Jobs card mock left
  the three timers out of the jobs' table, since job-when adds them later. So they had no Pause and no Session, and the
  maintainer, who had asked to pause any job, was "unsatisfied with UI/UX".
- Before I show a mock, I read the agent's ux-check verdict on its final picture, and the brief asks for that table.
  On 2026-11-07 the first Jobs card mock put Run now's Play 8 pt from the blue share bar. The two read as a player,
  and a paused row showed two Play icons. The agent had run the skill but wrote no verdict, and I showed it as it was.

## Check the queue before queuing

On 2026-10-19 the maintainer had to ask "check the queue itself, maybe it is already queued or it can be integrated
in a queue item that touches the same code": the Decisions item duplicated queue item 10 ("Questions for others"),
and two fixes belonged in the Ready item. Then "merge Decisions into item 10". The same day "it's not about maven
even, should be a generalized fix" (I had proposed a Maven-only test queue).

**Why:** duplicates and narrow fixes cost the maintainer rounds and the runner rework; a queue file edited after a
runner picked it up is silently lost (the ticket-change and architecture items, 2026-10-19).

**How to apply:** before proposing or writing an item, grep the queue folders (`dev/queue/{app,bugs,tests,tools,parked,later}/`; WORK.md lists no items) by its
words; after `run-queue.sh queue-add`, run `dev/run-queue.sh overlap <item id>` for the files it touches. Then fold what it names, say which. Propose the general class
of fix first, the example second. To change a queued item: remove it and `run-queue.sh queue-add` the new text, never
edit a queue file a runner may already have picked up.

2026-10-22 again ("make sure it isn't covered by other items in the queue first, remember that"): I offered to queue
the stale "AC 9 partly · you" fix without checking. The overlap check comes before the offer: an offer to queue names
the item it folds into, or says none covers it.

Before a brief that changes a queued item, I read the lane's last lines in dev/state/queue.log myself. An item that is
READY or in test gets a follow-up item, never a re-add. On 2026-11-03 at 16:20 I sent an agent to re-add parity check
part 3 with the docs. Part 3 had been READY since 16:18. The agent stopped only because the brief said to check.

## Decisions go into DECISIONS.md, not memory

A pivotal decision is written into DECISIONS.md the day it is made, never only into a memory note. From then on, new
work follows the new way: no building the old way first and rewriting later.

**Why:** the "dev side becomes TypeScript" plan (2026-10-06) lived only in a memory note (plugin-architecture). Groom
checks queued items only against DECISIONS.md, so for two weeks tools items kept extending Python beside TypeScript
twins, and the queue-folder part 2 took 138 min and 35 files (2026-10-22). The maintainer: "when I added new items to
queues I expected them to follow the latest decision"; "instead of doing it the old way and then rewriting it, it
should've been building the new way from then".

**How to apply:** when the maintainer settles something, add its DECISIONS line at once (or in the queuing agent's
brief, landed the same day, not when the item builds). When a memory note records a direction ("long run", "from now
on"), check that DECISIONS.md has it too.

## When told to do the queue

When the maintainer says to implement or work through the queue, keep going item after item without stopping to ask:
build, review, push, next item, and report the sensible choices afterwards. The runners now do this by themselves, each
lane one fresh session per item; the rules for a build are in WORK.md "Rules for building" (features ship fully covered
by their own tests, bug and tools builds after a parse check; DECISIONS "Shipping never waits for the full suite").

**Why:** the maintainer said "automatically, don't stop for me" (2026-09-26) after being asked several questions in a row.

**How to apply:** run independent items side by side in their own worktrees; keep answers short; still show previews for
purely visual choices (see "Show it before it is queued"), but don't block on them if told to proceed.

## A yes inside an item's text is a decision

A yes the maintainer gives that lands in an item's confirmed line or its text (a When line, a rule) goes into
DECISIONS.md the same day too when it changes a rule there or passes the bar at DECISIONS.md's top (hard to undo,
surprising without its reason, a real trade-off). Below the bar the Confirmed line is its record (the maintainer,
2026-11-03: "keep 3"). **Why:** 2026-11-02 the 11-01 yes to Linux and Windows at each release cut lived only in
linux-test-command, while DECISIONS and dev/README.md still said once a day. **How to apply:** after queuing, ask
"did this yes change a rule, or pass the bar?"; if so, the DECISIONS line goes with the item.

## Every pick on a proposal page reaches the quiz

Each pick a proposal page makes, in its cards or its tables, goes into the quiz, or the DECISIONS entry names it as
dropped. **Why:** 2026-11-03, three picks that sat only in the 11-01 skills page's tables (the goal line, the
three-step change, four building rules) never reached the quiz and were not queued until the maintainer asked.

## queuedir replace keeps personal strings

`queuedir replace` does not take personal strings out of an item as queue-add does: write the text with no path that
holds the username (use a `ls -d` pattern instead). **Why:** 2026-11-03 the unslop item's first replace carried a
scratchpad path with the username into the queue branch's history.

## Check DECISIONS before queuing a change to a flow

An item that changes how a flow works (sessions, passes, retries, limits) is checked against DECISIONS.md before it is
queued, not after. **Why:** 2026-11-03 fix 1 for the hung re-reviews was queued keeping a session resume that
DECISIONS "A closed review session reopens with its memory; a new head always gets a new session" rules out; the check came back after the build had started
at 01:38, and a follow-up item was needed. **How to apply:** grep DECISIONS for the flow's words first; the brief to a
queuing agent names the lines it must follow.

## An item builds what the quiz picked

An item builds the pick the quiz chose. A change to the pick is asked first, never only told after. **Why:**
2026-11-03 the pick said copied text gets a warning. I queued the items with no warning and told the maintainer only in
the morning summary. **How to apply:** before queuing, read the pick next to the item text. A part I would change
becomes a question in the same reply.

## A promise to queue later is queued now

A plan or spec line that says an item is queued at a later event is queued the same day. The item gets a `Needs:` line
on the item that is that event. **Why:** 2026-11-03 three dev tools were found blind since the switch on 31 Oct.
`dev/specs/rust-migration.md:421` had promised one tools item, queued at the switch, to move them onto prw. No one
queued it. **How to apply:** when a plan says "queued at" or "at the switch", queue that item now with
`Needs: item <the event's item> done`.

## A later/ item's lane is the lane it will run in

An item under `dev/queue/later/<lane>/` keeps that lane in its "lane" field ("rust", "app"), never "later". On
2026-11-03 I wrote "lane": "later" by hand, and the runner refused to queue anything until it was fixed.

## "Take it now" can skip the mockup

When the maintainer says to take a UI item now and the topic's Dig already describes the mockup in words, ask in the
same reply whether they want the picture first. **Why:** 2026-11-03 23:07 "move B ahead, take it now"; I sent a mockup
agent, and at 23:09 they said "don't waste time on mockup now". **How to apply:** the offer of a picture is one line,
never a started agent.

queue-add takes a Markdown item, not JSON: the first line is `**<title>** *(S · bug)*`, then Why, What you'll see,
Expected, Confirmed. It writes the .json and dev/queue/items/<name>.md itself. Why: on 2026-11-03 I gave it JSON and
wrote items/ by hand, and it refused twice.
A Confirmed line stays on one line, however long. queue-add keeps only its first line in the item's JSON. The rest
stays behind as a stray line at the end of the text. On 2026-11-06 at 01:18 my wrapped Confirmed line lost its date
that way, and the item was queued a second time.

The kind in the size tag is one of bug, parity, behaviour, feature, docs, polish (`dev/devboard/hooks/reader/order.ts:17`). The lane is not a kind. On 2026-11-03 I wrote `*(M · tools)*`, and queue-add refused it.
On 2026-11-04 00:33 I wrote a tools item by hand with "kind": "port". The queue sync refused it and committed nothing written by hand for 35 minutes (error-runner-3476e121e160). Queue through queue-add, never a hand-made JSON; a port is "parity".
A refactor item names its gain as a number: a `Gain: 40 lines deleted` line (ms saved, lints cleared). queue-add --lane refactor refuses one without it (`--force` passes). On 2026-11-08 at 18:21 to 18:28 four behaviour items with no number sat in the refactor lane; the refactor build refused them and the runner stopped. Behaviour items go to the app lane.
Before a quiz asks about another topic, read its queued item first. On 2026-11-04 18:09 I asked whether the Week chart's "The week allows" line goes day by day. week-chart-allows-today was already queued as "today only", and the answer clashed with it.
Before I call a queued item comfort, I read its Confirmed line and the DECISIONS line it names. On 2026-11-04 at 20:00 I called queue-overlap-command polish. DECISIONS (2026-11-03 22:30) names it a speed item for the port, and the maintainer caught it.

A check that keeps a ticket or PR out of a state goes on every move into that state. On 2026-11-03 the skip for a
ticket with a PR covered Start and Plan by itself only. On 2026-11-05 the move out of a sibling wait gave API-4844 a
plan session anyway. Before queuing such a check, list every move into the state, from the step table and the spec's
"comes in when".

## A small job with no needs is done now, not queued

A job of a few lines, with nothing it waits on and no building item on the same files, is done at once by a `build`
agent and pushed. The queue is for work that needs a build session, an order or a wait. **Why:** on 2026-11-05 at 03:04
I offered to queue the removal of one stale test and two spec lines. The maintainer asked whether it was big or had
needs. It had neither. **How to apply:** before an offer to queue, ask whether it is small and free. If so, start the
agent and say so in one line.

## A bug in stored rows names their exact shape

An item for a bug in rows already stored gives their exact key shape, with made-up names. It asks its test to use that shape.

**Why:** on 2026-11-02 the item for the old long-name rows wrote them as `<long name>#171`. The real rows had no owner part. The build folded only the owner/name form, its test passed, and the real rows stayed open. On 2026-11-05 v1.300.0 queued passes for them, and their sessions' `checks-start` was refused. The fix shipped in v1.301.1.

**How to apply:** before writing such an item, read one real key from `~/.pr-watch/pr-watch.db`. Put its shape in the item with made-up names, such as `acme-orders#171` for the repo `acme/acme-orders`.

A brief to a queue agent says who picked the item. That is the maintainer in their words, or the dev chat while the maintainer was away.

**Why:** on 2026-11-08 the brief for target-sweep did not say. The agent wrote that the maintainer asked for it, though the dev chat had taken its own pick at 20:47.

**How to apply:** put a "Confirmed:" line in every queue brief, with the words and time, or "dev chat pick, maintainer away".
