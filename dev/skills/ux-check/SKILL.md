---
name: ux-check
description: Check a PR Watch screen design with a UX method before you propose or defend it. List the tasks, where on screen each need is noticed, the path to the control (clicks, measured px, what leaves the screen, what you must remember), the UX laws that bite, and a verdict table that goes into the proposal. Use when you are about to draw a mockup, change a screen spec or answer a design question for PR Watch's dashboard (My PRs cards, bands, My tickets, popups, the side chat, the menu-bar panel, the dev board), and whenever a placement or layout is questioned or you are about to defend one, even if nobody says "UX".
when_to_use: 'Before drawing a mockup, writing or changing a screen spec, answering "where should X go", "is A or B better", "why is the button there", comparing variants, or replying when the maintainer questions a layout. Also on "Jakob''s law", "Fitts", "heuristics", "usability", "cognitive walkthrough", "use cases for this screen".'
metadata:
  skill-docs-version: "10"
---

# UX check

A method for PR Watch's screens. It turns "I think it goes here" into a table the maintainer can check.

## Rules (they hold for every design answer)

1. **Start from the task, not the control.** List what the user is trying to do before you place anything.
2. **Measure, never assert.** A distance is a number from the mockup (`scripts/measure.py`), not "close" or "far".
3. **Where the eye is decides more than where the button is.** Ask what the user reads when the need appears, and
   whether it stays in view while they act. The Chat lesson (2026-10-22): the bar's Chat was 320–820 px away. That
   cost less than the chat opening away from criterion 9, because the user had to re-find it and type what it said.
4. **Name the law that bites, with its check answered.** Two to four laws, not a list of ten.
5. **Say where your choice is weaker.** Every verdict has a "weaker:" line. No line means you did not look.
6. **A question from the maintainer is a missing row.** Add the task or trigger they name and redo the verdict. Do not
   argue the old verdict.

## Steps

1. **Tasks.** List 3–7 things the user does on this screen. For each: how often (each PR, each day, rare) and how
   urgent (blocks a merge, can wait). Take them from real cases: the card's live data, events.log, the maintainer's
   words. Put the most frequent first; most of the value is in the top few (Pareto).
