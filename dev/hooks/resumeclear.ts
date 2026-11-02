// run-queue.sh resume-after-clear [notes]: a SessionStart hook (matcher "clear") for sessions opened in the pr-watch
// clone. After /clear in the pr-watch-dev session it hands Claude the top block of resume-here.md (and /settle's
// hand-over, state/settle-handover.md, once) and starts a detached
// child that, about 2 s later, types "resume" + Enter into the session's Ghostty terminal, so the maintainer types only
// /clear. Other sessions get nothing. Never blocks, always exit 0.
// Claude Code ignores "initialUserMessage" in an interactive session (seen 2026-10-20), so the hook cannot start a turn
// itself. The session runs in plain Ghostty (no tmux), so the child uses Ghostty's AppleScript "input text" and "send
// key" on the terminal whose title holds the session's name: no System Events keystrokes, no focus needed.
// RESUME_SENDER (a program run with the text) and RESUME_DELAY (seconds) are for tests.
// The maintainer (2026-10-20): "I see a repetitive pattern, with /clear -> resume ... I usually think of how to automate
// it"; yes to sending resume by itself and to keeping only the top block of the notes.
//
//     resume-after-clear [notes]     notes: resume-here.md by default
//
// Pure: resumeclear.mjs reads the hook's JSON, the session records and the processes, and starts the child.
import { splitLines } from '../devboard/hooks/reader/io.ts'

export const NAME = 'pr-watch-dev'

// Types text (argv 1) + Enter into the Ghostty terminal titled with the session's name (argv 2), if exactly one is
export const SEND_SCRIPT = 'on run argv\n tell application "Ghostty"\n set hits to {}\n repeat with t in terminals\n' +
  ' if name of t contains (item 2 of argv) then set end of hits to t\n end repeat\n' +
  ' if (count of hits) is not 1 then return\n set t to item 1 of hits\n' +
  ' input text (item 1 of argv) to t\n delay 0.3\n send key "enter" to t\n end tell\nend run'

export type SessionRecord = { sessionId?: unknown; name?: unknown }

// The session's name from its record: by its id, or by its process while the record still has the old id. <records>:
// Claude Code's session records by pid; <ancestors>: this hook's parent processes, nearest first (asked one by one)
export function ownName(sessionId: string, records: Map<number, SessionRecord>, ancestors: Iterable<number>) {
  const nameOf = (r: SessionRecord) => (typeof r.name === 'string' ? r.name : '')
  for (const r of records.values()) if (r.sessionId === sessionId) return nameOf(r)
  for (const pid of ancestors) {
    const r = records.get(pid)
    if (r) return nameOf(r)
  }
  return ''
}

// The first "# Now" block of the notes, up to its next heading
export function topBlock(notes: string) {
  const block: string[] = []
  for (const line of splitLines(notes)) {
    if (line.startsWith('#') && block.length) break
    if (line.startsWith('# Now') || block.length) block.push(line)
  }
  return block.join('\n').trim()
}

// What the hook prints after /clear in the dev session: the hand-over as context for Claude, and /settle's when it
// left one (board-window settle save writes it; it may carry the maintainer's message that opened a new topic)
export const resumeOutput = (notesPath: string, block: string, handover = '') => JSON.stringify({ hookSpecificOutput: {
  hookEventName: 'SessionStart', additionalContext: 'The maintainer ran /clear; this hook types "resume" for them in a ' +
    `moment. The hand-over from before /clear, the top of ${notesPath}:\n\n${block}\n\nThis session's crons outlive /clear ` +
    '(CronList shows them): what they check needs no checking again now. Answer in a few short lines, then go on.' +
    (handover ? '\n\nThe hand-over of /settle (answer the maintainer\'s message in it first):\n\n' + handover : '') } })
