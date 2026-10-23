# A regular security check (parked)

Parked 2026-10-24. The maintainer: "also not sure sonar is enough to catch CVEs, there are many ways to attack, park
this somewhere, we need a robust regular check, maybe ai, maybe something else, maybe both".

## Why Sonar is not enough

The local SonarQube is the Community edition: it reads PR Watch's own code for known bad patterns. It has no
dependency (CVE) check, and it does not see how the parts are used together.

## What there is to attack (first list, to check when this is picked up)

- Outside text that reaches a Claude session: PR titles and bodies, review comments, commit messages, branch names,
  Jira text. A prompt injection there could make a session run commands, push or post.
- The dashboard's local web server: who can call it (other local apps, a web page through DNS rebinding or a
  cross-site request), and what its routes can do (start sessions, push, merge, write settings).
- Secrets on the Mac: the gh token, the Jira credentials, the session tokens; where they are read, logged or passed.
- Shell commands built from outside text (names, paths, branch names) in bin/ and dev/.
- The three bundled libraries in dashboard/vendor/ (no version recorded), and the tools PR Watch calls (gh, tmux,
  Claude Code, Chrome for Testing).
- What the shipped skills allow a session to do on someone's repos.

## Ways to check, to weigh then

- Code patterns: Sonar (in place; releases ship clean), maybe Semgrep's free rules for what Sonar misses.
- Known CVEs: OSV-Scanner on recorded versions (the first piece, agreed for after Monday: record dashboard/vendor/'s
  versions, the tests job runs the scan, a hit becomes a bug item).
- Secrets in the repo and its history: gitleaks.
- An AI pass: Claude Code's /security-review on a schedule or on each larger change, and an AI threat review of the
  attack list above now and then; its findings checked like any agent's claim.
- Tests for the risky paths: prompt-injection fixtures in PR text, calls to the server from another origin.

## Open when picked up

How often, what blocks a release (today nothing does but the clean Sonar build check), what it may cost in usage,
and who reads its findings.
