# Settings → Jira

Where Claude reads your Jira tickets and keeps its notes on them. Back to [Configuration](../README.md) or the
[README](../../../README.md).

All optional: reviews work without them, they just cannot check a PR against its ticket.

Open it with ⚙, or the link `#settings/jira`.

![Settings, Jira](settings-jira.png)

### Jira site

Lets a review read the ticket a PR names, to check the PR does what the ticket asks. Your email and API token live
in `~/.config/jira/credentials`, never in `config.json`. Save drops a last `/`.

Key `jira_site`, default `""`, e.g. `https://acme.atlassian.net`. Rule: starts with https://.

### Jira team

Your team's value in the ticket's Team field, so Claude can tell your team's tickets from others' (another team's
go to a folder of their own). Optional.

Key `jira_team`, default `""`.

### Tickets folder

Where Claude keeps the tickets it read, its notes on each one and its review records. Change it to keep them with
your other work.

Key `tickets_dir`, default `~/tickets`.
