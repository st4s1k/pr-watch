# Troubleshooting

The usual problems and their fix. Back to the [README](../../README.md).

**The setup or `prw install` says you are not signed in.**
Press **Sign in to GitHub** on the setup page (it shows a one-time code and the GitHub page to enter it), or run
`gh auth login --hostname <host>`.

**"gh is logged in as X, not Y".**
`me` must be the account `gh` posts as. Fix `me` in ⚙ Settings, or log `gh` in as that account. Until then nothing is
posted on that host.

**macOS asks "tmux would like to access data from other apps".**
Docker Desktop's login helper caused it. PR Watch's sessions now use their own Docker settings, a copy of yours in
`<state_dir>/docker` without that helper, so a session that runs Docker asks nothing. Logins you saved are read from the
macOS keychain. Your `~/.docker` is not changed. The prompt on a session started by an older version stops after the
next update.

**The chip says "Off".**
It says so after **Shut down**. Press **Power on**: it restarts. There is no launchd job.

**A card says "Lock stuck".**
A review session stopped without taking its lock off, so the PR cannot merge. Click the pill to open the lock on
GitHub and dismiss it, or restart the review.

**I edited config.json by hand and nothing changed.**
`prw` rereads it at every use, `check_interval` too. A new `label`, or Manual (`0`) switched on
or off, needs **Save** in Settings, or `prw install`.

**The banner says "Can't reach <host> from this Mac" or "GitHub error in <repo>", or a tab shows a red "!".**
`gh` cannot read that repo: check the name, your access, and `gh auth status --hostname <host>`. The cards stay,
greyed, "as of" the last good check.

**No notifications appear.**
Check the bell in the header (a slash: notifications are off), and allow notifications for *PR Watch* (only the app posts them) in System Settings → Notifications. `prw notify-test` sends one.

**"Update" never shows up, or "What's new" says the last look failed.**

- It shows only for a release newer than yours: new commits on `main` without a release tag are no update.
- `prw update check` runs the same fetch and prints the error, and `newVersion`, the newest release it found.
- The app reads the releases with `gh`: on an Enterprise host it must be logged in there (the setup page's **Sign in to GitHub**).
- The watcher fetches without a login shell, so an SSH remote needs a key that works without a passphrase prompt
  (`ssh -o BatchMode=yes -T git@<host>`). An https remote uses `gh` as its credential helper.

**The update was refused.**
The dialog says why: local changes (`git status`) or local commits the new release does not have. Fix that, then
**Update now** again.

**The app's dashboard does not start.**
The app shows its error and **Open the Log**. Its log is in `~/Library/Logs/PR Watch`.
