# Settings › General: Advanced

For a copy of PR Watch run from a git clone. Nobody needs it day to day. Back to [Configuration](../README.md) or
the [README](../../../README.md).

Open Settings with the gear in the top bar, pick **General**, and open its **Advanced** fold. That fold also holds **Merged PRs stay for** and **Keep logs for** ([General](../general/README.md)).

![Settings, Advanced](settings-advanced.png)

### Update from branch

Only for a copy of PR Watch run from a git clone. It installs the releases (tags like `v1.2.0`) on this branch.
Empty means the branch the clone tracks. The installed app ignores this field and takes its releases from GitHub.

Key `update_branch`, default `""`, e.g. `main` or `origin/main`. Rule: a branch name, e.g. main or origin/main.
