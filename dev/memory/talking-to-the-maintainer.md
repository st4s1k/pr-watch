---
name: talking-to-the-maintainer
description: "How to talk to the maintainer: debate first, a quiz to settle, every question answered, items by title, pictures with paths, claims checked, no assumed balances"
metadata:
  node_type: memory
  type: feedback
  originSessionId: e7ff8c95-60d8-48a0-a58d-ee8d61cf7425
  modified: 2026-10-27T09:52:15.377Z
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
  The maintainer, 2026-10-24: "if you need decisions give me a quiz", after a prose answer that ended with an open
  question.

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

## Pictures come with full paths

When I show a picture (mockup, screenshot) or any file, the reply also lists each one's full absolute path, one per
line, so the maintainer can click it in the terminal. SendUserFile alone is not enough.

**Why:** the maintainer, 2026-10-26, after mockups went only through SendUserFile: "can you open them", then "you give
me links always".

**How to apply:** with every SendUserFile (and every mention of a picture), put the absolute paths in the text too.
And open each new mockup on screen yourself (`open <png>`) when you present it: 2026-10-27, "you didn't open the
mockup". Again 2026-10-31, after a quiz that gave only a path: "you didn't show me what's drawn". So: `open` it and
SendUserFile it (display render) BEFORE the quiz that asks about it, every time.

## Check an agent's claim before relaying it

Before relaying what a mockup agent says about its picture ("A sits next to the ticket key"), open the picture and check it.

**Why:** 2026-10-23 I relayed "A is next to the key"; the maintainer asked "A is next to the ticket key?" and it was not: the buttons sat at the top right. A wrong relay costs a round trip and trust.

**How to apply:** Read the PNG, describe each option by where it really is, then give the pick. Same for any agent's cause or count: see it in the file or log first.

My own claims too: a place in a queue, a state, "it's running". 2026-10-27 I said the JSON queue item was "first in tools" from its `Pinned: first` line; the board showed it 11th ("first in tools huh?"): the pin reader had taken an earlier "Pinned:" mention. Read what the board or the order code says, not the item's text, before stating a place.

Reasons too: 2026-10-30 I gave "Tailscale points at that port" as the saved port's reason, but Tailscale had been removed long before (DECISIONS "Phone access is Same Wi-Fi only"). Before giving a reason that names a part of the app, grep DECISIONS for it.

## Never assume a balance

Never assume a credit's total or remaining balance (API credit, cloud credit, usage credits). If it was not read from
its source this turn, say it is unknown and point to the page that shows it (Console Billing, claude.ai settings).
Never write an assumed figure into items, rows or charts ("left of $200").

**Why:** the maintainer, 2026-10-25, after I proposed "$196.60 left of $200": "never assume the credit total balance if
you don't know", with the Console's real "Remaining balance $132.51 of $200.00" (I had guessed $3.40 spent).

**How to apply:** numbers on spend come only from what this Mac counted (each session's total_cost_usd) or a screenshot
or page the maintainer gives, with its time.

## Teach the options before the quiz

When a pick is between tools or terms the maintainer may not know, explain them first, in text above the quiz: what
each does in plain words, a Java peer they know (Thymeleaf, an annotation processor), each one's plus and minus, why my
pick, and when the other would win. Then the quiz, one line of gist per option.

**Why:** 2026-10-30, the quiz "minijinja (Recommended) or askama" came back "idk why you recommend 1 and why not, gotta
educate me". The explanation then settled it at once.

**How to apply:** never send a bare recommendation between names; the maintainer must be able to say why in a meeting.
