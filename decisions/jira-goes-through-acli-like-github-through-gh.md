---
name: jira-goes-through-acli-like-github-through-gh
date: 2026-11-24
section: product
state: in force
---

# PR Watch calls GitHub, Jira and Slack itself, with pasted tokens for GitHub and Jira and browser sign-in for Slack (2026-12-23).

PR Watch reads and writes Jira by running `acli`, the way it runs `gh` for GitHub. It keeps no Jira email or API token
of its own. The sign-in is acli's (`acli jira auth login --web`), done once. PR Watch only checks that acli is
signed in. `prw jira login` and the saved token go. Why: on 2026-11-24, the maintainer asked to use a CLI instead of API tokens and credentials.

Then (2026-12-06): the move waits for acli. acli 1.3.42 has no raw API command. It lacks 13 Jira calls that PR Watch
uses, such as worklog writes, the transition list, the field list and board columns. Until acli has them, PR Watch keeps
its Jira token in `~/.config/jira/credentials`. The item waits in `later/app`. When it builds, PR Watch signs acli in
from Settings › Jira, as it signs gh in. Why: without those calls, the automatic worklogs and the moves through several
statuses stop, and other decisions in force need both. On 2026-12-05, the maintainer said the token file goes once acli works. The dev chat picked this on 2026-12-06, in topic jira-acli-gaps.

Then (2026-12-06, topic no-clis): PR Watch drops acli now and gh later. It calls the Jira and GitHub APIs itself and
signs in from the app. The acli item in `later/app` goes. The Jira calls stay as they are. The Jira sign-in becomes a
browser sign-in through Atlassian's OAuth 2.0. It uses an app that the maintainer registers once, and PR Watch keeps the
app's secret in the Keychain. It is built only after one sign-in test at the company passes, because a Jira admin can
block apps that users add. Until then, the pasted token stays in `~/.config/jira/credentials`. gh goes after the item
"The core splits by how ...". Its git host port and its skills through `prw` put every GitHub call in one place. PR
Watch then signs in with GitHub's device code, with one app for each host. Why: on 2026-12-06, the maintainer wanted the app to avoid needing extra CLI dependencies. acli lacks 13 calls that PR Watch uses. gh and acli also keep their
sign-ins in the Keychain, so the CLIs keep no sign-in off the Mac. Answers: [no-clis-1] "Drop acli, test first",
[no-clis-2] "After goal 2".

Then (2026-12-08, topic no-clis): there is no OAuth sign-in and no app registered anywhere. You paste a token in the app, as IntelliJ takes a GitHub token. Settings › Jira already works so. Settings › GitHub gets one row per host with a token field and a "Create a token" link. The link opens the host's token page with the scopes ticked, as Homebrew's link does. The app checks the token at once and shows who signed in. No environment variable is read. Why: on 2026-12-08, the maintainer rejected OAuth app registration ([no-clis-3]). They asked to keep pasting tokens directly into the app for minimal friction. An app registered at the company shows to its admins, and each host needs steps from the maintainer. Answers: [no-clis-3] dropped, [no-clis-4] replaced by the pasted token.

Was: Jira goes through Atlassian's acli, as GitHub goes through gh (2026-11-24).

Then (2026-12-17, topic app-security): the Jira token leaves `~/.config/jira/credentials` and goes into the system's
password store, where the GitHub token already is. On a system with no store, or with a locked one, both tokens go into a
file that only the user can read. Settings says where each one is, and an existing file moves once at app start. Why: the
Jira token lies in a plain file, although SECURITY.md says that tokens are in the store. The maintainer agreed on
2026-12-17 ([sec-updates-2]). The downside: any program of the same user can still ask the store.

Then (2026-12-23, topic oauth-sign-in): Slack signs in with one browser button through OAuth PKCE. It needs no secret, no server, and only 10 read scopes. It starts as an internal app in your workspace so reads keep full speed. GitHub and Jira keep pasted tokens with links that tick the scopes, saved in the system's password store. Every service keeps a hidden paste field as a way out. Why: on 2026-12-23, the maintainer settled [oauth-ghes-app] and [oauth-slack-home]. Keeping GitHub and Jira on pasted tokens avoids an app visible to company admins and needs no server for Jira's 1-hour refresh. It also keeps `prw jira fetch` and `prw jira credential` working. An internal Slack app avoids the May 2025 1 req/min cap on unlisted outside apps.

Was: PR Watch calls the Jira and GitHub APIs itself, with a token you paste in the app, and needs neither acli nor gh (2026-12-08).
