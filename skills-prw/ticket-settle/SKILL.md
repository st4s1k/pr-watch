---
name: ticket-settle
description: 'Hand a ticket over to a fresh chat: write a hand-over section in the ticket''s WORK.md, then clear the chat and resume from it. Use after finished work or a long wait on someone other than the user; and when a prompt starts "Resume <KEY>".'
metadata:
  skill-docs-version: "1"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

# Hand a ticket over to a fresh chat

A long ticket chat gets heavy: every reply rereads all of it. This skill clears the chat at a good moment and
starts a fresh one from a note in the ticket's `WORK.md`. It is the ticket-workflow's own; nothing else shares its
tool or files.

## Before anything: can this session clear?

Clear only when the tool `mcp__ticket-settle__clear` exists. No such tool (the mod is not installed, a `claude -p`
run, a session PR Watch started): do not hand over. Work as before and say so in one line. The tool also refuses by
itself in a session PR Watch started; run `printenv PR_WATCH_BACKGROUND` if unsure: any output means do not clear.

## When to hand over

Hand over, then clear:

- **Finished work.** A subtask is pushed and recorded in `WORK.md`, or a PR is opened and its notes are posted.
- **A long wait on someone other than the user.** A reviewer, CI that takes long, the architect, another session.
  Long means more than a few minutes of real waiting.

Do not clear:

- On a question to the user. They answer in this chat, so keep it.
- For a short wait. A fresh chat rereads the ticket-workflow skill, TEAM.md and `WORK.md` (about 20k tokens), more
  than a short wait saves.
- With edits that are not committed and not recorded, a test or build still running, or a lock held on a folder.
  Finish or record them first.

## How to hand over

1. Record the work first, as ticket-workflow step 6 says: `## Done`, `## In progress`, `## Todo`. The hand-over adds
   to those; it never replaces them.
2. Write `## Hand-over <name>` at the end of `WORK.md`. `<name>` is this session's name, `<CODE>-<repo>` (the
   ticket board gives it; no name yet: the story key and the repo folder). Read `WORK.md` first and check its time:
   another session may have written, and the folder is not under git. One section per session; replace yours, never
   another's.
3. The section holds, as short lines:
   - **Cut off:** where the work stopped, in one line.
   - **Next:** the one next step.
   - **Branch:** its name, and its state (clean, or the uncommitted files and why).
   - **Waiting on:** who, for what, since when. The open question word for word, if there is one. The chat is wiped,
     so a question only on the screen is lost.
   - **Do not redo:** what is done and checked, so the fresh chat trusts it.
4. Read the section back. Is `Next` enough for a reader who saw nothing of this chat? If not, fix it.
5. Call `mcp__ticket-settle__clear` with the story or subtask `key` and the hand-over `name`.
6. End the turn with exactly this line and nothing after it: `Handed over: <KEY>. Clearing.`

The chat clears at the end of that turn and a fresh chat starts with the prompt `Resume <KEY>. ...`.

## Resume

A prompt that starts `Resume <KEY>` means you are the fresh chat. Do these in order:

1. Load `ticket-workflow` as for any ticket, then read `WORK.md` top to bottom.
2. Find `## Hand-over <name>` named in the prompt. Not there: list the hand-over sections, take the one for this repo,
   and say which. None: say so and go on from `## In progress`.
3. Call `mcp__ticketboard__open` with the key.
4. Check what moved while the chat was gone: `git status`, the branch, the PR and its CI, new review comments, the
   `WORK.md` time.
5. Do `Next`. Do not redo what `Do not redo` lists.
6. If it waits on someone, see whether the answer came. Came: act on it. Not yet: say in one line who it waits on and
   stop. Do not poll in a loop. A question to the user is asked again in full.
7. Delete your hand-over section from `WORK.md` once the work is picked up. Read the file again right before you
   write; another session may have changed it.

## What the ticket board does with it

It ignores the section. Put nothing in it that the board should read: the subtask table, `Check:` lines and
Acceptance rows stay in their own places. A Slack link in it would show in the board's Slack card, so write links where
they live.
