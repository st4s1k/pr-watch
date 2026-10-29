// The flow watch's look (the watchdog hosts it, at most once per 10 min): PR Watch's tables and move log in, the open
// signals (flow.ts) out, kept in state/flow.json; each new one is told to the dev session pr-watch-dev in one line,
// once. A session that cannot be reached leaves them unsaid for the next look. With no tables yet (PR Watch's next
// release) only the first kind of signal comes, and the day's first message says why. A truth signal (flowtruth.ts) is
// told only on the look after the one that first saw it (the app's two checks write at different times), and queued
// as a bug item by the watch itself. No AI runs for a look that has nothing new.
import { ymd, ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { notes, SLEEP_FILE } from '../../devboard/hooks/reader/sleep.ts'
import { inQueue, type Item } from './bugitems.ts'
import type { ControlWorld } from './control.ts'
import { DEV, EVERY, FILE, merged, movesIn, NO_TABLES, signalsOf, tablesOf, type Saved, type Table } from './flow.ts'
import { prSides, ticketSides, truthItem, truths, unknownIds } from './flowtruth.ts'

export type FlowWorld = Pick<ControlWorld, 'read' | 'write' | 'say'> & {
  seconds(): number                                 // seconds since 1970
  states(): string | null                           // what `pr-watch-ctl.sh states --json` prints; null: it failed
  appLog(path: string): string                      // PR Watch's state-machine.log: its kept days, then today's; '' when none
  appState(): string                                // PR Watch's state folder
  appFile(name: string): string                     // a file of it by its relative name, '' when none
  queued(): string                                  // the queue's text now (bugitems.ts inQueue)
  queueBug(item: Item): { ok: boolean; said: string }   // queue-add: the item in the bugs queue
  clean(text: string): string                       // the text as queue-add writes it (tests/strings.sh's words put out)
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

// The truth signals: the app's kept PRs and ticket steps against GitHub's and Jira's last reads, from its own files;
// <unknown>: the signals whose side has no facts this look (kept as they were)
function truthsOf(w: FlowWorld, tables: Table[], now: Date) {
  const kept = (name: string) => w.appFile(name)
  const sides = [...prSides(kept('dashboard-cards.json'), kept('merged/read.json'), kept('myprs/states.json'), now),
    ...ticketSides(kept('tickets/read.json'), kept('tickets/states.json'), now)]
  return { open: truths(sides, tables), unknown: unknownIds(sides) }
}

// A truth signal just told is a bug item, unless its title is queued already
function queueTruth(w: FlowWorld, s: Saved, at: string) {
  const item = truthItem(s, at)
  if (inQueue(w.queued(), w.clean(item.title))) return
  const took = w.queueBug(item)
  if (!took.ok) w.say(`watchdog: flow: not queued (${took.said})`)
}

export function flowLook(w: FlowWorld) {
  const saved = fileOf(w.read(FILE))
  if (w.seconds() - saved.at < EVERY) return
  const now = new Date(w.seconds() * 1000)
  const found = tablesOf(w.states())
  const log = w.appLog(found?.log || `${w.appState()}/state-machine.log`)
  const truth = found ? truthsOf(w, found.tables, now) : { open: [], unknown: new Set<string>() }
  const open = [...signalsOf(movesIn(log.split('\n')), found?.tables ?? null, now, notes(w.read(SLEEP_FILE))), ...truth.open]
  // no tables this look (the command failed, or is not there yet): the last look's signals from them stay as they were
  // and a truth signal whose side is unknown this look stays too
  const held = found ? saved.signals.filter((s) => truth.unknown.has(s.id)) : saved.signals.filter((s) => s.kind !== 'refused')
  const signals = [...merged(saved.signals, open, now.toISOString()), ...held]
  // a truth signal is told only when seen again now, a look after the first (one check may be mid-move)
  const again = (s: Saved) => truth.open.some((t) => t.id === s.id) && now.getTime() - Date.parse(s.first) >= EVERY * 1000
  const unsaid = signals.filter((s) => !s.said && (s.kind !== 'truth' || again(s)))
  const day = ymd(now)
  const why = !found && saved.day !== day && unsaid.length > 0   // the day's first message says why there are no limits
  let file: File = { at: w.seconds(), day: saved.day, signals }
  if (unsaid.length > 0) {
    const told = w.tell(DEV, [...(why ? [NO_TABLES] : []), ...unsaid.map((s) => s.line)].join('\n'))
    if (told.status === 'sent') {
      file = { ...file, day: why ? day : saved.day, signals: signals.map((s) => ({ ...s, said: s.said || unsaid.includes(s) })) }
      for (const s of unsaid.filter((u) => u.kind === 'truth')) queueTruth(w, s, ymdhm(now))
    } else {
      w.say(`watchdog: flow: ${DEV} not reached (${told.why})`)
    }
  }
  w.write(FILE, JSON.stringify(file, null, 1) + '\n')
}
