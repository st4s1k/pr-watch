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

### Solve conflicts by itself

A PR of yours in conflict with main goes to its session to rebase, fix the conflicts and push, as **Solve** on its
card does, once per main and PR head. With nobody of yours on the ticket, PR Watch's own session takes it. Its review
follows the push. Auto-rebase's skip for that conflict then tells the session no line of its own: Solve's message
says it. Off: a conflict waits for your **Solve**.

Key `solve_conflicts.on`, default `true`.

### Ask again after fixes

When a push to a PR of yours loses someone's approval or change request, PR Watch asks them to review again on
GitHub. It asks once per push, and only after their comments on the PR are answered. Lost reads as Merge reads it:
their review is of an earlier commit with other changes, or GitHub dismissed it. A push that only rebased (`git
range-diff` "=") loses nothing, so nobody is asked, unless the repo dismisses approvals on a push. Never a bot,
never you, never on a draft. One GitHub refuses (no longer a collaborator) is not asked again for that push. Each ask is one line in
Activity: *"asked lena to review again: a push since their review"*. Off: nobody is asked again.

Key `ask_again.on`, default `true`.

### Post every reply

Your session's reply to a teammate's comment it left as it is ("not changed") goes up on GitHub by itself, as a fix's
reply does with the PR's **Auto-push** on. It goes up after the push of the fixes, or at once when no push is due.
That comment then holds **Merge** until its author reads your reply: they reply, resolve the thread, or approve the
PR after it. The card says *"waits for lena to read your reply"*. An approving review's note holds nothing. Off: such
a reply waits for your **Post** on the card, and once posted the comment counts as answered.

Key `post_every_reply.on`, default `true`.

### Merge my PRs with

How **Merge**, the last switch of My PRs' flow, merges a PR of yours into main once it is approved and green:
**Squash** (the default: one commit), **Merge commit** or **Rebase**. The repo must allow the method on GitHub; one
it refuses says why on the PR's card ([My PRs → Merge](../../using/my-prs/README.md#merge)). The switch itself is
`auto_merge.on`, off by default.

Key `auto_merge.method`, default `squash`. Rule: Squash, Merge commit or Rebase.
