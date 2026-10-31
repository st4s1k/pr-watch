// What waits on nobody in the development flow (Stuck: a runner stopped, a failed test, a lane out of the watchdog's
// doctors, the watchdog off).
import type { BoardData, StuckRow } from '../model.ts'
import { calm } from '../finished.ts'

const row = (key: string, tone: StuckRow['tone'], what: string, since = ''): StuckRow => ({ key, tone, what, since, minutes: null })

// The rows, red first, then amber, oldest first
export function stuck(d: BoardData): StuckRow[] {
  const rows: StuckRow[] = []
  const r = d.runner
  if (!r.running && r.stopped && !calm(r.stopped)) {
    const s = r.stopped
    rows.push(row(`stopped:${s.time}:${s.item}`, 'error', 'runner stopped: ' + (s.why || 'see the log'), s.time || ''))
  }
  for (const f of [...(d.failing || []), ...(d.testing?.failed || [])]) {
    rows.push(row('failed:' + f.test, 'error', f.test.split('.').pop() + ' failed: ' + f.error))
  }
  // The runners that wait for an item: red when one stopped (the watchdog's doctor looks at it), amber when one is off with items waiting
  for (const [lane, key, name, noun] of [[d.bugs, 'bugs', 'bug runner', 'bug'], [d.testfix, 'testfix', 'tests runner', 'failing test'],
    [d.rust, 'rust', 'Rust runner', 'Rust item']] as const) {
    const x = lane?.runner
    if (x?.stopped && !calm(x.stopped)) {
      const s = x.stopped
      rows.push(row(`${key}-stopped:${s.time}:${s.item}`, 'error', name + ' stopped: ' + (s.why || 'see the log'), s.time || ''))
    } else if (x?.state === 'off' && !d.stop && lane?.queue?.count) {
      const n = lane.queue.count
      rows.push(row(`${key}-off`, 'warning', n + ' ' + noun + (n !== 1 ? 's' : '') + ' wait: the ' + name + ' is not running'))
    }
  }
  const w = d.watchdog
  for (const l of w.full ?? []) {                    // a lane out of doctors: red only while it is stopped or stuck
    rows.push(row(`doctors:${l.lane}:${l.free}`, l.down ? 'error' : 'warning',
      `${l.name}: ${l.used} of ${w.doctors_max} doctors used, next free at ${l.free}`))
  }
  if (!w.running && r.running && !d.stop) {          // Stop ends the watchdog first: no alarm
    rows.push(row('watchdog-off', 'warning', 'the watchdog is not running'))
  }
  const seen = new Set<string>()
  const kept = rows.filter((x) => !seen.has(x.key) && !!seen.add(x.key))
  return kept.sort((a, b) => Number(a.tone !== 'error') - Number(b.tone !== 'error') || (b.minutes || 0) - (a.minutes || 0))
}
