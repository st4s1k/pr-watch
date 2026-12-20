---
name: no-file-in-the-repo-quotes-the-maintainer
date: 2026-12-17
section: how-we-build
state: in force
---

# No file in the repo quotes the maintainer or describes them as a person (2026-12-17).

A note, decision, spec, doc, changelog line or commit gives the essence of what the maintainer said, in our own words, with the date. It holds no quote. It says nothing about the person, such as their job, money, hours or home.

The exact words stay in three places outside this repo. They are a queue item's Confirmed line, the message carried over a clear, and a waiting topic's file.

Why: the repo is public, and no session needs a quote or a personal fact to build or run PR Watch. The maintainer asked for it on 2026-12-17.

Was: the notes kept the maintainer's words as said ("Text that only sessions read is written in programmer shorthand, and every rule keeps its why (2026-12-09)"), and a new decision had a Why line with their quote (`AGENTS.md`).

Then (2026-12-20): the pre-commit hook refuses any staged markdown line with a new quote of the maintainer. The commit-msg hook refuses one in a commit message. `prw-dev run strings` scans tracked markdown files outside test folders for quotes of the maintainer. Both pre-commit and notes landing strip `originSessionId:` and `modified:` from `dev/memory/*.md` frontmatter.
