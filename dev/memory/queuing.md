---
name: queuing
description: "How work gets queued: mockup or 3 lines + a yes first, thin items (lane plans), overlap + fold, DECISIONS same day, item agent + queue-add forms, small jobs now, lanes that matter"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 0ff4ffed-00c7-4504-9847-fc323d2f11dc
  modified: 2026-12-07T11:48:02.871Z
---

## Show it, then queue

Every UI change, however small → rendered mockup before queuing. Invisible behaviour → 3 lines (what you'll see, what happens by itself, what stays). Queue after a yes (queue-add wants a Confirmed line). Away: the yes is mine, "dev chat pick, maintainer away"; a topic never waits for the maintainer's yes while away (2026-11-18 19:09: 2 topics sat 7 h on "waits for your yes", came back as bare questions). Small fixes w/ no choice need no step. Never stop a running build for a wording change; queue a follow-up.
Why: 2026-10-06 4 builds stopped/redone in 1 evening on a first reading. 2026-10-23 "when I ask for UI changes I ALWAYS want to preview before queueing". 2 theme builds thrown away for words-only palettes.
How: mockup/lines go in the reply that proposes the item; the item file comes the turn after the answer.
- A question carries its reason. No doubt + no choice → queue + say so, never "queue these?" as formality; w/ doubt, name it (2026-11-18 17:02 on orders#208's 3 fixes: "if you asking me a question must be a reason you hesitate"). 2026-11-23 after 4 "Queue it?" on no-choice board bugs: "why you asking". 2026-11-25 after a day of "Queue a bug? Yes?" on bugs the maintainer showed or flow watch raised: "stop asking stupid questions". A bug the maintainer reports, or one I find w/ 1 fix → queued at once, no yes, reply says so (also on a resume turn; line "dev chat pick, a bug with one fix"; 2026-12-08/09 held 2 such bugs as questions, [prw-bare-word-1], [serve-zombies-1], b/c `.claude/agents/item.md` named only the maintainer's yes + away pick). Ask only for outward actions (their PRs, GitHub, killing a runner) or a real choice.
- 2-4 variants side by side, named A/B, recommend 1. 1 sheet w/ every state numbered, real size (BUILDING.md mock tools). Check the shot before showing: marks aligned, bottom not cut.
- Mockup brief names every option of the dig, each its own panel beside today; today + the pick = no choice (2026-11-14 day-view-colors "there's only one option in the pic"). Says "run the ux-check skill first" + frontend-design skill, asks for the ux-check verdict table on the final picture; I read it before showing (2026-11-07 Jobs card, Play icons).
- `prw-dev run mock <folder>` loads real CSS: prefix a mock's own classes (plain `.row` took dashboard style, 2026-10-08). Sample text = made-up names (dev/pictures/neutral-words.txt); a real ticket prefix reached main in a PNG 2026-11-01. A mock draws every row the ask covers, also rows a queued item adds later (2026-11-07 Jobs card timers), but no state gone once the item's Needs are built (2026-11-12 fold-out panel 3 drew "13 slices"; only the Rust move item has slices, done before fold-out builds).
- "Take it now" for a UI item → offer the picture in 1 line, never start a mockup agent (2026-11-03).
- Maintainer points at a reference (repo, widget): read its code before redrawing/changing a rule (2026-11-17 fold rule changed to "by nesting", changed back after scenario-rs was read).

## Before queuing

- Grep queue folders (`~/.pr-watch-dev/queue/{app,bugs,tests,tools,refactor,parked,later}/`) by the item's words. After `queue-add` run `dev/board-window/target/release/prw-dev run overlap <id>`. An offer to queue names the item it folds into or says none covers it (2026-10-19, 10-22). Propose the general class of fix first. Same grep before a note says a fix is "still to queue" (a topic note said the mock.py fix was still to offer; queued the day before as tools mock-tools-retired) and before offering a new thing: also grep DECISIONS.md (offered a Gallery link in the menu; `prw gallery` + devboard button decided + queued 2026-11-15; 2026-11-16 11:35).
- Overlap "names no file" → item gave no repo paths, check sees nothing: remove + re-add w/ paths named; never hand-edit (2026-11-17 devboard fold item).
- Grep the queue branch (`git fetch origin queue`, `git grep <words> origin/queue`) by the item's words, not file name. 2026-11-17 grepped file names under main's `~/.pr-watch-dev/queue`, missed the item queued 00:55 → 2 duplicates.
- New yes that changes a queued, unbuilt item → rewrite it (`queuedir replace`, id + Needs kept), never a patch item. Only a shipped item gets a follow-up. 2026-11-17 02:46 we "can change the course of things that are not implemented, instead of patching them with new items".
- Fold when an item is discussed, w/ every queued item it fits, no size cap (2026-11-08 "fold as soon as we discuss"). The groom isn't the one to fold. Folds save check-lock time, not usage.
- Read the lane's last lines in queue.log. Until an item is on main a new yes joins it (DECISIONS "A new yes joins a queued item until it is on main", 2026-11-18); once the tools item for it ships use its word. Before moving an item aside check no runner builds it (a paused build resumes) (2026-11-03).
- Item changes a flow (sessions, passes, retries, limits) → check DECISIONS (2026-11-03 hung re-reviews).
- Before a quiz on another topic read its queued item. Before calling an item comfort read its Confirmed line + the DECISIONS line it names (2026-11-04).
- A check keeping a ticket/PR out of a state goes on every move into it; list the moves first (2026-11-05 API-4844).
- Bug in stored rows: read 1 real key from `~/.pr-watch/pr-watch.db`, give its shape w/ made-up names, make its test use it (2026-11-02).
- Plan line "queued at a later event" → queued now w/ `Needs:` on that event's item (2026-11-03 migration spec).
- An item builds what the quiz picked; a change to the pick is asked first (2026-11-03 copied-text warning). Every pick on a proposal page reaches the quiz or DECISIONS names it dropped.
- Queue brief carries a Confirmed line (words + time) or "dev chat pick, maintainer away" (2026-11-08 target-sweep). A dev chat pick's Confirmed carries no guessed time: "04:30" at ~04:25 went in; the item's writer put the real 04:26. Time from `date`.
- Write the topic file before the item agent starts: queue-add takes the item's priority from it (2026-12-07 settle-anywhere file came 1 min after its agent started; agent found no topic). It reads high only from "in flight, high", once tools a-topic-whose-state-is-in-flight-high-gi lands: set that State before the agent starts; until then the brief says high and the agent sets it (2026-12-09 trace-tests-red + pace-every-source items, topics still "waiting, high", both stamped medium).
- Wait for the topic's dig before queuing its item (queued item 1 before the dig; dig found the missing retry part → removed + re-added).

## Decisions go into DECISIONS.md

A decision that changes a rule or passes the bar at DECISIONS.md's top → DECISIONS same day: new `decisions/<name>.md` + its line in DECISIONS.md, 1 commit (a Then goes into the decision's file; DECISIONS.md's top says how). Never only memory. Below the bar the Confirmed line is the record. New work follows the new way. Also a quiz answer when its topic goes back to waiting mid-dialogue: [review-bands-1] settled by quiz 2026-12-06 22:17, reached DECISIONS + queue only 2026-12-08 00:53; 2026-12-07 maintainer moved a 13th PR to Quiet by hand.
Why: 2026-10-06 TypeScript plan lived in a memory note, groom checks only DECISIONS → tools items extended Python 2 weeks. 2026-11-02 Linux/Windows release gate lived only in an item.
How: after queuing ask "did this yes change a rule or pass the bar?". A note recording a direction → check DECISIONS has it.
A DECISIONS entry/Then says each idea once: rule, 1 list, 1 why, no repeated list or quote. Asked 2026-12-09 after the shorthand entry grew w/ each change.

## Thin items, the lane plans

Dev chat wraps the maintainer's ask into a thin item: the ask, the yes, broad strokes, facts in hand. No investigation here, no long brief to the item agent. The lane's plan stage (Opus, `plan.rs`) expands it before build. Deep look before queuing only for a choice the maintainer must make. An item a build agent or agy builds by hand gets its plan from a plan session first. A spec the maintainer pastes = suggestion, not rule: item says the plan stage weighs it, may change any detail, defaults too, and why (2026-11-28 By size spec: "this was meant as a suggestion not dogma").
Why: 2026-11-27 "this way you just wrap neatly my requests into items and the planner will expand on that, no need to waste many tokens here planning, planning can be queued along with the item". That day the dev chat dug code for tracing + lane-cost items and sent a build agent on a spec w/ a wrong premise (API-5964) w/o a plan session.

## Forms

- Dev chat writes no item text: starts the `item` agent (`dev/agents/item.md`, Agent tool) w/ lane, size (none = M), maintainer's yes word for word, mockup path, words. Model + effort = first 2 words of `prw-dev run settings <lane> --stage plan --size <size>`, read before each start. Maintainer can open the agent; tmux item writer went 2026-11-18. Mockup/3 lines + yes stay here, before it.
- Low usage room ≠ reason to write an item by hand (DECISIONS "A queue item is written by the dev chat's `item` agent"); 1 agent fits a small room. 2026-12-06 queued by hand to save the Claude week; 2026-12-08 02:12 planned the same for the night; the bugs M item agent of 02:27 took 65k tokens. The prompt's usage line says how many item agents fit.
- queue-add takes Markdown, never hand-made JSON or hand-written items/ files (refused twice 2026-11-03; hand-made kind "port" blocked sync 35 min 2026-11-04). First line `**<title>** *(S · bug)*`, then Why, What you'll see, Expected, Confirmed. Kind = bug, parity, behaviour, feature, docs, polish, never the lane; port = parity.
- Confirmed on 1 line (queue-add keeps only the first; 2026-11-06 double queue), that item's words only ([[notes-in-my-words]]).
- Fix w/ no choice → `queue-add --force` (2026-11-07 3 refused). Refactor-lane item: kind refactor + own line starting `Gain:` w/ a number; follows DECISIONS "The Refactor lane makes the code better and changes no behaviour" (2026-12-05 queue-add refused one 3x; `dev/agents/item.md` says so now). Behaviour items → app lane.
- later/ item's lane field = real lane ("rust", "app"), never "later" (2026-11-03). `queuedir replace` doesn't strip personal strings: no username path (2026-11-03). Never hand-edit a queued item's file; remove + re-add.
- Items follow the action's owner by DECISIONS ([[plan-by-owner]]).

## Told to do the queue; small jobs

Told to work through the queue → item after item w/o asking, report sensible choices after. Runners do it, 1 fresh session per item (BUILDING.md "Rules for building").
A job of a few lines: `build` agent, pushed, not queued; needs nothing, no building item touches its files (2026-11-05).
- Writing check joins a title w/ the next line: blank line after title and after Needs (2026-11-12 fable-worker-3).
- queue-add drops "Needs: <id>" w/o a word. Form "Needs: item <id> done", 1 per line; check item's JSON for needs after add (2026-11-12 fable-worker-1).
- `queuedir replace` w/o bold title keeps the item's head; w/ title repeat every Needs + Confirmed line (2026-11-12).
- queue-add wants `Follows: DECISIONS <commit or quoted entry title>` in a behaviour/feature item: commit that touched DECISIONS.md or decisions/, or a bold title in DECISIONS.md. Refuses "name the decision this item carries out (its title in DECISIONS.md, then its decisions/<name>.md file); a new rule gets its file and line first"; `--force` passes (2026-11-09). A note may follow the quoted title/commit; title's last period optional; comma/period/semicolon/colon right after the commit dropped (02fb504ebd, 2026-12-08).
- `~/.pr-watch-dev/topics` is git-ignored (builder's worktree has none): item names a topic file by full path or carries the facts; commit leaves it out (2026-11-15 cron-settings: relative path + `git add` on topics).
- Brief to the item agent carries the maintainer's yes word for word, or away: "Dev chat pick, maintainer away, <date>, topic <name>". Else agent stops "FAILED no yes" (2026-12-01 plans-cost).

## Which lanes matter

Bugs + app (features) matter. Tools items (devboard, dev chat) after: queue normal, never offer VIP; spend the push on bugs + app. Why: 2026-11-19 on the topics tree item: "yeah that's tools, important is bugs and features". (Raised a tools item to high by hand once; wrong.)
