---
name: uninstall-leaves-nothing-of-pr-watch-running-and
date: 2026-09-30
section: product
state: in force
---

# Uninstall leaves nothing of PR Watch running, and keeps your settings (~/.pr-watch) unless you untick Keep my settings.

It stops the watcher, the review sessions, every dashboard of this install and the app, and removes the
login item. It ends by checking that nothing still runs (or says what does, and why). Only the app's own dialog moves
the app to the Trash. An uninstall run elsewhere tells a running app (SIGUSR1/SIGUSR2) to remove its login item and
quit.
Why: the maintainer stressed that every agent, helper app, and process must stop. Because `uninstall.sh` can run from inside the app, the app must not exit first.

Then (2026-12-17, topic security-tokens-updates-network): with Keep my settings off, the saved GitHub tokens and the Jira login file go too.
Why: "everything PR Watch wrote goes" was not true for them.

Then (2026-12-22): with Keep my settings off, Uninstall removes only the names PR Watch writes. It refuses before anything ends when the state folder is or holds the home folder, or is another folder that also holds files of yours. Only the PR Watch in `~/.pr-watch` signs out: a copy in another folder leaves the GitHub and Jira sign-ins alone.
Why: the state folder can be any folder, and Uninstall deleted all of it, also files that were not PR Watch's. The sign-ins in the system's password store are shared by every copy.

Then (2026-12-22): a copy in another folder leaves the app, its login item, the permission rule and the sign-ins to the PR Watch in `~/.pr-watch`, when that folder holds a config.json or a pr-watch.db, or cannot be looked into. With no other copy, all of them go, wherever the folder is; this replaces "Only the PR Watch in `~/.pr-watch` signs out" above. Uninstall also refuses another folder that has neither file, and a linked folder that also holds files of yours, `~/.pr-watch` too.
Why: two copies can run from one app, and Uninstall in the second one took the app from the first. A copy that was the only one could never remove its sign-ins. A mistyped folder with one "backups" in it lost that folder.
