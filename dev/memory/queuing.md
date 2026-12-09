---
name: queuing
description: "How work gets queued: show it first (mockup or three lines) and queue after a yes, check overlap and fold, DECISIONS the same day, queue-add forms, small jobs now"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 0ff4ffed-00c7-4504-9847-fc323d2f11dc
  modified: 2026-12-07T11:48:02.871Z
---

## Show it, then queue

Every UI change, however small, gets a rendered mockup before it is queued. Behaviour with nothing visible gets three lines, what you'll see, what happens by itself, what stays. Queue after a yes (queue-add wants a Confirmed line). In away mode the yes is mine: "dev chat pick, maintainer away". A topic never waits for the maintainer's yes while away (2026-11-18 19:09: two topics sat 7 h on "waits for your yes", then came back as bare questions). Small fixes with no choice in them need no step. Never stop a running build for a wording change, queue a follow-up.

**Why:** 2026-10-06 four builds stopped or redone in one evening on a first reading. 2026-10-23 "when I ask for UI changes I ALWAYS want to preview before queueing". Two theme builds were thrown away for words-only palettes.

**How:** the mockup or lines go in the reply that proposes the item, the item file comes the turn after the answer.
- A question carries its reason. With no doubt and no choice in a fix, queue it and say so; never ask "queue these?" as a formality. With a doubt, name it in the question (2026-11-18 17:02, the maintainer on orders#208's three fixes: "if you asking me a question must be a reason you hesitate"). Again on 2026-11-23: after four "Queue it?" asks on no-choice board bugs, the maintainer said "why you asking". A bug I found with one plain fix is queued in the same reply, then reported. Again 2026-11-25, after a day of "Queue a bug? Yes?" lines on bugs the maintainer showed or the flow watch raised: "stop asking stupid questions". A bug the maintainer reports, or one I find with one fix, is queued at once, no yes; the reply says it was queued. Ask only for outward actions (their PRs, GitHub, killing a runner) or a real choice.
- Offer 2-4 variants side by side, named A/B, recommend one. One sheet with every state numbered, real size (BUILDING.md has the mock tools). Check the shot before showing it, marks aligned, bottom not cut.
- The mockup brief names every option of the dig, each drawn as its own panel beside today. A sheet of today and the pick is no choice (2026-11-14 day-view-colors: "there's only one option in the pic").
- Every mockup brief says "run the ux-check skill first" and the frontend-design skill, and asks for the ux-check verdict table on the final picture. I read it before showing (2026-11-07 Jobs card, Play icons).
- `prw-dev run mock <folder>` loads the real CSS, so prefix a mock's own classes (a plain `.row` took the dashboard style, 2026-10-08).
- Sample text uses made-up names (dev/pictures/neutral-words.txt). A real ticket prefix reached main in a PNG on 2026-11-01.
- A mock draws every row the ask covers, even rows a queued item adds later (2026-11-07 Jobs card timers).
- "Take it now" for a UI item, offer the picture in one line, never start a mockup agent (2026-11-03).
- When the maintainer points at a reference (a repo, a widget), read its code before redrawing or changing a rule. On 2026-11-17 the fold rule changed to "by nesting" and changed back after scenario-rs was read.

## Before queuing

- Grep the queue folders (`~/.pr-watch-dev/queue/{app,bugs,tests,tools,refactor,parked,later}/`) by the item's words. After `queue-add`, run `dev/board-window/target/release/prw-dev run overlap <id>`. An offer to queue names the item it folds into or says none covers it (2026-10-19, 10-22). Propose the general class of fix first.
- If overlap says "names no file", the item gives no repo paths and the check sees nothing. Remove it and re-add it with the paths named. Do not edit the file by hand (2026-11-17 devboard fold item, edited by hand).
- Grep the queue on the queue branch (`git fetch origin queue`, then `git grep <words> origin/queue`), by the item's words, not its file name. On 2026-11-17 I grepped file names under main's `~/.pr-watch-dev/queue` and missed the item queued at 00:55, so I queued two duplicates.
- A new yes that changes a queued, unbuilt item rewrites that item (`queuedir replace`, the id and its Needs kept), never a new item that patches it. Only a shipped item gets a follow-up. The maintainer, 2026-11-17 02:46: we "can change the course of things that are not implemented, instead of patching them with new items".
- Fold when an item is discussed, with every queued item it fits, no size cap (2026-11-08 "fold as soon as we discuss"). The groom is not the one to fold. Folds save check-lock time, not usage.
- Read the lane's last lines in queue.log. Until an item is on main, a new yes joins it (DECISIONS "A new yes joins a queued item until it is on main", 2026-11-18); once the tools item for it ships, use its word. Only an item on main gets a follow-up. Before moving an item aside, check no runner is building it (a paused build resumes) (2026-11-03).
- Check the item against DECISIONS if it changes a flow (sessions, passes, retries, limits) (2026-11-03 hung re-reviews).
- Before a quiz about another topic, read its queued item. Before calling an item comfort, read its Confirmed line and the DECISIONS line it names (2026-11-04).
- A check that keeps a ticket or PR out of a state goes on every move into that state. List the moves first (2026-11-05 API-4844).
- A bug in stored rows. Read one real key from `~/.pr-watch/pr-watch.db`, give its shape with made-up names, and make its test use it (2026-11-02).
- A plan line "queued at a later event" is queued now, with `Needs:` on that event's item (2026-11-03 migration spec).
- An item builds what the quiz picked. A change to the pick is asked first (2026-11-03 copied-text warning). Every pick on a proposal page reaches the quiz or DECISIONS names it dropped.
- A queue brief carries a Confirmed line with the words and time, or "dev chat pick, maintainer away" (2026-11-08 target-sweep).
- Write the topic file before the item agent starts, because queue-add takes the item's priority from it. On 2026-12-07 the settle-anywhere file came a minute after its agent started, and the agent found no topic.

## Decisions go into DECISIONS.md

A decision that changes a rule or passes the bar at DECISIONS.md's top goes in DECISIONS the same day: a new file `decisions/<name>.md` and its line in DECISIONS.md, in one commit (a Then goes into the decision's file; DECISIONS.md's top says how). Never only in memory. Below the bar, the Confirmed line is the record. New work then follows the new way.

**Why:** 2026-10-06 the TypeScript plan lived in a memory note, groom checks only DECISIONS, so tools items kept extending Python for two weeks. 2026-11-02 the Linux and Windows release gate lived only in an item.

**How:** after queuing ask "did this yes change a rule or pass the bar?". When a note records a direction, check DECISIONS has it.

## Thin items, the lane plans

The dev chat wraps the maintainer's ask into a thin item: the ask, the yes, broad strokes, the facts already in hand. No investigation here and no long brief to the item agent. The lane's plan stage (Opus, `plan.rs`) expands it before the build. A deep look before queuing is only for a choice the maintainer must make. An item that a build agent or agy builds by hand gets its plan from a plan session first. A spec the maintainer pastes is a suggestion, not a rule: the item says the plan stage weighs it and may change any detail, the defaults too, and says why (2026-11-28, on the By size spec: "this was meant as a suggestion not dogma").

**Why:** 2026-11-27, the maintainer: "this way you just wrap neatly my requests into items and the planner will expand on that, no need to waste many tokens here planning, planning can be queued along with the item". That day the dev chat dug code for the tracing and lane-cost items, and sent a build agent on a spec whose premise was wrong (API-5964) without a plan session.

## Forms

- The dev chat writes no item text. It starts the `item` agent (`dev/agents/item.md`, Agent tool). It hands over the lane, the size (none means M), the maintainer's yes word for word, the mockup path and the words. Model and effort are the first two words of `prw-dev run settings <lane> --stage plan --size <size>`, read before each start. The maintainer can open the agent, and the tmux item writer went on 2026-11-18 (the dev chat added this). The mockup or three lines and the yes stay here, before it.
- Low usage room is no reason to write an item by hand, since DECISIONS "A queue item is written by the dev chat's `item` agent" holds. One agent fits a small room. On 2026-12-06 the dev chat queued an item by hand to save the Claude week. On 2026-12-08 at 02:12 it planned the same for the night. The bugs M item agent of 02:27 then took 65k tokens.
- queue-add takes Markdown, never hand-made JSON or hand-written items/ files. It refused twice on 2026-11-03, and a hand-made kind "port" blocked the sync 35 min on 2026-11-04. First line `**<title>** *(S · bug)*`, then Why, What you'll see, Expected, Confirmed. The kind is bug, parity, behaviour, feature, docs, polish, never the lane. A port is parity.
- Confirmed stays on one line, queue-add keeps only the first (2026-11-06 double queue). A Confirmed line holds that item's words only ([[notes-in-my-words]]).
- A fix with no choice in it goes in with `queue-add --force` (2026-11-07 three refused). A refactor-lane item has the kind refactor and a line of its own starting `Gain:` with a number. It follows DECISIONS "The Refactor lane makes the code better and changes no behaviour". On 2026-12-05 queue-add refused one three times for these, and `dev/agents/item.md` now says so. Behaviour items go to the app lane.
- A later/ item's lane field is its real lane ("rust", "app"), never "later" (2026-11-03).
- `queuedir replace` does not strip personal strings. Write no username path (2026-11-03). Never edit a queued item's file by hand, remove and re-add.
- Items follow the owner of the action by DECISIONS ([[plan-by-owner]]).

## When told to do the queue, and small jobs

When told to work through the queue, keep going item after item without asking and report the sensible choices after. The runners do it, one fresh session per item (BUILDING.md "Rules for building").

A job of a few lines is done at once by a `build` agent and pushed, not queued. It needs nothing and no building item touches its files (2026-11-05).
- The writing check joins a title with the next line. Leave a blank line after the title and after Needs (2026-11-12, fable-worker-3).
- queue-add drops a line "Needs: <id>" without a word. The form is "Needs: item <id> done", one per line. Check the item's JSON for its needs after the add (2026-11-12, fable-worker-1).
- `queuedir replace` with no bold title keeps the item's head. With a title, repeat every Needs and Confirmed line (2026-11-12).
- queue-add wants `Follows: DECISIONS <commit or quoted entry title>` in a behaviour or feature item, a commit that touched DECISIONS.md or decisions/, or a bold title in DECISIONS.md. It refuses with "name the decision this item carries out (its title in DECISIONS.md, then its decisions/<name>.md file); a new rule gets its file and line first"; `--force` passes it (2026-11-09).
- `~/.pr-watch-dev/topics` is git-ignored: a builder's worktree has none of it. An item names a topic file by its full path or carries the facts, and a commit leaves the topic file out (2026-11-15 cron-settings).
- A note may follow the quoted title or the commit on the Follows line. The title's last period is optional, and a comma, period, semicolon or colon right after the commit is dropped (02fb504ebd, 2026-12-08).
- A brief to the item agent carries the maintainer's yes word for word, or in away mode the line "Dev chat pick, maintainer away, <date>, topic <name>". Without it the agent stops with "FAILED no yes" (2026-12-01 plans-cost).

## Which lanes matter

Bugs and app (features) matter. Tools items for the devboard and dev chat come after them: queue them normal, never offer VIP for them. **Why:** 2026-11-19, on the topics tree item: "yeah that's tools, important is bugs and features". **How:** when you report a tools item, don't offer VIP; spend the push on bugs and app.
- A DECISIONS entry or Then says each idea once. It holds the rule, one list and one why, with no repeated list or quote. The maintainer asked for it on 2026-12-09 after the shorthand entry grew with each change.
