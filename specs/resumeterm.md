# Open terminal reopens a closed review session, with its memory

The maintainer (2026-10-02): "I want to be able to resume any session (under the hood) that had a terminal just by
clicking open terminal, and if it was closed, resume it, but the question is, how do we handle incoming changes, it
requires a new session". Today a review's tmux session closes stay_open_minutes (30) after its pass and its terminal
is gone.

Build:
- Record each background session's Claude session id and its folder when it starts (review passes and private
  reviews; `--session-id <uuid>` given by pr-watch, kept in the pass's record).
- **Open terminal** shows on every card whose PR had a session, not only while one is open. Live: as today. Closed:
  pr-watch starts `claude --resume <id>` in a new window on its own tmux server, in the same folder (a worktree that
  was removed is added again at the same path and the reviewed head, as Claude Code finds a session by its folder),
  with the same allowed list and hook, then the terminal opens on it. It closes again stay_open_minutes after the
  last input. The button reads "Reopen terminal" while closed; its hover says from when.
- The session that opens is the PR's latest pass; a running pass's live one first.
- **Changes since:** the terminal's top bar says "Review of 1a2b3c4 · the PR is now at 5d6e7f8 (2 pushes since)"
  when the head moved; nothing is typed into the session (no tokens). A review of the new head is always a new
  session (Review now, or the push's own pass): a reopened one only answers about what it reviewed (it may read git
  for the rest).
- Nothing to reopen (no id recorded, Claude Code no longer has it, its folder cannot be made again): the button says
  why on the card, never a dead terminal.
- Only on the Mac's own page (as the terminal today). Settings: nothing new.
- Tests (fake tmux and claude): the id recorded at start; Open terminal on a closed session starts `claude --resume
  <id>` in the right folder (the worktree added again) and attaches; the top bar with a moved head; the latest pass
  chosen; the failure texts.
- DECISIONS.md: "A closed review session reopens with its memory; a new head always gets a new session", with the
  maintainer's words.

**The newer session wins** (the maintainer, 2026-10-02): "when I open a resumed session and a new changes come and a
new sessions starts, I want it to be safe cause the new session is priority, I want the session to check before making
any changes if a newer session is active and inform the user, and suggest to close the terminal and reopen it".
- In code, not in the prompt: the hook pr-watch passes with the session (`--settings`) gets one more check on every
  step that changes something (a gh call that posts or edits, a git command that writes, Edit/Write, pr-watch's own
  write commands): it asks pr-watch whether a newer session of this PR is running or queued to start (a pass for a
  newer head, or a later pass of the same head). If so, the step is refused with: "A newer review of this PR
  (<head>) is running since <time>. This session is about <old head>: nothing it changes now. Close this terminal and
  reopen it to get the new one." Reading stays allowed.
- The terminal's top bar on the dashboard says "A newer review is running" with Reopen (closes this terminal's view and
  opens the newer session's); the old session is not killed (its history stays, Export below).
- The new session never shares a folder with a reopened one: a reopened session keeps the folder of its own pass;
  a new pass gets its own (as "Reviews at once" makes each pass's worktree its own).

**Export** (the maintainer: "if the user needs the history of that old session there should be an export button or
something"): on the terminal's top bar, for any session (live, reopened or closed): pr-watch turns the session's
Claude Code transcript (`~/.claude/projects/<folder>/<id>.jsonl`) into one readable Markdown file, in code (no
session, no tokens): the PR, heads, times, then each turn (your messages, its answers, each command with its
description, tool results folded to their first lines), and saves it to `<state_dir>/exports/<repo>-<n>-<head>-<time>.md`,
then shows it in Finder (in the Mac's page; the phone gets the file as a download). Tests: a sample transcript
becomes the expected Markdown; the hook refuses a write and allows a read when a newer pass runs, allows both when
none does; Reopen switches to the newer session.
