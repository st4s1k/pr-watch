# Settings → My PRs

What happens to your own PRs by itself. Back to [Configuration](../README.md) or the [README](../../../README.md).
The switches themselves sit in the flow on the **My PRs** page: [My PRs → The header](../../using/my-prs/README.md#the-header).

Open it with ⚙, or the link `#settings/mine`.

![Settings, My PRs](settings-my-prs.png)

### Merge my PRs with

How **Merge**, the last switch of My PRs' flow, merges a PR of yours into main once it is approved and green:
**Squash** (the default: one commit), **Merge commit** or **Rebase**. The repo must allow the method on GitHub; one
it refuses says why on the PR's card ([My PRs → Merge](../../using/my-prs/README.md#merge)). The switch itself is
`auto_merge.on`, off by default.

Key `auto_merge.method`, default `squash`. Rule: Squash, Merge commit or Rebase.
