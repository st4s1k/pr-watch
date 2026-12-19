# Security policy

## Supported versions

Only the latest release of PR Watch receives security updates.

| Version | Supported |
| --- | --- |
| Latest release | Yes |
| Older releases | No |

## Reporting a vulnerability

Report security issues privately through GitHub Security Advisories on `st4s1k/pr-watch`.
Do not open a public GitHub issue for an undisclosed vulnerability.

Include these details in your report:

- What happens and which part of PR Watch is affected.
- Steps to reproduce the problem.
- The PR Watch version and operating system you use.

The maintainer will review your report and reply with next steps.

## Local architecture and privacy

PR Watch runs locally on your machine and talks directly to GitHub and Jira APIs.
It has no remote backend server and sends no telemetry.
Both GitHub and Jira tokens live in your operating system's password store (`the Keychain` on macOS, `Credential Manager` on Windows, `Secret Service` on Linux).
When a system has no password store or a locked one, PR Watch writes each token to a private mode-600 file under `~/.pr-watch/tokens/`.
Accepted trade-off: any program running as your user can ask the operating system's password store for saved items.
