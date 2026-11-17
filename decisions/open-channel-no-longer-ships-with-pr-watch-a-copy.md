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
Why: the maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup? move the
channels to my global skills and leave them there"; and no rushed deletes (2026-10-05: "let's not rush with deleting
stuff"). Before: "if it will be a part of this app it should be a part of the repo".
