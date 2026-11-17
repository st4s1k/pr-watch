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
Why: the maintainer: "other sessions can edit skills, pay attention to that in the process"; links into the app lost
every edit at the next update (or macOS blocked the write). The kept copies only helped someone who went looking. The
state folder is outside the app, survives updates and an uninstall that keeps settings. Then (2026-10-06), after four
"kept both versions" warnings for edits the release had already made neutral: "PR watch should not be mentioned in the
skills themselves, but when the skills are changed PR watch should be aware of those changes, and if any conflicts
arise with the new changes and the pr-watch app, open a discussion with the session, and if necessary wait for my
input on this matter".
A write-ticket you already have stays yours and is used. PR Watch's is not installed over it, even with
`--force-skills`. Setup says so in one line.
Why: the maintainer's own write-ticket is the skill PR Watch's was made from (2026-10-17, "yes queue it").
Then (2026-11-01): four skills stay out of this link. They are pr-check, pr-conflict, pr-fix and pr-implement, and
they load only in the sessions PR Watch starts. See "PR Watch's session-only skills load only in its sessions" (the
end of this file).
Then (2026-11-11): the write-ticket rule above goes. Every plain name is yours now, write-ticket included. The shipped
skill is `prw-write-ticket`, and no install, update or `--force` touches a folder or link at a plain name. Was: "A
write-ticket you already have stays yours and is used".
