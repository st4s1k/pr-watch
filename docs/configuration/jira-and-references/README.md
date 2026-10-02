# Settings → Jira & references

Where the review skills read tickets, decisions and contracts. Back to [Configuration](../README.md) or the
[README](../../../README.md).

All optional: reviews work without them, they just cannot check a PR against its ticket or your architecture.

Open it with ⚙, or the link `#settings/jira`.

![Settings, Jira & references](settings-jira-and-references.png)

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

### Reference repos

Local git folders the review skills read for decisions and contracts, e.g. an architecture repo or a shared
library, one per line. They are read at their latest main, fetched just before each pass, never from the files in
the folder: your files and branches there are never changed. Each one shows its last fetch ("fetched 5 min ago ·
main at abc1234") with **Fetch now**. A failed fetch does not stop a review; it says "as of" the last good one.

Key `reference_repos`, default `[]`.
