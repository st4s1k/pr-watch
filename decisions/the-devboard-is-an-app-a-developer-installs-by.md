---
name: the-devboard-is-an-app-a-developer-installs-by
date: 2026-11-01
section: how-we-build
state: in force
---

# The devboard is an app a developer installs by choice (2026-11-01, changed 2026-11-06).

Not in dev/setup.sh
and no release carries it. `board-window app` builds `dev/state/Devboard.dmg` from the clone (the app plus an
Applications link, as `bin/build-app.sh` does) and installs the app into /Applications, beside PR Watch. /devboard
is a skill, only a chat shortcut. It installs the app when missing or broken, then opens it. The app reads the
clone's state and restarts itself on new devboard code. Why: the maintainer, "Can devboard be an actual installer
app", quiz "App, no DMG, but only by choice. I just wanted to exclude it from setup" (tools item devboard-app); then
2026-11-03, "/devboard should install the dmg in applications or run the app if already installed", "the command is
just a shortcut, a helper", quiz "Yes, local DMG", "/Applications", "Yes, skill" (tools item devboard-install).
Then (2026-11-06): the window restarts, and tells "Devboard updated", only when code the window runs changed. A commit
that changes only a dev command builds the program quietly, with no restart and no note. Such commands are the hooks,
topics, groom-check, the guard and away. So are the moved commands in cmds/ that the window does not import
(`COMMAND_ONLY` in stamp.rs). The window builds it after each fetch (restart::rebuild). Was: any commit under src/
restarted the window.
Why: the maintainer's pick, 12:04, after the note "Devboard updated: 1 change" for a commit that changed only the
topics hook command.
Then (2026-11-14): the tools runner writes a part's commit subject itself, so the note and the Parts list name the part. Prompt step 6 stops telling the session how to write it. Why: "Part 1 of 4:" made the note print "×2", and the Parts list found no commit for parts 1 and 2. The maintainer's pick through the dev chat in night mode, 09:24, the recommended pick of [add-builder-missing-3]. The note keeps printing subjects.
Then (2026-11-21): the devboard's cards also come as panes of the developer edition of PR Watch ("The developer
edition"). The devboard's own app stays and installs as above.
