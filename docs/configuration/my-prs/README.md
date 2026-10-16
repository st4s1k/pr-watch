# Settings → My PRs

What happens to your own PRs by itself. Back to [Configuration](../README.md) or the [README](../../../README.md).
The switches themselves sit in the flow on the **My PRs** page: [My PRs → The header](../../using/my-prs/README.md#the-header).

Open it with ⚙, or the link `#settings/mine`.

![Settings, My PRs](settings-my-prs.png)

### New PRs start with Fix on

Each new PR of yours gets its own **Auto-fix** on the moment PR Watch first sees it, at a check: its findings,
comments and failing checks go to its session by themselves, and with its **Auto-push** (on unless you turn it off)
the fixes are pushed once all is settled ([My PRs → Auto-fix](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)). A PR you turn
off on its card stays off. Off: a new PR's Auto-fix waits for you to turn it on. The PRs open when this version first
checks are not new: they keep what they had. **Enable Auto-fix** (`auto_fix.on`, Fix in My PRs' flow) is on by
default too.

Key `auto_fix.new_prs`, default `true`.

### Merge my PRs with

How **Merge**, the last switch of My PRs' flow, merges a PR of yours into main once it is approved and green:
**Squash** (the default: one commit), **Merge commit** or **Rebase**. The repo must allow the method on GitHub; one
it refuses says why on the PR's card ([My PRs → Merge](../../using/my-prs/README.md#merge)). The switch itself is
`auto_merge.on`, off by default.

Key `auto_merge.method`, default `squash`. Rule: Squash, Merge commit or Rebase.
