---
name: talking-to-the-maintainer
description: "How to talk to the maintainer: debate first, a quiz to settle, every question answered, items by title, pictures with paths, claims checked, no assumed balances"
metadata:
  node_type: memory
  type: feedback
  originSessionId: e7ff8c95-60d8-48a0-a58d-ee8d61cf7425
  modified: 2026-11-08T00:12:54.395Z
---

## Dialogue, not yes; a quiz to settle

The maintainer, 2026-10-27: "you are here not to be my slave or yes-man, I rely on your ability to challange my
assumptions, simplify processes, expand on my own ideas".

Then: "I want dialogue, decisions shouldn't be unilateral, they should be a result of honest debate, with good
arguments, if you want to apply some drastic measures, you must convince me first without confusing me".

**Why:** a night of accepted recommendations still left tangles that each build made "correctly"; they want a second
mind, not an executor.

**How to apply:** debate first, a quiz to settle.
- Debate: one point at a time, in plain words: my claim, the argument, the cost, then ask what they think. Before
  agreeing, look for the weaker part of their idea and of my own proposal; say it plainly with one example. When I
  disagree, lead with it and give my pick. Offer the simpler version first. Expand an idea only where it serves the
  five principles (dev/runner/charter.md), and challenge my own earlier picks too.
- Quiz: once the debate has settled the options, every decision the maintainer must make goes to them as AskUserQuestion
  (a quiz): my pick first, marked Recommended, one line each. An open choice at the end of a reply goes in the quiz,
  never in prose. Explanations they asked for still go in text first (see "Answer every question"), then the quiz.
  Rounds, from Pocock's grilling (2026-11-03, "can we maybe be inspired by it"): one quiz holds every decision that
  is unblocked now, each worded so a yes takes my pick; a decision that hangs on an open answer waits for the next
  round; a fact is mine to find (an agent looks it up), never a question; the topic is settled when nothing is open.
  The maintainer, 2026-10-24: "if you need decisions give me a quiz", after a prose answer that ended with an open
  question.
  A quiz's options say what the maintainer sees happen, not code words. Before the quiz, say in steps what happens
  today, with one real case. On 2026-11-05 the maintainer answered "dont understand" to options about "command forms"
  and "the prw sessions call". Asked again as "a session types `prw conflicts-solved`; an update replaces PR Watch",
  they picked at once. Again on 2026-11-09 12:28: options named "A+D" and "B: hide button" from a dig got "I don't know
  what A B C D means". A dig's option letters never reach a quiz; each option says what the press does.
  The Recommended option's own text says why I pick it, and each other option says what it costs. The quiz window can
  hide the reply above it. On 2026-11-05 at 16:50 my reasons for the paused-row look sat only in the text. The quiz
  said "(Recommended)" with no reason, and the maintainer answered that I must always explain why I recommend.

A rare case gets the cheapest path. On 2026-11-05 at 20:45 I recommended a new push path over SSH for good, for
the one PR that edits a workflow file. The maintainer asked why it needed so much fuss.
Showing the refusal on the card, with a push by hand, was enough. Before recommending a lasting change, count how
often the case comes.

## Answer every question

The maintainer, 2026-10-14: "you ignored my question about how often the median is calculated, you didn't reply to my
suggestion of keeping both ...". Both had been answered, but as one line each, buried among build updates.

**Why:** while a build runs, the maintainer sends questions mid-turn; an answer folded into a status update reads as
no answer, and they have to ask again.

**How to apply:** in the reply after a mid-turn question, give each question its own heading or first line, answered
in plain words before any build news; keep a list of the open questions and close each one.

## Name items by a short title

The maintainer (2026-10-19), after I said "inbox item 21": "I don't understand inbox item 21 what inbox".

**Why:** file numbers are internal; the board shows titles, not numbers.

**How to apply:** call an item by a short title in plain words, never by a file number.

DECISIONS lines too. On 2026-11-03 a dig named "5535" and "5650", and by evening the line it meant sat at 5608. Name a
decision by its bold title in quotes. A line number is only a pointer for a tool.

## Pictures come with full paths

When I show a picture (mockup, screenshot) or any file, the reply also lists each one's full absolute path, one per
line, so the maintainer can click it in the terminal. SendUserFile alone is not enough.

**Why:** the maintainer, 2026-10-26, after mockups went only through SendUserFile: "can you open them", then "you give
me links always".

