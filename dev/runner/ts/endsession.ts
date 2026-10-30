// Ends Claude sessions the dev board's Sessions card names: End on a row, or Clean up on its title (the maintainer,
// 2026-10-15: "expand that and see all session, inspect them, end them if eneded, or ask you to end them, clean-up").
// Each pid is ended only while it is still that session, the agreed live rule: a claude process runs by that pid, its
// record (~/.claude/sessions/<pid>.json, or CLAUDE_CONFIG_DIR's) still names that session id, and the process started
// no later than the record says it did (a crashed session leaves its record, and its pid may go to another program).
// The board's reader lists a session by the same rule (devboard/hooks/reader/sessions.ts).
//
//     run-queue.sh endsession <pid> <session id> [<pid> <session id> ...]
//
// One line each: "ended <pid>", "gone <pid>" (no longer that session: nothing ended) or "failed <pid>: <why>".
// Exits 0 when none failed. Pure: the rule; tools/endsession.mjs reads the record and ps, and ends the pid.

export const SLACK = 60                             // seconds: the process starts a little before it writes its record
export const CLAUDE = /^\/?(?:claude|agy)( |$)/     // its command (a session of Claude's or Antigravity's), as the reader's
                                                    // procs table reads it: at the command's start
export const USAGE = 'run-queue.sh endsession <pid> <session id> [<pid> <session id> ...]'

const INT = /^\s*[+-]?\d+\s*$/

// ps's elapsed time, [[dd-]hh:]mm:ss, in seconds; null when not one
export function seconds(etime: string): number | null {
  const text = etime.trim()
  const cut = text.lastIndexOf('-')
  const days = cut < 0 ? '' : text.slice(0, cut)
  const parts = (cut < 0 ? text : text.slice(cut + 1)).split(':')
  if (!parts.every((p) => INT.test(p)) || (days && !INT.test(days))) return null
  if (parts.length !== 2 && parts.length !== 3) return null
  return Number(days || 0) * 86400 + parts.reduce((total, p) => total * 60 + Number(p), 0)
}

// Whether the pid is still the session <sid>: its <record> names <sid>, a claude runs by it (<ran>: for how many
// seconds; null when none), it started no later than the record; <now> in seconds
export function still(record: Record<string, unknown>, sid: string, ran: number | null, now: number) {
  if (!sid || record.sessionId !== sid) return false
  if (ran === null) return false
  const started = record.startedAt
  if (typeof started !== 'number') return false
  return now - ran <= started / 1000 + SLACK
}

// The exit status of a run's lines: 1 when one failed
export const statusOf = (lines: string[]) => (lines.some((l) => l.startsWith('failed ')) ? 1 : 0)
