---
name: jira-goes-through-acli-like-github-through-gh
date: 2026-11-24
section: product
state: in force
---

# PR Watch calls the Jira and GitHub APIs itself, with its own sign-in, and needs neither acli nor gh (2026-12-06).

PR Watch reads and writes Jira by running `acli`, the way it runs `gh` for GitHub. It keeps no Jira email or API token
of its own. The sign-in is acli's (`acli jira auth login --web`), done once. PR Watch only checks that acli is
signed in. `prw jira login` and the saved token go. Why: the maintainer, 2026-11-24, "should move to using cli instead
of API and credentials".

Then (2026-12-06): the move waits for acli. acli 1.3.42 has no raw API command. It lacks 13 Jira calls that PR Watch
uses, such as worklog writes, the transition list, the field list and board columns. Until acli has them, PR Watch keeps
its Jira token in `~/.config/jira/credentials`. The item waits in `later/app`. When it builds, PR Watch signs acli in
from Settings › Jira, as it signs gh in. Why: without those calls, the automatic worklogs and the moves through several
statuses stop, and other decisions in force need both. The maintainer had said "When acli works" for the time the token
file goes (2026-12-05). The dev chat picked this on 2026-12-06, in topic jira-acli-gaps.

Then (2026-12-06, topic no-clis): PR Watch drops acli now and gh later. It calls the Jira and GitHub APIs itself and
signs in from the app. The acli item in `later/app` goes. The Jira calls stay as they are. The Jira sign-in becomes a
browser sign-in through Atlassian's OAuth 2.0. It uses an app that the maintainer registers once, and PR Watch keeps the
app's secret in the Keychain. It is built only after one sign-in test at the company passes, because a Jira admin can
block apps that users add. Until then, the pasted token stays in `~/.config/jira/credentials`. gh goes after the item
"The core splits by how ...". Its git host port and its skills through `prw` put every GitHub call in one place. PR
Watch then signs in with GitHub's device code, with one app for each host. Why: the maintainer, 2026-12-06, "this way
our app won't need extra apps as dependencies". acli lacks 13 calls that PR Watch uses. gh and acli also keep their
sign-ins in the Keychain, so the CLIs keep no sign-in off the Mac. Answers: [no-clis-1] "Drop acli, test first",
[no-clis-2] "After goal 2".

Was: Jira goes through Atlassian's acli, as GitHub goes through gh (2026-11-24).