2. **Trigger.** For each task, where on screen the need is noticed: the element and its words. Then what the user is
   reading at that moment, and what they must keep in view to act (a criterion's text, a finding, a count).
3. **Path.** From the trigger to done, at each width the spec names (520, 1280, 1600 px):
   - the clicks and keys, as KLM steps (`references/walkthrough.md`);
   - the distance in px from the trigger to the control, measured, and the control's size;
   - what leaves the screen: covered by a popup or sheet, scrolled away, replaced;
   - what must be remembered across the step: words, numbers, which row it was.
4. **States.** For each control on the path, check loading, empty, typical, extreme (very long text, far more rows),
   error, stale and disabled. Then walk once with odd data: empty first visit, a hundred PRs, very long names.
   A state not checked is written "not checked", never a guessed pass. Details: `references/states-and-words.md`.
5. **Words.** List every sentence on screen that promises what the code does not do. Each is a bug, always in
   scope. Before each click ask "how would I know to click this without reading the code?" "You couldn't" is a
   finding. Every button and link must read as an action, not a tag or a status: it names what you get or where you
   go, and its shape and mark say it acts (writing-std's Screen text rule). A jump to another tab is a small button
   with the tab's own words and an SVG chevron ("My PRs ›"); ↗ is for what leaves the app; a popup that opens in
   place has no mark ("Steps"). Plain text with no shape or mark ("Map", "On My PRs", "All steps") is a finding. The
   maintainer, 2026-10-23: "is it a tag, or info label, or what", then "let's ditch the verb", "svg chevron: more
   simplistic yet recognizable as some button that gets you somewhere". Details: `references/states-and-words.md`.
6. **Laws.** Read `references/laws.md`. Pick the ones that bite on this path and answer their check question.
   For a new flow of several screens, also run the cognitive walkthrough in `references/walkthrough.md`.
7. **Verdict.** Fill the table below, with the states grid and the word findings under it. It goes into every
   proposal, above the mockup.

## The verdict table

```
| Task (how often) | Trigger: where it is noticed | Path: clicks · px · leaves screen · remember | Law | Verdict |
|---|---|---|---|---|
| Answer a finding (most reviews) | AC 9's entry, opened Review | Ask › · 1 click · <px measured> · nothing · nothing | Recognition over recall | Best. Weaker: no sign at rest |
```

One row per task and option. The Verdict cell says best, fine or weaker, then "Weaker:" and the cost in one phrase.
Under the table, one line: what would change the verdict (a task becoming more frequent, a narrower width).

## Defend a choice honestly

- Lead with the table, not the opinion.
- State the weak side with its number ("hidden at rest: a first-time user may never find it").
- Compare against the best rival, not a straw one. If the rival wins a row, say so.
- If you did not measure something, say "not measured" in the cell. Never fill it from memory.

## Measuring

```bash
.claude/skills/ux-check/scripts/measure.py <mockup.html> --width 1600 'text:AC 9=>text:Ask ›' 'text:AC 9=>text:Chat'
```

It prints the centre-to-centre distance, the target's size, Fitts's index of difficulty in bits and whether the target
meets 24 × 24 px. `text:<words>` finds the element whose whole text is those words. The page runs in headless
Chrome with its own scripts. Run it once per width.

Grouping (Law of proximity): `'<band A> >> .card<><band B> >> .card'`, each band a selector from the mockup.
It prints the gap between the two bands, the largest gap between cards inside one, and the ratio. It passes at 2 or
more. Off a PNG, give the cards' boxes: `- 'box:x,y,w,h;x,y,w,h<>box:…'`. `--self-test` checks the script.

- A sheet of screenshots (an HTML page of `<img>`) has no elements to measure. Measure on the page the sheet's own
  script shot, or read px off the PNG: the mockup PNGs are 2x, so halve what you read. A ratio needs no halving.
- Contrast: `/usr/bin/python3 dev/pictures/shoot.py --theme <t> --scan` from the repo folder lists text under 4.5:1.

## Fits with the house rules

The check runs first. Then the rules in `dev/memory/` still hold:
- calm-cards: each thing once, one click opens one thing;
- card-structure: the state sentence first, blue › folds;
- no-pills, design-tokens, look-direction (look A);
- preview-before-visual-builds: a mockup before a build;
- settle-before-queue: the table and the mockup go in the reply, the item is queued after a yes;
- tour-follows-features: a moved control moves its tour stop.

When a law and a house rule disagree, the house rule wins and the table says so.

## Gotchas

- **Arguing distance alone.** 320 vs 820 px is about 1.3 bits on Fitts's scale. KLM counts both as one point (1.1 s).
  The big costs are a mental step (1.35 s each), retyping context (0.2–0.28 s a character) and re-finding a row.
- **Counting clicks only.** Three clear clicks beat one that needs thought (Krug's second law). Count the thinking.
- **Hover-only controls.** They have no sign at rest and do not exist on touch. Say so in "Weaker:" and say what
  shows them on a phone.
- **A popup over what the user needs.** A modal hides the text the user must answer about. Prefer a pane beside it
  (a side sheet that keeps the card usable) when the task needs both in view.
- **Jakob's law, wrong peers.** PR Watch's users spend their day in GitHub, Jira, Slack and the IDE. Compare with
  those, not with shopping sites.
- **Laws as decoration.** A law with no check answered and no number is noise. Cut it.
- **A 24 px target is the floor, not the goal.** WCAG 2.5.8 allows smaller with spacing; inline text links are exempt.
  Frequent controls aim higher (44 px is the AAA level).
- **Only the maintainer as the user.** Run the first-look persona too: a colleague who has never seen the page
  ("crowded" came from one, 2026-10-22).
