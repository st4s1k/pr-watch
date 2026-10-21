// The flow watch's look (the watchdog hosts it, at most once per 10 min): PR Watch's tables and move log in, the open
// signals (flow.ts) out, kept in state/flow.json; each new one is told to the dev session pr-watch-dev in one line,
// once. A session that cannot be reached leaves them unsaid for the next look. With no tables yet (PR Watch's next
// release) only the first kind of signal comes, and the day's first message says why. No AI runs for a look that has
// nothing new.
import { ymd } from '../../devboard/hooks/reader/clock.ts'
import { notes, SLEEP_FILE } from '../../devboard/hooks/reader/sleep.ts'
import type { ControlWorld } from './control.ts'
import { DEV, EVERY, FILE, merged, movesIn, NO_TABLES, signalsOf, tablesOf, type Saved } from './flow.ts'

export type FlowWorld = Pick<ControlWorld, 'read' | 'write' | 'say'> & {
  seconds(): number                                 // seconds since 1970
  states(): string | null                           // what `pr-watch-ctl.sh states --json` prints; null: it failed
  appLog(path: string): string                      // PR Watch's state-machine.log, '' when none
  appState(): string                                // PR Watch's state folder
  tell(name: string, text: string): { status: 'sent' | 'unreached' | 'failed'; why: string }   // to that session
}

type File = { at: number; day: string; signals: Saved[] }

function fileOf(text: string): File {
  try {
    const got = JSON.parse(text)
    return { at: Number(got.at) || 0, day: String(got.day ?? ''), signals: Array.isArray(got.signals) ? got.signals : [] }
  } catch {
    return { at: 0, day: '', signals: [] }
  }
}

export function flowLook(w: FlowWorld) {
  const saved = fileOf(w.read(FILE))
  if (w.seconds() - saved.at < EVERY) return
  const now = new Date(w.seconds() * 1000)
  const found = tablesOf(w.states())
  const log = w.appLog(found?.log || `${w.appState()}/state-machine.log`)
  const open = signalsOf(movesIn(log.split('\n')), found?.tables ?? null, now, notes(w.read(SLEEP_FILE)))
  // no tables this look (the command failed, or is not there yet): the last look's signals from them stay as they were
  const held = found ? [] : saved.signals.filter((s) => s.kind !== 'refused')
  const signals = [...merged(saved.signals, open, now.toISOString()), ...held]
  const unsaid = signals.filter((s) => !s.said)
  const day = ymd(now)
  const why = !found && saved.day !== day && unsaid.length > 0   // the day's first message says why there are no limits
  let file: File = { at: w.seconds(), day: saved.day, signals }
  if (unsaid.length > 0) {
    const told = w.tell(DEV, [...(why ? [NO_TABLES] : []), ...unsaid.map((s) => s.line)].join('\n'))
    if (told.status === 'sent') {
      file = { ...file, day: why ? day : saved.day, signals: signals.map((s) => ({ ...s, said: true })) }
    } else {
      w.say(`watchdog: flow: ${DEV} not reached (${told.why})`)
    }
  }
  w.write(FILE, JSON.stringify(file, null, 1) + '\n')
}
