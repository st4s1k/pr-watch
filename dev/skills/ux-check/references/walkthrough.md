# Cognitive walkthrough and KLM

Read this at step 3 (KLM for the path) or step 6 (a walkthrough for a new flow of several screens).

## The walkthrough

Walk one task step by step as one named user. At each step, ask the four questions (NN/g):

1. Will users try to achieve the right result?
2. Will users notice that the correct action is available?
3. Will users associate the correct action with the result they're trying to achieve?
4. After the action is performed, will users see that progress is made toward the goal?

Any "no" fails the step. Write the step, the question that failed and why. Then fix the step, not the user.
Source: https://www.nngroup.com/articles/cognitive-walkthroughs/

Users to walk as:
- **The maintainer.** Knows PR Watch. Window 1600 px wide (also 1280, and 520 on the phone). Mouse and keyboard.
- **A first-look colleague.** Has never seen the page. Knows GitHub, Jira and Slack. Reads the card cold.

## KLM cheat line

Time is the sum of the steps (Card, Moran and Newell, 1980):

```
K key 0.2 s (55 wpm; 0.28 s at 40 wpm) · P point with the mouse 1.1 s · B button press 0.1 s
H hand between keyboard and mouse 0.4 s · M think before an action 1.35 s · R wait for the system: measure it
```

Put an M before each command chosen and each typed command, not before keys inside typed text or steps that follow
without a decision. KLM is for an expert with no errors: use it to compare two paths, not to promise a time.
Pointing is one P whatever the distance; Fitts's law (laws.md) splits that P when distances differ a lot.
Sources: https://doi.org/10.1145/358886.358895 · https://en.wikipedia.org/wiki/Keystroke-level_model

## Worked example: answer a finding you disagree with on #120

**Task.** The review says criterion 9 is partly met. You think it is met. You want to tell the PR's session why.
How often: most reviews have one or two such findings. Urgent: it blocks the next round.

**Trigger.** You opened the Review row ("AC 8 of 10 met · 1 out of scope ⌄"). You are reading AC 9's entry: what it
says, then its file and test. The need appears here, with AC 9's words in front of you. To answer you need those
words, and the finding's, in view.

**Option A: Chat in the bar.**
1. Find Chat. It sits in the bar below the opened review, 320–820 px down from AC 9. The more criteria are open,
   the further down it is; at 1280 px it can be off screen. M + P + B = 2.55 s, plus a scroll when it is off screen.
2. The chat opens beside the card with an empty draft. You must say what you are answering. M to recall it, or a
   look back to re-find AC 9 if it scrolled. Then H and type the reference ("About AC 9, the finding on the retry
   test:", about 40 characters). M + H + 40 K = 1.35 + 0.4 + 8.0 = 9.75 s.
3. Type the answer itself: the same in both options, left out.
Total before the answer: about 12.3 s, more with a scroll. Working memory: AC 9's words and the finding, held
across the switch.

Walkthrough: step 1 fails question 3 for the first-look colleague. "Chat" in the bar reads as the ticket's chat,
not as "answer this finding". Step 2 fails question 2 at 1280 px when AC 9 has scrolled away.

**Option B: Ask › on the row.**
1. Ask › shows on AC 9's entry on hover or focus, in its right column. M + P + B = 2.55 s. Distance from the start of
   AC 9's words: not measured; the right column puts it at roughly the same range as the bar's Chat.
2. The chat opens in the side column's place. The card does not move; AC 9 stays in view. The draft starts with
   AC 9 quoted, with its ×. H = 0.4 s.
Total before the answer: about 3 s. Nothing to remember: the quote carries it.

Walkthrough: step 1 fails question 2 for the first-look colleague. Ask › has no sign at rest, so they must hover to
find it. On touch it shows only on the opened row.

**Fitts check.** For a 20 px target, 320 px is 4.1 bits and 820 px is 5.4 bits. Ask › in the right column is in the
same range. The pointing cost is close in both options. The difference is the 40 typed characters, one mental step
and the re-find: about 9 s, against about 1 bit of pointing.

**Verdict table.**

| Task (how often) | Trigger | Path: clicks · px · leaves screen · remember | Law | Verdict |
|---|---|---|---|---|
| Answer a finding (most reviews) | AC 9's entry, opened Review | A: Chat in the bar · 320–820 px · AC 9 may scroll away · AC 9 and the finding · ~12 s | Recognition over recall; working memory | Weaker. Weaker: retypes context, may lose AC 9 |
| Answer a finding (most reviews) | AC 9's entry, opened Review | B: Ask › on the row · not measured, same range · nothing · nothing · ~3 s | Proximity; natural mapping; recognition | Best. Weaker: no sign at rest, one more link per row |
| Ask about the ticket (rare) | anywhere on the card | A: Chat in the bar · 1 click · nothing · nothing | Hick's law (one Chat, not one per row) | Fine. Keep the bar's Chat for this |

What would change it: if most chats were about the ticket as a whole, not one row, the bar's Chat alone would do.
The lesson: the button's place mattered less than the chat opening beside what you read, with it quoted.
