# Settings › Accounts: Jira

Your Jira site and login (PR Watch Plus only). My tickets, the ticket switches and a review that reads a PR's ticket need them. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Reviews work without Jira, but cannot check a PR against its ticket. My tickets and the ticket switches need the site
and the login.

Open Settings with the gear in the top bar and pick **Accounts**.

![Settings, Jira](settings-jira.png)

### Site

Lets a review read the ticket a PR names, to check the PR does what the ticket asks. Your email and API token live
in the system's password store (or a private file if your system has none), never in `config.json`. A last `/` is dropped.

Key `jira_site`, default `""`, e.g. `https://acme.atlassian.net`. Rule: starts with https://.

### Work email

Jira takes a token only with the address of the account that made it.

PR Watch keeps it with the token in the system's password store, never in `config.json`. `ticket-workflow jira login` writes to the same store, and Settings shows where the login lives. An older Jira login file moves there once at app start. Press **Save** beside the token to keep it.

### API token

Make one on Atlassian's token page, which "Create a token ↗" opens. The page never shows a saved token.

- Test asks Jira who the email and token belong to, and answers "Connected as" with your name. A refused login
  gives `HTTP 401`. Then check the email and the token. `HTTP 404` means no Jira answers at the Site.
- Save beside the token keeps the email and token in the system's password store (or a private file under `~/.pr-watch/tokens/` when no store answers). It asks Jira
  nothing. An empty box keeps the saved token.

### Jira team

Your team's value in the ticket's Team field, so Claude can tell your team's tickets from others' (another team's
go to a folder of their own). Optional.

Key `jira_team`, default `""`.
