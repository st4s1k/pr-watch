# Settings → GitHub

Sign-in status for every GitHub host you watch, and a check that PR Watch reads each repo. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings with the gear in the top bar and pick **GitHub**.

![Settings, GitHub](settings-github.png)

### Hosts

One row appears per host found in your watched repos (`github.com` when no repo names one).

- Signed in: green dot with **Signed in as \<login\> on \<host\>**. `prw` reads your login from `gh`.
- Signed out: red dot, reason, and **Sign in**. Pressing **Sign in** starts `gh auth login` inline and shows the
  link, device code, and **Copy code**.
- Network offline: muted dot with **Unknown: \<host\> does not answer**.

### Check GitHub access

A button with its answer beside it. It asks GitHub whether `gh` is signed in on each host and reads every repo.

- While GitHub answers the button is locked and says "Checking…".
- All well: "GitHub access is fine. 2 repos read."
- Else it lists each problem by host or as `owner/name: …`.
- When GitHub does not answer, it says "GitHub does not answer" for that host, never a login problem.

No key: nothing is kept in `config.json`.
