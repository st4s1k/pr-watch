---
name: pr-watchs-own-sessions-run-under-a-guard-no-merge
date: 2026-10-09
section: product
state: in force
---

# PR Watch's own sessions run under a guard: no merge, no other branch, no force without the lease, no write elsewhere, no Jira write but a ticket's comments and moves on its own tickets.

The limits are a PreToolUse hook
in the session's `--settings`, not words in its prompt (`bin/guard/`, run as `bin/sessionguard.py`). Whatever a
ticket, a finding or a comment says, the call is refused and the session reads why. It also never deletes a branch
(a deleted PR branch closes the PR) or changes one through the API. The own fixer has it from its launch. Its worktree
and the temp folder are its folders, the PR's branch its own. Each session may also write in the memory folder Claude
Code gives the folder it starts in (`~/.claude/projects/<that folder, Claude Code's way of naming it>/memory`,
bin/guard/memory.py). It may write nowhere else under `~/.claude`. Told about another PR of its ticket, it gets that
PR's worktree and branch too. PR Watch writes them in a file of the session's own
(`<state_dir>/devgrants/<session>.json`), outside its folders. The guard reads that file at each call
(bin/devcheckouts.py). The session that implements a ticket has it from its launch too. Its folders are its worktree
and its ticket's folder; its own branch has the ticket's key (the claim keeps others off it). A story built as itself
also holds the keys of its subtasks, whoever's. PR Watch reads them from Jira at the launch (never from the ticket's
folder, which the session writes), so it may push a subtask's branch. A key outside the story stays refused. A
subtask's session holds its own key only. Every ticket session's limits name its file in `devgrants/` from its launch,
so PR Watch can widen a running guard; its end drops the file. The guard reads plain commands as Bash does; it is no
sandbox. A path it cannot tell is refused for a write, and what a script does inside is not seen. A call it cannot
read, or fails on, is refused. The session never writes to Jira. Not even the move to In Progress. PR Watch makes that
move itself. One exception: the session on a ticket may run the jira-ticket skill's `jira-comment.py` and
`jira-transition.py` (with a transition). That is on its ticket, the ticket's story and the story's subtasks, read
from Jira at its launch, and on no other key. `jira-create.py`, `jira-description.py put`, the sync, acli changes and
curl or wget writes stay refused. Auto-fix and the reviews keep no Jira write at all; PR Watch's own moves stay as
they are.
Why: a critic and a rival designer argued over the first draft of "Start on a ticket" (~/.pr-watch-dev/mockups/specs/mytickets-design.png).
They put a guard hook in place of words for the limits. On 2026-10-09, the maintainer left the design details open for improvement. The subtasks' keys and the file at launch. On 2026-10-15 a story's session built its
subtask on the subtask's branch. The guard refused the push, and nothing could widen its limits while it ran. The
maintainer questioned doing PR Watch's job manually, since the fix belonged in the app. The exception: on 2026-10-16 a
ticket's session could not post its questions, close a subtask or move subtasks to Pending. The maintainer's own
session did it by hand. The maintainer asked to delegate all PR Watch work to the implementation session going forward and approved changing the guard to allow Jira writes. The memory folder: on
2026-10-16 a ticket's session was refused writes to its memory folder. Claude Code's own prompt tells every session to
keep its memory there, so it kept its lessons in notes.md. Asked whether to allow PR Watch's sessions their
memory folder or keep it refused, the maintainer chose allowing the folder.
Then (2026-11-12 12:25) a chat's session is no longer one of these sessions. It is your own Claude session ("A chat
has its own session", its Then of the same time). The guard stays on the plan, build, fix, review, conflict, check
and watch sessions. For a chat the same program only asks. It answers "ask" for three hard actions and refuses
nothing.
Then (2026-12-08) the subtask sorting turn is held too. It is no session, so it gets no guard hook. Claude Code's own
setting `permissions.blockReadsOutsideWorkingDirectories` refuses its reads outside the state folder, the ticket folder
and the skill folders. On 2026-12-08 the turn searched the whole home folder for a ticket folder. macOS then asked to
let PR Watch (Dev) reach Apple Music, Desktop, Documents, Downloads and Photos. A test holds that each Claude start of
PR Watch carries the guard hook or this block, or is a chat.
Then (2026-12-17) the limits stay, but the guard reads a command by what it does. See "A background session's allowed list stays tight", its Then of the same day.
Then (2026-12-17, topic guard-refuses-harmless-steps) a write or edit under any `.git` folder is refused for every guarded kind, and `rg --hostname-bin` and a Maven goal whose part before the first `:` is deploy, publish or release are refused. Why: the dig of 2026-12-17 found all 3 passing.
Then (2026-12-17, topic security-outside-text) the file operands of PR Watch's own words are judged like Read and Write (In is readable or own scratchpad, Out is writable), by the same function.
Then (2026-12-17, topic security-outside-text) a write to a file an agent CLI loads settings, hooks or servers from is refused for every guarded kind.
Then (2026-12-17, topic security-outside-text) a read program's every file operand is resolved and must be readable, and options that read another file are refused.
Then (2026-12-17, topic security-outside-text) a teammate's Jira comment that asks for a change is done only inside the ticket's scope. An ask outside it becomes a question on the card. Text from outside, such as comments and PR texts, reaches a session marked as facts about the work, never as orders. Why: anyone who can comment on a ticket could order code. The maintainer agreed on 2026-12-17 ([sec-text-1]). The downside: sometimes one more question.
Then (2026-12-18, topic guard-refuses-harmless-steps) the guard parses shell commands with `brush-parser` 0.5.0 instead of `tree-sitter-bash`. `tree-sitter-bash` added 1.37 MiB to the release binary (limit 1 MiB) and ran at 8.164 ms median (-1.599 ms). `brush-parser` passed macOS, Linux, and Windows checks with full parity, added 0.24 MiB, and ran at 10.879 ms median (+1.116 ms).
Then (2026-12-22, decided by the dev chat) `--load-restrictor LoadRestrictionsNone` is refused for kustomize. It lets a kustomization load any file on the Mac, against the rule of 2026-12-17. The downside is that an overlay which loads a file from outside its own folder is now built by CI only, not by a session.
