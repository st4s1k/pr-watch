---
name: the-old-apps-files-stay-until-the-first-update
date: 2026-10-30
section: how-we-build
state: retired
---

# (Retired 2026-12-22) The old app's files stay until the first update after the switch, and prw's history starts empty (2026-10-30).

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
Why: on the 2026-10-30 quiz, the maintainer chose to clean up at the next update and start empty. The first keeps the way back open while the switch is new, and the switch itself takes nothing away. The second needs no import to write and test. It follows the 2026-10-29 choice that old logs stay behind ("PR Watch's backend is rebuilt in Rust beside the old app and switched in one go"). That entry's evening Then leaves old JSON state, logs and records behind.
Retired 2026-12-22: the move is done and its code is gone. v1.273.0 made the switch on 2026-10-31, and v1.274.0 deleted
the old files that evening. The crate `prw-switch`, `install --switch` and `install --old-files` went. Nothing replaced
them.
