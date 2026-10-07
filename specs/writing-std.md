# writing-std: one skill with every writing standard, for everything written for people

The maintainer (2026-10-07): "I want plain simple english universal rules applied to all things relating to
communication, comments, tickets, descriptions, etc. it has to be easy to understand", then "and best practices
from textstd applied where relevant", then "plain english might be a duplicate for simple message, can you make a
writing-std skill containing all the standards and used where relevant", then "there's more than one
standard, so how about we just call it writing-std" (the comparison sheet: `mockups/textstd/textstd.png`: Simplified Technical
English, plain language ISO 24495, Microsoft and Google style, Diátaxis, a reading grade).

## The skill

`skills/writing-std/` in the PR Watch repository, shipped like the other skills. It replaces simple-message:
everything simple-message holds moves in (its rules, the shape of one item, its formats, anti-patterns and every
learned rule, word for word), so there is one place for writing rules and no duplicate. Its SKILL.md holds, in
order: the rules for every text (below), the practices by kind of text, then Learned rules (simple-message's, and
new ones go there). Its description takes simple-message's triggers ("write a jira comment", "a message for the
architect", "make it simple", "explain it to someone out of context") and adds "PR description", "ticket text",
"docs", "screen text" and "rewrite this plainly". It can be called on a file: `/writing-std <file>` rewrites the
text to the rules and runs the check.

simple-message stays one release as a three-line pointer ("This moved to writing-std; use that.") and goes when
the maintainer says so (never removed by a build on its own).

Written in our own words. Nothing is copied from ASD-STE100 or ISO 24495 (the first is given out by request only and
may not be passed on).

## For every text

1. Say the point first: what the reader must know or do.
2. One idea per sentence: at most 20 words for an instruction, 25 for anything else.
3. Use everyday words. If a term is needed, explain it in five words the first time.
4. One word for one thing, every time. A "finding" never becomes an "issue".
5. Write active and name who does what: "the review skips the file", not "the file is skipped".
6. Use verbs, not nouns made from verbs: "decide", not "make a decision".
7. Never stack more than three nouns.
8. Talk to the reader as "you".
9. For a problem, say what happens now, then what should happen.
10. Put steps in a numbered list, one action each. A warning comes before its step.
11. Join ideas with words (because, but, so, if), not colons or dashes.
12. Cut whatever doesn't change what the reader does: history, hedging, apologies.
13. Write names, keys and values exactly as the reader would search for them, in backticks.

## By kind of text (only where it applies)

- **Steps and instructions** (Simplified Technical English): each step starts with its verb ("Open", "Run",
  "Select"); one action per step; a warning or a condition comes before the step, never after it.
- **Screen text** (Microsoft and Google style): a button or link says what it does ("Delete branch", never "OK");
  an action keeps its name through the flow (the button "Push", then "Pushed"); sentence case; an error says what
  happened and what to do next, never sorry; an empty view says what to do first; name a control exactly as the
  screen shows it.
- **Messages, PR comments, Jira comments** (plain language, ISO 24495, and all of simple-message): write for a
  reader with no context; the ask first; each problem as what happens now and what is expected; end with who must
  do what; the Jira and Slack formats and the shape of one item as simple-message has them.
- **PR descriptions**: what changes for the user or the system first, then how, then how it was tested; no story
  of the work.
- **Tickets**: the behaviour as Given / When / Then with real numbers (write-ticket keeps its own template).
- **Docs** (Diátaxis): each page is one kind, never mixed: a tutorial (learn by doing), a how-to (one task), a
  reference (facts to look up) or an explanation (why it works this way).
- **Where a rule gives way** (found by the ticket board, 2026-10-07, its lines approved by the maintainer): a line
  other scripts read word for word stays as it is (`ALL CHECKS PASSED`); a plain-text screen such as a pane writes
  names exactly but without backticks, because it would show them (rule 13); " · " between facts on one row lays
  out the row and joins no ideas (rule 11).

## The check

`skills/writing-std/check.py <file>`: prints each sentence over 25 words with its line (a sentence ends at a full
stop, question mark or exclamation mark; a colon or semicolon does not end it), and the text's reading grade
(Flesch–Kincaid: the school years a reader needs). The aim is grade 8 or under. The grade is a guide: plain words
matter more than the number. Code blocks, URLs and quoted text are skipped.

## Who points at it

Each skill that writes for people says in one line, at the top of its writing part: "Write to the writing-std
skill." Then it drops the generic rules it repeated, and keeps only its own: templates and steps.

- In this repository: pr-review (its "Follow the simple-message skill" line, PR comments, triage notes), jira-ticket
  (comments, WORK.md text a person reads), bin/setup.py's skill list and docs/reviews/README.md (the skill's name and
  one line).
- The maintainer's own skills, outside the repository (done by the pr-watch-dev session once this ships):
  write-ticket, ticket-briefing, ticket-workflow (PR descriptions, push comments; it names simple-message in four
  places), sprint-refinement (one place).
- The release notes. The maintainer, 2026-10-08: "release notes should use writing-std skill". In pr-watch-tools,
  runner/prompt.md step 5 has build sessions write the CHANGELOG section to the skill. runner/ship.py refuses the
  section while the build's own check.py finds a sentence over 25 words. Past sections are not checked. Then the
  pr-watch-dev session adds one line to the note at the top of CHANGELOG.md: each entry is written to the
  writing-std skill.

## Displays: mods and what skills print

The maintainer, the same day: "you can apply those standards to the mods as well and skills, their outputs or
displays". Every text a mod draws (panes, bands, status lines, toasts, its /commands' output) and every line a
skill's script prints for a person (errors included) follows the rules for every text and the screen-text practices.

- In this repository: the shipped skills' scripts (pr-review, jira-ticket, check-reference and the moved
  simple-message parts): their printed lines, in this item.
- The dev board (pr-watch-tools/devboard): its own item in the tools' queue.
- The ticket board (~/Workspace/ticket-board): asked of its own session.
- The maintainer's skills outside the repository (create-mod, create-skill, get-usage, and the writing skills above):
  create-mod and create-skill get one rule, "Every text the mod or skill shows or prints follows writing-std",
  so new ones start right; done by the pr-watch-dev session once this ships.

## Tests

- check.py finds a 26-word sentence and passes a 25-word one; a sentence with a colon or semicolon counts as one;
  a code block and a URL are skipped; the grade of a known text is within 1 of the published Flesch–Kincaid value.
- Each shipped writing skill names writing-std once and no longer repeats rule 2 or rule 11.
- Every learned rule of simple-message is in writing-std, word for word (a test compares the bold lines).
- No shipped file names simple-message except its own pointer.
