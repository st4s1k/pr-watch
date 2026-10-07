# Settings → Claude Code

What a Claude session you open yourself gets from pr-watch. Background reviews need none of this. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/claude`.

![Settings, Claude Code](settings-claude-code.png)

### Show waiting PRs when you start Claude

A Claude session you open in a clone of a watched repo starts with the list of PRs waiting for you, so you can say
"review the first one". On the branch of a PR of yours whose own Auto-fix is on, it is told the PR's open findings
once, at its start or its next prompt, unless pr-watch told it already or another session is the PR's ticket's
([My PRs](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)).
Nothing is written in the repo: one hook in `~/.claude/settings.json`, at a session's start and at each prompt, finds
the repo by its GitHub address and the PR by the branch. More in [Reviews](../../reviews/README.md#the-list-of-waiting-prs-in-your-sessions).

Key `session_list`, default `false`.

### Permission rules

Only for Claude in auto mode (it acts without asking you): these rules let it install pr-watch or change its
switches for you. The dashboard and the reviews do not need them. **Add them for me** puts them in
`permissions.allow` in `~/.claude/settings.json`, after a backup of it in pr-watch's state folder; **Copy rules**
copies them to paste yourself.

Not in `config.json`: they go to Claude Code's own settings.
