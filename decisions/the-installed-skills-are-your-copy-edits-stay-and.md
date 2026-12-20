---
name: the-installed-skills-are-your-copy-edits-stay-and
date: 2026-10-06
section: product
state: in force
---

# The installed skills are your copy: edits stay, and an update merges them with the new release.

Each skill is a
copy in `<state_dir>/skills/<name>`, linked from `~/.claude/skills/<name>`; the release's files it came from wait in
`<state_dir>/skills-base/` as the merge base. A file both changed on the same lines keeps yours active and puts the
release's next to it as `<file>.new`, until you delete it. Errors says so once. Older folders in `skill-edits/` are
not put back by themselves.
An edit taken into the repo is recorded as the installed file's sha256 in `skills/.taken.json` (`bin/skilltaken.py
record`), by the build that took it in. It holds hashes only, no text. At an update such a file takes the release's
copy quietly, yours kept in `skill-edits/<time>-taken/`, with no Errors line. A real clash is a `.new` not taken in,
or an edited script that no longer parses while the release's copy does. It goes to the session that made the edit,
found in Claude Code's logs. The question goes in a file in `<state_dir>/channels/`, sent by the messenger. The
session answers there with SETTLED or ASK-MAINTAINER. With no live session, no answer in 30 min, or ASK-MAINTAINER,
there is one notification, and the Errors line says what waits and where. One channel per file and release side.
Skills never mention PR Watch for this; yours stays active meanwhile.
Why: the maintainer noted that other sessions can edit skills; links into the app lost edits on update or hit macOS write locks. Kept copies only helped someone who searched for them. The state folder sits outside the app and survives updates and settings-keeping uninstalls. Then (2026-10-06), after four warnings on neutral release edits, the maintainer barred naming PR Watch in skills. PR Watch detects skill changes and asks the session or waits for input on conflicts.
A write-ticket you already have stays yours and is used. PR Watch's is not installed over it, even with
`--force-skills`. Setup says so in one line.
Why: on 2026-10-17, PR Watch's write-ticket skill was built from the maintainer's own skill and approved for queuing.
Then (2026-11-01): four skills stay out of this link. They are pr-check, pr-conflict, pr-fix and pr-implement, and
they load only in the sessions PR Watch starts. See "PR Watch's session-only skills load only in its sessions" (the
end of this file).
Then (2026-11-11): the write-ticket rule above goes. Every plain name is yours now, write-ticket included. The shipped
skill is `prw-write-ticket`, and no install, update or `--force` touches a folder or link at a plain name. Was: "A
write-ticket you already have stays yours and is used".
