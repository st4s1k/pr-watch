---
name: jira-goes-through-acli-like-github-through-gh
date: 2026-11-24
section: product
state: in force
---

# Jira goes through Atlassian's acli, as GitHub goes through gh (2026-11-24).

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
