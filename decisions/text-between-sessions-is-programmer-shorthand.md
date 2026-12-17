---
name: text-between-sessions-is-programmer-shorthand
date: 2026-12-09
section: how-we-build
state: in force
---

# Text that only sessions read is written in programmer shorthand, and every rule keeps its why (2026-12-09).

The maintainer and the dev chat talk plain English. The dev chat and the dev tools talk shorthand, and the dev chat translates what must reach the maintainer.

- Shorthand: runner notes in `dev/runner/`, plans, item bodies, park questions, agent reports, and the dev chat's briefs and topic notes. It uses short forms such as impl and x3, `file:line`, `key: value` lines and no filler words.
- Plain English: the dev chat's replies, item titles, commits, CHANGELOG, logs, DECISIONS, docs and screen text.
- The app does not change.
- A rewrite keeps every rule and its why. A fresh session expands the new text back, and the rule lists before and after must match.

Why: the maintainer asked on 2026-12-09 to cut the tokens of an item without a weaker model (topic item-tokens). One instruction took 87 tokens in shorthand and 115 in our STE English, and the model needs no key for shorthand.

Then (2026-12-09, topic item-tokens): the dev chat's own notes are shorthand too. It rereads them after every clear, and the maintainer hears its recap of them. They are the memory notes and their index, the topic files, the hand-over, `away.md` and `handover-agy.md`. The maintainer's words in them stay as said. A rewrite says each idea once and keeps every rule, its why and its date.

Then (2026-12-17): the notes in this repo no longer keep the maintainer's words as said. They give the essence (see "No file in the repo quotes the maintainer or describes them as a person (2026-12-17)").
