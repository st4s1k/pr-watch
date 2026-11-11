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

A button with its answer beside it. It reads every repo of the form and your login from GitHub, as Save does, and
says "GitHub access is fine": you are signed in and every repo reads, or lists each problem. It uses the values as they stand
in the form, saved or not, and saves nothing. When GitHub does not answer, it says "GitHub does not answer" for
that host, never a login problem.

No key: nothing is kept.
