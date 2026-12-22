---
name: a-background-sessions-allowed-list-stays-tight-a
date: 2026-10-09
section: product
state: in force
---

# A background session's allowed list stays tight: the guard judges what a command does, and refuses what it cannot prove.

Why: the session runs with nobody watching; a broad rule (any Bash, rm anywhere) would let a review do anything on the
Mac. The refused steps show in Errors, so a gap is seen and closed one command at a time.
Outside the session's folders, don't-ask mode refuses even a read-only command such as `ls`, whatever the list says
(Claude Code 2.1.294). So a folder the session must list joins its folders with `--add-dir`, as a private review's
record folder does (`selfreview.launch_flags()`). A full review's folder does too (`tickets_dir`,
`reviewtools.launch_flags()`). Writing there still needs its rule on the list.
A step kept off on purpose is no gap. A refused `git grep` (its `-O` runs a command) is info in Errors. So is a plain
`cat` or `ls` (the Read and Glob tools do the same). Its hint says nothing is to add (the guard crate's `keptoff`,
2026-10-09).
Then (2026-11-11): a refused `gh pr edit` is info too, a second row of `keptoff`. A step refused only for a `$` or
backtick in double quotes is info as well. The step is allowed, so nothing is to add.
Then (2026-11-18): a step refused for its shell form (a pipe, a redirect, an open quote) is info too: no list allows
one. A review saves a CI job's log with `prw read job`, not a redirect. `ps -o <fields> -p <pid>` is on every list, as
`pgrep` is.
`grep`, `rg` and `find` in Bash are on every fixed list, never with an option that runs a command or writes a file.
Examples are `find -exec`, `-delete`, `-fprint`, ugrep's `--filter` and rg's `--pre` (`bin/searchreads.py`). The Grep
and Glob tools stay on for a build that has them. Why: 2026-10-16, Claude Code 2.1.301 has no Grep or Glob tool, and a
review pass could not search its work (Errors 02322f97c03b).
The one exception: PR Watch's session on a ticket (Start on My tickets) runs in Claude Code's auto mode, whose own
check approves each step. Its list adds only the skills pr-implement, pr-fix, check-reference and writing-std, and PR
Watch's command (`bin/devhands.py`'s `ticket_rules()`). PR Watch's guard stays on top, with no merge, a push only to
its own branch and no Jira write. Auto-fix's session and the reviews keep their fixed lists. Auto mode still falls
back to a prompt after 3 blocks in a row or 20 in all. It starts as Manual where it is off. While Claude Code's list
shows it waiting, the ticket's row says "Approve in its session", amber, and its card has Open terminal.
Why: on 2026-10-13, as a session you open (`acceptEdits`), one ticket's sessions stopped on a prompt at nearly every
step. Examples are its skill, PR Watch's command, the ticket's fetch and a loop. Asked to choose between auto mode and a fixed list, the maintainer picked auto mode.
Then (2026-11-06) the exception is gone. The Rust app starts every session in don't-ask mode, ticket sessions too. A
plan session gets a fixed list of reads. A build session may run any command, and the guard checks each one. A plan or
build session also gets its ticket's notes folder (`$WORK`) with `--add-dir`, made first if it is missing
(`ticket_work()` in `crates/features/sessions/src/launch.rs`). Its first prompt says one refused command does not shut
the shell.
Why: the Rust launch moved ticket sessions to don't-ask in v1.267.0, and nobody wrote it down. On 2026-11-05 one `ls`
of API-8104's notes folder was refused, and its plan session stopped. Since 2026-11-01, outside reviews, don't-ask
refused only that folder, one skill and two IDE searches. Auto mode stops a session on a prompt after 3 blocked steps
in a row. The maintainer picked keeping don't-ask in a quiz on 2026-11-06.
Then (2026-11-28) a build or fix session may run a script git tracks in its folders, as `bash <script>` or
`python3 -I <script>` only. A tracked script named by its path is told that form, as info. Why: sessions were refused
three forms of a repo's own script and then edited its output by hand. A build already runs the repo's code in its
folder.

Then (2026-12-10) a fix session also reads its story's notes folder (`$WORK`), read only, through the same
`ticket_work()` code, and its prompt names the path. It never writes there, and the maintainer's tickets folder stays
off. Was: only plan, build and local sessions got the folder, so a fix session asked the maintainer to paste a saved
file PR Watch already had. The maintainer picked this in a quiz on 2026-12-10. Topic unclear-your-go.

Then (2026-12-17, topic guard-refuses-harmless-steps): the guard judges what a command does, not how it is written. A real shell parser splits a line into its parts, and the strictest part decides. Each program has one row, the same for every kind of session. The row says what each option reads, writes or runs. A program or an option without a row is refused. So a session may chain allowed reads, and may write in its own folders by command, as Write and Edit already may. Claude Code does not check again what the guard passed. A session may delete an untracked file only in its scratchpad, its job folder and `target/`. A refused step is always info, and a weekly count shows what was refused. Only a guard that breaks is a warning.
Was: a refused step got its exact spelling on the list, and no list allowed a pipe.
Why: in a month, 54 of 381 fixes were about a harmless step that a guard refused or warned about. About a third of the refused steps did what the session may do anyway.

Then (2026-12-22): a `sed` without `-n` and without a file passes, because its script is what is judged. A word given to `echo` or `true`, or to `printf` after its format, is text, also when it starts with a dash. `printf -v` stays refused, because it sets a shell variable such as `PATH`. A `printf` with a number conversion or a `*` in its format takes only plain numbers after it, because zsh runs a `$(...)` inside such a word, even a quoted one.
Why: in the first two days of that week the guard refused 98 steps, and about 80 of them did what the session may do anyway.

Then (2026-12-22): Errors shows the refused steps as examples in the week's row, not as a row each. For each reason, and for each missing program or option, the row has the count. It also has up to 3 steps with the answer the session heard. The next week's first refused step closes the row. The history keeps every step.
Was: each refused step had its own row beside the weekly count.
Why: Errors held 101 open rows, and 100 of them were single refused steps that nobody read. A real error stood between them.
