---
name: the-old-apps-files-stay-until-the-first-update
date: 2026-10-30
section: how-we-build
state: in force
---

# The old app's files stay until the first update after the switch, and prw's history starts empty (2026-10-30).

The switch release deletes nothing of the old app. Its LaunchAgent goes. Its JSON state, logs, records and leftovers
stay where they are. The first update after the switch deletes them, once. It runs on the first start of a prw newer
than the one that did the switch. So it works whichever release first carries the code. That is the rust-old-files
item, in the rust lane after rust-switch; its list holds 93 names. Until that update, going back to the previous
release works: its Install writes its LaunchAgent again and finds its old state where prw left it.
After it there is nothing to go back to. prw's history starts empty: a fresh `pr-watch.db`, and nothing is read
from the old JSON state. Then (2026-10-30): the switch carries over what you set per PR, once, into `pr-watch.db`.
That is wait marks, each PR's Auto-fix and Auto-push, and final marks on findings (quiz "Carry them over"). Only
history starts empty. prw reads presets, looks, the phone setting and Your instructions in place, and keeps the
clones at `<state folder>/checkouts/<repo>`. rust-old-files deletes the old files only after that copy. The switch
release's What's new says that older history stays in the old app's logs until that update. Never deleted:
`config.json` and its `.bak`, `pr-watch.db`, the Jira token, your skills and their edits, and a worktree that holds
work.
Why: the maintainer, 2026-10-30, quiz "a new update with no perceivable change": "At the next update" and "Start
empty". The first keeps the way back open while the switch is new, and the switch itself takes nothing away. The
second needs no import to write and test. It follows "historical consistency is not important" (2026-10-29, in
"PR Watch's backend is rebuilt in Rust beside the old app and switched in one go", whose evening Then says the old
JSON state, logs and records stay behind).