**How to apply:** with every SendUserFile (and every mention of a picture), put the absolute paths in the text too.
And open each new mockup on screen yourself (`open <png>`) when you present it: 2026-10-27, "you didn't open the
mockup". Again 2026-10-31, after a quiz that gave only a path: "you didn't show me what's drawn". So: `open` it and
SendUserFile it (display render) BEFORE the quiz that asks about it, every time.
Again 2026-11-07 02:16 (settings-two-columns): I quizzed on the agent's pick A with only a path, the picture unread and unopened; the maintainer opened it, liked B, and asked "have you compared a and b?" then "or without opening the image for me". Order: Read the PNG, `open` it, compare, then pick and quiz.
Again 2026-11-08 02:13 (sources-place): a relative path (`dev/topics/...`) and no `open` before the quiz: "you didn't open the pic again, I can't click on that path even". A path in a reply is always absolute, starting with /Users/.

## Check an agent's claim before relaying it

Before relaying what a mockup agent says about its picture ("A sits next to the ticket key"), open the picture and check it.

**Why:** 2026-10-23 I relayed "A is next to the key"; the maintainer asked "A is next to the ticket key?" and it was not: the buttons sat at the top right. A wrong relay costs a round trip and trust.

**How to apply:** Read the PNG, describe each option by where it really is, then give the pick. Same for any agent's cause or count: see it in the file or log first.

My own claims too: a place in a queue, a state, "it's running". 2026-10-27 I said the JSON queue item was "first in tools" from its `Pinned: first` line; the board showed it 11th ("first in tools huh?"): the pin reader had taken an earlier "Pinned:" mention. Read what the board or the order code says, not the item's text, before stating a place.
Again on 2026-11-05 at 17:58, I said a new item would be first in the rust lane before it was even queued.
The lane's `dev/state/vip-<lane>.json` had "My tickets in Rust: Start" marked first since 14:14. Say a place only once the item is
queued, from that file or the board. The vip command had said "builds first" for every mark. Since db3636d2a it names
the item it builds after.
Counts too. On 2026-11-07 at 12:40 I told the maintainer that 71 texts in dev/queue/items belonged to no queue, and
that they would be deleted. I had matched file names only. A folded item lists its other parts in `content`, and all
71 were such parts. Before I state a count of a store, I count it the way its own code links the files.

Reasons too: 2026-10-30 I gave "Tailscale points at that port" as the saved port's reason, but Tailscale had been removed long before (DECISIONS "Phone access is Same Wi-Fi only"). Before giving a reason that names a part of the app, grep DECISIONS for it.

Quiz options too. On 2026-11-03 I marked "a draft PR" Recommended for API-4843's first PR. DECISIONS says a ticket's
PR opens ready, by the maintainer's own rule, so a second quiz was needed. An option that says how the app acts is
checked in DECISIONS before the quiz goes out.

How a ticket or PR moves comes from the specs too. On 2026-11-05 I asked where a ticket with a PR goes and marked a
PR step Recommended. dev/specs/ticket-states.md rule 3 already sends it to Not yours, and the maintainer asked whether
the design answers it. The specs, ticket-states.md and state-machine.md, are the source of truth. Read them before
such a quiz. A better idea changes the spec first.

For a Rust bug, a quiz option also says what the old app did. On 2026-11-03 I offered a plain comment for the
review's end. The old app posted nothing there (bin/watch-prs.py, since deleted), and the maintainer had to ask for the old way.
Read the Python twin before the quiz goes out.

Build states too. On 2026-11-03 I said parity check part 2 had not started, and that the runners were paused since
12:30. It had started at 12:50, and the pause was from the day before, on three lanes only. I had read a missing Rust
flight file as idle and cut the progress output short. Before saying what builds, read the lane's last
`[<lane>] start:` line in dev/state/queue.log and the whole Running now block.

Pictures too. Name the screen by its top bar before an agent's brief describes it. On 2026-11-03 I told the Errors
dig that both pictures showed the devboard. One showed the Errors link of PR Watch's own app.
A screen's parts too. On 2026-11-07 I briefed the fix-beside-ticket picture with the card's Session part and its
"on it 2 min" line, words from a build note of 2026-11-06. The Session part had been gone since 2026-10-13, and the
line read "with <session>". The agent found it, at ten minutes. Before a brief names a screen's parts, I grep the code
that draws them.
Seen twice that day. At 12:14 I briefed the settings-look picture with "the Spend less box". The box was the switch
"Read my plan's usage", and the words above it were plain text.

Versions too. Read the app's version at brief time, from its Info.plist and `ps`, never from an older dig. On
2026-11-03 at 16:18 I briefed the review-queue dig with v1.286.0, a fact from a dig at 15:40. The app had updated itself
to 1.287.0 at 15:48.

