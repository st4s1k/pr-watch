---
name: open-channel-no-longer-ships-with-pr-watch-a-copy
date: 2026-10-05
section: product
state: in force
---

# open-channel no longer ships with pr-watch; a copy installed before stays yours.

pr-watch carries each finding's
thread itself (above), so the skill left `skills/`. An Install installs none. No update merges, backs up or removes
the copy an older version installed (`skillsync.RETIRED`), and it goes when the maintainer deletes it. Its registry
and the channels other sessions opened stay in `<state_dir>/channels/`; only pr-watch's own PR channels were closed,
once.
Why: on 2026-10-05, the maintainer confirmed removing channels from PR Watch while keeping the channels skill globally. They avoided rushing deletions and dropped the earlier rule keeping all app components in the repo.
