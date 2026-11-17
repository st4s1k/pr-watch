---
name: pr-watchs-build-and-test-rules-are-prw-verify
date: 2026-11-06
section: how-we-build
state: in force
---

# PR Watch's build-and-test rules are `prw-verify-changes`; your `verify-changes` keeps what is only yours (2026-11-06).

The maintainer's ask, 2026-11-06 14:18: "let pr-fix sessions load verify-changes too and integrate it into prw-watch
then as prw-verify-changes and customization remain in verify-changes". It is split like `prw-ticket-workflow`.
The shipped skill holds the general rules. Run the smallest sufficient check once, into a log of its own. Read the log,
not the exit code. Watch for stale reports and the wrong branch. Edit nothing while a build runs, and start no second
test run. It also holds the Maven and cargo nextest greps, and the rule that a timeout under load is not yet a
failure. It names no team, repo or service, and no `prw` word. A release replaces it.
The user's `verify-changes` is a real folder. It loads `prw-verify-changes` first and wins where they differ. It keeps
the team's repos, the traps, the pr-watch Rust notes and its "unfinished on purpose" part. Release never touches it.
The fix, check and build sessions may load both, through the guard's skill lists. The pr-fix, pr-check and
pr-implement skills point their test step at them. The conflict session is not changed. The skill is linked into
`~/.claude/skills` like the other review skills, so the user's skill can load it. Sessions already running keep the
list they started with.
