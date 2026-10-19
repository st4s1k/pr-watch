# guard

PR Watch's guard on its own Claude sessions. It is a PreToolUse hook in the `--settings` of each session PR Watch
starts to work on code: the own fixer (`bin/devstart.py`) and the session on a ticket (Start on My tickets,
`bin/ticketstart.py`). The limits are a hook, not words in a prompt. Whatever a ticket, a finding or a comment says, the
session cannot do these, and a refused call tells it why:

- Merge a PR: `gh pr merge`, `gh api`'s merge addresses and mutations, a GitHub tool (MCP) that merges.
- Push anywhere but its own branch on origin: another branch, another remote, `--all`, `--mirror`, `--tags`.
- Push a branch PR Watch rebased from an older base: its worktree moves to the new head (`bin/fixmove.py`), and a
  push not built on it is refused, as the lease would pass and undo the rebase.
- Overwrite a branch without `--force-with-lease`: `--force`, `-f`, a `+` before the branch.
- Delete a branch, its own too: a deleted PR branch closes the PR.
- Change a branch through the API: `gh api` writing a ref or a file, a GitHub tool that pushes files.
- Write outside its own folders: its worktree, the folders it is given, the temp folder, and the memory folder
  Claude Code gives the folder it starts in (`<config folder>/projects/<that folder>/memory`, `memory.py`), nowhere
  else in Claude Code's config folder. That covers a redirect,
  the usual file commands (`rm`, `cp`, `mv`, `tee`, `sed -i` …), git that changes another folder, and the edit tools.
- Write to Jira: the jira-ticket skill's writing scripts and its sync, `curl` or `wget` sending to Jira, `acli jira`
  changes. Also a Jira tool (MCP) named for a change. PR Watch makes the one move to In Progress itself. A ticket's
  session may run `jira-comment.py` and `jira-transition.py` (with a transition) on its ticket, its story and the
  story's subtasks (`jira_keys`), never on another key.
- Run PR Watch's own command, `pr-watch-ctl.sh`, with a word it was not given. The own fixer gets pr-fix's words
  only (`ack`, `reply`, `report` …), so a comment cannot talk it into `auto-merge-on`, also where an allow rule in
  your settings lets every word through.

It reads plain commands the way Bash reads them: quotes, heredocs, `$(…)`, `bash -c`, `xargs`, `cd`, `NAME=value`.
It also reads the command that `launchctl submit`, `bsexec` and `asuser` run, in the folder it runs in, and refuses
`launchctl debug`, `load` and `bootstrap`, whose command it cannot read. The files launchd writes for them are writes too: `submit`'s `-o` and
`-e` read from `/`, `debug`'s `--stdout` and `--stderr` from a folder it cannot know. A `cd` or `export` counts only where the shell runs it itself, not
after `nohup`. It reads the Bash and Monitor tools' commands. It is no sandbox. A path it cannot tell (an unknown `$X`) is refused for
a write: the session writes the path out. What a program does inside (a script, `python3 -c`) is not seen. A call it
cannot read, or fails on, is refused.

## What it takes

- From core: `core.commands` (`git symbolic-ref`, for the branch a bare `git push` pushes).
- From the environment of the hook: `HOME`, `TMPDIR` and the session's other variables, for its paths.
- From the environment of the launch: `CLAUDE_CONFIG_DIR`, else `HOME`, for the session's memory folder.

## What it gives

| Name | What it does | Who calls it |
|---|---|---|
| `limits(folders, branches, keys, jira_site, more, ctl_words, jira_keys)` | what a session may: write in `folders` and the temp folders; push to `branches`, or to a branch with one of `keys` in its name; `more`: the file of what PR Watch gives it after its launch; `ctl_words`: the only words of `pr-watch-ctl.sh` it may run (none: every word); `jira_keys`: the keys it comments on and moves in Jira (none: no Jira write) | `bin/devhands.py`, `bin/ticketstart.py` |
| `grown(limits)` | the limits with the folder and branch of each entry of their `more` file, and the words and the ticket's Jira keys its entry `NOW` names (what the running release gives the session, `bin/sessiongrants.py`), read at each call | `bin/sessionguard.py` |
| `allowed(call, limits)` | whether the shell command is one PR Watch lent after the launch (`lent.py`): a rebase or cherry-pick a hand names (`bin/handgrants.py`, the `more` file's entry `allow`), or a word of `pr-watch-ctl.sh` the release gave; the hook says so on stdout, as the launch's permission list never grows | `bin/sessionguard.py` |
| `settings(limits)` | the `--settings` JSON for the launch: one PreToolUse hook that runs `bin/sessionguard.py` with the limits | `bin/devhands.py` |
| `check(call, limits, env)` | why one tool call is refused, `""` when it may run | `bin/sessionguard.py` |
| `git_reads()`, `git_reads_refused()` | git's reading commands for the allowed list of a session that reads in its folder, and git's options that run a command or write a file, for its `--disallowedTools` (`gitreads.py`) | `bin/selftools.py`, `bin/checkpass.py`, `bin/fixtools.py`, `bin/rebase/conflictpass.py` |
| `searches()`, `searches_refused()` | `grep`, `rg` and `find` in Bash for every session PR Watch starts with a fixed list, and their options that run a command, write a file or read another config (`searchreads.py`) | the same, and `bin/reviewtools.py` |
| `HOOK`, `MATCHER`, `GUARD` | the hook's path, the tools it guards, the start of every refusal | the tests |

Its modules have one job each:

- `shell.py`: a Bash command's simple commands.
- `words.py`: a command's options and operands.
- `paths.py`: where a word points, and whether that is inside.
- `gitcall.py`: a git command's folder and subcommand, and whether it only reads.
- `writes.py`: where a file command writes.
- `pushes.py`: where a push may go.
- `github.py`: merges and branch changes through `gh` or a GitHub tool.
- `jira.py`: Jira writes.
- `ctlcall.py`: PR Watch's own command with a word the session was not given.
- `bashcall.py`: a Bash call checked command by command, the rules in turn.
- `gitreads.py`, `searchreads.py`: the lists a session's launch allows and refuses for git's reads and the searches.

## The files it owns

None. Its limits travel in the hook's command line, out of the session's reach. Their `more` file is PR Watch's
(`<state_dir>/devgrants/<session>.json`: Auto-fix's session is given other PRs' worktrees there, `bin/devcheckouts.py`;
every session on a ticket names one from its launch, `bin/ticketstart.py`): outside the session's folders, so the
guard refuses its writes there. A story's session holds its subtasks' keys too, read from Jira at its launch.

## Its tests

`tests/` in this folder, with temporary folders: seconds, no install, no Chrome.

- `test_api.py`: the contract (the names above, each typed, pyright on this Mac only) and the hook as a process.
- `test_rules.py`: each refusal and each allowed case, Jira's aside; `test_jirarules.py`: Jira's; `fixtures.py`: their
  shared session folders and checks.
- `test_shell.py`: the reading of a command.

The own fixer's launch with the guard is in `tests/test_devstart.py` (`Guard`).