A topic's place too. On 2026-11-03 I told the maintainer a new topic came right after the open one. Fourteen older
waiting topics came first. The resume takes waiting topics oldest first, and "(after X)" names only the topic open
when one came. Count the older waiting topics before saying a place.

A ticket's kind too. On 2026-11-03 I called a story a subtask, from its folder path alone. Its export said story,
under an epic. Read the kind from the export before naming it.

A dig's questions too. On 2026-11-05 the tests-job dig asked whether to resume the tests job and whether its pause was
meant. DECISIONS "No work goes into the old Python app after the switch" had paused it on the maintainer's yes. Before
a dig's question reaches the maintainer, grep DECISIONS for its words. A question DECISIONS answers is a fact.

A leftover's harm too. On 2026-11-05 at 23:07 I said orders#180 needed Throw away only to tidy up, since the PR
was free. At 23:15 main moved, and its rebase failed on those leftover files in the same copy until the 25-minute
park. Before calling a leftover harmless, list every job that runs in that place, such as rebase, review, fix and check.

A missing test too. On 2026-11-05 I told the maintainer the Settings grid hover had no test. I had grepped test names
for "hover" and "tip", and the test was named "a cell of the effective settings lights up". Read the whole list of
test names before saying none covers a thing.

A fix's reach too. On 2026-11-05 at 19:17 I wrote that v1.298.0 ends the In review alert of a waiting review. It
changed only Review now. A push still moved the PR In review at once, as it had for #179. Before I say a fix ends an
alert, I list every way into that state.

A wait's cause too. On 2026-11-05 I named a topic review-mac-wait from the line "orders-179 waits for the Mac" in
dev/state/queue.log. That line was the dev runners' hold. The review waited for #179's own fix session, as
actions.log said. Why a review waits is read in actions.log.

A build's wait too. On 2026-11-07 from 05:20 to 12:46 I told the maintainer four times that the usage gate held new
builds at 8.1 % ahead. The gate was in mode share, which stops builds only at 90 % used, and `prw-dev run usage
--gate` exited 0. The "points" in gate.json count only in calendar mode. Before I say the gate holds a build, I run
that check.
A release's wait too. On 2026-11-06 at 10:02 I told the maintainer the usage gate held a release. The gate holds only
a new build's start, and the 3 h cut had held it. Why a release waits is read in `release.ts` and the cut lines of
dev/state/queue.log.

## Never assume a balance

Never assume a credit's total or remaining balance (API credit, cloud credit, usage credits). If it was not read from
its source this turn, say it is unknown and point to the page that shows it (Console Billing, claude.ai settings).
Never write an assumed figure into items, rows or charts ("left of $200").

**Why:** the maintainer, 2026-10-25, after I proposed "$196.60 left of $200": "never assume the credit total balance if
you don't know", with the Console's real "Remaining balance $132.51 of $200.00" (I had guessed $3.40 spent).

