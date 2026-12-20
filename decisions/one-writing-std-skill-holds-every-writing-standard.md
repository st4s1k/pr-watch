---
name: one-writing-std-skill-holds-every-writing-standard
date: 2026-10-07
section: product
state: in force
---

# One writing-std skill holds every writing standard; every writer of text people read points at it in one line and checks its new text with `prw writing check`.

`skills/writing-std/` has 13 rules for every text. It has the practices by kind of text (steps, screen text, messages
and comments, PR descriptions, tickets, docs). It has all of simple-message word for word but its Jira details, and
`check.py` (sentences over 25 words, the reading grade). pr-review and jira-ticket say "Follow the `writing-std`
skill" once and keep their own templates, steps and details. For jira-ticket these are the ticket folder for a
comment's file and the status comment's template. What the shipped skills' scripts print follows the same rules.
writing-std knows rules, not its users. It names no skill, no script outside its folder and no config key, and has no
`config.sh`. simple-message stays one release as a three-line pointer and goes on the maintainer's word, never by a
build alone. It is written in our own words, and nothing is copied from ASD-STE100 or ISO 24495.
Why: the maintainer (2026-10-07): "I want plain simple english universal rules applied to all things relating to
communication, comments, tickets, descriptions, etc.", "plain english might be a duplicate for simple message, can you
make a writing-standard skill containing all the standards and used where relevant", "there's more than one standard,
so how about we just call it writing-std", and "you can apply those standards to the mods as well and skills, their
outputs or displays". Then (2026-10-08): "why does writing-std know about it's usages, isn't it hard coupling?", and
"yes" to moving each user's details out of it.
Then (2026-11-03): every skill, prompt and program that writes markdown or other text people read names writing-std in
one line. Before a text is posted or saved, its new part goes through `prw writing check`, and the writer fixes each
sentence it flags. Fixed text in the app's code has a test that runs the check. Copied text (error lines, the
maintainer's own words, a session's screen) is never refused, so no runner loses an item. Older text is not rewritten.
Was: a skill that writes for people points at it in one line. Why: on 2026-11-03 the maintainer asked that every
markdown writer follow writing-std, so its files are easy to read. A quiz picked naming it plus the check over either
one alone (items writing-std-check-before-it-leaves, dev-writers-name-writing-std, ship-docs-checks-with-prw,
rust-fixed-words-pass-writing-check).

Then (2026-12-20): the 2026-11-03 exception that left copied words and older text untouched no longer holds for quotes of the maintainer in repo files.
