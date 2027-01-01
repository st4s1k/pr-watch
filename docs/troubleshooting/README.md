# Troubleshooting

The usual problems and their fix. Back to the [README](../../README.md).

**Welcome or Health says you are not signed in.**
Open Settings › **Accounts**, paste a token in the **Token** field, and press **Save**. For Jira, enter your work email and API token in Settings › **Accounts**, then press **Save**.

**"GitHub is signed in as X, not Y".**
A repo in `config.json` sets `me` to another login. Update that repo's `me` or save a token for that account in Settings › Accounts.

**The chip says "Shut down".**
It says so after **Shut down**. Press **Power on**: it restarts. There is no launchd job.

**A card says "Lock stuck".**
A review session stopped without taking its lock off, so the PR cannot merge. "Lock stuck" is plain text: open the PR on
GitHub, dismiss the lock there, or restart the review.

**I edited config.json by hand and nothing changed.**
PR Watch rereads it at every use, `check_interval` too. Settings in the window saves each field at once, with no Save
button.

**The banner says "Can't reach <host> from this Mac" (or "from this computer") or "GitHub error in <repo>", or a repo shows a red dot in the sidebar.**
A red dot in the sidebar means checks on `main` failed or GitHub cannot read that repo. If GitHub cannot read it, check
the name, your access, and your token in Settings › Accounts. The cards are not greyed; a line over the list says why
and when they were last read.

**No notifications appear.**
Desktop notifications are macOS-only. Check the bell in the header because a slash means notifications are off. Allow notifications for *PR Watch* in System Settings › Notifications because only the app posts them. To send a test notification from a terminal, run `"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow" notify-test`.

**"Update" never shows up, or Updates in Health says the last look failed.**

- It shows only for a release newer than yours: new commits on `main` without a release tag are no update.
- Press **Check for updates** in Settings › **General** to run the fetch now and show any error.
- The app reads releases over GitHub's API: on an Enterprise host it must be signed in there (save a token in Settings › Accounts).
- The watcher fetches without a login shell, so an SSH remote needs a key that works without a passphrase prompt
  (`ssh -o BatchMode=yes -T git@<host>`). HTTPS remotes pass a host-scoped auth header through git environment variables.

**The update was refused.**
The dialog says why: local changes (`git status`) or local commits the new release does not have. Fix that, then
**Update now** again.
