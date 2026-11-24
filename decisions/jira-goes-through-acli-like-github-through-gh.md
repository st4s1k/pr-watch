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
