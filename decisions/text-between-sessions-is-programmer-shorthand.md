---
name: text-between-sessions-is-programmer-shorthand
date: 2026-12-09
section: how-we-build
state: in force
---

# Text that only sessions read is written in programmer shorthand, and every rule keeps its why (2026-12-09).

The runner notes in `dev/runner/`, plans, briefs to agents, session reports and the dev tools' logs use programmer shorthand. That means short forms such as impl, cfg, deps and x3, arrows, `file.rs:224`, `key: value` lines, and no filler words. Each rule keeps its why in short form. Text a person reads stays plain English under the writing standard. That covers replies to the maintainer, item titles, DECISIONS, docs, screen text, and PR and Jira text. Queue items keep "A queue item is a prompt for an agent: shape counts, word count does not".

A rewrite keeps the meaning and the intent. It lists every rule and its why before and after. Then a fresh session expands the shorthand back to plain English, and the two lists must match. The old text stays in git.

Why: on 2026-12-09 the maintainer asked to cut the tokens of an item, not to move to a weaker model (topic item-tokens). One instruction took 87 tokens in shorthand and 115 in our STE English. The model knows shorthand already, so it needs no key. A made-up code took 70, but every session would read its key on every turn. The maintainer: "just make sure meaning and intent isn't lost".