**How to apply:** numbers on spend come only from what this Mac counted (each session's total_cost_usd) or a screenshot
or page the maintainer gives, with its time.

Again 2026-11-08. At 20:01 I wrote "Your $20 is used up", because the spend since the purchase passed $20. At 20:36 the maintainer wrote "$11.16 left". Spend since a purchase is not the balance. Only the billing page, or the maintainer, gives it.

## Teach the options before the quiz

When a pick is between tools or terms the maintainer may not know, explain them first, in text above the quiz: what
each does in plain words, a Java peer they know (Thymeleaf, an annotation processor), each one's plus and minus, why my
pick, and when the other would win. Then the quiz, one line of gist per option.

**Why:** 2026-10-30, the quiz "minijinja (Recommended) or askama" came back "idk why you recommend 1 and why not, gotta
educate me". The explanation then settled it at once.

**How to apply:** never send a bare recommendation between names; the maintainer must be able to say why in a meeting.

## Look before asking

A question to the maintainer comes after the facts are checked: what the thing is, who made it, whether anything still
uses it, and a dry run where there is one.

**Why:** 2026-11-02 I asked whether to delete an "inbox draft"; they: "why are you asking me, did you investigate if it
is ok to delete?". It was a log line of an item queued a minute later and already shipped: nothing to delete.

**How to apply:** grep, read, dry-run first; then act when it is mine to do, or ask with the facts and a pick.

## While they drive: no quizzes

In backpack mode, while the maintainer drives, no AskUserQuestion: take my Recommended pick when it stays within what
they asked and can be undone, do it, and report in one line. Anything that cannot be undone or reaches outside waits.

**Why:** 2026-11-02 16:30, after I sent a "Ship it?" quiz on the week chart line: "I'm driving so switching to backpack
mode", "no quizzes", "ship what you can".

**How to apply:** a choice that would be a quiz becomes "Went with <pick>: <why>" in the reply; open choices that
cannot wait for my pick are kept for when they are back, listed in the hand-over.

Mode remote too, since 2026-11-03 18:34. No quizzes in mode remote until the maintainer asks something, such as how the progress is. A quiz stops the turn while they are away, so nothing else moves. A choice takes my Recommended pick when it stays within what they asked and can be undone, said as "Went with <pick>: <why>". Anything else waits for them and goes in the hand-over.

Asleep too. A turn the settle mod starts with "resume" is not the maintainer, and at night they are likely asleep. On
2026-11-06 at 02:50 I ended such a turn with a quiz on the ticket sessions' mode. The chat stood still until 09:20,
with a finished build's report and the stuck API-4849 unread, and the maintainer called it a wasted night. So a turn
that no message of theirs started gets no quiz. A choice that can be undone takes my pick. One that cannot, such as a
DECISIONS change, goes into the topic file and the hand-over, and I go on with the next waiting topic.

A hook holds this since 2026-11-06 (the dev chat added it). `dev-guard` refuses a quiz in mode night, remote or backpack. Remote also covers the daytime absence (one mode since 2026-11-06, the dev chat folded away into it).
It also refuses one on a turn the settle mod's "resume" started, until they type.

## Check a button works before asking them to press it

Before asking the maintainer to press a button, read the state the button checks (the PR open, the session alive).

**Why:** 2026-11-02 23:20 I asked them to press Stop on three stuck reviews; auth #279 was merged at 21:09 and Stop
refused it ("auth #279 is not an open PR"), costing them a second round.

**How to apply:** read `states` in ~/.pr-watch/pr-watch.db for each PR first; name the button per row that works.

A review's state too. On 2026-11-03 at 21:12 I told a teammate a review was running, from its pass row. Its session had
failed at 21:06. Read the session's state and its last report in the sessions table first.

The button itself too. On 2026-11-05 I asked the maintainer to press Stop on a subtask's card. Its state row and its
plan session said Stop would work, but the page drew no Stop at all, and they sent three screenshots. Before naming a
button, check that the page draws it on that row, from the code that draws it.

## A UX check runs on the final picture

A ux-check covers only the picture it was given. On 2026-11-06 at 13:20 the maintainer asked why the check missed
the cramped Move / Not now row. The check had run on the 12:48 picture. The build that followed moved that row on
its own, and nothing checked the new picture. So every build brief that changes a screen ends with a ux-check on
its own final picture, and I look at that picture before showing it.

Never point back at a question ("needs your yes", "the question above"). Ask it again in full, every time. On
2026-11-07 at 02:51 the maintainer missed one: "please never mention a question without repeating it, cause there's
a lot of text in the session".

Before I recommend a shape, I check in the code what each option really gives. On 2026-11-07 at 03:07 I said a
runner's Start would be the groom's manual run. It only starts the loop, which then waits for work. The maintainer
asked me to think at max effort, and that check reversed my pick.

Say only what I checked or started (2026-11-08 03:37 and 03:39). I said "neither needs you before Monday" from two State
lines, and an unanswered question was in one of the topics. I said a check was running that I had never started.
**How to apply:** before "nothing needs you", read each topic's open questions. Name a job as running only after I
started it.

A question about what a screen does gets an answer from that screen's code (2026-11-08 04:01). The maintainer asked
why a VIP makes a lane paused for usage "unpause". I answered with the runner's VIP rule twice. The real problem was
the devboard: its queue lost the pause line.
**How to apply:** for "why does X make Y", first find where Y is drawn and what makes it go. Then answer.

## A tag on every open question

Every question I ask in text gets a short tag of its topic and number, such as [chart-1] or [guard-2]. Questions from
two topics stay apart, and a reply such as "chart-1 yes" points at one. On 2026-11-08 at 11:22 the maintainer
answered "(1) yes, (2) ..." to the Errors record and guard questions. Two chart questions had come in between, so I
took the answer for the chart. They asked for "a pointer somehow, a tag or something".

**How to apply:** tag each question in text, in a quiz header too. When a reply lacks a tag, and two sets of questions
are open, I ask which set before acting.
