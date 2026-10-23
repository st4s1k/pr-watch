# Troubleshooting

The usual problems and their fix. Back to the [README](../../README.md).

**The setup or `./install.sh` says gh is not logged in.**
Press **Log in** on the setup page (it shows a one-time code and the GitHub page to enter it), or run
`gh auth login --hostname <host>`.

**"gh is logged in as X, not Y".**
`me` must be the account `gh` posts as. Fix `me` in ⚙ Settings, or log `gh` in as that account. Until then nothing is
posted on that host.

**macOS asks "tmux would like to access data from other apps".**
Docker Desktop's login helper caused it. PR Watch's sessions now use their own Docker settings, a copy of yours in
`<state_dir>/docker` without that helper, so a session that runs Docker asks nothing. Logins you saved are read from the
macOS keychain. Your `~/.docker` is not changed. The prompt on a session started by an older version stops after the
next update.

**The chip says "Stopped".**
Press **Power on**. Still stuck? `launchctl print gui/$(id -u)/<label>` shows the job, and errors are in
`<state_dir>/pr-watchd.out`.

**A card says "Lock stuck".**
A review session stopped without taking its lock off, so the PR cannot merge. Click the pill to open the lock on
GitHub and dismiss it, or restart the review.

**I edited config.json by hand and nothing changed.**
The watcher reads it at every start, `check_interval` too. A new `label` or `state_dir`, or Manual (`0`) switched on
or off, needs **Save** in Settings, or `./install.sh`.

**The banner says "Can't reach <host> from this Mac" or "GitHub error in <repo>", or a tab shows a red "!".**
`gh` cannot read that repo: check the name, your access, and `gh auth status --hostname <host>`. The cards stay,
greyed, "as of" the last good check.

**No notifications appear.**
Check the bell in the header (a slash: notifications are off), and allow notifications for *PR Watch* (or, from a checkout, *Script Editor* or
*terminal-notifier*) in System Settings → Notifications. `bin/pr-watch-ctl.sh notify-test` sends one.

**"Update" never shows up, or "What's new" says the last look failed.**

- It shows only for a release newer than yours: new commits on `main` without a release tag are no update.
- `bin/update.py check` runs the same fetch and prints the error, and `newVersion`, the newest release it found.
- The app reads the releases with `gh`: on an Enterprise host it must be logged in there (the setup page's **Log in**).
- The watcher fetches without a login shell, so an SSH remote needs a key that works without a passphrase prompt
  (`ssh -o BatchMode=yes -T git@<host>`). An https remote uses `gh` as its credential helper.

**The update was refused.**
The dialog says why: local changes (`git status`) or local commits the new release does not have. Fix that, then
**Update now** again.

**The app's dashboard does not start.**
The app shows its error and **Open the Log**. Its log is in `~/Library/Logs/PR Watch`.
