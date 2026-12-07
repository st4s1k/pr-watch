## Settle

*Hand this chat over and start fresh. The ticket goes on; only the chat is cleared.*

A long ticket chat gets heavy: every reply rereads all of it. Settle writes a note in the ticket's `WORK.md`, clears the
chat, and starts a fresh one from that note. When you have `/settle` and `/handover`, the user can also type them. With a
ticket both follow these steps. With no ticket, follow "With no ticket" below. Your team skill may change this section,
as it changes any other step.

### Can this session clear?

Clear only when you have the tool `mcp__ticket-settle__clear`. Without it (no mod, a `claude -p` run, a session on
Antigravity, a session PR Watch started): still write the hand-over note, then ask the person to clear the chat and
resume from the note. Work as before until then, and say so in one line. The tool refuses by itself in a
session PR Watch started.

### When

On your own, hand over and clear:

- **After finished work.** A subtask is pushed and recorded in `WORK.md`, or a PR is opened and its notes are posted.
- **During a long wait on someone other than the user.** A reviewer, CI that takes long, the architect, another session.
  Long means more than a few minutes of real waiting.

Do not clear on your own:

- On a question to the user. They answer in this chat, so keep it.
- For a short wait. A fresh chat rereads this skill, TEAM.md and `WORK.md` (about 20k tokens), more than a short wait
  saves.
- With edits that are not committed and not recorded, a test or build still running, or a lock held on a folder.
  Finish or record them first.

When the user asks to settle (or types `/settle`, when you have it), do it now, whatever the moment. Put anything uncommitted in the note instead of
refusing.

### How

1. Record the work first, as step 6 says: `## Done`, `## In progress`, `## Todo`. The hand-over adds to those; it never
   replaces them.
2. Write `## Hand-over <name>` at the end of `WORK.md`. `<name>` is this session's name, `<CODE>-<repo>` (the ticket
   board gives it; no name yet: the story key and the repo folder). Read `WORK.md` first and check its time: another
   session may have written, and the folder is not under git. One section per session; replace yours, never another's.
3. The section holds, as short lines:
   - **Cut off:** where the work stopped, in one line.
   - **Next:** the one next step.
   - **Branch:** its name, and its state (clean, or the uncommitted files and why).
   - **Waiting on:** who, for what, since when. The open question word for word, if there is one. The chat is wiped,
     so a question only on the screen is lost.
   - **Do not redo:** what is done and checked, so the fresh chat trusts it.
4. Read the section back. Is `Next` enough for a reader who saw nothing of this chat? If not, fix it.
5. Call `mcp__ticket-settle__clear` with the story or subtask `key` and the hand-over `name`, when you have it. Else
   ask the person to clear the chat.
6. End the turn with exactly this line and nothing after it: `Handed over: <KEY>. Clearing.`

The chat clears at the end of that turn and a fresh chat starts with a prompt that begins `Resume` and the key.

### Resume

A prompt that begins with the word Resume and a ticket key means you are the fresh chat. In order:

1. Load `ticket-workflow` (the team skill) as for any ticket, then read `WORK.md` top to bottom.
2. Find the `## Hand-over <name>` the prompt names. Not there: list the hand-over sections, take the one for this repo,
   and say which. None: say so and go on from `## In progress`.
3. Call `mcp__ticketboard__open` with the key, when you have it.
4. Check what moved while the chat was gone: `git status`, the branch, the PR and its CI, new review comments, the
   `WORK.md` time.
5. Do `Next`. Do not redo what `Do not redo` lists.
6. If it waits on someone, see whether the answer came. Came: act on it. Not yet: say in one line who it waits on and
   stop. Do not poll in a loop. A question to the user is asked again in full.
7. Delete your hand-over section from `WORK.md` once the work is picked up. Read the file again right before you
   write; another session may have changed it.

### With no ticket

A session with no ticket has no `WORK.md`. It writes a hand-over file instead.

- **Place:** the session's Claude project folder, under `~/.claude/projects/`. It is the folder that holds this
  session's transcript. The command's args give it when known. Never write the file in the repo.
- **Name:** `handover-<session name>.md`, with the `/rename` name. No name: the session id.
- **Lines:**
  - **Cut off:** where the work stopped.
  - **Next:** the one next step.
  - **Waiting on:** who, for what, since when. The open question word for word.
  - **Do not redo:** what is done and checked.
  - **Uncommitted:** the files and why.

On `/handover`:

1. Write the file, then read it back.
2. Call `mcp__ticket-settle__clear` with `file`, when you have it. Else ask the person to clear the chat and name the
   file.
3. End the turn with exactly this line: `Handed over. Clearing.`

On `/settle`:

1. Mark the work done: what is finished goes in **Do not redo**.
2. Save the work's lessons to `memory/` in that project folder: one file per lesson, one line each in its `MEMORY.md`.
3. Do the `/handover` steps.

Resume, for a prompt that starts `Resume from the hand-over file`:

1. Read the file.
2. Check what moved meanwhile (`git status` in a repo).
3. Do **Next**.
4. Delete the file once the work is picked up.

### The board

It ignores the section. Put nothing in it that the board should read: the subtask table, `Check:` lines and Acceptance
rows stay in their own places. A Slack link in it would show in the board's Slack card, so write links where they live.
