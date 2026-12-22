# Settings › Accounts: GitHub

Sign-in status for every GitHub host you watch, and a check that PR Watch reads each repo. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **Accounts**.

![Settings, GitHub](settings-github.png)

### Hosts

One row appears per host found in your watched repos (`github.com` when no repo names one).

- Signed in: green dot with **Signed in as \<login\> on \<host\>**.
- Signed out: red dot with **\<host\>: Not signed in**. A GitHub that refuses the token later turns the row back to
  this, with a red line under it that says why.
- Each row has a **Token** field, with **Save** and the link **Create a token ↗** under it. **Save** is off until you type a token. The link opens GitHub's new-token page
  with all required scopes (`repo`, `read:org` and `workflow`) pre-ticked and your Mac's name as the note, so you only
  pick an expiration and generate the token. Paste the token and press **Save**:
  PR Watch asks GitHub who the token is at once. A good token shows your login. A refused token shows one red line
  and saves nothing. A token that lacks a scope names it. The token sits in the system's password store per host, or in a private file under `~/.pr-watch/tokens/` if the system has no store. Settings shows where each token lives.
- Network offline: muted dot with **Unknown: \<host\> does not answer**.

### Check GitHub access

A button with its answer beside it. It checks whether your GitHub token signs in on each host and reads every repo.

- While GitHub answers, the **Check GitHub access** button stays disabled and "Checking GitHub access…" shows below it.
- All well: "GitHub access is fine. 2 repos read."
- Else it lists each problem by host or as `owner/name: …`.
- When GitHub does not answer, it says "GitHub does not answer" for that host, never a login problem.

No key: nothing is kept in `config.json`.
