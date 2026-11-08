// The flow watch's look (the watchdog hosts it, at most once per 10 min): PR Watch's tables and the last day's moves in,
// read through prw (`prw tables --json`, `prw state moves --since <day> --json`), the open signals (flow.ts) out, kept
// in state/flow.json; each new one is told to the dev session pr-watch-dev in one line, once. A session that cannot be
// reached leaves them unsaid for the next look. A read that fails is said once in queue.log with its reason, and the
// signals stay as they were. No AI runs for a look that has nothing new.
import { notes, SLEEP_FILE } from '../../devboard/hooks/reader/sleep.ts'
import type { ControlWorld } from './control.ts'
import { DEV, EVERY, FILE, merged, movesOf, signalsOf, tablesOf, type Saved } from './flow.ts'
import type { PrwRead } from './prw.ts'

export type FlowWorld = Pick<ControlWorld, 'read' | 'write' | 'say'> & {
  seconds(): number                                 // seconds since 1970
  manualChecks(): boolean                           // PR Watch's checks are Manual (check_interval 0)
  tables(): PrwRead                                 // what `prw tables --json` gave
  moves(since: string): PrwRead                     // what `prw state moves --since <since> --json` gave
  tell(name: string, text: string): { status: 'sent' | 'unreached' | 'failed'; why: string }   // to that session
}

type File = { at: number; failed: string; signals: Saved[] }

function fileOf(text: string): File {
  try {
    const got = JSON.parse(text)
    return { at: Number(got.at) || 0, failed: String(got.failed ?? ''), signals: Array.isArray(got.signals) ? got.signals : [] }
  } catch {
    return { at: 0, failed: '', signals: [] }
  }
}

// The tables and the moves of this look, or the one reason a read failed ('' none)
function reads(w: FlowWorld, now: Date) {
  const t = w.tables()
  const tables = 'json' in t ? tablesOf(t.json) : null
  if (!tables) return { tables, moves: null, failed: 'failed' in t ? t.failed : 'prw tables gave no tables list' }
  const m = w.moves(new Date(now.getTime() - 24 * 3600 * 1000).toISOString().slice(0, 10))   // yesterday's day, UTC as prw reads it
  const moves = 'json' in m ? movesOf(m.json) : null
  return { tables, moves, failed: moves ? '' : 'failed' in m ? m.failed : 'prw state moves gave no moves list' }
}

export function flowLook(w: FlowWorld) {
  const saved = fileOf(w.read(FILE))
  if (w.seconds() - saved.at < EVERY) return
  const now = new Date(w.seconds() * 1000)
  const got = reads(w, now)
  if (!got.tables || !got.moves) {                  // a failed read: said once, the signals stay as they were
    if (got.failed !== saved.failed) w.say(`watchdog: flow: ${got.failed}`)
    w.write(FILE, JSON.stringify({ ...saved, at: w.seconds(), failed: got.failed }, null, 1) + '\n')
    return
  }
  const open = signalsOf(got.moves, got.tables, now, notes(w.read(SLEEP_FILE)), w.manualChecks())
  const signals = merged(saved.signals, open, now.toISOString())
  const unsaid = signals.filter((s) => !s.said)
  let file: File = { at: w.seconds(), failed: '', signals }
  if (unsaid.length > 0) {
    const told = w.tell(DEV, unsaid.map((s) => s.line).join('\n'))
    if (told.status === 'sent') file = { ...file, signals: signals.map((s) => ({ ...s, said: s.said || unsaid.includes(s) })) }
    else w.say(`watchdog: flow: ${DEV} not reached (${told.why})`)
  }
  w.write(FILE, JSON.stringify(file, null, 1) + '\n')
}
