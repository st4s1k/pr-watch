# Plain English: one rule set for everything written for people

The maintainer (2026-10-07): "I want plain simple english universal rules applied to all things relating to
communication, comments, tickets, descriptions, etc. it has to be easy to understand", then "and best practices
from textstd applied where relevant" (the comparison sheet: `mockups/textstd/textstd.png`: Simplified Technical
English, plain language ISO 24495, Microsoft and Google style, Diátaxis, a reading grade).

## The skill

`skills/plain-english/` in the PR Watch repository, shipped like the other skills. Its SKILL.md holds the rules
below, in these words or shorter. It loads whenever a skill or a session writes text a person will read. It can also
be called on a file: `/plain-english <file>` rewrites the text to the rules and runs the check.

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
- **Messages, PR comments, Jira comments** (plain language, ISO 24495): write for a reader with no context; the ask
  first; end with who must do what.
- **Tickets**: the behaviour as Given / When / Then with real numbers (write-ticket keeps its own template).
- **Docs** (Diátaxis): each page is one kind, never mixed: a tutorial (learn by doing), a how-to (one task), a
  reference (facts to look up) or an explanation (why it works this way).

## The check

`skills/plain-english/check.py <file>`: prints each sentence over 25 words with its line (a sentence ends at a full
stop, question mark or exclamation mark; a colon or semicolon does not end it), and the text's reading grade
(Flesch–Kincaid: the school years a reader needs). The aim is grade 8 or under. The grade is a guide: plain words
matter more than the number. Code blocks, URLs and quoted text are skipped.

## Who points at it

Each skill that writes for people says in one line, at the top of its writing part: "Write to the plain-english
rules." Then it drops the generic rules it repeated, and keeps only its own: formats, templates and learned rules.

- In this repository: pr-review (PR comments, triage notes, review records), simple-message, jira-ticket (comments,
  WORK.md text a person reads). simple-message's learned rules all stay.
- The maintainer's own skills, outside the repository (done by the pr-watch-dev session once this ships):
  write-ticket, ticket-briefing, ticket-workflow (PR descriptions, push comments), sprint-refinement.

## Tests

- check.py finds a 26-word sentence and passes a 25-word one; a sentence with a colon or semicolon counts as one;
  a code block and a URL are skipped; the grade of a known text is within 1 of the published Flesch–Kincaid value.
- Each shipped writing skill names plain-english once and no longer repeats rule 2 or rule 11.
