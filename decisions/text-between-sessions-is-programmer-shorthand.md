---
name: text-between-sessions-is-programmer-shorthand
date: 2026-12-09
section: how-we-build
state: in force
---

# Text that only sessions read is written in programmer shorthand, and every rule keeps its why (2026-12-09).

Only the dev tools' unattended sessions use it, because they never talk with the developer. The app does not change, so its code, its skills, its sessions and the prw command stay as they are. Shorthand goes in two places. The first is the runner notes in `dev/runner/`. The second is the plans and the other notes that one such session leaves for the next. It means short forms such as impl, cfg, deps and x3, arrows, `file.rs:224`, `key: value` lines, and no filler words. Each rule keeps its why in short form.

Text a person may read stays plain English under the writing standard. That covers the dev chat's replies, its briefs to agents and its topic files, since the maintainer reads them. It also covers park questions, commit messages, CHANGELOG, the dev tools' logs, queue items, DECISIONS, docs and screen text. Every session that PR Watch runs for its user stays plain too, and so does PR and Jira text. Queue items keep "A queue item is a prompt for an agent: shape counts, word count does not".

A rewrite keeps the meaning and the intent. It lists every rule and its why before and after. Then a fresh session expands the shorthand back to plain English, and the two lists must match. The old text stays in git.

Why: on 2026-12-09 the maintainer asked to cut the tokens of an item, not to move to a weaker model (topic item-tokens). One instruction took 87 tokens in shorthand and 115 in our STE English. The model knows shorthand already, so it needs no key. A made-up code took 70, but every session would read its key on every turn. The maintainer: "just make sure meaning and intent isn't lost", then "make sure it is used only in sessions that don't interact with the developer directly", "and only dev tools", "don't touch the app".
