# Steps 1 and 2: the gates, picking a PR, how a pass runs

Read before step 1 of SKILL.md.

## 1. Gates: before reading a line of the diff

```bash
pr-watch read pr <repo> <pr>
```

**Author.** `$ME` (the reviewer) → stop. Their corrections go in the PR description; measurements go in one
"Measurements" comment naming the commit. Replying in a thread someone else opened is fine.

**State.** `MERGED` / `CLOSED` → stop. Record real findings in the ticket folder as a follow-up on `main`. If you already
left comments on a PR that then merged, resolve their threads (§7) and keep the findings in `WORK.md`.

**Another pass already running or done.** Check `grep -rn "PR <pr>" <tickets_dir> --include=WORK.md` and `start-pass`
(§5). A live `reviewing` lock of your account on this head means another session holds it; a record of the same head
means it is done unless `pass: a full review` (Review now). If found after claiming, end with `--no-mark` and verify
`reviewDecision` is unchanged.

**Every stop after the claim releases it.** On any gate, re-check failure or error after claiming, run
`pr-watch review end-pass <repo> <pr> --head <head> --no-mark` (lock up) or `pr-watch review release <repo> <pr>` (no
lock). An unreleased claim blocks all passes for 3 hours.

## 2. Pick one PR: the smallest, unless a stack says otherwise

Review one PR to completion (comments, verdict, `WORK.md`) before starting the next. Never mix findings of two PRs in
one pass. When asked to review several PRs, run them sequentially **without stopping to ask**, and report once at the
end.

```bash
pr-watch read prs <repo>
```

Smallest first is what gets the most PRs reviewed before usage runs out. Two overrides: **a stack's base before its
children**, and **re-measure after a base merges** (the child was likely rewritten).

When a base merges, GitHub retargets the child to `main` and dismisses its approvals. On a recheck, read
`reviewDecision`, not just the head SHA, and re-approve per §5. Retargeting does not trigger CI, so a stacked child has
still never been tested by CI; run it locally or wait for the next push.

### How a pass runs

PR Watch starts one background session per PR, smallest first, during working hours, with a fixed command allowlist.
After the pass, report done in one line and wait for questions; a pass over its time limit is stopped and its lock and
claim are cleared.

**One session per review pass.** `start-pass` (§5) claims and locks the PR. Exit 1 means another session holds it or a
live lock is already up: skip and post nothing (for a manual ask, name the holder and stop). Any other non-zero exit:
stop and say why, never read it as "skip". Claims expire after 3 hours; release at end (`end-pass`) or on early stop
(`end-pass --no-mark` or `review release`).

**Write literal values in each Bash call.** Background sessions run in don't-ask mode. You may pipe or chain allowed reads and write inside your own folders. Expansion (`$(...)`, `$VAR`, `VAR=value`, subshells, unquoted heredocs) is refused. On Windows, backslashes in arguments or targets are refused, so use `/` or single quotes. **Text arguments go in single quotes** so `$`, backticks and `!` stay literal (escape inner `'` as `'\''`). Do not run `echo $?`. Write files with the Write tool in your session folder. Search with `grep`/`rg`/Grep and find files with `find`/`ls`/Glob. `find` only touches paths your session may reach, and `grep`/`rg` take no `--pre` or `--filter`.

Start in one call after checking `WORK.md`: `start-pass` checks gates, claims, locks and prints `head:`, `base:`,
`author:`, `lock:`, `review level:`, `verdict:` and `pass:`. With `pass: a full review` (`--full`), review the whole PR
and ticket as a first review while keeping §7 for earlier threads. Re-check `pr-watch read pr <repo> <pr>` before every
post and post only on `OPEN`.

```bash
pr-watch review start-pass <repo> <pr>
pr-watch read pr <repo> <pr>
pr-watch jira fetch <ticket-key>
```

Reading and finding (§3, §4): a review session's folder is not a git checkout, so `git diff` fails; read diffs with
`pr-watch read pr <repo> <pr> diff [<line>]`. If a job's log is too big, save it with `pr-watch read job` (read with `sed -n`), and save
PR images with `pr-watch read save` (`curl` is refused).

```bash
pr-watch read job <repo> <job-id> <scratchpad>/<job-id>.log
pr-watch read save <repo> <pr> <path> <scratchpad>/<name>.png
pr-watch read pr <repo> <pr> diff [<line>]
pr-watch read comments <repo> --page 1
pr-watch read runs <repo> <run-id> --attempt <attempt>
pr-watch read log <repo>
pr-watch read runs <repo> --head <head>
pr-watch read checks <repo> <pr>
pr-watch read checks <repo> <pr> --required
pr-watch review post <repo> <pr> <review-file>
```

Next round (§7):
```bash
pr-watch review threads <repo> <pr>
pr-watch review resolve <repo> <thread-id>
pr-watch review hide <repo> <pr> <review-id>
```

End (§5): `end-pass` updates and dismisses the lock, posts the verdict and triage note, marks `<head>` and frees the
claim. `--head` is always the head `start-pass` (or `self-start`) printed, and comment links use it too. A push during
the pass gets its own pass.

**The tools PR Watch gives a pass are its words.** `pr-watch report "<what went wrong>" --pr <repo> <number>`,
`pr-watch merge-after`, `pr-watch read refs`, `pr-watch read` (`code`, `repo`, `pr`, `prs`, `checks`, `runs`, `run-log`,
`comments`, `log`, `job`, `save`), `pr-watch libfile`, `pr-watch config`, `pr-watch writing check`, `pr-watch waiting`,
read-only `pr-watch jira`, and `pr-watch review ...`. Nothing else of PR Watch's is on the list. `pr-watch read code`
also reads a repo that is not in Settings: `pr-watch read code <repo>[@<commit>]`.
