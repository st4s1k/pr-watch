# Settings → Advanced

Nobody needs these day to day; each says when to change it. One that is not its default says what the default
is. Back to [Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/advanced`.

![Settings, Advanced](settings-advanced.png)

### State folder

Where pr-watch keeps its logs, errors, review state, switches and your own team presets. Change it only to keep
them somewhere else, e.g. on another disk. A new folder starts empty; the watcher reloads.

Key `state_dir`, default `~/.pr-watch` (a git checkout); the app's is
`~/Library/Application Support/PR Watch/state`.

### LaunchAgent name

The name macOS runs the watcher under. Change it only to run a second copy of pr-watch next to this one. The
watcher reloads.

Key `label`, default `local.pr-watch`. Rule: letters, digits, dots, dashes only.

### Update from branch

Change it only to install releases (tags like `v1.2.0`) from another branch. Empty: the branch this copy tracks.

Key `update_branch`, default `""`, e.g. `main` or `origin/main`. Rule: a branch name, e.g. main or origin/main.
