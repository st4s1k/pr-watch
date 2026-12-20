---
name: every-shipped-skill-gets-the-prw-prefix-all-in
date: 2026-11-04
section: how-we-build
state: in force
---

# Every shipped skill gets the prw- prefix, all in step two (2026-11-04).

All twelve shipped skills become
`prw-<name>`. Each plain name becomes the user's small skill that only loads its `prw-` one, unless the user
adds team rules. Only ticket-workflow is split by hand now. The other eleven wait for step two. Each shipped
file names itself, so a link plus a small skill would give two skills of one name. Step two is prw-skill-rename in
`later/rust`, after the port. Until then the hand-made prw-ticket-workflow gets no updates. Why: the maintainer wanted every PR Watch skill to carry the prw- prefix to avoid collisions with outside skills, and picked option 1.
Then (2026-11-11): built. The release folders are `skills-prw/prw-<name>` with `name: prw-<name>`. An install writes the
copy as `prw-<name>`. An update moves each earlier copy and its merge base to that name, with edits kept. It takes out the
link PR Watch made at the plain name, and links the new one (once; a second run changes nothing). The plain name is
then the user's own small skill. It is the release's `THIN-SKILL.example.md`, written once when nothing is at that
name, and never read, replaced or removed after. A real folder or a link of the user's at the plain name stays. The four session-only
skills get no small skill. Skills name themselves and the session-only four by their `prw-` name, and any other
shipped skill by its plain name. The guard allows both names of a shipped skill.
Then (2026-11-16): an update points the six plain links and the old copies at the current skill text. The six are
`check-reference`, `diagnose`, `jira-ticket`, `pr-review`, `tests` and `writing-std`. Why: the same skip left them on the
text of 2026-11-10. On 2026-11-16, the maintainer approved queuing the fix for [fix-skill-denied-3].
Then (2026-12-15): a PR Watch link at a plain name goes once `prw-<name>` is linked, replacing the 2026-11-16 Then for
those links (plain links point at the current text). Yours at a plain name (real folder, own link) stays. Why: both
names load, wasting ~1.3k description characters every turn; on 2026-12-15, the maintainer approved removing the plain links.
