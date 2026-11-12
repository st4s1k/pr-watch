# Settings → My PRs

How Auto-merge merges your PRs. The switches for your PRs are in [Automation](../automation/README.md). Back to [Configuration](../README.md) or the [README](../../../README.md).
The same switches are in the flow on the **My PRs** page: [My PRs → The header](../../using/my-prs/README.md#the-header).

Open it with ⚙, or the link `#settings/mine`.

![Settings, My PRs](settings-my-prs.png)

### Merge my PRs with

How **Auto-merge** merges a PR of yours into main once it is approved and green. **Squash** is the default and makes
one commit of the PR. **Merge commit** and **Rebase** keep its commits. The repo must allow the method on GitHub. A
merge the repo refuses says why on the PR's card ([My PRs → Merge](../../using/my-prs/README.md#merge)). If it
refused the method, pick one the repo allows.

The switch is **Auto-merge** in [Automation](../automation/README.md#auto-merge), and **Merge** in My PRs' flow. It is
off by default (`auto_merge.on`). While it is off, the method does nothing and you merge on GitHub.

Key `auto_merge.method`, default `squash`. Rule: Squash, Merge commit or Rebase.
