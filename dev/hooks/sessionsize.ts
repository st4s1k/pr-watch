// run-queue.sh session-size-reminder: a UserPromptSubmit hook for sessions opened in the pr-watch clone. When this
// session's transcript passes 5 MB it adds one reminder to Claude's context: save progress first (the open topic's file in dev/topics/,
// memory), then Claude runs /handover itself and never asks the maintainer to type it. Again only after 5 MB more. Never blocks,
// always exit 0. The maintainer (2026-10-04): "remind me to clear the chat ... from time to time, have a limit of some
// kind ... but before suggesting always save progress somewhere, so that info isn't lost". Pure: sessionsize.mjs reads
// the hook's JSON, the transcript's size and what was said before (state/.session-size-reminded.json).

export const FIRST_MB = 5
export const STEP_MB = 5

// Python's "{:.0f}": to the nearest whole number, a half to the even one
function whole(x: number) {
  const down = Math.floor(x)
  return String(x - down === 0.5 ? (down % 2 === 0 ? down : down + 1) : Math.round(x))
}

// The reminder for a transcript of <sizeMb>, last reminded at <last> MB (undefined: never); null when none is due
export function reminder(sizeMb: number, last: number | undefined, topics: string): string | null {
  if (sizeMb < FIRST_MB || (last !== undefined && sizeMb < last + STEP_MB)) return null
  return `This session's transcript is ${whole(sizeMb)} MB (the limit is ${FIRST_MB} MB, then every ${STEP_MB} MB more): ` +
    'every reply rereads it. Before answering, save progress so nothing is lost: what is in flight and what ' +
    `waits for the maintainer into the open topic's file ${topics}/<name>.md, ` +
    'and memory for anything settled. Then, at the first point where the open topic waits only on agents or ' +
    'on the maintainer, run /handover yourself (never ask the maintainer to type it) and say in one line where ' +
    'the notes are.'
}

// What the hook prints: the reminder as context for Claude
export const reminderOutput = (note: string) =>
  JSON.stringify({ hookSpecificOutput: { hookEventName: 'UserPromptSubmit', additionalContext: note } })
