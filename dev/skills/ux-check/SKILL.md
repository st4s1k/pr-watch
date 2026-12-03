---
name: ux-check
description: UX method for a PR Watch screen design before you propose or defend it.
when_to_use: 'Before drawing a mockup, changing a screen spec, "where should X go", "is A or B better", comparing variants, a questioned layout. Jakob''s law, Fitts, heuristics, usability, use cases. Also a visual review: polish, padding, contrast, "does it look right", a screen in every theme.'
metadata:
  skill-docs-version: "10"
---

# UX check

A method for PR Watch's screens. It turns "I think it goes here" into a table the maintainer can check.

Write the table and the verdict by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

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
   Then count words. Strike each word a glance does not need: a value its band or heading already says, a fact said
   twice in two lines, a unit the column makes plain, a word an icon carries (the word goes to the hover). A screen
   that reads as a wall of text is a finding even when each line is true. The maintainer, 2026-12-03, on My tickets:
   "it's too dense in text overall, I hoped UX would catch that".
6. **Look.** Judge the picture before the words. Open it at 1x in a light and a dark theme of each family (the
   component sheets, or render them). Each of these is a finding:
   - Parts: in a 3-second glance, can you name the parts? A head that is not taller, bolder or shaded against its
     rows is a finding. So is a label and its value in one weight and colour.
   - Contrast: text under 4.5:1, or a control's edge (an off toggle, a field, a button) under 3:1, in any theme.
   - One job per colour: a button, a link and a status in one colour cannot be told apart.
   - Spacing: rows use the theme's padding; the gap between groups is at least twice the gap inside one. A
     clipped row or line is a finding.
   - Alignment: columns line up row to row, and the left edge does not zigzag.
   - Relevance: a button on every row that the top tasks do not use goes to hover, a menu or Detail.
   - Same part, same look: one component with another height, corner or fill on another screen.
   The maintainer, 2026-12-03, on Settings › Repos & rules in light: "just a blob of text for me, everything blends
   in nothing discernable", then "this what ux skill was supposed to pick up on".
7. **Laws.** Read `references/laws.md`. Pick the ones that bite on this path and answer their check question.
   For a new flow of several screens, also run the cognitive walkthrough in `references/walkthrough.md`.
8. **Verdict.** Fill the table below, with the states grid, the word findings and the look findings under it. It goes into every
   proposal, above the mockup.

## The verdict table

```
| Task (how often) | Trigger: where it is noticed | Path: clicks · px · leaves screen · remember | Law | Rule | Verdict |
|---|---|---|---|---|---|
| Answer a finding (most reviews) | AC 9's entry, opened Review | Ask › · 1 click · <px measured> · nothing · nothing | Recognition over recall | An action sits at the end of the thing it acts on | Best. Weaker: no sign at rest |
```

One row per task and option. The Verdict cell says best, fine or weaker, then "Weaker:" and the cost in one phrase.
Under the table, one line: what would change the verdict (a task becoming more frequent, a narrower width).
The Rule cell names the rule of `dev/specs/design-system.md` the choice follows.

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

## Fits with the house rules

The check runs first. Then the rules in `DECISIONS.md` and `dev/memory/` still hold:
- the look rules are `dev/specs/design-system.md`, read before step 1. A case it has no rule for takes its area's
  outside system, and the table says so;
- queuing (memory): a mockup before a build; the table and the mockup go in the reply, the item is queued after a yes;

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
- **Judging from code or one theme.** A verdict with no picture in a light and a dark theme is not done. The
  Darcula and light screenshots of 2026-12-03 showed ten defects that no table had.
- **Only the maintainer as the user.** Run the first-look persona too: a colleague who has never seen the page
  ("crowded" came from one, 2026-10-22).
