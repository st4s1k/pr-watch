// The session size reminder's reads and writes (sessionsize.ts says what it does): the hook's JSON on stdin, the
// transcript's size, state/.session-size-reminded.json (each session's size when last reminded). Run as run-queue.sh
// session-size-reminder (runner/ts/tools/session-size-reminder.mjs); anything failing: nothing said, exit 0
import { readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { FIRST_MB, reminder, reminderOutput } from './sessionsize.ts'

export function main() {
  try {
    const hook = JSON.parse(readFileSync(0, 'utf8'))
    const path = hook.transcript_path || ''
    const session = hook.session_id || ''
    let sizeMb = 0
    try {
      sizeMb = path ? statSync(path).size / 1e6 : 0
    } catch {
      sizeMb = 0                                     // no such transcript
    }
    if (sizeMb < FIRST_MB) return 0
    const t = fileURLToPath(new URL('..', import.meta.url))   // the tools root (world.mjs's folders().t), not loaded:
    const file = join(t, 'state', '.session-size-reminded.json')   // this hook runs on every prompt
    let state = {}
    try {
      state = JSON.parse(readFileSync(file, 'utf8'))
    } catch {
      state = {}
    }
    const note = reminder(sizeMb, state[session] ?? undefined, join(t, 'notes', 'resume-here.md'))
    if (!note) return 0
    state[session] = sizeMb
    writeFileSync(file, JSON.stringify(state))
    console.log(reminderOutput(note))
  } catch {
    // never blocks
  }
  return 0
}
