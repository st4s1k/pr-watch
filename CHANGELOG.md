# Changelog

Newest first. Every change adds a section here: the date, the short commit, a title, then one to four
bullets that start with **Added**, **Changed** or **Fixed**. The dashboard shows these sections before an
update, and "What's new" for the version you run.

## Unreleased — review status: no leaks, no overwrites

### Fixed
- The reviewing lock showed every workflow running in the session, so an unrelated build's steps appeared on other people's PRs. Only workflows attached to the review (`<status-file>.workflows`) are shown now.
- The status loop could write over the finished table after the verdict. It now stops by itself once its lock is dismissed.

### Changed
- pr-review: before claiming a PR, check for another session's live lock or a finished record (two sessions can wake on the same event).

## Unreleased — review skill: the author can overrule a comment

### Changed
- pr-review: the review advises and never has the last word. Findings are COMMENT reviews and never block; only the stale-main guard and the short reviewing lock may block.
- pr-review: every comment ends with "Wrong or disagree? Resolve this thread and the review won't hold the PR on it." A thread the author resolves is withdrawn: never reopened, never posted again, and it no longer holds the approval.
- pr-review: a "done" reply is checked against the diff; a half-done fix keeps the thread open with only what is left.

## Unreleased — review skill: references for every claim

### Changed
- pr-review: every claim links its source inside the sentence that makes it, pinned to a commit (code permalink, ticket AC, ADR, CI run, earlier thread, or the exact command and result). Unverified facts are labelled and asked, not stated.

## 2026-09-25 · eba7107 · Automatic review on, off, or limited
- **Added** An "Automatic review" switch in the dashboard, and one per repo. Off: new events only notify you, and a coding-agent session is never woken.
- **Added** Limits in Settings: review automatically only PRs up to a size, and only so many a day ("3 / 5 today" in the top bar).
- **Changed** Every event, notification and PR card says what happens next: "review: auto" or "notify only" with the reason.

## 2026-09-25 · eba7107 · Update from the dashboard
- **Added** The watcher looks for a new version every 30 minutes (`update_check_interval`, 0 turns it off) and notifies you once per new version.
- **Added** "Update available" in the dashboard: read what changed, then update in one click. Only a fast-forward is done; local changes or diverged commits are refused, with the reason.
- **Added** After an update the Desktop app, the watcher and the skill links are refreshed where needed, and the dashboard restarts on its own.
- **Added** This changelog. Click the version in the dashboard to see what's new.

## 2026-09-25 · 570de2d · Settings, dependency check and review skills
- **Added** Settings in the dashboard for every config key: checked before saving, saved safely, with undo.
- **Added** `install.sh --check`: every dependency with OK or MISSING and the command that fixes it.
- **Added** Review skills (pr-review, jira-ticket, simple-message) that read their values from `config.json`.
- **Changed** Each repo can have its own GitHub host and login.

## 2026-09-25 · 7ac6dfa · Watcher, rebase blocker, dashboard and installer
- **Added** A background watcher: new PRs, pushes and replies show up within a minute, with a macOS notification.
- **Added** Rebase blocker: asks for a rebase when a PR's checks ran on an older main, and lifts the request once they run on the latest.
- **Added** Dashboard: a card per PR, a tab per repo, a countdown to the next check, and Unblock.
- **Added** `install.sh` and `uninstall.sh` for any macOS user.
