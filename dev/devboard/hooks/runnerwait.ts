// What an In flight card says with nothing in flight: what its runner waits for, in place of "Nothing builds or ships
// now." (the maintainer, 2026-10-12, on that line while the runner waited for the bug runner's release: "would be nice
// to know why"). The runner's: stopped and why, the ship lock, a pause by you or by the health check, the usage gate
// ("Waits for room · about 02:10."); the line stays only when it has nothing to do. The bug runner's card says its
// lock waits the same way. The tools' card says in one line why their runner builds nothing ("Tools runner paused by
// the usage gate · room about 06:59"). Pure, no $.
import { roomAbout } from './gate.ts'
import type { BoardData, LockWait } from './model.ts'
import type { Said } from './lanes.ts'
import { toolsState } from './toolsrunner.ts'

export const NOTHING: Said = { key: 'none', segs: [{ t: 'Nothing builds or ships now.', c: 'inactive' }] }

// A wait in amber, and what follows on a line of its own: each line whole on a card 60 columns wide
const say = (key: string, t: string, more = ''): Said[] =>
  [{ key, segs: [{ t, c: 'warning' }] }, ...(more ? [{ key: key + '-more', segs: [{ t: more, c: 'inactive' as const }] }] : [])]

// "Waits for the bug runner's release v1.154.3." over "Since 13:25. Then it pushes the queue change."
export const lockSaid = (w: LockWait): Said[] => [
  { key: 'lock', segs: [{ t: 'Waits for ', c: 'inactive' }, { t: w.holder, b: true }, { t: '.', c: 'inactive' }] },
  { key: 'lock-then', segs: [{ t: 'Since ' + w.since + '. Then it ' + w.then + '.', c: 'inactive' }] },
]

// Not running: stopped by you, stopped and why, or never started; none while it runs
function down(d: BoardData): Said[] {
  const r = d.runner
  if (r.running) return []
  if (d.stop) return say('stop', 'Stopped by you.')
  const s = r.stopped
  if (!s) return say('off', 'Not running.')
  return [{ key: 'stopped', segs: [{ t: 'Stopped' + (s.time ? ' at ' + s.time : '') + (s.why ? ': ' + s.why : '') + '.', c: 'error' }] }]
}

// The runner's latest wait, the line under its card's title; none where its own Pause line says it already
export function buildWait(d: BoardData): Said[] {
  const r = d.runner
  const p = d.pause
  const stopped = down(d)
  if (stopped.length) return stopped
  if (r.waits) return lockSaid(r.waits)
  if (d.lane_pauses?.queue) return []
  if (p?.by === 'you') return say('pause', 'Paused by you.', 'No build starts until Resume.')
  if (p) return say('pause', 'Paused: no network.', 'It goes on by itself when the health check is green.')
  if (r.paused) return say('gate', 'Waits for room' + roomAbout(r.paused) + '.', 'Looks again ' + r.paused.next_look + '.')
  return [NOTHING]
}

// The tools runner's, with nothing in flight, in one line: paused by the gate and when its room comes, stopped and why,
// or its state ("not running", "waiting for an item"); the line kept while it runs, none where its own Pause line says
// it already
export function toolsWait(d: BoardData): Said[] {
  const r = d.tools?.runner
  if (d.lane_pauses?.tools) return []
  if (!r || r.state === 'running' || r.state === 'building') return [{ key: 'none', segs: [{ t: 'Nothing builds now.', c: 'inactive' }] }]
  if (r.state === 'paused') {
    const room = r.paused?.until ? [{ t: ' · room about ' + r.paused.until, c: 'warning' as const }] : []   // whole on a narrow card
    return [{ key: 'gate', segs: [{ t: 'Tools runner paused by the usage gate', c: 'warning' }], end: room }]
  }
  const s = r.state === 'stopped' ? r.stopped : null
  const { word, tone } = toolsState(r.state)
  const why = s ? (s.time ? ' at ' + s.time : '') + (s.why ? ': ' + s.why : '') : ''
  return [{ key: r.state, segs: [{ t: 'Tools runner ' + word + why, c: tone ?? 'inactive' }] }]
}
