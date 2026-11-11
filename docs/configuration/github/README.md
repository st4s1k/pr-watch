# Settings → GitHub

The GitHub host, the account reviews post as, and a check that PR Watch can read each repo. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open it with ⚙, or the link `#settings/github`.

![Settings, GitHub](settings-github.png)

### Host

The host your repos live on when a repo does not name its own: `github.com`, or your company's GitHub Enterprise
host. Change it only for Enterprise.

Key `github_host`, default `github.com`. Rule: a host name, e.g. github.com.

### Your login

The GitHub account `gh` is logged in as. Reviews post under this name, your own PRs go to My PRs instead of the
review queue, and your earlier reviews are recognised. Save checks that `gh` is logged in as exactly this
account, so a review never posts under another name. When GitHub does not answer, Save saves without this check
and says "GitHub does not answer" in grey.

Key `me`, default `""`. Rule: required.

### Check GitHub access

A button with its answer beside it. It asks GitHub who `gh` is logged in as and whether each watched repo reads, as
Save does. It uses Host and Your login as they stand in the form, saved or not, and saves nothing.

- While GitHub is asked the answer says "Checking…" and the button is locked.
- All well: "GitHub access is fine. gh is logged in as me, and 2 repos read."
- Else it lists each problem by its name on the page: `Your login: …`, or a repo as `owner/name: …`.
- An edit of the form clears the answer, so an old answer never stands beside new values.
- When GitHub does not answer, it says "GitHub does not answer" for that host, never a login problem.

No key: nothing is kept.
