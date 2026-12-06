# Troubleshooting

The usual problems and their fix. Back to the [README](../../README.md).

**Welcome or Health says you are not signed in.**
Press **Sign in…** on the row to open its Settings tab and start the sign-in there. The terminal command appears
right below it if you prefer a shell.

**"gh is logged in as X, not Y".**
A repo in `config.json` sets `me` to another login. Update that repo's `me` or sign in to `gh` as that user.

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
- The app reads the releases with `gh`: on an Enterprise host it must be signed in there (press **Sign in…** or **Sign in** in ⚙ Settings → GitHub).
- The watcher fetches without a login shell, so an SSH remote needs a key that works without a passphrase prompt
  (`ssh -o BatchMode=yes -T git@<host>`). An https remote uses `gh` as its credential helper.

**The update was refused.**
The dialog says why: local changes (`git status`) or local commits the new release does not have. Fix that, then
**Update now** again.

**The app's dashboard does not start.**
The app shows its error and **Open the Log**. Its log is in `~/Library/Logs/PR Watch`.
